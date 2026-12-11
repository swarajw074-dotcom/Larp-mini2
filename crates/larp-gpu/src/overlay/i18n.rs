//! The languages the panels' text is drawn in: English, Simplified Chinese
//! and Traditional Chinese. Every string a panel shows goes through [`t`],
//! which looks its key up in the language the layer runs in ([`Lang::current`]:
//! `LARP_OVERLAY_LANG`, which the launcher sets from its own language, else
//! the system's) and gives the English text the caller passes when the key
//! has no translation there. The Chinese glyphs the text is drawn with are
//! in [`super::font`].
//!
//! The keys are named as the launcher's locale files name theirs
//! (`setting.<key>.label`, `keybind.<key>.label`, `choice.on`), so the two
//! stay in step; a key's English text is what the caller passes, which is
//! the text the panel showed before it had a translation.

mod zh_cn;
mod zh_tw;

use std::sync::OnceLock;

/// A language the panels' text is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    /// Simplified Chinese (简体中文).
    ZhCn,
    /// Traditional Chinese (繁體中文).
    ZhTw,
}

impl Lang {
    /// The language `name` stands for, as the launcher writes it: `en`,
    /// `zh-CN` or `zh-TW` (a `_` or a case apart, and `zh-Hans`, `zh-Hant`,
    /// `zh-HK` and `zh-MO`, do as well).
    pub fn parse(name: &str) -> Option<Lang> {
        let name = name.trim().to_ascii_lowercase().replace('_', "-");
        match name.as_str() {
            "en" | "en-us" | "en-gb" => Some(Lang::En),
            "zh" | "zh-cn" | "zh-hans" | "zh-sg" => Some(Lang::ZhCn),
            "zh-tw" | "zh-hant" | "zh-hk" | "zh-mo" => Some(Lang::ZhTw),
            _ => None,
        }
    }

    /// The language the panels are drawn in: the one `LARP_OVERLAY_LANG`
    /// names, else the one the system's own interface is in if it is
    /// Chinese, else English.
    pub fn current() -> Lang {
        *CURRENT.get_or_init(|| {
            std::env::var("LARP_OVERLAY_LANG")
                .ok()
                .and_then(|name| Lang::parse(&name))
                .or_else(system)
                .unwrap_or(Lang::En)
        })
    }
}

static CURRENT: OnceLock<Lang> = OnceLock::new();

/// The language the system's own interface is in, if it is Chinese.
#[cfg(windows)]
fn system() -> Option<Lang> {
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

    // SAFETY: it takes nothing and returns the user's interface language.
    let id = unsafe { GetUserDefaultUILanguage() };
    // A language identifier: the low ten bits are the language (0x04 is
    // Chinese), the next six the variant (1 Taiwan, 2 mainland China,
    // 3 Hong Kong, 4 Singapore, 5 Macau).
    (id & 0x3FF == 0x04).then(|| match (id >> 10) & 0x3F {
        0x02 | 0x04 => Lang::ZhCn,
        _ => Lang::ZhTw,
    })
}

/// The language the system's own interface is in, if it is Chinese.
#[cfg(not(windows))]
fn system() -> Option<Lang> {
    None
}

/// The text of `key` in `lang`, `english` if `lang` has no translation of it.
pub fn in_lang<'a>(lang: Lang, key: &str, english: &'a str) -> &'a str {
    let strings = match lang {
        Lang::En => return english,
        Lang::ZhCn => zh_cn::STRINGS,
        Lang::ZhTw => zh_tw::STRINGS,
    };
    strings
        .binary_search_by_key(&key, |&(key, _)| key)
        .map_or(english, |at| strings[at].1)
}

/// The text of `key` in the language the panels are drawn in, `english`
/// if it has no translation there.
pub fn t<'a>(key: &str, english: &'a str) -> &'a str {
    in_lang(Lang::current(), key, english)
}

