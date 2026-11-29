// Ported from ardia apps/browser/src/components/bookmarks/FolderMenus.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The folder menus of a window (`FolderMenus`): the layer of the panels, the outside press, Escape, the close on
//! an active-tab change or a resize, the drag of a row (`useBookmarkDragResponder` with `barDrag.ts`), and the drag
//! ghost (`DragGhost`).
//!
//! Changes from Ardia:
//! - The layer is the overlay screen of `Route::BookmarkFolderMenus`. The bar posts its folder requests to its
//!   fixture; the layer reads them on its next view ([`FolderMenus::read_bar`]).
//! - The outside press is a background press of the layer, and Escape is a key of the layer, so `OutsidePressArea`
//!   and `watchBookmarkEscape` have no port. A close in the view (a new active tab, a resize) hides the panels;
//!   the next outside press or Escape takes the empty layer away.
//! - `usePresence` has no port: a panel that leaves is Rune's exit transition of its keyed element.
//! - The drag of a row resolves the zones of the menus, the deepest first. The zone of the bar lives in the private
//!   view module of the bar, so a row released over the bar drops nowhere and a chip of the bar does not see the
//!   zones of the menus.
//! - `RIA_OPEN=bookmark-folder-menus` opens the proof scene of `RIA_FOLDER_MENUS`: `cascade` (the default) opens
//!   a deep cascade of Other Bookmarks down to an empty folder, and `drop` shows a drag over a menu.

use ria_state::browser::BookmarkNode;
use rune::{Cx, Drag, El, Key, KeyEvent, Mods, Phase, PointerPress, Tx, el, row};

use super::folder_menu::{folder_menu, hit, lay, node_icon, row_anchor, size};
use super::source::{
    Fixture, FolderMenuAction, FolderMenuSource, MenuRect, over_sidebar, with_fixture,
};
use crate::bookmarks::bar::bar_item::node_parts;
use crate::bookmarks::bar::source::{
    BarDrag, BookmarkBarSource, DropSpot, OTHER_ROOT, PlaceholderBar, is_within, move_target,
    open_mode_for, spring_open,
};
use crate::bookmarks::bar::tokens::bookmarks_bar;
use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::ui::floating::Panel;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, shadow, use_theme};
use ria_state::bookmarks::OpenMode;

/// The key of the layer; its window rectangle is the `layer` of the panels.
const ROOT: &str = "folder-menus";

/// `FolderMenus` (`FolderMenus.tsx:21-56`): the panels over the window and the drag ghost.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let layer = cx.window_layout(ROOT);
    // The proof scene anchors on Other Bookmarks: the view runs again once the bar is laid out.
    let other = cx.window_layout("bar-other");
    let active = state.tabs().into_iter().find(|t| t.active).map(|t| t.key);
    let body = with_fixture(|f| {
        grow_tree(f.bar);
        f.menus.read_bar(&f.bar.actions);
        // `useEffect(.., [activeTab])`: a new active tab closes the menus.
        if f.menus.active_tab != active {
            if f.menus.active_tab.is_some() {
                f.menus.close();
            }
            f.menus.active_tab = active;
        }
        let Some(layer) = layer else {
            // Wait for the layout of the layer before a panel opens (A-153).
            return Vec::new();
        };
        // `onLayout`: a resize of the layer closes the menus.
        if let Some(last) = f.menus.layer
            && (last[2], last[3]) != (layer[2], layer[3])
        {
            f.menus.close();
        }
        f.menus.layer = Some(layer);
        if !f.menus.seeded
            && let Some(anchor) = other
            && opens_proof()
        {
            f.menus.seeded = true;
            seed(f, anchor, layer);
        }
        f.bar.open_folder = f.menus.root_folder();
        let mut out: Vec<El> = f
            .menus
            .panels
            .iter()
            .map(|p| folder_menu::<S>(f.bar, f.menus, p, layer))
            .collect();
        out.extend(ghost(f.bar, layer));
        out
    });
    let open = with_fixture(|f| f.menus.is_open());
    let root = el()
        .key(ROOT)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    if !open {
        return root.inert().children(body);
    }
    root.focusable(true)
        .autofocus()
        .on_key(|s: &mut S, e: &KeyEvent, _: &mut Tx| {
            if e.key != Key::Escape {
                return false;
            }
            end_drag(s);
            close_menus(s);
            true
        })
        .on_background_press(|s: &mut S| close_menus(s))
        .on_secondary_press(|s: &mut S, _: PointerPress, _: &mut Tx| close_menus(s))
        .children(body)
}

