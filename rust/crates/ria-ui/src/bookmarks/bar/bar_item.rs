// Ported from ardia apps/browser/src/components/bookmarks/BarItem.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A chip of the bookmarks bar (`BarItem`), its button (`BarButton`), the chip frame and plates (`Chip`), its icon
//! (`ChipIcon`) and the Import bookmarks button (`ImportButton`).
//!
//! Changes from Ardia:
//! - `useBookmarkDragResponder` is a Rune `on_drag` on the chip: Rune sends the press, the moves and the release,
//!   and the drag starts once the pointer has moved `bookmarksBar.dragStart` points. The grab is the press point
//!   in the chip. A cancelled gesture (`Drag::cancelled`, the terminate of a PanResponder) moves nothing.
//! - Rune draws the hover and press plate as element tracks (`El::hover`, `El::press`) with the `useEased` timing;
//!   the plate of an open folder or of a drop target is a layer that eases in over the chip.
//! - `measureRect` is the window rectangle each chip reports through `on_layout` into [`BarUi::rects`].
//! - A press on a link opens it through [`BookmarkBarAction::Open`]; the current-tab mode also loads it in the
//!   active tab through `Host::tab`. The folder overlay and the context menu open their scaffold routes
//!   (`Route::BookmarkFolderMenus`, `Route::ContextMenus`); their presenters read the request from the source.
//!
//! [`BarUi::rects`]: super::source::BarUi::rects

use std::time::Instant;

use rune::{Drag, El, Mods, Phase, Tx, el, row};
use ria_state::browser::BookmarkNode;

use super::chip_frame::chip_frame;
use super::motion::{eased, slide};
use super::size::bar_size;
use super::source::{
    BarDrag, BookmarkBarAction, BookmarkBarSource, MenuTarget, PlaceholderBar, move_target, open_mode_for,
    with_source,
};
use super::tokens::{BarText, bookmarks_bar};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::ui::controls::button::press_over;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::use_theme;
use ria_state::bookmarks::OpenMode;

/// The profile of the fixture window (`useBookmarkProfileId`).
const PROFILE: &str = "default";

/// The icon of a chip: a site favicon or a symbol (`ChipIcon` props).
#[derive(Clone, Debug, PartialEq)]
pub enum ChipIcon {
    Favicon { url: String, favicon: Option<String> },
    Symbol(&'static str),
}

/// `BarButton` (`BarItem.tsx:118-147`): a chip that reports its window rectangle under `key`.
#[derive(Clone, Debug)]
pub struct BarButton {
    pub key: String,
    pub title: String,
    pub icon: Option<ChipIcon>,
    pub tooltip: Option<String>,
    pub width: Option<f32>,
    pub active: bool,
    pub drop_ring: bool,
}

impl BarButton {
    pub fn new(key: impl Into<String>) -> BarButton {
        BarButton {
            key: key.into(),
            title: String::new(),
            icon: None,
            tooltip: None,
            width: None,
            active: false,
            drop_ring: false,
        }
    }

