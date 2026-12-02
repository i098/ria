// Ported from ardia apps/browser/src/components/bookmarks/BarItem.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A chip of the bookmarks bar (`BarItem`), its button (`BarButton`), the chip frame and plates (`Chip`), its icon
//! (`ChipIcon`), the Import bookmarks button (`ImportButton`), and the press, the hover and the drag of a chip.
//!
//! Changes from Ardia:
//! - `useBookmarkDragResponder` is a Rune `on_drag` on the chip: Rune sends the press, the moves and the release,
//!   and the drag starts once the pointer has moved `bookmarksBar.dragStart` points. The grab is the press point
//!   in the chip. A cancelled gesture (`Drag::cancelled`, the terminate of a PanResponder) moves nothing.
//! - The spring delay of a folder under the drag asks Rune to send the move again when the delay is over
//!   ([`Tx::drag_repeat_after`]): the drag needs no poll.
//! - Rune draws the hover and press plate as element tracks (`El::hover`, `El::press`) with the `useEased` timing;
//!   the plate of an open folder or of a drop target is a layer that eases in over the chip.
//! - `measureRect` is the window rectangle each chip reports through `on_layout` into [`BarUi::rects`].
//! - A link chip with a title has a tooltip of two rows, the title and the URL. Ardia has one tooltip with a line
//!   break.
//! - A press on a link opens it through [`BookmarkBarAction::Open`]; the current-tab mode also loads it in the
//!   active tab through `Host::tab`. The folder overlay and the context menu open their scaffold routes
//!   (`Route::BookmarkFolderMenus`, `Route::ContextMenus`); their presenters read the request from the source.
//!
//! [`BarUi::rects`]: super::source::BarUi::rects
//! [`Tx::drag_repeat_after`]: rune::Tx::drag_repeat_after

use std::time::Duration;

use ria_state::bookmarks::OpenMode;
use ria_state::browser::BookmarkNode;
use rune::{Drag, El, Mods, Phase, Tx, el, row};

use super::chip_frame::chip_frame;
use super::motion::{eased, slide};
use super::size::bar_size;
use super::source::{
    BarDrag, BookmarkBarAction, BookmarkBarSource, DropSpot, MenuTarget, PlaceholderBar,
    move_target, open_mode_for, spring_open, with_source,
};
use super::tokens::{BarText, bookmarks_bar};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::ui::controls::button::press_over;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::use_theme;

/// The profile of the fixture window (`useBookmarkProfileId`).
const PROFILE: &str = "default";

/// The drop zone of the bar (`barDrag.ts` `track`). The bar gives it to its chips, as `BookmarksBar` gives
/// `onDragMove` to `BarItem`.
pub type Track = fn(&mut PlaceholderBar, [f32; 2], Option<&str>, f64) -> Option<String>;

/// The icon of a chip: a site favicon or a symbol (`ChipIcon` props).
#[derive(Clone, Debug, PartialEq)]
pub enum ChipIcon {
    Favicon {
        url: String,
        favicon: Option<String>,
    },
    Symbol(&'static str),
}

/// `BarButton` (`BarItem.tsx:118-147`): a chip that reports its window rectangle under `key`.
#[derive(Clone, Debug)]
pub struct BarButton {
    pub key: String,
    pub title: String,
    pub icon: Option<ChipIcon>,
    /// The rows of the tooltip (`tooltip`): the help, then its detail rows.
    pub tooltip: Vec<String>,
    pub width: Option<f32>,
    pub active: bool,
    pub drop_ring: bool,
}

/// How a folder panel opens: `toggleFolderMenu` from a press, or `openFolderMenu` from a hover and after the
/// spring delay of a drag (`openFrom(…, toggle)`, `BookmarksBar.tsx:238-243`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderOpen {
    Toggle,
    Hover,
    Sprung,
}

impl BarButton {
    pub fn new(key: impl Into<String>) -> BarButton {
        BarButton {
            key: key.into(),
            title: String::new(),
            icon: None,
            tooltip: Vec::new(),
            width: None,
            active: false,
            drop_ring: false,
        }
    }

