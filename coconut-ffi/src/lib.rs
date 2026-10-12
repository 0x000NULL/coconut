//! Coconut's C ABI for the Fruit Basket mobile apps: `fb_coconut_*`, as specified by
//! fruit-basket-ios `docs/CORE-ABI.md`: all of v1.0 and v1.1, and of v1.3 the 4:3 flag and the
//! analog axes (for the paddles). Nothing of v1.2 (one screen, no touch, no lid) and none of
//! v1.3's discs, memory cards, pad kinds or rumble (a 2600 has none). The mapping is
//! `docs/ffi-v1.3.md`. This crate is an rlib; each app's one native library links it. Never add
//! frontend dependencies here: it must build for aarch64-apple-ios(-sim) and
//! aarch64-linux-android.
//!
//! Every function accepts a NULL core and returns an error or zero. No panic crosses the
//! boundary: each body runs under `catch_unwind`, and a panic poisons the core, so every later
//! call returns `FB_ERR_PANIC` or zero until `fb_coconut_destroy`.
//!
//! The frame is the lines a television shows (`host::visible`: 160 x 206 NTSC), converted here
//! once per frame into a buffer whose pointer never moves, as the desktop frontend shows it.
//! Buttons, axes, the console's switch positions and paddle mode are host inputs: the core keeps
//! the last values the app set and re-applies them after a reset and a state load.
//!
//! # Safety
//!
//! The functions are `unsafe` because they take raw pointers. Every pointer must be NULL or valid
//! for the documented length for the duration of the call; a core must come from
//! `fb_coconut_create`, not yet destroyed, and be used from one thread at a time. A state buffer
//! goes back through `fb_coconut_buffer_free` with the length it was returned with.

#![allow(clippy::missing_safety_doc)] // the shared contract above covers every function

use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

use coconut_core::{Atari, Switches, TvType, host, joy};

pub const ABI_VERSION: u32 = 1;
/// The minor CORE-ABI version Coconut implements (v1.3).
pub const ABI_MINOR: u32 = 3;
/// The core's version string, for the apps' about screens.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What `fb_coconut_audio_read` produces.
pub const SAMPLE_RATE: u32 = 48_000;
/// The audio ring keeps at most this many stereo frames (200 ms); older ones are dropped.
pub const AUDIO_CAP: usize = SAMPLE_RATE as usize / 5;
/// Width of every frame (the TIA's 160 pixels).
pub const FRAME_W: u32 = coconut_core::tia::WIDTH as u32;
/// The picture's lines (`host::visible`): NTSC 206, PAL 250.
pub const FRAME_H_NTSC: u32 = 206;
pub const FRAME_H_PAL: u32 = 250;
/// The largest frame, RGBA (a 250-line PAL picture).
pub const MAX_FRAME_BYTES: usize = (FRAME_W * 250 * 4) as usize;
/// The CPU clock (3579545 / 3 Hz) over 262 lines of 76 cycles, reduced: about 59.923 Hz.
pub const FPS_NTSC: (u32, u32) = (3_579_545, 59_736);
/// 160 columns at 103/60 of a line's height fill 4:3 over 206 lines.
pub const TV_PAR_NTSC: (u32, u32) = (103, 60);
/// The PAL CPU clock (3546894 / 3 Hz) over 312 lines of 76 cycles, reduced: about 49.861 Hz.
pub const FPS_PAL: (u32, u32) = (45_473, 912);
/// 160 columns at 25/12 of a line's height fill 4:3 over 250 lines.
pub const TV_PAR_PAL: (u32, u32) = (25, 12);
/// Coconut's state format: magic, version, the cartridge's identity, then the machine.
pub const STATE_MAGIC: [u8; 4] = *b"CCNT";
pub const STATE_VERSION: u32 = host::STATE_VERSION;

