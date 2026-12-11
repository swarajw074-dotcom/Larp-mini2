//! DualSense haptics (`LARP_DS_HAPTICS`, default on when a PlayStation
//! controller is detected; `0` disables): the PS5 build's haptic sounds,
//! played on the controller's actuators. Ported from lobomfz/VIctory-xmem#273
//! (`crates/victory-loader/src/haptics.rs`, f9b5585), Windows only.
//!
//! Sounds meant for the pad's actuators carry effect route 7, which both
//! builds' mixers send to the `PadHaptics` mix group. A mix group is one of
//! the title's software submixes: per channel, a buffer of 256 floats each
//! mixer frame (pointers at group+0x670, channel count at group+0x7d0). The
//! PS5 build hands that stereo submix to its pad's haptics port; the Xbox
//! build makes the same group but gives it no output (no sends, nothing at
//! group+0x7b0), so it reaches no speaker.
//!
//! A hook in front of the mixer's per-group output step (`0x144e59960`, run
//! on the title's mixer thread once per frame for each live group) copies
//! that group's two channels into a ring; a thread of ours plays the ring on
//! channels 3 and 4 (the actuators) of the controller's 4-channel USB audio
//! endpoint, "Speakers (DualSense Wireless Controller)", through WASAPI in
//! shared mode. Channels 1 and 2 (the pad's speaker) stay silent. When the
//! group has nothing to play the title skips it, and the endpoint plays
//! silence.
//!
//! Gain: the title's audio settings give haptics +14 dB on PC with a PS5
//! controller (`Haptics_PC_With_PS5_Controller_Gain`, our case: Windows
//! audio to the controller) and +20 dB on the PS5 (`Haptics_PS5_Gain`); the
//! Xbox build applies neither. The default is +8 dB: in play the group peaks
//! around -5 dBFS, so +14 clips the loudest events, and +8 felt right on a
//! wired pad. `LARP_HAPTICS_GAIN_DB` overrides it. `LARP_HAPTICS_LOG=1`
//! logs the group's state once and the levels and frame counts every few
//! seconds.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
#[cfg(windows)]
use std::sync::Condvar;
use std::sync::Mutex;

/// The mixer's per-group output step (title offset) and its first 17 bytes
/// (`push rsi; push rdi; push rbx; sub rsp, 0xa0; mov rsi, [rcx+0x7b0]`, all
/// position independent).
const OUTPUT_STEP: usize = 0x4e5_9960;
const OUTPUT_PROLOGUE: [u8; 17] = [
    0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0xa0, 0x00, 0x00, 0x00, 0x48, 0x8b, 0xb1, 0xb0, 0x07, 0x00,
    0x00,
];
/// The mix group manager (a pointer, title offset) and the `PadHaptics`
/// group's index (u16, a field of the audio engine object at 0x14aa31d00).
const MANAGER: usize = 0xa92_4088;
const PAD_HAPTICS_ID: usize = 0xaa3_6944;
/// In the manager: group count (u32) and the groups (pointer).
const GROUP_COUNT: usize = 0x14;
const GROUPS: usize = 0x18;
const GROUP_SIZE: usize = 0x820;
/// In a group: channel buffer pointers, channel count, output object,
/// output (send) count.
const GROUP_BUFFERS: usize = 0x670;
const GROUP_CHANNELS: usize = 0x7d0;
const GROUP_OUTPUT: usize = 0x7b0;
const GROUP_SENDS: usize = 0x7cc;

/// Samples per channel in a mixer frame.
const FRAME: usize = 256;
/// The mixer's and the controller's rate.
const RATE: u32 = 48_000;
/// Ring capacity in stereo frames (~85 ms); older audio is dropped beyond it.
const RING: usize = 4096;
/// Most frames kept waiting for the player (~43 ms).
const BACKLOG: usize = 2048;
const DEFAULT_GAIN_DB: f32 = 8.0;

static IMAGE: AtomicUsize = AtomicUsize::new(0);
static TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
static HOOKED: AtomicBool = AtomicBool::new(false);
static PLAYER_STARTED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static LIVE_DISABLED: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
static LOG: AtomicBool = AtomicBool::new(false);
static DESCRIBED: AtomicBool = AtomicBool::new(false);
/// Linear gain, as f32 bits.
static GAIN: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HapticsSetting {
    Off,
    Auto,
    ForceOn,
}

fn parse_haptics_setting(raw: Option<&str>) -> HapticsSetting {
    let Some(val) = raw.map(str::trim) else {
        return HapticsSetting::Auto;
    };
    if val.is_empty() {
        return HapticsSetting::Auto;
    }
    if val == "0"
        || val.eq_ignore_ascii_case("off")
        || val.eq_ignore_ascii_case("false")
        || val.eq_ignore_ascii_case("no")
    {
        return HapticsSetting::Off;
    }
    if val == "1"
        || val.eq_ignore_ascii_case("on")
        || val.eq_ignore_ascii_case("true")
        || val.eq_ignore_ascii_case("yes")
    {
        return HapticsSetting::ForceOn;
    }
    HapticsSetting::Auto
}

/// Stereo frames from the mixer to the player.
struct Ring {
    data: Box<[[f32; 2]]>,
    start: usize,
    len: usize,
    /// For the log: mixer frames seen, frames dropped, peak before gain.
    frames: u64,
    dropped: u64,
    peak: f32,
}

impl Ring {
    fn new(capacity: usize) -> Self {
        Self {
            data: vec![[0.0; 2]; capacity].into_boxed_slice(),
            start: 0,
            len: 0,
            frames: 0,
            dropped: 0,
            peak: 0.0,
        }
    }

    fn push(&mut self, left: &[f32], right: &[f32]) {
        let cap = self.data.len();
        for (&l, &r) in left.iter().zip(right) {
            if self.len == cap {
                self.start = (self.start + 1) % cap;
                self.len -= 1;
                self.dropped += 1;
            }
            self.data[(self.start + self.len) % cap] = [l, r];
            self.len += 1;
            self.peak = self.peak.max(l.abs()).max(r.abs());
        }
        self.frames += 1;
    }

    /// Takes up to `out.len()` frames; returns how many.
    fn pop_into(&mut self, out: &mut [[f32; 2]]) -> usize {
        let n = out.len().min(self.len);
        let cap = self.data.len();
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = self.data[(self.start + i) % cap];
        }
        self.start = (self.start + n) % cap;
        self.len -= n;
        n
    }

    /// Drops the oldest frames beyond `max`, so latency stays bounded when
    /// the mixer runs a little faster than the controller.
    fn trim(&mut self, max: usize) {
        if self.len > max {
            let extra = self.len - max;
            self.start = (self.start + extra) % self.data.len();
            self.len = max;
            self.dropped += extra as u64;
        }
    }

    fn clear(&mut self) {
        self.start = 0;
        self.len = 0;
    }
}

