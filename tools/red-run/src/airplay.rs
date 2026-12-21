//! Hooks on the Airplay SDK loader (RE:D's `__text` outside the game blob).
//!
//! Addresses are from resident evil DEGENERATION 1.03.00 (the only build the
//! port accepts, see red-analyze ipa.rs), all named in its symbol table.

use crate::{Cpu, Host};

/// `_s3eStackSwitchIsEnabled`: the loader runs the game in a fibre with its
/// own stack and switches stacks around every loader call (hand-written ARM).
/// The recompiled C keeps one host stack per guest thread, so the port says
/// "disabled": the loader then calls the game directly, and its import thunks
/// call loader functions without switching.
pub const STACK_SWITCH_IS_ENABLED: u32 = 0x2912c;
/// `_s3eStackSwitchIsSwapDisabled`: asked by `s3eStackSwitchCallS3EFuncR12`
/// (every game -> loader call). It says "no switch" only when the current
/// stack is already the loader's; with switching off there is no loader
/// stack, so answer 1 (no switch, keep r9) every time.
pub const STACK_SWITCH_IS_SWAP_DISABLED: u32 = 0x290ec;

/// `_s3eStackSwitchCallS3EFuncR12`: every game -> loader call (import thunks
/// put the loader function in ip). Without a stack switch its no-switch path
/// calls the function with 9 registers pushed on the stack, so a function
/// with stack arguments reads the wrong words. Done natively instead: the
/// arguments the switch path would copy (8 words from sp + 4) go below sp,
/// then the function runs with r0-r3 as given.
pub const STACK_SWITCH_CALL: u32 = 0x291ac;

/// The game's import thunk for `s3eDeviceYield`.
const DEVICE_YIELD_THUNK: u32 = 0x132c58;
/// The return address of the `s3eDeviceYield(0)` in the game's play-and-wait
/// loop (0xef7cc: play a sound, spin until it has ended or
/// `maxPlaySoundWaitTime`, 5000 ms, has passed; Continue on the title plays
/// "zombiemoan" through it). On the iPhone the sound mixer runs on its own
/// audio thread meanwhile; here it runs from the main run loop, which gets no
/// turn while the game thread spins, so the sound never ended and every
/// Continue waited the full 5 s. Yielding there lets the run loop mix it.
const PLAY_WAIT_YIELD_LR: u32 = 0xef839;

pub fn hooks() -> [u32; 4] {
    [STACK_SWITCH_IS_ENABLED, STACK_SWITCH_IS_SWAP_DISABLED, STACK_SWITCH_CALL, DEVICE_YIELD_THUNK]
}

/// Some(r) to answer for the game function at `addr` (1 = skip it, its result
/// in r0), None to let it run.
pub fn on_enter(h: &mut Host, c: &mut Cpu, addr: u32) -> Option<i32> {
    match addr {
        STACK_SWITCH_CALL => {
            let (sp, target, lr) = (c.r[13], c.r[12], c.r[14]);
            let below = sp - 0x20;
            for k in 0..8 {
                h.wr32(below + 4 * k, h.rd32(sp + 4 + 4 * k));
            }
            c.r[13] = below;
            c.r[14] = lr;
            unsafe { crate::call_guest(c, target) };
            c.r[13] = sp;
            c.r[14] = lr;
            // As the original leaves them.
            c.r[12] = 0;
            c.r[2] = 0;
            c.r[3] = 0;
            Some(1)
        }
        DEVICE_YIELD_THUNK => {
            if c.r[14] == PLAY_WAIT_YIELD_LR {
                crate::threads::yield_now(h);
            }
            None
        }
        STACK_SWITCH_IS_ENABLED => {
            c.r[0] = 0;
            Some(1)
        }
        STACK_SWITCH_IS_SWAP_DISABLED => {
            c.r[0] = 1;
            Some(1)
        }
        _ => None,
    }
}
