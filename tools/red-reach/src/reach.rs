//! What translated code can reach, and which of it was not translated.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::cfile::{self, Body, Kind};
use crate::macho::Binary;
use crate::{code, recomp};

/// The game or one of its libraries, with red-analyze's function map of it.
pub struct Img {
    pub name: String,
    pub bin: Binary,
    /// start -> (size, Thumb)
    pub funcs: BTreeMap<u32, (u32, bool)>,
    /// start -> why it was not translated
    pub failed: BTreeMap<u32, String>,
}

pub struct Program {
    pub imgs: Vec<Img>,
    /// Library functions the runner has its own version of (os.rs `OVERRIDE`,
    /// without the leading underscore): imports of them go there, and so does
    /// a call to one that was not translated.
    pub native: Vec<String>,
    /// Translated functions, by start.
    pub bodies: BTreeMap<u32, Body>,
}

impl Program {
    fn is_native(&self, symbol: &str) -> bool {
        self.native.iter().any(|n| n == symbol.strip_prefix('_').unwrap_or(symbol))
    }
}

/// How sure it is that the game can go there.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Grade {
    /// Most likely a number or a text that looks like an address.
    Noise,
    /// The code (or table) that refers to it is not known to be used itself,
    /// or the value may be a plain number.
    Doubtful,
    /// Looks like a function pointer and like a function.
    Likely,
    /// Used code goes there, or its pointer stands among function pointers.
    Sure,
}

impl Grade {
    pub fn name(self) -> &'static str {
        ["noise", "doubtful", "likely", "sure"][self as usize]
    }
}

pub struct Ref {
    /// The instruction or data word.
    pub at: u32,
    /// The function it is in (None: data).
    pub by: Option<u32>,
    pub how: &'static str,
    pub grade: Grade,
}

pub struct Finding {
    pub target: u32,
    pub thumb: bool,
    pub what: String,
    pub refs: Vec<Ref>,
}

impl Finding {
    pub fn grade(&self) -> Grade {
        self.refs.iter().map(|r| r.grade).max().unwrap_or(Grade::Noise)
    }
}

pub struct Report {
    /// Strongest first.
    pub findings: Vec<Finding>,
    /// The game's tables inside its code.
    pub data: (u32, u32),
    /// Functions that something reaches from the game's entry.
    pub live: BTreeSet<u32>,
    /// Who reached them first.
    from: HashMap<u32, u32>,
}

impl Report {
    /// The way from an entry to `f`.
    pub fn path(&self, f: u32) -> Vec<u32> {
        let mut v = vec![f];
        while let Some(&p) = self.from.get(v.last().unwrap()) {
            if p == 0 || v.len() > 64 {
                break;
            }
            v.push(p);
        }
        v.reverse();
        v
    }
}

/// What the translated functions cover of one image's `__text`, by halfword.
#[derive(Clone, Copy, PartialEq)]
enum Cov {
    None,
    Insn,
    Tail,
}

struct View<'a> {
    p: &'a Program,
    cov: Vec<Vec<Cov>>,
    /// Tables and texts inside the game's code (see `data_region`).
    data: (u32, u32),
    /// Import stub -> the function of a library it goes to.
    exports: HashMap<&'a str, u32>,
}

fn addr(i: &red_analyze::macho::Import) -> u32 {
    u32::from_str_radix(i.addr.trim_start_matches("0x"), 16).unwrap_or(0)
}

impl<'a> View<'a> {
    fn new(p: &'a Program, data: (u32, u32)) -> Self {
        let cov: Vec<Vec<Cov>> = p.imgs.iter().map(|i| vec![Cov::None; i.bin.text.size as usize / 2 + 1]).collect();
        let mut v = View { p, cov, data, exports: HashMap::new() };
        for (&f, b) in &p.bodies {
            let Some(k) = p.imgs.iter().position(|i| i.funcs.contains_key(&f)) else { continue };
            let (img, (size, thumb)) = (&p.imgs[k], p.imgs[k].funcs[&f]);
            if v.is_data(f) {
                continue;
            }
            for &a in b.insns.iter().filter(|&&a| a >= f && a < f + size) {
                let i = ((a - img.bin.text.addr) / 2) as usize;
                let long = !thumb || (img.bin.u16(a) & 0xF800) >= 0xE800;
                v.cov[k][i] = Cov::Insn;
                if long {
                    v.cov[k][i + 1] = Cov::Tail;
                }
            }
        }
        // The library's own symbol says whether its export is Thumb; only the
        // address matters here.
        for i in p.imgs.iter().skip(1) {
            for (n, a) in i.bin.exports.iter().filter(|e| !p.is_native(&e.0)) {
                v.exports.entry(n.as_str()).or_insert(a & !1);
            }
        }
        v
    }