static RING_STATE: Mutex<Option<Ring>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Ring>> {
    RING_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The `Pad` group's frames for the controller's speaker (`super::speaker`),
/// played on channels 1 and 2 beside the haptics.
static SPEAKER_RING: Mutex<Option<Ring>> = Mutex::new(None);
/// The speaker's linear gain, as f32 bits.
static SPEAKER_GAIN: AtomicU32 = AtomicU32::new(0);

fn speaker_lock() -> std::sync::MutexGuard<'static, Option<Ring>> {
    SPEAKER_RING.lock().unwrap_or_else(|e| e.into_inner())
}

/// One frame of `Pad` (`super::speaker::push`), on the title's mixer thread.
pub(super) fn push_speaker(left: &[f32], right: &[f32]) {
    if let Some(ring) = speaker_lock().as_mut() {
        ring.push(left, right);
    }
}

/// What the speaker had waiting, dropped (it stopped).
pub(super) fn clear_speaker() {
    if let Some(ring) = speaker_lock().as_mut() {
        ring.clear();
    }
}

/// [`interleave`] with the speaker's frames too: on channels 1 and 2 at
/// `speaker_gain` (the haptics stay on 3 and 4).
fn interleave_with_speaker(frames: &[[f32; 2]], gain: f32, speaker: &[[f32; 2]], speaker_gain: f32, channels: usize, out: &mut [f32]) {
    interleave(frames, gain, channels, out);
    if channels < 4 {
        return;
    }
    for (frame, o) in speaker.iter().zip(out.chunks_exact_mut(channels)) {
        o[0] = (frame[0] * speaker_gain).clamp(-1.0, 1.0);
        o[1] = (frame[1] * speaker_gain).clamp(-1.0, 1.0);
    }
}

/// Writes `frames` (stereo, before gain) into `out`, an interleaved buffer of
/// `channels` channels, on channels 3 and 4; every other channel is zero.
fn interleave(frames: &[[f32; 2]], gain: f32, channels: usize, out: &mut [f32]) {
    out.fill(0.0);
    if channels < 4 {
        return;
    }
    for (frame, o) in frames.iter().zip(out.chunks_exact_mut(channels)) {
        o[2] = (frame[0] * gain).clamp(-1.0, 1.0);
        o[3] = (frame[1] * gain).clamp(-1.0, 1.0);
    }
}

/// The actuator gain's range in dB, for the variable and the F10 row alike.
const GAIN_DB_RANGE: std::ops::RangeInclusive<f32> = -24.0..=24.0;

/// The linear actuator gain for `db`, clamped to [`GAIN_DB_RANGE`]; `None`
/// for NaN or an infinity.
fn linear_gain(db: f32) -> Option<f32> {
    db.is_finite().then(|| 10f32.powf(db.clamp(*GAIN_DB_RANGE.start(), *GAIN_DB_RANGE.end()) / 20.0))
}

/// The start gain from `LARP_HAPTICS_GAIN_DB`'s text: [`DEFAULT_GAIN_DB`]
/// when it is unset or not a number, and clamped like the F10 row, so a
/// value such as `40` cannot turn every effect into a clipped full-strength
/// buzz.
fn gain_from_text(text: Option<&str>) -> f32 {
    let db = text.and_then(|v| v.trim().parse::<f32>().ok()).filter(|db| db.is_finite());
    if let Some(db) = db.filter(|db| !GAIN_DB_RANGE.contains(db)) {
        tracing::warn!(db, "LARP_HAPTICS_GAIN_DB is outside -24..+24 dB; clamped");
    }
    db.and_then(linear_gain).unwrap_or_else(|| 10f32.powf(DEFAULT_GAIN_DB / 20.0))
}

fn gain_from_env() -> f32 {
    gain_from_text(std::env::var("LARP_HAPTICS_GAIN_DB").ok().as_deref())
}

/// The `PadHaptics` group, once the title has made it.
///
/// # Safety
/// The title's image is mapped at `base`.
unsafe fn pad_haptics_group(base: usize) -> Option<usize> {
    // SAFETY: globals of the mapped image; the manager and its groups are the
    // title's, alive while its mixer runs.
    unsafe {
        let manager = std::ptr::read_volatile((base + MANAGER) as *const usize);
        if manager == 0 {
            return None;
        }
        let id = std::ptr::read_volatile((base + PAD_HAPTICS_ID) as *const u16);
        let count = std::ptr::read_volatile((manager + GROUP_COUNT) as *const u32);
        let groups = std::ptr::read_volatile((manager + GROUPS) as *const usize);
        (id != 0xffff && u32::from(id) < count && groups != 0)
            .then(|| groups + usize::from(id) * GROUP_SIZE)
    }
}

/// In front of the mixer's per-group output step.
unsafe extern "system" fn output_step(group: usize) -> usize {
    if ACTIVE.load(Ordering::Relaxed) {
        let base = IMAGE.load(Ordering::Relaxed);
        // SAFETY: the title's group, on its mixer thread, after the frame's mix and effects.
        unsafe {
            if pad_haptics_group(base) == Some(group) {
                take(group);
            } else if super::speaker::live()
                && super::speaker::group().and_then(|i| group_at(base, i as usize)) == Some(group)
            {
                take_speaker(group);
            }
        }
    }
    let original = TRAMPOLINE.load(Ordering::Relaxed);
    // SAFETY: our trampoline executes the displaced prologue and jumps back.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(original)(group) }
}

/// The group at `index` of the title's manager, once it has one there.
///
/// # Safety
/// The title's image is mapped at `base`.
unsafe fn group_at(base: usize, index: usize) -> Option<usize> {
    // SAFETY: as in `pad_haptics_group`.
    unsafe {
        let manager = std::ptr::read_volatile((base + MANAGER) as *const usize);
        if manager == 0 {
            return None;
        }
        let count = std::ptr::read_volatile((manager + GROUP_COUNT) as *const u32) as usize;
        let groups = std::ptr::read_volatile((manager + GROUPS) as *const usize);
        (index < count && groups != 0).then(|| groups + index * GROUP_SIZE)
    }
}

/// Copies the `Pad` group's frame (mono: its one channel on both sides) into
/// the speaker's ring.
///
/// # Safety
/// `group` is the title's `Pad` group, during its output step.
unsafe fn take_speaker(group: usize) {
    // SAFETY: fields of the title's group; its buffers hold FRAME floats each.
    unsafe {
        let channels = std::ptr::read_volatile((group + GROUP_CHANNELS) as *const u32) as usize;
        let buffers = (group + GROUP_BUFFERS) as *const *const f32;
        if channels == 0 {
            return;
        }
        let left = *buffers;
        let right = if channels >= 2 { *buffers.add(1) } else { left };
        if left.is_null() || right.is_null() {
            return;
        }
        push_speaker(std::slice::from_raw_parts(left, FRAME), std::slice::from_raw_parts(right, FRAME));
    }
}