/// CORE-ABI mask bits (by position) as the 2600 reads them; the same mapping as the desktop
/// frontend (`coconut-frontend/src/input.rs`).
pub mod mask {
    /// Fire (the CX40 joystick has one button: A and B both fire); in paddle mode, the paddle's
    /// button.
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    /// GAME SELECT, held while pressed.
    pub const SELECT: u32 = 1 << 2;
    /// GAME RESET, held while pressed.
    pub const START: u32 = 1 << 3;
    pub const RIGHT: u32 = 1 << 4;
    pub const LEFT: u32 = 1 << 5;
    pub const UP: u32 = 1 << 6;
    pub const DOWN: u32 = 1 << 7;
    /// R and L: each press flips the right / left difficulty switch (A <-> B).
    pub const R: u32 = 1 << 8;
    pub const L: u32 = 1 << 9;
    /// X: each press flips TV TYPE (colour <-> B/W), for the app's menu toggle.
    pub const X: u32 = 1 << 10;
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbStatus {
    Ok = 0,
    ErrArg = 1,
    ErrRom = 2,
    ErrBios = 3,
    ErrState = 4,
    ErrSave = 5,
    ErrPanic = 6,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FbInfo {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub sample_rate: u32,
    pub ports: u32,
}

/// CORE-ABI v1.1 `FbDisplayFlags`, unchanged (fbcore's `assert_v1_1_types!`). The 4:3 bit is the
/// v1.3 constant [`FB_DISPLAY_ASPECT_4_3`], not a variant here.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbDisplayFlags {
    DisplayVariableSize = 1 << 0,
}

/// v1.3. In `FbDisplay.flags`: every frame fills a 4:3 picture, whatever its size.
pub const FB_DISPLAY_ASPECT_4_3: u32 = 2; // 1 << 1

/// CORE-ABI v1.1 `FbDisplay`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FbDisplay {
    pub base_width: u32,
    pub base_height: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub tv_par_num: u32,
    pub tv_par_den: u32,
    pub flags: u32,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The joystick bits a port's mask holds.
fn joystick(m: u32) -> u8 {
    let mut j = 0;
    for (bit, v) in [(mask::RIGHT, joy::RIGHT), (mask::LEFT, joy::LEFT), (mask::UP, joy::UP), (mask::DOWN, joy::DOWN)] {
        if m & bit != 0 {
            j |= v;
        }
    }
    // A joystick cannot close both switches of an axis.
    if j & (joy::LEFT | joy::RIGHT) == joy::LEFT | joy::RIGHT {
        j &= !(joy::LEFT | joy::RIGHT);
    }
    if j & (joy::UP | joy::DOWN) == joy::UP | joy::DOWN {
        j &= !(joy::UP | joy::DOWN);
    }
    if m & (mask::A | mask::B) != 0 {
        j |= joy::FIRE;
    }
    j
}

/// A cartridge the 6507 can start: its reset vector (in the power-on bank) points into the
/// cartridge. Anything else (4096 zero bytes, a text file of a valid size) is `FB_ERR_ROM`.
fn bootable(a: &Atari) -> bool {
    let lo = a.bus.cart.peek(0x1FFC) as u16;
    let hi = a.bus.cart.peek(0x1FFD) as u16;
    (hi << 8 | lo) & 0x1000 != 0
}

/// One emulated 2600 behind an opaque `FbCore*`.
pub struct FbCore {
    atari: Atari,
    poisoned: Cell<bool>,
    /// The cartridge image, for reset and the states' identity.
    image: Vec<u8>,
    /// RGBA8888, allocated once at [`MAX_FRAME_BYTES`]; the frame at `frame` size, packed.
    rgba: Vec<u8>,
    scratch: Vec<u8>,
    frame: (u32, u32),
    audio: VecDeque<[i16; 2]>,
    chunk: Vec<[i16; 2]>,
    // Host inputs, re-applied after reset and state load.
    masks: [u32; 2],
    axes: [i16; 2],
    left_a: bool,
    right_a: bool,
    bw: bool,
    /// Paddle mode (the game polls the paddle ports; `host::PADDLE_POLLS`): port p's stick X
    /// and left / right turn paddle p (both on the left jack), its fire is the paddle's button.
    paddles: bool,
    knobs: [u16; 2],
}

impl FbCore {
    fn new(atari: Atari, image: Vec<u8>) -> FbCore {
        let mut core = FbCore {
            atari,
            poisoned: Cell::new(false),
            image,
            rgba: vec![0; MAX_FRAME_BYTES],
            scratch: Vec::with_capacity(coconut_core::tia::WIDTH * coconut_core::tia::MAX_LINES * 4),
            frame: (0, 0),
            audio: VecDeque::with_capacity(AUDIO_CAP),
            chunk: Vec::with_capacity(2048),
            masks: [0; 2],
            axes: [0; 2],
            left_a: false,
            right_a: false,
            bw: false,
            paddles: false,
            knobs: [coconut_core::PADDLE_MAX / 2; 2],
        };
        core.apply_host_inputs();
        core.convert_frame();
        core
    }

