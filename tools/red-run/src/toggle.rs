//! Aim as a switch (Aim mode: Toggle, bindings.rs): one press starts it, the
//! next one ends it, and so does the game when it lowers the gun: a hit, a
//! grab, a screen. It never comes back by itself. Hold needs nothing here.

use crate::bindings::{AimMode, Set, SETS};

/// So long the game may take to raise the gun, or to change it for the knife.
const RAISE: f64 = 0.5;

/// What one pass knows, the arrays in the order of SETS.
#[derive(Clone, Copy)]
pub struct Pass {
    pub mode: [AimMode; 2],
    /// Its Aim went down in this pass / is held.
    pub pressed: [bool; 2],
    pub held: [bool; 2],
    /// The game's action icon has the aim's place.
    pub offered: bool,
    /// A grab.
    pub grab: bool,
    /// None: the game doesn't say.
    pub aiming: Option<bool>,
    pub now: f64,
}

#[derive(Default)]
pub struct Toggle {
    by: Option<Set>,
    /// Pressed while the icon was there: it starts once that has gone, if the
    /// button is still held.
    waits: bool,
    since: f64,
}

impl Toggle {
    /// This device's Aim is on.
    pub fn on(&self, set: Set) -> bool {
        self.by == Some(set)
    }

    /// Off. True if it was on.
    pub fn off(&mut self) -> bool {
        self.waits = false;
        self.by.take().is_some()
    }

    /// True: the game (or a grab) ended it.
    pub fn step(&mut self, p: Pass) -> bool {
        for (i, set) in SETS.into_iter().enumerate().filter(|&(i, _)| p.pressed[i]) {
            // The device pressed last decides, by its own mode.
            if p.mode[i] == AimMode::Hold || self.on(set) {
                self.off();
            } else {
                *self = Toggle { by: Some(set), waits: p.offered && p.aiming != Some(true), since: p.now };
            }
        }
        let Some(i) = SETS.into_iter().position(|s| self.on(s)) else { return false };
        if p.grab || p.mode[i] == AimMode::Hold {
            return self.off();
        }
        if self.waits {
            if !p.held[i] {
                self.off();
            } else if !p.offered {
                (self.waits, self.since) = (false, p.now);
            }
            return false;
        }
        p.aiming == Some(false) && p.now - self.since > RAISE && self.off()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AimMode::{Hold, Toggle as Switch};
    use Set::{Controller, Keyboard};

    struct Run {
        t: Toggle,
        p: Pass,
    }

    impl Run {
        fn new(mode: [AimMode; 2]) -> Run {
            Run { t: Toggle::default(), p: Pass { mode, pressed: [false; 2], held: [false; 2], offered: false, grab: false, aiming: Some(false), now: 0.0 } }
        }
        /// `sec` seconds pass, 60 passes each.
        fn go(&mut self, sec: f64) -> bool {
            (0..(sec * 60.0) as usize).fold(false, |ended, _| {
                self.p.now += 1.0 / 60.0;
                self.t.step(self.p) || ended
            })
        }
        fn press(&mut self, i: usize) {
            self.p.held[i] = true;
            self.p.pressed[i] = true;
            self.p.now += 1.0 / 60.0;
            self.t.step(self.p);
            self.p.pressed[i] = false;
        }
        fn tap(&mut self, i: usize) {
            self.press(i);
            self.go(0.1);
            self.p.held[i] = false;
        }
    }

    #[test]
    fn a_press_starts_and_the_next_ends() {
        let mut r = Run::new([Switch; 2]);
        r.tap(1);
        r.p.aiming = Some(true);
        r.go(5.0);
        assert!(r.t.on(Keyboard) && !r.t.on(Controller));
        r.tap(1);
        assert!(!r.t.on(Keyboard));
    }

    #[test]
    fn ends_when_the_game_lowers_the_gun() {
        let mut r = Run::new([Switch; 2]);
        r.tap(0);
        r.p.aiming = Some(true);
        r.go(1.0);
        r.p.aiming = Some(false);
        assert!(r.go(0.1) && !r.t.on(Controller));
        // And if it never raised it.
        r.tap(0);
        assert!(r.go(0.3) == false && r.t.on(Controller));
        assert!(r.go(0.3) && !r.t.on(Controller));
        r.p.aiming = Some(true);
        r.go(1.0);
        assert!(!r.t.on(Controller), "never back by itself");
        r.tap(0);
        r.p.grab = true;
        assert!(r.go(0.1) && !r.t.on(Controller));
    }

    #[test]
    fn waits_for_the_icon_while_held() {
        let mut r = Run::new([Switch; 2]);
        r.p.offered = true;
        r.tap(1);
        r.go(0.1);
        assert!(!r.t.on(Keyboard));
        r.press(1);
        r.go(2.0);
        r.p.offered = false;
        r.go(0.1);
        r.p.held[1] = false;
        r.p.aiming = Some(true);
        r.go(2.0);
        assert!(r.t.on(Keyboard));
        // The icon coming up while aiming changes nothing.
        r.p.offered = true;
        r.go(1.0);
        assert!(r.t.on(Keyboard));
    }

    #[test]
    fn the_other_device_takes_over() {
        let mut r = Run::new([Hold, Switch]);
        r.tap(1);
        r.p.aiming = Some(true);
        r.press(0);
        assert!(!r.t.on(Keyboard) && !r.t.on(Controller));
        let mut r = Run::new([Switch; 2]);
        r.tap(1);
        r.p.aiming = Some(true);
        r.tap(0);
        assert!(r.t.on(Controller) && !r.t.on(Keyboard));
        r.p.mode[0] = Hold;
        r.go(0.1);
        assert!(!r.t.on(Controller));
    }
}
