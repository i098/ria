// Ported from ardia apps/browser/src/components/bookmarks/BookmarksBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bookmarks bar ([`view`]): the site colour band, the chips with their drop line, More bookmarks and Other
//! Bookmarks.
//!
//! Changes from Ardia:
//! - The bar is a child of the chrome column of the shell (`shell.rs`), as in the column of the tab pane of
//!   Ardia (`TabPane.tsx:150`), so the page starts below the bar. [`view`] draws an element without height when
//!   the bar is hidden. The parent of Ardia asks `bookmarksBarShown` and draws nothing.
//! - [`view`] keeps the height of the bar for a window that asks for the layout placeholder.
//! - `itemWidths`, `barRooms` and the layout refs are the rectangles that the parts report through `on_layout`
//!   ([`BarUi::rects`]). The item row has no width before its first layout, so the first frame mounts no chip.
//! - The drop zone (`registerDropZone`) is [`spot_at`] and [`track`], for the drag of a chip in `bar_item`.
//! - Ardia takes links that a user drops from another app (`onDropUpdate`). Rune reports a drop of files only, so
//!   this bar takes no link.
//! - The site colour band eases through the kit [`EasedColor`]. [`poll`] gives it the clock of the owner.
//!
//! [`BarUi::rects`]: super::source::BarUi::rects

use std::cell::RefCell;

use ria_state::browser::BookmarkNode;
use rune::{Color, Cx, El, el, row};

use super::bar_item::{
    BarButton, ChipIcon, FolderOpen, bar_item, context_menu, import_button, open_folder,
};
use super::motion::{eased, slide};
use super::size::{bar_size, bookmarks_bar_height};
use super::source::{
    BookmarkBarSource, DropSpot, MenuTarget, PlaceholderBar, ZoneItem, bar_fit,
    bookmarks_bar_shown, children_of, drop_line_x, is_within, room_offsets, with_source,
    zone_hit_at,
};
use super::tokens::{BarSize, bookmarks_bar};
use crate::host::Host;
use crate::ui::primitives::{Divider, Text};
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::scope::with_theme_override;
use crate::ui::theme::tokens::space;
use crate::ui::theme::toolbar_colors::{EasedColor, site_scoped_theme, toolbar_palette};
use crate::ui::theme::{theme_for, use_scoped_theme, use_theme};

/// The keys of the rectangles of the bar in [`BarUi::rects`]. A chip reports under the id of its node.
const BAR: &str = "bar";
const ITEMS: &str = "items";
const OVERFLOW: &str = "overflow";
const OTHER: &str = "other";

/// The text of an empty bar when the Import button is gone (`BookmarksBar.tsx:191-193`).
const HINT: &str = "For quick access, place your bookmarks here on the bookmarks bar.";

thread_local! {
    /// The site colour band (`useEasedColor`): one for the bar of the UI thread.
    static BAND: RefCell<EasedColor> = RefCell::new(EasedColor::new(None));
}

/// What the bar shows: the bar, its layout placeholder, or nothing (`TabPane.tsx:150`, `BookmarksBar.tsx:21-25`).
#[derive(Clone, Copy)]
enum Shown {
    Bar,
    Placeholder,
    Hidden,
}

impl Shown {
    /// The height that the bar reserves in the chrome column. The page starts below it.
    fn height(self) -> f32 {
        match self {
            Self::Bar | Self::Placeholder => bookmarks_bar_height(),
            Self::Hidden => 0.0,
        }
    }
}

fn shown(bar: &PlaceholderBar) -> Shown {
    if bar.placeholder() {
        return Shown::Placeholder;
    }
    if bookmarks_bar_shown(bar.mode(), bar.tab_url().as_deref()) {
        Shown::Bar
    } else {
        Shown::Hidden
    }
}

