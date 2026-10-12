//! Keyboard (minifb) and gamepad (gilrs) -> the host's input mask; the gamepads themselves are
//! `basket_app::pads` (one port, `Ports::Assigned`).
//!
//! [`VCS_BUTTONS`] describes the ten buttons to the generic input code in CORE-ABI's bit order
//! (A B Select Start Right Left Up Down R L, bit 0 to 9), with this mapping onto the
//! 2600: A and B both fire (the CX40 joystick has one button), Select is GAME SELECT, Start is
//! GAME RESET, and L / R flip the left / right difficulty switch (on the press; the app keeps
//! the switch where it lands). The live layouts are `ui::input::KeyMap` and `ui::input::PadMap`;
//! the tables here are their defaults.

use crate::ui::input::{ButtonSet, KeyMap, MenuRoles, PadMap};
use gilrs::Button;
use minifb::Key;

/// Fire (CORE-ABI's A).
pub const FIRE_A: u16 = 1 << 0;
/// Fire too (CORE-ABI's B; Back in the menus).
pub const B: u16 = 1 << 1;
/// GAME SELECT, held while pressed.
pub const SELECT: u16 = 1 << 2;
/// GAME RESET, held while pressed (CORE-ABI's Start).
pub const RESET: u16 = 1 << 3;
pub const RIGHT: u16 = 1 << 4;
pub const LEFT: u16 = 1 << 5;
pub const UP: u16 = 1 << 6;
pub const DOWN: u16 = 1 << 7;
/// The right difficulty switch: each press flips it between A and B.
pub const R_DIFF: u16 = 1 << 8;
/// The left difficulty switch.
pub const L_DIFF: u16 = 1 << 9;

/// Every button bit.
pub const ALL: u16 = 0x3FF;

/// The settings file's button names, in bit order.
pub const NAMES: [&str; 10] = ["FIRE", "FIRE_B", "SELECT", "RESET", "RIGHT", "LEFT", "UP", "DOWN", "RIGHT_DIFF", "LEFT_DIFF"];

/// The buttons, ordered as the mask's bits, and the ones the menus use: Fire (A) confirms, B
/// backs out, the difficulty buttons (L / R) turn pages, RESET (Start) starts.
pub const VCS_BUTTONS: ButtonSet = ButtonSet {
    names: &NAMES,
    bits: &[FIRE_A, B, SELECT, RESET, RIGHT, LEFT, UP, DOWN, R_DIFF, L_DIFF],
    roles: MenuRoles {
        up: UP,
        down: DOWN,
        left: LEFT,
        right: RIGHT,
        confirm: FIRE_A,
        back: B,
        prev_page: L_DIFF,
        next_page: R_DIFF,
        start: RESET,
    },
};

/// The button bit of a button name, as the generic code wants it.
pub fn bit(name: &str) -> u16 {
    NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| VCS_BUTTONS.bits[i]).unwrap_or(0)
}

pub fn default_keymap() -> KeyMap {
    KeyMap::new(VCS_BUTTONS, KEYBOARD_MAP)
}

pub fn default_padmap() -> PadMap {
    PadMap::new(VCS_BUTTONS, GAMEPAD_MAP)
}

/// Default keyboard layout, as on the other fruits: X = A (fire, and confirm), Z = B (fire, and
/// back); Right Shift = GAME SELECT, Enter = GAME RESET; Q / W = the left / right difficulty;
/// arrows.
pub const KEYBOARD_MAP: &[(Key, u16)] = &[
    (Key::X, FIRE_A),
    (Key::Z, B),
    (Key::RightShift, SELECT),
    (Key::Enter, RESET),
    (Key::Right, RIGHT),
    (Key::Left, LEFT),
    (Key::Up, UP),
    (Key::Down, DOWN),
    (Key::W, R_DIFF),
    (Key::Q, L_DIFF),
];

/// Default gamepad layout by position (CORE-ABI: A east, B south): either face button fires,
/// Back = GAME SELECT, Start = GAME RESET, the bumpers flip the difficulty switches.
pub const GAMEPAD_MAP: &[(Button, u16)] = &[
    (Button::East, FIRE_A),
    (Button::South, B),
    (Button::Select, SELECT),
    (Button::Start, RESET),
    (Button::DPadRight, RIGHT),
    (Button::DPadLeft, LEFT),
    (Button::DPadUp, UP),
    (Button::DPadDown, DOWN),
    (Button::RightTrigger, R_DIFF),
    (Button::LeftTrigger, L_DIFF),
];

/// How long SELECT+RESET must be held to open the pause menu from a pad.
pub const PAD_PAUSE_HOLD: std::time::Duration = std::time::Duration::from_secs(1);

/// The controller route to the pause menu (the Fruit Basket couch convention): the Guide button,
/// or Select+Start held for [`PAD_PAUSE_HOLD`]. The hold fires once; both buttons must be
/// released before it can fire again. The game still sees them.
#[derive(Debug, Default)]
pub struct PadPause {
    held_since: Option<std::time::Instant>,
    fired: bool,
}

