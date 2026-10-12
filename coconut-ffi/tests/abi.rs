//! CORE-ABI's required tests for a new core (fruit-basket-ios docs/CORE-ABI.md, "Tests") and
//! Coconut's v1.3 mapping (docs/ffi-v1.3.md), through the C functions themselves.

use coconut_ffi::*;
use std::ptr::{null, null_mut};

const HELLO: &[u8] = include_bytes!("../../tests/roms/bin/hello.a26");

/// The ABI golden: hello.a26 through `fb_coconut_create`, 60 `run_frame` calls with no input,
/// FNV-1a 64 of the 160 x 206 x 4 framebuffer bytes (docs/ffi-v1.3.md; approved
/// 2026-10-12).
const GOLDEN: &str = "cabe7fa3072195f8";

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn create(rom: &[u8]) -> (*mut FbCore, FbStatus) {
    let mut st = FbStatus::ErrPanic;
    let c = unsafe { fb_coconut_create(rom.as_ptr(), rom.len(), null(), 0, &mut st) };
    (c, st)
}

fn frame(c: *mut FbCore) -> Vec<u8> {
    let (mut w, mut h) = (0, 0);
    unsafe { fb_coconut_frame_size(c, &mut w, &mut h) };
    let p = unsafe { fb_coconut_framebuffer(c) };
    unsafe { std::slice::from_raw_parts(p, (w * h * 4) as usize) }.to_vec()
}

fn run(c: *mut FbCore, n: u32) {
    for _ in 0..n {
        assert_eq!(unsafe { fb_coconut_run_frame(c) }, FbStatus::Ok);
    }
}

fn save(c: *mut FbCore) -> Vec<u8> {
    let (mut p, mut n) = (null_mut(), 0);
    assert_eq!(unsafe { fb_coconut_state_save(c, &mut p, &mut n) }, FbStatus::Ok);
    let v = unsafe { std::slice::from_raw_parts(p, n) }.to_vec();
    unsafe { fb_coconut_buffer_free(p, n) };
    v
}

#[test]
fn versions_info_and_display() {
    assert_eq!((fb_coconut_abi_version(), fb_coconut_abi_minor()), (1, 3));
    let (c, st) = create(HELLO);
    assert_eq!(st, FbStatus::Ok);
    let i = unsafe { fb_coconut_info(c) };
    assert_eq!((i.width, i.height, i.fps_num, i.fps_den, i.sample_rate, i.ports), (160, 206, 3_579_545, 59_736, 48_000, 2));
    let d = unsafe { fb_coconut_display(c) };
    assert_eq!(
        (d.base_width, d.base_height, d.max_width, d.max_height, d.tv_par_num, d.tv_par_den, d.flags),
        (160, 206, 160, 206, 103, 60, FB_DISPLAY_ASPECT_4_3)
    );
    unsafe { fb_coconut_destroy(c) };
}

#[test]
fn null_safety() {
    let n = null_mut::<FbCore>();
    unsafe {
        assert_eq!(fb_coconut_info(n), FbInfo::default());
        assert_eq!(fb_coconut_display(n), FbDisplay::default());
        let (mut w, mut h) = (9, 9);
        fb_coconut_frame_size(n, &mut w, &mut h);
        assert_eq!((w, h), (0, 0));
        fb_coconut_frame_size(n, null_mut(), null_mut());
        assert_eq!(fb_coconut_reset(n), FbStatus::ErrArg);
        assert_eq!(fb_coconut_run_frame(n), FbStatus::ErrArg);
        assert!(fb_coconut_framebuffer(n).is_null());
        let mut buf = [0i16; 8];
        assert_eq!(fb_coconut_audio_read(n, buf.as_mut_ptr(), 4), 0);
        fb_coconut_set_input(n, 0, 1);
        fb_coconut_set_axes(n, 0, [1i16].as_ptr(), 1);
        assert_eq!(fb_coconut_sram_size(n), 0);
        assert_eq!(fb_coconut_sram_read(n, null_mut(), 0), 0);
        assert_eq!(fb_coconut_sram_write(n, [0u8].as_ptr(), 1), FbStatus::ErrArg);
        assert!(!fb_coconut_sram_dirty(n));
        let (mut p, mut l) = (null_mut(), 0);
        assert_eq!(fb_coconut_state_save(n, &mut p, &mut l), FbStatus::ErrArg);
        assert_eq!(fb_coconut_state_load(n, [0u8].as_ptr(), 1), FbStatus::ErrArg);
        fb_coconut_buffer_free(null_mut(), 0);
        fb_coconut_destroy(n);
        let mut st = FbStatus::Ok;
        assert!(fb_coconut_create(null(), 0, null(), 0, &mut st).is_null());
        assert_eq!(st, FbStatus::ErrArg);
        // a live core with NULL arguments
        let (c, _) = create(HELLO);
        assert_eq!(fb_coconut_state_save(c, null_mut(), null_mut()), FbStatus::ErrArg);
        assert_eq!(fb_coconut_state_load(c, null(), 0), FbStatus::ErrArg);
        assert_eq!(fb_coconut_audio_read(c, null_mut(), 10), 0);
        fb_coconut_set_axes(c, 0, null(), 1);
        fb_coconut_set_input(c, 7, 1);
        fb_coconut_destroy(c);
    }
}