    fn is_data(&self, a: u32) -> bool {
        a >= self.data.0 && a < self.data.1
    }

    /// The image whose `__text` holds `a`.
    fn img(&self, a: u32) -> Option<usize> {
        self.p.imgs.iter().position(|i| a >= i.bin.text.addr && a < i.bin.text.addr + i.bin.text.size)
    }

    fn cov(&self, a: u32) -> Cov {
        self.img(a).map_or(Cov::None, |k| self.cov[k][((a - self.p.imgs[k].bin.text.addr) / 2) as usize])
    }

    /// The start of the function whose range holds `a`.
    fn inside(&self, a: u32) -> Option<u32> {
        let img = &self.p.imgs[self.img(a)?];
        img.funcs.range(..=a).next_back().filter(|(&f, &(size, _))| a < f + size).map(|(&f, _)| f)
    }

    fn start(&self, a: u32) -> Option<bool> {
        self.p.imgs[self.img(a)?].funcs.get(&a).map(|f| f.1)
    }

    /// `w` is the address of a known function, in its own mode.
    fn is_fn(&self, w: u32) -> bool {
        let t = w & !1;
        !self.is_data(t) && self.start(t).is_some_and(|th| th == (w & 1 == 1)) && (w & 1 == 1 || self.arm_code(t))
    }

    /// Words at `t` that read like ARM code: compiled code has the condition
    /// "always" on most instructions, texts and numbers hardly ever. An even
    /// address in the game's part of `__text` is mostly that of a table or a
    /// text there, and red-analyze takes some of those for ARM functions.
    fn arm_code(&self, t: u32) -> bool {
        let Some(k) = self.img(t) else { return false };
        let bin = &self.p.imgs[k].bin;
        if bin.text_symbols.binary_search_by_key(&t, |s| s.addr).is_ok() {
            return true;
        }
        let al = |a: u32| bin.try_u32(a).is_some_and(|w| w >> 28 == 0xE);
        let n = (0..8).take_while(|k| !matches!(self.start(t + 4 * k), Some(_) if *k > 0)).count() as u32;
        t % 4 == 0 && al(t) && (0..n).filter(|k| al(t + 4 * k)).count() as u32 * 2 >= n
    }

    /// The mode a direct call or jump at `at` (in code of mode `thumb`) enters:
    /// only `blx` and `bx pc` change it.
    fn target_mode(&self, at: u32, thumb: bool, kind: Kind) -> bool {
        let Some(k) = self.img(at).filter(|_| matches!(kind, Kind::Call | Kind::Jump)) else { return thumb };
        let bin = &self.p.imgs[k].bin;
        if thumb {
            // `bx pc`; `bl`'s first half, then `blx`'s second half.
            bin.u16(at) != 0x4778 && !(bin.u16(at) & 0xF800 == 0xF000 && bin.u16(at + 2) & 0xD000 == 0xC000)
        } else {
            bin.u32(at) & 0xFE00_0000 == 0xFA00_0000
        }
    }

    fn translated(&self, t: u32) -> bool {
        self.p.bodies.contains_key(&t)
    }

