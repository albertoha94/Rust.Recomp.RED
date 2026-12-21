//! Quick turn (the user, 2026-12-16: "tapping back twice, same as RE4").
//!
//! **The game's.** A quick slide down on the control pad, then the finger
//! lifted, turns Leon round (texts 1115/1116 and 1141/1142: "slide the
//! control pad down quickly and release"). The pad (CAnalogueTouchPad,
//! 0xae32c / 0xae468) picks a gesture by the first move of the finger:
//! walking, `spinGesture` (straight down, within MinDP 0xe8e/4096, about 25
//! degrees); every move after it must point the same way, else the gesture
//! is dropped for that touch. Lifted with more than MinLength (35 points;
//! the pad reaches 64) in all, it sends player action 12 with 0xbfe08(0, 12) to
//! the key binder's target and the tutorial; the walking state (0xe4b00)
//! turns (0xe5ddc). Weapon up, the gestures are quick steps (actions 11-14,
//! forward / back / left / right). The game has no time limit on the slide.
//! The binder's own `double_DOWN` (a keypad version's) sends the same 12 on
//! a second press within DoubleTapTime (200 ms, press to press; 0x8afdc);
//! nothing feeds the binder on the iPhone, so it never comes.
//!
//! **The port's virtual pad never made it** on purpose (a key presses the
//! finger and moves it in the same pass: the game reads the touch's place
//! late and sees no slide), but **made it by accident** (traced 2026-12-17):
//! the finger lifted where it was, so letting a stick walking back spring
//! back, or W straight to S then letting go, turned Leon round. So the
//! finger now lifts at the centre (the last move points up: the gesture is
//! dropped), and the port asks for the turn itself:
//! - Shift + S or the D-pad's down, one press (RE4's turn around, mock
//!   2026-12-17; input.rs `dodge`, with the quick steps while aiming);
//! - S or Down pressed twice (not with Shift) within DOUBLE_TAP, press to
//!   press (the binder's 200 ms is tight on a keyboard: 300 ms, the
//!   coordinator's call 2026-12-17; a tap then walking back within it turns,
//!   as in the binder);
//! - the left stick flicked: out of the dead zone, at least FLICK_TILT
//!   within the gesture's angle of straight back, and back in the dead zone
//!   within FLICK_TIME.
//!
//! Times are the wall clock of the events, so the same at any frame rate.

/// Press to press (seconds): the binder's DoubleTapTime is 0.2.
pub const DOUBLE_TAP: f64 = 0.3;
/// The longest stick flick, out of the dead zone and back (seconds): the
/// binder's DoubleTapTime. Longer is walking back.
pub const FLICK_TIME: f64 = 0.2;
/// The gesture's MinDP (0xe8e / 4096): the cosine of the widest angle from
/// straight back.
pub const MIN_DP: f32 = 0xe8e as f32 / 4096.0;
/// The gesture's MinLength (35 points) as a stick tilt on the 45-point
/// virtual pad this was tuned on (input.rs: full radius from 0.75, nothing
/// under 0.25). Walking uses 63 points since 2026-12-20; the port makes the
/// turn itself, so the tilt was kept.
pub const FLICK_TILT: f32 = 0.25 + 0.5 * 35.0 / 45.0;

/// Presses of the back key or button: two within DOUBLE_TAP turn.
#[derive(Default)]
pub struct DoubleTap {
    last: Option<f64>,
}

impl DoubleTap {
    /// A fresh press at `now`: true if it is the second of a double tap (a
    /// third press starts over).
    pub fn press(&mut self, now: f64) -> bool {
        match self.last.take() {
            Some(t) if now - t <= DOUBLE_TAP => true,
            _ => {
                self.last = Some(now);
                false
            }
        }
    }

    pub fn reset(&mut self) {
        self.last = None;
    }
}

