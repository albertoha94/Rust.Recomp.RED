//! The player object: what the port asks of it on the game thread
//! (2026-12-14): the knife drawn without the game's slash, and Reload.
//!
//! The player is `P = *(*(0x238d20) + 0x1c)`. Its event handler (0xe31b4)
//! sends events to the handler of the state it is in: byte `P + 0x114`
//! (walking, 0xe4b00) or `P + 0x124` (weapon up, 0xe46dc).
//!
//! **Knife.** The knife button raises the knife with 0xe4550(P, 3), which
//! also sets byte `P + 0x2ed`: slash once the knife is up (0xe4550 sets it
//! for the knife only; firing with the knife up sets the same byte, 0xe48ba).
//! So one tap drew the knife and slashed. After the port's knife key that
//! byte is cleared until the player fires.
//!
//! **Reload.** The game reloads on a shake: its accelerometer code
//! (0xbc784) sends event 0x8037, and both handlers check the shake (0xad9f8,
//! `accelerometerReload...`) and call 0xe363c(P), which reloads if the clip
//! has room and there is ammunition. Event 0x8000 with code 4 (a button the
//! iOS version never shows) calls the same function. The port calls it too,
//! in the same two states.

//! **E / A (Interact).** The game gathers the object in reach every step
//! (`P + 0x1ec`, event 0x800d) and a touch on the action icon does it
//! (0xe53c4). The icon sits where the aim button is: a touch that landed just
//! after the offer ended raised the gun instead, and nothing was taken (the
//! user, 2026-12-14). So the port calls 0xe53c4 itself, on the step after the
//! press, for the object the game offers or, for an item, offered up to GRACE
//! ago (its prompt is still fading out). Grabs, kicks and Use have no object:
//! those still touch the icon (input.rs).
//!
//! **Reach of an item.** 0xc4df8 offers an object while the player is in its
//! volume (about 650 units deep for an item, 1000 = 1 m) and faces its centre
//! within `MaxInteractAngle` (512 = 45 degrees, 0xc4f68). Standing on an
//! item, its centre is beside or behind the player, so the offer flickered or
//! went. Within NEAR of an item the port lets any facing do, unless the
//! player is in reach of another kind of object (a door, a ladder) too. The
//! game asks every object about every character: a zombie in a door's volume
//! is not the player there (2026-12-22).

/// The game thread, once a step, before the game walks its playing sounds: E
/// may stop them (sound.rs).
use crate::sound::UPDATE;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

const HOLDER: u32 = 0x238d20;
/// In play (not dying, not in a scripted move): the first check of 0xe31b4.
const CAN_ACT: u32 = 0xfd1fc;
const RELOAD_FN: u32 = 0xe363c;
const RELOAD_CHECKS: [u32; 2] = [0x78488, 0x7842a];
/// The item manager; the player's weapon.
const ITEMS: u32 = 0x238cf4;
const WEAPON: u32 = 0x294;
/// State bytes of the player.
const WALKING: u32 = 0x114;
const WEAPON_UP: u32 = 0x124;
const SLASH_NEXT: u32 = 0x2ed;
/// The automatic aim's state: 3 = the player moved the aim himself
/// (0xe4a74), so this step doesn't pull it to a target.
const AUTO_AIM: u32 = 0x128;

/// The offer: an object checks its volume (0xc4df8: r0 the object, r1 the
/// event: +0 0 = inside, +4 who) and its angle (0xc4f68: r0 the object, r1
/// who, r2 the direction to it).
const IN_VOLUME: u32 = 0xc4df8;
const IN_ANGLE: u32 = 0xc4f68;
/// Does the object in reach (r0 the player, r1 the action event).
const DO_ACTION: u32 = 0xe53c4;
const IN_REACH: u32 = 0x1ec;
/// An item lying in the world: its class and its action's text id (Take).
const ITEM_CLASS: u32 = 0x12ad38;
pub const TAKE: u32 = 0x10de1306;
/// Any facing takes an item this near (45 cm).
const NEAR: f32 = 450.0;
/// An item's offer stands this long after it ended (the prompt's fade-out).
const GRACE: f64 = 0.25;

/// Game steps so far; the last one with the player in reach of an object
/// other than an item.
static STEP: AtomicU64 = AtomicU64::new(10);
static OTHER: AtomicU64 = AtomicU64::new(0);
/// The item last offered and when (f64 bits).
static ITEM: AtomicU32 = AtomicU32::new(0);
static ITEM_AT: AtomicU64 = AtomicU64::new(0);
/// Interact was pressed; the game did it (read by input.rs).
static ACT: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);