    /// Would `t` translate as a function that only goes to known places?
    fn decodes(&self, t: u32, thumb: bool) -> bool {
        let Some(k) = self.img(t) else { return false };
        let img = &self.p.imgs[k];
        let text_end = img.bin.text.addr + img.bin.text.size;
        let mut end = img.funcs.range(t + 1..).next().map_or(text_end, |(&a, _)| a).min(t + 0x8000);
        if self.cov(t) == Cov::None {
            let mut a = t;
            while a < end && self.cov(a) == Cov::None {
                a += 2;
            }
            end = a;
        }
        if !thumb && t % 4 != 0 || end < t + 2 {
            return false;
        }
        let scan = code::scan(&img.bin, t, end, thumb);
        let switches = scan.switches.iter().map(|s| (s.addr, s.targets.clone())).collect();
        let tables = scan.switches.iter().filter(|s| s.kind == "thumb_mov_pc").map(|s| (s.addr, s.table)).collect();
        let stubs = img.bin.imports.iter().filter(|i| i.kind == "stub").enumerate().map(|(n, i)| (addr(i), n as u32)).collect();
        let mut starts: BTreeMap<u32, bool> = img.funcs.iter().map(|(&a, f)| (a, f.1)).collect();
        starts.insert(t, thumb);
        let ro_end = img.bin.segments().iter().find(|s| s.2 == 0 && s.3 > 0).map_or(0, |s| s.0 + s.1);
        let prog = recomp::Program { bin: &img.bin, starts: &starts, stubs: &stubs, switches: &switches, mov_pc_tables: &tables, ro_end };
        let r = recomp::translate_all(&prog, &[recomp::Func { addr: t, size: end - t, thumb }]);
        let Some(c) = r.ok.get(&t) else { return false };
        let mut b = BTreeMap::new();
        cfile::parse(c, &mut b);
        b.values().all(|b| b.refs.iter().all(|&(_, x, k)| k != Kind::PastEnd && starts.contains_key(&x)))
    }

    /// Can a function begin at `t`: it pushes lr, or what is before it ends
    /// one. (An instruction before `t` in code that no function falls out of.)
    fn boundary(&self, t: u32, thumb: bool) -> bool {
        let Some(k) = self.img(t) else { return false };
        let bin = &self.p.imgs[k].bin;
        if self.cov(t) == Cov::None && t > bin.text.addr && self.cov(t - 2) != Cov::None {
            return true;
        }
        code::looks_like_entry(bin, t, thumb) || code::prev_ends(bin, t, thumb) || code::prev_ends(bin, t, !thumb)
    }

    /// `w` is the address of a text: the string starts there, or it is in one.
    fn is_text(&self, w: u32) -> bool {
        let Some(k) = self.img(w) else { return false };
        let bin = &self.p.imgs[k].bin;
        let byte = |a: u32| bin.bytes(a, 1).map_or(0xFF, |b| b[0]);
        let printable = |c: u8| (0x20..0x7F).contains(&c) || matches!(c, 9 | 10 | 13);
        let n = (0..256).take_while(|&k| printable(byte(w + k))).count() as u32;
        n >= 3 && byte(w + n) == 0 && (byte(w - 1) == 0 || printable(byte(w - 1)))
    }

    /// A pointer in image `k` to something that was not translated: how sure,
    /// given whether code loads it or it stands among function pointers. None:
    /// nothing wrong.
    fn judge(&self, k: usize, w: u32, from_code: bool, among_pointers: bool) -> Option<Grade> {
        let (t, thumb) = (w & !1, w & 1 == 1);
        // An image holds no addresses of another one: the loader binds those.
        if self.img(t)? != k {
            return None;
        }
        if self.translated(t) && self.start(t) == Some(thumb) {
            return None;
        }
        if !thumb && !self.arm_code(t) || self.is_text(w) || self.is_data(t) {
            return Some(Grade::Noise);
        }
        if let Some(th) = self.start(t) {
            // A start that failed.
            return Some(match (th == thumb, among_pointers) {
                (true, true) => Grade::Sure,
                (true, false) if self.boundary(t, thumb) => Grade::Likely,
                (true, false) => Grade::Doubtful,
                (false, true) if self.boundary(t, thumb) && self.decodes(t, thumb) => Grade::Likely,
                _ => Grade::Noise,
            });
        }
        if self.cov(t) == Cov::Tail || !self.decodes(t, thumb) {
            return Some(Grade::Noise);
        }
        // Translated code of another function goes over `t` in the other mode.
        if self.cov(t) == Cov::Insn && self.inside(t).and_then(|f| self.start(f)) != Some(thumb) {
            return Some(Grade::Noise);
        }
        Some(match (among_pointers, self.boundary(t, thumb)) {
            (true, true) => Grade::Sure,
            (true, false) => Grade::Likely,
            // An even word is any multiple of 4: only next to pointers.
            (false, true) if thumb => Grade::Likely,
            (false, true) if self.cov(t) == Cov::None && from_code => Grade::Likely,
            (false, true) if self.cov(t) == Cov::None => Grade::Doubtful,
            _ => Grade::Noise,
        })
    }

