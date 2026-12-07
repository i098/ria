// Ported from ardia apps/browser/src/components/find/FindBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The find bar of a tab: the query row with the match count and the step buttons, and the replace row.
//!
//! Changes from Ardia:
//! - The find state of a tab is [`FindModel`], a placeholder for `ria_state::browser::types::FindState`. The page
//!   search goes through the [`FindHost`] of the window's providers (`Providers::find`). It answers later, as the
//!   `find` event does in Ardia: the host keeps the count and the active match ([`FindHost::result`]) and the bar
//!   reads them when it draws, so the answer reaches the `Ui` in whichever layer holds it.
//!   [`FindBar`] holds the find state, and the replace field and note that are component state in Ardia, in `Ui::find`.
//! - The overlay route `Route::Find` is the open flag that the scaffold sets for ⌘F. [`FindBar::open`] is
//!   `openFind`: `Ui::open` calls it when the route opens, to request focus and to search the query again.
//! - A focus request focuses the field through its model (`TextEdit::focused`) and selects the whole query, so no
//!   focus tag is claimed: Rune moves the focus to a field whose model asks for it.
//! - Rune gives the field the Enter key before the editor ([`El::on_input_key`]) and the key does not submit after
//!   that, so the repeat guard of a submit ([`submit_repeats`]) only matters for a submit that no key started.
//! - `replaceInField` returns `{ field, count }`; here it returns a [`ReplaceOutcome`].
//! - The tab is the active tab of the tab provider, and it has a page when its URL is set.
//! - The replace row shows only when the find host can replace ([`FindHost::replaces`]): the engine has no replace
//!   call yet.
//! - The `Panel` of `FindBar.tsx:84` (radius `panel`, shadow `card`) is the floating kit of issue #226, not on main
//!   yet: the rows show without their panel until it lands.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rune::{Cx, El, Key, KeyEvent, Tx, col, edit_access, el, row, text, text_input};

use super::tokens::{FIND_WIDTH, find_appear};
use crate::entry::{Chord, table};
use crate::host::{Host, Ui};
use crate::route::Route;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, TextButton, TextLook};
use crate::ui::primitives::{Divider, symbol};
use crate::ui::theme::look::{TypeSize, WeightName, font};
use crate::ui::theme::tokens::{TABULAR_NUMS, space};
use crate::ui::theme::use_theme;

/// `actions.ts:8`: a submit this soon after the Enter key that ran the search is the same key press.
const SUBMIT_AFTER_KEY_MS: u64 = 250;

/// `FindBar.tsx:62`: the note of a replace clears after this time.
const NOTE: Duration = Duration::from_millis(2200);

/// `FindBar.tsx:85`, `:135`: the heights of the query row and of the replace row.
const QUERY_ROW: f32 = 40.0;
const REPLACE_ROW: f32 = 38.0;
/// `FindBar.tsx:86`, `:136`: a row's symbol sits in a 16 pt box.
const ICON_BOX: f32 = 16.0;

/// The find state of one tab (`FindState` of `state/browser/types.ts`).
#[derive(Clone, Debug, Default)]
pub struct FindModel {
    pub open: bool,
    pub query: rune::TextEdit,
    /// The number of matches; `None` until the page answers. [`FindBar::model`] fills it from the host.
    pub count: Option<usize>,
    /// The match that shows, from 1.
    pub active: usize,
    /// Whether the tab shows the replace row.
    pub replace: bool,
}

impl FindModel {
    /// `FindBar.tsx:72`: the query is set and the page has no match.
    pub fn none(&self) -> bool {
        self.count == Some(0) && !self.query.text.is_empty()
    }

    /// `FindBar.tsx:117`: the count shows only when the page answered and the query is set.
    pub fn shows_count(&self) -> bool {
        self.count.is_some() && !self.query.text.is_empty()
    }
}

