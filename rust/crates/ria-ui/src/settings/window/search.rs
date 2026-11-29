// Ported from ardia apps/browser/src/components/settings/SettingsSearch.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The search field of the Settings sidebar and its result list: the command key rows first, then the settings.
//!
//! Changes from Ardia:
//! - The field's text is [`super::SettingsUi::field`], a `rune::TextEdit`. [`sync_query`] copies it into the search
//!   state, as `onChangeText={setSettingsQuery}` does; every handler and the poll call it first.
//! - The `useEffect` timers (preview, key-search settle, empty note, keyboard scroll) run in [`super::window::poll`]
//!   or in the handler that moves the selection.
//! - The rows and the result list report their laid-out rects to [`ROWS`] and [`LIST`], which stand in for
//!   `onLayout` and `onScroll`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::Arc;

use rune::{El, ScrollPos, ScrollSpec, Span, Tx, col, rich, row};

use super::SettingsUi;
use super::placeholder::{MenuCommand, Via, placeholder_menu_commands};
use super::result_layout::{
    RESULT_GAP, RESULT_MIN_HEIGHT, RESULTS_BOTTOM, RESULTS_TOP, scroll_to_show,
};
use super::search_match::{
    LIMIT, Prepared, SearchHit, SearchRange, SettingsMatcher, search, snippet_around,
    split_by_ranges,
};
use super::search_state::{
    Target, move_settings_selection, reveal_command_keys, reveal_setting, select_settings_result,
    set_settings_query,
};
use crate::commands::key_notation::{Shortcut, format_shortcut, parse_shortcut, same_shortcut};
use crate::host::{Host, Ui};
use crate::settings::form::{settings_ink, use_unshown_settings};
use crate::settings::index::{SettingEntry, SettingId, SettingsIndex, SettingsPane, pane_title};
use crate::ui::controls::{FieldKeys, SearchField};
use crate::ui::primitives::{ListRow, SelectedTone, Text, empty_state};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, use_theme};

/// `KEY_SEARCH_SETTLE_MS` (SettingsSearch.tsx:37), in seconds.
pub const KEY_SEARCH_SETTLE: f64 = 1.0;
/// The key of the result list's scroll view.
pub const RESULTS_KEY: &str = "settings-results";

static INDEX: SettingsIndex<SettingsMatcher> = SettingsIndex::new();

thread_local! {
    /// The laid-out `[top, height]` of each result row in window points, by index.
    pub static ROWS: RefCell<Vec<[f32; 2]>> = const { RefCell::new(Vec::new()) };
    /// The result list: its top in window points, its scroll offset and its viewport height.
    pub static LIST: Cell<[f32; 3]> = const { Cell::new([0.0; 3]) };
}

/// `CommandKeyHit` (SettingsSearch.tsx:35): a command bound to the typed keys, and those keys as a menu shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandKeyHit {
    pub item: MenuCommand,
    pub keys: String,
}

/// `parseCombo` (state/commands/comboQuery.ts) for glyph queries such as `⌘T`: a key with at least one modifier.
// shortcut: glyph notation only; word combos ("cmd+t") match nothing until comboQuery.ts is ported.
fn parse_combo(query: &str) -> Option<Shortcut> {
    let text = query.trim();
    if text.is_empty() {
        return None;
    }
    let combo = parse_shortcut(text);
    (!combo.modifiers.is_empty() && combo.key.chars().count() == 1).then_some(combo)
}

/// `useCommandKeyHits` (SettingsSearch.tsx:39-51): the commands bound to the typed combo.
pub fn command_key_hits(query: &str) -> Vec<CommandKeyHit> {
    let Some(combo) = parse_combo(query) else {
        return Vec::new();
    };
    let keys = format_shortcut(&combo);
    placeholder_menu_commands()
        .iter()
        .filter(|c| same_shortcut(&c.keys, &combo))
        .map(|item| CommandKeyHit {
            item: item.clone(),
            keys: keys.clone(),
        })
        .collect()
}

/// `settingsResults` (SettingsSearch.tsx:96-103): the hits of `query` over the shown settings, plus the unshown ones
/// that say what they need.
pub fn settings_results(query: &str, unshown: &BTreeSet<SettingId>) -> Vec<SearchHit> {
    let index: Vec<Arc<Prepared>> = INDEX
        .get()
        .iter()
        .filter(|p| !unshown.contains(&p.entry.id) || p.entry.needs.is_some())
        .cloned()
        .collect();
    search(&index, query, LIMIT)
}

