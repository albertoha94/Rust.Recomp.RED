//! Two pieces of the game's code the translation lacks, both on the way out
//! (Phone > Options > Quit game > Yes). The runner does here what they do.
//!
//! - 0x103d0c, the last three instructions of `eglTerminate` (0x103ce8), ARM:
//!   `bne 0x1314b0; moveq r0, #1; bx lr`. red-analyze ended the function
//!   there: that `bne` has the bytes of a Thumb `push`. Nothing was pushed, so
//!   there is no stack and no register to put back; lr is still the caller's.
//! - 0x356d4, the end of the program's start code, Thumb: `bl 0x360f2`, the
//!   game's `exit`, which doesn't return. The data after it was read as code.
//!
//! Mending red-analyze instead would make every player's setup run again.
//! red-reach reads the translation, not this file: known.txt has both.

use crate::{call_guest, Cpu, RC_HALT_TRAP};

#[derive(PartialEq, Debug)]
enum Piece {
    /// Return with this in r0.
    Return(u32),
    /// Go on there; that returns to this one's caller.
    Jump(u32),
    /// Call it, with this lr; it doesn't come back.
    Call(u32, u32),
}

/// What the piece at `t` (no Thumb bit) does, with this Z flag.
fn piece(t: u32, zero: bool) -> Option<Piece> {
    Some(match t {
        0x103d0c if zero => Piece::Return(1),
        0x103d0c => Piece::Jump(0x1314b0),
        0x356d4 => Piece::Call(0x360f2, 0x356d9),
        _ => return None,
    })
}

/// Runs the piece at `t`. False: it isn't one of them.
pub unsafe fn run(c: *mut Cpu, t: u32) -> bool {
    let Some(p) = piece(t, (*c).z != 0) else { return false };
    match p {
        Piece::Return(v) => (*c).r[0] = v,
        Piece::Jump(to) => call_guest(c, to),
        Piece::Call(to, lr) => {
            (*c).r[14] = lr;
            call_guest(c, to);
            // (Only if the game's `exit` came back: a stop, as before.)
            crate::rc_trap(c, t, RC_HALT_TRAP);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ends_of_egl_terminate() {
        assert_eq!(piece(0x103d0c, true), Some(Piece::Return(1)));
        assert_eq!(piece(0x103d0c, false), Some(Piece::Jump(0x1314b0)));
    }

    #[test]
    fn the_games_exit_and_nothing_else() {
        for z in [false, true] {
            assert_eq!(piece(0x356d4, z), Some(Piece::Call(0x360f2, 0x356d9)));
            for t in [0, 0x103ce8, 0x103d08, 0x103d10, 0x356cc, 0x356d8, 0x7ffb4] {
                assert_eq!(piece(t, z), None);
            }
        }
    }
}
