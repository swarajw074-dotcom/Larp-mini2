// Copyright (C) 2026 larpcity and the larpcity/larp contributors.
// Derived from larpcity/larp `settings/look.rs` (GPL-3.0-or-later).
// Copyright (C) 2026 SophieTheDoe — menu_look module, theming, credit line.

//! What the picture shows — a snapshot, so the painter (at the present)
//! needs nothing of the menu's state.
//!
//! Forks fill a [`View`] from their own menu state however they like;
//! [`Tab`]/[`Section`]/[`Row`] + [`view`] are a convenience for the common
//! shape (tabs of titled sections of rows) — see `layout.rs` for where
//! settings sensibly go.

/// A row of a tab: a section heading or one setting.
#[derive(Clone, Debug)]
pub enum Line {
    Heading(String),
    Row {
        label: String,
        /// The value shown at the row's right.
        value: String,
        /// Every value the row can take, in order — the "n / m" count and
        /// the value list under the help read it.
        values: Vec<String>,
        control: Control,
        /// Drawn dimmed (unavailable / fixed by the environment).
        dim: bool,
        /// A dot in the theme's accent marks it: the change waits for a restart.
        pending: bool,
    },
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
}

/// The look's own words, all supplied by the fork (localized or not).
#[derive(Clone, Debug)]
pub struct Words {
    /// The heading over the `options` list (e.g. "OPTIONS").
    pub options: String,
    /// The five foot buttons, right to left: `(word, key)`.
    /// Keys: 'Y' reset all, 'X' reset, 'T' switch tab, 'A' select, 'B' back.
    pub buttons: [(String, char); 5],
    /// The reset-confirmation overlay's words.
    pub reset_title: String,
    pub reset_text: String,
    pub yes: String,
    pub no: String,
    /// The switch control's on/off words.
    pub on: String,
    pub off: String,
}

/// What the picture shows — a snapshot, so the painter (at the present)
/// needs nothing of the menu's state. See `menu_look`'s docs for each field.
#[derive(Clone, Debug)]
pub struct View {
    pub chinese: bool,
    pub title: String,
    pub tabs: Vec<String>,
    pub tab: usize,
    pub lines: Vec<Line>,
    pub picked: usize,
    pub help_title: String,
    pub help_text: String,
    pub options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub choosing: Option<usize>,
    pub notes: Vec<String>,
    /// The foot's note line: menu notes only ("set by the launch
    /// environment", "takes effect at next start") — never control
    /// hints; the foot buttons already show every control.
    pub foot_note: Option<String>,
    pub pad: bool,
    pub ask_reset: bool,
    /// Background see-through, 0 (solid) to 100 (invisible): the percent
    /// of the background gradient that lets the game show through —
    /// rows, text and panels stay opaque. It only has a visible effect
    /// where the fork's overlay composites the picture's alpha (see
    /// README "See-through background"); elsewhere the menu draws solid
    /// and the value is ignored.
    pub see: u8,
    pub text: f32,
    pub words: Words,
    /// The credit line at the top right, small and dim. Empty hides it.
    /// [`View::english_words`] users get [`DEFAULT_CREDIT`]; a fork may
    /// replace the text or clear it — but the look is GPL and the credit
    /// is the author's ask: leave it unless asked otherwise.
    pub credit: String,
}

/// The credit drawn when the painted look is in use.
pub const DEFAULT_CREDIT: &str = "Menu look by larpcity — edits by SophieTheDoe";

/// A [`View`] for forks that want the defaults: English words, no
/// transparency tricks beyond `see`, keyboard prompts.
impl View {
    /// English [`Words`] with the reference's foot buttons.
    pub fn english_words() -> Words {
        Words {
            options: "OPTIONS".into(),
            buttons: [
                ("RESET ALL".into(), 'Y'),
                ("RESET".into(), 'X'),
                ("TAB".into(), 'T'),
                ("SELECT".into(), 'A'),
                ("BACK".into(), 'B'),
            ],
            reset_title: "RESET?".into(),
            reset_text: "Every option of this tab goes back to its default.".into(),
            yes: "YES".into(),
            no: "NO".into(),
            on: "ON".into(),
            off: "OFF".into(),
        }
    }
}