/// `closeFolderMenus` from a press, a key or a choice: the panels close and the layer goes.
pub fn close_menus<S: Host>(s: &mut S) {
    with_fixture(|f| f.act(FolderMenuAction::Close));
    s.ui_mut()
        .overlays
        .retain(|r| *r != Route::BookmarkFolderMenus);
}

/// `FolderRow.press` (`FolderMenu.tsx:285-290`): open a link in the mode of the press. A background open keeps
/// the menus open; the current-tab mode loads the link in the active tab.
pub fn press_link<S: Host>(s: &mut S, url: &str, mods: Mods, middle: bool) {
    let mode = open_mode_for(mods, middle);
    if mode != OpenMode::Background {
        close_menus(s);
    }
    with_fixture(|f| {
        f.act(FolderMenuAction::Open {
            url: url.to_owned(),
            mode,
        })
    });
    if mode == OpenMode::Current {
        s.tab(TabAction::Go(url.to_owned()));
    }
}

/// `onOpenChild` (`FolderMenu.tsx:59-63`): open the folder `id`, a row of panel `panel_key`, one level deeper,
/// beside its row.
pub fn open_child(f: &mut Fixture<'_>, panel_key: &str, id: &str, sprung: bool) {
    let Some(layer) = f.menus.layer else { return };
    let Some(panel) = f.menus.live().find(|p| p.key == panel_key).cloned() else {
        return;
    };
    let laid = lay(f.bar, f.menus, &panel, layer);
    let Some(i) = laid.ids.iter().position(|row| row == id) else {
        return;
    };
    f.menus
        .open(id, 0, row_anchor(&laid, i), panel.level + 1, sprung);
}

/// The drag of a row (`useBookmarkDragResponder` with `beginBookmarkDrag`, `moveBookmarkDrag` and
/// `endBookmarkDrag`): start past the threshold, hold the panel, follow the pointer through the zones of the
/// menus, spring-open a folder, and move the bookmark on release.
pub fn drag_row<S: Host>(s: &mut S, id: &str, panel_key: &str, d: &mut Drag, tx: &mut Tx) {
    let now = tx.clock();
    let at = d.window_point();
    let mut closes = false;
    with_fixture(|f| match d.phase {
        Phase::Down => {}
        Phase::Move => {
            if f.bar.ui.drag.is_none() {
                if d.dx.hypot(d.dy) <= bookmarks_bar::DRAG_START {
                    return;
                }
                let sidebar_edge = f.bar.sidebar_edge();
                f.bar.ui.drag = Some(BarDrag {
                    id: id.to_owned(),
                    grab: [d.start_x, d.start_y],
                    at,
                    sidebar_edge,
                });
                f.menus.hold(Some(panel_key.to_owned()));
            }
            if let Some(drag) = &mut f.bar.ui.drag {
                drag.at = at;
            }
            let zone = track(f, at, id, now);
            if let (Some(folder), Some(zone)) = (f.bar.ui.spring_due(now), zone) {
                open_child(f, &zone, &folder, true);
            }
            // The delay runs while the pointer rests: Rune sends this move again when it is over.
            tx.drag_repeat_after(std::time::Duration::from_secs_f64(spring_open()));
        }
        Phase::Up => closes = drop_row(f, id, panel_key, at, now, d.cancelled()),
    });
    if closes {
        close_menus(s);
    }
}

