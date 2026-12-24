//! Reads the generated C (`recomp/rc_funcs_*.c`): what each translated
//! function calls, jumps to and which addresses it builds. The C is what runs,
//! so nothing the translator did (a function cut in two, a switch case past
//! the end, a branch into a literal pool) is missed or guessed.
//!
//! The lines are written by `recomp.rs` / `recomp_thumb.rs`; the tests in
//! reach.rs run that translator, so a change of its format fails them.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// `bl` / `blx`.
    Call,
    /// `b` to another function.
    Jump,
    /// The function runs on into the next one (it was cut there).
    RunsOn,
    /// A case of a switch that lies outside the function.
    Switch,
    /// Runs past the function's end where no function starts.
    PastEnd,
}

#[derive(Default, Debug)]
pub struct Body {
    /// Every translated instruction.
    pub insns: Vec<u32>,
    /// (instruction, target without the Thumb bit, how)
    pub refs: Vec<(u32, u32, Kind)>,
    /// (instruction, address of the OS stub called)
    pub imports: Vec<(u32, u32)>,
    /// (instruction, value): literals and addresses built from pc.
    pub consts: Vec<(u32, u32)>,
    /// (instruction, address): words loaded from a known address.
    pub loads: Vec<(u32, u32)>,
}

/// The hex number at the start of `s` ("0x1f4u ..." or "1f4: ...").
fn hex(s: &str) -> Option<u32> {
    let s = s.strip_prefix("0x").unwrap_or(s);
    let n = s.bytes().take_while(u8::is_ascii_hexdigit).count();
    u32::from_str_radix(&s[..n], 16).ok()
}

/// The text after each `pat` in `s`.
fn after<'a>(s: &'a str, pat: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
    s.match_indices(pat).map(move |(i, _)| (i, &s[i + pat.len()..]))
}

/// The text between `pat` and the next `;`.
fn field<'a>(s: &'a str, pat: &str) -> Option<&'a str> {
    let i = s.find(pat)? + pat.len();
    s[i..].split(';').next()
}

type Regs = [Option<u32>; 16];

/// "0x12u" or a register whose value is known.
fn value(s: &str, regs: &Regs) -> Option<u32> {
    if let Some(r) = s.strip_prefix("c->r[") {
        let (n, rest) = r.split_once(']')?;
        return if rest.is_empty() { *regs.get(n.parse::<usize>().ok()?)? } else { None };
    }
    if s.starts_with("0x") && s.ends_with('u') && s[2..s.len() - 1].bytes().all(|b| b.is_ascii_hexdigit()) {
        hex(s)
    } else {
        None
    }
}

/// The register written by `c->r[N] = ` (the last such one) and its text.
fn assigned(s: &str) -> impl Iterator<Item = (usize, &str)> {
    after(s, "c->r[").filter_map(|(_, r)| {
        let (n, rest) = r.split_once(']')?;
        let rest = [" = ", " += ", " -= "].iter().find_map(|p| rest.strip_prefix(p).map(|x| (*p, x)))?;
        let v = if rest.0 == " = " { rest.1.split(';').next()? } else { "" };
        Some((n.parse().ok().filter(|&n: &usize| n < 16)?, v))
    })
}