// ------------------------------------------------------------- the spec

/// One setting row, as the fork's menu state describes it.
#[derive(Clone, Debug)]
pub struct Row {
    pub label: String,
    /// All values the row cycles through, in order.
    pub values: Vec<String>,
    /// Index of the current value.
    pub at: usize,
    /// True for a boolean row (drawn as a switch).
    pub on_off: bool,
    /// Unavailable (e.g. fixed by an env var or another setting).
    pub dim: bool,
    /// Change waits for a restart — draws the accent dot.
    pub pending: bool,
    /// The help pane for this row.
    pub help_title: String,
    pub help_text: String,
}

impl Row {
    /// A choice row with no help.
    pub fn choice(label: &str, values: Vec<String>, at: usize) -> Row {
        Row {
            label: label.into(),
            values,
            at,
            on_off: false,
            dim: false,
            pending: false,
            help_title: String::new(),
            help_text: String::new(),
        }
    }

    /// A switch row with no help.
    pub fn switch(label: &str, on: bool) -> Row {
        Row {
            label: label.into(),
            values: vec!["off".into(), "on".into()],
            at: usize::from(on),
            on_off: true,
            dim: false,
            pending: false,
            help_title: String::new(),
            help_text: String::new(),
        }
    }

    /// Sets the help pane's words.
    pub fn help(mut self, title: &str, text: &str) -> Row {
        self.help_title = title.into();
        self.help_text = text.into();
        self
    }

    /// Marks the row dimmed / pending.
    pub fn flags(mut self, dim: bool, pending: bool) -> Row {
        self.dim = dim;
        self.pending = pending;
        self
    }
}

/// A titled group of rows.
#[derive(Clone, Debug)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

/// A named tab of sections.
#[derive(Clone, Debug)]
pub struct Tab {
    pub name: String,
    pub sections: Vec<Section>,
}

/// Builds the [`View`] for `tabs[tab]` from the fork's cursor position.
///
/// `cursor` is the row's index among the tab's rows (headings excluded);
/// the picked row's help becomes the help pane. `options`/`choosing` are
/// the value-picker list under the help; `notes` lines split at a tab
/// into a warning (accent) and plain text; `foot_note` sits at the foot.
#[allow(clippy::too_many_arguments)]
pub fn build(
    title: &str,
    tabs: &[Tab],
    tab: usize,
    cursor: usize,
    options: &[(String, bool)],
    choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    see: u8,
    text: f32,
) -> View {
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut help = (String::new(), String::new());
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(section.title.clone()));
        for row in &section.rows {
            if n == cursor {
                picked = lines.len();
                help = (row.help_title.clone(), row.help_text.clone());
            }
            n += 1;
            lines.push(Line::Row {
                label: row.label.clone(),
                value: row.values[row.at.min(row.values.len().saturating_sub(1))].clone(),
                values: row.values.clone(),
                control: if row.on_off {
                    Control::Switch(row.at != 0)
                } else {
                    Control::Choice
                },
                dim: row.dim,
                pending: row.pending,
            });
        }
    }
    View {
        chinese: false, // set from your i18n when CJK is active
        title: title.into(),
        tabs: tabs.iter().map(|t| t.name.clone()).collect(),
        tab,
        lines,
        picked,
        help_title: help.0,
        help_text: help.1,
        options: options.to_vec(),
        choosing,
        notes,
        foot_note,
        pad,
        ask_reset,
        // The built-in "Background transparency" row overrides the fork's
        // `see` when it is not on "Default" — forks need no extra wiring.
        see: super::style::see_override().unwrap_or(see),
        text,
        words: View::english_words(), // or your localized Words
        credit: DEFAULT_CREDIT.into(),
    }
}

// ------------------------------------------------------------- theme row

/// The label of the built-in theme switcher row — see
/// [`ensure_look_rows`]. Compare a row's label against this (or call
/// [`row_activated`]) in the fork's value-changed path.
pub const THEME_ROW_LABEL: &str = "Theme";

/// The label of the built-in background-transparency row — see
/// [`ensure_look_rows`]. Always present (it does not depend on the theme
/// count) and always the Menu section's first row.
pub const BACKGROUND_ROW_LABEL: &str = "Background transparency";

