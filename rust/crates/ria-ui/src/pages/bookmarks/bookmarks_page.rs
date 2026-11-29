// Ported from ardia apps/browser/src/components/pages/BookmarksPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `BookmarksPage` (`BookmarksPage.tsx`): the header with the search and the Organize menu or the selection
//! actions, the folder tree, the card of the open folder or of the search results, the list keys, the drag and
//! drop of rows, and the undo toast. `openOrganizeMenu` and `openBookmarkRowMenu` (`state/bookmarks/
//! bookmarkMenus.ts:23-30,75-103`) are ported here, beside their only caller.
//!
//! Changes from Ardia:
//! - The open folder, the query, the selection, the open tree folders, the drag and the undo are the window's
//!   [`BookmarksPageUi`], not React state.
//! - The open folder falls back to the Bookmarks Bar root when it reads (`current_folder`), and a selection
//!   belongs to the folder and query it was made in, so the effects of `BookmarksPage.tsx:37-41` have no port.
//! - Rune's virtual rows window the list, so `rowWindow` and the scroll state of `BookmarksPage.tsx:67-71` are
//!   not here.
//! - The toast closes when its eight seconds are over: a wake of the frame at that time, and Rune's presence fades
//!   it out (A-023).
//! - The page shows the placeholder tab of the internal pages (`PLACEHOLDER_TAB`).
//!   shortcut: one Bookmarks tab per window; take the tab id from the shell when it draws a page per tab.
//! - The row menu has no Option-held rows: `rune::PopupItem` has no alternate, so Copy as Markdown is left out.
//!   Add to Sidebar as Group and Restore Arc Folders, which need the sidebar store, and Export Bookmarks are logged
//!   as `BookmarksPageAction::Menu`; Restore Arc Folders never shows, as no folder holds Arc data yet.
//! - The confirm that `openLinks` shows past 15 links (`actions.ts:52`) is not here: the open requests are logged.

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_core::url::clean_url::clean_url;
use ria_state::bookmarks::{OpenMode, RemovedBookmarks};
use ria_state::browser::{BookmarkNode, Bookmarks};
use rune::{
    Cx, El, GrowthSpec, Key, KeyEvent, Mods, PopupAnchor, PopupItem, PopupMenu, ScrollSpec, Spring,
    TextEdit, Tx, col, el, row,
};

use super::bookmark_results::{listed_bookmarks, parent_path};
use super::bookmark_row::{Actions, RowContext, bookmark_row, plural, row_key};
use super::drop_targets::{DropTargets, Rect};
use super::source::{BookmarksPageAction, folder_links, with_source};
use crate::bookmarks::bar::source::Roots;
use crate::bookmarks::dialogs::folder_tree::{OnFolder, tree_row};
use crate::bookmarks::dialogs::source::{Form, ancestors, folder_rows, parent_of, title_of};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::menus::bookmarks::{bookmark_row_menu_items, organize_menu_items};
use crate::menus::source::{MenuBookmark, MenuItem};
use crate::pages::layout::source::PLACEHOLDER_TAB;
use crate::pages::layout::tokens::bookmark_list::{
    DROP_LINE, HEADER_HEIGHT, ROW, TREE_ROW, TREE_WIDTH, drop_line_radius,
};
use crate::pages::layout::tokens::pages_colors;
use crate::pages::layout::tokens::undo_toast::VISIBLE_MS;
use crate::pages::layout::{PageHeader, internal_page_source};
use crate::route::Route;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{Lit, Push, PushKind};
use crate::ui::floating::Toast;
use crate::ui::primitives::{Divider, Text, empty_state};
use crate::ui::theme::look::{RadiusName, TypeSize, radius};
use crate::ui::theme::scope::with_theme_override;
use crate::ui::theme::{WeightName, space, use_theme};

const TITLE: &str = "Bookmarks";
/// The key of the focusable list, which takes the list keys.
const LIST_KEY: &str = "bookmarks-list";
const ORGANIZE_KEY: &str = "bookmarks-organize";

