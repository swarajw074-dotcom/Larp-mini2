//! One thread, `larp-gpu-ahead`, that makes GPU memory before a thread that
//! must not wait needs it and lets go of upload heaps whose release waits
//! in the driver.
//!
//! A caller only asks ([`want`]): it notes the time of its ask and unparks
//! the thread. No lock is taken and no thread is spawned, so it may ask under
//! any lock of the layer's. An ask is never lost: one made while its job
//! waits out a back-off is run once the back-off ends.
//!
//! Moving a driver call here does not make it free: it still takes the
//! driver's lock, and a recorder entering the driver meanwhile waits behind
//! it. The jobs exist to make fewer such calls on the threads that wait
//! (memory made once, ahead, and kept), not to move them.
//!
//! Upload arena and heap counters are reported every few seconds in the
//! presenting thread's timing line.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{AcqRel, Acquire, Relaxed}};
use std::time::{Duration, Instant};

/// The jobs, in priority order (their numbers are their places in [`JOBS`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum Job {
    /// The next upload arena of `crate::texevents`, placed in an upload heap there is.
    Arena = 0,
    /// A heap of upload memory of `crate::heaps`, made ahead.
    UploadHeap = 1,
    /// An emptied upload heap released (`crate::heaps`), one a pass.
    Release = 2,
}

/// What a job did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    /// All done.
    Done,
    /// More to do: asked again.
    More,
    /// The upload creation claim is busy: run again after [`LATER`].
    Later,
    /// A driver call failed (or the job panicked): run again after
    /// [`BACK_OFF`].
    Failed,
}

/// How long a job waits after `Step::Later`.
const LATER: Duration = Duration::from_millis(100);
/// How long a job waits after `Step::Failed`.
const BACK_OFF: Duration = Duration::from_secs(1);
/// An ask older than this goes before the priority order (the oldest
/// first), so that no job waits for good behind others asked again and again.
const OVERDUE_MS: u64 = 250;

/// The jobs and what runs them, in priority order.
const JOBS: [(Job, fn() -> Step); 3] = [
    (Job::Arena, crate::texevents::make_ahead),
    (Job::UploadHeap, crate::heaps::make_upload_ahead),
    (Job::Release, crate::heaps::release_one),
];
const N: usize = JOBS.len();

/// Per job, the only "asked" mark: the ms since the start ([`now_ms`]) of
/// its first ask not yet taken up (0: not asked). [`want`] sets it from 0;
/// the thread takes it up with a swap to 0 and measures the wait from it.
static PENDING: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
static WORKER: OnceLock<Option<std::thread::JoinHandle<()>>> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn worker() -> Option<&'static std::thread::JoinHandle<()>> {
    WORKER.get()?.as_ref().filter(|worker| !worker.is_finished())
}

/// A thread handle can outlive the worker. Once it exits, callers use the
/// inline paths again.
pub(crate) fn running() -> bool {
    worker().is_some()
}

/// Asks the worker to run the job if the worker is available.
pub(crate) fn want(job: Job) {
    let Some(worker) = worker() else { return };
    if PENDING[job as usize].compare_exchange(0, now_ms(), AcqRel, Relaxed).is_ok() {
        worker.thread().unpark();
    }
}

/// [`start`], once: called by `crate::host::host` on every call after the host is published (one
/// check after the first); other callers wait for the first. A panic in it is caught inside the
/// `Once`, which so is never poisoned; without the thread, `running()` is false and the callers
/// do as before.
pub(crate) fn start_once() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = catch_unwind(start);
    });
}

/// Starts the thread (once, [`start_once`]).
fn start() {
    // Each switch says itself here, outside any lock.
    let (_, ahead) = (
        crate::perf_flags::upload_singleflight(),
        crate::perf_flags::upload_ahead(),
    );
    // With memory made ahead off there is nothing for the thread to do: no
    // thread, so `running()` is false and memory is made and let go where it
    // is needed, as before.
    if !ahead {
        return;
    }
    let _ = now_ms();
    WORKER.get_or_init(|| match std::thread::Builder::new().name("larp-gpu-ahead".into()).spawn(run) {
        Ok(h) => Some(h),
        Err(e) => {
            tracing::warn!("memory made ahead: no thread for it ({e}): memory is made where it is needed, as before");
            None
        }
    });
}

/// What runs next.
#[derive(Debug, PartialEq, Eq)]
enum Pick {
    Run(usize),
    SleepUntil(Instant),
    Sleep,
}

