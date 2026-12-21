//! Native LZMA decoding for the Airplay loader's `LzmaDec_DecodeReal`.
//!
//! Level loads (Continue, chapter changes, Load Game) unpack ~11.5 MB with the
//! LZMA SDK's decoder that the Airplay loader links (`LzmaDec.o`, symbols in
//! the binary). Recompiled, its inner loop decodes ~6 MB/s: 1.8 s of the
//! Continue load. `LzmaDec_DecodeReal` is the SDK's inner loop and a pure
//! function of the decoder state (`CLzmaDec`, 32-bit layout below), the
//! probabilities, the window and the input; this is the same algorithm
//! (LZMA SDK `LzmaDec.c`, public domain) on guest memory. Everything around it
//! (`LzmaDec_DecodeToDic`, the stream reader) stays the game's; `LzmaDec_TryDummy`,
//! asked near the end of every 1 KB input chunk (~230 k calls a Continue), is
//! done here too. Measured 2026-12-20: the Continue load frame 1.9 s -> 1.0 s,
//! chapter loads 1.6 s -> 0.8 s; the decoder itself is as fast as liblzma.
//!
//! RED_LZMA=game runs the game's own decoder (timings);
//! RED_LZMA=check runs both on every call and compares all they write.

use crate::Cpu;

/// `_LzmaDec_DecodeReal(CLzmaDec *p, SizeT limit, const Byte *bufLimit)`,
/// called by `LzmaDec_DecodeToDic` (0x2223e8) at 0x2225ec and 0x2228f0.
pub const DECODE_REAL: u32 = 0x220fe4;
/// `_LzmaDec_TryDummy(const CLzmaDec *p, const Byte *buf, SizeT inSize)`,
/// called by `LzmaDec_DecodeToDic` at 0x222a4c and 0x222aa0.
pub const TRY_DUMMY: u32 = 0x221d78;

pub fn hooks() -> [u32; 2] {
    [DECODE_REAL, TRY_DUMMY]
}

// CLzmaDec (32-bit): prop {lc, lp, pb, dicSize}, then the fields below.
const P_LC: u32 = 0x00;
const P_LP: u32 = 0x04;
const P_PB: u32 = 0x08;
const P_PROBS: u32 = 0x10;
const P_DIC: u32 = 0x14;
const P_BUF: u32 = 0x18;
const P_RANGE: u32 = 0x1c;
const P_CODE: u32 = 0x20;
const P_DICPOS: u32 = 0x24;
const P_DICBUFSIZE: u32 = 0x28;
const P_PROCESSED: u32 = 0x2c;
const P_CHECKDICSIZE: u32 = 0x30;
const P_STATE: u32 = 0x34;
const P_REPS: u32 = 0x38;
const P_REMAINLEN: u32 = 0x48;
/// Size of CLzmaDec up to the end of tempBuf (20 bytes at 0x5c).
const P_SIZE: u32 = 0x70;

const TOP: u32 = 1 << 24;
const BITS: u32 = 11;
const TOTAL: u32 = 1 << BITS;
const MOVE: u32 = 5;

const NUM_STATES: u32 = 12;
const LIT_STATES: u32 = 7;
const IS_MATCH: u32 = 0;
const IS_REP: u32 = 192;
const IS_REP_G0: u32 = 204;
const IS_REP_G1: u32 = 216;
const IS_REP_G2: u32 = 228;
const IS_REP0_LONG: u32 = 240;
const POS_SLOT: u32 = 432;
const SPEC_POS: u32 = 688;
const ALIGN: u32 = 802;
const LEN_CODER: u32 = 818;
const REP_LEN_CODER: u32 = 1332;
const LITERAL: u32 = 1846;
const LIT_SIZE: u32 = 0x300;
const LEN_CHOICE2: u32 = 1;
const LEN_LOW: u32 = 2;
const LEN_MID: u32 = LEN_LOW + (16 << 3);
const LEN_HIGH: u32 = LEN_MID + (16 << 3);
const MATCH_SPEC_LEN_START: u32 = 2 + 8 + 8 + 256;