/// `ListSelection` (`state/bookmarks/bookmarkList.ts:1`), with the folder and query it was made in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListSelection {
    pub selected: HashSet<String>,
    pub anchor: Option<String>,
    scope: (Option<String>, String),
}

/// The removal that the toast can undo.
#[derive(Clone, Debug)]
pub struct Undo {
    pub removed: RemovedBookmarks,
    pub count: usize,
    pub at: Instant,
    serial: u64,
}

/// A drop target (`Target`, `BookmarksPage.tsx:21`): a folder of the tree, or a row of the list by its id.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Folder(String),
    Row(String),
}

/// Where a drag drops (`Drop`, `BookmarksPage.tsx:22`).
#[derive(Clone, Debug, PartialEq)]
pub enum Drop {
    Into(String),
    At { parent: String, index: usize },
}

/// The rows a drag moves, and its vertical travel.
#[derive(Clone, Debug, PartialEq)]
pub struct RowDrag {
    pub id: String,
    pub ids: Vec<String>,
    pub dy: f32,
}

/// The state of the Bookmarks page in a window.
#[derive(Clone, Default)]
pub struct BookmarksPageUi {
    /// `folderId`; `None` until the user opens a folder.
    pub folder: Option<String>,
    pub query: TextEdit,
    pub selection: ListSelection,
    /// The open folders of the tree; `None` until the user opens or closes one, which shows both roots open.
    pub expanded: Option<BTreeSet<String>>,
    pub undo: Option<Undo>,
    pub drag: Option<RowDrag>,
    pub drop: Option<Drop>,
    pub targets: DropTargets<Target>,
    /// The drawn rectangle of the list viewport: a row is a target only inside it.
    pub list_rect: Rect,
}

/// What the page lists now.
struct Listing {
    bookmarks: Bookmarks,
    roots: Option<Roots>,
    folder: Option<String>,
    query: String,
    ids: Vec<String>,
}

impl Listing {
    fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    fn scope(&self) -> (Option<String>, String) {
        (self.folder.clone(), self.query.clone())
    }

    fn is_folder(&self, id: &str) -> bool {
        matches!(
            self.bookmarks.nodes.get(id),
            Some(BookmarkNode::Folder { .. })
        )
    }
}

/// `folderId`, or the Bookmarks Bar root when it is unset or gone (`BookmarksPage.tsx:37-40`).
fn current_folder(ui: &BookmarksPageUi, b: &Bookmarks, roots: Option<&Roots>) -> Option<String> {
    ui.folder
        .clone()
        .filter(|f| matches!(b.nodes.get(f), Some(BookmarkNode::Folder { .. })))
        .or_else(|| roots.map(|r| r.bar.clone()))
}

fn listing<S: Host>(s: &S) -> Listing {
    let ui = &s.ui().bookmarks_page;
    let (bookmarks, roots) = with_source(|src| (src.bookmarks(), src.roots()));
    let folder = current_folder(ui, &bookmarks, roots.as_ref());
    let query = ui.query.text.clone();
    let ids = listed_bookmarks(&bookmarks, roots.as_ref(), folder.as_deref(), &query);
    Listing {
        bookmarks,
        roots,
        folder,
        query,
        ids,
    }
}

/// `selectedInOrder` (`bookmarkList.ts:22-23`): the selected listed rows, in list order. A selection of another
/// folder or query is empty (`BookmarksPage.tsx:41`).
fn selected_in_order(selection: &ListSelection, l: &Listing) -> Vec<String> {
    if selection.scope != l.scope() {
        return Vec::new();
    }
    l.ids
        .iter()
        .filter(|id| selection.selected.contains(*id))
        .cloned()
        .collect()
}

