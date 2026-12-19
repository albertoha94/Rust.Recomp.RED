//! Frame times (2026-12-17): a short summary at the end of a run, so a
//! report of "it stutters" comes with numbers. Every presented frame adds
//! its time since the last one; a frame over HITCH also keeps what happened
//! in it: textures made (and the time they took, enlarging included), file
//! bytes read, the port's own present, and whether it was gameplay.
//!
//! Cheap: a few atomics per texture or read, one Vec push per frame
//! (4 bytes; an hour at 60 fps is under 1 MB).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// A frame longer than this is a hitch (ms).
pub const HITCH: f32 = 25.0;
/// Hitches kept with their details (the count goes on).
const KEEP: usize = 400;

static TEX_COUNT: AtomicU64 = AtomicU64::new(0);
static TEX_NANOS: AtomicU64 = AtomicU64::new(0);
static READ_BYTES: AtomicU64 = AtomicU64::new(0);

/// A texture was made (glTexImage2D / glCompressedTexImage2D), taking `since`.
pub fn texture(since: Instant) {
    TEX_COUNT.fetch_add(1, Relaxed);
    TEX_NANOS.fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
}

/// The game read `n` bytes from a file.
pub fn read(n: u64) {
    READ_BYTES.fetch_add(n, Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hitch {
    pub frame: u64,
    pub ms: f32,
    pub textures: u32,
    pub tex_ms: f32,
    pub read_kb: u32,
    pub present_ms: f32,
    pub gameplay: bool,
}

struct State {
    last: Option<Instant>,
    times: Vec<f32>,
    hitches: Vec<Hitch>,
    count: u64,
    /// The port's present, all frames (ms), and the slowest.
    present: f64,
    present_max: f32,
}

static STATE: Mutex<State> = Mutex::new(State { last: None, times: Vec::new(), hitches: Vec::new(), count: 0, present: 0.0, present_max: 0.0 });

/// A frame was presented (`present_ms` of it in the port's present).
pub fn frame(frame: u64, present_ms: f32, gameplay: bool) {
    let now = Instant::now();
    let textures = TEX_COUNT.swap(0, Relaxed) as u32;
    let tex_ms = TEX_NANOS.swap(0, Relaxed) as f32 / 1e6;
    let read_kb = (READ_BYTES.swap(0, Relaxed) / 1024) as u32;
    let mut s = STATE.lock().unwrap();
    s.present += present_ms as f64;
    s.present_max = s.present_max.max(present_ms);
    let Some(last) = s.last.replace(now) else { return };
    let ms = (now - last).as_secs_f32() * 1000.0;
    s.times.push(ms);
    if ms > HITCH {
        s.count += 1;
        if s.hitches.len() < KEEP {
            s.hitches.push(Hitch { frame, ms, textures, tex_ms, read_kb, present_ms, gameplay });
        }
    }
}

/// The time until the next frame isn't the game's (a movie was on screen).
pub fn pause() {
    STATE.lock().unwrap().last = None;
}

/// Average, and the "x% low": the average of the slowest x% of frames
/// (ms). None with no frames.
pub fn summary(times: &[f32]) -> Option<(f32, f32, f32)> {
    if times.is_empty() {
        return None;
    }
    let mut v = times.to_vec();
    v.sort_by(|a, b| b.total_cmp(a));
    let avg = v.iter().sum::<f32>() / v.len() as f32;
    let low = |pct: f32| {
        let n = ((v.len() as f32 * pct / 100.0).ceil() as usize).max(1);
        v[..n].iter().sum::<f32>() / n as f32
    };
    Some((avg, low(1.0), low(0.1)))
}

/// What a hitch had in it, in words.
pub fn describe(h: &Hitch) -> String {
    let mut what = Vec::new();
    if h.textures > 0 {
        what.push(format!("{} textures made ({:.1} ms)", h.textures, h.tex_ms));
    }
    if h.read_kb > 0 {
        what.push(format!("{} KB read", h.read_kb));
    }
    if h.present_ms > 5.0 {
        what.push(format!("present {:.1} ms", h.present_ms));
    }
    if what.is_empty() {
        what.push("nothing counted (the game's own step)".into());
    }
    format!("frame {} {:.1} ms ({}): {}", h.frame, h.ms, if h.gameplay { "gameplay" } else { "menu / cutscene / load" }, what.join(", "))
}

/// The end-of-run lines.
pub fn report() -> Vec<String> {
    let s = STATE.lock().unwrap();
    let Some((avg, low1, low01)) = summary(&s.times) else { return Vec::new() };
    // RED_FRAMETIMES=FILE: every frame's time (ms), one a line, frame 1 first
    // (for comparing parts of a scripted run).
    if let Some(p) = std::env::var_os("RED_FRAMETIMES") {
        let text: String = s.times.iter().map(|t| format!("{t:.2}\n")).collect();
        let _ = std::fs::write(p, text);
    }
    let fps = |ms: f32| 1000.0 / ms.max(0.001);
    let mut out = vec![format!(
        "frame times: {} frames, average {avg:.1} ms ({:.1} fps), 1% low {low1:.1} ms ({:.1} fps), 0.1% low {low01:.1} ms ({:.1} fps); {} over {HITCH} ms; the port's present {:.2} ms a frame (at most {:.1})",
        s.times.len(),
        fps(avg),
        fps(low1),
        fps(low01),
        s.count,
        s.present / (s.times.len() + 1) as f64,
        s.present_max
    )];
    let mut worst = s.hitches.clone();
    worst.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    for h in worst.iter().take(10) {
        out.push(format!("  hitch {}", describe(h)));
    }
    if s.count > 0 {
        let frames: Vec<String> = s.hitches.iter().take(60).map(|h| h.frame.to_string()).collect();
        out.push(format!("  hitch frames: {}{}", frames.join(" "), if s.count > 60 { " ..." } else { "" }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lows_are_the_slowest_frames_averaged() {
        let mut t = vec![16.0; 999];
        t.push(116.0);
        let (avg, low1, low01) = summary(&t).unwrap();
        assert!((avg - 16.1).abs() < 0.01);
        // 1% of 1000 = 10 frames: one 116, nine 16.
        assert!((low1 - 26.0).abs() < 0.01);
        assert!((low01 - 116.0).abs() < 0.01);
        assert_eq!(summary(&[]), None);
    }

    #[test]
    fn a_hitch_says_what_was_in_it() {
        let h = Hitch { frame: 7, ms: 40.0, textures: 3, tex_ms: 12.5, read_kb: 200, present_ms: 1.0, gameplay: true };
        assert_eq!(describe(&h), "frame 7 40.0 ms (gameplay): 3 textures made (12.5 ms), 200 KB read");
        let h = Hitch { textures: 0, read_kb: 0, ..h };
        assert!(describe(&h).ends_with("nothing counted (the game's own step)"));
    }
}
