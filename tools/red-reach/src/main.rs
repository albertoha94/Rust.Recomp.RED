//! red-reach: before a release, finds game functions that were not translated
//! (or never found) but that translated code can still reach. Reaching one
//! stops the game ("halt 2 at 0x..."), and only when that code runs: the shot
//! that knocks a Tyrant back was cut in two and stopped players' games in
//! every release up to 1.2.2, while each test had passed.
//!
//! Reads what `red-analyze functions` and `recompile` wrote; changes nothing.
//!
//! RULE: reads the game from the user's own .ipa and the git-ignored build
//! folder. known.txt holds addresses and reasons only.
//!
//! Usage: red-reach [build_dir] [--ipa=FILE] [--known=FILE] [--ran=FILE]... [--all]
//!   --ipa    the .ipa, if it is not where image.json says
//!   --known  the list of findings judged harmless, each with what that rests
//!            on (default: known.txt here); the ones only judged by reading are
//!            always shown, as "not proven"
//!   --ran    functions a run used (red-run --coverage=FILE): counted as used,
//!            and says how many of them the search from the entry had missed
//!   --all    also the known ones, and words that only look like addresses
//! Exit code: 0 nothing new, 1 new findings, 2 it could not check.

mod cfile;
mod reach;

// The recompiler's own decoder and translator (parts of the red-analyze
// program, not of its library), to try whether an address holds a function.
#[allow(dead_code)]
#[path = "../../red-analyze/src/code.rs"]
mod code;
#[allow(dead_code)]
#[path = "../../red-analyze/src/recomp.rs"]
mod recomp;
use red_analyze::{image, macho};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use reach::{Grade, Img, Program};
use serde::Serializer;

// code.rs writes its JSON with these.
pub(crate) fn hex<S: Serializer>(v: &u32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format!("{v:#x}"))
}
pub(crate) fn hex_vec<S: Serializer>(v: &[u32], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter().map(|x| format!("{x:#x}")))
}

fn parse_hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn json(p: &Path) -> Result<serde_json::Value, String> {
    serde_json::from_str(&read(p)?).map_err(|e| format!("{}: {e}", p.display()))
}

/// One image: its file, and red-analyze's function map in `dir`.
fn load_img(dir: &Path, failed: &Path, ipa: Option<&Path>) -> Result<Img, String> {
    let (path, base) = image::read_image_json(dir).ok_or(format!("{}: no image.json (run `red-analyze functions` first)", dir.display()))?;
    let path = ipa.map_or(path, Path::to_path_buf);
    let bin = image::load(&path, base)?;
    let mut funcs = BTreeMap::new();
    for f in json(&dir.join("functions.json"))?.as_array().ok_or("functions.json: not a list")? {
        let a = f["addr"].as_str().and_then(parse_hex).ok_or("functions.json: addr")?;
        funcs.insert(a, (f["size"].as_u64().unwrap_or(0) as u32, f["thumb"].as_bool().unwrap_or(false)));
    }
    let failed = json(failed)?
        .as_object()
        .ok_or("failed.json: not an object")?
        .iter()
        .filter_map(|(a, r)| Some((parse_hex(a)?, r.as_str()?.to_string())))
        .collect();
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    Ok(Img { name, bin, funcs, failed })
}

fn load(build: &Path, ipa: Option<&Path>) -> Result<Program, String> {
    let recomp = build.join("recomp");
    let mut imgs = vec![load_img(build, &recomp.join("failed.json"), ipa)?];
    // The libraries: build/lib/<name>, as both the developer's build and
    // red-prepare lay them out (images.json keeps the folders of the machine
    // that made it).
    let mut libs: Vec<PathBuf> =
        std::fs::read_dir(build.join("lib")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.join("image.json").exists()).collect()).unwrap_or_default();
    libs.sort();
    for d in &libs {
        imgs.push(load_img(d, &d.join("failed.json"), None)?);
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&recomp).map_err(|e| format!("{}: {e}", recomp.display()))?.flatten().map(|e| e.path()).collect();
    files.sort();
    let mut bodies = BTreeMap::new();
    for f in files.iter().filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("rc_funcs_"))) {
        cfile::parse(&read(f)?, &mut bodies);
    }
    let (table, missing) = cfile::parse_table(&read(&recomp.join("rc_table.c"))?);
    // The map, the C and the table must be of one run, and of the format this
    // reads: otherwise a clean result would mean nothing.
    let table: BTreeSet<u32> = table.into_iter().collect();
    if table.is_empty() || !table.iter().eq(bodies.keys()) {
        return Err(format!("rc_table.c has {} functions, the C {}: not of one run, or written in a new way", table.len(), bodies.len()));
    }
    let starts: BTreeSet<u32> = table.iter().chain(&missing).copied().collect();
    let mapped: BTreeSet<u32> = imgs.iter().flat_map(|i| i.funcs.keys().copied()).collect();
    if starts != mapped {
        return Err(format!(
            "functions.json and rc_table.c differ in {} functions: they are not of one run (`red-analyze functions`, then `recompile ... all`)",
            starts.symmetric_difference(&mapped).count()
        ));
    }
    let native = native_names(include_str!("../../red-run/src/os.rs"));
    if native.is_empty() {
        return Err("os.rs: no OVERRIDE list".into());
    }
    Ok(Program { imgs, bodies, native })
}