/// `clickSelection` (`bookmarkList.ts:5-16`).
fn click_selection(
    ids: &[String],
    current: &ListSelection,
    id: &str,
    shift: bool,
    command: bool,
) -> ListSelection {
    let at = |x: &str| ids.iter().position(|i| i == x);
    if shift
        && let Some(anchor) = &current.anchor
        && let (Some(from), Some(to)) = (at(anchor), at(id))
    {
        return ListSelection {
            selected: ids[from.min(to)..=from.max(to)].iter().cloned().collect(),
            anchor: Some(anchor.clone()),
            scope: current.scope.clone(),
        };
    }
    let mut selected = if command {
        current.selected.clone()
    } else {
        HashSet::new()
    };
    if command && selected.contains(id) {
        selected.remove(id);
    } else {
        selected.insert(id.to_owned());
    }
    ListSelection {
        selected,
        anchor: Some(id.to_owned()),
        scope: current.scope.clone(),
    }
}

fn open_urls(urls: Vec<String>, mode: OpenMode) {
    if !urls.is_empty() {
        with_source(|src| src.act(BookmarksPageAction::Open { urls, mode }));
    }
}

/// `onSelect` (`BookmarksPage.tsx:49-52`): the click changes the selection, and the list takes the keys.
fn select<S: Host>(s: &mut S, id: &str, mods: Mods, tx: &mut Tx) {
    let l = listing(s);
    let ui = &mut s.ui_mut().bookmarks_page;
    let mut current = ui.selection.clone();
    if current.scope != l.scope() {
        current = ListSelection {
            scope: l.scope(),
            ..ListSelection::default()
        };
    }
    ui.selection = click_selection(&l.ids, &current, id, mods.shift, mods.cmd);
    tx.focus(LIST_KEY, false);
}

/// `onOpenFolder` (`BookmarksPage.tsx:128-131,187-190`): the search clears and the tree shows the folder.
fn open_folder<S: Host>(s: &mut S, id: &str) {
    let l = listing(s);
    let ui = &mut s.ui_mut().bookmarks_page;
    ui.query = TextEdit::default();
    ui.folder = Some(id.to_owned());
    let expanded = ui
        .expanded
        .get_or_insert_with(|| default_expanded(l.roots.as_ref()));
    expanded.extend(ancestors(&l.bookmarks, id));
}

fn default_expanded(roots: Option<&Roots>) -> BTreeSet<String> {
    roots
        .map(|r| [r.bar.clone(), r.other.clone()].into())
        .unwrap_or_default()
}

/// The double click (`BookmarkRow.tsx:105`).
fn activate<S: Host>(s: &mut S, id: &str) {
    let b = with_source(|src| src.bookmarks());
    match b.nodes.get(id) {
        Some(BookmarkNode::Folder { .. }) => open_folder(s, id),
        Some(BookmarkNode::Url { url, .. }) => open_urls(vec![url.clone()], OpenMode::Current),
        None => {}
    }
}

/// The middle click (`BookmarkRow.tsx:102`).
fn middle<S: Host>(_: &mut S, id: &str) {
    if let Some(BookmarkNode::Url { url, .. }) = with_source(|src| src.bookmarks()).nodes.get(id) {
        open_urls(vec![url.clone()], OpenMode::Background);
    }
}

static UNDO_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `remove` (`BookmarksPage.tsx:54-60`).
fn remove<S: Host>(s: &mut S, doomed: Vec<String>) {
    if doomed.is_empty() {
        return;
    }
    let Some(removed) = with_source(|src| src.act(BookmarksPageAction::Remove { ids: doomed }))
    else {
        return;
    };
    let ui = &mut s.ui_mut().bookmarks_page;
    ui.selection = ListSelection::default();
    ui.undo = Some(Undo {
        count: removed.places.len(),
        removed,
        at: Instant::now(),
        serial: UNDO_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    });
}

/// `undoRemove` (`BookmarksPage.tsx:61-65`).
fn undo_remove<S: Host>(s: &mut S) {
    if let Some(undo) = s.ui_mut().bookmarks_page.undo.take() {
        with_source(|src| src.act(BookmarksPageAction::Restore(undo.removed)));
    }
}

fn remove_selected<S: Host>(s: &mut S) {
    let l = listing(s);
    let doomed = selected_in_order(&s.ui().bookmarks_page.selection, &l);
    remove(s, doomed);
}