/// What the hook does, from RED_LZMA (read once).
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Native,
    Game,
    Check,
}

fn mode() -> Mode {
    static M: std::sync::OnceLock<Mode> = std::sync::OnceLock::new();
    *M.get_or_init(|| match std::env::var("RED_LZMA").as_deref() {
        Ok("game") => Mode::Game,
        Ok("check") => Mode::Check,
        _ => Mode::Native,
    })
}

/// RED_LZMA=check: calls compared, bytes of window output compared, mismatches.
static CHECK: std::sync::Mutex<(u64, u64, u64)> = std::sync::Mutex::new((0, 0, 0));
/// RED_LZMA=check, TryDummy: calls compared, mismatches.
static CHECK_DUMMY: std::sync::Mutex<(u64, u64)> = std::sync::Mutex::new((0, 0));
/// Set while the game's own decoder runs for a check (the hook lets it run).
static IN_GAME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Some(1) with the result in r0 when the call was done here.
pub fn on_enter(c: &mut Cpu, addr: u32) -> Option<i32> {
    if addr == TRY_DUMMY {
        return match mode() {
            Mode::Game => None,
            Mode::Native => {
                c.r[0] = unsafe { try_dummy(c.m, c.r[0], c.r[1], c.r[2]) };
                Some(1)
            }
            Mode::Check if IN_GAME.load(std::sync::atomic::Ordering::Relaxed) => None,
            Mode::Check => Some(check_dummy(c)),
        };
    }
    if addr != DECODE_REAL {
        return None;
    }
    match mode() {
        Mode::Game => None,
        Mode::Native => {
            c.r[0] = unsafe { decode_real(c.m, c.r[0], c.r[1], c.r[2]) };
            Some(1)
        }
        Mode::Check => {
            if IN_GAME.load(std::sync::atomic::Ordering::Relaxed) {
                return None;
            }
            Some(check(c))
        }
    }
}

/// One line for the end-of-run report (check mode only).
pub fn report() -> Option<String> {
    (mode() == Mode::Check).then(|| {
        let (n, bytes, bad) = *CHECK.lock().unwrap();
        let (dn, dbad) = *CHECK_DUMMY.lock().unwrap();
        format!("lzma check: {n} DecodeReal calls compared, {bytes} bytes decoded, {bad} differed; {dn} TryDummy calls compared, {dbad} differed")
    })
}

/// Guest memory a call can write: the state, the probabilities and the
/// window from dicPos to limit.
fn snapshot(m: *mut u8, p: u32, limit: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    unsafe {
        let rd = |a: u32| (m.add(a as usize) as *const u32).read_unaligned();
        let lc = rd(p + P_LC);
        let lp = rd(p + P_LP);
        let n_probs = (LITERAL + (LIT_SIZE << (lc + lp))) as usize;
        let probs = rd(p + P_PROBS);
        let dic = rd(p + P_DIC);
        let pos = rd(p + P_DICPOS);
        let st = std::slice::from_raw_parts(m.add(p as usize), P_SIZE as usize).to_vec();
        let pr = std::slice::from_raw_parts(m.add(probs as usize), n_probs * 2).to_vec();
        let d = if limit > pos { std::slice::from_raw_parts(m.add((dic + pos) as usize), (limit - pos) as usize).to_vec() } else { Vec::new() };
        (st, pr, d)
    }
}

fn restore(m: *mut u8, p: u32, limit: u32, s: &(Vec<u8>, Vec<u8>, Vec<u8>)) {
    unsafe {
        let rd = |a: u32| (m.add(a as usize) as *const u32).read_unaligned();
        // The state first: probs / dic / dicPos are read from it.
        std::ptr::copy_nonoverlapping(s.0.as_ptr(), m.add(p as usize), s.0.len());
        let probs = rd(p + P_PROBS);
        let dic = rd(p + P_DIC);
        let pos = rd(p + P_DICPOS);
        std::ptr::copy_nonoverlapping(s.1.as_ptr(), m.add(probs as usize), s.1.len());
        if limit > pos {
            std::ptr::copy_nonoverlapping(s.2.as_ptr(), m.add((dic + pos) as usize), s.2.len());
        }
    }
}

