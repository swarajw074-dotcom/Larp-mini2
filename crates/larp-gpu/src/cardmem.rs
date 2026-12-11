//! The card's memory as one budget for the whole layer: what the system
//! allows, what the layer aims to stay under, and what each pool may be
//! asked to give up for it.
//!
//! The system accounts a budget of the card's own memory to the process and
//! does not refuse what goes past it: it moves the excess to the PC's
//! memory, the card then reads it from there, and frames take seconds until
//! the device is removed (two release runs on a card with a budget of
//! 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal). Nothing
//! of the title's sizes itself by the host's card (its budgets are constants
//! by console), so the bound is the layer's to keep. `crate::hostmem` is
//! the account of what each pool holds; this module is what is done with it.
//!
//! **The figures.** The system's budget and use ([`figures`]) are asked once
//! a frame and held: every reader in a frame goes by the same figures, and
//! a copy made on a title thread costs no call into the system. The launch
//! may name a lower budget (`larp run --card-budget`, [`ask`]): for a
//! card other programs share, and for a run on a large card that is to
//! behave as a small one.
//!
//! **The target** is the budget less a margin ([`Figures::target`]): the
//! system's budget moves by hundreds of MB while a title runs, and what no
//! pool names (the runtime's and the driver's own) grows with it. The layer
//! aims to keep the use at or under the target.
//!
//! **The classes.** A pool is of one class ([`Class`]), which says what is
//! done with it when the use nears the target, in this order:
//! - a cache is dropped (the kept mip textures, `crate::mips` `Store::trim`;
//!   free space of the layer's heaps);
//! - what can be placed in the PC's memory instead is placed there
//!   ([`may_place`], asked when a copy is made);
//! - the title's own demand is left to the title, which bounds it by its
//!   stream budget: that budget stepped down while the world ran had the
//!   title retry refused loads tens of thousands of times a frame and shed
//!   slowly, so nothing here moves it; the player can ask for coarser
//!   streamed textures (the texture detail, [`ask_texture_drop`]), which the
//!   title then streams by its own level choice;
//! - the rest is required and is never refused.
//!
//! What was given up is counted in every build and said with the account's
//! line ([`line`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::hostmem::Pool;

pub(crate) mod placeline;

/// What may be done with a pool's memory when the use nears the target
/// (module comment), in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Class {
    /// Held to save work, made again from what the title or the layer still
    /// has: dropped first.
    Cache = 0,
    /// On the card for speed, with a variant in the PC's memory.
    Placeable,
    /// What the title streams, bounded by its own stream budget.
    TitleDemand,
    /// What the title's frame cannot do without.
    Required,
}

/// Every class, in [`Class`]'s order, with its name in the line.
pub(crate) const CLASSES: [(Class, &str); 4] = [
    (Class::Cache, "cache"),
    (Class::Placeable, "placeable"),
    (Class::TitleDemand, "the title's streaming"),
    (Class::Required, "required"),
];

/// The class of `pool`'s memory on the card. The streamed textures are two
/// classes in one pool: the kept ones are a cache, counted apart by the
/// caller (`crate::mips::kept_bytes`).
pub(crate) fn class(pool: Pool) -> Class {
    match pool {
        Pool::Streamed | Pool::Geometry => Class::TitleDemand,
        Pool::Copies | Pool::Bind => Class::Placeable,
        Pool::Textures
        | Pool::FedHeap
        | Pool::RayTracing
        | Pool::FrameGen
        | Pool::Sharpen
        | Pool::RayReconstruction
        | Pool::Upload
        | Pool::ReadBack
        | Pool::Diagnostics
        | Pool::AliasPool => Class::Required,
    }
}

/// The budget the launch asked for, in bytes; 0: the system's.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The launch names a budget of the card's memory (`larp run
/// --card-budget`), in bytes: it takes the place of the system's where it
/// is lower. Call before the title runs.
pub fn ask(budget: Option<u64>) {
    ASKED.store(budget.unwrap_or(0), Relaxed);
    if let Some(b) = budget {
        tracing::info!("card memory: budget {} MB (--card-budget); the lower of it and the system's holds", b >> 20);
    }
}