/// The list keys (`BookmarksPage.tsx:164-168`).
fn list_key<S: Host>(s: &mut S, key: &KeyEvent, _: &mut Tx) -> bool {
    match key.key {
        Key::Backspace | Key::Delete => remove_selected(s),
        _ if key.is_command('a') => {
            let l = listing(s);
            s.ui_mut().bookmarks_page.selection = ListSelection {
                selected: l.ids.iter().cloned().collect(),
                anchor: l.ids.first().cloned(),
                scope: l.scope(),
            };
        }
        _ => return false,
    }
    true
}

/// `onDragStart` (`BookmarksPage.tsx:79-82`): a selected row drags the selection, another row drags alone.
fn drag_start<S: Host>(s: &mut S, id: &str) {
    let l = listing(s);
    let ui = &mut s.ui_mut().bookmarks_page;
    let selected = selected_in_order(&ui.selection, &l);
    let ids = if selected.iter().any(|x| x == id) {
        selected
    } else {
        vec![id.to_owned()]
    };
    ui.drag = Some(RowDrag {
        id: id.to_owned(),
        ids,
        dy: 0.0,
    });
    ui.targets.measure();
}

/// `dropFor` (`BookmarksPage.tsx:83-91`).
fn drop_for(ui: &BookmarksPageUi, l: &Listing, [x, y]: [f32; 2]) -> Option<Drop> {
    let dragging = &ui.drag.as_ref()?.ids;
    let hit = ui.targets.hit(x, y)?;
    let folder = l.folder.as_ref()?;
    let id = match hit.data {
        Target::Folder(id) => return (!dragging.contains(&id)).then_some(Drop::Into(id)),
        Target::Row(id) => id,
    };
    let [lx, ly, lw, lh] = ui.list_rect;
    let index = l.ids.iter().position(|i| *i == id)?;
    if x < lx || x > lx + lw || y < ly || y > ly + lh {
        return None;
    }
    if l.is_folder(&id) && hit.fraction > 0.25 && hit.fraction < 0.75 && !dragging.contains(&id) {
        return Some(Drop::Into(id));
    }
    if l.searching() {
        return None;
    }
    Some(Drop::At {
        parent: folder.clone(),
        index: if hit.fraction < 0.5 { index } else { index + 1 },
    })
}

/// `onDragMove` (`BookmarksPage.tsx:92-95`).
fn drag_move<S: Host>(s: &mut S, dy: f32, at: [f32; 2]) {
    let l = listing(s);
    let ui = &mut s.ui_mut().bookmarks_page;
    let drop = drop_for(ui, &l, at);
    if let Some(drag) = &mut ui.drag {
        drag.dy = dy;
    }
    ui.drop = drop;
}

/// `onDragEnd` (`BookmarksPage.tsx:96-106`): the moved rows above the insertion point shift it up by one each.
fn drag_end<S: Host>(s: &mut S, at: Option<[f32; 2]>) {
    let l = listing(s);
    let ui = &mut s.ui_mut().bookmarks_page;
    let target = at.and_then(|at| drop_for(ui, &l, at));
    let drag = ui.drag.take();
    ui.drop = None;
    let (Some(target), Some(drag)) = (target, drag) else {
        return;
    };
    let action = match target {
        Drop::Into(parent) => BookmarksPageAction::Move {
            ids: drag.ids,
            parent,
            index: None,
        },
        Drop::At { parent, index } => {
            let above = l.ids[..index.min(l.ids.len())]
                .iter()
                .filter(|id| drag.ids.contains(id))
                .count();
            BookmarksPageAction::Move {
                ids: drag.ids,
                parent,
                index: Some(index - above),
            }
        }
    };
    with_source(|src| src.act(action));
}

fn report_row<S: Host>(s: &mut S, id: &str, rect: Rect) {
    let ui = &mut s.ui_mut().bookmarks_page;
    ui.targets
        .report(format!("row:{id}"), Target::Row(id.to_owned()), rect);
}