/// `track` (`barDrag.ts:76-83`) over the menus: the spot of the deepest panel under `at`, set on the bar with its
/// spring timer. Returns the key of the panel of the spot.
fn track(f: &mut Fixture<'_>, at: [f32; 2], dragged: &str, now: f64) -> Option<String> {
    let layer = f.menus.layer?;
    let mut panels: Vec<_> = f.menus.live().cloned().collect();
    panels.sort_by_key(|p| std::cmp::Reverse(p.level));
    let found = panels.iter().find_map(|p| {
        let laid = lay(f.bar, f.menus, p, layer);
        hit(&laid, p, &f.bar.bookmarks, at, Some(dragged))
            .map(|spot| (spot, p.key.clone(), laid.zone))
    });
    // `hitAt`: no spot that would put the dragged node inside itself.
    let found = found.filter(|(spot, ..)| {
        let parent = match spot {
            DropSpot::Into(into) => into,
            DropSpot::Slot { parent, .. } => parent,
        };
        !is_within(&f.bar.bookmarks, parent, dragged)
    });
    let (spot, key, zone) = match found {
        Some((spot, key, zone)) => (Some(spot), Some(key), Some(zone)),
        None => (None, None, None),
    };
    f.menus.spot_zone = zone;
    f.bar.ui.set_spot(spot, now);
    key
}

/// `endBookmarkDrag(commit)` (`barDrag.ts:111-125`) for a row: move the bookmark, add a folder released over the
/// sidebar as a group, release the held panel, and say whether the menus close.
fn drop_row(
    f: &mut Fixture<'_>,
    id: &str,
    panel_key: &str,
    at: [f32; 2],
    now: f64,
    cancelled: bool,
) -> bool {
    let Some(drag) = f.bar.ui.drag.clone().filter(|drag| drag.id == id) else {
        return false;
    };
    let commit = !cancelled;
    let spot = if commit {
        track(f, at, id, now);
        f.bar.ui.spot.clone()
    } else {
        None
    };
    if let Some((parent, index)) = spot
        .as_ref()
        .and_then(|spot| move_target(&f.bar.bookmarks, id, spot))
    {
        f.act(FolderMenuAction::Move {
            id: id.to_owned(),
            parent,
            index,
        });
    }
    let folder = matches!(
        f.bar.bookmarks.nodes.get(id),
        Some(BookmarkNode::Folder { .. })
    );
    let to_sidebar = commit && spot.is_none() && folder && over_sidebar(drag.sidebar_edge, at[0]);
    f.bar.ui.end_drag();
    f.bar.ui.drag_release = Some(id.to_owned());
    f.menus.spot_zone = None;
    f.menus.hold(None);
    if to_sidebar {
        f.act(FolderMenuAction::AddToSidebar(id.to_owned()));
    }
    // A drop in a slot of the panel the row came from keeps the menus open.
    let stays = matches!(&spot, Some(DropSpot::Slot { parent, .. })
        if super::source::panel_key(parent, 0) == panel_key);
    !stays
}

/// `watchBookmarkEscape`: Escape ends a drag without a drop.
fn end_drag<S: Host>(_: &mut S) {
    with_fixture(|f| {
        if f.bar.ui.drag.is_some() {
            f.bar.ui.end_drag();
            f.menus.spot_zone = None;
            f.menus.hold(None);
        }
    });
}