#[test]
fn hello_draws_opaque_frames() {
    let (c, _) = create(HELLO);
    run(c, 120);
    let f = frame(c);
    assert_eq!(f.len(), 160 * 206 * 4);
    assert!(f.as_chunks::<4>().0.iter().all(|p| p[3] == 255), "A = 255 throughout");
    assert!(f.as_chunks::<4>().0.iter().any(|p| p[..3] != f[..3]), "not one colour");
    unsafe { fb_coconut_destroy(c) };
}

#[test]
fn the_golden() {
    let (c, _) = create(HELLO);
    run(c, 60);
    let h = format!("{:016x}", fnv1a(&frame(c)));
    println!("hello.a26 golden (60 frames, FNV-1a 64 of 160x206x4): {h}");
    if let Ok(dir) = std::env::var("COCONUT_FFI_DUMP") {
        // the raw frame for review (ffmpeg -f rawvideo -pix_fmt rgba -s 160x206)
        std::fs::write(std::path::Path::new(&dir).join("ffi-hello-60.rgba"), frame(c)).unwrap();
    }
    assert_eq!(h, GOLDEN);
    // the frame is the desktop frontend's window: the same lines of the same frame
    let mut a = coconut_core::Atari::from_image(HELLO).unwrap();
    for _ in 0..60 {
        a.run_frame();
    }
    let mut rgba = Vec::new();
    a.frame_rgba(&mut rgba);
    let (top, lines) = coconut_core::host::visible(coconut_core::TvType::Ntsc);
    assert_eq!(&rgba[top * 640..(top + lines) * 640], &frame(c)[..]);
    unsafe { fb_coconut_destroy(c) };
}

#[test]
fn audio_is_48k_per_emulated_second() {
    let (c, _) = create(HELLO);
    run(c, 60);
    let mut buf = vec![0i16; 2 * 60_000];
    let n = unsafe { fb_coconut_audio_read(c, buf.as_mut_ptr(), 30_000) };
    let secs = 60.0 * 59_736.0 / 3_579_545.0;
    let want = 48_000.0 * secs;
    // the ring keeps 200 ms: read what a host reading every frame would get
    assert!(n as f64 <= AUDIO_CAP as f64);
    unsafe { fb_coconut_destroy(c) };
    let (c, _) = create(HELLO);
    let mut got = 0;
    for _ in 0..60 {
        run(c, 1);
        got += unsafe { fb_coconut_audio_read(c, buf.as_mut_ptr(), 30_000) };
    }
    assert!((got as f64 - want).abs() / want < 0.02, "{got} frames, want {want:.0}");
    unsafe { fb_coconut_destroy(c) };
}

#[test]
fn state_round_trip_and_refusals() {
    let (c, _) = create(HELLO);
    unsafe { fb_coconut_set_input(c, 0, mask::RIGHT | mask::A) };
    run(c, 60);
    let s = save(c);
    println!("state: {} bytes", s.len());
    run(c, 60);
    let want = frame(c);
    assert_eq!(unsafe { fb_coconut_state_load(c, s.as_ptr(), s.len()) }, FbStatus::Ok);
    run(c, 60);
    assert_eq!(fnv1a(&frame(c)), fnv1a(&want));
    // garbage, a truncated state, another cartridge's state: refused, the machine untouched
    let before = frame(c);
    for bad in [&b"nonsense and more nonsense"[..], &s[..20]] {
        assert_eq!(unsafe { fb_coconut_state_load(c, bad.as_ptr(), bad.len()) }, FbStatus::ErrState);
    }
    let (other, _) = create(&HELLO[2048..]);
    let o = save(other);
    assert_eq!(unsafe { fb_coconut_state_load(c, o.as_ptr(), o.len()) }, FbStatus::ErrState);
    assert_eq!(frame(c), before);
    unsafe {
        fb_coconut_destroy(other);
        fb_coconut_destroy(c);
    }
}

#[test]
fn garbage_roms_and_no_sram() {
    for bad in [vec![0u8; 4096], vec![0x5A; 5000], b"not a cartridge".to_vec()] {
        let (c, st) = create(&bad);
        assert!(c.is_null());
        assert_eq!(st, FbStatus::ErrRom, "{} bytes", bad.len());
    }
    let (c, _) = create(HELLO);
    unsafe {
        assert_eq!(fb_coconut_sram_size(c), 0);
        assert_eq!(fb_coconut_sram_write(c, [0u8; 8].as_ptr(), 8), FbStatus::ErrSave);
        assert!(!fb_coconut_sram_dirty(c));
        fb_coconut_destroy(c);
    }
}