/// The card's memory as the layer goes by it, in bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Figures {
    /// The budget: the system's, or the launch's where that is lower.
    pub(crate) budget: u64,
    /// The system's own budget.
    pub(crate) system: u64,
    /// The card's own memory in use, by the system's count.
    pub(crate) used: u64,
}

impl Figures {
    /// What the layer aims to stay under: the budget less a sixteenth of
    /// it, at least [`MARGIN_LEAST`].
    pub(crate) fn target(&self) -> u64 {
        self.budget.saturating_sub((self.budget / 16).max(MARGIN_LEAST))
    }

    /// The free space the streamed textures' heaps are held at while the
    /// use is near the target (`crate::mips` `Store::trim`): what the
    /// textures of the next frames take with no heap made. A sixteenth of
    /// the budget, between [`RESERVE_LEAST`] and [`RESERVE_MOST`].
    pub(crate) fn reserve(&self) -> u64 {
        (self.budget / 16).clamp(RESERVE_LEAST, RESERVE_MOST)
    }
}

/// The least margin between the budget and the target.
const MARGIN_LEAST: u64 = 256 << 20;
/// The bounds of [`Figures::reserve`].
const RESERVE_LEAST: u64 = 256 << 20;
const RESERVE_MOST: u64 = 1 << 30;

/// How long figures are held when no frame begins (a load).
const HELD: Duration = Duration::from_millis(50);

/// The last look at the system: the frame and the time of it, what it
/// gave, and the bytes of the streamed textures' heaps then.
struct Look {
    frame: u64,
    at: Option<Instant>,
    figures: Option<Figures>,
    heaps: u64,
    placed: u64,
}

static LOOK: Mutex<Look> = Mutex::new(Look { frame: 0, at: None, figures: None, heaps: 0, placed: 0 });

/// The figures of this frame and the streamed textures' heaps' bytes at the
/// look that gave them; the system is asked at the first call of a frame
/// (and after [`HELD`] where none begins). `None`: the system reports none.
fn look() -> (Option<Figures>, u64) {
    let mut l = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut l);
    (l.figures, l.heaps)
}

fn refresh_look(l: &mut Look) {
    let frame = crate::frame::current();
    if l.at.is_some_and(|at| l.frame == frame && at.elapsed() < HELD) {
        return;
    }
    let asked = ASKED.load(Relaxed);
    l.figures = crate::host::host().and_then(|h| h.video_memory()).map(|[system, used, ..]| Figures {
        budget: if asked == 0 { system } else { system.min(asked) },
        system,
        used,
    });
    l.heaps = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps);
    l.placed = 0;
    (l.frame, l.at) = (frame, Some(Instant::now()));
    add(LOOKS, 1);
    if l.figures.is_some_and(|f| f.used > f.target()) {
        add(LOOKS_OVER, 1);
    }
}

/// The card's memory as the layer goes by it this frame; `None`: the
/// system reports no figures.
pub(crate) fn figures() -> Option<Figures> {
    look().0
}

/// The texture detail the player asked for (`larp_game` `settings.rs`
/// `Target::TextureDetail`): how many levels below the title's choice every
/// streamed texture is asked for, 0 to 2. The title's own band choice is
/// replaced whole by one that takes this many bands off its answer
/// (`apps/larp` `hooks.rs` `stream_band`); the title then drops the
/// levels through its own jobs and sets its own views. Textures loaded
/// whole with their resource have no bands and keep every level.
static TEXTURE_DROP: AtomicU64 = AtomicU64::new(0);

/// Whether the title's band choice is the layer's (`stream_band` placed).
static TEXTURE_DROP_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The player's texture detail: `levels` below the title's choice.
pub fn ask_texture_drop(levels: u32) {
    let levels = levels.min(MOST_TEXTURE_DROP);
    if TEXTURE_DROP.swap(u64::from(levels), Relaxed) != u64::from(levels) {
        tracing::info!("card memory: streamed textures {levels} levels below the title's choice");
    }
}