    /// Hands the app's buttons, knobs and switch positions to the machine.
    fn apply_host_inputs(&mut self) {
        let [m0, m1] = self.masks;
        if self.paddles {
            // Both paddles plug into the left jack: paddle 0's button is its RIGHT line (SWCHA
            // D7), paddle 1's its LEFT line (D6).
            let mut left = 0;
            for (p, (fire, line)) in [(m0, joy::RIGHT), (m1, joy::LEFT)].into_iter().enumerate() {
                self.atari.set_paddle(p, Some(self.knobs[p]));
                if fire & (mask::A | mask::B) != 0 {
                    left |= line;
                }
            }
            self.atari.set_joystick(0, left);
            self.atari.set_joystick(1, 0);
        } else {
            self.atari.set_paddle(0, None);
            self.atari.set_paddle(1, None);
            self.atari.set_joystick(0, joystick(m0));
            self.atari.set_joystick(1, joystick(m1));
        }
        self.atari.set_switches(Switches {
            reset: m0 & mask::START != 0,
            select: m0 & mask::SELECT != 0,
            color: !self.bw,
            left_a: self.left_a,
            right_a: self.right_a,
        });
    }

    fn set_input(&mut self, port: usize, m: u32) {
        if port == 0 {
            let pressed = m & !self.masks[0];
            if pressed & mask::R != 0 {
                self.right_a = !self.right_a;
            }
            if pressed & mask::L != 0 {
                self.left_a = !self.left_a;
            }
            if pressed & mask::X != 0 {
                self.bw = !self.bw;
            }
        }
        self.masks[port] = m;
        self.apply_host_inputs();
    }

    /// Power cycle: the same cartridge powered on afresh; the host inputs stay.
    fn reset(&mut self) {
        let tv = self.atari.tv;
        if let Ok(mut a) = Atari::from_image(&self.image) {
            a.set_tv(tv);
            self.atari = a;
        }
        self.audio.clear();
        self.apply_host_inputs();
        self.convert_frame();
    }

    fn identity(&self) -> u64 {
        fnv1a(&self.image)
    }

    fn state_save(&self) -> Vec<u8> {
        let machine = self.atari.save_state();
        let mut out = Vec::with_capacity(16 + machine.len());
        out.extend_from_slice(&STATE_MAGIC);
        out.extend_from_slice(&STATE_VERSION.to_le_bytes());
        out.extend_from_slice(&self.identity().to_le_bytes());
        out.extend_from_slice(&machine);
        out
    }

    fn load_state(&mut self, data: &[u8]) -> FbStatus {
        let Some(machine) = parse_state(data, self.identity()) else { return FbStatus::ErrState };
        if self.atari.load_state(machine).is_err() {
            return FbStatus::ErrState;
        }
        // Audio queued before the load belongs to the old timeline.
        self.audio.clear();
        self.apply_host_inputs();
        self.convert_frame();
        FbStatus::Ok
    }

    /// The visible window of the last frame into the RGBA buffer (black below a short frame).
    fn convert_frame(&mut self) {
        let (top, lines) = host::visible(self.atari.tv);
        // frame_rgba appends
        self.scratch.clear();
        self.atari.frame_rgba(&mut self.scratch);
        let row = FRAME_W as usize * 4;
        let have = self.scratch.len() / row;
        for y in 0..lines {
            let dst = &mut self.rgba[y * row..(y + 1) * row];
            if top + y < have {
                dst.copy_from_slice(&self.scratch[(top + y) * row..(top + y + 1) * row]);
            } else {
                dst.as_chunks_mut::<4>().0.fill([0, 0, 0, 255]);
            }
        }
        self.frame = (FRAME_W, lines as u32);
    }

    fn run_frame(&mut self) {
        if self.paddles {
            for p in 0..2 {
                let m = self.masks[p];
                self.knobs[p] = host::turn_knob(self.knobs[p], self.axes[p], m & mask::LEFT != 0, m & mask::RIGHT != 0);
            }
        }
        self.apply_host_inputs();
        self.atari.bus.pot_reads = 0;
        self.atari.run_frame();
        if !self.paddles && self.atari.bus.pot_reads >= host::PADDLE_POLLS {
            self.paddles = true;
            self.apply_host_inputs();
        }
        self.atari.drain_audio_at(SAMPLE_RATE as f64, &mut self.chunk);
        self.audio.extend(self.chunk.drain(..));
        let excess = self.audio.len().saturating_sub(AUDIO_CAP);
        self.audio.drain(..excess);
        self.convert_frame();
    }