    /// Two function pointers near `at` ({ name, function } pairs count too).
    fn among(&self, bin: &Binary, at: u32) -> bool {
        (1..=3u32)
            .flat_map(|k| [at.wrapping_sub(4 * k), at + 4 * k])
            .filter(|&x| self.cov(x) == Cov::None && bin.try_u32(x).is_some_and(|w| self.is_fn(w)))
            .count()
            >= 2
    }

    /// Every word that is not an instruction: (address, value).
    fn words(&self, k: usize) -> Vec<(u32, u32)> {
        let bin = &self.p.imgs[k].bin;
        let mut v = Vec::new();
        for s in &bin.sections {
            // Not: zero-filled, text, stubs.
            if matches!(s.flags & 0xFF, 1 | 2 | 8) || s.name == "__cstring" {
                continue;
            }
            let mut a = (s.addr + 3) & !3;
            while a + 4 <= s.addr + s.size {
                if self.cov(a) == Cov::None && self.cov(a + 2) == Cov::None && !bin.binds.contains_key(&a) {
                    if let Some(w) = bin.try_u32(a).filter(|&w| !text_end(bin, a, w)) {
                        v.push((a, w));
                    }
                }
                a += 4;
            }
        }
        v
    }

    /// RVCT's static constructors (the loop `ldr r4,=T-pc; add r4,pc; ldr
    /// r5,=E-pc; add r5,pc`, as in red-analyze): (word, function).
    fn constructors(&self, k: usize) -> Vec<(u32, u32)> {
        let bin = &self.p.imgs[k].bin;
        let (t0, t1) = (bin.text.addr, bin.text.addr + bin.text.size);
        let mut v = Vec::new();
        let mut a = t0;
        while a + 8 <= t1 {
            let h = [0, 2, 4, 6].map(|d| bin.u16(a + d));
            if h[0] & 0xFF00 == 0x4C00 && h[1] == 0x447C && h[2] & 0xFF00 == 0x4D00 && h[3] == 0x447D {
                let lit = |x: u32, h: u16| bin.try_u32(((x + 4) & !3) + 4 * (h as u32 & 0xFF)).unwrap_or(0);
                let (b, e) = (lit(a, h[0]).wrapping_add(a + 6), lit(a + 4, h[2]).wrapping_add(a + 10));
                if b < e && e - b < 0x4000 && b >= t0 && e <= t1 {
                    v.extend((b..e).step_by(4).map(|x| (x, bin.u32(x).wrapping_add(x))));
                }
            }
            a += 2;
        }
        v
    }
}

/// The word at `a` is the end of a text: letters, then zeros, after a word of
/// letters ("CIwF" "rame" "LW\0\0", 0x574c).
fn text_end(bin: &Binary, a: u32, w: u32) -> bool {
    let printable = |c: &u8| (0x20..0x7F).contains(c);
    let b = w.to_le_bytes();
    let n = b.iter().take_while(|c| printable(c)).count();
    (1..4).contains(&n) && b[n..].iter().all(|&c| c == 0) && bin.bytes(a.wrapping_sub(4), 4).is_some_and(|p| p.iter().all(printable))
}

/// A place reached from the entry: a function, or a table in the data.
#[derive(Clone, Copy)]
enum Node {
    Fn(u32),
    Data(u32),
}