/// TryDummy: the game's answer and ours, and that ours wrote nothing.
fn check_dummy(c: &mut Cpu) -> i32 {
    let (p, buf, size) = (c.r[0], c.r[1], c.r[2]);
    let saved = c.r;
    IN_GAME.store(true, std::sync::atomic::Ordering::Relaxed);
    let game_r0 = crate::guest_call(c, TRY_DUMMY, &[p, buf, size]);
    IN_GAME.store(false, std::sync::atomic::Ordering::Relaxed);
    c.r = saved;
    let ours_r0 = unsafe { try_dummy(c.m, p, buf, size) };
    let mut k = CHECK_DUMMY.lock().unwrap();
    k.0 += 1;
    if game_r0 != ours_r0 {
        k.1 += 1;
        if k.1 <= 20 {
            println!("lzma check: TryDummy call {} differs: game {game_r0} ours {ours_r0} (p {p:#x} buf {buf:#x} size {size})", k.0);
        }
    }
    c.r[0] = ours_r0;
    1
}

/// Runs the game's decoder, keeps what it wrote, puts the memory back, runs
/// ours and compares. Ours stays in memory (the same when they agree).
fn check(c: &mut Cpu) -> i32 {
    let (p, limit, buf_limit) = (c.r[0], c.r[1], c.r[2]);
    let m = c.m;
    let before = snapshot(m, p, limit);
    let saved = c.r;
    IN_GAME.store(true, std::sync::atomic::Ordering::Relaxed);
    let game_r0 = crate::guest_call(c, DECODE_REAL, &[p, limit, buf_limit]);
    IN_GAME.store(false, std::sync::atomic::Ordering::Relaxed);
    c.r = saved;
    let game = snapshot(m, p, limit);
    restore(m, p, limit, &before);
    let ours_r0 = unsafe { decode_real(m, p, limit, buf_limit) };
    let ours = snapshot(m, p, limit);
    let mut k = CHECK.lock().unwrap();
    k.0 += 1;
    let pos0 = u32::from_le_bytes(before.0[P_DICPOS as usize..][..4].try_into().unwrap());
    let pos1 = u32::from_le_bytes(ours.0[P_DICPOS as usize..][..4].try_into().unwrap());
    k.1 += pos1.saturating_sub(pos0) as u64;
    // On an error the SDK returns without writing the state back: compare
    // only what both wrote.
    let same = game_r0 == ours_r0 && game.0 == ours.0 && game.1 == ours.1 && game.2 == ours.2;
    if !same {
        k.2 += 1;
        if k.2 <= 20 {
            let first = |a: &[u8], b: &[u8]| a.iter().zip(b).position(|(x, y)| x != y);
            println!(
                "lzma check: call {} differs: r0 game {game_r0} ours {ours_r0}; state at {:?}, probs at {:?}, window at {:?} (p {p:#x} limit {limit:#x} bufLimit {buf_limit:#x})",
                k.0,
                first(&game.0, &ours.0),
                first(&game.1, &ours.1),
                first(&game.2, &ours.2)
            );
        }
    }
    c.r[0] = ours_r0;
    1
}