/// The target that the search reveals for an entry.
pub fn target_of(entry: &SettingEntry) -> Target {
    Target {
        id: entry.id,
        pane: entry.pane,
        section: entry.section,
    }
}

/// What the selected row names: the keys of a command row, or the setting of a result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selected {
    Keys(String),
    Setting(Target),
}

/// The selected row of the current query, if any.
pub fn selected(ui: &SettingsUi) -> Option<Selected> {
    let query = &ui.search.query;
    let at = ui.search.selected;
    let keys = command_key_hits(query);
    if let Some(hit) = keys.get(at) {
        return Some(Selected::Keys(hit.keys.clone()));
    }
    let results = settings_results(query, &use_unshown_settings());
    let at = at.checked_sub(keys.len())?;
    results
        .get(at)
        .map(|hit| Selected::Setting(target_of(&hit.entry)))
}

/// `onChangeText={setSettingsQuery}`: the field's text into the search state, when it changed.
pub fn sync_query(ui: &mut SettingsUi) {
    if ui.field.text != ui.search.query {
        let text = ui.field.text.clone();
        set_settings_query(ui, &text);
    }
}

/// Focus the field and select its query (`focusRequest`, SettingsSearch.tsx:59-63).
pub fn focus_field(ui: &mut SettingsUi) {
    super::search_state::focus_settings_search(ui);
    let len = ui.field.text.len();
    ui.field.focused = true;
    ui.field.set_selection(0, len);
}

fn settings<S: Host>(s: &mut S) -> &mut SettingsUi {
    &mut s.ui_mut().settings
}

/// `onSubmit` (SettingsSearch.tsx:72-78): reveal the selected row.
fn submit(ui: &mut SettingsUi) {
    sync_query(ui);
    let at = ui.search.selected;
    let unshown = use_unshown_settings();
    let keys = command_key_hits(&ui.search.query);
    if let Some(hit) = keys.get(at) {
        return reveal_command_keys(ui, &hit.keys, Via::Keyboard, at);
    }
    let results = settings_results(&ui.search.query, &unshown);
    if let Some(hit) = at.checked_sub(keys.len()).and_then(|i| results.get(i)) {
        let unshown = unshown.contains(&hit.entry.id);
        reveal_setting(ui, target_of(&hit.entry), Via::Keyboard, at, unshown);
    }
}

/// `onArrow` (SettingsSearch.tsx:79-82), with the scroll that keeps the row in view (SettingsSearch.tsx:144-152).
fn arrow(ui: &mut SettingsUi, step: i8, tx: &mut Tx) {
    sync_query(ui);
    let count = command_key_hits(&ui.search.query).len()
        + settings_results(&ui.search.query, &use_unshown_settings()).len();
    if count == 0 {
        return;
    }
    move_settings_selection(ui, step.into(), count);
    let at = ui.search.selected;
    let Some([top, height]) = ROWS.with(|r| r.borrow().get(at).copied()) else {
        return;
    };
    let [list_top, offset, viewport] = LIST.get();
    let next = scroll_to_show(top - list_top + offset, height, offset, viewport, at == 0);
    if next != offset {
        tx.scroll_to_instant(RESULTS_KEY, 0.0, next);
    }
}

/// `onEscape` (SettingsSearch.tsx:83-85): an escape with a query clears it.
fn escape(ui: &mut SettingsUi) {
    if !ui.field.text.is_empty() {
        ui.field = rune::TextEdit::new("");
        ui.field.focused = true;
        sync_query(ui);
    }
}

/// `SettingsSearchField` (SettingsSearch.tsx:53-90).
pub fn field<S: Host>(ui: &Ui, theme: &Theme) -> El {
    let keys = FieldKeys {
        submit: Some(Box::new(|s: &mut S, _shift, _tx: &mut Tx| {
            submit(settings(s))
        })),
        escape: Some(Box::new(|s: &mut S, _tx: &mut Tx| escape(settings(s)))),
        arrow: Some(Box::new(|s: &mut S, step, tx: &mut Tx| {
            arrow(settings(s), step, tx)
        })),
        extra: Vec::new(),
    };
    let field = SearchField::new(
        &ui.settings.field,
        |s: &mut S| &mut s.ui_mut().settings.field,
        "Search",
    )
    .keys(keys)
    .build(theme)
    .label("Search settings");
    col().w_full().px(space::ML).pb(space::ML).child(field)
}