/// Which job runs: among the jobs asked whose `Failed` back-off is over and
/// whose `Later` back-off is over, an overdue one (the
/// oldest ask first, then by priority), else the first by priority. With
/// none ready, sleep until the earliest of the asked jobs is, or until an
/// ask.
fn next_job(
    asked: &[u64; N],
    later_until: &[Option<Instant>; N],
    failed_until: &[Option<Instant>; N],
    now: Instant,
    now_ms: u64,
) -> Pick {
    let ready = |i: usize| {
        asked[i] != 0
            && failed_until[i].is_none_or(|t| now >= t)
            && later_until[i].is_none_or(|t| now >= t)
    };
    let overdue = (0..N)
        .filter(|&i| ready(i) && now_ms.saturating_sub(asked[i]) >= OVERDUE_MS)
        .min_by_key(|&i| (asked[i], i));
    if let Some(i) = overdue.or_else(|| (0..N).find(|&i| ready(i))) {
        return Pick::Run(i);
    }
    // An asked job is ready once both of its back-offs are over.
    let ready_at = |i: usize| {
        match (failed_until[i], later_until[i]) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    };
    match (0..N).filter(|&i| asked[i] != 0).filter_map(ready_at).min() {
        Some(t) => Pick::SleepUntil(t),
        None => Pick::Sleep,
    }
}

/// Puts a job of the thread's own back as asked (no unpark: it is this
/// thread).
fn rearm(i: usize) {
    let _ = PENDING[i].compare_exchange(0, now_ms(), AcqRel, Relaxed);
}

fn run() {
    let mut later_until = [None::<Instant>; N];
    let mut failed_until = [None::<Instant>; N];
    let mut failures = [0u32; N];
    let mut ram_due = Instant::now();
    loop {
        let mut now = Instant::now();
        if now >= ram_due {
            maintain_upload_ram();
            now = Instant::now();
            ram_due = now + Duration::from_secs(1);
        }
        let asked: [u64; N] = std::array::from_fn(|i| PENDING[i].load(Acquire));
        let i = match next_job(&asked, &later_until, &failed_until, now, now_ms()) {
            Pick::Run(i) => i,
            Pick::SleepUntil(t) => {
                std::thread::park_timeout(t.min(ram_due).saturating_duration_since(now));
                continue;
            }
            Pick::Sleep => {
                std::thread::park_timeout(ram_due.saturating_duration_since(now));
                continue;
            }
        };
        let asked_at = PENDING[i].swap(0, AcqRel);
        let step = catch_unwind(AssertUnwindSafe(JOBS[i].1)).unwrap_or_else(|_| {
            static SAID: [std::sync::Once; N] = [const { std::sync::Once::new() }; N];
            SAID[i].call_once(|| tracing::warn!(job = ?JOBS[i].0, "memory made ahead: a job panicked: retried later (said once)"));
            Step::Failed
        });
        note(i, asked_at, step);
        match step {
            Step::Done => {
                (later_until[i], failed_until[i]) = (None, None);
                failures[i] = 0;
            }
            Step::More => {
                later_until[i] = None;
                failures[i] = 0;
                rearm(i);
            }
            Step::Later => {
                later_until[i] = Some(Instant::now() + LATER);
                rearm(i);
            }
            Step::Failed => {
                failed_until[i] = Some(Instant::now() + BACK_OFF);
                // Tried again after the back-off, a few times; then only a new ask tries again.
                failures[i] += 1;
                if failures[i] < RETRIES {
                    rearm(i);
                }
            }
        }
    }
}

/// How many times in a row a failed job is tried again with no new ask.
const RETRIES: u32 = 3;

/// Per job: runs, the sum and the most of the ms from an ask to its run's
/// end, and failures.
static RUNS: [[AtomicU64; 4]; N] = [const { [const { AtomicU64::new(0) }; 4] }; N];

fn note(i: usize, asked_at: u64, step: Step) {
    let r = &RUNS[i];
    r[0].fetch_add(1, Relaxed);
    // 0: no time (an ask landed between a look and the claim).
    if asked_at != 0 {
        let ms = now_ms().saturating_sub(asked_at);
        r[1].fetch_add(ms, Relaxed);
        r[2].fetch_max(ms, Relaxed);
    }
    if step == Step::Failed {
        r[3].fetch_add(1, Relaxed);
    }
}

// ---- The host's RAM, sampled off the lock-holding threads.

/// Whether the host's free RAM is above its floor
/// at the last sample: no until the first.
static RAM_OK: AtomicBool = AtomicBool::new(false);
/// Enough RAM for one more speculative heap and the floor after it.
static RAM_GROW_OK: AtomicBool = AtomicBool::new(false);

