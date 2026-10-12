//! What every host does the same way: the desktop frontend and coconut-ffi (the mobile apps)
//! share these, so a game looks, sounds and plays alike on both.
//!
//! - The picture: the lines of a frame a television shows ([`visible`]), at 4:3.
//! - Paddles: a game that polls INPT0-3 every line wants paddles ([`PADDLE_POLLS`]); the host
//!   then turns a knob from a stick or the d-pad ([`turn_knob`]) and hands it to
//!   [`crate::Atari::set_paddle`].
//! - The save-state version both hosts stamp on a state ([`STATE_VERSION`]).

use crate::{PADDLE_MAX, TvType};

/// coconut-core's save-state format. `Atari::save_state` is bincode of the machine with no
/// version field of its own, so a host's state header carries this number: raise it whenever
/// the machine's state layout changes, so older states are refused, not loaded.
pub const STATE_VERSION: u32 = 3;

/// The lines of the frame a television shows: the first (counted from the VSYNC) and how many.
pub fn visible(tv: TvType) -> (usize, usize) {
    match tv {
        TvType::Ntsc => (33, 206),
        TvType::Pal | TvType::Secam => (37, 250),
    }
}

/// INPT0-3 reads in one frame (`bus.pot_reads`) that mark a paddle game: a paddle kernel reads
/// its pot every line (Kaboom!: about 180 a frame), a joystick game at most a handful.
pub const PADDLE_POLLS: u32 = 64;
/// The knob's turn per frame under the keys or the d-pad (a full turn in about a second).
pub const PADDLE_STEP: u16 = PADDLE_MAX / 60;
/// A stick's X below this (of 32767) leaves the knob where the d-pad put it.
pub const PADDLE_DEADZONE: i16 = 4000;

/// One frame of a paddle knob: the stick's X (-32768..32767), when pushed past the dead zone,
/// sets it outright (right = clockwise, toward 0); otherwise left / right turn it by
/// [`PADDLE_STEP`].
pub fn turn_knob(knob: u16, axis: i16, left: bool, right: bool) -> u16 {
    let max = PADDLE_MAX as i32;
    let x = axis as i32;
    let p = if x.abs() >= PADDLE_DEADZONE as i32 {
        max / 2 - x * (max / 2) / 32767
    } else {
        let step = PADDLE_STEP as i32;
        knob as i32 + if left { step } else { 0 } - if right { step } else { 0 }
    };
    p.clamp(0, max) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_follows_the_stick_or_turns_by_steps() {
        assert_eq!(turn_knob(500, 32767, false, false), 0);
        assert_eq!(turn_knob(500, -32768, false, false), PADDLE_MAX);
        assert_eq!(turn_knob(500, 100, false, false), 500, "inside the dead zone");
        assert_eq!(turn_knob(500, 0, true, false), 500 + PADDLE_STEP);
        assert_eq!(turn_knob(5, 0, false, true), 0, "clamped at the stop");
    }
}