/// The rows of a menu, without the Option-held alternates.
fn popup_of(items: Vec<MenuItem>) -> PopupMenu {
    let mut menu = PopupMenu::new();
    for item in items.into_iter().filter(|i| !i.alternate) {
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
    menu
}

/// `openOrganizeMenu` (`bookmarkMenus.ts:23-30`).
fn open_organize_menu<S: Host>(_: &mut S, tx: &mut Tx) {
    tx.popup_menu(
        popup_of(organize_menu_items()),
        ORGANIZE_KEY.to_owned(),
        |s: &mut S, picked, _| {
            let parent = listing(s).folder;
            let editor = |folder| Form::Editor {
                bookmark: None,
                folder,
                parent: parent.clone(),
                index: None,
            };
            match picked {
                Some("bookmark") => crate::bookmarks::dialogs::open(s, editor(false)),
                Some("folder") => crate::bookmarks::dialogs::open(s, editor(true)),
                Some("import") => {
                    s.ui_mut().open(Route::Import);
                }
                Some("export") => {
                    with_source(|src| {
                        src.act(BookmarksPageAction::Menu {
                            choice: "export".into(),
                            ids: Vec::new(),
                        })
                    });
                }
                _ => {}
            }
        },
    );
}

/// `rowMenuTarget` (`bookmarkMenus.ts:57-73`) of one node.
fn menu_bookmark(b: &Bookmarks, id: &str) -> Option<MenuBookmark> {
    Some(match b.nodes.get(id)? {
        BookmarkNode::Url { title, url, .. } => MenuBookmark {
            id: id.to_owned(),
            title: title.clone(),
            url: Some(url.clone()),
            links: 1,
            makes_group: false,
            restores_arc: false,
        },
        BookmarkNode::Folder { title, .. } => {
            let links = folder_links(b, id).len();
            MenuBookmark {
                id: id.to_owned(),
                title: title.clone(),
                url: None,
                links,
                makes_group: links > 0,
                restores_arc: false,
            }
        }
    })
}

/// `linksOf` (`linkMenus.ts`): the links of the nodes, a folder's from every folder below it.
fn links_of(b: &Bookmarks, ids: &[String]) -> Vec<String> {
    ids.iter()
        .flat_map(|id| match b.nodes.get(id) {
            Some(BookmarkNode::Url { url, .. }) => vec![url.clone()],
            _ => folder_links(b, id),
        })
        .collect()
}

/// The open choices of `runLinkChoice` (`linkMenus.ts:38-41`): the mode, and whether the choice opens every link.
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

/// `openBookmarkRowMenu` (`bookmarkMenus.ts:75-103`) for the row of `id`: the menu acts on the selection when the
/// row is in a selection of two or more.
fn open_row_menu<S: Host>(s: &mut S, id: &str, anchor: PopupAnchor, tx: &mut Tx) {
    let l = listing(s);
    let selected = selected_in_order(&s.ui().bookmarks_page.selection, &l);
    let in_selection = selected.iter().any(|x| x == id);
    if !in_selection {
        select(s, id, Mods::default(), tx);
    }
    let rows = if in_selection && selected.len() > 1 {
        selected
    } else {
        vec![id.to_owned()]
    };
    let nodes: Vec<MenuBookmark> = rows
        .iter()
        .filter_map(|r| menu_bookmark(&l.bookmarks, r))
        .collect();
    let refs: Vec<&MenuBookmark> = nodes.iter().collect();
    let items = bookmark_row_menu_items(&refs, l.searching());
    if items.is_empty() {
        return;
    }
    let id = id.to_owned();
    // `onDelete` (`BookmarksPage.tsx:191`).
    let doomed = if in_selection {
        rows.clone()
    } else {
        vec![id.clone()]
    };
    tx.popup_menu(popup_of(items), anchor, move |s: &mut S, picked, tx| {
        if let Some(choice) = picked {
            run_row_choice(s, choice, &id, &rows, doomed, tx);
        }
    });
}

/// `runLinkChoice` (`linkMenus.ts:43-59`): open or copy the links of `rows`. Whether `choice` was one of those.
fn run_link_choice(b: &Bookmarks, choice: &str, rows: &[String], tx: &mut Tx) -> bool {
    let links = links_of(b, rows);
    if let Some((mode, all)) = open_choice(choice) {
        let links = if all {
            links
        } else {
            links.into_iter().take(1).collect()
        };
        open_urls(links, mode);
        return true;
    }
    if choice != "copy" {
        return false;
    }
    // `copyLinks` (`linkMenus.ts:61-65`).
    let lines: Vec<String> = links.iter().map(|u| clean_url(u)).collect();
    tx.copy(lines.join("\n"));
    true
}

/// New Folder… of a row (`bookmarkMenus.ts:94-98`): a folder after the row in its folder.
fn new_folder_after<S: Host>(s: &mut S, b: &Bookmarks, id: &str) {
    let parent = parent_of(b, id);
    let index = parent.as_ref().and_then(|p| {
        crate::bookmarks::bar::source::children_of(b, p)
            .iter()
            .position(|c| c == id)
            .map(|i| i + 1)
    });
    let form = Form::Editor {
        bookmark: None,
        folder: true,
        parent,
        index,
    };
    crate::bookmarks::dialogs::open(s, form);
}

/// The pick of the row menu of `id` (`bookmarkMenus.ts:91-102`).
fn run_row_choice<S: Host>(
    s: &mut S,
    choice: &str,
    id: &str,
    rows: &[String],
    doomed: Vec<String>,
    tx: &mut Tx,
) {
    let b = with_source(|src| src.bookmarks());
    if run_link_choice(&b, choice, rows, tx) {
        return;
    }
    match choice {
        "edit" => {
            let folder = matches!(b.nodes.get(id), Some(BookmarkNode::Folder { .. }));
            let form = Form::Editor {
                bookmark: Some(id.to_owned()),
                folder,
                parent: None,
                index: None,
            };
            crate::bookmarks::dialogs::open(s, form);
        }
        "newFolder" => new_folder_after(s, &b, id),
        "addGroup" | "restoreArc" => {
            let action = BookmarksPageAction::Menu {
                choice: choice.to_owned(),
                ids: vec![id.to_owned()],
            };
            with_source(|src| src.act(action));
        }
        "show" => {
            if let Some(parent) = parent_of(&b, id) {
                open_folder(s, &parent);
            }
        }
        "delete" => remove(s, doomed),
        _ => {}
    }
}

/// The header actions (`BookmarksPage.tsx:108-116`): the selected count with Delete, or the Organize menu.
fn header_actions<S: Host>(selected: usize) -> Vec<El> {
    let theme = use_theme();
    if selected == 0 {
        return vec![
            IconButton::new("ellipsis.circle")
                .tooltip("Organize")
                .build(&theme, &Lit::new(false), |_: &mut S, _| {}, None)
                .key(ORGANIZE_KEY)
                .on_press_tx(open_organize_menu::<S>),
        ];
    }
    vec![
        Text::new(format!("{selected} selected"))
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build(),
        Push::new("Delete")
            .kind(PushKind::Primary)
            .build(&theme, remove_selected::<S>),
    ]
}

/// The folder tree (`BookmarksPage.tsx:124-142`): each folder is a drop target.
fn tree<S: Host>(ui: &BookmarksPageUi, l: &Listing) -> El {
    let Some(roots) = &l.roots else {
        return el().w(TREE_WIDTH);
    };
    let colors = pages_colors(&use_theme());
    let expanded = ui
        .expanded
        .clone()
        .unwrap_or_else(|| default_expanded(Some(roots)));
    let rows = folder_rows(&l.bookmarks, roots, &expanded);
    let selected = if l.searching() {
        None
    } else {
        l.folder.as_deref()
    };
    let on_select: OnFolder<S> = Rc::new(|s: &mut S, id: &str| open_folder(s, id));
    let on_toggle: OnFolder<S> = Rc::new(|s: &mut S, id: &str| {
        let roots = with_source(|src| src.roots());
        let ui = &mut s.ui_mut().bookmarks_page;
        let expanded = ui
            .expanded
            .get_or_insert_with(|| default_expanded(roots.as_ref()));
        if !expanded.remove(id) {
            expanded.insert(id.to_owned());
        }
    });
    let into = match &ui.drop {
        Some(Drop::Into(id)) => Some(id.as_str()),
        _ => None,
    };
    let items = rows.iter().map(|r| {
        let line = tree_row(
            r,
            TREE_ROW,
            selected == Some(r.id.as_str()),
            expanded.contains(&r.id),
            Rc::clone(&on_select),
            Rc::clone(&on_toggle),
        );
        let id = r.id.clone();
        let mut wrap = el()
            .w_full()
            .radius(radius(RadiusName::Control))
            .child(line)
            .on_drawn_layout_tx(move |s: &mut S, rect, tx| {
                let ui = &mut s.ui_mut().bookmarks_page;
                ui.targets
                    .report(format!("tree:{id}"), Target::Folder(id.clone()), rect);
                tx.live_only();
            });
        if into == Some(r.id.as_str()) {
            wrap = wrap.fill(colors.drop_target);
        }
        wrap
    });
    col()
        .key("bookmarks-tree")
        .w(TREE_WIDTH)
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().w_full().py(space::XS).children(items))
}

