// Ported from ardia apps/browser/src/components/site/HiddenElements.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hidden-elements panel: the rules that hide elements on the current site.
use ria_core::url::idn::display_host;

/// The cap of the list height (`LIST_HEIGHT`).
pub const LIST_HEIGHT: f32 = 300.0;

/// The row title of a selector (`hiddenElementTitle`, `hiddenElements.ts:74-77`): its last compound, with
/// `:nth-of-type(n)` as ` #n` and escapes removed.
pub fn title(selector: &str) -> String {
    let last = selector
        .split(['>', ' '])
        .filter(|s| !s.trim().is_empty())
        .next_back()
        .unwrap_or(selector)
        .trim();
    let shown = match last.find(":nth-of-type(") {
        Some(at) => {
            let rest = &last[at + ":nth-of-type(".len()..];
            match rest.find(')') {
                Some(end) if end > 0 && rest[..end].bytes().all(|b| b.is_ascii_digit()) => {
                    format!("{} #{}{}", &last[..at], &rest[..end], &rest[end + 1..])
                }
                _ => last.to_owned(),
            }
        }
        None => last.to_owned(),
    }
    .replace('\\', "");
    if shown.is_empty() {
        selector.to_owned()
    } else {
        shown
    }
}

/// The panel heading and subtitle (`HiddenElements.tsx:44-45`); `count` is `None` while the list loads.
pub fn heading(host: &str, count: Option<usize>) -> (String, String) {
    let title = if host.is_empty() {
        "Hidden Elements".to_owned()
    } else {
        format!("Hidden on {}", display_host(host))
    };
    let subtitle = match count {
        None => "…".to_owned(),
        Some(0) => "Nothing hidden on this site".to_owned(),
        Some(1) => "1 element hidden on every visit".to_owned(),
        Some(n) => format!("{n} elements hidden on every visit"),
    };
    (title, subtitle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(title("body > div.cookie-banner"), "div.cookie-banner");
        assert_eq!(title("main > section aside:nth-of-type(2)"), "aside #2");
        assert_eq!(title("#newsletter\\-popup"), "#newsletter-popup");
        assert_eq!(title("a>b"), "b");
    }
}
