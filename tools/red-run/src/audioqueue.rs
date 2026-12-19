//! AudioQueue output (RE:D: the Airplay loader plays all of its sound through
//! one or more output queues).
//!
//! A queue keeps the buffers the game enqueued, in order. The audio pump
//! (main thread, run loop) takes PCM from the front buffer, resampled to the
//! output rate and mixed with the rest; a buffer that has been played is
//! handed back to the game through its callback, which normally refills and
//! enqueues it again. Only linear PCM (8 / 16-bit integer, 1 or 2 channels) is
//! played; other formats stay silent but their buffers still cycle.

use crate::os::arg;
use crate::{Cpu, Host};
use std::collections::VecDeque;

pub const NATIVE: &[&str] = &[
    "AudioQueueNewOutput", "AudioQueueAllocateBuffer", "AudioQueueFreeBuffer", "AudioQueueEnqueueBuffer",
    "AudioQueueStart", "AudioQueueStop", "AudioQueuePause", "AudioQueueReset", "AudioQueueFlush", "AudioQueueDispose",
    "AudioQueueSetParameter", "AudioQueueGetParameter", "AudioQueueSetProperty", "AudioQueueGetProperty",
    "AudioQueueAddPropertyListener", "AudioQueueRemovePropertyListener", "AudioQueueGetCurrentTime",
    "AudioQueuePrime",
];

/// Queue handles (no guest pointer uses this range).
const QUEUE_BASE: u32 = 0xA0E0_0000;

pub struct Queue {
    id: u32,
    rate: f64,
    channels: u32,
    bits: u32,
    pcm: bool,
    big_endian: bool,
    callback: u32,
    user: u32,
    running: bool,
    volume: f32,
    /// Enqueued buffers (guest AudioQueueBuffer), front one playing.
    queued: VecDeque<u32>,
    /// Position in the front buffer, in source frames.
    pos: f64,
    /// Source frames played since start (for GetCurrentTime).
    played: f64,
    disposed: bool,
}

#[derive(Default)]
pub struct Queues {
    list: Vec<Queue>,
    next: u32,
    pub log: Vec<String>,
}

fn queue(h: &mut Host, id: u32) -> Option<&mut Queue> {
    h.queues.list.iter_mut().find(|q| q.id == id && !q.disposed)
}

pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    if !NATIVE.contains(&name) {
        return false;
    }
    let a: Vec<u32> = (0..7).map(|i| arg(h, c, i)).collect();
    let r0 = match name {
        // (format, callback, user, runLoop, mode, flags, *outAQ)
        "AudioQueueNewOutput" => {
            let f = a[0];
            let rate = f64::from_bits(h.rd32(f) as u64 | (h.rd32(f + 4) as u64) << 32);
            let (format_id, flags, channels, bits) = (h.rd32(f + 8), h.rd32(f + 12), h.rd32(f + 28), h.rd32(f + 32));
            h.queues.next += 0x10;
            let id = QUEUE_BASE + h.queues.next;
            let pcm = format_id == 0x6C70636D && (flags & 1) == 0 && (bits == 16 || bits == 8);
            h.queues.log.push(format!(
                "AudioQueue {id:#x}: {rate} Hz, {channels} ch, {bits} bits, format {:?}, flags {flags:#x}{}",
                String::from_utf8_lossy(&format_id.to_be_bytes()),
                if pcm { "" } else { " (not played)" }
            ));
            h.queues.list.push(Queue {
                id,
                rate,
                channels: channels.clamp(1, 2),
                bits,
                pcm,
                big_endian: flags & 2 != 0,
                callback: a[1],
                user: a[2],
                running: false,
                volume: 1.0,
                queued: VecDeque::new(),
                pos: 0.0,
                played: 0.0,
                disposed: false,
            });
            if a[6] != 0 {
                h.wr32(a[6], id);
            }
            0
        }
        // (aq, size, *outBuffer)
        "AudioQueueAllocateBuffer" => {
            // AudioQueueBuffer: capacity, data, byteSize, userData,
            // packetDescCapacity, packetDescs, packetDescCount.
            let b = crate::os::alloc_zeroed(h, 28);
            let data = crate::os::alloc_zeroed(h, a[1].max(4));
            h.wr32(b, a[1]);
            h.wr32(b + 4, data);
            if a[2] != 0 {
                h.wr32(a[2], b);
            }
            0
        }
        "AudioQueueFreeBuffer" => {
            if let Some(q) = queue(h, a[0]) {
                q.queued.retain(|&b| b != a[1]);
            }
            0
        }
        // (aq, buffer, numPacketDescs, descs)
        "AudioQueueEnqueueBuffer" => {
            audio_log(h, a[0], a[1]);
            if let Some(q) = queue(h, a[0]) {
                q.queued.push_back(a[1]);
            }
            0
        }
        "AudioQueueStart" | "AudioQueuePrime" => {
            if let Some(q) = queue(h, a[0]) {
                q.running |= name == "AudioQueueStart";
            }
            0
        }
        "AudioQueuePause" => {
            if let Some(q) = queue(h, a[0]) {
                q.running = false;
            }
            0
        }
        // (aq, immediate): the buffers go back to the game unplayed.
        "AudioQueueStop" | "AudioQueueReset" | "AudioQueueDispose" => {
            let mut back = Vec::new();
            if let Some(q) = queue(h, a[0]) {
                if name != "AudioQueueReset" {
                    q.running = false;
                }
                back = q.queued.drain(..).collect();
                q.pos = 0.0;
                if name == "AudioQueueDispose" {
                    q.disposed = true;
                    back.clear();
                }
            }
            if let Some(q) = queue(h, a[0]) {
                let (cb, user, id) = (q.callback, q.user, q.id);
                for b in back {
                    h.wr32(b + 8, 0);
                    crate::guest_call(c, cb, &[user, id, b]);
                }
            }
            0
        }
        "AudioQueueFlush" => 0,
        // (aq, id, value: Float32 in r2)
        "AudioQueueSetParameter" => {
            if a[1] == 1 {
                if let Some(q) = queue(h, a[0]) {
                    q.volume = f32::from_bits(a[2]);
                }
            }
            0
        }
        "AudioQueueGetParameter" => {
            let v = queue(h, a[0]).map_or(1.0, |q| q.volume);
            if a[2] != 0 {
                h.wr32(a[2], v.to_bits());
            }
            0
        }
        // (aq, id, *data, *size)
        "AudioQueueGetProperty" => {
            if a[1] == 0x6171726E {
                // 'aqrn' IsRunning
                let r = queue(h, a[0]).is_some_and(|q| q.running) as u32;
                if a[2] != 0 {
                    h.wr32(a[2], r);
                }
            } else if a[2] != 0 && a[3] != 0 {
                let n = h.rd32(a[3]).min(64);
                for k in 0..n {
                    h.wr8(a[2] + k, 0);
                }
            }
            0
        }
        "AudioQueueSetProperty" | "AudioQueueAddPropertyListener" | "AudioQueueRemovePropertyListener" => 0,
        // (aq, timeline, *AudioTimeStamp, *discontinuity)
        "AudioQueueGetCurrentTime" => {
            let t = queue(h, a[0]).map_or(0.0, |q| q.played);
            if a[2] != 0 {
                let b = t.to_bits();
                h.wr32(a[2], b as u32);
                h.wr32(a[2] + 4, (b >> 32) as u32);
                h.wr32(a[2] + 56, 1);
            }
            if a[3] != 0 {
                h.wr8(a[3], 0);
            }
            0
        }
        _ => 0,
    };
    c.r[0] = r0;
    true
}