/// The rows of the card, windowed, with the insertion line (`BookmarksPage.tsx:159-202`).
fn list<S: Host>(ui: &BookmarksPageUi, l: &Listing, profile_id: String) -> El {
    let theme = use_theme();
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let actions = Actions {
        select: select::<S>,
        activate: activate::<S>,
        middle: middle::<S>,
        menu: open_row_menu::<S>,
        drag_start: drag_start::<S>,
        drag_move: drag_move::<S>,
        drag_end: drag_end::<S>,
        report: report_row::<S>,
    };
    let searching = l.searching();
    let ids = Rc::new(l.ids.clone());
    let keys = Rc::clone(&ids);
    let bookmarks = Rc::new(l.bookmarks.clone());
    let scope = l.scope();
    let rows = col()
        .key("bookmarks-rows")
        .w_full()
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows(
            ids.len(),
            ROW,
            move |_: &S, i| std::borrow::Cow::Owned(row_key(&keys[i])),
            move |s: &S, i| {
                let ui = &s.ui().bookmarks_page;
                let id = ids[i].as_str();
                let Some(node) = bookmarks.nodes.get(id) else {
                    return el().h(ROW);
                };
                let cx = RowContext {
                    theme: &theme,
                    favicons: &favicons,
                    profile_id: &profile_id,
                    actions,
                    selected: ui.selection.scope == scope && ui.selection.selected.contains(id),
                    highlighted: ui.drop == Some(Drop::Into(id.to_owned())),
                    dragged: ui
                        .drag
                        .as_ref()
                        .filter(|d| d.ids.iter().any(|x| x == id))
                        .map(|d| d.dy),
                    path: searching.then(|| parent_path(&bookmarks, id)),
                };
                // Layout builds the rows outside the view, so they take the page's theme with them.
                with_theme_override(Rc::clone(&theme), || bookmark_row::<S>(node, &cx))
            },
        );
    let mut content = col().w_full().child(rows);
    if let Some(Drop::At { index, .. }) = &ui.drop {
        content = content.child(
            el().h(DROP_LINE)
                .radius(drop_line_radius())
                .fill(use_theme().form_accent)
                .pin(
                    Some(space::M),
                    Some(*index as f32 * ROW - DROP_LINE / 2.0),
                    Some(space::M),
                    None,
                ),
        );
    }
    col()
        .key(LIST_KEY)
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .focusable(true)
        .no_focus_ring()
        .on_key(list_key::<S>)
        .on_drawn_layout_tx(|s: &mut S, rect, tx| {
            s.ui_mut().bookmarks_page.list_rect = rect;
            tx.live_only();
        })
        .child(col().w_full().padding(space::S).child(content))
}

