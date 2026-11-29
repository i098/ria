// Ported from ardia apps/browser/src/components/pages/HistoryPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HistoryPage` (`HistoryPage.tsx`): the header with the search and the selection actions, the list or its empty
//! state, the list keys, the row menu and the confirmation of a bulk removal. `openHistoryRowMenu`
//! (`state/history/historyMenus.ts:24-33`) is ported here, beside its only caller.
//!
//! Changes from Ardia:
//! - The query, the selection and the pending confirmation are the window's [`HistoryUi`], not React state.
//! - Each `useEffect` is a hidden element whose key holds what the effect depends on: Rune reports the layout of a
//!   new element once, so its `on_layout_tx` handler runs once each time that value changes.
//! - The confirmation is a sheet of the page, not the app's confirm dialog, and the clear-data dialog is the
//!   `Route::ClearDataDialog` overlay of the window.
//! - The page shows the placeholder History tab (`PLACEHOLDER_TAB`).
//!   shortcut: one History tab per window; take the tab id from the shell when it draws a page per tab.
//! - The menu has no Option-held rows: `rune::PopupItem` has no alternate, so Copy as Markdown is left out.
//!   shortcut: add the Markdown copy when the native menu takes alternate rows.
//! - `noteHistoryRowsRemoved` and `consentToken` (telemetry) are not here: Ria has no telemetry.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use ria_core::url::clean_url::{clean_url, markdown_link};
use ria_state::bookmarks::OpenMode;
use ria_state::browser::HistoryEntry;
use rune::{Cx, El, Key, KeyEvent, PopupAnchor, PopupItem, PopupMenu, TextEdit, Tx, col, el};

use super::history_layout::{
    Layout, RowSelection, all_rows, layout_history, moved_cursor, shown_rows, toggled_cursor,
    toggled_row, without_rows,
};
use super::history_list::{LIST_KEY, history_list};
use super::history_row::{Actions, row_key};
use super::source::{HistoryAction, with_source};
use crate::host::Host;
use crate::menus::history::{
    CONFIRM_BUTTON, CONFIRM_MESSAGE, CONFIRM_TITLE, history_row_menu_items,
};
use crate::pages::layout::source::PLACEHOLDER_TAB;
use crate::pages::layout::{
    PageHeader, host_label, internal_page_source, internal_query, local_clock, search_key,
};
use crate::route::Route;
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::{Text, empty_state};
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::use_theme;

const TITLE: &str = "History";

/// The state of the History page in a window.
#[derive(Clone, Default)]
pub struct HistoryUi {
    /// The search query (`query`).
    pub query: TextEdit,
    pub selection: RowSelection,
    /// The URLs a removal waits to remove until the user confirms it (`confirmRemoveSelected`).
    pub confirm: Option<Vec<String>>,
}

/// The tab of the page and what the sources say about it.
struct Page {
    window_id: String,
    profile_id: String,
    initial_query: String,
    /// `activeHere`: the tab is the active tab of its window.
    active: bool,
}

fn page() -> Page {
    let source = internal_page_source();
    let window_id = source.window_id(PLACEHOLDER_TAB);
    let active = with_source(|h| h.active_tab(&window_id)).as_deref() == Some(PLACEHOLDER_TAB);
    Page {
        profile_id: source.profile_id(PLACEHOLDER_TAB),
        initial_query: internal_query(&source.tab_destination(PLACEHOLDER_TAB)),
        window_id,
        active,
    }
}

/// `layoutHistory(history, query)` for the state's query.
fn layout_of<S: Host>(s: &S, profile_id: &str) -> Layout {
    let visits = with_source(|h| h.visits(profile_id));
    layout_history(&visits, &s.ui().history.query.text, &*local_clock())
}

fn urls_of<S: Host>(s: &S) -> Vec<String> {
    layout_of(s, &page().profile_id).urls()
}

fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A `useEffect`: `run` runs once each time an element keyed `key` mounts.
fn effect<S: Host>(key: String, run: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    el().key(key)
        .w(0.0)
        .h(0.0)
        .pin(Some(0.0), Some(0.0), None, None)
        .on_layout_tx(move |s: &mut S, _, tx| run(s, tx))
}