fn line(at: u32, s: &str, regs: &mut Regs, b: &mut Body) {
    b.insns.push(at);
    let calls = s.contains("RC_AFTER_CALL()");
    let switch = s.contains("switch (");
    let how = |t: u32| match () {
        _ if switch => Kind::Switch,
        _ if t & !1 == at && !calls => Kind::PastEnd,
        _ if calls => Kind::Call,
        _ => Kind::Jump,
    };
    for (_, r) in after(s, "rc_f_") {
        if let Some(t) = hex(r) {
            b.refs.push((at, t, if t == at && !calls { Kind::RunsOn } else { how(t) }));
        }
    }
    for (_, r) in after(s, "rc_call(c, 0x") {
        let digits = r.bytes().take_while(u8::is_ascii_hexdigit).count();
        // `0x..u + (c->r[..] << k)`: the default of a computed jump.
        if r[digits..].starts_with("u)") {
            if let Some(t) = hex(r) {
                b.refs.push((at, t & !1, how(t)));
            }
        }
    }
    for (_, r) in after(s, "rc_import(c, ") {
        if let Some(t) = hex(r) {
            b.imports.push((at, t));
        }
    }
    if let Some((a, o)) = field(s, "uint32_t ea = ").filter(|_| s.contains("rc_rd32(c, ea")).and_then(|v| v.split_once(" + ")) {
        if let (Some(a), Some(o)) = (value(a, regs), value(o, regs)) {
            b.loads.push((at, a.wrapping_add(o)));
        }
    }
    if s.contains("rc_f_") || s.contains("rc_call(") || s.contains("rc_import(") {
        // A call: r14 is its return address, r0-r3 and r12 change.
        for r in [0, 1, 2, 3, 9, 12, 14] {
            regs[r] = None;
        }
        return;
    }
    // Operands of an `add` / `sub` / `mov` (recomp.rs `dp`).
    let op2 = field(s, "uint32_t op2 = ").and_then(|v| if v == "m" { value(field(s, "uint32_t m = ")?, regs) } else { value(v, regs) });
    let n = field(s, "uint32_t n_ = ").and_then(|v| value(v, regs));
    let res = field(s, "uint32_t res = ").and_then(|r| match r {
        "op2" => op2,
        _ if r.starts_with("rc_add(c, n_, op2, 0, ") => Some(n?.wrapping_add(op2?)),
        _ if r.starts_with("rc_add(c, n_, ~op2, 1, ") => Some(n?.wrapping_sub(op2?)),
        _ => None,
    });
    let set: Vec<(usize, Option<u32>)> = assigned(s).map(|(r, v)| (r, if v == "res" { res } else { value(v, regs) })).collect();
    for (r, v) in set {
        // A plain move of a known value is not a new one.
        let moved = s.contains("uint32_t res = op2;") && s.contains("uint32_t m = c->r[");
        if let Some(v) = v.filter(|_| !moved) {
            b.consts.push((at, v));
        }
        regs[r] = v;
    }
}

/// The condition of a jump that leaves the function: `if (c->z) { ... return; }`.
fn leaves_if(s: &str) -> Option<&str> {
    s.strip_prefix("if (").filter(|_| s.ends_with("return; }")).and_then(|x| x.split_once(") {")).map(|x| x.0)
}

/// Code after `if (a) leave; if (!a) leave;` never runs, unless a jump lands
/// there: the function's end behind it is not run past.
#[derive(Default)]
struct Dead {
    prev: Option<String>,
    from: Vec<u32>,
    labels: Vec<u32>,
}

impl Dead {
    fn line(&mut self, at: u32, s: &str) {
        self.labels.extend(after(s, "goto L_").filter_map(|(_, r)| hex(r)));
        let cond = leaves_if(s).map(String::from);
        if let (Some(a), Some(b)) = (&self.prev, &cond) {
            if *a == format!("!{b}") || *b == format!("!{a}") {
                self.from.push(at);
            }
        }
        self.prev = cond;
    }

    fn drop_from(&self, b: &mut Body) {
        b.refs.retain(|r| r.2 != Kind::PastEnd || !self.from.iter().any(|&d| d < r.0 && !self.labels.iter().any(|&l| l > d && l <= r.0)));
    }
}

/// Adds the functions of one generated file.
pub fn parse(text: &str, out: &mut BTreeMap<u32, Body>) {
    let mut cur: Option<(u32, Body)> = None;
    let mut regs: Regs = [None; 16];
    let mut dead = Dead::default();
    let mut done = |cur: Option<(u32, Body)>, dead: Dead| {
        out.extend(cur.map(|(a, mut b)| {
            dead.drop_from(&mut b);
            (a, b)
        }));
    };
    for l in text.lines() {
        if let Some(r) = l.strip_prefix("L_") {
            if let (Some((_, b)), Some(at), Some((_, s))) = (&mut cur, hex(r), r.split_once(": ")) {
                line(at, s, &mut regs, b);
                dead.line(at, s);
            }
        } else if let Some(r) = l.strip_prefix("void rc_f_") {
            if l.ends_with('{') {
                done(cur.take(), std::mem::take(&mut dead));
                cur = hex(r).map(|a| (a, Body::default()));
                regs = [None; 16];
            }
        }
    }
    done(cur, dead);
}