/// What a replace in the focused field of the page did (`replaceInField` of `state/site/selection.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceOutcome {
    /// The focus of the page is not in a text field.
    NotInField,
    /// The number of matches replaced; 0 when the field has none.
    Replaced(usize),
}

/// The page search of a tab: `webviews.get(tabId).find`, `replaceInField` and `stopFinding`. The page answers a
/// search later; the host keeps the answer for [`FindHost::result`] and draws the window again.
pub trait FindHost {
    /// Search `query`; `again` steps to the next match, or to the one before it when `forward` is false. An empty
    /// query stops the search and forgets its result.
    fn find(&mut self, tab: &str, query: &str, forward: bool, again: bool);
    fn replace(&mut self, tab: &str, query: &str, replacement: &str, all: bool) -> ReplaceOutcome;
    /// Stop the search of `tab` and forget its result.
    fn close(&mut self, tab: &str);
    /// Whether [`FindHost::replace`] reaches the page; the bar shows the replace row only then.
    fn replaces(&self) -> bool;
    /// The last answer of the page to a search of `tab` (`tab:didFindMatches:active:final:`): the number of matches
    /// and the match that shows, from 1.
    fn result(&self, tab: &str) -> Option<(usize, usize)>;
}

/// The placeholder page search: it records each call, gives the result that [`RecordingHost::set_result`] sets, and
/// replaces 2 matches for one replace and 5 for all.
#[derive(Clone, Debug, Default)]
pub struct RecordingHost {
    pub calls: Vec<String>,
    results: HashMap<String, (usize, usize)>,
}

impl RecordingHost {
    /// The page answers a search of `tab`: `count` matches, `active` shows.
    pub fn set_result(&mut self, tab: &str, count: usize, active: usize) {
        self.results.insert(tab.to_owned(), (count, active));
    }
}

impl FindHost for RecordingHost {
    fn find(&mut self, tab: &str, query: &str, forward: bool, again: bool) {
        self.calls.push(format!(
            "find {tab} {query:?} forward={forward} again={again}"
        ));
        if query.is_empty() {
            self.results.remove(tab);
        }
    }
    fn replace(&mut self, tab: &str, query: &str, replacement: &str, all: bool) -> ReplaceOutcome {
        self.calls
            .push(format!("replace {tab} {query:?} {replacement:?} all={all}"));
        ReplaceOutcome::Replaced(if all { 5 } else { 2 })
    }
    fn close(&mut self, tab: &str) {
        self.calls.push(format!("close {tab}"));
        self.results.remove(tab);
    }
    fn replaces(&self) -> bool {
        true
    }
    fn result(&self, tab: &str) -> Option<(usize, usize)> {
        self.results.get(tab).copied()
    }
}

/// The find bar of a window: the find state of each tab, and the replace field, the note and the time of the last
/// Enter key of the panel that shows.
#[derive(Clone, Default)]
pub struct FindBar {
    tabs: HashMap<String, FindModel>,
    pub replacement: rune::TextEdit,
    note: Option<(String, bool, Instant)>,
    enter_ms: u64,
    /// The hover state of the buttons: previous, next, done, replace, all.
    lit: [Lit; 5],
}

impl FindBar {
    /// The find state of `tab`, with the last answer of `host` to its search.
    pub fn model(&self, host: &dyn FindHost, tab: &str) -> FindModel {
        let mut model = self.tabs.get(tab).cloned().unwrap_or_default();
        (model.count, model.active) = host
            .result(tab)
            .map_or((None, 0), |(count, active)| (Some(count), active));
        model
    }

    pub fn model_mut(&mut self, tab: &str) -> &mut FindModel {
        self.tabs.entry(tab.to_owned()).or_default()
    }

    /// `openFind` (`actions.ts:14-17`) and the focus request it makes (`FindBar.tsx:40-48`): focus the field,
    /// select the whole query, and search again when a query is set.
    pub fn open(&mut self, host: &mut dyn FindHost, tab: &str, replace: bool) {
        let model = self.model_mut(tab);
        model.open = true;
        model.replace |= replace;
        model.query.focused = true;
        model.query.set_selection(0, model.query.text.len());
        if !model.query.text.is_empty() {
            self.run(host, tab, false, false);
        }
    }