    /// The chip, pressing `on_press` with the modifiers of the click.
    pub fn build<S: Host>(self, on_press: impl Fn(&mut S, Mods) + 'static) -> El {
        let label = if self.title.is_empty() {
            self.tooltip.first().cloned().unwrap_or_default()
        } else {
            self.title.clone()
        };
        let key = self.key.clone();
        let mut chip = chip(&self)
            .key(format!("bar-chip-{}", self.key))
            .role("button")
            .label(label)
            .on_layout(move |_: &mut S, rect| with_source(|bar| bar.ui.report(&key, rect)))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| on_press(s, tx.mods()));
        let mut rows = self.tooltip.iter();
        if let Some(help) = rows.next() {
            chip = chip.help(help.as_str());
            chip = rows.fold(chip, |chip, row| chip.help_row(row.as_str()));
        }
        chip
    }
}

/// `Chip` (`BarItem.tsx:149-184`): the 24-point frame, the eased hover and press plate, the open-folder plate and the
/// drop ring.
fn chip(b: &BarButton) -> El {
    let theme = use_theme();
    let size = bar_size();
    let titled = !b.title.is_empty();
    let frame = chip_frame(&size, titled, b.width);
    let radius = size.radius();
    // `hovered || active || dropRing` shows the plate; `pressed || active` makes it the pressed fill.
    let forced = b.active || b.drop_ring;
    let plate = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(radius)
        .fill(if b.active {
            theme.toolbar_pressed
        } else {
            theme.toolbar_hover
        })
        .opacity(if forced { 1.0 } else { 0.0 })
        .opacity_motion(eased(forced));
    let ring = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(radius)
        .border(bookmarks_bar::DROP_RING, theme.accent)
        .opacity(if b.drop_ring { 1.0 } else { 0.0 })
        .opacity_motion(eased(b.drop_ring));
    let mut out = row()
        .h(size.item)
        .max_w(size.item_max_width)
        .px(frame.padding_x)
        .gap(size.title_gap)
        .items_center()
        .justify_center()
        .radius(radius)
        .hover(theme.toolbar_hover)
        .press(press_over(theme.toolbar_hover, theme.toolbar_pressed))
        .hover_motion(eased(true), eased(false))
        .child(plate)
        .child(ring);
    if let Some(w) = frame.width {
        out = out.w(w);
    }
    if let Some(w) = frame.min_width {
        out = out.min_w(w);
    }
    if let Some(icon) = &b.icon {
        out = out.child(chip_icon(icon));
    }
    if titled {
        let text = match size.text {
            BarText::Small => TypeSize::Small,
            BarText::Body => TypeSize::Body,
        };
        out = out.child(
            Text::new(b.title.as_str())
                .size(text)
                .tone(|r| r.text_tab)
                .lines(1)
                .build()
                .shrink(),
        );
    }
    out
}

/// `ChipIcon` (`BarItem.tsx:188-194`): the favicon at `size.favicon`, or the symbol at `size.icon` in an
/// `iconBox` square.
fn chip_icon(icon: &ChipIcon) -> El {
    let theme = use_theme();
    let size = bar_size();
    match icon {
        ChipIcon::Favicon {
            url,
            favicon: image,
        } => {
            let mut props = FaviconProps::new(url.clone());
            props.favicon = image.clone();
            props.size = size.favicon;
            props.profile_id = Some(PROFILE.into());
            favicon(&*PlaceholderFavicons::themed(theme.dark), &props)
        }
        ChipIcon::Symbol(name) => el()
            .size(size.icon_box, size.icon_box)
            .items_center()
            .justify_center()
            .child(symbol(name, size.icon, WeightName::Regular, theme.icon)),
    }
}

/// `tooltip` (`BarItem.tsx:110`): the URL alone for a link without a title, else the title and the URL. A folder
/// has no tooltip.
fn tooltip_rows(title: &str, url: Option<&str>) -> Vec<String> {
    let mut rows = match url {
        Some(url) if title.is_empty() => vec![url.to_owned()],
        Some(url) => vec![title.to_owned(), url.to_owned()],
        None => Vec::new(),
    };
    rows.retain(|row| !row.is_empty());
    rows
}

/// `ImportButton` (`BarItem.tsx:198-206`): opens Import; its context menu offers to hide it.
pub fn import_button<S: Host>() -> El {
    let mut button = BarButton::new("import");
    button.title = "Import bookmarks".into();
    button.icon = Some(ChipIcon::Symbol("rectangle.portrait.and.arrow.right"));
    button.tooltip = vec!["Add bookmarks from another browser".into()];
    button
        .build(|s: &mut S, _| {
            s.ui_mut().open(Route::Import);
        })
        .on_secondary_press(|s: &mut S, _, _| context_menu(s, MenuTarget::ImportButton))
}

