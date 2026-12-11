//! The PS5 build's pad-speaker sounds on a DualSense's speaker. The sounds
//! the PS5 build plays from the pad (phone calls, GPS, police radio, some
//! mini-games) carry effect route 6, which it sends to a mono mix group
//! `Pad` feeding only the pad's speaker. The Xbox build never makes `Pad`,
//! and its voice mixer, finding no pad speaker, turns a route-6 voice into
//! a route-2 one (the TV's `SFX Mix`).
//!
//! Patches in the title (`super::haptics`, beside its mixer hook) make the
//! same `Pad` group right after `PadHaptics` and let the mixer read two of
//! our values where it chooses the route ([`slots`]): the route a route-6
//! voice takes (2, the TV, or 6) and the group route 6 leads to. While the
//! speaker is live ([`update`]) they say 6 and `Pad`: the voices are mixed
//! into `Pad` and not into the TV's mix, so the sounds move to the pad as
//! on a PS5 and are not copied. Otherwise they say 2 and 0, the Xbox build's
//! own routing: the sounds play on the TV as before, the moment the speaker
//! stops (switch off, the pad's audio endpoint gone, the end of the run).
//!
//! `Pad`'s frames ([`push`]) go to channels 1 and 2 of the DualSense's
//! 4-channel USB audio endpoint, through the player that plays the haptics
//! on channels 3 and 4. The pad keeps its speaker muted until it is sent its
//! audio routing: the output reports a USB DualSense is sent carry it while
//! the speaker is live, and one is sent when it goes live and every
//! [`RESEND`] ([`routing_due`]). Wired (USB) only: over Bluetooth the pad
//! has no audio endpoint, and the sounds stay on the TV.
//!
//! `LARP_DS_SPEAKER`: unset, live while a DualSense's audio endpoint plays
//! and the title's patches are in; `0` off (no patch is placed, the sounds
//! stay on the TV). `LARP_DS_SPEAKER_GAIN_DB` (default 10): the capture is
//! taken after the title's gain chain, so its volume settings apply, with
//! this on top.
//!
//! Ported from lobomfz/VIctory-xmem#589 ("dualsense: Controller speaker
//! support", jyksityisyys, ece2d14f, GPL-3.0), as larp's private build
//! carried it (the route switched at run time rather than patched once, so
//! the sounds go back to the TV when the pad cannot play them; route 6's
//! jump-table entry is the table's fifth, as the lookup indexes by route-2).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// `LARP_DS_SPEAKER_GAIN_DB`'s default.
pub(super) const DEFAULT_GAIN_DB: f32 = 10.0;
/// How often a USB DualSense whose speaker plays is sent its audio routing
/// again: opening its audio interface, or the audio stack, can reset it.
pub(super) const RESEND: Duration = Duration::from_secs(10);
/// The routes the mixer gives a route-6 voice: the TV's (the Xbox build's
/// choice) and the pad speaker's (the PS5 build's).
const ROUTE_TV: u32 = 2;
const ROUTE_PAD: u32 = 6;
/// What the route lookup answers for route 6 on this build (a `ret` with
/// eax 0).
const NO_GROUP: u32 = 0;

/// `LARP_DS_SPEAKER`: on unless `0`.
fn parse_switch(value: Option<&str>) -> bool {
    value.map(str::trim) != Some("0")
}

/// Whether the speaker is wanted at all (`LARP_DS_SPEAKER` is not `0`):
/// the title's patches for it go in.
pub(super) fn wanted() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| parse_switch(std::env::var("LARP_DS_SPEAKER").ok().as_deref()));
    *ON
}

/// The linear gain from `LARP_DS_SPEAKER_GAIN_DB` (clamped to -24..+24 dB).
pub(super) fn gain() -> f32 {
    let db = std::env::var("LARP_DS_SPEAKER_GAIN_DB")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|db| db.is_finite())
        .unwrap_or(DEFAULT_GAIN_DB)
        .clamp(-24.0, 24.0);
    10f32.powf(db / 20.0)
}

/// Read by the title's code through our stubs ([`slots`]): the route a
/// route-6 voice takes, and the group route 6 leads to.
static ROUTE: AtomicU32 = AtomicU32::new(ROUTE_TV);
static ROUTE_GROUP: AtomicU32 = AtomicU32::new(NO_GROUP);
/// `Pad`'s index in the manager's groups, once made.
static GROUP: AtomicU32 = AtomicU32::new(u32::MAX);

/// What the speaker's being live depends on, and whether it is.
struct State {
    /// The player has the pad's audio endpoint open.
    endpoint: bool,
    released: bool,
    live: bool,
    /// Counts the times it went live: the routing is sent again.
    generation: u32,
}