    /// The standard's picture height, frame rate and pixel aspect (fixed at create).
    fn standard(&self) -> (u32, (u32, u32), (u32, u32)) {
        match self.atari.tv {
            TvType::Ntsc => (FRAME_H_NTSC, FPS_NTSC, TV_PAR_NTSC),
            TvType::Pal | TvType::Secam => (FRAME_H_PAL, FPS_PAL, TV_PAR_PAL),
        }
    }

    fn info(&self) -> FbInfo {
        let (h, (fps_num, fps_den), _) = self.standard();
        FbInfo { width: FRAME_W, height: h, fps_num, fps_den, sample_rate: SAMPLE_RATE, ports: 2 }
    }

    fn display(&self) -> FbDisplay {
        let (h, _, (par_num, par_den)) = self.standard();
        FbDisplay {
            base_width: FRAME_W,
            base_height: h,
            max_width: FRAME_W,
            max_height: h,
            tv_par_num: par_num,
            tv_par_den: par_den,
            flags: FB_DISPLAY_ASPECT_4_3,
        }
    }
}

/// The machine bytes of a state, if its magic, version and cartridge match.
fn parse_state(data: &[u8], want: u64) -> Option<&[u8]> {
    if data.len() < 16 || data[..4] != STATE_MAGIC {
        return None;
    }
    let version = u32::from_le_bytes(data[4..8].try_into().ok()?);
    let id = u64::from_le_bytes(data[8..16].try_into().ok()?);
    (version == STATE_VERSION && id == want).then_some(&data[16..])
}

/// The machine behind a core, for this crate's tests (not part of the C ABI).
#[doc(hidden)]
pub fn machine(core: &FbCore) -> &Atari {
    &core.atari
}

/// Paddle mode, for this crate's tests (not part of the C ABI).
#[doc(hidden)]
pub fn paddle_mode(core: &FbCore) -> (bool, [u16; 2]) {
    (core.paddles, core.knobs)
}

/// Run `f` on a live core: `dead` for NULL or a poisoned core, and on a panic (which poisons it).
unsafe fn with_ref<T>(core: *const FbCore, dead: T, f: impl FnOnce(&FbCore) -> T) -> T {
    let Some(c) = (unsafe { core.as_ref() }) else { return dead };
    if c.poisoned.get() {
        return dead;
    }
    match catch_unwind(AssertUnwindSafe(|| f(c))) {
        Ok(v) => v,
        Err(_) => {
            c.poisoned.set(true);
            dead
        }
    }
}

unsafe fn with_mut<T>(core: *mut FbCore, dead: T, f: impl FnOnce(&mut FbCore) -> T) -> T {
    let Some(c) = (unsafe { core.as_mut() }) else { return dead };
    if c.poisoned.get() {
        return dead;
    }
    match catch_unwind(AssertUnwindSafe(|| f(&mut *c))) {
        Ok(v) => v,
        Err(_) => {
            c.poisoned.set(true);
            dead
        }
    }
}

/// The status for a call on `core` that cannot run: NULL is a bad argument, poisoned a panic.
unsafe fn dead_status(core: *const FbCore) -> FbStatus {
    if core.is_null() { FbStatus::ErrArg } else { FbStatus::ErrPanic }
}

/// The status for a bad argument: `FB_ERR_ARG`, or `FB_ERR_PANIC` if the core is poisoned.
unsafe fn bad_arg(core: *const FbCore) -> FbStatus {
    match unsafe { core.as_ref() } {
        Some(c) if c.poisoned.get() => FbStatus::ErrPanic,
        _ => FbStatus::ErrArg,
    }
}

unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if ptr.is_null() || len == 0 { None } else { Some(unsafe { std::slice::from_raw_parts(ptr, len) }) }
}