    /// The chip, pressing `on_press` with the modifiers of the click.
    pub fn build<S: Host>(self, on_press: impl Fn(&mut S, Mods) + 'static) -> El {
        let label = if self.title.is_empty() { self.tooltip.clone().unwrap_or_default() } else { self.title.clone() };
        let key = self.key.clone();
        let mut chip = chip(&self)
            .key(format!("bar-chip-{}", self.key))
            .role("button")
            .label(label)
            .on_layout(move |_: &mut S, rect| with_source(|bar| bar.ui.rects.insert(key.clone(), rect)).map_or((), drop))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| on_press(s, tx.mods()));
        if let Some(tip) = self.tooltip {
            chip = chip.help(tip);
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
        .fill(if b.active { theme.toolbar_pressed } else { theme.toolbar_hover })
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
        out = out.child(Text::new(&b.title).size(text).tone(|r| r.text_tab).lines(1).build().shrink());
    }
    out
}

/// `ChipIcon` (`BarItem.tsx:188-194`): the favicon at `size.favicon`, or the symbol at `size.icon` in an
/// `iconBox` square.
fn chip_icon(icon: &ChipIcon) -> El {
    let theme = use_theme();
    let size = bar_size();
    match icon {
        ChipIcon::Favicon { url, favicon: image } => {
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

/// `ImportButton` (`BarItem.tsx:198-206`): opens Import; its context menu offers to hide it.
pub fn import_button<S: Host>() -> El {
    let mut button = BarButton::new("import");
    button.title = "Import bookmarks".into();
    button.icon = Some(ChipIcon::Symbol("rectangle.portrait.and.arrow.right"));
    button.tooltip = Some("Add bookmarks from another browser".into());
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

/// Toggle or open the level-0 folder panel of `parent` from `anchor_key`, and show or hide the folder overlay.
pub fn open_folder<S: Host>(s: &mut S, parent: &str, from: usize, anchor_key: &str, toggle: bool) {
    let open = with_source(|bar| {
        let Some(&anchor) = bar.ui.rects.get(anchor_key) else {
            return bar.open_folder.is_some();
        };
        let parent = parent.to_owned();
        bar.act(if toggle {
            BookmarkBarAction::ToggleFolder { parent, from, anchor }
        } else {
            BookmarkBarAction::OpenFolder { parent, from, anchor, sprung: false }
        });
        bar.open_folder.is_some()
    });
    let ui = s.ui_mut();
    if open {
        ui.open(Route::BookmarkFolderMenus);
    } else {
        ui.overlays.retain(|r| *r != Route::BookmarkFolderMenus);
    }
}

/// `openUrl(url, windowId, openModeFor(e))`. The current-tab mode loads the link in the active tab.
fn open_link<S: Host>(s: &mut S, url: &str, mods: Mods, middle: bool) {
    let mode = open_mode_for(mods, middle);
    with_source(|bar| bar.act(BookmarkBarAction::Open { url: url.to_owned(), mode }));
    if mode == OpenMode::Current {
        s.tab(TabAction::Go(url.to_owned()));
    }
}

/// The title, the URL and the folder flag of a node.
pub fn node_parts(node: &BookmarkNode) -> (&str, Option<&str>, Option<&str>) {
    match node {
        BookmarkNode::Url { title, url, favicon, .. } => (title, Some(url), favicon.as_deref()),
        BookmarkNode::Folder { title, .. } => (title, None, None),
    }
}

/// `BarItem` (`BarItem.tsx:56-116`): a chip for one node of the bar, slid by `offset`. A hidden chip draws nothing
/// and takes no input; the dragged chip leaves its place empty.
pub fn bar_item<S: Host>(bar: &PlaceholderBar, id: &str, hidden: bool, offset: f32) -> Option<El> {
    let node = bar.bookmarks.nodes.get(id)?;
    let (title, url, image) = node_parts(node);
    let folder = url.is_none();
    let trimmed = title.trim();
    let dragging = bar.ui.drag.as_ref().is_some_and(|d| d.id == id);
    let mut button = BarButton::new(id);
    button.title = trimmed.to_owned();
    button.icon = Some(match url {
        Some(url) => ChipIcon::Favicon { url: url.to_owned(), favicon: image.map(Into::into) },
        None => ChipIcon::Symbol("folder"),
    });
    // `BarItem.tsx:110`: the URL alone for an untitled link, else the title and the URL.
    button.tooltip = Some(match url {
        Some(url) if !trimmed.is_empty() => format!("{title}\n{url}"),
        Some(url) => url.to_owned(),
        None => title.to_owned(),
    });
    button.active = bar.open_folder.as_deref() == Some(id);
    button.drop_ring = bar.ui.spot == Some(super::source::DropSpot::Into(id.to_owned()));
    let (press_id, middle_url, drag_id) = (id.to_owned(), url.map(str::to_owned), id.to_owned());
    let press_url = middle_url.clone();
    let menu_id = id.to_owned();
    let mut chip = button
        .build(move |s: &mut S, mods| match &press_url {
            Some(url) => open_link(s, url, mods, false),
            None => open_folder(s, &press_id, 0, &press_id, true),
        })
        .on_secondary_press(move |s: &mut S, _, _| context_menu(s, MenuTarget::Node(menu_id.clone())))
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| drag_chip(s, &drag_id, d, tx));
    if let Some(url) = middle_url {
        chip = chip.on_middle_press(move |s: &mut S, tx: &mut Tx| open_link(s, &url, tx.mods(), true));
    }
    if folder {
        // `BarItem.tsx:100`: a hover switches folders only while a menu is open and no drag runs.
        let hover_id = id.to_owned();
        chip = chip.on_hover_change(move |s: &mut S, on, _| {
            let switch = on && with_source(|bar| bar.ui.drag.is_none() && bar.open_folder.is_some());
            if switch {
                open_folder(s, &hover_id, 0, &hover_id, false);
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
/// zone of the bar, open a folder after the spring delay, and move the bookmark on release.
fn drag_chip<S: Host>(_s: &mut S, id: &str, d: &mut Drag, tx: &mut Tx) {
    let now = Instant::now();
    let at = d.window_point();
    with_source(|bar| match d.phase {
        Phase::Down => {}
        Phase::Move => {
            if bar.ui.drag.is_none() {
                if d.dx.hypot(d.dy) <= bookmarks_bar::DRAG_START {
                    return;
                }
                let sidebar_edge = bar.sidebar_edge();
                bar.ui.drag = Some(BarDrag { id: id.to_owned(), grab: [d.start_x, d.start_y], at, sidebar_edge });
            }
            if let Some(drag) = &mut bar.ui.drag {
                drag.at = at;
            }
            let spot = super::bar::spot_at(bar, at, Some(id));
            bar.ui.set_spot(spot, now);
            super::bar::spring_open_due(bar, now);
            tx.wake_after(super::source::spring_open());
        }
        Phase::Up => {
            let spot = bar.ui.spot.clone();
            let dropped = bar.ui.drag.is_some() && !d.cancelled();
            bar.ui.end_drag();
            if let (true, Some(spot)) = (dropped, spot)
                && let Some((parent, index)) = move_target(&bar.bookmarks, id, &spot)
            {
                bar.act(BookmarkBarAction::Move { id: id.to_owned(), parent, index });
            }
        }
    });
}