/// Post a context menu request and show the context menu overlay.
pub fn context_menu<S: Host>(s: &mut S, target: MenuTarget) {
    with_source(|bar| bar.act(BookmarkBarAction::ContextMenu(target)));
    s.ui_mut().open(Route::ContextMenus);
}

/// Open the level-0 folder panel of `parent` from `anchor_key`, and show or hide the folder overlay.
pub fn open_folder<S: Host>(
    s: &mut S,
    parent: &str,
    from: usize,
    anchor_key: &str,
    how: FolderOpen,
) {
    let open = with_source(|bar| {
        let Some(anchor) = bar.ui.rect(anchor_key) else {
            return bar.open_folder.is_some();
        };
        let parent = parent.to_owned();
        let request = match how {
            FolderOpen::Toggle => BookmarkBarAction::ToggleFolder {
                parent,
                from,
                anchor,
            },
            FolderOpen::Hover => BookmarkBarAction::OpenFolder {
                parent,
                from,
                anchor,
                sprung: false,
            },
            FolderOpen::Sprung => BookmarkBarAction::OpenFolder {
                parent,
                from,
                anchor,
                sprung: true,
            },
        };
        bar.act(request);
        bar.open_folder.is_some()
    });
    let ui = s.ui_mut();
    if open {
        ui.open(Route::BookmarkFolderMenus);
    } else {
        ui.overlays.retain(|r| *r != Route::BookmarkFolderMenus);
    }
}

/// `closeFolderMenus` after a drop on the bar: the folder menus hide.
fn close_folders<S: Host>(s: &mut S) {
    with_source(|bar| bar.act(BookmarkBarAction::CloseFolders));
    s.ui_mut()
        .overlays
        .retain(|r| *r != Route::BookmarkFolderMenus);
}

/// `openUrl(url, windowId, openModeFor(e))`. The current-tab mode loads the link in the active tab.
fn open_link<S: Host>(s: &mut S, url: &str, mods: Mods, middle: bool) {
    let mode = open_mode_for(mods, middle);
    with_source(|bar| {
        bar.act(BookmarkBarAction::Open {
            url: url.to_owned(),
            mode,
        })
    });
    if mode == OpenMode::Current {
        s.tab(TabAction::Go(url.to_owned()));
    }
}

/// The title, the URL and the folder flag of a node.
pub fn node_parts(node: &BookmarkNode) -> (&str, Option<&str>, Option<&str>) {
    match node {
        BookmarkNode::Url {
            title,
            url,
            favicon,
            ..
        } => (title, Some(url), favicon.as_deref()),
        BookmarkNode::Folder { title, .. } => (title, None, None),
    }
}