/// The group card (`BookmarksPage.tsx:143-204`): the folder title or the query, Open All, and the rows or the
/// empty state.
fn card<S: Host>(ui: &BookmarksPageUi, l: &Listing, profile_id: String) -> El {
    let theme = use_theme();
    let searching = l.searching();
    let title = if searching {
        format!("Results for “{}”", l.query.trim())
    } else {
        l.folder
            .as_deref()
            .and_then(|f| title_of(&l.bookmarks, f))
            .unwrap_or_default()
    };
    let mut header = row()
        .w_full()
        .h(HEADER_HEIGHT)
        .px(space::XL)
        .gap(space::M)
        .items_center()
        .child(
            Text::new(title)
                .weight(WeightName::Semibold)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
        );
    if !searching && let Some(folder) = l.folder.clone() {
        header = header.child(Push::new("Open All").disabled(l.ids.is_empty()).build(
            &theme,
            move |_: &mut S| {
                let b = with_source(|src| src.bookmarks());
                open_urls(folder_links(&b, &folder), OpenMode::Background);
            },
        ));
    }
    let body = if l.ids.is_empty() {
        let (symbol, title) = if searching {
            ("magnifyingglass", "No search results found")
        } else {
            ("bookmark", "This folder is empty")
        };
        col()
            .w_full()
            .grow(1.0)
            .child(empty_state(symbol, title, None))
    } else {
        list::<S>(ui, l, profile_id)
    };
    let r = radius(RadiusName::Panel);
    col()
        .key("bookmarks-card")
        .grow(1.0)
        .shrink()
        .h_full()
        .radius(r)
        .clip_rounded(r)
        .fill(theme.group_fill)
        .border(1.0, theme.group_border)
        .child(header)
        .child(Divider::new().thick().build())
        .child(body)
}