/// Copies the group's frame into the ring.
///
/// # Safety
/// `group` is the title's `PadHaptics` group, during its output step.
unsafe fn take(group: usize) {
    // SAFETY: fields of the title's group; its buffers hold FRAME floats each.
    unsafe {
        let channels = std::ptr::read_volatile((group + GROUP_CHANNELS) as *const u32) as usize;
        let buffers = (group + GROUP_BUFFERS) as *const *const f32;
        if LOG.load(Ordering::Relaxed) && !DESCRIBED.swap(true, Ordering::Relaxed) {
            tracing::info!(
                group = format_args!("{group:#x}"),
                channels,
                output = format_args!(
                    "{:#x}",
                    std::ptr::read_volatile((group + GROUP_OUTPUT) as *const usize)
                ),
                sends = std::ptr::read_volatile((group + GROUP_SENDS) as *const u32),
                "haptics: first PadHaptics frame"
            );
        }
        if channels == 0 {
            return;
        }
        let left = *buffers;
        let right = if channels >= 2 { *buffers.add(1) } else { left };
        if left.is_null() || right.is_null() {
            return;
        }
        let left = std::slice::from_raw_parts(left, FRAME);
        let right = std::slice::from_raw_parts(right, FRAME);
        if let Some(ring) = lock().as_mut() {
            ring.push(left, right);
        }
    }
}

/// Starts the WASAPI player thread and enables ring capture once (at startup
/// when a PlayStation pad is present or `LARP_DS_HAPTICS=1`, or later when a
/// PlayStation pad connects after launch).
#[cfg(windows)]
fn start_player() {
    if STOPPING.load(Ordering::Acquire) || PLAYER_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    *lock() = Some(Ring::new(RING));
    *speaker_lock() = Some(Ring::new(RING));
    ACTIVE.store(true, Ordering::Release);
    if let Err(e) = std::thread::Builder::new()
        .name("larp-haptics".into())
        .spawn(player::run)
    {
        ACTIVE.store(false, Ordering::Release);
        PLAYER_STARTED.store(false, Ordering::Release);
        tracing::warn!(error = %e, "haptics: the player thread did not start");
        return;
    }
    tracing::info!(
        gain_db = format_args!(
            "{:.1}",
            20.0 * f32::from_bits(GAIN.load(Ordering::Relaxed)).log10()
        ),
        log = LOG.load(Ordering::Relaxed),
        "haptics: the PadHaptics submix goes to the DualSense's actuators (LARP_DS_HAPTICS, LARP_HAPTICS_GAIN_DB, LARP_HAPTICS_LOG)"
    );
}

#[cfg(windows)]
static WAKE_SEQ: Mutex<u64> = Mutex::new(0);
#[cfg(windows)]
static WAKE: Condvar = Condvar::new();

#[cfg(windows)]
fn wake_seq() -> u64 {
    *WAKE_SEQ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(windows)]
fn wake_player() {
    let mut seq = WAKE_SEQ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *seq = seq.wrapping_add(1);
    WAKE.notify_all();
}

#[cfg(windows)]
fn wait_for_retry(since_seq: u64, timeout: std::time::Duration) {
    let guard = WAKE_SEQ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = WAKE.wait_timeout_while(guard, timeout, |seq| {
        *seq == since_seq && !STOPPING.load(Ordering::Acquire)
    });
}

/// Called by [`super::playstation`] when a PlayStation pad connects after
/// launch so USB PadHaptics starts automatically even if the pad was asleep or
/// unplugged at startup, and wakes an already-running player thread immediately
/// on USB replug instead of waiting out the 3-second retry sleep.
#[cfg(windows)]
pub(super) fn on_playstation_connected() {
    if HOOKED.load(Ordering::Acquire)
        && !STOPPING.load(Ordering::Acquire)
        && !LIVE_DISABLED.load(Ordering::Acquire)
    {
        start_player();
        wake_player();
    }
}

/// Updates the USB actuator gain live in dB (clamped to `-24..=24` dB).
#[allow(dead_code)] // live F10 setting in LarpCity; VODKA sets it at start
pub(super) fn set_gain_db(db: f32) {
    if let Some(linear) = linear_gain(db) {
        GAIN.store(linear.to_bits(), Ordering::Relaxed);
    }
}

/// Whether the PadHaptics mixer hook is installed (so live toggling is available).
#[cfg(windows)]
#[allow(dead_code)] // live F10 setting in LarpCity; VODKA sets it at start
pub(super) fn is_hooked() -> bool {
    HOOKED.load(Ordering::Acquire)
}

/// Applies a live USB PadHaptics mode (`"0"`, `"1"`, or `"auto"`) from the F10
/// menu. Returns `true` if applied immediately, or `false` if the mixer hook
/// was disabled at startup (requires restart).
#[cfg(windows)]
#[allow(dead_code)] // live F10 setting in LarpCity; VODKA sets it at start
pub(super) fn set_live_mode(mode: &str) -> bool {
    if !HOOKED.load(Ordering::Acquire) || STOPPING.load(Ordering::Acquire) {
        return false;
    }
    match parse_haptics_setting(Some(mode)) {
        HapticsSetting::Off => {
            LIVE_DISABLED.store(true, Ordering::Release);
            ACTIVE.store(false, Ordering::Release);
            if let Some(ring) = lock().as_mut() {
                ring.clear();
            }
        }
        HapticsSetting::ForceOn => {
            LIVE_DISABLED.store(false, Ordering::Release);
            if PLAYER_STARTED.load(Ordering::Acquire) {
                ACTIVE.store(true, Ordering::Release);
            } else {
                start_player();
            }
        }
        HapticsSetting::Auto => {
            LIVE_DISABLED.store(false, Ordering::Release);
            if super::playstation::present() {
                if PLAYER_STARTED.load(Ordering::Acquire) {
                    ACTIVE.store(true, Ordering::Release);
                } else {
                    start_player();
                }
            } else {
                ACTIVE.store(false, Ordering::Release);
                if let Some(ring) = lock().as_mut() {
                    ring.clear();
                }
            }
        }
    }
    true
}

/// Stops ring capture and signals the WASAPI player thread to stop on exit.
/// Safe and idempotent when called repeatedly or when haptics was never started.
#[cfg(windows)]
pub(super) fn stop() {
    STOPPING.store(true, Ordering::Release);
    super::speaker::release();
    ACTIVE.store(false, Ordering::Release);
    if let Some(ring) = lock().as_mut() {
        ring.clear();
    }
    wake_player();
}