fn give(core: Option<FbCore>, status: FbStatus, out: *mut FbStatus) -> *mut FbCore {
    let (ptr, status) = match core {
        Some(c) => (Box::into_raw(Box::new(c)), FbStatus::Ok),
        None => (std::ptr::null_mut(), status),
    };
    if let Some(out) = unsafe { out.as_mut() } {
        *out = status;
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn fb_coconut_abi_version() -> u32 {
    ABI_VERSION
}

/// v1.1+: 3.
#[unsafe(no_mangle)]
pub extern "C" fn fb_coconut_abi_minor() -> u32 {
    ABI_MINOR
}

/// Create a core from a cartridge image in memory (.a26 bytes; unzipping is the app's job). The
/// bankswitching scheme is detected from the size and signatures, and the standard (NTSC or PAL)
/// from the frames the game draws (`host::probe_standard`). `bios` is ignored (the
/// 2600 has none); pass NULL/0. An image no scheme fits, or one whose reset vector points
/// outside the cartridge, is `FB_ERR_ROM`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_create(
    rom: *const u8,
    rom_len: usize,
    _bios: *const u8,
    _bios_len: usize,
    out: *mut FbStatus,
) -> *mut FbCore {
    let Some(rom) = (unsafe { bytes(rom, rom_len) }) else { return give(None, FbStatus::ErrArg, out) };
    let core = catch_unwind(|| {
        let mut atari = Atari::from_image(rom).ok()?;
        if !bootable(&atari) {
            return None;
        }
        // NTSC or PAL by the frames the game draws, fixed for the core's lifetime.
        atari.set_tv(host::probe_standard(&atari));
        Some(FbCore::new(atari, rom.to_vec()))
    });
    give(core.ok().flatten(), FbStatus::ErrRom, out)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_destroy(core: *mut FbCore) {
    if !core.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(core) })));
    }
}

/// NTSC 160 x 206 at 3579545/59736 fps (about 59.923); PAL 160 x 250 at 45473/912 (about
/// 49.861); 48 kHz, two ports.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_info(core: *const FbCore) -> FbInfo {
    unsafe { with_ref(core, FbInfo::default(), FbCore::info) }
}

/// v1.1. Constant: base and max 160 x 206 (PAL 250), pixel aspect 103/60 (PAL 25/12), always 4:3
/// (`FB_DISPLAY_ASPECT_4_3`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_display(core: *const FbCore) -> FbDisplay {
    unsafe { with_ref(core, FbDisplay::default(), FbCore::display) }
}

/// v1.1. The frame `fb_coconut_framebuffer` holds (160 x 206, PAL 250); a NULL or poisoned core writes
/// 0 x 0. NULL pointers are skipped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_frame_size(core: *const FbCore, width: *mut u32, height: *mut u32) {
    let (w, h) = unsafe { with_ref(core, (0, 0), |c| c.frame) };
    if let Some(p) = unsafe { width.as_mut() } {
        *p = w;
    }
    if let Some(p) = unsafe { height.as_mut() } {
        *p = h;
    }
}

/// Power cycle. Buttons, axes, the switch positions and paddle mode stay as the app left them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_reset(core: *mut FbCore) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    unsafe {
        with_mut(core, dead, |c| {
            c.reset();
            FbStatus::Ok
        })
    }
}

/// Runs to the next VSYNC.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_run_frame(core: *mut FbCore) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    unsafe {
        with_mut(core, dead, |c| {
            c.run_frame();
            FbStatus::Ok
        })
    }
}

/// The frame, RGBA8888, `frame_size` pixels, row stride width * 4. The pointer is the same for
/// the core's lifetime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_framebuffer(core: *const FbCore) -> *const u8 {
    unsafe { with_ref(core, std::ptr::null(), |c| c.rgba.as_ptr()) }
}

/// Stereo frames at 48 kHz, interleaved L, R (the TIA's two channels mixed; both sides alike).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_audio_read(core: *mut FbCore, out: *mut i16, max_frames: usize) -> usize {
    if out.is_null() || max_frames == 0 {
        return 0;
    }
    unsafe {
        with_mut(core, 0, |c| {
            let n = max_frames.min(c.audio.len());
            let dst = std::slice::from_raw_parts_mut(out.cast::<[i16; 2]>(), n);
            for (d, s) in dst.iter_mut().zip(c.audio.drain(..n)) {
                *d = s;
            }
            n
        })
    }
}

/// Ports 0 (the left joystick) and 1 (the right): A and B fire, the d-pad is the stick. Port 0
/// also holds the console: Select = GAME SELECT and Start = GAME RESET while held; each press
/// of R / L flips the right / left difficulty, and of X flips TV TYPE (colour / B&W). In paddle
/// mode port p's fire is paddle p's button and its left / right turn the knob. A host input:
/// kept across reset and state load.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_set_input(core: *mut FbCore, port: u32, mask: u32) {
    if port > 1 {
        return;
    }
    unsafe { with_mut(core, (), |c| c.set_input(port as usize, mask)) }
}

