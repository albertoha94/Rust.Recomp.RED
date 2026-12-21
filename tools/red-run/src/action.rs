//! Which context action the game offers (for the centred prompt, mock 7).
//!
//! The HUD's action button (0xcb910, state 3 of 0xcb8ca) and its icon
//! elements (0xda928, one call per element) ask 0xfd418(player, &id, &aux,
//! &flag, &extra) which action is offered; `player` = `*(*(0x238d20)+0x1c)`.
//! `id` is the hash (djb2, lowercase: sound.rs `hash`) of the action's text
//! id, e.g. `ID_Ingame_Open`; each icon element is tagged with the id it
//! shows (+0x14) and the matching one is drawn. 0xfd418 picks
//! `ID_Ingame_ShakeOff` (a grab), `ID_Ingame_Kick`, or asks the object in
//! reach (virtual +0x60), else `ID_Ingame_Use`. The port asks the same
//! question on the game thread at the entry of the sound manager's per-step
//! update (`sound::UPDATE`), while `gamestate::action` is up.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use crate::sound::UPDATE;
const QUERY: u32 = 0xfd418;
const PLAYER_HOLDER: u32 = 0x238d20;

/// The last id the game gave (0: none).
static ID: AtomicU32 = AtomicU32::new(0);
static AUX: AtomicU32 = AtomicU32::new(0);
/// The action is an object's in reach (a door, a ladder, an item), not a
/// grab, a kick or Use.
static BY_OBJECT: AtomicBool = AtomicBool::new(false);

pub fn hooks() -> [u32; 1] {
    [UPDATE]
}

/// The offered action's text-id hash (0 if none or unknown).
pub fn id() -> u32 {
    ID.load(Relaxed)
}

/// The offered action is done to the object in reach (player +0x1ec).
pub fn by_object() -> bool {
    id() != 0 && BY_OBJECT.load(Relaxed)
}

pub fn on_enter(h: &crate::Host, c: &mut crate::Cpu, addr: u32, frame: u64) {
    if addr != UPDATE {
        return;
    }
    if !crate::gamestate::action(frame) {
        ID.store(0, Relaxed);
        return;
    }
    let holder = h.rd32(PLAYER_HOLDER);
    let player = if holder != 0 { h.rd32(holder + 0x1c) } else { 0 };
    if player == 0 {
        return;
    }
    // Four words of scratch below the stack: id, aux, flag, extra; the fifth
    // argument (&extra) at [sp].
    let sp = c.r[13];
    let base = sp - 0x20;
    for i in 0..8 {
        h.wr32(base + i * 4, 0);
    }
    let out = base + 0x10;
    h.wr32(base, out + 12);
    c.r[13] = base;
    let found = crate::guest_call(c, QUERY, &[player, out, out + 4, out + 8]);
    c.r[13] = sp;
    let (id, aux) = if found != 0 { (h.rd32(out), h.rd32(out + 4)) } else { (0, 0) };
    BY_OBJECT.store(found != 0 && h.rd8(out + 8) != 0, Relaxed);
    if id != ID.swap(id, Relaxed) || aux != AUX.swap(aux, Relaxed) {
        crate::input::log_action_id(id, aux, h.rd32(out + 8) & 0xff, h.rd32(out + 12));
    }
}