/// `DragGhost` (`FolderMenus.tsx:75-104`): the dragged bookmark follows the pointer with its grab, in a popover
/// panel with an accent border while a folder is over the sidebar.
fn ghost(bar: &PlaceholderBar, layer: MenuRect) -> Option<El> {
    let drag = bar.ui.drag.as_ref()?;
    let node = bar.bookmarks.nodes.get(&drag.id)?;
    let (title, url, image) = node_parts(node);
    let theme = use_theme();
    let size = size();
    let folder = url.is_none();
    let to_sidebar = folder && over_sidebar(drag.sidebar_edge, drag.at[0]);
    let width = bar.ui.width_of(&drag.id).unwrap_or(size.item_max_width);
    let border = if to_sidebar {
        theme.accent
    } else {
        theme.popover_border
    };
    let mut panel = Panel::new(size.radius())
        .fill(theme.panel)
        .border(Some(border))
        .shadow(shadow::POPOVER);
    if to_sidebar {
        panel = panel.border_width(bookmarks_bar::DROP_RING);
    }
    let label = if title.is_empty() {
        url.unwrap_or("")
    } else {
        title
    };
    let content = row()
        .w_full()
        .h_full()
        .items_center()
        .gap(size.title_gap)
        .px(size.padding)
        .child(node_icon(&theme, url, image, size.favicon))
        .child(
            Text::new(label)
                .size(TypeSize::Small)
                .color(theme.text_primary)
                .lines(1)
                .build()
                .shrink(),
        );
    Some(
        el().key("folder-menus-ghost")
            .absolute(
                drag.at[0] - drag.grab[0] - layer[0],
                drag.at[1] - drag.grab[1] - layer[1],
            )
            .w(width)
            .h(size.item)
            .opacity(bookmarks_bar::GHOST_OPACITY)
            .inert()
            .child(panel.build().w_full().h_full().child(content)),
    )
}

/// The proof scene opens when `RIA_OPEN` asks for this screen.
fn opens_proof() -> bool {
    crate::env::open_route() == Route::BookmarkFolderMenus
}

/// The proof scene of `RIA_FOLDER_MENUS`: a cascade near the right edge down to an empty folder, or a drag over a
/// menu that shows the drop room, the drop line and the ghost.
fn seed(f: &mut Fixture<'_>, anchor: MenuRect, layer: MenuRect) {
    f.bar.ui.report(OTHER_ROOT, anchor);
    f.menus.open(OTHER_ROOT, 0, anchor, 0, false);
    match std::env::var("RIA_FOLDER_MENUS").as_deref() {
        Ok("drop") => {
            let Some(panel) = f.menus.live().next().cloned() else {
                return;
            };
            let laid = lay(f.bar, f.menus, &panel, layer);
            let second = row_anchor(&laid, 1);
            let at = [second[0] + 40.0, second[1] + second[3] * 0.9];
            let sidebar_edge = f.bar.sidebar_edge();
            f.bar.ui.drag = Some(BarDrag {
                id: "gh".into(),
                grab: [12.0, 12.0],
                at,
                sidebar_edge,
            });
            track(f, at, "gh", f.bar.ui.clock);
        }
        _ => {
            for (key, child) in [
                (OTHER_ROOT, "archive"),
                ("archive", "y2025"),
                ("y2025", "q4"),
            ] {
                open_child(f, key, child, false);
            }
        }
    }
}