/// The bar of a window (`BookmarksBar` and `SiteColoredBar`, `BookmarksBar.tsx:21-39`), a child of the chrome
/// column of the shell. The placeholder is the prop `placeholder` of Ardia (`BookmarksBar.tsx:24`): the height
/// of the bar, and nothing in it.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let (what, height) = with_source(|bar| {
        // The handlers of the last input ran: the press of a release that ended a drag came, or will not come.
        bar.ui.drag_release = None;
        let shown = shown(bar);
        (shown, shown.height())
    });
    match what {
        Shown::Placeholder => el().w_full().h(height),
        // An element without height: the page keeps its place.
        Shown::Hidden => el().h(height),
        Shown::Bar => with_source(|bar| {
            // `useTheme` follows the colour scheme of the window. The shell scopes no theme, so the bar takes the
            // plum theme of that scheme (`theme.ts:203`), and its chips draw the `textTab` of that mode.
            let scheme = if cx.system_dark() {
                "plum:dark"
            } else {
                "plum:light"
            };
            let theme = use_scoped_theme().unwrap_or_else(|| theme_for(scheme, None));
            let palette = toolbar_palette(&theme, bar.site_color());
            let band = BAND.with(|band| {
                band.borrow_mut()
                    .use_eased_color(bar.site_color(), bar.ui.clock)
            });
            with_theme_override(site_scoped_theme(&theme, &palette), || {
                bar_view::<S>(bar, band)
            })
        }),
    }
}

/// The poll of the bar, for the poll of the owner (`AppSpec::poll`): `now` is the clock of the frame. Returns `true`
/// while the site colour band eases, so the owner runs its view again and wakes the next frame.
pub fn poll(now: f64) -> bool {
    with_source(|bar| bar.ui.clock = now);
    BAND.with(|band| band.borrow_mut().running(now))
}

/// `Bar` (`BookmarksBar.tsx:54-236`): the site colour band under the chips.
fn bar_view<S: Host>(bar: &PlaceholderBar, band: Color) -> El {
    let size = bar_size();
    let mut root = row()
        .key("bookmarks-bar")
        .w_full()
        .h(size.height)
        .px(size.padding)
        .items_center()
        // `SiteColoredBar`: the band takes no pointer.
        .child(el().absolute(0.0, 0.0).w_full().h_full().fill(band))
        // `ContextMenuArea` over the bar: a secondary press on the background opens the menu of the bar.
        .on_secondary_press(|s: &mut S, _, _| context_menu(s, MenuTarget::Bar))
        .on_layout(|_: &mut S, rect| with_source(|source| source.ui.report(BAR, rect)));
    let Some(laid) = Layout::of(bar) else {
        return root;
    };
    root = root.child(items::<S>(bar, &laid));
    if let Some(other_id) = other_root(bar) {
        root = root.child(other::<S>(bar, &other_id));
    }
    root
}

/// The item row (`BookmarksBar.tsx:179-220`): the chips with the drop line, then More bookmarks when chips do not
/// fit.
fn items<S: Host>(bar: &PlaceholderBar, laid: &Layout) -> El {
    let size = bar_size();
    let offsets = laid.offsets(dragging(bar), &size);
    let line_x = laid.line_x(&offsets, &size);
    let mut items = row()
        .grow(1.0)
        .h(size.item)
        .items_center()
        .on_layout(|_: &mut S, rect| with_source(|source| source.ui.report(ITEMS, rect)))
        .child(item_clip::<S>(bar, laid, &offsets, line_x));
    if laid.overflow() {
        let (bar_id, from) = (laid.bar_id.clone(), laid.shown);
        items = items.child(more_bookmarks::<S>(bar_id, from));
    }
    items
}

/// The clipped part of the item row (`BookmarksBar.tsx:187-210`): the Import button or the hint of an empty bar,
/// else the chips; then the drop line.
fn item_clip<S: Host>(
    bar: &PlaceholderBar,
    laid: &Layout,
    offsets: &[f32],
    line_x: Option<f32>,
) -> El {
    let size = bar_size();
    let content = if laid.children.is_empty() {
        empty_bar::<S>(bar)
    } else {
        chips::<S>(bar, laid, offsets)
    };
    row()
        .grow(1.0)
        .h(size.item)
        .items_center()
        .clip_rounded(0.0)
        .child(content)
        .child(drop_line(line_x))
}

/// An empty bar shows the Import button, or the hint when the Import button is gone (`BookmarksBar.tsx:188-194`).
fn empty_bar<S: Host>(bar: &PlaceholderBar) -> El {
    if bar.import_dismissed() {
        hint()
    } else {
        import_button::<S>()
    }
}