/// `BookmarksPage` (`BookmarksPage.tsx:24-217`).
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let ui = &state.ui().bookmarks_page;
    let l = listing(state);
    let profile_id = internal_page_source().profile_id(PLACEHOLDER_TAB);
    let selected = selected_in_order(&ui.selection, &l).len();
    let header = PageHeader::new(TITLE, &ui.query, |s: &mut S| {
        &mut s.ui_mut().bookmarks_page.query
    })
    .actions(header_actions::<S>(selected))
    .build();
    let body = row()
        .w_full()
        .grow(1.0)
        .px(space::XL)
        .pb(space::XL)
        .gap(space::XL)
        .child(tree::<S>(ui, &l))
        .child(card::<S>(ui, &l, profile_id));
    let mut root = col()
        .key("bookmarks-page")
        .w_full()
        .h_full()
        .fill(use_theme().card)
        .child(header)
        .child(body);
    if let Some(undo) = &ui.undo {
        let left = Duration::from_millis(VISIBLE_MS).saturating_sub(undo.at.elapsed());
        if !left.is_zero() {
            // A `useEffect` on the removal: the frame wakes when the toast's time is over.
            root = root
                .child(
                    el().key(format!("bookmarks-undo-wake-{}", undo.serial))
                        .w(0.0)
                        .h(0.0)
                        .pin(Some(0.0), Some(0.0), None, None)
                        .on_layout_tx(move |_: &mut S, _, tx| tx.wake_after(left)),
                )
                .child(
                    Toast::new(format!("{} deleted", plural(undo.count, "item")))
                        .action("Undo", undo_remove::<S>)
                        .build("bookmarks-undo"),
                );
        }
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn clicks_select_toggle_and_extend() {
        let list = ids(&["a", "b", "c", "d"]);
        let one = click_selection(&list, &ListSelection::default(), "b", false, false);
        let range = click_selection(&list, &one, "d", true, false);
        assert_eq!(range.selected.len(), 3);
        assert_eq!(range.anchor.as_deref(), Some("b"));
        let toggled = click_selection(&list, &range, "c", false, true);
        assert!(!toggled.selected.contains("c") && toggled.selected.contains("d"));
        let single = click_selection(&list, &toggled, "a", false, false);
        assert_eq!(single.selected, ["a".to_owned()].into());
    }
}