/// `rc_table.c`: (functions in the table, functions that only stop the game).
pub fn parse_table(text: &str) -> (Vec<u32>, Vec<u32>) {
    let table = text.lines().filter_map(|l| hex(l.strip_prefix("  {0x")?)).filter(|&a| a != 0).collect();
    let missing = text.lines().filter(|l| l.contains("rc_miss(")).filter_map(|l| hex(l.strip_prefix("void rc_f_")?)).collect();
    (table, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(lines: &str) -> Body {
        let mut m = BTreeMap::new();
        parse(&format!("void rc_f_00001000(Cpu *c);\nvoid rc_f_00001000(Cpu *c) {{\nRC_ENTER(0x1000u);\n{lines}\n}}\n"), &mut m);
        assert_eq!(m.len(), 1);
        m.remove(&0x1000).unwrap()
    }

    #[test]
    fn calls_jumps_and_ends() {
        let b = one(
            "L_1000: { c->r[14] = 0x1005u; rc_f_00002000(c); RC_AFTER_CALL(); }\n\
             L_1004: { c->r[14] = 0x1009u; rc_call(c, 0x3001u); RC_AFTER_CALL(); }\n\
             L_1008: if (c->z) { rc_f_00004000(c); return; }\n\
             L_100a: { rc_call(c, c->r[3]); return; }\n\
             L_100c: { rc_f_0000100c(c); return; }\n\
             L_100e: { rc_call(c, 0x100fu); return; }\n\
             L_1010: { c->r[14] = 0x1015u; rc_import(c, 0x22a970u, 0u); RC_AFTER_CALL(); }",
        );
        assert_eq!(
            b.refs,
            [
                (0x1000, 0x2000, Kind::Call),
                (0x1004, 0x3000, Kind::Call),
                (0x1008, 0x4000, Kind::Jump),
                (0x100c, 0x100c, Kind::RunsOn),
                (0x100e, 0x100e, Kind::PastEnd)
            ]
        );
        assert_eq!(b.imports, [(0x1010, 0x22a970)]);
        assert_eq!(b.insns.len(), 7);
        assert!(b.consts.is_empty(), "return addresses are no pointers");
    }

    #[test]
    fn end_behind_two_opposite_jumps() {
        let end = "L_1008: { rc_call(c, 0x1008u); return; }";
        let two = "L_1000: if (!c->z) { { rc_f_00002000(c); RC_AFTER_CALL(); } return; }\n\
                   L_1004: if (c->z) { { rc_f_00003000(c); RC_AFTER_CALL(); } return; }\n";
        assert_eq!(one(&format!("{two}{end}")).refs.len(), 2);
        // A jump that lands behind them, other flags, or only one of them.
        assert_eq!(one(&format!("L_0ffc: if (c->c) {{ goto L_1008; }}\n{two}{end}")).refs.len(), 3);
        assert_eq!(one(&format!("{}{end}", two.replace("!c->z", "!c->c"))).refs.len(), 3);
        assert_eq!(one(&format!("{}{end}", two.lines().next().unwrap().to_owned() + "\n")).refs.len(), 2);
    }

    #[test]
    fn switch_cases_outside() {
        let b = one(
            "L_1000: switch (c->r[3]) { case 0: goto L_1010; case 1: rc_call(c, 0x2001u); return; default: rc_call(c, 0x2005u); return; }\n\
             L_1004: switch (c->r[3] << 4) { case 0x0u: goto L_1010; default: rc_call(c, 0x100cu + (c->r[3] << 4)); return; }",
        );
        assert_eq!(b.refs, [(0x1000, 0x2000, Kind::Switch), (0x1000, 0x2004, Kind::Switch)]);
    }

    #[test]
    fn addresses_built_from_pc() {
        let b = one(
            "L_1000: c->r[4] = 0x500u; /* literal */\n\
             L_1002: { uint32_t m = 0x1006u; uint32_t op2 = m; uint32_t sc = c->c; uint32_t n_ = c->r[4]; uint32_t res = rc_add(c, n_, op2, 0, 0); c->r[4] = res; }\n\
             L_1004: { uint32_t m = c->r[4]; uint32_t op2 = m; uint32_t sc = c->c; uint32_t res = op2; c->r[5] = res; }\n\
             L_1006: { uint32_t op2 = 0x10u; uint32_t sc = c->c; uint32_t n_ = c->r[5]; uint32_t res = rc_add(c, n_, op2, 0, 1); c->r[0] = res; }\n\
             L_1008: { uint32_t ea = c->r[4] + 0x0u; uint32_t v = rc_rd32(c, ea); c->r[4] = v; }\n\
             L_100a: { uint32_t op2 = 0x10u; uint32_t sc = c->c; uint32_t n_ = c->r[4]; uint32_t res = rc_add(c, n_, op2, 0, 1); c->r[0] = res; }",
        );
        assert_eq!(b.consts, [(0x1000, 0x500), (0x1002, 0x1506), (0x1006, 0x1516)]);
        assert_eq!(b.loads, [(0x1008, 0x1506)]);
    }

    #[test]
    fn table_and_stubs() {
        let (t, m) = parse_table("void rc_f_00001000(Cpu *c);\nvoid rc_f_00001000(Cpu *c) { rc_miss(c, 0x1000u); }\nconst RcEntry rc_table[] = {\n  {0x2000u, rc_f_00002000},\n  {0, 0},\n};\n");
        assert_eq!((t, m), (vec![0x2000], vec![0x1000]));
    }
}