/// The most levels [`ask_texture_drop`] takes: the bands are four, and the
/// coarsest stays.
const MOST_TEXTURE_DROP: u32 = 2;

/// The levels below the title's choice; read at every band the title
/// chooses.
pub fn texture_drop() -> u32 {
    TEXTURE_DROP.load(Relaxed) as u32
}

/// The title's band choice is the layer's: [`ask_texture_drop`] reaches it.
pub fn texture_drop_placed() {
    TEXTURE_DROP_PLACED.store(true, Relaxed);
}

/// The texture detail's line for the menu: empty when it takes effect.
pub fn texture_drop_status() -> String {
    if TEXTURE_DROP_PLACED.load(Relaxed) {
        String::new()
    } else {
        "not in effect: the title's band choice is not the layer's on this build".to_owned()
    }
}

/// Whether the streamed textures' heaps may grow by `bytes`: the use, with
/// what those heaps grew by since the frame's look, stays at or under the
/// target. With no figures, they may.
pub(crate) fn may_grow(bytes: u64) -> bool {
    let (Some(f), at_look) = look() else { return true };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    f.used + grown + bytes <= f.target()
}

/// Whether a copy of title memory of `bytes` may be made in the card's
/// memory instead of the PC's (`crate::shadow`): with it the use stays
/// under four fifths of the budget ([`placement_cap`]). Copies are made as
/// the world loads, before its textures and targets are on the card: the
/// fifth is theirs.
/// With no figures, it may. What was allowed since the frame's look is
/// counted with the use: a load makes many copies between two looks.
pub(crate) fn may_place(bytes: u64) -> bool {
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    let Some(f) = look.figures else { return true };
    if bytes > placement_room_since(f, look.placed, upscaler_on()) {
        return false;
    }
    look.placed += bytes;
    true
}

fn placement_room_since(f: Figures, placed: u64, upscaler: bool) -> u64 {
    placement_cap(f.budget, upscaler).saturating_sub(f.used.saturating_add(placed))
}

/// What the copies leave on a card under [`SHARE_UNDER`] for Ray
/// Reconstruction or frame generation, past the fifth: their own targets
/// and input copies, and what NGX and Streamline make for themselves, which
/// no pool names. An estimate, not a measurement: at a 1440p render the
/// guides are about 100 MB and frame generation's input copies 30 to 45 MB
/// a frame held, and the runtimes' own share is not reported.
const UPSCALER_ROOM: u64 = 512 << 20;

/// The use the copies placed on the card may bring the card's to: four
/// fifths of the budget, less [`UPSCALER_ROOM`] on a card under
/// [`SHARE_UNDER`] with Ray Reconstruction or frame generation on. A copy
/// past it is placed in the PC's memory, which costs reads over the bus;
/// past the budget the system pages and the device is removed.
fn placement_cap(budget: u64, upscaler: bool) -> u64 {
    let cap = budget / 10 * 8;
    if upscaler && budget < SHARE_UNDER { cap.saturating_sub(UPSCALER_ROOM) } else { cap }
}

/// Whether Ray Reconstruction or frame generation is on, so takes card
/// memory of its own ([`placement_cap`]).
fn upscaler_on() -> bool {
    crate::rr::ready() || crate::dlssfg::generated_each() > 0
}

fn placement_room() -> u64 {
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    look.figures.map_or(0, |f| placement_room_since(f, look.placed, upscaler_on()))
}

/// Whether the host copies of the title's alias pool share memory as the
/// title's resources share pages (`crate::poolheap`): on a card whose
/// budget is under [`SHARE_UNDER`]. Sharing saves memory and nothing else,
/// so a card with room keeps a host copy of its own for each resource.
/// `LARP_ALIAS_SHARE=1` or `0` says it for the run, whatever the card.
pub(crate) fn share_pool() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("LARP_ALIAS_SHARE").as_deref() {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    // By the first figures there are, and then for the run: the budget
    // moves while the title runs, and a pool laid out is not taken apart.
    static BY_BUDGET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_BUDGET.get() {
        Some(&share) => share,
        None => figures().is_some_and(|f| *BY_BUDGET.get_or_init(|| f.budget < SHARE_UNDER)),
    })
}