    /// `run` (`FindBar.tsx:52-56`): search the query; `again` steps to the next match, or to the one before it when
    /// `backward`. An empty query clears the count and the active match.
    pub fn run(&mut self, host: &mut dyn FindHost, tab: &str, backward: bool, again: bool) {
        let query = self.model_mut(tab).query.text.clone();
        host.find(tab, &query, !backward, again);
    }

    /// `replace` (`FindBar.tsx:65-71`): replace one or all matches, show the note, and search again without a
    /// step.
    pub fn replace(&mut self, host: &mut dyn FindHost, tab: &str, all: bool) {
        let query = self.model_mut(tab).query.text.clone();
        if query.is_empty() {
            return;
        }
        let outcome = host.replace(tab, &query, &self.replacement.text, all);
        if let Some((text, error)) = replace_outcome_note(outcome, all) {
            self.note = Some((text, error, Instant::now() + NOTE));
        }
        if outcome != ReplaceOutcome::NotInField {
            self.run(host, tab, false, false);
        }
    }

    /// `closeFind` (`actions.ts`): the panel goes, with its count, replace field and note.
    pub fn close(&mut self, host: &mut dyn FindHost, tab: &str) {
        host.close(tab);
        self.model_mut(tab).open = false;
        self.replacement = rune::TextEdit::default();
        self.note = None;
    }

    /// The note of the last replace, while it shows.
    fn note(&self) -> Option<(&str, bool)> {
        self.note
            .as_ref()
            .filter(|(_, _, until)| Instant::now() < *until)
            .map(|(text, error, _)| (text.as_str(), *error))
    }
}

/// `FindBar.tsx:68-69`: the note after a replace, as `(text, error)`. A single replace that found matches
/// shows no note.
pub fn replace_outcome_note(outcome: ReplaceOutcome, all: bool) -> Option<(String, bool)> {
    match outcome {
        ReplaceOutcome::NotInField => Some(("Not in a text field".to_owned(), true)),
        ReplaceOutcome::Replaced(0) => Some(("No matches".to_owned(), true)),
        ReplaceOutcome::Replaced(count) if all => Some((format!("{count} replaced"), false)),
        ReplaceOutcome::Replaced(_) => None,
    }
}

/// `submitRepeatsKey` (`actions.ts:10`): whether a submit at `now_ms` is the Enter key press at `key_ms`.
pub fn submit_repeats(key_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(key_ms) < SUBMIT_AFTER_KEY_MS
}

/// `withShortcut` (`commandShortcuts.ts:110`): the title, then the shortcut of the entry `entry` of the entry table
/// in macOS glyphs, as "Next (⌘G)". The title alone when the table has no shortcut for the entry.
pub fn with_shortcut(title: &str, entry: &str) -> String {
    let hint = table()
        .into_iter()
        .find(|candidate| candidate.title == entry)
        .and_then(|found| found.shortcut)
        .and_then(Chord::parse)
        .map(chord_glyphs);
    match hint {
        Some(hint) => format!("{title} ({hint})"),
        None => title.to_owned(),
    }
}

/// A chord in the glyphs of a macOS menu, in the order of AppKit: ⌃ ⌥ ⇧ ⌘, then the key.
fn chord_glyphs(chord: Chord) -> String {
    let held = chord.modifiers;
    [
        (held.control, '⌃'),
        (held.option, '⌥'),
        (held.shift, '⇧'),
        (held.command, '⌘'),
    ]
    .into_iter()
    .filter_map(|(on, glyph)| on.then_some(glyph))
    .chain(chord.key.to_uppercase())
    .collect()
}