/// `LzmaDec_DecodeReal` on guest memory `m`: decodes from p->buf until
/// dicPos reaches `limit` or the input reaches `buf_limit` (both guest
/// addresses / offsets, as the game passes them). 0 = SZ_OK, 1 = SZ_ERROR_DATA
/// (state not written back, as in the SDK).
///
/// # Safety
/// `m` is the 4 GiB guest block; `p` points to a CLzmaDec the game set up.
pub unsafe fn decode_real(m: *mut u8, p: u32, limit: u32, buf_limit: u32) -> u32 {
    let g = |a: u32| m.add(a as usize);
    let rd = |a: u32| (g(a) as *const u32).read_unaligned();
    let wr = |a: u32, v: u32| (g(a) as *mut u32).write_unaligned(v);

    let probs = g(rd(p + P_PROBS)) as *mut u16;
    let mut state = rd(p + P_STATE);
    let mut rep0 = rd(p + P_REPS);
    let mut rep1 = rd(p + P_REPS + 4);
    let mut rep2 = rd(p + P_REPS + 8);
    let mut rep3 = rd(p + P_REPS + 12);
    let pb_mask = (1u32 << rd(p + P_PB)).wrapping_sub(1);
    let lp_mask = (1u32 << rd(p + P_LP)).wrapping_sub(1);
    let lc = rd(p + P_LC);

    let dic = g(rd(p + P_DIC));
    let dic_buf_size = rd(p + P_DICBUFSIZE);
    let mut dic_pos = rd(p + P_DICPOS);
    let mut processed_pos = rd(p + P_PROCESSED);
    let check_dic_size = rd(p + P_CHECKDICSIZE);
    let mut len: u32 = 0;

    let mut buf = rd(p + P_BUF);
    let mut range = rd(p + P_RANGE);
    let mut code = rd(p + P_CODE);

    // Probabilities: index from `probs`.
    let pr = |i: u32| probs.add(i as usize);
    macro_rules! normalize {
        () => {
            if range < TOP {
                range <<= 8;
                code = (code << 8) | *g(buf) as u32;
                buf = buf.wrapping_add(1);
            }
        };
    }
    // Decodes one bit with probability at index `i`: true = 1.
    macro_rules! bit {
        ($i:expr) => {{
            let pp = pr($i);
            let ttt = pp.read_unaligned() as u32;
            normalize!();
            let bound = (range >> BITS) * ttt;
            if code < bound {
                range = bound;
                pp.write_unaligned((ttt + ((TOTAL - ttt) >> MOVE)) as u16);
                false
            } else {
                range -= bound;
                code -= bound;
                pp.write_unaligned((ttt - (ttt >> MOVE)) as u16);
                true
            }
        }};
    }
    macro_rules! tree {
        ($base:expr, $limit:expr) => {{
            let base = $base;
            let mut i: u32 = 1;
            loop {
                i = (i << 1) | bit!(base + i) as u32;
                if i >= $limit {
                    break;
                }
            }
            i - $limit
        }};
    }

    'outer: loop {
        let pos_state = processed_pos & pb_mask;
        'step: {
            if !bit!(IS_MATCH + (state << 4) + pos_state) {
                // Literal.
                let mut prob = LITERAL;
                if check_dic_size != 0 || processed_pos != 0 {
                    let prev = *dic.add((if dic_pos == 0 { dic_buf_size } else { dic_pos }) as usize - 1) as u32;
                    prob += LIT_SIZE * (((processed_pos & lp_mask) << lc) + (prev >> (8 - lc)));
                }
                let mut symbol: u32 = 1;
                if state < LIT_STATES {
                    state -= if state < 4 { state } else { 3 };
                    while symbol < 0x100 {
                        symbol = (symbol << 1) | bit!(prob + symbol) as u32;
                    }
                } else {
                    let mut match_byte = *dic.add(dic_pos.wrapping_sub(rep0).wrapping_add(if dic_pos < rep0 { dic_buf_size } else { 0 }) as usize) as u32;
                    let mut offs: u32 = 0x100;
                    state -= if state < 10 { 3 } else { 6 };
                    while symbol < 0x100 {
                        match_byte <<= 1;
                        let b = match_byte & offs;
                        if bit!(prob + offs + b + symbol) {
                            symbol = (symbol << 1) + 1;
                            offs &= b;
                        } else {
                            symbol <<= 1;
                            offs &= !b;
                        }
                    }
                }
                *dic.add(dic_pos as usize) = symbol as u8;
                dic_pos += 1;
                processed_pos = processed_pos.wrapping_add(1);
                break 'step;
            }
            let lenp;
            if !bit!(IS_REP + state) {
                state += NUM_STATES;
                lenp = LEN_CODER;
            } else {
                if check_dic_size == 0 && processed_pos == 0 {
                    return 1;
                }
                if !bit!(IS_REP_G0 + state) {
                    if !bit!(IS_REP0_LONG + (state << 4) + pos_state) {
                        // Short rep: one byte from rep0.
                        *dic.add(dic_pos as usize) = *dic.add(dic_pos.wrapping_sub(rep0).wrapping_add(if dic_pos < rep0 { dic_buf_size } else { 0 }) as usize);
                        dic_pos += 1;
                        processed_pos = processed_pos.wrapping_add(1);
                        state = if state < LIT_STATES { 9 } else { 11 };
                        break 'step;
                    }
                } else {
                    let distance;
                    if !bit!(IS_REP_G1 + state) {
                        distance = rep1;
                    } else {
                        if !bit!(IS_REP_G2 + state) {
                            distance = rep2;
                        } else {
                            distance = rep3;
                            rep3 = rep2;
                        }
                        rep2 = rep1;
                    }
                    rep1 = rep0;
                    rep0 = distance;
                }
                state = if state < LIT_STATES { 8 } else { 11 };
                lenp = REP_LEN_CODER;
            }
            // Length.
            {
                let (base, lim, offset);
                if !bit!(lenp) {
                    base = lenp + LEN_LOW + (pos_state << 3);
                    offset = 0;
                    lim = 1 << 3;
                } else if !bit!(lenp + LEN_CHOICE2) {
                    base = lenp + LEN_MID + (pos_state << 3);
                    offset = 8;
                    lim = 1 << 3;
                } else {
                    base = lenp + LEN_HIGH;
                    offset = 16;
                    lim = 1 << 8;
                }
                len = tree!(base, lim) + offset;
            }
            if state >= NUM_STATES {
                let slot_base = POS_SLOT + ((if len < 4 { len } else { 3 }) << 6);
                let mut distance = tree!(slot_base, 64u32);
                if distance >= 4 {
                    let pos_slot = distance;
                    let mut num_direct = (distance >> 1) - 1;
                    distance = 2 | (distance & 1);
                    if pos_slot < 14 {
                        distance <<= num_direct;
                        let base = SPEC_POS + distance - pos_slot - 1;
                        let mut mask = 1u32;
                        let mut i = 1u32;
                        loop {
                            if bit!(base + i) {
                                i = (i << 1) + 1;
                                distance |= mask;
                            } else {
                                i <<= 1;
                            }
                            mask <<= 1;
                            num_direct -= 1;
                            if num_direct == 0 {
                                break;
                            }
                        }
                    } else {
                        num_direct -= 4;
                        loop {
                            normalize!();
                            range >>= 1;
                            code = code.wrapping_sub(range);
                            let t = 0u32.wrapping_sub(code >> 31);
                            distance = (distance << 1).wrapping_add(t.wrapping_add(1));
                            code = code.wrapping_add(range & t);
                            num_direct -= 1;
                            if num_direct == 0 {
                                break;
                            }
                        }
                        distance <<= 4;
                        let mut i = 1u32;
                        for k in 0..4 {
                            if bit!(ALIGN + i) {
                                i = (i << 1) + 1;
                                distance |= 1 << k;
                            } else {
                                i <<= 1;
                            }
                        }
                        if distance == 0xFFFF_FFFF {
                            // End marker.
                            len += MATCH_SPEC_LEN_START;
                            state -= NUM_STATES;
                            break 'outer;
                        }
                    }
                }
                rep3 = rep2;
                rep2 = rep1;
                rep1 = rep0;
                rep0 = distance.wrapping_add(1);
                if check_dic_size == 0 {
                    if distance >= processed_pos {
                        return 1;
                    }
                } else if distance >= check_dic_size {
                    return 1;
                }
                state = if state < NUM_STATES + LIT_STATES { LIT_STATES } else { LIT_STATES + 3 };
            }
            len += 2;
            if limit == dic_pos {
                return 1;
            }
            let rem = limit - dic_pos;
            let mut cur = if rem < len { rem } else { len };
            let mut pos = dic_pos.wrapping_sub(rep0).wrapping_add(if dic_pos < rep0 { dic_buf_size } else { 0 });
            processed_pos = processed_pos.wrapping_add(cur);
            len -= cur;
            if pos.wrapping_add(cur) <= dic_buf_size && (rep0 >= cur || pos > dic_pos) {
                // A forward copy that a memmove gives the same bytes for.
                std::ptr::copy(dic.add(pos as usize), dic.add(dic_pos as usize), cur as usize);
                dic_pos += cur;
            } else if pos.wrapping_add(cur) <= dic_buf_size {
                // Byte by byte: the source runs into what is being written (rep0 < len).
                let d = dic.add(dic_pos as usize);
                let s = dic.add(pos as usize);
                for k in 0..cur as usize {
                    *d.add(k) = *s.add(k);
                }
                dic_pos += cur;
            } else {
                loop {
                    *dic.add(dic_pos as usize) = *dic.add(pos as usize);
                    dic_pos += 1;
                    pos += 1;
                    if pos == dic_buf_size {
                        pos = 0;
                    }
                    cur -= 1;
                    if cur == 0 {
                        break;
                    }
                }
            }
        }
        if !(dic_pos < limit && buf < buf_limit) {
            break;
        }
    }
    normalize!();
    wr(p + P_BUF, buf);
    wr(p + P_RANGE, range);
    wr(p + P_CODE, code);
    wr(p + P_REMAINLEN, len);
    wr(p + P_DICPOS, dic_pos);
    wr(p + P_PROCESSED, processed_pos);
    wr(p + P_REPS, rep0);
    wr(p + P_REPS + 4, rep1);
    wr(p + P_REPS + 8, rep2);
    wr(p + P_REPS + 12, rep3);
    wr(p + P_STATE, state);
    0
}