/// Whether the card's budget is under [`SHARE_UNDER`] (e.g. 8 GB GPUs),
/// independent of `LARP_ALIAS_SHARE`: used to pick smaller streamed-texture
/// pool blocks to curb heap slack and WDDM paging near the VRAM budget.
pub(crate) fn tight_budget() -> bool {
    static TIGHT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match TIGHT.get() {
        Some(&tight) => tight,
        None => figures().is_some_and(|f| *TIGHT.get_or_init(|| f.budget < SHARE_UNDER)),
    }
}

/// Whether the card's own memory is a 4 GB card's, so the layer gives it
/// the profile [`LOW_VRAM_PLAN`] holds: 4 GB fills within the first minute
/// of play at the title's sizes (its budgets are constants by console), and
/// past that the driver moves the excess to the PC's memory and the frame
/// rate falls to single digits.
pub(crate) fn low_vram() -> bool {
    static LOW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if let Some(&low) = LOW.get() {
        return low;
    }
    // `LARP_LOW_VRAM=1`/`0` says it before any figures are in (the launcher
    // sets it from the adapter's size so the first frame goes by it).
    let asked = match std::env::var("LARP_LOW_VRAM").ok().as_deref().map(str::trim) {
        Some("0" | "off" | "false" | "no") => Some(false),
        Some("1" | "on" | "true" | "yes") => Some(true),
        _ => None,
    };
    if let Some(low) = asked {
        return *LOW.get_or_init(|| low);
    }
    // The budget only the system reports; the card's size DXGI gives with no
    // device of ours (the settings are read before the device is made).
    let budget = figures().map(|f| f.budget);
    let mut physical = match crate::host::host() {
        Some(h) => h.adapter_memory(),
        None => 0,
    };
    if physical == 0 {
        physical = adapter_memory();
    }
    let low = low_vram_at(physical, budget);
    if budget.is_some() || physical > 0 {
        return *LOW.get_or_init(|| low);
    }
    // Neither the system's figures nor a card: ask again next time.
    low
}

/// The card's own memory in bytes, from DXGI alone: the adapter
/// `EnumAdapterByGpuPreference` puts first among the hardware ones, as the
/// title is to run on it. 0 where DXGI cannot be asked.
fn adapter_memory() -> u64 {
    #[cfg(windows)]
    // SAFETY: plain DXGI enumeration; the descriptor is filled by DXGI.
    unsafe {
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory4, IDXGIFactory6,
        };
        let Ok(factory) = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)) else {
            return 0;
        };
        let preferred = factory.cast::<IDXGIFactory6>().ok();
        (0..)
            .map_while(|index| {
                preferred
                    .as_ref()
                    .map_or_else(
                        || factory.EnumAdapters1(index),
                        |factory| {
                            factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                                index,
                                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                            )
                        },
                    )
                    .ok()
            })
            .filter_map(|adapter| adapter.GetDesc1().ok())
            .find(|desc| {
                desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                    && desc.DedicatedVideoMemory > 0
            })
            .map_or(0, |desc| desc.DedicatedVideoMemory as u64)
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Whether a card whose own memory is `physical` bytes, with a process
/// budget of `budget` bytes (none yet: not asked), is low: its own size is
/// a 4 GB card's (under [`LOW_VRAM_UNDER`]), or, where that size was not
/// read, the system gave it a budget under it.
fn low_vram_at(physical: u64, budget: Option<u64>) -> bool {
    if physical > 0 {
        // A budget as well only enters it for a card in the range that has
        // one: the budget moves by hundreds of MB while the title runs.
        if physical >= LOW_VRAM_UNDER {
            return false;
        }
        return budget.is_none_or(|b| b < SHARE_UNDER);
    }
    budget.is_some_and(|b| b < LOW_VRAM_UNDER)
}