/// The hint (`HINT`, `BookmarksBar.tsx:191-193`).
fn hint() -> El {
    el().ml(space::XS).child(
        Text::new(HINT)
            .size(TypeSize::Small)
            .tone(|r| r.text_tertiary)
            .build(),
    )
}

/// The chips (`ITEMS`, `BookmarksBar.tsx:195-207`): each mounted chip at its offset. A chip past More bookmarks is
/// hidden and keeps its place only to be measured.
fn chips<S: Host>(bar: &PlaceholderBar, laid: &Layout, offsets: &[f32]) -> El {
    let mut chips = row()
        .absolute(0.0, 0.0)
        .w_full()
        .h(bar_size().item)
        .items_center();
    for (i, id) in laid.children.iter().take(laid.mounted).enumerate() {
        let offset = offsets.get(i).copied().unwrap_or(0.0);
        if let Some(chip) = bar_item::<S>(bar, id, i >= laid.shown, offset, track) {
            chips = chips.child(chip);
        }
    }
    chips
}

/// `DropLine` (`BookmarksBar.tsx:259-278`): the accent line at the drop slot. It eases in and springs to its x.
fn drop_line(x: Option<f32>) -> El {
    let size = bar_size();
    el().absolute(0.0, bookmarks_bar::DROP_LINE_INSET)
        .size(
            bookmarks_bar::DROP_LINE,
            size.item - bookmarks_bar::DROP_LINE_INSET * 2.0,
        )
        .radius(bookmarks_bar::drop_line_radius())
        .fill(use_theme().accent)
        .opacity(if x.is_some() { 1.0 } else { 0.0 })
        .opacity_motion(eased(x.is_some()))
        .offset(x.unwrap_or(0.0) - bookmarks_bar::DROP_LINE / 2.0, 0.0)
        .offset_motion(slide())
}

/// More bookmarks (`BookmarksBar.tsx:211-219`): opens the panel of the bar from the first hidden chip.
fn more_bookmarks<S: Host>(bar_id: String, from: usize) -> El {
    let mut button = BarButton::new(OVERFLOW);
    button.icon = Some(ChipIcon::Symbol("chevron.right.2"));
    button.tooltip = vec!["More bookmarks".into()];
    button.width = Some(bookmarks_bar::OVERFLOW_WIDTH);
    button.build(move |s: &mut S, _| open_folder(s, &bar_id, from, OVERFLOW, FolderOpen::Toggle))
}

/// The Other Bookmarks root when it has children (`hasOther`).
fn other_root(bar: &PlaceholderBar) -> Option<String> {
    let other = bar.roots()?.other;
    (!children_of(&bar.bookmarks, &other).is_empty()).then_some(other)
}

/// Other Bookmarks (`BookmarksBar.tsx:221-233`): the divider and the folder chip at the end of the bar.
fn other<S: Host>(bar: &PlaceholderBar, other_id: &str) -> El {
    let theme = use_theme();
    let mut button = BarButton::new(other_id);
    button.icon = Some(ChipIcon::Symbol("folder"));
    button.title = "Other Bookmarks".into();
    button.active = bar.open_folder().as_deref() == Some(other_id);
    button.drop_ring = bar.ui.spot == Some(DropSpot::Into(other_id.to_owned()));
    let divider = el().mx(space::S).child(
        Divider::new()
            .vertical()
            .length(bookmarks_bar::DIVIDER_HEIGHT)
            .thick()
            .color(theme.divider)
            .build(),
    );
    let parent = other_id.to_owned();
    row()
        .key("bar-other")
        .items_center()
        .on_layout(|_: &mut S, rect| with_source(|source| source.ui.report(OTHER, rect)))
        .child(divider)
        .child(
            button
                .build(move |s: &mut S, _| open_folder(s, &parent, 0, &parent, FolderOpen::Toggle)),
        )
}

/// A drag runs, or a drop spot shows: the chips leave and open room (`source` of `useBarDrag`).
fn dragging(bar: &PlaceholderBar) -> bool {
    bar.ui.drag.is_some() || bar.ui.spot.is_some()
}

