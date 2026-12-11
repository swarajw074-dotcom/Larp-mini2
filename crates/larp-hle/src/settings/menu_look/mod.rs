//! menu_look — the Larpcity/larp F10 settings menu's painted look, as a
//! fork-agnostic module that lives entirely in its own files.
//!
//! Drop this directory into a fork's `larp-hle` crate (e.g.
//! `crates/larp-hle/src/settings/menu_look/`) and add ONE line —
//! `mod menu_look;` — where its settings module declares its parts. The
//! fork's own F10 menu stays exactly as it is; this module only takes
//! over drawing while the fork's style choice says so.
//!
//! ```text
//! crates/larp-hle/src/settings/menu_look/
//!     mod.rs     — this file: the API the fork calls
//!     view.rs    — what the picture shows (View/Line/Control/Words)
//!                 + the Tab/Section/Row spec and `view::build`
//!     theme.rs   — colours: background, accent, tabs, arrows, switches
//!     style.rs   — which look is active + the persisted ini choices
//!     paint.rs   — the GDI painter (View -> RGBA pixels)
//!     layout.rs  — larpcity's tab/section layout, to copy for your settings
//! ```
//!
//! ## Wiring (three small edits in the fork)
//!
//! 1. `mod menu_look;` beside the fork's settings module.
//! 2. One row in the fork's EXISTING menu — "Menu style" cycling
//!    `[<fork name>, "Larpcity"]` — whose apply calls
//!    [`set_active`]. The look's own options are built in: call
//!    [`view::ensure_look_rows`] on the tab spec each frame (it pins the
//!    Display tab's Menu section to the bottom with a "Background
//!    transparency" row — always — and a "Theme" row when the fork ships
//!    more than one theme) and check row labels with
//!    [`view::row_activated`] in the value-changed path. At startup call
//!    [`load`] on a small ini the fork picks; call [`save`] on change or
//!    exit.
//! 3. In the fork's menu show path:
//!    `if menu_look::show_if_active(&view) { return; }` then the fork's
//!    classic panel — [`show`] returns false when painting is
//!    unavailable, so the classic look is always the fallback.
//!
//! The fork fills a [`View`] (directly, or with [`view::build`] from its
//! own tab/section/row state) — reordering tabs, renaming sections,
//! adding rows, dropping rows are all just data. Where settings go:
//! [`layout`] carries larpcity's own arrangement as the reference.
//!
//! Requires the overlay's painted-picture path (`Painter`,
//! `Content::Painted`, `overlay::show_painted`, the alpha `blend` pass)
//! — see `overlay-painted.patch` in this package and README.md.
//!
//! `View` fields the fork supplies: `chinese`, `title`, `tabs`, `tab`,
//! `lines`, `picked`, `help_title`/`help_text`, `options`, `choosing`,
//! `notes`, `foot_note`, `pad`, `ask_reset`, `see`, `text`, `words`,
//! `credit` (the author's line at the top right — `DEFAULT_CREDIT` unless the
//! fork replaces or clears it).

pub mod layout;
pub mod paint;
pub mod style;
pub mod theme;
pub mod view;

pub use style::{active, load, save, set_active, toggle};
pub use theme::{
    cycle_theme, set_theme, theme, theme_index, theme_name, theme_names, Theme, THEMES,
};
pub use view::{
    build, ensure_look_rows, row_activated, Control, Line, Row, Section, Tab, View, Words,
    BACKGROUND_ROW_LABEL, BACKGROUND_VALUES, DEFAULT_CREDIT, THEME_ROW_LABEL,
};

use std::sync::Arc;

/// Shows `view` in the painted look from the next present on.
/// False if it cannot be painted (the caller can show its classic panel).
pub fn show(view: &View) -> bool {
    if paint::paint(view, 320, 180).is_none() {
        return false;
    }
    let v = view.clone();
    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint::paint(&v, w, h)));
    true
}

/// The one-call show path: paints `view` only while [`active`] says the
/// painted look is chosen. True when it took over; false means show the
/// fork's own panel.
///
/// Call it every frame while the menu is open (the `View` is a snapshot —
/// each call refreshes the picture). Both looks share the overlay's
/// middle slot, so a style switch swaps them on the next call; they can
/// never draw on top of each other.
pub fn show_if_active(view: &View) -> bool {
    active() && show(view)
}
