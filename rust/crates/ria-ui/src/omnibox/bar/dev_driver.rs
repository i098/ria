// Ported from ardia apps/browser/src/components/omnibox/devDriver.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scripted driver of the bar: a harness types, presses keys, submits, selects, and reads the state and the
//! frame of the bar, as a user would (`useOmniboxDriver`, `Omnibox.tsx:261-272`).
//!
//! Changes from Ardia:
//! - The driver is a borrow of the bar and its host, in the place of a module map of proxies by window and
//!   variant: a Rust harness holds the state it drives, so there is nothing to look up.
//! - `measure` returns the last laid-out frame of the panel at once; Rune reports it on each layout.
//! - The trace (`traceOmnibox`) is telemetry and is not ported.

use ria_core::omnibox::suggestion::Suggestion;
use ria_core::search::site_search::SearchScope;
use ria_state::omnibox::Disposition;

use super::bar_text::Selection;
use super::keys::Modifiers;
use super::omnibox::{BarHost, BarUi, with_bar};
use crate::host::Host;
use crate::route::Route;

/// What `state()` returns (`Omnibox.tsx:271`).
#[derive(Clone, Debug, PartialEq)]
pub struct DriverState {
    pub typed: String,
    pub value: String,
    pub selection: Selection,
    pub selection_before: Selection,
    pub completion: String,
    pub suggested: String,
    pub prevent_inline: bool,
    pub selected: usize,
    pub scope: Option<SearchScope>,
    pub scope_from: String,
    pub tab_scope: Option<SearchScope>,
    pub items: Vec<Suggestion>,
}

/// `OmniboxDriver` (`devDriver.ts:4-12`).
pub struct OmniboxDriver<'a> {
    pub bar: &'a mut BarUi,
    pub host: &'a mut dyn BarHost,
}

impl OmniboxDriver<'_> {
    /// `type`: the field changes to `text` with the caret at its end.
    pub fn type_text(&mut self, text: &str) {
        let caret = Selection::caret(text.len());
        self.bar.field.edit.replace_text(text.to_owned());
        self.bar.field.edit.set_caret(text.len());
        self.bar.changed(Some(caret), self.host);
    }

    /// `clear`: the bar resets.
    pub fn clear(&mut self) {
        self.bar.reset();
    }

    /// `key`: one key of the table, by its web name. Returns whether the bar took it.
    pub fn key(&mut self, key: &str, mods: Modifiers) -> bool {
        self.bar.key_down(key, mods, self.host)
    }

    /// `submit`: Return chooses the selected row.
    pub fn submit(&mut self) {
        let current = self.bar.rows.current.clone();
        self.bar
            .choose(current, Disposition::Current, true, self.host);
    }

    /// `select`: the caret tracker notes the selection.
    pub fn select(&mut self, start: usize, end: usize) {
        self.bar.selected(Selection { start, end });
    }

    pub fn state(&self) -> DriverState {
        let bar = &*self.bar;
        DriverState {
            typed: bar.text.typed.clone(),
            value: bar.rows.value.clone(),
            selection: bar.tracker.current,
            selection_before: bar.tracker.before,
            completion: bar.rows.shown_completion.clone(),
            suggested: bar.rows.completion.clone(),
            prevent_inline: bar.text.suppress_completion,
            selected: bar.rows.selected_index,
            scope: bar.text.scope.clone(),
            scope_from: bar.text.scope_from.clone(),
            tab_scope: bar.rows.tab_scope.clone(),
            items: bar.rows.items.clone(),
        }
    }

    /// `measure`: the frame of the panel in the window, `[x, y, width, height]`, once it was laid out.
    pub fn measure(&self) -> Option<[f32; 4]> {
        self.bar.frame
    }
}

/// Types `text` into the field that shows in `state`, as a user does: the Search Tabs field when that panel shows,
/// else the command bar, which opens first (Cmd+L). `RIA_SCRIPT` `type=` runs it (issue #549).
pub fn type_shown<S: Host>(state: &mut S, text: &str) {
    if state.ui().overlays.contains(&Route::SearchTabs) {
        let query = &mut state.ui_mut().search_tabs.query;
        query.replace_text(text.to_owned());
        query.set_caret(text.len());
        return;
    }
    if !state.ui().overlays.contains(&Route::CommandBar) {
        state.ui_mut().open(Route::CommandBar);
    }
    if !state.ui().bar.mounted {
        let tab = state.tabs().into_iter().find(|t| t.active).map(|t| t.key);
        let initial = state.address().text.clone();
        let bar = &mut state.ui_mut().bar;
        bar.open(false, &tab.unwrap_or_default(), &initial, 0);
    }
    with_bar(state, None, |bar, host| {
        OmniboxDriver { bar, host }.type_text(text)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omnibox::bar::omnibox::{BarCall, RecordingHost, resolve};

    #[test]
    fn a_script_types_moves_and_submits() {
        let mut bar = BarUi::default();
        bar.open(false, "t1", "", 0);
        let mut host = RecordingHost::default();
        let mut driver = OmniboxDriver {
            bar: &mut bar,
            host: &mut host,
        };
        driver.type_text("zzq.test");
        assert_eq!(driver.state().typed, "zzq.test");
        assert!(driver.key("ArrowDown", Modifiers::default()));
        driver.key("ArrowUp", Modifiers::default());
        assert_eq!(driver.state().selected, 0);
        driver.submit();
        driver.clear();
        assert_eq!(driver.state().typed, "");
        assert_eq!(driver.measure(), None);
        assert_eq!(
            host.calls,
            [BarCall::Go(resolve("zzq.test"), Disposition::Current)]
        );
    }
}