/// What the bar fitted in the width of its item row (`BookmarksBar.tsx:97-116`).
struct Layout {
    /// The id of the bar root (`barId`).
    bar_id: String,
    children: Vec<String>,
    mounted: usize,
    /// How many chips show before More bookmarks (`hiddenFrom`).
    shown: usize,
    /// For each visible chip, its start and its width from the left edge of the item row (`frames`).
    frames: Vec<(f32, f32)>,
    /// The width of the item row (`room`); 0 before its first layout.
    room: f32,
    /// The x of the item row from the left edge of the bar.
    items_x: f32,
    /// The slot of the drop spot, when it is a slot of this bar (`slotHere`).
    slot: Option<usize>,
    /// The dragged chip, when it shows (`draggedHere`).
    dragged: Option<usize>,
}

impl Layout {
    /// `barFit` over the children of the bar root, in the width that the item row reported.
    fn of(bar: &PlaceholderBar) -> Option<Layout> {
        let bar_id = bar.roots()?.bar;
        let size = bar_size();
        let items = bar.ui.rect(ITEMS);
        let origin = bar.ui.rect(BAR).map_or(0.0, |r| r[0]);
        let children = children_of(&bar.bookmarks, &bar_id).to_vec();
        let fit = bar_fit(
            &children,
            |id| bar.ui.width_of(id),
            items.map_or(0.0, |r| r[2]),
            bookmarks_bar::OVERFLOW_WIDTH,
            size.item_gap,
            size.item,
        );
        let frames = (0..fit.shown)
            .map(|i| frame_of(bar, &children[i], fit.starts[i], items))
            .collect();
        Some(Layout {
            slot: match &bar.ui.spot {
                Some(DropSpot::Slot { parent, slot }) if *parent == bar_id => Some(*slot),
                _ => None,
            },
            dragged: bar
                .ui
                .drag
                .as_ref()
                .and_then(|drag| children[..fit.shown].iter().position(|id| *id == drag.id)),
            bar_id,
            children,
            mounted: fit.mounted,
            shown: fit.shown,
            frames,
            room: items.map_or(0.0, |r| r[2]),
            items_x: items.map_or(0.0, |r| r[0] - origin),
        })
    }

    /// Chips do not fit, so More bookmarks shows (`BookmarksBar.tsx:211`).
    fn overflow(&self) -> bool {
        self.room > 0.0 && self.shown < self.children.len()
    }

    /// `draggedHere`: the id of the dragged chip, when it shows.
    fn dragged_id(&self) -> Option<&str> {
        self.dragged.map(|d| self.children[d].as_str())
    }

    /// `roomWidth` (`BookmarksBar.tsx:114`): the room that a drop opens.
    fn room_width(&self, size: &BarSize) -> f32 {
        self.dragged
            .map_or(size.item * 2.0, |d| self.frames[d].1 + size.item_gap)
    }

    /// `roomOffsets` (`BookmarksBar.tsx:115`): a drag closes the room of the dragged chip and opens the room of
    /// the drop. Without a drag every chip sits in its place, and the list is empty.
    fn offsets(&self, dragging: bool, size: &BarSize) -> Vec<f32> {
        if !dragging {
            return Vec::new();
        }
        room_offsets(
            &self.children[..self.shown],
            self.dragged_id(),
            self.slot,
            self.room_width(size),
        )
    }

    /// `lineX` (`BookmarksBar.tsx:116`): the x of the drop line in the item row, when the spot is a slot of this
    /// bar.
    fn line_x(&self, offsets: &[f32], size: &BarSize) -> Option<f32> {
        let slot = self.slot?;
        Some(drop_line_x(
            &self.children[..self.shown],
            &self.frames,
            offsets,
            self.dragged_id(),
            slot,
            self.room_width(size),
        ))
    }
}

/// `frames[id]` (`BookmarksBar.tsx:110`): the start and the width of a chip in the item row. A chip that is not
/// measured yet starts where `barFit` put it and is 0 wide.
fn frame_of(bar: &PlaceholderBar, id: &str, start: f32, items: Option<[f32; 4]>) -> (f32, f32) {
    items
        .zip(bar.ui.rect(id))
        .map_or((start, 0.0), |(items, chip)| (chip[0] - items[0], chip[2]))
}