/// The tab that the bar searches: the active tab of the tab provider, when it shows a page (`FindBar.tsx:17`).
pub fn page_tab(ui: &Ui) -> Option<String> {
    ui.providers
        .tabs()
        .tabs()
        .into_iter()
        .find(|tab| tab.active && !tab.url.is_empty())
        .map(|tab| tab.row.id)
}

/// Run `act` on the find bar of the window, with the window's page search.
fn with_bar<S: Host>(state: &mut S, act: impl FnOnce(&mut FindBar, &mut dyn FindHost)) {
    let ui = state.ui_mut();
    act(&mut ui.find, &mut *ui.providers.find().borrow_mut());
}

/// Close the bar of `tab` and take its route off the overlay layer.
fn close<S: Host>(state: &mut S, tab: &str) {
    with_bar(state, |bar, host| bar.close(host, tab));
    state
        .ui_mut()
        .overlays
        .retain(|route| *route != Route::Find);
}

/// The window clock in milliseconds, for the repeat guard of a submit.
fn clock_ms(tx: &Tx) -> u64 {
    (tx.clock() * 1000.0) as u64
}

/// `FindBar` (`FindBar.tsx:16-21`): the panel of the active tab, keyed by the tab, so a tab switch starts it again.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let Some(tab) = page_tab(state.ui()) else {
        return el();
    };
    let bar = &state.ui().find;
    let model = bar.model(&*state.ui().providers.find().borrow(), &tab);
    if !model.open {
        return el();
    }
    let mut panel = col()
        .key(format!("find-{tab}"))
        .w(FIND_WIDTH)
        .child(query_row::<S>(&tab, bar, &model));
    if model.replace && state.ui().providers.find().borrow().replaces() {
        panel = panel
            .child(Divider::new().thick().build())
            .child(replace_row::<S>(&tab, bar, &model));
    }
    // `FindBar.tsx:75-83`: top `space.ml`, right `space.l`; opacity 0 → 1 and translateY −6 → 0 as it appears.
    el().key("find").w_full().h_full().child(
        panel
            .pin(None, Some(space::ML), Some(space::L), None)
            .transition(find_appear()),
    )
}

/// A field of the bar in the title type, with the theme's placeholder and selection colours and no focus ring.
fn field(edit: &rune::TextEdit, placeholder: &str) -> El {
    let roles = &use_theme().roles;
    text_input(edit, font(TypeSize::Title))
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(roles.text_primary)
        .placeholder(placeholder, roles.placeholder)
        .caret(roles.text_primary, roles.selection)
        .no_focus_ring()
}

/// A row's leading symbol in its 16 pt box, with the gap after it (`FindBar.tsx:86`, `:136`).
fn row_icon(name: &str, size: f32) -> El {
    let ink = use_theme().roles.text_secondary;
    el().size(ICON_BOX, ICON_BOX)
        .mr(space::XS)
        .center()
        .child(symbol(name, size, WeightName::Regular, ink))
}

/// A number of the count, tabular (`FindBar.tsx:119-125`).
fn count_text(value: usize, secondary: bool) -> El {
    let roles = &use_theme().roles;
    let mut style = font(TypeSize::Small);
    style.features = TABULAR_NUMS;
    let ink = if secondary {
        roles.text_secondary
    } else {
        roles.text_primary
    };
    text(value.to_string()).font(style).color(ink)
}