/// `template` with each `{name}` in it replaced by the argument of that
/// name; a `{name}` it has no argument for stays as it is.
pub fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|at| open + at) else {
            break;
        };
        out.push_str(&rest[..open]);
        match args.iter().find(|(name, _)| *name == &rest[open + 1..close]) {
            Some((_, value)) => out.push_str(&value.to_string()),
            None => out.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The strings of a language's table, by key.
#[cfg(test)]
pub(crate) fn strings(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => &[],
        Lang::ZhCn => zh_cn::STRINGS,
        Lang::ZhTw => zh_tw::STRINGS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names in a text's `{name}` placeholders, in order.
    fn names(text: &str) -> Vec<&str> {
        let mut names = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}') else {
                break;
            };
            names.push(&rest[open + 1..open + close]);
            rest = &rest[open + close + 1..];
        }
        names
    }

    /// Both translations have every key of the other, each with the same
    /// placeholders, in an order a binary search finds them by.
    #[test]
    fn the_translations_have_the_same_keys_and_placeholders() {
        for strings in [zh_cn::STRINGS, zh_tw::STRINGS] {
            assert!(strings.windows(2).all(|w| w[0].0 < w[1].0), "not sorted by key");
        }
        assert_eq!(zh_cn::STRINGS.len(), zh_tw::STRINGS.len());
        for (cn, tw) in zh_cn::STRINGS.iter().zip(zh_tw::STRINGS) {
            assert_eq!(cn.0, tw.0);
            assert_eq!(names(cn.1), names(tw.1), "{}", cn.0);
            assert!(!cn.1.is_empty() && !tw.1.is_empty(), "{}", cn.0);
        }
    }

    /// Every character of a translation is one the font draws.
    #[test]
    fn the_font_draws_every_character_of_the_translations() {
        for (lang, strings) in [(Lang::ZhCn, zh_cn::STRINGS), (Lang::ZhTw, zh_tw::STRINGS)] {
            for (key, text) in strings {
                for c in text.chars() {
                    assert!(
                        c.is_ascii() || crate::overlay::font::has(c, lang),
                        "{lang:?} {key}: no glyph for {c:?} (U+{:04X})",
                        c as u32
                    );
                }
            }
        }
    }

    /// The state lines the settings menu shows as they are fit its panel.
    #[test]
    fn the_state_lines_fit_the_settings_panel() {
        // The menu's 76 columns less the margin of a line.
        const WIDTH: u16 = 74;
        for lang in [Lang::ZhCn, Lang::ZhTw] {
            for &(key, text) in strings(lang) {
                if key.starts_with("status.") && !text.contains('{') {
                    assert!(crate::overlay::columns_in(lang, text) <= WIDTH, "{lang:?} {key}: {text}");
                }
            }
        }
    }

    #[test]
    fn a_language_is_named_as_the_launcher_names_it() {
        assert_eq!(Lang::parse("en"), Some(Lang::En));
        assert_eq!(Lang::parse("zh-CN"), Some(Lang::ZhCn));
        assert_eq!(Lang::parse("zh_TW"), Some(Lang::ZhTw));
        assert_eq!(Lang::parse(" zh-hant "), Some(Lang::ZhTw));
        assert_eq!(Lang::parse("auto"), None);
        assert_eq!(Lang::parse(""), None);
    }

    #[test]
    fn a_key_without_a_translation_shows_its_english_text() {
        assert_eq!(in_lang(Lang::ZhCn, "no.such.key", "Fallback"), "Fallback");
        assert_eq!(in_lang(Lang::En, "choice.on", "on"), "on");
        assert!(in_lang(Lang::ZhCn, "choice.on", "on") != "on");
        assert!(in_lang(Lang::ZhTw, "choice.on", "on") != "on");
    }

    #[test]
    fn fill_replaces_the_named_placeholders() {
        assert_eq!(
            fill("a {one} b {two}", &[("one", &1), ("two", &"x")]),
            "a 1 b x"
        );
        assert_eq!(fill("{two}{one}", &[("one", &1), ("two", &2)]), "21");
        assert_eq!(fill("no {name} here", &[]), "no {name} here");
        assert_eq!(fill("an {unclosed", &[("unclosed", &1)]), "an {unclosed");
    }
}