#[cfg(all(windows, test))]
pub(super) fn player_started_for_test() -> bool {
    PLAYER_STARTED.load(Ordering::Acquire)
}

#[cfg(all(windows, test))]
pub(super) fn reset_for_test() {
    STOPPING.store(false, Ordering::Release);
    ACTIVE.store(false, Ordering::Release);
    LIVE_DISABLED.store(false, Ordering::Release);
}

/// Puts the hook in front of the mixer's output step and starts the player
/// when enabled (on by default when a PlayStation controller is detected or
/// connects later; `LARP_DS_HAPTICS=0` disables it).
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and nothing of it runs yet.
#[cfg(windows)]
pub(super) unsafe fn apply_asked(base: usize, size: usize) {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect,
    };
    let setting = parse_haptics_setting(std::env::var("LARP_DS_HAPTICS").ok().as_deref());
    match setting {
        HapticsSetting::Off => {
            tracing::debug!("haptics: disabled by LARP_DS_HAPTICS=0");
            return;
        }
        HapticsSetting::Auto if super::playstation::mode() == super::playstation::Mode::Off => {
            tracing::debug!("haptics: skipped because LARP_DUALSENSE=0");
            return;
        }
        HapticsSetting::Auto | HapticsSetting::ForceOn => {}
    }
    LOG.store(super::playstation::env_flag("LARP_HAPTICS_LOG"), Ordering::Relaxed);
    if OUTPUT_STEP + OUTPUT_PROLOGUE.len() > size {
        return;
    }
    let at = base + OUTPUT_STEP;
    // SAFETY: inside the mapped image (checked above); nothing runs yet.
    let found = unsafe { std::slice::from_raw_parts(at as *const u8, OUTPUT_PROLOGUE.len()) };
    if found != OUTPUT_PROLOGUE {
        tracing::warn!(
            "haptics: not hooked, the mixer's output step is not the expected code (another build?)"
        );
        return;
    }
    let jump = |to: usize| -> [u8; 14] {
        let mut j = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        j[6..].copy_from_slice(&(to as u64).to_le_bytes());
        j
    };
    // SAFETY: a fresh page of our own for the trampoline.
    let trampoline = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            64,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_EXECUTE_READWRITE,
        )
    }
    .cast::<u8>();
    if trampoline.is_null() {
        return;
    }
    // SAFETY: our page: the displaced prologue, then a jump back after it.
    unsafe {
        std::ptr::copy_nonoverlapping(OUTPUT_PROLOGUE.as_ptr(), trampoline, OUTPUT_PROLOGUE.len());
        let back = jump(at + OUTPUT_PROLOGUE.len());
        std::ptr::copy_nonoverlapping(
            back.as_ptr(),
            trampoline.add(OUTPUT_PROLOGUE.len()),
            back.len(),
        );
    }
    GAIN.store(gain_from_env().to_bits(), Ordering::Relaxed);
    TRAMPOLINE.store(trampoline as usize, Ordering::Relaxed);
    IMAGE.store(base, Ordering::Relaxed);
    let mut patch = [0x90u8; OUTPUT_PROLOGUE.len()];
    patch[..14].copy_from_slice(&jump(
        output_step as unsafe extern "system" fn(usize) -> usize as usize,
    ));
    let mut old = 0;
    // SAFETY: the title's function head (checked above), made writable for the write and put back.
    unsafe {
        if VirtualProtect(
            at as *const _,
            patch.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old,
        ) == 0
        {
            tracing::warn!("haptics: not hooked, the mixer's code would not become writable");
            return;
        }
        std::ptr::copy_nonoverlapping(patch.as_ptr(), at as *mut u8, patch.len());
        VirtualProtect(at as *const _, patch.len(), old, &mut old);
    }
    HOOKED.store(true, Ordering::Release);
    if super::speaker::wanted() {
        SPEAKER_GAIN.store(super::speaker::gain().to_bits(), Ordering::Relaxed);
        // SAFETY: the same image, nothing of it running yet.
        unsafe { pad_speaker::place(base, size) };
    }
    if setting == HapticsSetting::ForceOn || super::playstation::present() {
        start_player();
    } else {
        tracing::info!(
            "haptics: mixer hook ready in standby (will start automatically when a PlayStation pad connects; LARP_DS_HAPTICS=0 disables)"
        );
    }
}

/// Plays the ring on the controller's audio endpoint.
#[cfg(windows)]
mod player {
    use super::{BACKLOG, GAIN, LOG, RATE, STOPPING, lock};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{
        AUDCLNT_SHAREMODE_SHARED, DEVICE_STATE_ACTIVE, IAudioClient, IAudioRenderClient, IMMDevice,
        IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        STGM_READ,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::core::GUID;

    /// `PKEY_Device_FriendlyName`.
    const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    /// Buffer asked of WASAPI and how full we keep it (100 ns units / frames).
    const BUFFER_HNS: i64 = 400_000;
    const TARGET_FRAMES: u32 = RATE / 1000 * 25;
    /// `WAVE_FORMAT_IEEE_FLOAT` and `WAVE_FORMAT_EXTENSIBLE`.
    const FLOAT_TAG: u16 = 3;
    const EXTENSIBLE_TAG: u16 = 0xfffe;
    /// `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT`.
    const FLOAT_SUBTYPE: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

    pub fn run() {
        // SAFETY: COM on this thread of ours.
        if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
            tracing::warn!(error = %e, "haptics: no COM; not played");
            return;
        }
        let mut announced = false;
        while !STOPPING.load(Ordering::Acquire) {
            let before_probe = super::wake_seq();
            // SAFETY: COM calls with parameters built here.
            match unsafe { find() } {
                Ok(Some((device, name))) => {
                    announced = false;
                    // SAFETY: as above.
                    if let Err(e) = unsafe { play(&device, &name) } {
                        if !STOPPING.load(Ordering::Acquire) {
                            tracing::warn!(error = %e, "haptics: playback stopped; looking for the controller again");
                        }
                    }
                }
                Ok(None) if !announced => {
                    tracing::warn!(
                        "haptics: no 4-channel DualSense audio endpoint (connect it by USB); looking again every few seconds"
                    );
                    announced = true;
                }
                Ok(None) => {}
                Err(e) => tracing::warn!(error = %e, "haptics: could not list audio endpoints"),
            }
            if let Some(ring) = lock().as_mut() {
                ring.clear();
            }
            if STOPPING.load(Ordering::Acquire) {
                break;
            }
            super::wait_for_retry(before_probe, Duration::from_secs(3));
        }
    }

    /// Whether an endpoint name is the controller's.
    pub(super) fn is_dualsense(name: &str) -> bool {
        name.contains("DualSense") || name.contains("Wireless Controller")
    }