/// [`RAM_OK`]: for decisions made under a lock, where the system call is
/// not made.
pub(crate) fn ram_ok() -> bool {
    RAM_OK.load(Relaxed)
}

pub(crate) fn ram_grow_ok() -> bool {
    RAM_GROW_OK.load(Relaxed)
}

pub(super) fn upload_ram_room(free: Option<u64>, floor_mb: u64) -> (bool, bool) {
    let floor = floor_mb << 20;
    let enough = |bytes| floor == 0 || free.is_none_or(|ram| ram >= bytes);
    (enough(floor), enough(floor + crate::heaps::HEAP))
}

/// A waiting arena tries existing ranges once the floor is met. If it
/// still needs a new heap, the higher threshold wakes the heap job.
pub(super) fn ram_recovery_job(before: (bool, bool), after: (bool, bool), waiting: bool) -> Option<Job> {
    if !waiting {
        None
    } else if after.0 && !before.0 {
        Some(Job::Arena)
    } else if after.1 && !before.1 {
        Some(Job::UploadHeap)
    } else {
        None
    }
}

/// Samples both RAM thresholds and finds any job that can resume.
fn sample_ram() -> Option<Job> {
    static FLOOR_MB: OnceLock<u64> = OnceLock::new();
    let floor_mb = *FLOOR_MB.get_or_init(|| {
        std::env::var("LARP_HOST_RAM_FLOOR_MB").ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(768)
            .min(1 << 26)
    });
    let free = (floor_mb != 0).then(crate::host::available_physical_ram).flatten();
    let (ok, can_grow) = upload_ram_room(free, floor_mb);
    let before = (RAM_OK.swap(ok, Relaxed), RAM_GROW_OK.swap(can_grow, Relaxed));
    ram_recovery_job(before, (ok, can_grow), crate::texevents::arena_waiting())
}

/// Called by the worker before making a heap, since several jobs can run
/// between the periodic samples.
pub(crate) fn refresh_ram_grow_ok() -> bool {
    let _ = sample_ram();
    ram_grow_ok()
}

/// Runs even when the title loads without presenting frames.
fn maintain_upload_ram() {
    let recovery = sample_ram();
    if !crate::perf_flags::upload_ahead() {
        return;
    }
    if !ram_ok() {
        crate::texevents::trim_next();
        crate::heaps::trim_empty_upload_heaps();
    } else if let Some(job) = recovery {
        want(job);
    }
}

// ---- Counters, said in one line.

/// Counted where it happens, read by [`line`]; cumulative from the start.
pub(crate) mod counter {
    /// Upload arenas made ahead and put in `NEXT`, taken from there by a cut,
    /// dropped under RAM pressure; an arena job that found no room and asked for a heap.
    pub(crate) const ARENA_AHEAD: usize = 0;
    pub(crate) const ARENA_TAKEN: usize = 1;
    pub(crate) const ARENA_SURPLUS: usize = 2;
    pub(crate) const ARENA_WAITED: usize = 3;
    /// Upload arenas made by a storage thread itself, and upload buffers of
    /// their own (over 8 MiB).
    pub(crate) const ARENA_INLINE: usize = 4;
    pub(crate) const OWN_UPLOAD: usize = 5;
    /// Heaps of upload memory made ahead and installed, made by a take that
    /// found no room, kept empty, released (by the worker), trimmed for RAM.
    pub(crate) const UPLOAD_HEAP_AHEAD: usize = 6;
    pub(crate) const UPLOAD_HEAP_INLINE: usize = 7;
    pub(crate) const UPLOAD_KEPT: usize = 8;
    pub(crate) const UPLOAD_RELEASED: usize = 9;
    pub(crate) const UPLOAD_RELEASED_AHEAD: usize = 10;
    pub(crate) const UPLOAD_TRIMMED: usize = 11;
    pub(crate) const COUNT: usize = 12;
}

static COUNTS: [AtomicU64; counter::COUNT] = [const { AtomicU64::new(0) }; counter::COUNT];

/// Counts one of [`counter`].
pub(crate) fn count(what: usize) {
    COUNTS[what].fetch_add(1, Relaxed);
}