/// The drop zone of the bar (`resolve`, `BookmarksBar.tsx:130-149`; `hitAt`, `barDrag.ts:54-67`): `None` outside
/// the bar, and when a folder is over itself or its own subtree. `dragged` is `None` for a drop of links.
pub fn spot_at(bar: &PlaceholderBar, at: [f32; 2], dragged: Option<&str>) -> Option<DropSpot> {
    let [ox, oy, width, height] = bar.ui.rect(BAR)?;
    let laid = Layout::of(bar)?;
    let local = at[0] - ox;
    let inside = (ox..=ox + width).contains(&at[0]) && (oy..=oy + height).contains(&at[1]);
    if !inside {
        return None;
    }
    let gap = bar_size().item_gap;
    let spot = other_hit(bar, local).unwrap_or_else(|| zone_hit(bar, &laid, local, dragged, gap));
    let parent = match &spot {
        DropSpot::Into(into) | DropSpot::Slot { parent: into, .. } => into.as_str(),
    };
    (dragged.is_none_or(|dragged| !is_within(&bar.bookmarks, parent, dragged))).then_some(spot)
}

/// From the left edge of Other Bookmarks on, a drop goes into that folder (`BookmarksBar.tsx:135-138`).
fn other_hit(bar: &PlaceholderBar, local: f32) -> Option<DropSpot> {
    let other = bar.roots()?.other;
    let origin = bar.ui.rect(BAR)?[0];
    let other_x = bar.ui.rect(OTHER)?[0];
    (local >= other_x - origin).then_some(DropSpot::Into(other))
}

/// `zoneHitAt` over the chips that show, at `local` from the left edge of the bar. A slot is a slot of this bar.
fn zone_hit(
    bar: &PlaceholderBar,
    laid: &Layout,
    local: f32,
    dragged: Option<&str>,
    gap: f32,
) -> DropSpot {
    let nodes = &bar.bookmarks.nodes;
    let items: Vec<ZoneItem> = laid
        .frames
        .iter()
        .zip(&laid.children)
        .map(|((start, size), id)| ZoneItem {
            id: id.clone(),
            start: laid.items_x + start,
            size: *size,
            folder: matches!(nodes.get(id), Some(BookmarkNode::Folder { .. })),
        })
        .collect();
    match zone_hit_at(&items, local, dragged, gap) {
        DropSpot::Slot { slot, .. } => DropSpot::Slot {
            parent: laid.bar_id.clone(),
            slot: slot.min(laid.shown),
        },
        into => into,
    }
}

/// `track` (`barDrag.ts:76-83`): the drop spot under the pointer, and the folder whose spring delay is over.
pub fn track(
    bar: &mut PlaceholderBar,
    at: [f32; 2],
    dragged: Option<&str>,
    now: f64,
) -> Option<String> {
    let spot = spot_at(bar, at, dragged);
    bar.ui.set_spot(spot, now);
    bar.ui.spring_due(now)
}

#[cfg(test)]
mod tests {
    use ria_state::settings::SettingsBookmarksBar;

    use crate::settings::appearance::placeholder::update_settings;

    use super::*;
    use crate::bookmarks::bar::source::BarDrag;

    /// A bar 420 wide at (0, 84). Its item row is 352 wide and holds `gh` (60), `work` (70), `yt` (40) and `docs`
    /// (190), so `docs` hides behind More bookmarks. Other Bookmarks starts at x 360.
    fn placed() -> PlaceholderBar {
        let mut bar = PlaceholderBar::filled();
        bar.ui.report(BAR, [0.0, 84.0, 420.0, 30.0]);
        bar.ui.report(ITEMS, [8.0, 87.0, 352.0, 24.0]);
        bar.ui.report(OTHER, [360.0, 84.0, 52.0, 30.0]);
        for (id, x, w) in [
            ("gh", 8.0, 60.0),
            ("work", 68.0, 70.0),
            ("yt", 138.0, 40.0),
            ("docs", 178.0, 190.0),
        ] {
            bar.ui.report(id, [x, 87.0, w, 24.0]);
        }
        bar
    }