/// v1.3. `count` axes for a port: left X, left Y, right X, right Y. Coconut reads the left X
/// (-32768..32767, 0 = centre, positive right) as paddle `port`'s knob in paddle mode: pushed
/// past the dead zone it sets the knob outright (right = clockwise); centred, the knob stays
/// where the d-pad turned it. Values past `count` are ignored. A host input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_set_axes(core: *mut FbCore, port: u32, axes: *const i16, count: u32) {
    if port > 1 || axes.is_null() || count == 0 {
        return;
    }
    let x = unsafe { *axes };
    unsafe { with_mut(core, (), |c| c.axes[port as usize] = x) }
}

/// The 2600 keeps no saves: 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_sram_size(_core: *const FbCore) -> usize {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_sram_read(_core: *const FbCore, _out: *mut u8, _cap: usize) -> usize {
    0
}

/// `FB_ERR_SAVE`: no cartridge has save RAM (`FB_ERR_ARG` for NULL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_sram_write(core: *mut FbCore, data: *const u8, _len: usize) -> FbStatus {
    if core.is_null() || data.is_null() {
        return unsafe { bad_arg(core) };
    }
    unsafe { with_ref(core, FbStatus::ErrPanic, |_| FbStatus::ErrSave) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_sram_dirty(_core: *const FbCore) -> bool {
    false
}

/// Coconut's own versioned state (magic `CCNT`, version, the cartridge's FNV-1a, the machine);
/// no ROM. Free it with `fb_coconut_buffer_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_state_save(core: *mut FbCore, out: *mut *mut u8, out_len: *mut usize) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    if out.is_null() || out_len.is_null() {
        return unsafe { bad_arg(core) };
    }
    unsafe {
        with_mut(core, dead, |c| {
            let buf = c.state_save().into_boxed_slice();
            *out_len = buf.len();
            *out = Box::into_raw(buf).cast::<u8>();
            FbStatus::Ok
        })
    }
}

/// See `fb_coconut_state_save`. Another cartridge's state, another version's, or garbage, is
/// `FB_ERR_STATE` and changes nothing. The host inputs are re-applied.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_state_load(core: *mut FbCore, data: *const u8, len: usize) -> FbStatus {
    let dead = unsafe { dead_status(core) };
    let Some(data) = (unsafe { bytes(data, len) }) else {
        return unsafe { bad_arg(core) };
    };
    unsafe { with_mut(core, dead, |c| c.load_state(data)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fb_coconut_buffer_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_core_abi() {
        use std::mem::{align_of, size_of};
        assert_eq!((size_of::<FbInfo>(), align_of::<FbInfo>()), (24, 4));
        assert_eq!((size_of::<FbDisplay>(), align_of::<FbDisplay>()), (28, 4));
        assert_eq!(size_of::<FbStatus>(), 4);
        assert_eq!(FbDisplayFlags::DisplayVariableSize as u32, 1);
        assert_eq!(FB_DISPLAY_ASPECT_4_3, 1 << 1);
    }

    #[test]
    fn pal_fps_and_aspect() {
        // 3546894 / 3 Hz over 312 lines of 76 cycles
        assert_eq!(FPS_PAL.0 as u64 * 3 * 312 * 76, FPS_PAL.1 as u64 * 3_546_894);
        assert_eq!(FRAME_W * TV_PAR_PAL.0 * 3, FRAME_H_PAL * TV_PAR_PAL.1 * 4);
        assert_eq!(host::visible(TvType::Pal).1 as u32, FRAME_H_PAL);
    }

    #[test]
    fn fps_and_aspect() {
        // 3579545 / 3 Hz over 262 lines of 76 cycles
        assert_eq!(FPS_NTSC.1 as u64, 3 * 262 * 76);
        // 160 x 103/60 over 206 lines is 4:3
        assert_eq!(FRAME_W * TV_PAR_NTSC.0 * 3, FRAME_H_NTSC * TV_PAR_NTSC.1 * 4);
        assert_eq!(host::visible(TvType::Ntsc).1 as u32, FRAME_H_NTSC);
    }

    #[test]
    fn masks_map_to_the_joystick() {
        assert_eq!(joystick(mask::A), joy::FIRE);
        assert_eq!(joystick(mask::B | mask::UP | mask::RIGHT), joy::FIRE | joy::UP | joy::RIGHT);
        assert_eq!(joystick(mask::LEFT | mask::RIGHT | mask::DOWN), joy::DOWN, "opposites cancel");
        assert_eq!(joystick(mask::SELECT | mask::START | mask::R | mask::L | mask::X), 0);
    }
}