/// The deeper fixture of the menus (`FolderMenuSource` placeholder data): a nested tree down to an empty folder
/// and a long list in Other Bookmarks. It changes the bar fixture once.
// shortcut: grows the in-memory bar fixture, drop it when state/bookmarks lands.
fn grow_tree(bar: &mut PlaceholderBar) {
    if bar.bookmarks.nodes.contains_key("archive") {
        return;
    }
    let folder =
        |id: &str, parent: &str, title: &str, children: Vec<String>| BookmarkNode::Folder {
            id: id.into(),
            parent_id: Some(parent.into()),
            title: title.into(),
            children,
            added_at: Default::default(),
            sync_key: None,
        };
    let link = |id: &str, parent: &str, title: &str, url: &str| BookmarkNode::Url {
        id: id.into(),
        parent_id: parent.into(),
        title: title.into(),
        url: url.into(),
        favicon: None,
        added_at: Default::default(),
        sync_key: None,
    };
    let list: Vec<String> = (1..=40).map(|n| format!("read-{n}")).collect();
    let mut nodes = vec![
        folder(
            "archive",
            OTHER_ROOT,
            "Archive",
            vec!["y2025".into(), "rfc".into()],
        ),
        folder("y2025", "archive", "2025", vec!["q4".into(), "plan".into()]),
        folder("q4", "y2025", "Q4", Vec::new()),
        link(
            "plan",
            "y2025",
            "Planning board",
            "https://github.com/i098/ria/projects",
        ),
        link(
            "rfc",
            "archive",
            "RFC 9110",
            "https://www.rfc-editor.org/rfc/rfc9110",
        ),
        folder("long", OTHER_ROOT, "Reading list", list.clone()),
    ];
    nodes.extend(list.iter().enumerate().map(|(i, id)| {
        link(
            id,
            "long",
            &format!("Article {}", i + 1),
            &format!("https://example.com/{}", i + 1),
        )
    }));
    for node in nodes {
        let id = match &node {
            BookmarkNode::Url { id, .. } | BookmarkNode::Folder { id, .. } => id.clone(),
        };
        bar.bookmarks.nodes.insert(id, node);
    }
    if let Some(BookmarkNode::Folder { children, .. }) = bar.bookmarks.nodes.get_mut(OTHER_ROOT) {
        children.extend(["archive".to_owned(), "long".to_owned()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::folder_menus::source::{FolderMenus, with_menus_of};

    fn grown() -> PlaceholderBar {
        let mut bar = PlaceholderBar::filled();
        bar.ui.report(OTHER_ROOT, [1100.0, 84.0, 140.0, 30.0]);
        grow_tree(&mut bar);
        bar
    }

    const LAYER: MenuRect = [0.0, 0.0, 1280.0, 800.0];

    #[test]
    fn the_tree_grows_once_with_a_deep_cascade_and_an_empty_folder() {
        let mut bar = grown();
        let count = bar.bookmarks.nodes.len();
        grow_tree(&mut bar);
        assert_eq!(bar.bookmarks.nodes.len(), count);
        assert!(matches!(
            bar.bookmarks.nodes.get("q4"),
            Some(BookmarkNode::Folder { children, .. }) if children.is_empty()
        ));
    }

    #[test]
    fn a_child_opens_beside_its_row_one_level_deeper() {
        let mut bar = grown();
        with_menus_of(&mut bar, |f| {
            *f.menus = FolderMenus {
                layer: Some(LAYER),
                ..FolderMenus::default()
            };
            seed(f, [1200.0, 84.0, 140.0, 30.0], LAYER);
            let levels: Vec<_> = f
                .menus
                .live()
                .map(|p| (p.level, p.parent.clone()))
                .collect();
            assert_eq!(
                levels,
                [
                    (0, OTHER_ROOT.to_owned()),
                    (1, "archive".to_owned()),
                    (2, "y2025".to_owned()),
                    (3, "q4".to_owned())
                ]
            );
        });
    }

    #[test]
    fn a_row_dropped_in_its_own_panel_moves_and_keeps_the_menus_open() {
        let mut bar = grown();
        with_menus_of(&mut bar, |f| {
            *f.menus = FolderMenus {
                layer: Some(LAYER),
                ..FolderMenus::default()
            };
            f.menus
                .open(OTHER_ROOT, 0, [1100.0, 84.0, 140.0, 30.0], 0, false);
            let panel = f.menus.live().next().cloned().unwrap();
            let laid = lay(f.bar, f.menus, &panel, LAYER);
            // Grab "notion" (row 0) and release it in the lower half of the last row.
            let last = row_anchor(&laid, laid.ids.len() - 1);
            let at = [last[0] + 20.0, last[1] + last[3] * 0.9];
            let sidebar_edge = f.bar.sidebar_edge();
            f.bar.ui.drag = Some(BarDrag {
                id: "notion".into(),
                grab: [4.0, 4.0],
                at,
                sidebar_edge,
            });
            f.menus.hold(Some(panel.key.clone()));
            assert_eq!(
                track(f, at, "notion", 0.0).as_deref(),
                Some(panel.key.as_str())
            );
            assert!(matches!(f.bar.ui.spot, Some(DropSpot::Slot { .. })));
            let closes = drop_row(f, "notion", &panel.key, at, 0.0, false);
            assert!(!closes);
            assert!(f.bar.ui.drag.is_none());
            assert_eq!(
                f.menus.actions.last(),
                Some(&FolderMenuAction::Move {
                    id: "notion".into(),
                    parent: OTHER_ROOT.into(),
                    index: 2,
                })
            );
        });
    }
}
