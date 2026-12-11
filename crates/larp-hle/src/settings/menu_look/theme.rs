// Copyright (C) 2026 larpcity and the larpcity/larp contributors.
// Derived from larpcity/larp `settings/look.rs` (GPL-3.0-or-later).
// Copyright (C) 2026 SophieTheDoe — menu_look module, theming, credit line.

//! The look's colours, as a theme the fork can switch.
//!
//! [`theme`] is the active one (default: `larpcity`, the reference look).
//! Switching is built in: [`crate::view::ensure_look_rows`] shows a
//! "Theme" row whenever [`THEMES`] holds more than one entry, and
//! [`crate::view::row_activated`] consumes its changes; `style`'s ini
//! persists the choice (`menu_theme`). To ship a single theme, trim
//! [`THEMES`] to one literal — the row disappears on its own (the
//! "Background transparency" row stays). Adding a theme is a [`Theme`]
//! literal in [`THEMES`] (and its name in [`theme_names`]' order — they
//! are the same list). [`row_activated`] is the theme-only half of the
//! hook; prefer [`crate::view::row_activated`], which also covers the
//! background-transparency row.

use std::sync::atomic::{AtomicU8, Ordering};

/// An RGB colour.
pub type Rgb = (u8, u8, u8);

/// Every colour the painter uses. Fields are named for what they draw.
#[derive(Clone, Debug)]
pub struct Theme {
    /// The theme's key in the ini and its name in the picker.
    pub name: &'static str,
    /// The full-screen gradient's corners: top-left, top-right,
    /// bottom-left, bottom-right.
    pub background: [Rgb; 4],
    /// The accent: the help rule, the pending dot, notes' warning,
    /// the foot note, the on switch's track, the reset overlay's line,
    /// the option cursor's bar.
    pub accent: Rgb,
    /// The picked row's gradient, left to right.
    pub selection: [Rgb; 2],
    /// Text and marks drawn on the selection/accent: picked row's
    /// letters, the active tab's letters, the key boxes' letters.
    pub on_selection: Rgb,
    /// Ordinary text and marks: titles, rows, help, buttons, the
    /// separators and boxes drawn translucent.
    pub text: Rgb,
    /// Dimmed rows and the quieter parts of the counter.
    pub text_dim: Rgb,
    /// The choice arrows ("<" ">") of rows that are not picked or dim.
    pub arrow: Rgb,
    /// The list's scroll bar — the thin bar at the right while rows are
    /// out of view (drawn translucent).
    pub scrollbar: Rgb,
    /// The tab strip's idle blocks (drawn translucent).
    pub tab: Rgb,
    /// The idle tabs' letters.
    pub tab_text: Rgb,
    /// The shown tab's block.
    pub tab_active: Rgb,
    /// The shown tab's letters (usually [`Self::on_selection`]).
    pub tab_active_text: Rgb,
    /// The switch's track when off, unpicked and picked.
    pub switch_off: Rgb,
    pub switch_off_picked: Rgb,
    /// The switch's knob.
    pub knob: Rgb,
    /// The "reset the tab?" overlay's ground (its line fades accent → it).
    pub reset_background: Rgb,
}

/// The shipped themes: one, `classic` — vodka's own Ember palette
/// (volcanic charcoal & orange), so the painted look matches the fork's
/// classic menu colors. Add literals here to offer more (the Theme row
/// appears on its own when there is more than one).
pub const THEMES: &[Theme] = &[Theme {
    name: "classic",
    background: [
        (0x0C, 0x0B, 0x0A),
        (0x14, 0x12, 0x10),
        (0x0C, 0x0B, 0x0A),
        (0x16, 0x13, 0x11),
    ],
    accent: (0xF9, 0x73, 0x16),
    // Classic's selected band: surface blended 20% toward accent.
    selection: [(0x4E, 0x2F, 0x1A), (0x42, 0x27, 0x15)],
    on_selection: (0xF5, 0xF2, 0xEE),
    text: (0xEC, 0xE8, 0xE3),
    text_dim: (0xA8, 0x9F, 0x96),
    arrow: (0xF9, 0x73, 0x16),
    scrollbar: (0xA8, 0x9F, 0x96),
    tab: (0x1C, 0x19, 0x17),
    tab_text: (0xA8, 0x9F, 0x96),
    tab_active: (0xF9, 0x73, 0x16),
    tab_active_text: (0x1C, 0x19, 0x17),
    switch_off: (0x26, 0x22, 0x1F),
    switch_off_picked: (0x43, 0x3B, 0x35),
    knob: (0xF5, 0xF2, 0xEE),
    reset_background: (0x0C, 0x0B, 0x0A),
}];

/// The active theme's index (`u8::MAX` until read/changed).
static CURRENT: AtomicU8 = AtomicU8::new(u8::MAX);

/// The active theme (index 0 until [`set_theme`] or `style::load` picks one).
pub fn theme() -> &'static Theme {
    let i = CURRENT.load(Ordering::Relaxed);
    &THEMES[usize::from(if i == u8::MAX { 0 } else { i }).min(THEMES.len() - 1)]
}

/// The active theme's name (for a "Theme" row's value).
pub fn theme_name() -> &'static str {
    theme().name
}

/// Every theme's name, in picker order.
pub fn theme_names() -> Vec<String> {
    THEMES.iter().map(|t| t.name.to_owned()).collect()
}

/// Selects the theme by name (case-insensitive); false if no theme has it.
pub fn set_theme(name: &str) -> bool {
    if let Some(i) = THEMES
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(name.trim()))
    {
        CURRENT.store(i as u8, Ordering::Relaxed);
        true
    } else {
        false
    }
}

/// Steps to the next theme (wraps); its name.
pub fn cycle_theme() -> &'static str {
    let i = CURRENT.load(Ordering::Relaxed);
    let i = if i == u8::MAX { 0 } else { usize::from(i) };
    let next = (i + 1) % THEMES.len();
    CURRENT.store(next as u8, Ordering::Relaxed);
    THEMES[next].name
}

/// The active theme's place in [`theme_names`]' order — a picker row's `at`.
pub fn theme_index() -> usize {
    THEMES
        .iter()
        .position(|t| std::ptr::eq(t, theme()))
        .unwrap_or(0)
}

/// The built-in theme row's activation hook: call it from the fork's
/// "row value changed" path *before* the fork's own dispatch. When `label`
/// is [`super::view::THEME_ROW_LABEL`] (the row
/// [`super::view::ensure_look_rows`] inserts) it steps to the next theme
/// and returns the new name; any other label returns `None` and the fork
/// handles the row itself. Persist with `style::save` like any other change.
pub fn row_activated(label: &str) -> Option<&'static str> {
    (label == super::view::THEME_ROW_LABEL).then(cycle_theme)
}
