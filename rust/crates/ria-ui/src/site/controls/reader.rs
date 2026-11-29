// Ported from ardia apps/browser/src/components/site/ReaderControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Reader: the toolbar button, the Show or Hide Reader row of More, and the Reader Text row.
//!
//! Changes from Ardia:
//! - The Reader state, text size and font are the fixture's ([`super::fixture`]).

use rune::{El, row};

use super::fixture::{READER_SIZES, Reader, Tab, update};
use super::parts::field_button;
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::ui::controls::{Pill, Stepper};
use crate::ui::floating::MenuRow;
use crate::ui::theme::{Theme, ToolbarPalette, space};

/// `readerButtonShown` (ReaderControls.tsx:10).
pub fn button_shown(state: Reader, quiet: bool) -> bool {
    state.active || (state.available && !quiet)
}

fn title(state: Reader) -> &'static str {
    if state.active {
        "Hide Reader"
    } else {
        "Show Reader"
    }
}

/// `ReaderButton` (ReaderControls.tsx:14-32): in the accent while Reader shows. `None` when it does not show.
pub fn reader_button<S: 'static>(
    theme: &Theme,
    palette: &ToolbarPalette,
    tab: &Tab,
    quiet: bool,
) -> Option<El> {
    if !button_shown(tab.reader, quiet) {
        return None;
    }
    let hint = Cmd::ToggleReader.spec().keys.first().copied();
    let id = tab.id.clone();
    Some(field_button(
        theme,
        "reader",
        "doc.plaintext",
        palette,
        false,
        tab.reader.active.then_some(theme.roles.accent),
        with_shortcut(title(tab.reader), hint),
        move |_: &mut S| update(|f| f.toggle_reader(&id)),
        None,
    ))
}

/// `ReaderRow` (ReaderControls.tsx:34-47): closes the panel with `close`, then shows or hides Reader.
pub fn reader_row<S: 'static>(tab: &Tab, close: fn(&mut S)) -> Option<El> {
    if !tab.reader.available && !tab.reader.active {
        return None;
    }
    let id = tab.id.clone();
    Some(
        MenuRow::new(title(tab.reader))
            .icon("doc.plaintext")
            .on_press(move |s: &mut S| {
                close(s);
                update(|f| f.toggle_reader(&id));
            })
            .build()
            .key("site-reader"),
    )
}

/// `ReaderLookRow` (ReaderControls.tsx:49-67): smaller and larger text, each off at its limit, and the font.
pub fn reader_look_row<S: 'static>(
    theme: &Theme,
    tab: &Tab,
    size: usize,
    serif: bool,
) -> Option<El> {
    if !tab.reader.active {
        return None;
    }
    let step = |by: i32| move |_: &mut S| update(|f| f.step_reader_size(by));
    let controls = row()
        .gap(space::XS)
        .items_center()
        .child(
            Stepper::new("minus", "Smaller Text")
                .disabled(size == 0)
                .build(theme, step(-1)),
        )
        .child(
            Stepper::new("plus", "Larger Text")
                .disabled(size == READER_SIZES.len() - 1)
                .build(theme, step(1)),
        )
        .child(
            Pill::chip(if serif { "Sans-Serif" } else { "Serif" }).build(theme, |_: &mut S| {
                update(|f| f.reader_serif = !f.reader_serif)
            }),
        );
    Some(
        MenuRow::new("Reader Text")
            .icon("textformat")
            .accessory(controls)
            .build()
            .key("site-reader-text"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_shows_when_active_or_available_and_not_quiet() {
        let available = Reader {
            available: true,
            active: false,
        };
        assert!(button_shown(available, false));
        assert!(!button_shown(available, true));
        let active = Reader {
            available: false,
            active: true,
        };
        assert!(button_shown(active, true));
        assert!(!button_shown(Reader::default(), false));
    }
}