    /// Picks the first matching DualSense candidate whose probed channel count
    /// is 4, skipping non-DualSense endpoints and any candidate whose probe
    /// fails (e.g. a stale or asleep Bluetooth "Wireless Controller" endpoint).
    pub(super) fn select_endpoint<D, E, I, F>(candidates: I, mut probe_channels: F) -> Option<(D, String)>
    where
        I: IntoIterator<Item = (D, String)>,
        F: FnMut(&D, &str) -> Result<u16, E>,
        E: std::fmt::Display,
    {
        for (device, name) in candidates {
            if !is_dualsense(&name) {
                continue;
            }
            match probe_channels(&device, &name) {
                Ok(4) => return Some((device, name)),
                Ok(channels) => {
                    tracing::debug!(name, channels, "haptics: skipping non-4-channel controller endpoint");
                }
                Err(error) => {
                    tracing::debug!(name, %error, "haptics: skipping unavailable controller endpoint");
                }
            }
        }
        None
    }

    /// The controller's endpoint: a render endpoint by its name, with 4 channels.
    unsafe fn find() -> windows::core::Result<Option<(IMMDevice, String)>> {
        // SAFETY: COM calls with parameters built here; the property and the
        // mix format are read, then freed.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let count = list.GetCount()?;
            let mut candidates = Vec::with_capacity(count as usize);
            for i in 0..count {
                let Ok(device) = list.Item(i) else {
                    continue;
                };
                let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
                    continue;
                };
                let Ok(mut value) = store.GetValue(&FRIENDLY_NAME) else {
                    continue;
                };
                let inner = &value.Anonymous.Anonymous;
                let name = if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
                    inner.Anonymous.pwszVal.to_string().unwrap_or_default()
                } else {
                    String::new()
                };
                let _ = PropVariantClear(&mut value);
                candidates.push((device, name));
            }
            Ok(select_endpoint(candidates, |device, _| {
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                let format = client.GetMixFormat()?;
                if format.is_null() {
                    return Ok(0);
                }
                let channels = (*format).nChannels;
                CoTaskMemFree(Some(format as *const _));
                Ok::<u16, windows::core::Error>(channels)
            }))
        }
    }

    unsafe fn play(device: &IMMDevice, name: &str) -> windows::core::Result<()> {
        // SAFETY: COM calls with parameters built here; the render buffer is
        // written only between `GetBuffer` and `ReleaseBuffer`.
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            if format.is_null() {
                tracing::warn!(name, "haptics: controller returned null mix format; retrying");
                return Ok(());
            }
            let f = *format;
            let float = f.wFormatTag == FLOAT_TAG
                || (f.wFormatTag == EXTENSIBLE_TAG && f.cbSize >= 22 && {
                    // WAVEFORMATEXTENSIBLE: SubFormat after the 18-byte header and 6 more bytes.
                    let sub = (format as *const u8)
                        .add(24)
                        .cast::<GUID>()
                        .read_unaligned();
                    sub == FLOAT_SUBTYPE
                });
            let channels = usize::from(f.nChannels);
            let rate = f.nSamplesPerSec;
            let bits = f.wBitsPerSample;
            let result =
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, BUFFER_HNS, 0, format, None);
            CoTaskMemFree(Some(format as *const _));
            result?;
            if !(float && bits == 32 || !float && bits == 16) {
                tracing::warn!(
                    bits,
                    float,
                    "haptics: the controller's mix format is not 32-bit float or 16-bit; not played"
                );
                return Ok(());
            }
            if rate != RATE {
                tracing::warn!(
                    rate,
                    "haptics: the controller's rate is not 48 kHz; haptics will play off pitch"
                );
            }
            let size = client.GetBufferSize()?;
            let render: IAudioRenderClient = client.GetService()?;
            client.Start()?;
            tracing::info!(
                name,
                channels,
                rate,
                bits,
                buffer = size,
                "haptics: playing on the controller's channels 3 and 4"
            );
            let target = TARGET_FRAMES.min(size);
            let mut frames = vec![[0f32; 2]; size as usize];
            let mut speaker = vec![[0f32; 2]; size as usize];
            // The pad's speaker plays while this endpoint does.
            struct Open;
            impl Drop for Open {
                fn drop(&mut self) {
                    super::super::speaker::endpoint(false);
                }
            }
            super::super::speaker::endpoint(true);
            let _open = Open;
            let mut mixed = vec![0f32; size as usize * channels];
            let mut logged = Instant::now();
            let (mut played, mut starved) = (0u64, 0u64);
            while !STOPPING.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(3));
                if STOPPING.load(Ordering::Acquire) {
                    break;
                }
                let padding = client.GetCurrentPadding()?;
                if padding >= target {
                    continue;
                }
                let want = (target - padding) as usize;
                let (got, stats) = {
                    let mut guard = lock();
                    let Some(ring) = guard.as_mut() else {
                        return Ok(());
                    };
                    ring.trim(BACKLOG);
                    let got = ring.pop_into(&mut frames[..want]);
                    frames[got..want].fill([0.0; 2]);
                    let stats = (ring.frames, ring.dropped, ring.peak);
                    if LOG.load(Ordering::Relaxed) && logged.elapsed() >= Duration::from_secs(5) {
                        ring.frames = 0;
                        ring.dropped = 0;
                        ring.peak = 0.0;
                    }
                    (got, stats)
                };
                // The speaker's frames beside them (as many as there are).
                let spoken = super::speaker_lock().as_mut().map_or(0, |ring| {
                    ring.trim(BACKLOG);
                    ring.pop_into(&mut speaker[..want])
                });
                speaker[spoken..want].fill([0.0; 2]);
                let got = got.max(spoken);
                // Nothing to play: let the endpoint run dry (it plays silence)
                // rather than add latency ahead of the next haptic sound.
                if got > 0 {
                    let data = render.GetBuffer(got as u32)?;
                    let gain = f32::from_bits(GAIN.load(Ordering::Relaxed));
                    let speaker_gain = f32::from_bits(super::SPEAKER_GAIN.load(Ordering::Relaxed));
                    let out = &mut mixed[..got * channels];
                    super::interleave_with_speaker(&frames[..got], gain, &speaker[..got], speaker_gain, channels, out);
                    if float {
                        std::ptr::copy_nonoverlapping(out.as_ptr(), data.cast::<f32>(), out.len());
                    } else {
                        let data = std::slice::from_raw_parts_mut(data.cast::<i16>(), out.len());
                        for (d, &s) in data.iter_mut().zip(out.iter()) {
                            *d = (s * 32767.0) as i16;
                        }
                    }
                    render.ReleaseBuffer(got as u32, 0)?;
                    played += got as u64;
                } else if padding == 0 {
                    starved += 1;
                }
                if LOG.load(Ordering::Relaxed) && logged.elapsed() >= Duration::from_secs(5) {
                    let secs = logged.elapsed().as_secs_f32();
                    tracing::info!(
                        mixer_frames_per_s = stats.0 as f32 / secs,
                        dropped = stats.1,
                        peak_db = 20.0 * stats.2.max(1e-9).log10(),
                        played_per_s = played as f32 / secs,
                        starved,
                        "haptics: levels"
                    );
                    logged = Instant::now();
                    played = 0;
                    starved = 0;
                }
            }
            let _ = client.Stop();
            Ok(())
        }
    }
}