/// The query row (`FindBar.tsx:85-132`): the magnifier, the field, and "No results" or the count.
fn query_row<S: Host>(tab: &str, bar: &FindBar, model: &FindModel) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let (previous, next, done) = (tab.to_owned(), tab.to_owned(), tab.to_owned());
    let on_change = tab.to_owned();
    let on_key = tab.to_owned();
    let on_submit = tab.to_owned();
    let edit_tab = tab.to_owned();
    let query = field(&model.query, "Find on Page")
        .key("find-query")
        .label("Find on Page")
        .on_edit(edit_access(move |state: &mut S| {
            &mut state.ui_mut().find.model_mut(&edit_tab).query
        }))
        .on_input_change(move |state: &mut S, _| {
            with_bar(state, |bar, host| bar.run(host, &on_change, false, false));
        })
        .on_input_key(move |state: &mut S, key: &KeyEvent, tx| match key.key {
            Key::Escape => {
                close(state, &on_key);
                true
            }
            Key::Enter if !key.mods.ctrl && !key.mods.cmd => {
                let now = clock_ms(tx);
                with_bar(state, |bar, host| {
                    bar.enter_ms = now;
                    bar.run(host, &on_key, key.mods.shift, true);
                });
                true
            }
            // `FindBar.tsx:106`: Ctrl+Enter and ⌘Enter do nothing.
            Key::Enter => true,
            _ => false,
        })
        .on_submit(move |state: &mut S, tx| {
            let now = clock_ms(tx);
            with_bar(state, |bar, host| {
                if !submit_repeats(bar.enter_ms, now) {
                    bar.run(host, &on_submit, false, true);
                }
            });
        });
    let mut line = row()
        .h(QUERY_ROW)
        .center_y()
        .pl(space::L)
        .pr(space::XS)
        .gap(space::XXS)
        .child(row_icon("magnifyingglass", 13.0))
        .child(query);
    if model.none() {
        line = line.child(
            text("No results")
                .font(font(TypeSize::Small))
                .color(roles.destructive)
                .mr(space::S),
        );
    } else if model.shows_count() {
        line = line.child(
            row()
                .center_y()
                .gap(space::S)
                .mr(space::S)
                .child(count_text(model.active, false))
                .child(Divider::new().vertical().thick().length(12.0).build())
                .child(count_text(model.count.unwrap_or(0), true)),
        );
    }
    let step = |icon, title: &str, entry, lit, tab: String, backward| {
        IconButton::new(icon)
            .size(IconSize::L)
            .disabled(model.count.unwrap_or(0) == 0)
            .tooltip(with_shortcut(title, entry))
            .build(
                &theme,
                lit,
                move |state: &mut S, _| {
                    with_bar(state, |bar, host| bar.run(host, &tab, backward, true))
                },
                None,
            )
    };
    line.child(step(
        "chevron.up",
        "Previous",
        "Find Previous",
        &bar.lit[0],
        previous,
        true,
    ))
    .child(step(
        "chevron.down",
        "Next",
        "Find Next",
        &bar.lit[1],
        next,
        false,
    ))
    .child(
        Divider::new()
            .vertical()
            .thick()
            .length(18.0)
            .build()
            .mx(space::XS),
    )
    .child(
        IconButton::new("xmark")
            .size(IconSize::L)
            .tooltip("Done (Esc)")
            .build(
                &theme,
                &bar.lit[2],
                move |state: &mut S, _| close(state, &done),
                None,
            ),
    )
}