/// Mixes `mix.len()` output frames at `out_rate` from every running queue,
/// handing finished buffers back to the game.
pub fn mix(h: &mut Host, c: &mut Cpu, mix: &mut [(i32, i32)], out_rate: u32) {
    // RED_NO_AUDIOQUEUE=1: never play queues nor call their callbacks (debug).
    if std::env::var_os("RED_NO_AUDIOQUEUE").is_some() {
        return;
    }
    // The list is put back before any callback: those enqueue buffers again.
    let mut list = std::mem::take(&mut h.queues.list);
    let mut done: Vec<(u32, u32, u32, u32)> = Vec::new();
    for q in list.iter_mut().filter(|q| q.running && !q.disposed) {
        let step = q.rate.max(1.0) / out_rate as f64;
        let bpf = q.channels * q.bits / 8;
        let v = q.volume.clamp(0.0, 1.0);
        let mut k = 0;
        while k < mix.len() {
            let Some(&b) = q.queued.front() else { break };
            let frames = if bpf == 0 { 0.0 } else { (h.rd32(b + 8) / bpf) as f64 };
            if q.pos >= frames {
                q.queued.pop_front();
                q.pos = if frames == 0.0 { 0.0 } else { (q.pos - frames).max(0.0) };
                done.push((q.callback, q.user, q.id, b));
                continue;
            }
            if q.pcm {
                let data = h.rd32(b + 4);
                let i = q.pos as u32;
                let s = |ch: u32| -> i32 {
                    let at = data + (i * q.channels + ch.min(q.channels - 1)) * (q.bits / 8);
                    if q.bits == 8 {
                        ((h.rd8(at) as i32) - 128) << 8
                    } else {
                        let x = [h.rd8(at), h.rd8(at + 1)];
                        (if q.big_endian { i16::from_be_bytes(x) } else { i16::from_le_bytes(x) }) as i32
                    }
                };
                mix[k].0 += (s(0) as f32 * v) as i32;
                mix[k].1 += (s(1) as f32 * v) as i32;
            }
            q.pos += step;
            q.played += step;
            k += 1;
        }
    }
    let added = std::mem::take(&mut h.queues.list);
    list.extend(added);
    h.queues.list = list;
    for (cb, user, id, b) in done {
        crate::guest_call(c, cb, &[user, id, b]);
        if c.halt != 0 {
            return;
        }
    }
}

pub fn active(h: &Host) -> bool {
    h.queues.list.iter().any(|q| q.running && !q.disposed)
}

/// RED_AUDIOLOG=1: when a queue's buffers go from quiet to sound, the
/// queue, the buffer's peak and the frame (which game action makes a sound).
fn audio_log(h: &Host, aq: u32, buf: u32) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("RED_AUDIOLOG").is_some()) {
        return;
    }
    static LOUD: std::sync::Mutex<Vec<(u32, bool)>> = std::sync::Mutex::new(Vec::new());
    // AudioQueueBuffer: capacity, data pointer, byte size (16-bit samples).
    let (data, size) = (h.rd32(buf + 4), h.rd32(buf + 8));
    let peak = (0..size.min(1 << 16) / 2).map(|i| (h.rd16(data + i * 2) as i16).unsigned_abs()).max().unwrap_or(0);
    let loud = peak > 300;
    let mut l = LOUD.lock().unwrap();
    let was = l.iter().find(|e| e.0 == aq).map_or(false, |e| e.1);
    l.retain(|e| e.0 != aq);
    l.push((aq, loud));
    if loud != was {
        let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
        println!("audio: queue {aq:#x} {} (peak {peak}), frame {frame}", if loud { "sound" } else { "quiet" });
    }
}