/// `toggle` (`HistoryPage.tsx:56`).
pub fn toggle<S: Host>(s: &mut S, url: &str, shift: bool) {
    let urls = urls_of(s);
    let history = &mut s.ui_mut().history;
    history.selection = toggled_row(&urls, &history.selection, url, shift);
}

/// `openUrl` / `openLinks` from the page's window.
pub fn open_urls<S: Host>(_: &mut S, urls: Vec<String>, mode: OpenMode) {
    let window_id = page().window_id;
    with_source(|h| {
        h.apply(HistoryAction::Open {
            urls,
            window_id,
            mode,
        })
    });
}

/// `remove` (`HistoryPage.tsx:58-62`).
fn remove<S: Host>(s: &mut S, urls: Vec<String>) {
    let profile_id = page().profile_id;
    let history = &mut s.ui_mut().history;
    history.selection = without_rows(&history.selection, &urls);
    with_source(|h| h.apply(HistoryAction::Remove { profile_id, urls }));
}

/// `deleteSelected` (`HistoryPage.tsx:65-73`): the removal waits for the confirmation.
fn delete_selected<S: Host>(s: &mut S) {
    let history = &mut s.ui_mut().history;
    if !history.selection.selected.is_empty() {
        history.confirm = Some(history.selection.selected.iter().cloned().collect());
    }
}

fn clear_selection<S: Host>(s: &mut S) {
    s.ui_mut().history.selection.selected.clear();
}

/// The cursor row comes into view.
fn reveal(selection: &RowSelection, tx: &mut Tx) {
    if let Some(cursor) = &selection.cursor {
        tx.scroll_into_view(row_key(cursor));
    }
}

/// `enterList` (`HistoryPage.tsx:74-78`): Arrow Down in the search focuses the list on its first row.
fn enter_list<S: Host>(s: &mut S, step: i8, tx: &mut Tx) {
    let urls = urls_of(s);
    if step != 1 || urls.is_empty() {
        return;
    }
    tx.focus(LIST_KEY, false);
    let history = &mut s.ui_mut().history;
    let from = RowSelection {
        cursor: None,
        ..history.selection.clone()
    };
    history.selection = moved_cursor(&urls, &from, 1, false);
    reveal(&history.selection, tx);
}

/// `onListKey` (`HistoryPage.tsx:79-87`): `LIST_KEYS`, and Escape while rows are selected.
pub fn list_key<S: Host>(s: &mut S, key: &KeyEvent, tx: &mut Tx) -> bool {
    match key.key {
        Key::Backspace | Key::Delete => {
            delete_selected(s);
            return true;
        }
        Key::Escape if !s.ui().history.selection.selected.is_empty() => {
            clear_selection(s);
            return true;
        }
        _ => {}
    }
    let urls = urls_of(s);
    let history = &mut s.ui_mut().history;
    let selection = &history.selection;
    history.selection = match &key.key {
        Key::Down | Key::Up => {
            let step = if key.key == Key::Down { 1 } else { -1 };
            let moved = moved_cursor(&urls, selection, step, key.mods.shift);
            reveal(&moved, tx);
            moved
        }
        Key::Text(t) if t == " " && !key.mods.cmd => toggled_cursor(&urls, selection),
        _ if key.is_command('a') => all_rows(&urls, selection),
        _ => return false,
    };
    true
}

/// `openHistoryRowMenu` (`historyMenus.ts:24-33`) for the row of `url`: the menu acts on the selection when the
/// row is in a selection of two or more (`menuTargets`, `HistoryPage.tsx:63-67`).
pub fn open_row_menu<S: Host>(s: &mut S, url: &str, anchor: PopupAnchor, tx: &mut Tx) {
    let layout = layout_of(s, &page().profile_id);
    let chosen = &s.ui().history.selection.selected;
    let entries: Vec<HistoryEntry> = if chosen.len() < 2 || !chosen.contains(url) {
        layout
            .rows
            .iter()
            .find(|r| r.entry.url == url)
            .map(|r| r.entry.clone())
            .into_iter()
            .collect()
    } else {
        layout
            .rows
            .iter()
            .filter(|r| chosen.contains(&r.entry.url))
            .map(|r| r.entry.clone())
            .collect()
    };
    if entries.is_empty() {
        return;
    }
    let mut menu = PopupMenu::new();
    for item in history_row_menu_items(entries.len())
        .into_iter()
        .filter(|i| !i.alternate)
    {
        menu = if item.separator {
            menu.separator()
        } else {
            let mut row = PopupItem::new(item.id, item.title).enabled(item.enabled);
            if let Some(symbol) = item.symbol {
                row = row.symbol(symbol);
            }
            menu.item(row)
        };
    }
    tx.popup_menu(menu, anchor, move |s: &mut S, picked, tx| {
        if let Some(choice) = picked {
            run_choice(s, choice, entries, tx);
        }
    });
}