static STATE: Mutex<State> = Mutex::new(State {
    endpoint: false,
    released: false,
    live: false,
    generation: 0,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Where the two values the title's code reads lie: the route of a
/// route-6 voice (u32), and the group route 6 leads to (u32).
pub(super) fn slots() -> (usize, usize) {
    (ROUTE.as_ptr() as usize, ROUTE_GROUP.as_ptr() as usize)
}

/// The title made `Pad`, at this index of its manager's groups.
pub(super) fn made(index: u32) {
    GROUP.store(index, Ordering::Release);
    tracing::info!(
        index,
        "DualSense speaker: the PS5 build's Pad mix group is made"
    );
    update(|_| {});
}

/// `Pad`'s index, once made.
pub(super) fn group() -> Option<u32> {
    let index = GROUP.load(Ordering::Acquire);
    (index != u32::MAX).then_some(index)
}

/// Whether the speaker plays now: `Pad`'s frames are taken, and a USB
/// DualSense's reports carry its audio routing.
pub(super) fn live() -> bool {
    ROUTE.load(Ordering::Relaxed) == ROUTE_PAD
}

/// The player opened the pad's audio endpoint, or lost it.
pub(super) fn endpoint(open: bool) {
    update(|s| s.endpoint = open);
}

/// The end of the run: the sounds go back to the TV for good.
pub(super) fn release() {
    update(|s| s.released = true);
}

/// Whether a pad's reader is to send its pad the audio routing now: when
/// the speaker went live since `sent` and every [`RESEND`] while it is.
/// `sent` is that reader's own record (the time it went live, and when).
pub(super) fn routing_due(sent: &mut Option<(u32, Instant)>) -> bool {
    let generation = {
        let state = state();
        if !state.live {
            *sent = None;
            return false;
        }
        state.generation
    };
    if sent.is_some_and(|(g, at)| g == generation && at.elapsed() < RESEND) {
        return false;
    }
    if sent.is_none_or(|(g, _)| g != generation) {
        tracing::info!("DualSense speaker: the pad is sent the routing that unmutes its speaker");
    }
    *sent = Some((generation, Instant::now()));
    true
}

/// The audio routing a USB DualSense's output report carries while the
/// speaker plays, at `common` (its first valid-flag byte): speaker volume
/// 100 % (the most it takes), output path 3 (the headphone outputs muted,
/// the right channel to the speaker), the speaker's preamp at +6 dB. Only
/// those fields are flagged. The values Linux's hid-playstation driver sets
/// without headphones, as lobomfz/VIctory-xmem#589 sends them.
pub(super) fn add_routing(report: &mut [u8], common: usize) {
    if report.len() <= common + 37 {
        return;
    }
    // Valid flags 0: speaker volume, audio control; 1: audio control 2.
    report[common] |= 0x20 | 0x80;
    report[common + 1] |= 0x80;
    report[common + 5] = 0x64;
    report[common + 7] = 0x30;
    report[common + 37] = 0x02;
}

/// Whether the speaker plays: wanted, `Pad` made, the endpoint open, the
/// run not ending.
fn is_live(state: &State, wanted: bool, made: bool) -> bool {
    wanted && made && state.endpoint && !state.released
}

/// What the title's code is to read: the route of a route-6 voice and the
/// group route 6 leads to.
fn routes(live: bool, group: u32) -> (u32, u32) {
    if live {
        (ROUTE_PAD, group)
    } else {
        (ROUTE_TV, NO_GROUP)
    }
}

/// Changes the state and, when the speaker goes live or stops, the routes
/// the title's code reads.
fn update(change: impl FnOnce(&mut State)) {
    let mut state = state();
    change(&mut state);
    let group = GROUP.load(Ordering::Acquire);
    let live = is_live(&state, wanted(), group != u32::MAX);
    if live == state.live {
        return;
    }
    state.live = live;
    let (route, route_group) = routes(live, group);
    // The group first when going live and last when stopping, so a voice
    // that reads one of them between the two writes still finds a group.
    if live {
        ROUTE_GROUP.store(route_group, Ordering::Release);
        ROUTE.store(route, Ordering::Release);
        state.generation = state.generation.wrapping_add(1);
        tracing::info!("DualSense speaker: the pad-speaker sounds play from the pad");
    } else {
        ROUTE.store(route, Ordering::Release);
        ROUTE_GROUP.store(route_group, Ordering::Release);
        super::haptics::clear_speaker();
        tracing::info!(
            endpoint = state.endpoint,
            released = state.released,
            "DualSense speaker: the pad-speaker sounds play on the TV"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_values() {
        assert!(parse_switch(None));
        assert!(parse_switch(Some("1")));
        assert!(parse_switch(Some("")));
        assert!(!parse_switch(Some("0")));
        assert!(!parse_switch(Some(" 0 ")));
    }

    #[test]
    fn live_needs_everything() {
        let mut s = State {
            endpoint: true,
            released: false,
            live: false,
            generation: 0,
        };
        assert!(is_live(&s, true, true));
        assert!(!is_live(&s, false, true));
        assert!(!is_live(&s, true, false));
        s.endpoint = false;
        assert!(!is_live(&s, true, true));
        s.endpoint = true;
        s.released = true;
        assert!(!is_live(&s, true, true));
    }

    #[test]
    fn routes_follow_the_speaker() {
        assert_eq!(routes(true, 41), (6, 41));
        assert_eq!(routes(false, 41), (2, 0));
    }

    #[test]
    fn routing_fields() {
        // A USB DualSense report: id 0x02, its flags from byte 1.
        let mut report = [0u8; 48];
        report[0] = 0x02;
        report[1] = 0x03;
        add_routing(&mut report, 1);
        assert_eq!((report[1], report[2]), (0x03 | 0xA0, 0x80));
        assert_eq!((report[6], report[8], report[38]), (0x64, 0x30, 0x02));
        // Too short: nothing written.
        let mut short = [0u8; 20];
        add_routing(&mut short, 1);
        assert_eq!(short, [0u8; 20]);
    }
}