/// Everything the game's entry leads to: calls, function pointers that used
/// code loads, and pointers in the tables it loads. `ran`: functions a run is
/// known to have used (red-run --coverage), taken as entries too.
fn live(v: &View, words: &[Vec<(u32, u32)>], ran: &[u32]) -> (BTreeSet<u32>, BTreeSet<u32>, HashMap<u32, u32>) {
    let mut seen_fn = BTreeSet::new();
    let mut seen_data = BTreeSet::new();
    let mut from: HashMap<u32, u32> = HashMap::new();
    let mut q: VecDeque<(Node, u32)> = VecDeque::new();
    let data: BTreeMap<u32, u32> = words.iter().flatten().copied().collect();
    // Where a table that is loaded from code or data ends at the latest.
    let mut marks: BTreeSet<u32> = data.values().copied().filter(|w| data.contains_key(w)).collect();
    marks.extend(v.p.bodies.values().flat_map(|b| b.consts.iter().map(|c| c.1)).filter(|w| data.contains_key(w)));

    for (k, img) in v.p.imgs.iter().enumerate() {
        for s in &img.bin.text_symbols {
            if k == 0 && matches!(s.name.as_str(), "start" | "_main" | "_g_s3e_code") {
                q.push_back((Node::Fn(s.addr), 0));
            }
        }
        // Writable data (and Objective-C's method lists) as a whole: what
        // uses it is not followed.
        let text_end = img.bin.text.addr + img.bin.text.size;
        for &(a, w) in words[k].iter().filter(|x| x.0 < img.bin.text.addr || x.0 >= text_end) {
            if v.is_fn(w) {
                q.push_back((Node::Fn(w & !1), 0));
            } else if v.img(w).is_some() && k == 0 {
                q.push_back((Node::Data(w), 0));
            }
            let _ = a;
        }
        for (_, w) in v.constructors(k) {
            q.push_back((Node::Fn(w & !1), 0));
        }
    }
    q.extend(ran.iter().map(|&f| (Node::Fn(f), 0)));

    while let Some((n, parent)) = q.pop_front() {
        match n {
            Node::Fn(f) => {
                if !seen_fn.insert(f) {
                    continue;
                }
                from.insert(f, parent);
                let Some(b) = v.p.bodies.get(&f) else { continue };
                q.extend(b.refs.iter().filter(|r| r.2 != Kind::PastEnd).map(|r| (Node::Fn(r.1), f)));
                for &(_, w) in &b.consts {
                    q.push_back(if v.is_fn(w) { (Node::Fn(w & !1), f) } else { (Node::Data(w), f) });
                }
                for w in b.loads.iter().filter_map(|l| data.get(&l.1).copied()) {
                    q.push_back(if v.is_fn(w) { (Node::Fn(w & !1), f) } else { (Node::Data(w), f) });
                }
                for &(_, stub) in &b.imports {
                    let name = v.p.imgs.iter().flat_map(|i| &i.bin.imports).find(|i| i.kind == "stub" && addr(i) == stub);
                    if let Some(&t) = name.and_then(|i| v.exports.get(i.name.as_str())) {
                        q.push_back((Node::Fn(t), f));
                    }
                }
            }
            Node::Data(d) => {
                // RVCT points two words into a vtable.
                let first = (d & !3).saturating_sub(8);
                if !data.contains_key(&(d & !3)) || !seen_data.insert(d & !3) {
                    continue;
                }
                let mut a = first;
                while let Some(&w) = data.get(&a) {
                    if a > d && (marks.contains(&a) || a - d > 0x2000) {
                        break;
                    }
                    seen_data.insert(a);
                    if v.is_fn(w) {
                        q.push_back((Node::Fn(w & !1), parent));
                    } else if data.contains_key(&w) {
                        q.push_back((Node::Data(w), parent));
                    }
                    a += 4;
                }
            }
        }
    }
    (seen_fn, seen_data, from)
}

/// RVCT puts the game's tables, vtables and texts after its code, inside
/// `__text`, and red-analyze takes some of them for functions. That part is
/// the longest stretch of the game (from `_g_s3e_code` to the next symbol)
/// where no used function is called; under 16 KB there is none.
fn data_region(p: &Program, live: &BTreeSet<u32>) -> (u32, u32) {
    let game = &p.imgs[0];
    let syms = &game.bin.text_symbols;
    let first = syms.iter().find(|s| s.name == "_g_s3e_code").map_or(0, |s| s.addr);
    let last = syms.iter().map(|s| s.addr).filter(|&a| a > first).min().unwrap_or(u32::MAX);
    let called: BTreeSet<u32> =
        live.iter().filter_map(|f| p.bodies.get(f)).flat_map(|b| &b.refs).filter(|r| r.2 == Kind::Call).map(|r| r.1).filter(|t| (first..last).contains(t) && game.funcs.contains_key(t)).collect();
    let end = |f: u32| p.bodies.get(&f).and_then(|b| b.insns.last()).map_or(f, |&a| a + 4);
    let gap = called.iter().zip(called.iter().skip(1)).map(|(&a, &b)| (end(a), b)).filter(|(a, b)| b > a).max_by_key(|(a, b)| b - a);
    gap.filter(|(a, b)| b - a >= 0x4000).unwrap_or((0, 0))
}