/// Hooks the mixer when `LARP_DS_HAPTICS` is on (default on when a PlayStation
/// controller is detected; `0` disables), once, in the main image.
#[cfg(windows)]
pub(super) fn install() {
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(base) = crate::runtime::main_image() else {
        return;
    };
    // SAFETY: called while the HLE modules are set up, before the title runs.
    unsafe { apply_asked(base, crate::runtime::image_size(base)) };
}

/// The PS5 build's pad-speaker routing in the Xbox build (`super::speaker`):
/// the mono `Pad` group made right after `PadHaptics`, and the voice mixer's
/// choice of a route-6 voice's route read from our values, so the
/// pad-speaker sounds move between the TV and the pad at run time. For
/// the retail build (b99f876b...) only: every site is compared before any is
/// written, and each change alone leaves the title as it was while the
/// speaker is not live. The addresses are those larp's private build placed
/// (ported from lobomfz/VIctory-xmem#589).
#[cfg(windows)]
mod pad_speaker {
    use super::{GROUP_COUNT, GROUP_SIZE, GROUPS, MANAGER};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The function that makes the `PadHaptics` group `()`, and its first 6
    /// bytes (`push rsi; push rdi; sub rsp, 38h`, position independent).
    const HAPTICS_MADE: usize = 0x5cb_2fd0;
    const HAPTICS_MADE_ENTRY: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x38];
    /// `create(manager, name, channels, flag, byte, size) -> group`, the mix
    /// bus setup `(index, channels, flag)` (the group's index at +0x7d4), and
    /// `(manager, group)` appending to the render list (count u32 at +0x12d0,
    /// room for 18: +0x1240 to +0x12d0; the title checks no bound).
    const GROUP_CREATE: usize = 0x180_e380;
    const GROUP_SETUP: usize = 0x83_fcd0;
    const GROUP_INDEX_AT: usize = 0x7d4;
    const RENDER_ADD: usize = 0x58f_baa0;
    const RENDER_COUNT_AT: usize = 0x12d0;
    const RENDER_CAPACITY: u32 = 18;
    /// `mov edi, 2` in the voice mixer: a route-6 voice made a route-2 one.
    const REMAP: usize = 0x4de_69cf;
    const REMAP_OLD: [u8; 5] = [0xbf, 0x02, 0x00, 0x00, 0x00];
    /// `je +0x3f6`: the mixer's route-6 branch, which mixes into no group on
    /// this build; the PS5 build's voice takes the normal path.
    const ROUTE_BRANCH: usize = 0x4de_6bc0;
    const ROUTE_BRANCH_OLD: [u8; 6] = [0x0f, 0x84, 0xf6, 0x03, 0x00, 0x00];
    /// The route lookup's jump table (32-bit displacements from it, one per
    /// route from 2: `lea r9d, [rdx-2]`), route 6's entry (the fifth), and
    /// where it leads (a `ret` with eax 0).
    const ROUTE_TABLE: usize = 0x674_f470;
    const ROUTE_ENTRY: usize = 0x674_f480;
    const ROUTE_FALLBACK: usize = 0x4de_7317;
    /// A 6-byte no-op (`nop word [rax+rax+0]`).
    const NOP6: [u8; 6] = [0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00];

    static IMAGE: AtomicUsize = AtomicUsize::new(0);
    /// The original `PadHaptics` maker (its 6 bytes, then a jump back).
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    /// The manager `Pad` was made for (made once per manager).
    static PAD_MANAGER: AtomicUsize = AtomicUsize::new(0);

    /// The PS5 build's controller-speaker mix group.
    const PAD_NAME: &[u8] = b"Pad\0";

    /// A jump to `to` through the 8 bytes after it (`jmp [rip+0]`).
    fn jump(to: usize) -> [u8; 14] {
        let mut j = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        j[6..].copy_from_slice(&(to as u64).to_le_bytes());
        j
    }

    /// `push rax; mov rax, slot; mov edi, [rax]; pop rax; ret`: the route a
    /// route-6 voice takes, in place of `mov edi, 2`.
    fn route_stub(slot: usize) -> Vec<u8> {
        let mut s = vec![0x50, 0x48, 0xb8];
        s.extend_from_slice(&(slot as u64).to_le_bytes());
        s.extend_from_slice(&[0x8b, 0x38, 0x58, 0xc3]);
        s
    }

    /// `mov rax, slot; mov eax, [rax]; ret`: the group route 6 leads to.
    fn route_group_stub(slot: usize) -> Vec<u8> {
        let mut s = vec![0x48, 0xb8];
        s.extend_from_slice(&(slot as u64).to_le_bytes());
        s.extend_from_slice(&[0x8b, 0x00, 0xc3]);
        s
    }

    /// A page of ours within reach of 32-bit displacements from the image
    /// at `base` (below it, as close as is free).
    fn near_page(base: usize) -> Option<usize> {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        const STEP: usize = 0x1_0000;
        let start = base & !(STEP - 1);
        for i in 1..0x4000usize {
            let Some(at) = start.checked_sub(i * STEP) else { break };
            // SAFETY: a request for a fresh page of our own at a free address.
            let page = unsafe { VirtualAlloc(at as *const _, STEP, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) };
            if !page.is_null() {
                return Some(page as usize);
            }
        }
        None
    }

    /// `bytes` written at `at`, made writable for the write and put back.
    ///
    /// # Safety
    /// `at` is code of the mapped image that nothing runs yet.
    unsafe fn write(at: usize, bytes: &[u8]) -> bool {
        use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
        let mut old = 0;
        // SAFETY: as the caller says.
        unsafe {
            if VirtualProtect(at as *const _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
            VirtualProtect(at as *const _, bytes.len(), old, &mut old);
        }
        true
    }

    /// A 32-bit displacement from `from` to `to`, if in reach.
    fn rel32(from: usize, to: usize) -> Option<[u8; 4]> {
        i32::try_from(to as i64 - from as i64).ok().map(i32::to_le_bytes)
    }

    /// Places the routing: route 6's table entry at a stub that reads the
    /// speaker's group, the mixer's route-6 branch made a no-op, the
    /// mixer's `mov edi, 2` a call of a stub that reads the speaker's route,
    /// and the `PadHaptics` maker detoured to make `Pad` after it.
    ///
    /// # Safety
    /// The image of `size` bytes at `base` stays mapped and nothing of it runs yet.
    pub(super) unsafe fn place(base: usize, size: usize) {
        let Some(fallback) = rel32(base + ROUTE_TABLE, base + ROUTE_FALLBACK) else { return };
        let sites: [(usize, &[u8]); 4] =
            [(ROUTE_ENTRY, &fallback), (ROUTE_BRANCH, &ROUTE_BRANCH_OLD), (REMAP, &REMAP_OLD), (HAPTICS_MADE, &HAPTICS_MADE_ENTRY)];
        // SAFETY: inside the mapped image (each checked against `size`).
        let other = sites.iter().find(|(rva, bytes)| {
            rva + bytes.len() > size || unsafe { std::slice::from_raw_parts((base + rva) as *const u8, bytes.len()) } != *bytes
        });
        if let Some((rva, _)) = other {
            tracing::warn!(
                "DualSense speaker: the title's code at +{rva:#x} is not the code it was written for (another build?); the pad-speaker sounds stay on the TV"
            );
            return;
        }
        let Some(page) = near_page(base) else {
            tracing::warn!("DualSense speaker: no page within reach of the title; the pad-speaker sounds stay on the TV");
            return;
        };
        let (route, route_group) = super::super::speaker::slots();
        // The page: the group stub at +0, the route stub at +32, the hook's
        // jump at +64, the original maker (its 6 bytes, a jump back) at +96.
        let (group_at, route_at, hook_at, original_at) = (page, page + 32, page + 64, page + 96);
        let mut original = HAPTICS_MADE_ENTRY.to_vec();
        original.extend_from_slice(&jump(base + HAPTICS_MADE + HAPTICS_MADE_ENTRY.len()));
        let (Some(entry), Some(call), Some(detour)) = (
            rel32(base + ROUTE_TABLE, group_at),
            rel32(base + REMAP + 5, route_at),
            rel32(base + HAPTICS_MADE + 5, hook_at),
        ) else {
            tracing::warn!("DualSense speaker: our page is out of reach; the pad-speaker sounds stay on the TV");
            return;
        };
        // SAFETY: our page; then the sites compared above, nothing running yet.
        let placed = unsafe {
            for (at, bytes) in [
                (group_at, route_group_stub(route_group)),
                (route_at, route_stub(route)),
                (hook_at, jump(made as extern "system" fn(usize, usize, usize, usize) -> u64 as usize).to_vec()),
                (original_at, original),
            ] {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
            }
            IMAGE.store(base, Ordering::Release);
            ORIGINAL.store(original_at, Ordering::Release);
            let mut call_bytes = [0xe8u8, 0, 0, 0, 0];
            call_bytes[1..].copy_from_slice(&call);
            let mut detour_bytes = [0xe9u8, 0, 0, 0, 0, 0x90];
            detour_bytes[1..5].copy_from_slice(&detour);
            write(base + ROUTE_ENTRY, &entry)
                && write(base + ROUTE_BRANCH, &NOP6)
                && write(base + REMAP, &call_bytes)
                && write(base + HAPTICS_MADE, &detour_bytes)
        };
        if placed {
            tracing::info!("DualSense speaker: the PS5 build's pad-speaker routing is in (LARP_DS_SPEAKER, LARP_DS_SPEAKER_GAIN_DB)");
        } else {
            tracing::warn!("DualSense speaker: the title's code would not become writable; the pad-speaker sounds stay on the TV");
        }
    }

    /// In place of the function that makes `PadHaptics`: it, then `Pad`.
    extern "system" fn made(a: usize, b: usize, c: usize, d: usize) -> u64 {
        // SAFETY: the function as it was, with the title's arguments.
        let original: extern "system" fn(usize, usize, usize, usize) -> u64 =
            unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
        let result = original(a, b, c, d);
        // SAFETY: on the thread that makes the title's mix groups, right
        // after it made `PadHaptics`.
        unsafe { make_pad() };
        result
    }

    /// Makes the mono `Pad` group as the title makes its routed groups: the
    /// manager's `create`, the mix bus setup, the render list. Once per
    /// manager; not when the render list is full.
    ///
    /// # Safety
    /// On the thread that makes the title's mix groups, while it makes them.
    unsafe fn make_pad() {
        let base = IMAGE.load(Ordering::Acquire);
        // SAFETY: (the whole block) the title's globals and its manager's
        // fields; the calls are the title's own, with the arguments it passes
        // them for its groups.
        unsafe {
            let manager = std::ptr::read_volatile((base + MANAGER) as *const usize);
            if manager == 0 || PAD_MANAGER.load(Ordering::Acquire) == manager {
                return;
            }
            let listed = std::ptr::read_volatile((manager + RENDER_COUNT_AT) as *const u32);
            if listed >= RENDER_CAPACITY {
                tracing::warn!(listed, "DualSense speaker: the mixer's render list is full, Pad is not made");
                return;
            }
            type Create = extern "system" fn(usize, *const u8, u32, u8, u8, u32) -> usize;
            type Setup = extern "system" fn(u32, u32, u8);
            type Add = extern "system" fn(usize, usize);
            let create: Create = std::mem::transmute(base + GROUP_CREATE);
            let setup: Setup = std::mem::transmute(base + GROUP_SETUP);
            let add: Add = std::mem::transmute(base + RENDER_ADD);
            // Mono, as the PS5 build's `Pad`; the rest as `PadHaptics`.
            let group = create(manager, PAD_NAME.as_ptr(), 1, 1, 0, u32::MAX);
            let groups = std::ptr::read_volatile((manager + GROUPS) as *const usize);
            let count = std::ptr::read_volatile((manager + GROUP_COUNT) as *const u32) as usize;
            let offset = group.wrapping_sub(groups);
            let index = offset / GROUP_SIZE;
            if group == 0 || groups == 0 || !offset.is_multiple_of(GROUP_SIZE) || index >= count {
                tracing::warn!("DualSense speaker: Pad was not made; the pad-speaker sounds stay on the TV");
                return;
            }
            let own = std::ptr::read_volatile((group + GROUP_INDEX_AT) as *const u32);
            setup(own, 1, 1);
            add(manager, group);
            PAD_MANAGER.store(manager, Ordering::Release);
            super::super::speaker::made(index as u32);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stubs_and_entry() {
            let slot = 0x1122_3344_5566_7788usize;
            let stub = route_stub(slot);
            assert_eq!(stub[..3], [0x50, 0x48, 0xb8]);
            assert_eq!(stub[3..11], slot.to_le_bytes());
            assert_eq!(stub[11..], [0x8b, 0x38, 0x58, 0xc3]);
            let stub = route_group_stub(slot);
            assert_eq!(stub[..2], [0x48, 0xb8]);
            assert_eq!(stub[2..10], slot.to_le_bytes());
            assert_eq!(stub[10..], [0x8b, 0x00, 0xc3]);
            // Route 6's entry is the fifth of a table indexed by route - 2.
            assert_eq!(ROUTE_ENTRY - ROUTE_TABLE, (6 - 2) * 4);
            assert_eq!(PAD_NAME, b"Pad\0");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_order_and_drops_oldest() {
        let mut r = Ring::new(4);
        r.push(&[1.0, 2.0, 3.0], &[-1.0, -2.0, -3.0]);
        r.push(&[4.0, 5.0], &[-4.0, -5.0]);
        assert_eq!(r.dropped, 1);
        assert_eq!(r.frames, 2);
        assert_eq!(r.peak, 5.0);
        let mut out = [[0.0; 2]; 8];
        assert_eq!(r.pop_into(&mut out), 4);
        assert_eq!(
            out[..4],
            [[2.0, -2.0], [3.0, -3.0], [4.0, -4.0], [5.0, -5.0]]
        );
        assert_eq!(r.pop_into(&mut out), 0);
        r.push(&[1.0, 2.0, 3.0], &[0.0; 3]);
        r.trim(1);
        assert_eq!(r.pop_into(&mut out), 1);
        assert_eq!(out[0], [3.0, 0.0]);
    }

    #[test]
    fn interleaves_on_channels_3_and_4() {
        let mut out = [9.0f32; 8];
        interleave(&[[0.1, -0.2], [0.5, 0.9]], 2.0, 4, &mut out);
        assert_eq!(out, [0.0, 0.0, 0.2, -0.4, 0.0, 0.0, 1.0, 1.0]);
        // Fewer than 4 channels: nothing is played.
        let mut out = [9.0f32; 4];
        interleave(&[[0.1, 0.2], [0.3, 0.4]], 1.0, 2, &mut out);
        assert_eq!(out, [0.0; 4]);
    }

    #[cfg(windows)]
    #[test]
    fn endpoint_names() {
        assert!(player::is_dualsense(
            "Speakers (DualSense Wireless Controller)"
        ));
        assert!(player::is_dualsense("Speakers (Wireless Controller)"));
        assert!(!player::is_dualsense("Speakers (Realtek(R) Audio)"));
    }

    #[cfg(windows)]
    #[test]
    fn endpoint_selection_skips_failing_and_stereo_endpoints_to_reach_usb_4ch() {
        let candidates = vec![
            (0u32, "Speakers (Realtek(R) Audio)".to_owned()),
            (1u32, "Speakers (Wireless Controller)".to_owned()),
            (2u32, "Headset (Wireless Controller)".to_owned()),
            (3u32, "Speakers (DualSense Wireless Controller)".to_owned()),
        ];
        let picked = player::select_endpoint(candidates, |&id, _| match id {
            1 => Err("AUDCLNT_E_DEVICE_INVALIDATED"),
            2 => Ok(2),
            3 => Ok(4),
            other => panic!("non-DualSense endpoint {other} should not be probed"),
        });
        assert_eq!(
            picked,
            Some((3u32, "Speakers (DualSense Wireless Controller)".to_owned()))
        );

        // When every matching candidate fails or is non-4-channel, returns None cleanly.
        let none = player::select_endpoint(
            vec![
                (10u32, "Speakers (Wireless Controller)".to_owned()),
                (11u32, "Headset (DualSense Wireless Controller)".to_owned()),
            ],
            |&id, _| if id == 10 { Err("unavailable") } else { Ok(2) },
        );
        assert_eq!(none, None);
    }

    #[cfg(windows)]
    #[test]
    fn wake_player_interrupts_reconnect_wait_promptly() {
        use std::time::{Duration, Instant};

        let seq = wake_seq();
        let waker = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            wake_player();
        });
        let started = Instant::now();
        wait_for_retry(seq, Duration::from_secs(3));
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "retry wait should wake promptly on USB reconnect or shutdown"
        );
        waker.join().unwrap();
    }

    #[test]
    fn haptics_env_parser_trims_whitespace() {
        assert_eq!(parse_haptics_setting(None), HapticsSetting::Auto);
        assert_eq!(parse_haptics_setting(Some("")), HapticsSetting::Auto);
        assert_eq!(parse_haptics_setting(Some("   ")), HapticsSetting::Auto);
        assert_eq!(parse_haptics_setting(Some("0")), HapticsSetting::Off);
        // Windows cmd `set LARP_DS_HAPTICS=0 && ...` leaves a trailing space.
        assert_eq!(parse_haptics_setting(Some("0 ")), HapticsSetting::Off);
        assert_eq!(parse_haptics_setting(Some(" off ")), HapticsSetting::Off);
        assert_eq!(parse_haptics_setting(Some("FALSE")), HapticsSetting::Off);
        assert_eq!(parse_haptics_setting(Some("1")), HapticsSetting::ForceOn);
        assert_eq!(parse_haptics_setting(Some("1 ")), HapticsSetting::ForceOn);
        assert_eq!(parse_haptics_setting(Some(" true ")), HapticsSetting::ForceOn);
    }

    #[test]
    fn live_gain_updates_linear_scale_and_clamps() {
        set_gain_db(0.0);
        assert!((f32::from_bits(GAIN.load(Ordering::Relaxed)) - 1.0).abs() < 1e-5);
        set_gain_db(6.0);
        assert!((f32::from_bits(GAIN.load(Ordering::Relaxed)) - 1.995_262).abs() < 1e-4);
        set_gain_db(100.0);
        let max_scale = 10f32.powf(24.0 / 20.0);
        assert!((f32::from_bits(GAIN.load(Ordering::Relaxed)) - max_scale).abs() < 1e-4);
        set_gain_db(-100.0);
        let min_scale = 10f32.powf(-24.0 / 20.0);
        assert!((f32::from_bits(GAIN.load(Ordering::Relaxed)) - min_scale).abs() < 1e-5);
        set_gain_db(f32::NAN);
        set_gain_db(f32::INFINITY);
        assert!((f32::from_bits(GAIN.load(Ordering::Relaxed)) - min_scale).abs() < 1e-5);
    }

    #[test]
    fn the_start_gain_is_clamped_like_the_live_one() {
        let db = |db: f32| 10f32.powf(db / 20.0);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        assert!(close(gain_from_text(Some("40")), db(24.0)));
        assert!(close(gain_from_text(Some("-100")), db(-24.0)));
        assert!(close(gain_from_text(Some(" 8 ")), db(8.0)));
        assert!(close(gain_from_text(Some("0")), 1.0));
        for junk in [None, Some(""), Some("x"), Some("NaN"), Some("inf")] {
            assert!(close(gain_from_text(junk), db(DEFAULT_GAIN_DB)), "{junk:?}");
        }
    }
}