/// The left stick's way out of the dead zone and back.
#[derive(Default)]
pub struct Flick {
    /// When it left the dead zone.
    out: Option<f64>,
    /// It reached FLICK_TILT straight back.
    back: bool,
    /// It went out of the gesture's angle.
    spoiled: bool,
}

impl Flick {
    /// The stick at `(x, y)` (y down = back) at `now`, past `dead` counting
    /// as out: true when a flick back has just ended.
    pub fn sample(&mut self, (x, y): (f32, f32), dead: f32, now: f64) -> bool {
        let m = (x * x + y * y).sqrt();
        if m < dead {
            let done = self.out.take().is_some_and(|t| now - t <= FLICK_TIME) && self.back && !self.spoiled;
            self.back = false;
            self.spoiled = false;
            return done;
        }
        if self.out.is_none() {
            self.out = Some(now);
        }
        if y / m < MIN_DP {
            self.spoiled = true;
        } else if m >= FLICK_TILT {
            self.back = true;
        }
        false
    }

    pub fn reset(&mut self) {
        *self = Flick::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_presses_within_the_binders_time_turn() {
        let mut d = DoubleTap::default();
        assert!(!d.press(1.0));
        assert!(d.press(1.25));
        // A third press starts again.
        assert!(!d.press(1.35));
        // Too slow.
        assert!(!d.press(1.7));
        assert!(d.press(1.95));
        let mut d = DoubleTap::default();
        assert!(!d.press(1.0));
        d.reset();
        assert!(!d.press(1.1));
    }

    #[test]
    fn holding_back_is_one_press() {
        // A held key sends one press: nothing.
        let mut d = DoubleTap::default();
        assert!(!d.press(3.0));
    }

    #[test]
    fn a_quick_flick_back_turns() {
        let mut f = Flick::default();
        assert!(!f.sample((0.0, 0.4), 0.25, 0.0));
        assert!(!f.sample((0.05, 1.0), 0.25, 0.03));
        assert!(f.sample((0.0, 0.1), 0.25, 0.1));
        // Sampled only at both ends (a slow frame rate) is the same.
        let mut f = Flick::default();
        assert!(!f.sample((0.0, 0.9), 0.25, 0.0));
        assert!(f.sample((0.0, 0.0), 0.25, 0.15));
    }

    #[test]
    fn walking_back_or_a_short_or_crooked_push_does_not() {
        // Held back longer than FLICK_TIME (walking back), then let go.
        let mut f = Flick::default();
        assert!(!f.sample((0.0, 1.0), 0.25, 0.0));
        assert!(!f.sample((0.0, 1.0), 0.25, 1.0));
        assert!(!f.sample((0.0, 0.0), 0.25, 1.02));
        // Not far enough.
        let mut f = Flick::default();
        assert!(!f.sample((0.0, 0.5), 0.25, 0.0));
        assert!(!f.sample((0.0, 0.0), 0.25, 0.05));
        // Back and to the side (45 degrees), or forward first.
        let mut f = Flick::default();
        assert!(!f.sample((0.7, 0.7), 0.25, 0.0));
        assert!(!f.sample((0.0, 0.0), 0.25, 0.05));
        let mut f = Flick::default();
        assert!(!f.sample((0.0, -0.8), 0.25, 0.0));
        assert!(!f.sample((0.0, 0.9), 0.25, 0.04));
        assert!(!f.sample((0.0, 0.0), 0.25, 0.08));
        // The next flick counts again.
        assert!(!f.sample((0.0, 0.9), 0.25, 0.5));
        assert!(f.sample((0.0, 0.0), 0.25, 0.6));
    }

    #[test]
    fn the_tilt_matches_the_gestures_length() {
        // 35 of 45 points on the virtual stick.
        let pad = ((FLICK_TILT - 0.25) / 0.5) * 45.0;
        assert!((pad - 35.0).abs() < 0.01);
        assert!(MIN_DP > 0.9 && MIN_DP < 0.91);
    }
}