/// `SettingsSearchResults` (SettingsSearch.tsx:105-188): the empty state, or the command rows then the result rows.
pub fn results<S: Host>(ui: &SettingsUi) -> El {
    let query = ui.field.text.as_str();
    let unshown = use_unshown_settings();
    let results = settings_results(query, &unshown);
    let key_hits = command_key_hits(query);
    let selected = ui.search.selected;
    if results.is_empty() && key_hits.is_empty() {
        let subtitle = match parse_combo(query) {
            Some(combo) => format!("No command or setting uses {}.", format_shortcut(&combo)),
            None => format!(
                "Nothing matches “{}”. Try a setting's name or a shorter word, like “dark” or “downloads”.",
                query.trim()
            ),
        };
        return col().w_full().grow(1.0).child(empty_state(
            "magnifyingglass",
            "No Results",
            Some(&subtitle),
        ));
    }
    let theme = use_theme();
    let mut list = col()
        .key(RESULTS_KEY)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(space::ML)
        .pt(RESULTS_TOP)
        .pb(RESULTS_BOTTOM)
        .gap(RESULT_GAP)
        .role("listbox")
        .label("Search results")
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_layout_tx(|_s: &mut S, [_, y, _, _], _tx: &mut Tx| {
            LIST.set([y, LIST.get()[1], LIST.get()[2]])
        })
        .on_scroll_offset(|pos: ScrollPos| {
            LIST.set([LIST.get()[0], pos.offset[1], pos.viewport[1]])
        });
    ROWS.with(|r| {
        r.borrow_mut()
            .resize(key_hits.len() + results.len(), [0.0; 2])
    });
    for (rank, hit) in key_hits.iter().enumerate() {
        list = list.child(measured::<S>(
            rank,
            command_key_row::<S>(hit, rank == selected, rank, &theme),
        ));
    }
    for (at, hit) in results.iter().enumerate() {
        let rank = key_hits.len() + at;
        let needs = unshown
            .contains(&hit.entry.id)
            .then(|| hit.entry.needs.clone())
            .flatten();
        list = list.child(measured::<S>(
            rank,
            result_row::<S>(hit, rank == selected, rank, needs, &theme),
        ));
    }
    list
}

fn measured<S: Host>(index: usize, row: El) -> El {
    row.on_layout_tx(move |_s: &mut S, [_, y, _, h], _tx: &mut Tx| {
        ROWS.with(|r| {
            if let Some(slot) = r.borrow_mut().get_mut(index) {
                *slot = [y, h];
            }
        });
    })
}

/// `Marked` (SettingsSearch.tsx:258-271): the text with its matched ranges in bold.
fn marked(
    text: &str,
    ranges: &[SearchRange],
    size: TypeSize,
    lines: usize,
    color: rune::Color,
) -> El {
    let mut spans = Vec::new();
    let mut at = 0;
    for part in split_by_ranges(text, ranges) {
        let end = at + part.text.len();
        if part.highlighted {
            spans.push(Span::new(at, end).weight(700.0));
        }
        at = end;
    }
    rich(text, spans)
        .font(crate::ui::theme::look::font(size))
        .color(color)
        .max_lines(lines)
}

/// The colours of a row: the accent text when selected (SettingsSearch.tsx:194-195).
fn inks(theme: &Theme, selected: bool) -> (rune::Color, rune::Color) {
    if selected {
        (theme.roles.on_accent, settings_ink::on_accent_secondary())
    } else {
        (theme.roles.text_primary, theme.roles.text_secondary)
    }
}

fn list_row(selected: bool, body: El) -> El {
    ListRow::new()
        .selected(selected)
        .tone(SelectedTone::Accent)
        .build(move |_| body)
        .min_h(RESULT_MIN_HEIGHT)
        .role("option")
}