/// `LzmaDec_TryDummy(const CLzmaDec *p, const Byte *buf, SizeT inSize)`:
/// whether the input holds one whole symbol (DecodeToDic asks it near the end
/// of each input chunk). Writes nothing. 0 = not enough input, 1 = literal,
/// 2 = match, 3 = rep.
///
/// # Safety
/// As [`decode_real`].
// The last normalize only checks that the input lasts.
#[allow(unused_assignments)]
pub unsafe fn try_dummy(m: *mut u8, p: u32, buf_in: u32, in_size: u32) -> u32 {
    let g = |a: u32| m.add(a as usize);
    let rd = |a: u32| (g(a) as *const u32).read_unaligned();
    let mut range = rd(p + P_RANGE);
    let mut code = rd(p + P_CODE);
    let mut buf = buf_in;
    let buf_limit = buf_in.wrapping_add(in_size);
    let probs = g(rd(p + P_PROBS)) as *const u16;
    let mut state = rd(p + P_STATE);
    let processed_pos = rd(p + P_PROCESSED);
    let pos_state = processed_pos & (1u32 << rd(p + P_PB)).wrapping_sub(1);
    let res;

    macro_rules! normalize {
        () => {
            if range < TOP {
                if buf >= buf_limit {
                    return 0;
                }
                range <<= 8;
                code = (code << 8) | *g(buf) as u32;
                buf = buf.wrapping_add(1);
            }
        };
    }
    macro_rules! bit {
        ($i:expr) => {{
            let ttt = probs.add(($i) as usize).read_unaligned() as u32;
            normalize!();
            let bound = (range >> BITS) * ttt;
            if code < bound {
                range = bound;
                false
            } else {
                range -= bound;
                code -= bound;
                true
            }
        }};
    }
    macro_rules! tree {
        ($base:expr, $limit:expr) => {{
            let base = $base;
            let mut i: u32 = 1;
            loop {
                i = (i << 1) | bit!(base + i) as u32;
                if i >= $limit {
                    break;
                }
            }
            i - $limit
        }};
    }

    if !bit!(IS_MATCH + (state << 4) + pos_state) {
        let mut prob = LITERAL;
        let (dic, dic_pos, dic_buf_size) = (rd(p + P_DIC), rd(p + P_DICPOS), rd(p + P_DICBUFSIZE));
        if rd(p + P_CHECKDICSIZE) != 0 || processed_pos != 0 {
            let lc = rd(p + P_LC);
            let prev = *g(dic + (if dic_pos == 0 { dic_buf_size } else { dic_pos }) - 1) as u32;
            prob += LIT_SIZE * (((processed_pos & (1u32 << rd(p + P_LP)).wrapping_sub(1)) << lc) + (prev >> (8 - lc)));
        }
        let mut symbol: u32 = 1;
        if state < LIT_STATES {
            while symbol < 0x100 {
                symbol = (symbol << 1) | bit!(prob + symbol) as u32;
            }
        } else {
            let rep0 = rd(p + P_REPS);
            let mut match_byte = *g(dic + dic_pos.wrapping_sub(rep0).wrapping_add(if dic_pos < rep0 { dic_buf_size } else { 0 })) as u32;
            let mut offs: u32 = 0x100;
            while symbol < 0x100 {
                match_byte <<= 1;
                let b = match_byte & offs;
                if bit!(prob + offs + b + symbol) {
                    symbol = (symbol << 1) + 1;
                    offs &= b;
                } else {
                    symbol <<= 1;
                    offs &= !b;
                }
            }
        }
        res = 1;
    } else {
        let lenp;
        if !bit!(IS_REP + state) {
            state = 0;
            lenp = LEN_CODER;
            res = 2;
        } else {
            res = 3;
            if !bit!(IS_REP_G0 + state) {
                if !bit!(IS_REP0_LONG + (state << 4) + pos_state) {
                    normalize!();
                    return 3;
                }
            } else if bit!(IS_REP_G1 + state) {
                bit!(IS_REP_G2 + state);
            }
            state = NUM_STATES;
            lenp = REP_LEN_CODER;
        }
        let len;
        {
            let (base, lim, offset);
            if !bit!(lenp) {
                base = lenp + LEN_LOW + (pos_state << 3);
                offset = 0;
                lim = 1 << 3;
            } else if !bit!(lenp + LEN_CHOICE2) {
                base = lenp + LEN_MID + (pos_state << 3);
                offset = 8;
                lim = 1 << 3;
            } else {
                base = lenp + LEN_HIGH;
                offset = 16;
                lim = 1 << 8;
            }
            len = tree!(base, lim) + offset;
        }
        if state < 4 {
            let slot_base = POS_SLOT + ((if len < 4 { len } else { 3 }) << 6);
            let pos_slot = tree!(slot_base, 64u32);
            if pos_slot >= 4 {
                let mut num_direct = (pos_slot >> 1) - 1;
                let prob;
                if pos_slot < 14 {
                    prob = SPEC_POS + ((2 | (pos_slot & 1)) << num_direct) - pos_slot - 1;
                } else {
                    num_direct -= 4;
                    loop {
                        normalize!();
                        range >>= 1;
                        code = code.wrapping_sub(range & ((code.wrapping_sub(range) >> 31).wrapping_sub(1)));
                        num_direct -= 1;
                        if num_direct == 0 {
                            break;
                        }
                    }
                    prob = ALIGN;
                    num_direct = 4;
                }
                let mut i = 1u32;
                loop {
                    i = (i << 1) | bit!(prob + i) as u32;
                    num_direct -= 1;
                    if num_direct == 0 {
                        break;
                    }
                }
            }
        }
    }
    normalize!();
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes a whole `.lzma` (LZMA-alone) file with `decode_real` the way
    /// the SDK's DecodeToDic starts a stream, in a block standing in for
    /// guest memory. Returns the output.
    fn decode_file(f: &[u8], out_len: usize) -> Vec<u8> {
        let (props, dic_size) = (f[0] as u32, u32::from_le_bytes(f[1..5].try_into().unwrap()));
        let (lc, lp, pb) = (props % 9, (props / 9) % 5, props / 45);
        let data = &f[13..];
        let n_probs = (LITERAL + (LIT_SIZE << (lc + lp))) as usize;
        // Layout: state at 0x100, probs, input (+20 spare bytes), output.
        let p = 0x100u32;
        let probs = 0x200u32;
        let input = probs + (n_probs as u32) * 2 + 0x100;
        let output = input + data.len() as u32 + 0x100;
        let mut mem = vec![0u8; output as usize + out_len + 0x100];
        mem[input as usize..][..data.len()].copy_from_slice(data);
        for k in 0..n_probs {
            mem[probs as usize + 2 * k..][..2].copy_from_slice(&1024u16.to_le_bytes());
        }
        let code = u32::from_be_bytes(data[1..5].try_into().unwrap());
        let mut set = |o: u32, v: u32| mem[(p + o) as usize..][..4].copy_from_slice(&v.to_le_bytes());
        for (o, v) in [
            (P_LC, lc),
            (P_LP, lp),
            (P_PB, pb),
            (0x0c, dic_size),
            (P_PROBS, probs),
            (P_DIC, output),
            (P_BUF, input + 5),
            (P_RANGE, 0xFFFF_FFFF),
            (P_CODE, code),
            (P_DICPOS, 0),
            (P_DICBUFSIZE, out_len as u32),
            (P_PROCESSED, 0),
            (P_CHECKDICSIZE, 0),
            (P_STATE, 0),
            (P_REPS, 1),
            (P_REPS + 4, 1),
            (P_REPS + 8, 1),
            (P_REPS + 12, 1),
        ] {
            set(o, v);
        }
        let m = mem.as_mut_ptr();
        let r = unsafe { decode_real(m, p, out_len as u32, input + data.len() as u32) };
        assert_eq!(r, 0);
        let rd = |o: u32| u32::from_le_bytes(mem[(p + o) as usize..][..4].try_into().unwrap());
        assert_eq!(rd(P_DICPOS) as usize, out_len, "stopped early");
        mem[output as usize..][..out_len].to_vec()
    }

    /// The text `lzma_test.lzma` was made from (Python's lzma, FORMAT_ALONE,
    /// lc 3 lp 0 pb 2, end marker).
    fn sample_text() -> Vec<u8> {
        let mut s = String::new();
        let mut x: u32 = 12345;
        for i in 0..400 {
            x = x.wrapping_mul(1103515245).wrapping_add(12345) & 0x7fff_ffff;
            let ch = b"abcdefgh"[(x % 8) as usize] as char;
            s += &format!("line {i} value {} {}\n", x % 1000, ch.to_string().repeat((x % 5) as usize));
        }
        s.into_bytes()
    }

    #[test]
    fn decodes_a_stream() {
        let want = sample_text();
        let got = decode_file(include_bytes!("lzma_test.lzma"), want.len());
        assert!(got == want, "decoded bytes differ");
    }

    /// RED_LZMA_BENCH=<file.lzma>,<size>: decode speed (cargo test --release
    /// -- --nocapture bench).
    #[test]
    fn bench() {
        let Ok(v) = std::env::var("RED_LZMA_BENCH") else { return };
        let (f, n) = v.split_once(',').unwrap();
        let data = std::fs::read(f).unwrap();
        let n: usize = n.parse().unwrap();
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let out = decode_file(&data, n);
            println!("{} bytes in {:.1} ms", out.len(), t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
