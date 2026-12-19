//! Driving a test run by hand: `--control=FILE` (with `--hidden --mute`).
//!
//! Every input pass reads the lines added to FILE since the last one and does
//! them, so a long run can be steered step by step (append a line, look at
//! the answer in the log) instead of scripting frame numbers that drift:
//!
//! | Line | What it does |
//! |---|---|
//! | `key DELAY FRAMES NAME` | as `--key`, from DELAY frames from now, held FRAMES |
//! | `shot FILE.bmp [DELAY]` | saves the window's picture |
//! | `peek ADDR [WORDS]` | prints memory words (hex) |
//! | `poke ADDR VALUE` | writes a word (hex) |
//! | `poke16 ADDR VALUE`, `poke8 ADDR VALUE` | a half word, a byte |
//! | `dump FILE` | as `--dump` |
//! | `trace ADDR,...` | logs calls of these game functions from now on |
//! | `cov FILE` | the game functions that ran since the last `cov` |
//! | `unlock N` | the game unlocks its achievement N (1-36, achievements.rs) |
//! | `quit` | ends the run |

use crate::Host;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static FILE: OnceLock<PathBuf> = OnceLock::new();
static READ: Mutex<usize> = Mutex::new(0);
/// Screenshots asked for: (frame, file).
static SHOTS: Mutex<Vec<(u64, PathBuf)>> = Mutex::new(Vec::new());

pub fn init(args: &mut Vec<String>) {
    if let Some(p) = args.iter().find_map(|a| a.strip_prefix("--control=")) {
        let _ = FILE.set(PathBuf::from(p));
    }
    args.retain(|a| !a.starts_with("--control="));
}

fn hex(v: &str) -> Option<u32> {
    u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()
}

/// Reads and does the new lines; called on every input pass.
pub fn pump(h: &mut Host, frame: u64) {
    let Some(file) = FILE.get() else { return };
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let mut at = READ.lock().unwrap();
    let Some(new) = text.get(*at..) else { return };
    // Whole lines only (the writer may be in the middle of one).
    let Some(end) = new.rfind('\n') else { return };
    *at += end + 1;
    for line in new[..end].lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        println!("ctl f{frame}: {line}");
        match w.as_slice() {
            ["key", delay, frames, name @ ..] => {
                if let (Ok(d), Ok(n)) = (delay.parse::<u64>(), frames.parse::<u64>()) {
                    crate::input::add_key(frame + d, frame + d + n, &name.join(" "));
                }
            }
            ["shot", p, rest @ ..] => {
                let d: u64 = rest.first().and_then(|v| v.parse().ok()).unwrap_or(2);
                SHOTS.lock().unwrap().push((frame + d.max(2), PathBuf::from(p)));
            }
            ["peek", a, rest @ ..] => {
                let n: u32 = rest.first().and_then(|v| v.parse().ok()).unwrap_or(1);
                if let Some(a) = hex(a) {
                    for row in 0..n.div_ceil(8) {
                        let v: Vec<String> = (row * 8..n.min(row * 8 + 8)).map(|i| format!("{:08x}", h.rd32(a + i * 4))).collect();
                        println!("  {:08x}: {}", a + row * 32, v.join(" "));
                    }
                }
            }
            [op @ ("poke" | "poke16" | "poke8"), a, v] => {
                if let (Some(a), Some(v)) = (hex(a), hex(v)) {
                    match *op {
                        "poke" => h.wr32(a, v),
                        "poke16" => h.wr32(a & !3, (h.rd32(a & !3) & !(0xffff << ((a & 2) * 8))) | (v & 0xffff) << ((a & 2) * 8)),
                        _ => h.wr8(a, v as u8),
                    }
                }
            }
            ["dump", p] => crate::dump_memory(&PathBuf::from(p)),
            ["trace", list] => crate::trace_more(&list.split(',').filter_map(hex).collect::<Vec<_>>()),
            ["cov", p] => crate::coverage_window(&PathBuf::from(p)),
            ["unlock", n] => crate::achievements::unlock(n.parse().unwrap_or(0)),
            ["quit"] => h.ui.max_frames = Some(frame + 1),
            [] => {}
            _ => println!("ctl: ?"),
        }
    }
}

/// A `shot` is due at frame `next`.
pub fn wants(next: u64) -> bool {
    SHOTS.lock().unwrap().iter().any(|s| s.0 == next)
}

/// The shots due at `frame` (then forgotten).
pub fn due(frame: u64) -> Vec<PathBuf> {
    let mut s = SHOTS.lock().unwrap();
    let out = s.iter().filter(|e| e.0 == frame).map(|e| e.1.clone()).collect();
    s.retain(|e| e.0 > frame);
    out
}