/// The open choices of `runLinkChoice` (`OPEN_ONE_MODES`, `OPEN_ALL_MODES`, `linkMenus.ts:38-41`): the mode, and
/// whether the choice opens every link.
fn open_choice(choice: &str) -> Option<(OpenMode, bool)> {
    Some(match choice {
        "tab" => (OpenMode::Foreground, false),
        "window" => (OpenMode::Window, false),
        "incognito" => (OpenMode::Incognito, false),
        "split" => (OpenMode::Split, false),
        "openAll" => (OpenMode::Background, true),
        "openAllWindow" => (OpenMode::Window, true),
        "openAllIncognito" => (OpenMode::Incognito, true),
        _ => return None,
    })
}

/// `copyLinks` (`linkMenus.ts:61-65`).
fn copy_text(entries: &[HistoryEntry], markdown: bool) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|e| {
            if !markdown {
                return clean_url(&e.url);
            }
            let title = if e.title.is_empty() { &e.url } else { &e.title };
            markdown_link(title, &e.url)
        })
        .collect();
    if markdown && lines.len() > 1 {
        let items: Vec<String> = lines.iter().map(|l| format!("- {l}")).collect();
        return items.join("\n");
    }
    lines.join("\n")
}

/// `runLinkChoice` (`linkMenus.ts:43-59`), then More from This Site and Remove (`historyMenus.ts:28-32`).
fn run_choice<S: Host>(s: &mut S, choice: &str, entries: Vec<HistoryEntry>, tx: &mut Tx) {
    let urls: Vec<String> = entries.iter().map(|e| e.url.clone()).collect();
    if let Some((mode, all)) = open_choice(choice) {
        let urls = if all { urls } else { urls[..1].to_vec() };
        return open_urls(s, urls, mode);
    }
    match choice {
        "copy" | "copyMarkdown" => tx.copy(copy_text(&entries, choice == "copyMarkdown")),
        // `moreFromSite` (`HistoryPage.tsx:57`).
        "more" => s.ui_mut().history.query = TextEdit::new(host_label(&urls[0])),
        "remove" if urls.len() > 1 => s.ui_mut().history.confirm = Some(urls),
        "remove" => remove(s, urls),
        _ => {}
    }
}

/// `confirmRemoveSelected` (`historyMenus.ts:3-12`): the sheet that asks before `urls` go.
fn confirm<S: Host>(count: usize) -> El {
    let theme = use_theme();
    let answer = |yes: bool| {
        move |s: &mut S| {
            if let Some(urls) = s.ui_mut().history.confirm.take()
                && yes
            {
                remove(s, urls);
            }
        }
    };
    Dialog::<S>::new(SheetSize::Xs)
        .on_dismiss(|s: &mut S, _| s.ui_mut().history.confirm = None)
        .build("history-confirm", || {
            col()
                .w_full()
                .child(dialog_title(
                    CONFIRM_TITLE,
                    None,
                    Some(Subtitle::Text(format!("{CONFIRM_MESSAGE} ({count} pages)"))),
                ))
                .child(dialog_actions(
                    None,
                    None,
                    vec![
                        Push::new("Cancel").build(&theme, answer(false)),
                        Push::new(CONFIRM_BUTTON)
                            .kind(PushKind::Destructive)
                            .build(&theme, answer(true)),
                    ],
                ))
        })
}