pub fn hooks() -> [u32; 2] {
    [IN_VOLUME, IN_ANGLE]
}

/// E / A pressed: true if the port does it here (an object in reach, or an
/// item just gone out of it), false if the icon must be touched.
pub fn act(h: &Host) -> bool {
    let object = crate::action::by_object() || item_recent(h);
    if object {
        ACT.store(true, Relaxed);
    }
    object
}

/// An item was offered no longer than GRACE ago.
pub fn item_recent(h: &Host) -> bool {
    ITEM.load(Relaxed) != 0 && h.ui.now() - f64::from_bits(ITEM_AT.load(Relaxed)) < GRACE
}

/// The game did the action asked for (once).
pub fn act_done() -> bool {
    DONE.swap(false, Relaxed)
}

/// An item lying in the world.
fn is_item(h: &Host, o: u32) -> bool {
    h.rd32(o) == ITEM_CLASS && h.rd32(h.rd32(o + 0x18) + 0x30) == TAKE
}

/// It is the player (`p`, 0: none) that is inside the volume, not another
/// character (`who`).
fn by_player(inside: bool, who: u32, p: u32) -> bool {
    inside && p != 0 && who == p
}

/// The direction to the item to use instead of `(dx, dz)`: straight ahead
/// (facing `yaw`, 4096 a turn, 0 = +z) when it is nearer than NEAR.
fn near_direction(dx: i32, dz: i32, yaw: i32) -> Option<(i32, i32)> {
    ((dx as f32).hypot(dz as f32) < NEAR).then(|| {
        let a = yaw as f32 * std::f32::consts::TAU / 4096.0;
        ((-a.sin() * 4096.0) as i32, (a.cos() * 4096.0) as i32)
    })
}

static RELOAD: AtomicBool = AtomicBool::new(false);
/// A quick turn was asked for (quickturn.rs).
static TURN: AtomicBool = AtomicBool::new(false);
/// A quick step asked for (11 forward, 12 back, 13 left, 14 right; 0 none).
static STEP_ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The pad's gesture send (0xbfe08(0, action)): the action to the key
/// binder's target (the player) and the tutorial, as a slide does.
const GESTURE: u32 = 0xbfe08;
const QUICK_TURN: u32 = 12;
static DRAW_ONLY: AtomicBool = AtomicBool::new(false);

/// The player object (0: none).
pub fn player(h: &Host) -> u32 {
    let holder = h.rd32(HOLDER);
    if holder == 0 { 0 } else { h.rd32(holder + 0x1c) }
}

/// Reload was pressed.
pub fn reload() {
    RELOAD.store(true, Relaxed);
}

/// A quick turn was asked for: the next step, if walking.
pub fn quick_turn() {
    TURN.store(true, Relaxed);
}

/// A quick step with the weapon up (the game's slide while aiming, actions
/// 11-14 through the same 0xbfe08): the next step, if aiming.
pub fn quick_step(action: u32) {
    STEP_ASKED.store(action, Relaxed);
}

/// The knife key was pressed: no slash comes with the draw.
pub fn draw_only() {
    DRAW_ONLY.store(true, Relaxed);
}

/// The player fires, aims with the gun, or left gameplay: the game's own
/// slash flag counts again.
pub fn draw_done() {
    DRAW_ONLY.store(false, Relaxed);
}