/// `ResultRow` (SettingsSearch.tsx:190-231): the title, then the pane and section, then the matched keyword or
/// description, and what an unshown setting needs.
fn result_row<S: Host>(
    hit: &SearchHit,
    selected: bool,
    rank: usize,
    needs: Option<String>,
    theme: &Theme,
) -> El {
    let entry = Arc::clone(&hit.entry);
    let (primary, secondary) = inks(theme, selected);
    let show_section = entry.section != entry.title && entry.section != entry.pane_title;
    let mut body = col().grow(1.0).py(space::XS).child(marked(
        &entry.title,
        &hit.title,
        TypeSize::Body,
        3,
        primary,
    ));
    let path = if show_section {
        let mut path = format!("{} > ", entry.pane_title);
        let start = path.len();
        path.push_str(entry.section);
        let ranges: Vec<SearchRange> = hit
            .section
            .iter()
            .map(|r| r.start + start..r.end + start)
            .collect();
        marked(&path, &ranges, TypeSize::Caption, 2, secondary)
    } else {
        Text::new(entry.pane_title)
            .size(TypeSize::Caption)
            .lines(2)
            .color(secondary)
            .build()
    };
    body = body.child(path);
    if let Some(note) = &hit.note {
        let keyword = entry.keywords.contains(&note.text);
        let (text, ranges) =
            snippet_around(&note.text, &note.ranges, super::search_match::SNIPPET_ROOM);
        let text = if keyword {
            format!("Matches “{text}”")
        } else {
            text
        };
        let shift = if keyword { "Matches “".len() } else { 0 };
        let ranges: Vec<SearchRange> = ranges
            .iter()
            .map(|r| r.start + shift..r.end + shift)
            .collect();
        body = body.child(marked(&text, &ranges, TypeSize::Caption, 2, secondary));
    }
    if let Some(needs) = &needs {
        body = body.child(
            Text::new(needs.clone())
                .size(TypeSize::Caption)
                .lines(2)
                .color(secondary)
                .build(),
        );
    }
    let unshown = needs.is_some();
    let target = target_of(&entry);
    list_row(selected, body)
        .label(entry.title.clone())
        .on_press_tx(move |s: &mut S, _tx: &mut Tx| {
            let ui = settings(s);
            select_settings_result(ui, rank);
            reveal_setting(ui, target, Via::Click, rank, unshown);
        })
}

/// `CommandKeyRow` (SettingsSearch.tsx:233-254): the command, its keys, and its menu path.
fn command_key_row<S: Host>(hit: &CommandKeyHit, selected: bool, rank: usize, theme: &Theme) -> El {
    let (primary, secondary) = inks(theme, selected);
    let path = std::iter::once(pane_title(SettingsPane::Shortcuts).to_owned())
        .chain(hit.item.path.iter().cloned())
        .collect::<Vec<_>>()
        .join(" > ");
    let keys = hit.keys.clone();
    list_row(
        selected,
        col()
            .grow(1.0)
            .py(space::XS)
            .child(command_key_line(&hit.item.title, &hit.keys, primary))
            .child(
                Text::new(path)
                    .size(TypeSize::Caption)
                    .lines(2)
                    .color(secondary)
                    .build(),
            ),
    )
    .label(format!("{} {}", hit.item.title, hit.keys))
    .on_press_tx(move |s: &mut S, _tx: &mut Tx| {
        let ui = settings(s);
        select_settings_result(ui, rank);
        reveal_command_keys(ui, &keys, Via::Click, rank);
    })
}

/// `CommandKeyLine` (SettingsSearch.tsx:256-265): the title, then ` — ` and the keys in bold, which never shrink.
pub fn command_key_line(title: &str, keys: &str, color: rune::Color) -> El {
    row()
        .w_full()
        .child(Text::new(title).lines(1).color(color).build().shrink(1.0))
        .child(
            Text::new(format!("\u{a0}\u{2014}\u{a0}{keys}"))
                .lines(1)
                .weight(WeightName::Bold)
                .color(color)
                .build()
                .shrink(0.0),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glyph_combo_finds_its_commands_and_a_word_finds_none() {
        assert!(parse_combo("dark").is_none());
        let first = &placeholder_menu_commands()[0];
        let hits = command_key_hits(&format_shortcut(&first.keys));
        assert!(hits.iter().any(|h| h.item == *first));
    }

    #[test]
    fn results_leave_out_unshown_settings_without_needs() {
        let all = settings_results("tabs", &BTreeSet::new());
        let first = all[0].entry.id;
        let hidden = settings_results("tabs", &BTreeSet::from([first]));
        let needs = all[0].entry.needs.is_some();
        assert_eq!(hidden.iter().any(|h| h.entry.id == first), needs);
    }
}