/// The background row's values, in order: the fork's own `see`, half
/// see-through, and the game fully showing through.
pub const BACKGROUND_VALUES: [&str; 3] = ["Default", "50%", "Clear"];

/// The theme row's help-pane words.
const THEME_HELP_TITLE: &str = "Theme";
const THEME_HELP_TEXT: &str = "The painted look's colours.";

/// The background row's help-pane words.
const BACKGROUND_HELP_TITLE: &str = "Background transparency";
const BACKGROUND_HELP_TEXT: &str = "How much of the game shows through the menu.";

/// Puts the built-in look rows into `tabs` and returns whether the Theme
/// row is there — call it every time the fork builds its tab spec, before
/// [`build`]. The **Display** tab's **Menu** section is moved to the
/// **bottom** of the tab (created if missing) so the look's own options
/// always come last, and it always starts with the built-in rows:
///
///   - **Background transparency** — always present, whatever the theme
///     count: Default (the fork's own `see`), 50%, Clear.
///     [`build`] applies the pick to `View.see` itself.
///   - **Theme** — only when the fork ships more than one theme
///     (`theme_names()`); cycles the presets.
///
/// then the fork's own look rows ("Menu style", text size, ...).
///
/// Both rows are plain spec data living in `menu_look`'s state, not the
/// fork's settings. In the fork's value-changed path, check the row's
/// label with [`row_activated`] *before* normal dispatch: a hit cycles
/// the built-in state (persist via `style::save`), anything else falls
/// through to the fork's own handling. With a single theme the Theme row
/// is simply absent — forks that keep one `Theme` literal in
/// `theme::THEMES` still get the transparency row and need no other
/// changes.
pub fn ensure_look_rows(tabs: &mut [Tab]) -> bool {
    for tab in tabs.iter_mut() {
        for section in &mut tab.sections {
            section
                .rows
                .retain(|row| row.label != THEME_ROW_LABEL && row.label != BACKGROUND_ROW_LABEL);
        }
    }
    if tabs.is_empty() {
        return false;
    }
    let themed = super::theme::theme_names().len() >= 2;
    let tab_i = tabs
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case("display"))
        .unwrap_or(tabs.len() - 1);
    let tab = &mut tabs[tab_i];
    let sec_i = match tab
        .sections
        .iter()
        .position(|s| s.title.eq_ignore_ascii_case("menu"))
    {
        Some(i) => i,
        None => {
            tab.sections.push(Section {
                title: "Menu".into(),
                rows: Vec::new(),
            });
            tab.sections.len() - 1
        }
    };
    // The look's own options always sit at the bottom of the Display
    // tab: move the Menu section last, the built-in rows on top
    // (transparency first, then Theme), the fork's rows below them.
    if sec_i + 1 != tab.sections.len() {
        let section = tab.sections.remove(sec_i);
        tab.sections.push(section);
    }
    let rows = &mut tab.sections.last_mut().unwrap().rows;
    rows.insert(
        0,
        Row::choice(
            BACKGROUND_ROW_LABEL,
            BACKGROUND_VALUES.map(str::to_owned).to_vec(),
            super::style::see_index(),
        )
        .help(BACKGROUND_HELP_TITLE, BACKGROUND_HELP_TEXT),
    );
    if themed {
        rows.insert(
            1,
            Row::choice(
                THEME_ROW_LABEL,
                super::theme::theme_names(),
                super::theme::theme_index(),
            )
            .help(THEME_HELP_TITLE, THEME_HELP_TEXT),
        );
    }
    themed
}

/// The built-in rows' activation hook: call it from the fork's "row
/// value changed" path *before* the fork's own dispatch. When `label` is
/// [`BACKGROUND_ROW_LABEL`] or [`THEME_ROW_LABEL`] (the rows
/// [`ensure_look_rows`] inserts) it steps that setting and returns true;
/// any other label returns false and the fork handles the row itself.
/// Persist with `style::save` like any other change.
pub fn row_activated(label: &str) -> bool {
    if label == BACKGROUND_ROW_LABEL {
        super::style::cycle_see();
        return true;
    }
    super::theme::row_activated(label).is_some()
}
