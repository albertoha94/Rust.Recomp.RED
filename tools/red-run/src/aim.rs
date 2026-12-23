//! Mouse aim: the mouse's distance turns the aim, the same at any speed or
//! frame rate (the user's rule for every port, 2026-12-12).
//!
//! The game keeps the aim in two angles (Airplay angles, 4096 a turn), found
//! by memory diffs and checked by writing them (docs/DEVELOPMENT.md), both
//! reached from the player P (player.rs):
//! - yaw (the way Leon faces): `*(P + 0x48) + 0x14`; the game builds Leon's
//!   matrix from it each frame, so a write turns him at once and stays;
//! - pitch while aiming, gun or knife: `*(P + 0x20) + 0x554`, 0 level, -512
//!   (45 degrees up) to 512 (the game's limits, P +0x1ac / +0x1b0); the game
//!   sets 0 when the weapon goes down.
//! Not through the globals 0x239c94 / 0x239854 (used until 2026-12-14): what
//! they point to depends on how the level was entered. After Continue the
//! first was another object, and the mouse didn't turn Leon.
//! With no player, the mouse's speed tilts the pad as before (`tilt`).

/// The player's pointers and the angle fields behind them.
const YAW_OBJ: u32 = 0x48;
const YAW: u32 = 0x14;
const PITCH_OBJ: u32 = 0x20;
const PITCH: u32 = 0x554;
const PITCH_LIMIT: i32 = 512;

/// Angle units (4096 a turn) per landscape point of mouse movement: a sweep
/// across the 480-point screen turns about 84 degrees.
const UNITS_PER_POINT: f32 = 2.0;

/// The whole width of a Steam Deck's right trackpad turns 60 degrees (as
/// RE4, where the user tried it on the Deck, 2026-12-16), in these points.
const POINTS_PER_PAD: f32 = 60.0 / 360.0 * 4096.0 / UNITS_PER_POINT;

/// Up / down: more units a point, because the camera follows the aim up and
/// down only in part. Measured on screen (2026-12-14, gun and knife alike):
/// 40 / 80 / 120 units of yaw move the scene 24 / 50 / 73 points, 54 / 108 /
/// 162 of pitch 21 / 44 / 67. With 1.5 a mouse point moves the picture as far
/// up / down as it does sideways.
const PITCH_GAIN: f32 = 1.5;

/// Fallback: the mouse's speed (points a second, averaged over about TAU s)
/// tilts the pad; FULL_SPEED is the fast turn.
const FULL_SPEED: f32 = 120.0;
const TAU: f32 = 0.06;

#[derive(Default)]
pub struct MouseAim {
    /// Movement not yet given to the game (units; the fraction of a unit).
    owed: (f32, f32),
    /// Fallback speed average.
    sum: (f32, f32),
    t: f64,
    last: Option<(f32, f32)>,
}

impl MouseAim {
    /// The mouse moved by (dx, dy) landscape points.
    pub fn add(&mut self, dx: f32, dy: f32, now: f64) {
        // Settings > Mouse Speed.
        let k = crate::mouse_speed::factor();
        let (dx, dy) = (dx * k, dy * k);
        self.owed = (self.owed.0 + dx * UNITS_PER_POINT, self.owed.1 + dy * UNITS_PER_POINT * PITCH_GAIN);
        let keep = (-((now - self.t) as f32).max(0.0) / TAU).exp();
        self.t = now;
        self.sum = (self.sum.0 * keep + dx, self.sum.1 * keep + dy);
        let k = 1.0 / (TAU * FULL_SPEED);
        let m = (self.sum.0 * k, self.sum.1 * k);
        self.last = (m.0.abs() > 0.05 || m.1.abs() > 0.05).then(|| (m.0.clamp(-1.0, 1.0), m.1.clamp(-1.0, 1.0)));
    }

    /// A finger moved on a Steam Deck's right trackpad by (dx, dy) of the
    /// whole pad.
    pub fn swipe(&mut self, (dx, dy): (f32, f32), now: f64) {
        self.add(dx * POINTS_PER_PAD, dy * POINTS_PER_PAD, now);
    }

    /// Not aiming: nothing kept.
    pub fn reset(&mut self) {
        *self = MouseAim::default();
    }

    /// Gives the movement to the game's angles (gun or knife up). False if there is
    /// no player: then use `tilt`.
    pub fn apply(&mut self, h: &crate::Host) -> bool {
        let p = crate::player::player(h);
        if p == 0 {
            return false;
        }
        let (yo, po) = (h.rd32(p + YAW_OBJ), h.rd32(p + PITCH_OBJ));
        if yo == 0 || po == 0 {
            return false;
        }
        let whole = (self.owed.0.trunc(), self.owed.1.trunc());
        if whole.0 != 0.0 {
            let y = h.rd32(yo + YAW) as i32;
            h.wr32(yo + YAW, (y + whole.0 as i32).rem_euclid(4096) as u32);
            self.owed.0 -= whole.0;
        }
        if whole.1 != 0.0 {
            let p = h.rd32(po + PITCH) as i32;
            // Settings > Invert Y-Axis, as the game does for keys and stick
            // (the fallback tilt goes through the game, so it does it there).
            let by = if crate::mouse_speed::inverted(h) { -whole.1 } else { whole.1 };
            h.wr32(po + PITCH, (p + by as i32).clamp(-PITCH_LIMIT, PITCH_LIMIT) as u32);
        }
        if whole != (0.0, 0.0) {
            crate::player::aim_moved(h);
            crate::tutorial::aimed(h, (whole.0.abs() + whole.1.abs()) as u32);
        }
        // Past the limits nothing is owed up / down.
        self.owed.1 -= whole.1;
        self.last = None;
        true
    }

    /// Fallback: the pad tilt for this pass, if the mouse turns.
    pub fn tilt(&mut self, _now: f64) -> Option<(f32, f32)> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fifth of a Steam Deck's trackpad turns 12 degrees, whatever the
    /// number of moves.
    #[test]
    fn trackpad_turns_by_distance() {
        for n in [1, 60] {
            let mut a = MouseAim::default();
            for i in 0..n {
                a.swipe((0.2 / n as f32, 0.0), i as f64 / 60.0);
            }
            assert!((a.owed.0 - 12.0 / 360.0 * 4096.0).abs() < 0.1 && a.owed.1 == 0.0, "{:?}", a.owed);
        }
    }

    #[test]
    fn distance_not_speed() {
        // The same distance in one move or in many small ones gives the
        // same angle.
        let mut a = MouseAim::default();
        a.add(30.0, -10.0, 0.0);
        let mut b = MouseAim::default();
        for i in 0..300 {
            b.add(0.1, -1.0 / 30.0, i as f64 / 1000.0);
        }
        assert!((a.owed.0 - b.owed.0).abs() < 0.01 && (a.owed.1 - b.owed.1).abs() < 0.01);
        assert!((a.owed.0 - 60.0).abs() < 0.01);
        // Up / down: the gain that evens out the camera.
        assert!((a.owed.1 + 20.0 * PITCH_GAIN).abs() < 0.01);
    }
}
