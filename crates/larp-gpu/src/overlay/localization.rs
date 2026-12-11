//! Text shared by the settings menu, performance panel and pipeline banner.
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::OnceLock;

pub(super) fn persian(text: &str) -> &str {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        include_str!("fa.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect()
    });
    table.get(text).copied().unwrap_or(text)
}

/// Substitute numbered arguments once. Values can contain braces of their own.
pub(super) fn interpolate(text: &str, values: &[&dyn Display]) -> String {
    let mut parts = text.split('{');
    let mut output = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        if let Some((number, tail)) = part.split_once('}')
            && let Ok(index) = number.parse::<usize>()
            && let Some(value) = values.get(index)
        {
            let _ = write!(output, "{value}");
            output.push_str(tail);
        } else {
            output.push('{');
            output.push_str(part);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_has_no_bad_or_duplicate_entries() {
        fn placeholders(text: &str) -> Vec<usize> {
            let mut numbers: Vec<usize> = text
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}')?.0.parse().ok())
                .collect();
            numbers.sort_unstable();
            numbers
        }
        let mut keys = std::collections::HashSet::new();
        for line in include_str!("fa.tsv").lines() {
            let (key, value) = line.split_once('\t').expect("tab-separated translation");
            assert!(!key.is_empty() && !value.is_empty() && !value.contains('\t'));
            assert!(keys.insert(key), "duplicate translation: {key}");
            assert_eq!(placeholders(key), placeholders(value), "arguments in {key}");
        }
        assert_eq!(persian("Settings"), "تنظیمات");
        assert_eq!(persian("unknown"), "unknown");
    }

    #[test]
    fn a_message_can_reorder_arguments_without_rewriting_values() {
        assert_eq!(
            interpolate("{1} {0} {2}", &[&"{1}", &"DLSS"]),
            "DLSS {1} {2}"
        );
    }
}