    #[test]
    fn the_drop_zone_hits_a_slot_a_folder_or_other_bookmarks() {
        let slot = |s| {
            Some(DropSpot::Slot {
                parent: "bar".into(),
                slot: s,
            })
        };
        assert_eq!(spot_at(&placed(), [20.0, 90.0], None), slot(0));
        assert_eq!(
            spot_at(&placed(), [100.0, 90.0], None),
            Some(DropSpot::Into("work".into()))
        );
        assert_eq!(
            spot_at(&placed(), [160.0, 90.0], None),
            slot(3),
            "past the last visible chip"
        );
        assert_eq!(
            spot_at(&placed(), [370.0, 90.0], None),
            Some(DropSpot::Into("other".into()))
        );
        assert_eq!(
            spot_at(&placed(), [425.0, 90.0], None),
            None,
            "right of the bar"
        );
        assert_eq!(
            spot_at(&placed(), [100.0, 120.0], None),
            None,
            "below the bar"
        );
        // The dragged chip is no target: the chips after it close its room.
        assert_eq!(
            spot_at(&placed(), [100.0, 90.0], Some("work")),
            slot(3),
            "the dragged chip leaves its room"
        );
        assert_eq!(
            spot_at(&placed(), [370.0, 90.0], Some("other")),
            None,
            "a folder does not drop into itself"
        );
        assert_eq!(
            spot_at(&placed(), [35.0, 90.0], Some("gh")),
            Some(DropSpot::Into("work".into())),
            "the dragged chip leaves its room"
        );
    }

    #[test]
    fn the_page_reserves_the_height_of_the_bar_only_when_the_bar_shows() {
        // `TabPane.tsx:150`: the bar is in the column of the tab pane, so the page starts below it.
        with_source(|bar| {
            assert_eq!(
                shown(bar).height(),
                0.0,
                "a fresh window: `bookmarksBar` is never"
            );
            update_settings(|s| {
                s.bookmarks_bar = SettingsBookmarksBar::Always;
                s.show_bookmarks = false;
            });
            assert_eq!(
                shown(bar).height(),
                0.0,
                "always, bookmarks hidden entirely"
            );
            update_settings(|s| s.show_bookmarks = true);
            for (mode, tab_url, placeholder, reserved, case) in [
                (
                    SettingsBookmarksBar::Always,
                    Some("https://ardia.example"),
                    false,
                    bookmarks_bar_height(),
                    "always, on a site",
                ),
                (
                    SettingsBookmarksBar::Always,
                    None,
                    false,
                    0.0,
                    "always, without a tab",
                ),
                (
                    SettingsBookmarksBar::NewTab,
                    Some("https://ardia.example"),
                    false,
                    0.0,
                    "new tab only, on a site",
                ),
                (
                    SettingsBookmarksBar::NewTab,
                    Some(""),
                    false,
                    bookmarks_bar_height(),
                    "new tab only, on a new tab",
                ),
                (SettingsBookmarksBar::Never, Some(""), false, 0.0, "never"),
                (
                    SettingsBookmarksBar::Never,
                    Some(""),
                    true,
                    bookmarks_bar_height(),
                    "never, layout placeholder",
                ),
            ] {
                update_settings(|s| s.bookmarks_bar = mode);
                bar.tab_url = tab_url.map(str::to_owned);
                bar.placeholder = placeholder;
                assert_eq!(shown(bar).height(), reserved, "{case}");
            }
        });
    }

    #[test]
    fn chips_that_do_not_fit_hide_behind_more_bookmarks() {
        let mut bar = placed();
        bar.ui.drag = Some(BarDrag {
            id: "gh".into(),
            grab: [0.0; 2],
            at: [0.0; 2],
            sidebar_edge: Default::default(),
        });
        bar.ui.spot = Some(DropSpot::Slot {
            parent: "bar".into(),
            slot: 2,
        });
        let laid = Layout::of(&bar).expect("the fixture has its roots");
        assert_eq!((laid.mounted, laid.shown), (4, 3));
        assert!(laid.overflow());
        let size = bar_size();
        assert_eq!(
            laid.offsets(true, &size),
            [0.0, -60.0, 0.0],
            "the chips after the dragged one close its room"
        );
        assert!(
            laid.offsets(false, &size).is_empty(),
            "without a drag every chip sits in its place"
        );
        assert_eq!(
            laid.line_x(&[0.0, -60.0, 0.0], &size),
            Some(100.0),
            "half a room before the chip at the slot"
        );
    }
}
