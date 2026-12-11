// Copyright (C) 2026 larpcity and the larpcity/larp contributors.
// Derived from larpcity/larp `settings/look.rs` (GPL-3.0-or-later).
// Copyright (C) 2026 SophieTheDoe — menu_look module, theming, credit line.

//! Where settings sensibly go, after larpcity/larp's own menu
//! (`settings/look.rs`'s `LAYOUT` + `untested_tab`).
//!
//! [`LARPCITY_LAYOUT`] is the reference table: `(tab, [(section, [keys])])`
//! with English names instead of i18n keys. A fork copies it (or parts of
//! it), renames tabs/sections as it likes, and lists *its own* settings'
//! keys in the sections they belong to — the painter does not care, a
//! [`crate::Tab`] is just data. [`untested_tab`] sorts a fork's
//! experimental/untested settings into larpcity's four catch-all tabs the
//! same way upstream does.
//!
//! larpcity's `*`/`+` key prefixes are its own (menu-meta rows and start
//! options); a fork's table needs plain keys only.

/// larpcity's tested settings, tab → sections → setting keys, in English.
pub const LARPCITY_LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "Display",
        &[
            (
                "Output",
                &[
                    "console",
                    "display_mode",
                    "resolution",
                    "frame_rate",
                    "sync_interval",
                ],
            ),
            ("Image", &["gamma", "exposure"]),
            ("Language", &["language"]),
            ("Output", &["stretch"]),
            (
                "Menu",
                &["style", "see", "text", "export", "import", "restart"],
            ),
        ],
    ),
    (
        "Controls",
        &[
            ("Mouse", &["sensitivity", "invert_y", "wheel_invert"]),
            ("Camera", &["first_person", "vehicle_auto_center"]),
            ("Vehicle", &["keyboard_driving"]),
            (
                "Pad",
                &[
                    "controls",
                    "prompts",
                    "ds_triggers",
                    "ds_trigger_strength",
                    "ds_lightbar",
                    "ds_haptics",
                    "haptics_gain",
                ],
            ),
        ],
    ),
    (
        "HUD",
        &[
            ("Indicators", &["advisor"]),
            (
                "Panels",
                &[
                    "panel_shown",
                    "perf_overlay",
                    "panel_corner",
                    "panel_scale",
                    "panel_opacity",
                    "panel_color",
                ],
            ),
            ("Panel details", &["panel_small_detail"]),
        ],
    ),
    (
        "Memory",
        &[(
            "Memory",
            &["stream_budget", "card_budget", "heap", "nvapi_cvv"],
        )],
    ),
    (
        "Upscaling",
        &[
            (
                "Upscaler",
                &[
                    "upscaler",
                    "scaling_mode",
                    "upscaler_mode",
                    "upscaler_sharpening",
                ],
            ),
            ("Detail", &["taa", "texture_detail", "graphics_preset"]),
        ],
    ),
    (
        "Frames",
        &[
            (
                "Generation",
                &["frame_generation", "frame_generator", "fg_backend"],
            ),
            ("Compatibility", &["mfg_unlocker"]),
            ("Latency", &["reflex"]),
            (
                "Blur",
                &["motion_blur", "motion_blur_limit", "motion_blur_scale"],
            ),
        ],
    ),
];

/// The untested settings' tabs, in [`untested_tab`]'s order.
pub const UNTESTED_TABS: [&str; 4] = ["Quality", "Shadows", "Textures", "Water"];

/// Which untested tab a setting key belongs to, by larpcity's rules:
/// shadows/`rt_*` → Shadows, water/volumetrics → Water, texture/lod/cull
/// names → Textures, everything else → Quality.
pub fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
        || key == "object_detail_distance"
    {
        2
    } else {
        0
    }
}