impl PadPause {
    /// `pad_pressed`: pad buttons that went down this frame; `mask`: the buttons held now. True
    /// when the pause menu should toggle.
    pub fn update(&mut self, pad_pressed: &[Button], mask: u16, now: std::time::Instant) -> bool {
        let combo = SELECT | RESET;
        let mut toggle = pad_pressed.contains(&Button::Mode);
        if mask & combo == combo {
            let since = *self.held_since.get_or_insert(now);
            if !self.fired && now.duration_since(since) >= PAD_PAUSE_HOLD {
                self.fired = true;
                toggle = true;
            }
        } else {
            self.held_since = None;
            self.fired = false;
        }
        toggle
    }
}

/// Drop simultaneous opposite directions (possible when keyboard and pad disagree): a joystick
/// cannot close both switches of an axis, and games misbehave on it.
pub fn sanitize(mask: u16) -> u16 {
    let mut m = mask & ALL;
    if m & (LEFT | RIGHT) == (LEFT | RIGHT) {
        m &= !(LEFT | RIGHT);
    }
    if m & (UP | DOWN) == (UP | DOWN) {
        m &= !(UP | DOWN);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use basket_app::pads::stick_to_dpad;

    const ROLES: &MenuRoles = &VCS_BUTTONS.roles;

    #[test]
    fn pad_pause_is_guide_or_a_one_second_select_reset_hold() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let combo = SELECT | RESET;
        let mut p = PadPause::default();
        assert!(p.update(&[Button::Mode], 0, at(0)), "Guide toggles at once");
        assert!(!p.update(&[], 0, at(16)));
        assert!(!p.update(&[], combo, at(100)));
        assert!(!p.update(&[], combo | FIRE_A, at(1099)));
        assert!(p.update(&[], combo, at(1100)), "a 1 s hold fires");
        assert!(!p.update(&[], combo, at(3000)), "once per hold");
        assert!(!p.update(&[], RESET, at(3016)));
        assert!(!p.update(&[], combo, at(3600)));
        assert!(p.update(&[], combo, at(4600)), "release, then hold again");
    }

    #[test]
    fn the_set_is_core_abis_bit_order() {
        assert_eq!(VCS_BUTTONS.names.len(), VCS_BUTTONS.bits.len());
        for (n, b) in VCS_BUTTONS.names.iter().zip(VCS_BUTTONS.bits) {
            assert_eq!(bit(n), *b, "{n}");
        }
        assert!(VCS_BUTTONS.bits.iter().enumerate().all(|(i, b)| *b == 1 << i), "the mask's bit order");
        assert_eq!(VCS_BUTTONS.bits.iter().fold(0, |m, b| m | b), ALL);
        assert_eq!(bit("nonsense"), 0);
        // CORE-ABI: A B Select Start Right Left Up Down R L
        assert_eq!((FIRE_A, B, SELECT, RESET, RIGHT, LEFT, UP, DOWN, R_DIFF, L_DIFF), (1, 2, 4, 8, 16, 32, 64, 128, 256, 512));
    }

    #[test]
    fn default_maps_match_the_tables_and_never_take_a_hotkey() {
        let m = default_keymap();
        for (k, b) in [(Key::X, FIRE_A), (Key::Z, B), (Key::Q, L_DIFF), (Key::W, R_DIFF), (Key::RightShift, SELECT), (Key::Enter, RESET)] {
            assert_eq!(m.key_for(b), k);
        }
        assert_eq!(m.mask(|k| matches!(k, Key::X | Key::Left)), FIRE_A | LEFT);
        for k in &m.keys {
            assert!(!crate::debug_ui::HOTKEYS.iter().any(|(h, _)| h == k), "{k:?} is a hotkey");
        }
        let p = default_padmap();
        assert_eq!((p.button_for(FIRE_A), p.button_for(B)), (Button::East, Button::South));
        assert_eq!(p.mask(|b| matches!(b, Button::South | Button::DPadLeft)), B | LEFT);
        // the menus: X confirms, Z backs out, Q/W page, Enter starts
        let acts = crate::ui::input::actions(&m, &[Key::X, Key::Z, Key::Q, Key::W, Key::Enter], &[Key::Up], 0, 0);
        use crate::ui::input::Action::*;
        assert_eq!(acts, vec![Up, Confirm, Back, PrevPage, NextPage, Start]);
    }

    #[test]
    fn stick_mapping() {
        assert_eq!(stick_to_dpad(0.0, 0.0, 0.5, ROLES), 0);
        assert_eq!(stick_to_dpad(1.0, 0.0, 0.5, ROLES), RIGHT);
        assert_eq!(stick_to_dpad(-0.6, 0.9, 0.5, ROLES), LEFT | UP);
        assert_eq!(stick_to_dpad(0.0, -1.0, 0.5, ROLES), DOWN);
    }

    #[test]
    fn sanitize_opposites() {
        assert_eq!(sanitize(LEFT | RIGHT | FIRE_A), FIRE_A);
        assert_eq!(sanitize(UP | DOWN | LEFT), LEFT);
        assert_eq!(sanitize(0xFFFF), ALL & !(LEFT | RIGHT | UP | DOWN));
    }
}