/// The card's own memory under which the low-VRAM profile holds: 4 GB cards
/// (RTX 2050, 3050 4 GB, GTX 1650, MX 550), with a little room above 4 GiB
/// for the drivers that report less than the card's physical size as
/// `DedicatedVideoMemory` (3.9 GB for a 4 GB card). A 6 GB card stays well
/// clear of it.
const LOW_VRAM_UNDER: u64 = 5 << 30;

/// The budget under which the alias pool's host copies share memory
/// ([`share_pool`]): as a Series S, with a host copy each, the layer held
/// 9.4 to 9.7 GB on the card. (The system's budget is under the card's
/// size: a card of 10 GB has about 9.)
const SHARE_UNDER: u64 = 10 << 30;

/// One of the title's settings in a card's profile: its `settings.ini` key
/// and the value written, in the form [`larp_game::settings`] gives that
/// option (a level's own word where it takes one, the number where it
/// does not).
pub type PlanSetting = (&'static str, &'static str);

/// A 4 GB card's profile (`larp_hle::settings` applies it; the launcher
/// recommends it): the fields below and the title's settings a player would
/// otherwise have to find one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowVramPlan {
    /// The title's console profile to run as (always the lighter one).
    pub console: &'static str,
    /// Levels below the title's choice every streamed texture is asked for
    /// (`ask_texture_drop`).
    pub texture_drop: u32,
    /// The upscaler mode (`upscaler_mode`): the render size the picture is
    /// drawn at before it is upscaled.
    pub upscaler_mode: &'static str,
    /// The title's own settings beside those two, in `settings.ini`'s order.
    pub settings: &'static [PlanSetting],
}

/// The low-VRAM profile: half-resolution drawing (DLSS/FSR performance mode
/// at 1080p is 960x540), the coarsest streamed textures the title offers,
/// and the title's own quality levels and effects cut where a frame's work
/// does not shrink with the picture.
///
/// The last part is the one that matters on a laptop: a card's pixels cut by
/// two thirds (performance to ultra performance) was measured to buy about a
/// third of the frame time back, because the work left standing is per frame
/// and per light, not per pixel. Each setting here is one of the title's
/// options the layer already reads and applies while the title runs
/// (`larp_game::settings`), chosen to take the load off the CPU-side
/// preparation as much as the card: shadows, reflections, the screen-space
/// passes, the streamer, and the things drawn by distance.
pub const LOW_VRAM_PLAN: LowVramPlan = LowVramPlan {
    console: "series-s",
    texture_drop: 2,
    upscaler_mode: "performance",
    settings: &[
        ("texture_detail", "2 levels down"),
        ("draw_scale", "70%"),
        ("crowd_density", "50%"),
        ("traffic_density", "50%"),
        // The sun's shadow map and every local light's: filled at start, and
        // a pass over the whole view a frame.
        ("directional_shadow_quality", "low"),
        ("local_shadow_quality", "low"),
        ("shadow_soft_shadows", "low"),
        ("shadow_grass_shadows", "low"),
        ("world_height_shadow_quality", "2"),
        // A map and a pass for every reflector.
        ("reflection_quality", "low"),
        ("water_quality", "low"),
        ("water_simulation_quality", "low"),
        ("water_surface_wave_sim_quality", "low"),
        // Screen-space reflection and occlusion: samples a pixel, every pixel
        // of the view.
        ("directional_screen_space_shadow_quality", "1"),
        ("ssro_sample_count", "2"),
        // The volume of fog and light shafts: lit rays, every frame.
        ("volumetrics_quality", "low"),
        ("volumetrics_lighting_quality", "low"),
        ("global_illumination_quality", "low"),
        ("lighting_quality", "low"),
        // Dispatches and passes that cost what they cost at any picture size.
        ("particle_quality", "low"),
        ("decal_quality", "low"),
        ("tree_quality", "low"),
        ("imposter_quality", "low"),
        ("tessellation", "low"),
        ("pom_quality", "low"),
        ("fur_display_quality", "low"),
        ("hair_simulation_quality", "low"),
        ("subsurface_scatter_quality", "low"),
        ("deepsurface_quality", "low"),
        ("alpha_transmission", "low"),
        ("map_msaa", "off"),
        ("timecycle_quality", "low"),
        // What is drawn and streamed by distance: a step closer, which is
        // what a slower frame can fill. The streamer's upgrades a frame
        // (`max_tex_upgrades_per_frame`) are left alone: cutting them is what
        // makes textures arrive late and stay coarse, which is the other
        // thing a small card is blamed for.
        ("lod_scale", "0.5"),
        ("grass_lod", "0.5"),
        ("tex_lod_scale_global", "0.75"),
        // Full-screen passes a frame: leaving one out costs the effect only.
        ("depth_of_field", "off"),
        ("vignette", "off"),
    ],
};

