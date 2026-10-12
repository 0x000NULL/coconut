//! Coconut's C ABI for the Fruit Basket mobile apps: CORE-ABI v1.0 + v1.1 + v1.3 (fruit-basket-ios
//! docs/CORE-ABI.md; Fig's mapping in ..\fig\docs\ffi-v1.3.md): a 160-wide frame at its own
//! height, the 12-bit button mask for the joystick and fire, v1.3's analog axes for the paddles,
//! and the console switches on Select / Start / L / R. The surface is filled in at M6.
//! Never add frontend dependencies here: the crate must build for aarch64-apple-ios(-sim) and
//! aarch64-linux-android.

/// The minor CORE-ABI version Coconut implements (v1.3).
pub const ABI_MINOR: u32 = 3;

/// The core's version string, for the apps' about screens.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Width of every frame (the TIA's 160 pixels); the height is the frame's own.
pub const FRAME_W: usize = coconut_core::tia::WIDTH;

/// The largest frame, in RGBA bytes.
pub const FRAME_BYTES_MAX: usize = FRAME_W * coconut_core::tia::MAX_LINES * 4;