#[test]
fn the_console_switches_ride_the_mask() {
    let (c, _) = create(HELLO);
    let swchb = |c: *mut FbCore| machine(unsafe { &*c }).bus.riot.pb_in;
    unsafe {
        assert_eq!(swchb(c) & 0xCB, 0x0B, "colour, both difficulties B, nothing pressed");
        fb_coconut_set_input(c, 0, mask::START | mask::SELECT);
        assert_eq!(swchb(c) & 0x03, 0, "RESET and SELECT held");
        fb_coconut_set_input(c, 0, mask::L);
        fb_coconut_set_input(c, 0, mask::L);
        assert_eq!(swchb(c) & 0xC0, 0x40, "a press of L flips the left difficulty; holding does nothing");
        fb_coconut_set_input(c, 0, mask::R | mask::X);
        assert_eq!(swchb(c) & 0xCB, 0xC3, "R flips the right difficulty, X TV TYPE to B/W; RESET and SELECT let go");
        // switch positions are host inputs: a reset and a state load keep them
        let s = save(c);
        fb_coconut_set_input(c, 0, 0);
        assert_eq!(fb_coconut_reset(c), FbStatus::Ok);
        assert_eq!(swchb(c) & 0xCB, 0xC3);
        fb_coconut_set_input(c, 0, mask::L);
        assert_eq!(fb_coconut_state_load(c, s.as_ptr(), s.len()), FbStatus::Ok);
        assert_eq!(swchb(c) & 0xCB, 0x83, "the load keeps the host's left difficulty (B again)");
        // port 1 is the right joystick only
        fb_coconut_set_input(c, 1, mask::START | mask::UP);
        assert_eq!(swchb(c) & 0x01, 0x01);
        assert_eq!(machine(&*c).bus.riot.pa_in & 0x0F, 0x0E, "right stick up");
        fb_coconut_destroy(c);
    }
}

/// A PAL cartridge (missingno's PAL build of harness/sanity, from COCONUT_TESTS_DIR): the core
/// picks PAL at create and keeps it.
#[test]
fn a_pal_cartridge_gets_the_pal_picture() {
    let Some(rom) = coconut_test::tests_dir().map(|d| d.join("missingno-vcs-tests/roms/harness/sanity_pal.a26")).filter(|p| p.is_file())
    else {
        eprintln!("skipped: COCONUT_TESTS_DIR unset");
        return;
    };
    let image = std::fs::read(rom).unwrap();
    let (c, st) = create(&image);
    assert_eq!(st, FbStatus::Ok);
    let i = unsafe { fb_coconut_info(c) };
    assert_eq!((i.width, i.height, i.fps_num, i.fps_den), (160, 250, 45_473, 912));
    let d = unsafe { fb_coconut_display(c) };
    assert_eq!((d.base_height, d.max_height, d.tv_par_num, d.tv_par_den), (250, 250, 25, 12));
    run(c, 10);
    assert_eq!(frame(c).len(), 160 * 250 * 4);
    assert_eq!(unsafe { fb_coconut_reset(c) }, FbStatus::Ok);
    assert_eq!(unsafe { fb_coconut_info(c) }.height, 250, "a reset keeps the standard");
    unsafe { fb_coconut_destroy(c) };
}

/// Kaboom! (COCONUT_ROMS, read only): its polling turns paddle mode on; the axis and the d-pad
/// turn the knob; fire is the paddle button; the buckets follow.
#[test]
fn kaboom_plays_with_the_axes() {
    let Some(rom) = coconut_test::roms_dir().map(|d| d.join("Kaboom! (USA).a26")).filter(|p| p.is_file()) else {
        eprintln!("skipped: COCONUT_ROMS unset");
        return;
    };
    let image = std::fs::read(rom).unwrap();
    let play = |axis: i16| {
        let (c, st) = create(&image);
        assert_eq!(st, FbStatus::Ok);
        for f in 0..240 {
            let m = match f {
                60..70 => mask::START,
                100..110 => mask::A,
                _ => 0,
            };
            unsafe {
                fb_coconut_set_input(c, 0, m);
                fb_coconut_set_axes(c, 0, [if f > 100 { axis } else { 0 }, 0, 0, 0].as_ptr(), 4);
            }
            run(c, 1);
        }
        let mode = paddle_mode(unsafe { &*c });
        let h = fnv1a(&frame(c));
        unsafe { fb_coconut_destroy(c) };
        (mode, h)
    };
    let ((on, knobs), still) = play(0);
    assert!(on, "Kaboom! polls its paddle every line");
    assert_eq!(knobs[0], coconut_core::PADDLE_MAX / 2);
    let ((_, right), r) = play(32767);
    let ((_, left), l) = play(-32768);
    assert_eq!((right[0], left[0]), (0, coconut_core::PADDLE_MAX));
    assert!(r != still && l != still && r != l, "the buckets follow the knob");
    // a joystick game never enters paddle mode
    let (c, _) = create(HELLO);
    run(c, 120);
    assert!(!paddle_mode(unsafe { &*c }).0);
    unsafe { fb_coconut_destroy(c) };
}