// What was given up and what went past the target, since the last line.
const LOOKS: usize = 0;
const LOOKS_OVER: usize = 1;
/// Kept textures dropped for the target, and their bytes.
pub(crate) const KEPT_DROPPED: usize = 2;
pub(crate) const KEPT_DROPPED_BYTES: usize = 3;
/// Textures placed in a heap made past the target (no room in the heaps
/// there were), and textures larger than a heap, given one of their own.
pub(crate) const PAST_TARGET: usize = 4;
pub(crate) const OWN_HEAP: usize = 5;
/// Streamed textures placed; those of them placed on 4 KiB, and the bytes
/// that took less than the default alignment would have
/// (`crate::texheap`).
pub(crate) const PLACED: usize = 6;
pub(crate) const PLACED_SMALL: usize = 7;
pub(crate) const PLACED_SMALL_SAVED: usize = 8;
const COUNTS: usize = 9;

static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

/// Counts `n` of `what` (one of the constants above).
pub(crate) fn add(what: usize, n: u64) {
    COUNT[what].fetch_add(n, Relaxed);
}

/// The budget's part of the account's line (`crate::hostmem` `line`), with
/// `kept` bytes of kept textures and the account `a`; the counts are since
/// the last call.
pub(crate) fn line(a: &crate::hostmem::Account, kept: u64) -> String {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed));
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else {
        return "; the card's budget: the system reports no figures, so nothing is bounded".to_owned();
    };
    let mut by = [0u64; CLASSES.len()];
    for (pool, bytes) in a.largest(crate::hostmem::Place::Card) {
        by[class(pool) as usize] += bytes;
    }
    // The kept textures are the streamed pool's cache; the heaps' free
    // space is nobody's.
    let kept = kept.min(by[Class::TitleDemand as usize]);
    by[Class::TitleDemand as usize] -= kept;
    by[Class::Cache as usize] += kept + a.free[crate::hostmem::Place::Card as usize];
    let named: u64 = by.iter().sum();
    by[Class::Required as usize] += f.used.saturating_sub(named);
    let classes = CLASSES.iter().map(|&(class, name)| format!("{name} {}", mb(by[class as usize]))).collect::<Vec<_>>().join(", ");
    let heaps = crate::texheap::blocks().map_or(String::new(), |[blocks, pooled, all]| {
        format!(
            "; the streamed textures' heaps: {blocks} blocks ({} MB pooled), {} MB in heaps of one texture",
            mb(pooled),
            mb(all.saturating_sub(pooled))
        )
    });
    format!(
        "; the card's budget: target {} of a budget of {}{}, the use {} it by {}; by class: {classes} (what no pool names \
         is with the required){heaps}; since the last line: {} of {} looks over the target, {} kept textures dropped for \
         it ({} MB), {} textures placed in a heap made past it, {} given a heap of their own; of {} streamed textures \
         placed {} on 4 KiB, {} MB less than at 64 KiB",
        mb(f.target()),
        mb(f.budget),
        if f.budget < f.system { " (--card-budget)" } else { "" },
        if f.used > f.target() { "over" } else { "under" },
        mb(f.used.abs_diff(f.target())),
        c[LOOKS_OVER],
        c[LOOKS],
        c[KEPT_DROPPED],
        mb(c[KEPT_DROPPED_BYTES]),
        c[PAST_TARGET],
        c[OWN_HEAP],
        c[PLACED],
        c[PLACED_SMALL],
        mb(c[PLACED_SMALL_SAVED]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    /// A Series S-like budget: what the system gives an 8 GB card.
    const EIGHT_GB_BUDGET: u64 = 71 * GIB / 10;

    #[test]
    fn an_eight_gb_card_keeps_room_for_the_upscaler_and_frame_generation() {
        let plain = placement_cap(EIGHT_GB_BUDGET, false);
        let upscaled = placement_cap(EIGHT_GB_BUDGET, true);
        assert_eq!(plain, EIGHT_GB_BUDGET / 10 * 8, "with neither on, as before");
        assert_eq!(plain - upscaled, UPSCALER_ROOM);
        let f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 4 * GIB };
        assert_eq!(placement_room_since(f, 0, true), upscaled - 4 * GIB);
        assert_eq!(placement_room_since(f, 0, false), plain - 4 * GIB);
        // A placement that fits under four fifths but eats the upscaler's room is refused.
        let f = Figures { used: upscaled, ..f };
        assert_eq!(placement_room_since(f, 0, true), 0);
        assert!(placement_room_since(f, 0, false) >= UPSCALER_ROOM);
    }

    #[test]
    fn cards_with_room_place_as_before_with_the_upscaler_on() {
        for budget in [SHARE_UNDER, 15 * GIB, 16 * GIB, 22 * GIB, 24 * GIB] {
            assert_eq!(placement_cap(budget, true), budget / 10 * 8, "budget {} MB", budget >> 20);
            assert_eq!(placement_cap(budget, false), budget / 10 * 8);
        }
    }

    #[test]
    fn the_target_is_unchanged_by_the_upscaler_room() {
        let f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 0 };
        assert_eq!(f.target(), EIGHT_GB_BUDGET - EIGHT_GB_BUDGET / 16);
    }

    #[test]
    fn four_gigabyte_cards_are_low() {
        const GIB: u64 = 1 << 30;
        // An RTX 2050 4 GB as DXGI describes it: a little under 4 GiB.
        let physical = 4 * GIB - (128 << 20);
        assert!(low_vram_at(physical, Some(3 * GIB)));
        // The same card sharing its memory with a browser.
        assert!(low_vram_at(physical, Some(2 * GIB)));
        // Read before the device is made, with no budget asked yet.
        assert!(low_vram_at(physical, None));
        // A 6 GB card is not, nor is anything with a larger budget.
        assert!(!low_vram_at(6 * GIB, Some(5 * GIB)));
        assert!(!low_vram_at(8 * GIB, Some(7 * GIB)));
        assert!(!low_vram_at(6 * GIB, None));
        // A card whose size did not come through is read by its budget.
        assert!(low_vram_at(0, Some(3 * GIB)));
        assert!(!low_vram_at(0, Some(6 * GIB)));
        assert!(!low_vram_at(0, None));
        // The plan asks for the lighter console and the coarsest textures.
        assert_eq!(LOW_VRAM_PLAN.console, "series-s");
        assert_eq!(LOW_VRAM_PLAN.texture_drop, MOST_TEXTURE_DROP);
    }
}

#[cfg(test)]
mod low_vram {
    //! The layer's own settings read before the device is made
    //! (`larp_hle::settings::load`), so the card's size comes from DXGI
    //! alone there and the answer is kept once the system has figures.

    #[test]
    fn a_card_is_read_without_a_device_of_ours() {
        let memory = super::adapter_memory();
        // The machine the tests run on may have no card; either way this must
        // not make a D3D12 device of ours (`super::host::host()` does, and
        // `host` makes a second one after the process's).
        assert!(memory < (1 << 40));
    }
}