/// The replace row (`FindBar.tsx:135-156`): the swap symbol, the field, and the note.
fn replace_row<S: Host>(tab: &str, bar: &FindBar, model: &FindModel) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let on_key = tab.to_owned();
    let on_submit = tab.to_owned();
    let replacement = field(&bar.replacement, "Replace")
        .key("find-replace")
        .label("Replace")
        .on_edit(edit_access(|state: &mut S| {
            &mut state.ui_mut().find.replacement
        }))
        .on_input_key(move |state: &mut S, key: &KeyEvent, _| {
            let escape = key.key == Key::Escape;
            if escape {
                close(state, &on_key);
            }
            escape
        })
        .on_submit(move |state: &mut S, tx| {
            with_bar(state, |bar, host| bar.replace(host, &on_submit, false));
            tx.wake_after(NOTE);
        });
    let mut line = row()
        .h(REPLACE_ROW)
        .center_y()
        .pl(space::L)
        .pr(space::S)
        .gap(space::XS)
        .child(row_icon("arrow.triangle.swap", 12.0))
        .child(replacement);
    if let Some((note, error)) = bar.note() {
        let ink = if error {
            roles.destructive
        } else {
            roles.text_secondary
        };
        line = line.child(
            text(note)
                .font(font(TypeSize::Small))
                .color(ink)
                .mr(space::XXS),
        );
    }
    let empty = model.query.text.is_empty();
    let button = |title: &'static str, lit, tab: String, all| {
        TextButton::new(title)
            .look(TextLook::Toolbar)
            .disabled(empty)
            .build(&theme, lit, move |state: &mut S| {
                with_bar(state, |bar, host| bar.replace(host, &tab, all));
            })
    };
    line.child(button("Replace", &bar.lit[3], tab.to_owned(), false))
        .child(button("All", &bar.lit[4], tab.to_owned(), true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Modifiers;

    #[test]
    fn replace_notes() {
        let note = |outcome, all| replace_outcome_note(outcome, all);
        assert_eq!(
            note(ReplaceOutcome::NotInField, false),
            Some(("Not in a text field".to_owned(), true))
        );
        assert_eq!(
            note(ReplaceOutcome::Replaced(0), true),
            Some(("No matches".to_owned(), true))
        );
        assert_eq!(
            note(ReplaceOutcome::Replaced(5), true),
            Some(("5 replaced".to_owned(), false))
        );
        assert_eq!(note(ReplaceOutcome::Replaced(2), false), None);
    }

    #[test]
    fn submit_window() {
        assert!(submit_repeats(1000, 1249));
        assert!(!submit_repeats(1000, 1250));
        assert!(!submit_repeats(1000, 5000));
    }

    #[test]
    fn shortcut_glyphs() {
        let chord = |shift, key| Chord {
            modifiers: Modifiers {
                shift,
                ..Modifiers::COMMAND
            },
            key,
        };
        assert_eq!(chord_glyphs(chord(true, 'g')), "⇧⌘G");
        assert_eq!(chord_glyphs(chord(false, 'f')), "⌘F");
        assert_eq!(with_shortcut("Find", "Find…"), "Find (⌘F)");
        assert_eq!(with_shortcut("Done", "No such entry"), "Done");
    }

    /// Typing, Enter, a replace and a close drive the page search in Ardia's order; the count is the page's answer.
    #[test]
    fn find_flow() {
        let mut host = RecordingHost::default();
        let mut bar = FindBar::default();
        bar.open(&mut host, "t", false);
        assert!(bar.model(&host, "t").open && bar.model(&host, "t").query.focused);
        bar.model_mut("t").query = rune::TextEdit::new("cat");
        bar.run(&mut host, "t", false, false);
        assert_eq!(
            bar.model(&host, "t").count,
            None,
            "no count until the page answers"
        );
        host.set_result("t", 3, 1);
        let found = bar.model(&host, "t");
        assert_eq!((found.count, found.active), (Some(3), 1));
        bar.run(&mut host, "t", true, true);
        bar.replacement = rune::TextEdit::new("dog");
        bar.replace(&mut host, "t", true);
        assert_eq!(bar.note(), Some(("5 replaced", false)));
        bar.model_mut("t").query = rune::TextEdit::default();
        bar.run(&mut host, "t", false, false);
        let cleared = bar.model(&host, "t");
        assert_eq!((cleared.count, cleared.active), (None, 0));
        host.set_result("t", 2, 2);
        bar.close(&mut host, "t");
        let closed = bar.model(&host, "t");
        assert!(!closed.open && closed.count.is_none() && bar.note().is_none());
        assert_eq!(
            host.calls,
            [
                "find t \"cat\" forward=true again=false",
                "find t \"cat\" forward=false again=true",
                "replace t \"cat\" \"dog\" all=true",
                "find t \"cat\" forward=true again=false",
                "find t \"\" forward=true again=false",
                "close t",
            ]
        );
    }
}