/// The header actions (`HistoryPage.tsx:88-105`): the selected count with Cancel and Delete, or Clear Browsing
/// Data….
fn header_actions<S: Host>(selected: usize) -> Vec<El> {
    let theme = use_theme();
    if selected == 0 {
        return vec![
            Push::new("Clear Browsing Data…").build(&theme, |s: &mut S| {
                s.ui_mut().open(Route::ClearDataDialog);
            }),
        ];
    }
    vec![
        Text::new(format!("{selected} selected"))
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build(),
        Push::new("Cancel").build(&theme, clear_selection::<S>),
        Push::new("Delete")
            .kind(PushKind::Primary)
            .build(&theme, delete_selected::<S>),
    ]
}

/// The list, or the empty state that tells empty history from an empty search (`HistoryPage.tsx:114-117`).
fn body<S: Host>(layout: Rc<Layout>, query: &str, profile_id: String) -> El {
    if layout.rows.is_empty() {
        let title = if query.is_empty() {
            "Your browsing history appears here"
        } else {
            "No search results found"
        };
        return col()
            .w_full()
            .grow(1.0)
            .child(empty_state("clock", title, None));
    }
    let actions = Actions {
        toggle: toggle::<S>,
        open: open_urls::<S>,
        menu: open_row_menu::<S>,
        key: list_key::<S>,
    };
    history_list(layout, use_theme(), profile_id, actions)
}

/// The effects of the page (`HistoryPage.tsx:30-54`).
fn effects<S: Host>(page: &Page, urls: &[String]) -> Vec<El> {
    // `useEffect(() => setQuery(initialQuery), [initialQuery])` (`HistoryPage.tsx:49`).
    let initial = page.initial_query.clone();
    let mut out = vec![
        effect(
            format!("history-initial-{:016x}", hash_of(&initial)),
            move |s: &mut S, _| s.ui_mut().history.query = TextEdit::new(initial.clone()),
        ),
        // `useEffect(() => setSelection(shownRows(urls, prev)), [urls])` (`HistoryPage.tsx:54`).
        effect(
            format!("history-shown-{:016x}", hash_of(urls)),
            |s: &mut S, _| {
                let urls = urls_of(s);
                let history = &mut s.ui_mut().history;
                history.selection = shown_rows(&urls, &history.selection);
            },
        ),
    ];
    if !page.active {
        return out;
    }
    // The search-focus request of the active tab (`HistoryPage.tsx:39-47`).
    if with_source(|h| h.search_focus_request()).as_deref() == Some(PLACEHOLDER_TAB) {
        out.push(effect("history-focus".into(), |s: &mut S, tx| {
            with_source(|h| h.apply(HistoryAction::TakeSearchFocusRequest));
            tx.focus(search_key(TITLE), true);
            let query = &mut s.ui_mut().history.query;
            query.set_selection(0, query.text.len());
        }));
    }
    // The clear-data request of the active tab's window (`HistoryPage.tsx:30-38`).
    if with_source(|h| h.clear_data_request()).as_deref() == Some(page.window_id.as_str()) {
        out.push(effect("history-clear".into(), |s: &mut S, _| {
            with_source(|h| h.apply(HistoryAction::RequestClearData(None)));
            s.ui_mut().open(Route::ClearDataDialog);
        }));
    }
    out
}

/// `HistoryPage` (`HistoryPage.tsx:21-133`).
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let page = page();
    let ui = &state.ui().history;
    let layout = Rc::new(layout_of(state, &page.profile_id));
    let urls = layout.urls();
    let selected = shown_rows(&urls, &ui.selection).selected.len();
    let header = PageHeader::new(TITLE, &ui.query, |s: &mut S| &mut s.ui_mut().history.query)
        .actions(header_actions::<S>(selected))
        .on_arrow(enter_list::<S>)
        .build();
    let root = col()
        .key("history-page")
        .w_full()
        .h_full()
        .fill(use_theme().card)
        .child(header)
        .child(body::<S>(
            Rc::clone(&layout),
            &ui.query.text,
            page.profile_id.clone(),
        ))
        .children(effects::<S>(&page, &urls));
    match &ui.confirm {
        Some(urls) => root.child(confirm::<S>(urls.len())),
        None => root,
    }
}