/// `BarItem` (`BarItem.tsx:56-116`): a chip for one node of the bar, slid by `offset`. A hidden chip draws nothing
/// and takes no input; the dragged chip leaves its place empty.
pub fn bar_item<S: Host>(
    bar: &PlaceholderBar,
    id: &str,
    hidden: bool,
    offset: f32,
    track: Track,
) -> Option<El> {
    let node = bar.bookmarks.nodes.get(id)?;
    let (title, url, image) = node_parts(node);
    let folder = url.is_none();
    let trimmed = title.trim();
    let dragging = bar.ui.drag.as_ref().is_some_and(|d| d.id == id);
    let mut button = BarButton::new(id);
    button.title = trimmed.to_owned();
    button.icon = Some(match url {
        Some(url) => ChipIcon::Favicon {
            url: url.to_owned(),
            favicon: image.map(Into::into),
        },
        None => ChipIcon::Symbol("folder"),
    });
    button.tooltip = tooltip_rows(trimmed, url);
    button.active = bar.open_folder.as_deref() == Some(id);
    button.drop_ring = bar.ui.spot == Some(DropSpot::Into(id.to_owned()));
    let (press_id, middle_url, drag_id, menu_id) = (
        id.to_owned(),
        url.map(str::to_owned),
        id.to_owned(),
        id.to_owned(),
    );
    let press_url = middle_url.clone();
    let mut chip = button
        .build(move |s: &mut S, mods| {
            // Rune also sends the release that ended the drag of this chip as its press.
            if with_source(|bar| bar.ui.takes_press(&press_id)) {
                match &press_url {
                    Some(url) => open_link(s, url, mods, false),
                    None => open_folder(s, &press_id, 0, &press_id, FolderOpen::Toggle),
                }
            }
        })
        .on_secondary_press(move |s: &mut S, _, _| {
            context_menu(s, MenuTarget::Node(menu_id.clone()))
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| drag_chip(s, &drag_id, d, tx, track));
    if let Some(url) = middle_url {
        chip =
            chip.on_middle_press(move |s: &mut S, tx: &mut Tx| open_link(s, &url, tx.mods(), true));
    }
    if folder {
        // `BarItem.tsx:100`: a hover switches folders only while a menu is open and no drag runs.
        let hover_id = id.to_owned();
        chip = chip.on_hover_change(move |s: &mut S, on, _| {
            let switch =
                on && with_source(|bar| bar.ui.drag.is_none() && bar.open_folder.is_some());
            if switch {
                open_folder(s, &hover_id, 0, &hover_id, FolderOpen::Hover);
            }
        });
    }
    let mut item = el()
        .key(format!("bar-item-{id}"))
        .child(chip)
        .offset(offset, 0.0)
        .offset_motion(slide())
        .opacity(if hidden || dragging { 0.0 } else { 1.0 });
    if hidden {
        item = item.inert().a11y_hidden();
    }
    Some(item)
}

/// The drag of a chip (`useBookmarkDragResponder`): start past the threshold, follow the pointer through the drop
/// zone of the bar, and open a folder after the spring delay.
fn drag_chip<S: Host>(s: &mut S, id: &str, d: &mut Drag, tx: &mut Tx, track: Track) {
    let now = tx.clock();
    let at = d.window_point();
    let (mut sprung, mut dropped) = (None, false);
    with_source(|bar| match d.phase {
        Phase::Down => {}
        Phase::Move => {
            if bar.ui.drag.is_none() {
                // `onMoveShouldSetPanResponder`: the drag starts past `bookmarksBar.dragStart`.
                if d.dx.hypot(d.dy) <= bookmarks_bar::DRAG_START {
                    return;
                }
                let sidebar_edge = bar.sidebar_edge();
                bar.ui.drag = Some(BarDrag {
                    id: id.to_owned(),
                    grab: [d.start_x, d.start_y],
                    at,
                    sidebar_edge,
                });
            }
            if let Some(drag) = &mut bar.ui.drag {
                drag.at = at;
            }
            sprung = track(bar, at, Some(id), now);
            // The delay runs while the pointer rests: Rune sends this move again when it is over.
            tx.drag_repeat_after(Duration::from_secs_f64(spring_open()));
        }
        Phase::Up => dropped = drop_chip(bar, id, at, now, d.cancelled(), track),
    });
    if let Some(folder) = sprung {
        open_folder(s, &folder, 0, &folder, FolderOpen::Sprung);
    }
    if dropped {
        close_folders(s);
    }
}

/// `endBookmarkDrag(commit)` (`barDrag.ts:111-125`): the drop moves the bookmark and closes the folder menus. A
/// cancelled gesture moves nothing. Returns whether the pointer released on a drop spot.
fn drop_chip(
    bar: &mut PlaceholderBar,
    id: &str,
    at: [f32; 2],
    now: f64,
    cancelled: bool,
    track: Track,
) -> bool {
    // The release of a chip that does not drag ends nothing.
    if !bar.ui.drag.as_ref().is_some_and(|drag| drag.id == id) {
        return false;
    }
    let commit = !cancelled;
    if commit {
        track(bar, at, Some(id), now);
        let moved = bar
            .ui
            .spot
            .as_ref()
            .and_then(|spot| move_target(&bar.bookmarks, id, spot));
        if let Some((parent, index)) = moved {
            bar.act(BookmarkBarAction::Move {
                id: id.to_owned(),
                parent,
                index,
            });
        }
    }
    let dropped = commit && bar.ui.spot.is_some();
    bar.ui.end_drag();
    bar.ui.drag_release = Some(id.to_owned());
    dropped
}