/// The mouse moved the aim: as the game does for its own aim buttons.
pub fn aim_moved(h: &Host) {
    let p = player(h);
    if p != 0 {
        h.wr32(p + AUTO_AIM, 3);
    }
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    let step = STEP.load(Relaxed);
    match addr {
        IN_VOLUME => {
            let inside = h.rd32(c.r[1]) == 0;
            if by_player(inside, h.rd32(c.r[1] + 4), player(h)) && !is_item(h, c.r[0]) {
                OTHER.store(step, Relaxed);
            }
            return;
        }
        IN_ANGLE => {
            let (o, who, dir) = (c.r[0], c.r[1], c.r[2]);
            if who != 0 && who == player(h) && is_item(h, o) && step > OTHER.load(Relaxed) + 2 {
                let yaw = h.rd32(h.rd32(who + 0x48) + 0x14) as i32;
                if let Some((x, z)) = near_direction(h.rd32(dir) as i32, h.rd32(dir + 8) as i32, yaw) {
                    h.wr32(dir, x as u32);
                    h.wr32(dir + 8, z as u32);
                }
            }
            return;
        }
        UPDATE => STEP.store(step + 1, Relaxed),
        _ => return,
    }
    let p = player(h);
    let reload = RELOAD.swap(false, Relaxed);
    let turn = TURN.swap(false, Relaxed);
    let step = STEP_ASKED.swap(0, Relaxed);
    if p == 0 {
        return;
    }
    // Walking, the weapon down, free to act: the game turns (0xe5ddc).
    if turn && h.rd8(p + WALKING) != 0 && h.rd8(p + WEAPON_UP) == 0 && crate::guest_call(c, CAN_ACT, &[p]) != 0 {
        crate::guest_call(c, GESTURE, &[0, QUICK_TURN]);
        crate::input::log_line("quick turn");
    }
    // Weapon up, free to act: the game steps (0xe46dc).
    if (11..=14).contains(&step) && h.rd8(p + WEAPON_UP) != 0 && crate::guest_call(c, CAN_ACT, &[p]) != 0 {
        crate::guest_call(c, GESTURE, &[0, step]);
        crate::input::log_line(&format!("quick step {step}"));
    }
    interact(h, c, p);
    if DRAW_ONLY.load(Relaxed) && h.rd8(p + SLASH_NEXT) != 0 {
        h.wr8(p + SLASH_NEXT, 0);
        crate::input::log_line("knife: the slash after the draw dropped");
    }
    if reload && (h.rd8(p + WALKING) != 0 || h.rd8(p + WEAPON_UP) != 0) && crate::guest_call(c, CAN_ACT, &[p]) != 0 {
        // What 0xe363c itself checks first: room in the clip, and ammunition.
        let (items, weapon) = (h.rd32(ITEMS), h.rd32(p + WEAPON));
        let does = RELOAD_CHECKS.iter().all(|&f| crate::guest_call(c, f, &[items, weapon]) != 0);
        crate::guest_call(c, RELOAD_FN, &[p]);
        if does {
            crate::input::log_line("reload");
        }
    }
}

/// Remembers the item offered, and does the action asked for.
fn interact(h: &Host, c: &mut Cpu, p: u32) {
    let now = h.ui.now();
    let object = if crate::action::by_object() { h.rd32(p + IN_REACH) } else { 0 };
    if object != 0 && is_item(h, object) {
        ITEM.store(object, Relaxed);
        ITEM_AT.store(now.to_bits(), Relaxed);
    } else if object != 0 || now - f64::from_bits(ITEM_AT.load(Relaxed)) >= GRACE {
        ITEM.store(0, Relaxed);
    }
    if !ACT.swap(false, Relaxed) {
        return;
    }
    let item = ITEM.load(Relaxed);
    let o = if object != 0 { object } else { item };
    if o == 0 || h.rd8(p + 0x1e8) == 0 || crate::guest_call(c, CAN_ACT, &[p]) == 0 {
        return;
    }
    // Put back if it was only remembered (0xe53c4 asks the object itself
    // whether it can still be done).
    let was = h.rd32(p + IN_REACH);
    h.wr32(p + IN_REACH, o);
    // The action event: +4 its kind, +0x10 the button (0: the action).
    let sp = c.r[13];
    let ev = sp - 0x20;
    for i in 0..8 {
        h.wr32(ev + i * 4, 0);
    }
    h.wr32(ev + 4, 0x8000);
    c.r[13] = ev;
    let done = crate::guest_call(c, DO_ACTION, &[p, ev]) != 0;
    if done {
        crate::tutorial::acted(h, c, ev);
    }
    c.r[13] = sp;
    if object == 0 {
        h.wr32(p + IN_REACH, was);
    }
    if done {
        DONE.store(true, Relaxed);
        ITEM.store(0, Relaxed);
    }
    crate::input::log_line(if done { "interact done" } else { "interact refused" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_underfoot_counts_as_ahead() {
        // Facing +z, the item behind and near: straight ahead instead.
        assert_eq!(near_direction(30, -100, 0), Some((0, 4096)));
        // Yaw 1024 looks along -x.
        let (x, z) = near_direction(0, 200, 1024).unwrap();
        assert!(x < -4090 && z.abs() < 8);
        // Out of NEAR: the game's own angle.
        assert_eq!(near_direction(0, 500, 0), None);
        assert_eq!(near_direction(400, 400, 0), None);
    }

    #[test]
    fn only_the_player_in_a_volume_counts() {
        let (leon, zombie) = (0x4001_0000, 0x4002_0000);
        assert!(by_player(true, leon, leon));
        assert!(!by_player(true, zombie, leon));
        assert!(!by_player(false, leon, leon));
        // No player yet (loading).
        assert!(!by_player(true, 0, 0));
    }
}
