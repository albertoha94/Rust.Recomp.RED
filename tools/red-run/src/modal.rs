//! The game keeps running while macOS runs an event loop of its own inside
//! ours: the menu the green button shows when the pointer rests on it, a
//! window resize, a menu of the menu bar. Each of those returns only when
//! it ends, from inside SDL's event pump: before, the game stood still
//! (and its picture froze) until then.
//!
//! The events are pumped here, outside the window's borrow, with a run loop
//! timer (in the common modes, which those loops run) that calls the run
//! loop's `tick` (a pass with no input) while one pump has been going on for
//! longer than a pass would take. Then the queue is closed with SDL's poll
//! sentinel, so the window's own poll takes the events without pumping again.

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: *const c_void;
        fn CFRunLoopGetMain() -> *mut c_void;
        fn CFRunLoopTimerCreate(
            alloc: *const c_void,
            fire: f64,
            interval: f64,
            flags: usize,
            order: isize,
            callout: extern "C" fn(*mut c_void, *mut c_void),
            context: *mut c_void,
        ) -> *mut c_void;
        fn CFRunLoopAddTimer(rl: *mut c_void, timer: *mut c_void, mode: *const c_void);
        fn CFAbsoluteTimeGetCurrent() -> f64;
    }

    /// A pump taking longer than this is in a loop of the system's own.
    const STUCK: Duration = Duration::from_millis(40);
    /// How often the timer looks (a 120 Hz screen's frame).
    const EVERY: f64 = 1.0 / 120.0;

    thread_local! {
        /// The run loop's tick while a pump is going on, and when it began.
        static TICK: Cell<Option<(*mut (dyn FnMut() + 'static), Instant)>> = const { Cell::new(None) };
        static IN_TICK: Cell<bool> = const { Cell::new(false) };
        static TIMER: Cell<bool> = const { Cell::new(false) };
        static LOGGED: Cell<bool> = const { Cell::new(false) };
    }

    extern "C" fn fire(_timer: *mut c_void, _info: *mut c_void) {
        let Some((tick, since)) = TICK.get() else { return };
        if since.elapsed() < STUCK || IN_TICK.get() {
            return;
        }
        if !LOGGED.replace(true) {
            println!("window: the system held the event pump (a menu, a resize, full screen), the game went on meanwhile");
        }
        IN_TICK.set(true);
        // SAFETY: `pump` set it from a closure that outlives the pump, and
        // clears it before returning.
        unsafe { (*tick)() };
        IN_TICK.set(false);
    }

    pub fn pump(tick: &mut dyn FnMut()) {
        if !TIMER.replace(true) {
            unsafe {
                let t = CFRunLoopTimerCreate(std::ptr::null(), CFAbsoluteTimeGetCurrent() + EVERY, EVERY, 0, 0, fire, std::ptr::null_mut());
                CFRunLoopAddTimer(CFRunLoopGetMain(), t, kCFRunLoopCommonModes);
            }
        }
        // SAFETY (lifetime): the pointer is only used until TICK is cleared below.
        let tick: *mut (dyn FnMut() + '_) = tick;
        let tick: *mut (dyn FnMut() + 'static) = unsafe { std::mem::transmute(tick) };
        TICK.set(Some((tick, Instant::now())));
        unsafe {
            use sdl2::sys::*;
            SDL_PumpEvents();
            // What SDL_PollEvent does when it pumps: a sentinel ends this
            // pass's events (and keeps the poll from pumping again; with an
            // older one still queued, SDL skips that one).
            let mut e: SDL_Event = std::mem::zeroed();
            e.type_ = SDL_EventType::SDL_POLLSENTINEL as u32;
            SDL_PushEvent(&mut e);
        }
        TICK.set(None);
    }
}

/// A quit (the Dock, the menu bar, the system shutting down) waits in SDL's
/// queue.
pub fn quit_asked() -> bool {
    // SAFETY: looks at SDL's queue only.
    unsafe { sdl2::sys::SDL_HasEvent(sdl2::sys::SDL_EventType::SDL_QUIT as u32) == sdl2::sys::SDL_bool::SDL_TRUE }
}

/// Pumps the window system's events (see the top of this file). `tick` runs
/// a pass of the game with no input; elsewhere than macOS it is not used (the
/// window's poll pumps the events).
pub fn pump_events(tick: &mut dyn FnMut()) {
    #[cfg(target_os = "macos")]
    mac::pump(tick);
    #[cfg(not(target_os = "macos"))]
    let _ = tick;
}