/// The names in `OVERRIDE` of red-run's os.rs.
fn native_names(os: &str) -> Vec<String> {
    let list = os.split_once("const OVERRIDE").and_then(|x| x.1.split_once("= &[")).and_then(|x| x.1.split_once("];")).map_or("", |x| x.0);
    list.lines().map(|l| l.split("//").next().unwrap_or("")).flat_map(|l| l.split('"').skip(1).step_by(2)).map(String::from).collect()
}

/// What a line of known.txt rests on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Evidence {
    /// Proven: nothing that can run goes there.
    Dead,
    /// What leads there never ran in test runs.
    Run,
    /// Judged only by reading the code: shown each time, as not proven.
    Read,
    /// Players do get there; red-run's gaps.rs does what the piece does.
    Runner,
}

struct Known {
    grade: Grade,
    evidence: Evidence,
    reason: String,
}

/// known.txt: `0xADDRESS grade evidence reason`; `#` starts a comment.
fn parse_known(text: &str) -> Result<BTreeMap<u32, Known>, String> {
    let mut m = BTreeMap::new();
    for (n, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let bad = || format!("known.txt line {}: want `0xADDRESS doubtful|likely|sure dead|run|read|runner reason`", n + 1);
        let mut w = l.splitn(4, char::is_whitespace);
        let a = w.next().and_then(parse_hex).ok_or_else(bad)?;
        let grade = match w.next() {
            Some("doubtful") => Grade::Doubtful,
            Some("likely") => Grade::Likely,
            Some("sure") => Grade::Sure,
            _ => return Err(bad()),
        };
        let evidence = match w.next() {
            Some("dead") => Evidence::Dead,
            Some("run") => Evidence::Run,
            Some("read") => Evidence::Read,
            Some("runner") => Evidence::Runner,
            _ => return Err(bad()),
        };
        let reason = w.next().map(str::trim).filter(|r| !r.is_empty()).ok_or_else(bad)?.to_string();
        if m.insert(a, Known { grade, evidence, reason }).is_some() {
            return Err(format!("known.txt line {}: {a:#x} is there twice", n + 1));
        }
    }
    Ok(m)
}