/// Reports upload counters without taking locks on the presenting thread.
pub(crate) fn line() {
    if !running() {
        return;
    }
    let c = |i: usize| COUNTS[i].load(Relaxed);
    use counter::*;
    let jobs = (0..N)
        .map(|i| {
            let r = &RUNS[i];
            let runs = r[0].load(Relaxed);
            let mean = r[1].load(Relaxed).checked_div(runs).unwrap_or(0);
            format!("{:?} {runs}/{mean}/{} ms, {} failed", JOBS[i].0, r[2].load(Relaxed), r[3].load(Relaxed))
        })
        .collect::<Vec<_>>()
        .join("; ");
    tracing::info!(
        "memory made ahead (since the start; worker {}): upload arenas ahead {} (taken {}, surplus {}, waited for a heap \
         {}) inline {} own buffers {}; upload heaps ahead {} inline {} kept empty {} released {} (by the worker {}, \
         trimmed {}); RAM {}; jobs (runs/mean/most from ask to done): {jobs}",
        if running() { "running" } else { "none" },
        c(ARENA_AHEAD), c(ARENA_TAKEN), c(ARENA_SURPLUS), c(ARENA_WAITED), c(ARENA_INLINE), c(OWN_UPLOAD),
        c(UPLOAD_HEAP_AHEAD), c(UPLOAD_HEAP_INLINE), c(UPLOAD_KEPT), c(UPLOAD_RELEASED), c(UPLOAD_RELEASED_AHEAD),
        c(UPLOAD_TRIMMED),
        if RAM_OK.load(Relaxed) { "above its floor" } else { "below its floor" },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_heap_growth_leaves_room_above_the_ram_floor() {
        let floor = 768 << 20;
        let growth = floor + crate::heaps::HEAP;
        assert_eq!(upload_ram_room(Some(floor - 1), 768), (false, false));
        assert_eq!(upload_ram_room(Some(floor), 768), (true, false));
        assert_eq!(upload_ram_room(Some(growth - 1), 768), (true, false));
        assert_eq!(upload_ram_room(Some(growth), 768), (true, true));
        assert_eq!(upload_ram_room(Some(0), 0), (true, true));
    }

    #[test]
    fn jobs_are_in_their_numbers_places() {
        for (i, (job, _)) in JOBS.iter().enumerate() {
            assert_eq!(*job as usize, i);
        }
    }

    fn at(base: Instant, ms: u64) -> Option<Instant> {
        Some(base + Duration::from_millis(ms))
    }

    #[test]
    fn nothing_asked_sleeps() {
        let now = Instant::now();
        assert_eq!(next_job(&[0; N], &[None; N], &[None; N], now, 1000), Pick::Sleep);
    }

    #[test]
    fn an_asked_job_runs() {
        let now = Instant::now();
        assert_eq!(next_job(&[900; N], &[None; N], &[None; N], now, 1000), Pick::Run(0));
    }

    #[test]
    fn a_job_backing_off_keeps_its_ask_and_wakes_when_it_ends() {
        let now = Instant::now();
        let failed = [at(now, 500); N];
        assert_eq!(next_job(&[900; N], &[None; N], &failed, now, 1000), Pick::SleepUntil(now + Duration::from_millis(500)));
        let later = [at(now, 100); N];
        assert_eq!(next_job(&[900; N], &later, &[None; N], now, 1000), Pick::SleepUntil(now + Duration::from_millis(100)));
        // Once over, it runs.
        let past = now + Duration::from_millis(600);
        assert_eq!(next_job(&[900; N], &later, &failed, past, 1600), Pick::Run(0));
    }

    #[test]
    fn jobs_run_by_priority() {
        let now = Instant::now();
        let mut asked = [0; N];
        asked[1] = 990;
        asked[N - 1] = 995;
        assert_eq!(next_job(&asked, &[None; N], &[None; N], now, 1000), Pick::Run(1));
    }

    /// Two jobs asked again and again cannot keep a later one waiting: past `OVERDUE_MS` the oldest
    /// ask goes first.
    #[test]
    fn an_overdue_ask_goes_first_the_oldest_first() {
        let now = Instant::now();
        let mut asked = [0; N];
        asked[0] = 1990; // fresh, first by priority
        asked[N - 2] = 1500; // overdue
        asked[N - 1] = 1200; // overdue, older
        assert_eq!(next_job(&asked, &[None; N], &[None; N], now, 2000), Pick::Run(N - 1));
    }

    #[test]
    fn a_job_waits_for_both_back_offs() {
        let now = Instant::now();
        let later = [at(now, 100); N];
        let failed = [at(now, 500); N];
        assert_eq!(
            next_job(&[900; N], &later, &failed, now, 1000),
            Pick::SleepUntil(now + Duration::from_millis(500))
        );
    }
}