pub fn check(p: &Program, ran: &[u32]) -> Report {
    let v = View::new(p, (0, 0));
    let words: Vec<Vec<(u32, u32)>> = (0..p.imgs.len()).map(|k| v.words(k)).collect();
    let v = View::new(p, data_region(p, &live(&v, &words, ran).0));
    let words: Vec<Vec<(u32, u32)>> = (0..p.imgs.len()).map(|k| v.words(k)).collect();
    let (live, live_data, from) = live(&v, &words, ran);
    let mut found: BTreeMap<u32, (bool, Vec<Ref>)> = BTreeMap::new();
    let mut add = |target: u32, thumb: bool, r: Ref| found.entry(target).or_insert((thumb, Vec::new())).1.push(r);
    // What the runner has its own version of does not stop the game.
    let native: HashSet<u32> =
        p.imgs.iter().skip(1).flat_map(|i| &i.bin.text_symbols).filter(|s| p.is_native(&s.name)).map(|s| s.addr).collect();

    for (&f, b) in p.bodies.iter().filter(|(&f, _)| !v.is_data(f)) {
        let mode = v.start(f).unwrap_or(false);
        let Some(k) = v.img(f) else { continue };
        let used = live.contains(&f);
        for &(at, t, kind) in &b.refs {
            let to = v.target_mode(at, mode, kind);
            if v.translated(t) && v.start(t) == Some(to) || native.contains(&t) {
                continue;
            }
            let how = match kind {
                Kind::Call => "call",
                Kind::Jump => "jump",
                Kind::RunsOn => "runs on into it",
                Kind::Switch => "switch case",
                Kind::PastEnd => "runs past the function's end",
            };
            let grade = if used { Grade::Sure } else { Grade::Doubtful };
            add(t, to, Ref { at, by: Some(f), how, grade });
        }
        for &(at, w) in &b.consts {
            // The return address of `mov lr, pc` or a switch helper's call.
            if w & !1 == at + 4 || w == at + 8 {
                continue;
            }
            // Its own strings, tables and landing pads.
            if v.inside(w & !1) == Some(f) && v.cov(w & !1) != Cov::None {
                continue;
            }
            if let Some(mut grade) = v.judge(k, w, true, false) {
                if !used {
                    grade = grade.min(Grade::Doubtful);
                }
                add(w & !1, w & 1 == 1, Ref { at, by: Some(f), how: "loads its address", grade });
            }
        }
        for &(at, stub) in &b.imports {
            let name = p.imgs.iter().flat_map(|i| &i.bin.imports).find(|i| i.kind == "stub" && addr(i) == stub);
            if let Some(&t) = name.and_then(|i| v.exports.get(i.name.as_str())) {
                if v.img(t).is_some() && !v.translated(t) {
                    let grade = if used { Grade::Sure } else { Grade::Doubtful };
                    add(t, v.start(t).unwrap_or(false), Ref { at, by: Some(f), how: "call into the library", grade });
                }
            }
        }
    }
    for (k, img) in p.imgs.iter().enumerate() {
        let (t0, t1) = (img.bin.text.addr, img.bin.text.addr + img.bin.text.size);
        for &(at, w) in &words[k] {
            if let Some(mut grade) = v.judge(k, w, false, v.among(&img.bin, at)) {
                // A table in the code's read-only part that nothing loads.
                if at >= t0 && at < t1 && !live_data.contains(&at) {
                    grade = grade.min(Grade::Doubtful);
                }
                add(w & !1, w & 1 == 1, Ref { at, by: None, how: "pointer", grade });
            }
        }
        for (at, w) in v.constructors(k) {
            if !v.translated(w & !1) {
                add(w & !1, w & 1 == 1, Ref { at, by: None, how: "static constructor", grade: Grade::Sure });
            }
        }
        for (&at, name) in &img.bin.binds {
            if let Some(&t) = v.exports.get(name.as_str()) {
                if v.img(t).is_some() && !v.translated(t) {
                    add(t, v.start(t).unwrap_or(false), Ref { at, by: None, how: "bound pointer to the library", grade: Grade::Likely });
                }
            }
        }
    }

    let mut findings: Vec<Finding> = found
        .into_iter()
        .map(|(target, (thumb, mut refs))| {
            refs.sort_by_key(|r| (std::cmp::Reverse(r.grade), r.at));
            refs.dedup_by_key(|r| (r.at, r.by));
            let img = v.img(target).map(|k| &p.imgs[k]);
            let what = match (img.and_then(|i| i.failed.get(&target)), v.start(target), v.inside(target)) {
                (Some(why), ..) => format!("not translated: {why}"),
                (None, Some(th), _) => format!("translated as {} code", if th { "Thumb" } else { "ARM" }),
                (None, None, Some(f)) if v.cov(target) != Cov::None => format!("no function starts here: in the middle of {f:#x}"),
                (None, None, Some(f)) => format!("no function starts here: after {f:#x}, not decoded"),
                _ if img.is_some() => "no function starts here".into(),
                _ => "outside the code".into(),
            };
            Finding { target, thumb, what, refs }
        })
        .collect();
    findings.sort_by_key(|f| (std::cmp::Reverse(f.grade()), f.target));
    Report { findings, data: v.data, live, from }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: u32 = 0x1200;
    const DATA: u32 = 0x3000;

    /// Thumb `bl` from `at` to `to`.
    fn bl(at: u32, to: u32) -> [u16; 2] {
        let d = to.wrapping_sub(at + 4);
        [0xF000 | (d >> 12 & 0x7FF) as u16, 0xF800 | (d >> 1 & 0x7FF) as u16]
    }

    /// A small Mach-O: Thumb code at TEXT (its first function is `start`) and
    /// words at DATA.
    fn macho(code: &[u16], data: &[u32]) -> Binary {
        let mut code: Vec<u8> = code.iter().flat_map(|h| h.to_le_bytes()).collect();
        code.resize((code.len() + 15) & !15, 0);
        let data: Vec<u8> = data.iter().flat_map(|w| w.to_le_bytes()).collect();
        let name = |s: &str| {
            let mut n = [0u8; 16];
            n[..s.len()].copy_from_slice(s.as_bytes());
            n
        };
        let mut f: Vec<u8> = Vec::new();
        let put = |f: &mut Vec<u8>, w: &[u32]| f.extend(w.iter().flat_map(|w| w.to_le_bytes()));
        put(&mut f, &[0xFEED_FACE, 12, 9, 2, 3, 124 * 2 + 24, 0]);
        let sym = TEXT - 0x1000 + (code.len() + data.len()) as u32;
        for (seg, sect, vm, addr, off, len, flags) in [
            ("__TEXT", "__text", 0x1000, TEXT, 0x200, code.len() as u32, 0x8000_0400u32),
            ("__DATA", "__data", DATA, DATA, 0x200 + code.len() as u32, data.len() as u32, 0),
        ] {
            put(&mut f, &[1, 124]);
            f.extend(name(seg));
            let start = off - (addr - vm);
            put(&mut f, &[vm, 0x2000, start, off + len - start, 7, 7, 1, 0]);
            f.extend(name(sect));
            f.extend(name(seg));
            put(&mut f, &[addr, len, off, 2, 0, 0, flags, 0, 0]);
        }
        put(&mut f, &[2, 24, sym, 1, sym + 12, 8]);
        f.resize(0x200, 0);
        f.extend(code);
        f.extend(data);
        // nlist: "start", external, in section 1, Thumb.
        put(&mut f, &[1, 0x0008_010F, TEXT]);
        f.extend(b"\0start\0\0");
        Binary::parse_first_slice(&f).unwrap()
    }

    /// The program as red-analyze would hand it over: `funcs` is its map
    /// (start, size, Thumb), the C is what its translator makes of it.
    fn program(code: &[u16], data: &[u32], funcs: &[(u32, u32, bool)]) -> Program {
        let bin = macho(code, data);
        let starts: BTreeMap<u32, bool> = funcs.iter().map(|f| (f.0, f.2)).collect();
        let list: Vec<recomp::Func> = funcs.iter().map(|&(addr, size, thumb)| recomp::Func { addr, size, thumb }).collect();
        let (none, no_switch, no_table) = (Default::default(), Default::default(), Default::default());
        let r = recomp::translate_all(
            &recomp::Program { bin: &bin, starts: &starts, stubs: &none, switches: &no_switch, mov_pc_tables: &no_table, ro_end: DATA },
            &list,
        );
        let mut bodies = BTreeMap::new();
        for c in r.ok.values() {
            cfile::parse(c, &mut bodies);
        }
        assert_eq!(bodies.len(), r.ok.len(), "the C is no longer read");
        let funcs = funcs.iter().map(|&(a, size, thumb)| (a, (size, thumb))).collect();
        Program { imgs: vec![Img { name: "game".into(), bin, funcs, failed: r.failed }], native: Vec::new(), bodies }
    }

    /// What is found, without the noise.
    fn found(p: &Program) -> Vec<(u32, Grade, String)> {
        check(p, &[]).findings.iter().filter(|f| f.grade() > Grade::Noise).map(|f| (f.target, f.grade(), f.what.clone())).collect()
    }

    /// start: push {r4, lr}; bl `to`; pop {r4, pc}. 8 bytes.
    fn caller(at: u32, to: u32) -> Vec<u16> {
        [&[0xB510], &bl(at + 2, to)[..], &[0xBD10]].concat()
    }

    const RET: [u16; 2] = [0x2001, 0x4770]; // movs r0, #1; bx lr
    const A: u32 = TEXT + 8;

    #[test]
    fn clean() {
        let code = [&caller(TEXT, A)[..], &RET].concat();
        assert_eq!(found(&program(&code, &[A | 1], &[(TEXT, 8, true), (A, 4, true)])), []);
    }

    #[test]
    fn called_but_not_translated() {
        // bkpt is not translated; the call to it is what stops a game.
        let code = [&caller(TEXT, A)[..], &[0xBE00, 0x4770]].concat();
        let p = program(&code, &[], &[(TEXT, 8, true), (A, 4, true)]);
        let f = found(&p);
        assert_eq!((f.len(), f[0].0, f[0].1), (1, A, Grade::Sure));
        assert!(f[0].2.starts_with("not translated: "), "{}", f[0].2);
        assert_eq!(check(&p, &[]).path(TEXT), [TEXT]);
    }

    #[test]
    fn the_games_own_code_is_never_native() {
        let code = [&caller(TEXT, A)[..], &[0xBE00, 0x4770]].concat();
        let mut p = program(&code, &[], &[(TEXT, 8, true), (A, 4, true)]);
        p.native = vec!["start".into()];
        assert!(p.is_native("_start") && !p.is_native("_other"));
        assert_eq!(found(&p).len(), 1, "only a library's functions are replaced");
    }

    #[test]
    fn only_unused_code_calls_it() {
        // start returns; nothing calls the function at A, which calls B.
        let b = A + 8;
        let code = [&[0x4770, 0x46C0, 0x46C0, 0x46C0], &caller(A, b)[..], &[0xBE00, 0x4770]].concat();
        let f = found(&program(&code, &[], &[(TEXT, 2, true), (A, 8, true), (b, 4, true)]));
        assert_eq!(f.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(b, Grade::Doubtful)]);
    }

    #[test]
    fn cut_in_two() {
        // The function at A was cut after its first instruction, and what is
        // left was taken for ARM code: it runs past its end.
        let code = [&caller(TEXT, A)[..], &[0x2001, 0x3001, 0x4770, 0x46C0]].concat();
        let f = found(&program(&code, &[], &[(TEXT, 8, true), (A, 2, true)]));
        assert_eq!(f.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(A + 2, Grade::Sure)]);
    }

    #[test]
    fn called_in_the_other_mode() {
        let code = [&caller(TEXT, A)[..], &RET].concat();
        let f = found(&program(&code, &[], &[(TEXT, 8, true), (A, 4, false)]));
        assert!(f.iter().any(|x| x.0 == A && x.1 == Grade::Sure && x.2 == "translated as ARM code"), "{f:?}");
    }

    #[test]
    fn missing_from_a_table() {
        // Three functions in a table; the last one was never found.
        let (b, c) = (A + 4, A + 8);
        let code = [&caller(TEXT, A)[..], &RET, &RET, &[0xB510, 0x2001, 0xBD10, 0x46C0]].concat();
        let funcs = [(TEXT, 8, true), (A, 4, true), (b, 4, true)];
        let f = found(&program(&code, &[A | 1, b | 1, c | 1], &funcs));
        assert_eq!(f.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), [(c, Grade::Sure)]);
        assert!(f[0].2.starts_with("no function starts here"), "{}", f[0].2);
        // A number that looks like an address, on its own, in the middle of
        // an instruction: noise.
        assert_eq!(found(&program(&code, &[0, 0, 0, 0, (TEXT + 4) | 1], &[(TEXT, 8, true), (A, 4, true), (b, 4, true), (c, 6, true)])), []);
    }
}