fn run() -> Result<bool, String> {
    let (mut build, mut ipa, mut known, mut ran, mut all) = (None, None, None, Vec::new(), false);
    for a in std::env::args().skip(1) {
        if let Some(v) = a.strip_prefix("--ipa=") {
            ipa = Some(PathBuf::from(v));
        } else if let Some(v) = a.strip_prefix("--known=") {
            known = Some(PathBuf::from(v));
        } else if let Some(v) = a.strip_prefix("--ran=") {
            ran.extend(read(Path::new(v))?.lines().filter_map(parse_hex));
        } else if a == "--all" {
            all = true;
        } else if a.starts_with('-') || build.is_some() {
            return Err(format!("{a}? usage: red-reach [build_dir] [--ipa=FILE] [--known=FILE] [--ran=FILE]... [--all]"));
        } else {
            build = Some(PathBuf::from(a));
        }
    }
    ran.sort_unstable();
    ran.dedup();
    let build = build.unwrap_or_else(|| "build".into());
    let known = known.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("known.txt"));
    let known = parse_known(&read(&known)?)?;
    let p = load(&build, ipa.as_deref())?;
    let r = reach::check(&p, &[]);
    let funcs: usize = p.imgs.iter().map(|i| i.funcs.len()).sum();
    println!("{}: {} of {funcs} functions translated, {} of them reached from the game's entry", build.display(), p.bodies.len(), r.live.iter().filter(|f| p.bodies.contains_key(f)).count());
    println!("tables inside the code: {:#x} - {:#x}", r.data.0, r.data.1);
    let r = if ran.is_empty() {
        r
    } else {
        let missed: Vec<String> = ran.iter().filter(|f| !r.live.contains(f)).map(|f| format!("{f:#x}")).collect();
        println!("{} functions ran, {} of them not reached by this search {}", ran.len(), missed.len(), missed[..missed.len().min(40)].join(" "));
        reach::check(&p, &ran)
    };

    let name = |a: u32| -> String {
        let sym = p.imgs.iter().flat_map(|i| &i.bin.text_symbols).find(|s| s.addr == a);
        sym.map_or(format!("{a:#x}"), |s| format!("{a:#x} {}", s.name))
    };
    let (mut new, mut noise) = (0, 0);
    let mut listed = [0; 4];
    let mut unproven = Vec::new();
    for f in &r.findings {
        let g = f.grade();
        let ok = known.get(&f.target).filter(|k| g <= k.grade);
        match g {
            Grade::Noise => noise += 1,
            _ => match ok {
                Some(k) => {
                    listed[k.evidence as usize] += 1;
                    if k.evidence == Evidence::Read {
                        unproven.push(format!("  {:<8} {}: {}", g.name(), name(f.target), k.reason));
                    }
                }
                None => new += 1,
            },
        }
        if (g == Grade::Noise || ok.is_some()) && !all {
            continue;
        }
        let image = p.imgs.iter().skip(1).find(|i| i.funcs.range(..=f.target).next_back().is_some_and(|(a, x)| f.target < a + x.0));
        println!("\n{:<8} {} ({}{}) {}", g.name(), name(f.target), if f.thumb { "Thumb" } else { "ARM" }, image.map_or(String::new(), |i| format!(", {}", i.name)), f.what);
        if let Some(k) = ok {
            println!("         known ({:?}): {}", k.evidence, k.reason);
        }
        for r in f.refs.iter().take(8) {
            match r.by {
                Some(b) => println!("  {:<8} {:#x} in {}: {}", r.grade.name(), r.at, name(b), r.how),
                None => println!("  {:<8} {:#x} in data: {}", r.grade.name(), r.at, r.how),
            }
        }
        if f.refs.len() > 8 {
            println!("  and {} more", f.refs.len() - 8);
        }
        if let Some(b) = f.refs.first().filter(|r| r.grade >= Grade::Likely).and_then(|r| r.by) {
            let path = r.path(b);
            let short = &path[path.len().saturating_sub(8)..];
            println!("  reached by: {}", short.iter().map(|a| format!("{a:#x}")).collect::<Vec<_>>().join(" > "));
        }
    }
    println!();
    for a in known.keys().filter(|a| !r.findings.iter().any(|f| f.target == **a && f.grade() > Grade::Noise)) {
        println!("known.txt: {a:#x} is no longer found, remove it");
    }
    if !unproven.is_empty() {
        println!("not proven (known.txt, judged only by reading the code):\n{}\n", unproven.join("\n"));
    }
    let [dead, run, read, runner] = listed;
    println!("{new} new; known.txt: {dead} proven dead, {run} seen not to run, {read} not proven, {runner} done by the runner; {noise} words that only look like addresses");
    Ok(new == 0)
}

fn main() {
    std::process::exit(match run() {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_list() {
        let k = parse_known("# why\n\n0x1234 doubtful dead never loaded\n0x20 sure read  only when the game crashes\n").unwrap();
        assert_eq!((k[&0x1234].grade, k[&0x1234].evidence, k[&0x1234].reason.as_str()), (Grade::Doubtful, Evidence::Dead, "never loaded"));
        assert_eq!((k[&0x20].grade, k[&0x20].evidence, k[&0x20].reason.as_str()), (Grade::Sure, Evidence::Read, "only when the game crashes"));
        for bad in ["0x1234 doubtful", "0x1234 doubtful run", "0x1234 sure no evidence", "0x1234 maybe dead x", "xyz sure dead x", "0x1 sure dead x\n0x1 sure dead y"] {
            assert!(parse_known(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_list_in_the_repo_is_valid() {
        assert!(!parse_known(include_str!("../known.txt")).unwrap().is_empty());
    }

    /// The pieces red-run's gaps.rs does itself, and only those, say so.
    #[test]
    fn the_runner_does_what_the_list_says_it_does() {
        let gaps = include_str!("../../red-run/src/gaps.rs");
        let gaps = &gaps[gaps.find("fn piece").unwrap()..gaps.find("pub unsafe fn run").unwrap()];
        let done: std::collections::BTreeSet<u32> = gaps.lines().filter_map(|l| l.trim().split_once(" =>")).filter_map(|(at, _)| parse_hex(at.split(' ').next()?)).collect();
        let k = parse_known(include_str!("../known.txt")).unwrap();
        let listed: std::collections::BTreeSet<u32> = k.iter().filter(|e| e.1.evidence == Evidence::Runner).map(|e| *e.0).collect();
        assert_eq!(listed, done);
        assert_eq!(done.len(), 2);
    }

    #[test]
    fn names_the_runner_replaces() {
        let v = native_names("const OVERRIDE: &[&str] = &[\n  \"memcpy\", \"a\", // \"not\"\n];\nlet x = \"y\";");
        assert_eq!(v, ["memcpy", "a"]);
        assert!(!native_names(include_str!("../../red-run/src/os.rs")).is_empty());
    }
}
