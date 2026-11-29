// Ported from ardia packages/ardiacore/ios/WebKitTab+DevTools.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The View Source tab: `sourcePage` (WebKitTab+DevTools.swift:97-117) drawn in Rune.
//!
//! Changes from Ardia:
//! - Rune draws the literal text, so nothing is escaped and nothing runs: the source is inert by construction, where
//!   Ardia loads escaped HTML in a web view with JavaScript off (WebKitTab+DevTools.swift:72).
//! - The line numbers are texts that are not selectable inside one selection group, so a copy skips them, as their
//!   `user-select: none` does.

use rune::tok::TextStyle;
use rune::{Align, El, col, el, row, text};

use super::dev_tools::update;
use crate::host::Host;
use crate::ui::controls::{Checkbox, ClickModifiers};
use crate::ui::theme::{use_theme, with_mono};

/// The source tab of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePage {
    /// `view-source:` and the URL without its scheme (WebKitTab+DevTools.swift:102).
    pub title: String,
    /// The lines of the text, blank lines kept, each without a trailing `\r` (WebKitTab+DevTools.swift:98-100).
    pub lines: Vec<String>,
    /// The Line wrap box. Off by default: long lines scroll sideways.
    pub wrap: bool,
}

impl SourcePage {
    pub fn new(text: &str, url: &str) -> SourcePage {
        SourcePage {
            title: format!("view-source:{}", without_scheme(url)),
            lines: text
                .split('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
                .collect(),
            wrap: false,
        }
    }
}

/// `replacingOccurrences(of: "^[a-z]+://", with: "")`: a lowercase scheme only, as the regex is case sensitive.
fn without_scheme(url: &str) -> &str {
    match url.split_once("://") {
        Some((scheme, rest))
            if !scheme.is_empty() && scheme.bytes().all(|b| b.is_ascii_lowercase()) =>
        {
            rest
        }
        _ => url,
    }
}

/// `font: 13px/1.4 ui-monospace, Menlo, monospace`.
const SIZE: f32 = 13.0;
const LINE: f32 = SIZE * 1.4;
/// The advance of one Menlo digit at 13 points.
const DIGIT: f32 = SIZE * 0.602;

/// The source tab: the title, the Line wrap box and the numbered lines.
pub fn view<S: Host>(page: &SourcePage) -> El {
    let roles = use_theme().roles;
    let mono = with_mono(TextStyle::new(SIZE, 400.0)).lh(LINE);
    let digits = page.lines.len().to_string().len() as f32;
    // `td.n { padding: 0 8px 0 16px }`, right aligned.
    let number_w = digits * DIGIT;
    let lines = page.lines.iter().enumerate().map(|(index, line)| {
        let number = text((index + 1).to_string())
            .font(mono)
            .color(roles.text_secondary)
            .align(Align::End)
            .w(number_w);
        let mut code = text(line.as_str())
            .font(mono)
            .color(roles.text_primary)
            .selectable(true);
        if page.wrap {
            // `white-space: pre-wrap; word-break: break-all`.
            code = code.wrap_anywhere().shrink().grow(1.0);
        }
        row()
            .min_h(LINE)
            .child(el().pl(16.0).pr(8.0).child(number))
            .child(
                el().pr(16.0)
                    .grow(if page.wrap { 1.0 } else { 0.0 })
                    .min_w(0.0)
                    .child(code),
            )
    });
    // shortcut: one row per line, not virtualized; a page of tens of thousands of lines needs `virtual_rows`.
    let table = col()
        .key("source-lines")
        .selection_group(true)
        .children(lines);
    let table = if page.wrap { table.w_full() } else { table };
    let body = col()
        .key("source-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(table);
    let body = if page.wrap {
        body.scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
    } else {
        body.scroll_xy()
    };
    col()
        .key("source-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(roles.card)
        .child(wrap_box::<S>(page.wrap))
        .child(body)
}

/// `<input type=checkbox id=w><label for=w>Line wrap</label>` with `#w { margin: 8px 4px 8px 16px }`.
fn wrap_box<S: Host>(wrap: bool) -> El {
    let theme = use_theme();
    el().key("line-wrap").pt(8.0).pb(8.0).pl(16.0).child(
        Checkbox::new(wrap).label("Line wrap").build(
            &theme,
            Some(|_: &mut S, on: bool, _: ClickModifiers| {
                update(|developer| {
                    if let Some(page) = &mut developer.page {
                        page.wrap = on;
                    }
                })
            }),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_blanks_and_drop_carriage_returns() {
        let page = SourcePage::new("a\r\n\nb\n", "https://example.com/x?y");
        assert_eq!(page.lines, ["a", "", "b", ""]);
        assert_eq!(page.title, "view-source:example.com/x?y");
        assert!(!page.wrap);
        assert_eq!(
            SourcePage::new("", "file:///tmp/a.html").title,
            "view-source:/tmp/a.html"
        );
    }
}
