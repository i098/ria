// Ported from ardia apps/browser/src/components/bookmarks/FolderMenu.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! One panel of the folder menus (`FolderMenu`): its rows (`FolderRow`), the Empty row, the drop line (`MenuLine`),
//! the Open All and Add to Sidebar footer (`ActionRow`), and the drop zone of the panel.
//!
//! Changes from Ardia:
//! - The list is a Rune virtual list ([`El::virtual_rows`]) inside a scroll viewport: Rune mounts the rows in view,
//!   so `menuRows` and `menuScrollStep` have no port. Rune has no switch for the scroll indicator of one viewport,
//!   so the list shows the system indicator where the system shows overlay scroll bars.
//! - The zone of a panel (`registerDropZone`) is [`hit`] over the layout of the panel ([`lay`]); the drag of a row
//!   asks the panels, the deepest first. A row's anchor is worked out from its index and the scroll offset, so a
//!   child opens without a measure (`measureRect`).
//! - A closing panel is Rune's exit transition of the keyed panel: it takes no input while it leaves.
//! - The rows read the theme of the popover surface when the panel is built, as the virtual list builds them later.

use std::borrow::Cow;
use std::rc::Rc;
use std::time::Duration;

use ria_state::bookmarks::OpenAllMode;
use ria_state::browser::{BookmarkNode, Bookmarks};
use rune::{Anim, El, GrowthSpec, ScrollPos, ScrollSpec, Spring, col, el, row};

use super::folder_menus::{close_menus, drag_row, open_child, press_link};
use super::placement::{FAVICON_LEFT, Fit, PAD, fit_menu, folder_menu, menu_line_y};
use super::source::{
    FolderMenuAction, FolderMenuPanel, FolderMenuSource, FolderMenus, MenuRect, link_count,
    makes_group, with_fixture, with_menus,
};
use crate::bookmarks::bar::bar_item::{context_menu, node_parts};
use crate::bookmarks::bar::source::{
    DropSpot, MenuTarget, PlaceholderBar, ZoneItem, children_of, room_offsets, with_source,
    zone_hit_at,
};
use crate::bookmarks::bar::tokens::bookmarks_bar::{self, HOVER_IN, HOVER_OUT};
use crate::bookmarks::bar::tokens::{BarSize, DEFAULT_BAR_SIZE};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::menus::bookmarks::open_all_items;
use crate::ui::controls::button::press_over;
use crate::ui::floating::popover::{panel, popover_surface, popover_transition, row_radius};
use crate::ui::floating::{menu_row_fill, menu_separator};
use crate::ui::motion::curve;
use crate::ui::motion::motion::SpringSpec;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{Theme, TypeSize, WeightName, font, opacity, use_theme};

/// The size of the bar and of its menus (`useBarSize`).
pub fn size() -> BarSize {
    DEFAULT_BAR_SIZE
}

/// `useEased(on)` of `barMotion.ts`: a plate, a ring or the drop line eases in over `hoverIn` and out over
/// `hoverOut` (A-155, A-154).
// shortcut: a copy of the private `bar::motion::eased`, move both to one place when the bar module exports it.
pub fn eased(on: bool) -> Anim {
    Anim::new(curve::ENTER.tween(if on { HOVER_IN } else { HOVER_OUT }))
}

/// `useSlide` of `barMotion.ts`: a row or the drop line springs to its new offset (A-156, A-154).
// shortcut: a copy of the private `bar::motion::slide`, move both to one place when the bar module exports it.
pub fn slide() -> Anim {
    SpringSpec {
        response: std::f32::consts::TAU / 90.0,
        damping: 1.0,
    }
    .anim()
}

/// The facts of a full folder that the footer shows (`FolderMenu.tsx:49`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footer {
    pub links: usize,
    pub group: bool,
}

/// The layout of a panel: its rows, its footer, its place and the drag inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub ids: Vec<String>,
    pub footer: Option<Footer>,
    pub fit: Fit,
    /// `menu:<key>:<level>`, the zone of the panel.
    pub zone: String,
    /// `draggedHere`: the dragged node, when it is a row of this panel.
    pub dragged: Option<String>,
    /// `slotHere`: the drop slot, when it is in this panel, counted from the first row of the panel.
    pub slot: Option<usize>,
    pub offsets: Vec<f32>,
    pub scroll: f32,
}

/// The zone key of a panel (`FolderMenu.tsx:58`).
pub fn zone_key(panel: &FolderMenuPanel) -> String {
    format!("menu:{}:{}", panel.key, panel.level)
}

/// The height of the footer: the separator, four rows and the bottom room.
fn footer_height(size: &BarSize) -> f32 {
    1.0 + panel::SEPARATOR_GAP * 2.0 + 4.0 * size.menu_row + PAD
}

/// The layout of `panel` in `layer` (`FolderMenu.tsx:43-72`).
pub fn lay(
    bar: &PlaceholderBar,
    menus: &FolderMenus,
    panel: &FolderMenuPanel,
    layer: MenuRect,
) -> Laid {
    let size = size();
    let b = &bar.bookmarks;
    let ids: Vec<String> = children_of(b, &panel.parent)
        .iter()
        .skip(panel.from)
        .cloned()
        .collect();
    let footer = (panel.from == 0)
        .then(|| Footer {
            links: link_count(b, &panel.parent),
            group: makes_group(b, &panel.parent),
        })
        .filter(|f| f.links > 0);
    let zone = zone_key(panel);
    let drag = bar.ui.drag.as_ref();
    let dragged = drag.map(|d| d.id.clone()).filter(|id| ids.contains(id));
    let slot = match (&bar.ui.spot, &menus.spot_zone) {
        (Some(DropSpot::Slot { slot, .. }), Some(z)) if *z == zone => {
            Some(slot.saturating_sub(panel.from))
        }
        _ => None,
    };
    let offsets = if drag.is_some() {
        room_offsets(&ids, dragged.as_deref(), slot, size.menu_row)
    } else {
        vec![0.0; ids.len()]
    };
    // The open room of a drop from elsewhere makes the list one row taller.
    let extra = if slot.is_some() && dragged.is_none() {
        size.menu_row
    } else {
        0.0
    };
    let content = ids.len().max(1) as f32 * size.menu_row + PAD * 2.0 + extra;
    let fit = fit_menu(
        panel.anchor,
        panel.level,
        layer,
        &size,
        content,
        footer.map(|_| footer_height(&size)),
    );
    let scroll = menus.scroll.get(&zone).copied().unwrap_or(0.0);
    Laid {
        ids,
        footer,
        fit,
        zone,
        dragged,
        slot,
        offsets,
        scroll,
    }
}

/// The window rectangle of row `i` (`measureRect` of the row): the anchor of its child menu.
pub fn row_anchor(laid: &Laid, i: usize) -> MenuRect {
    let size = size();
    let place = laid.fit.place;
    [
        place.x + panel::ROW_INSET,
        place.y + PAD + i as f32 * size.menu_row - laid.scroll,
        place.width - panel::ROW_INSET * 2.0,
        size.menu_row,
    ]
}

/// The drop zone of a panel (`registerDropZone`, `FolderMenu.tsx:75-86`): the spot at `at` in window points, or
/// `None` outside the panel and for a retained panel. The scroll offset of the list counts.
pub fn hit(
    laid: &Laid,
    panel: &FolderMenuPanel,
    b: &Bookmarks,
    at: [f32; 2],
    dragged: Option<&str>,
) -> Option<DropSpot> {
    let place = laid.fit.place;
    let outside = at[0] < place.x
        || at[0] > place.x + place.width
        || at[1] < place.y
        || at[1] > place.y + laid.fit.height;
    if panel.retained || outside {
        return None;
    }
    let row = size().menu_row;
    let items: Vec<ZoneItem> = laid
        .ids
        .iter()
        .enumerate()
        .map(|(i, id)| ZoneItem {
            id: id.clone(),
            start: PAD + i as f32 * row,
            size: row,
            folder: matches!(b.nodes.get(id), Some(BookmarkNode::Folder { .. })),
        })
        .collect();
    let here = dragged.filter(|d| laid.ids.iter().any(|id| id == d));
    Some(
        match zone_hit_at(&items, at[1] - place.y + laid.scroll, here, 0.0) {
            DropSpot::Slot { slot, .. } => DropSpot::Slot {
                parent: panel.parent.clone(),
                slot: panel.from + slot,
            },
            into => into,
        },
    )
}

/// `ChipIcon` with `MENU_ICON`: the favicon of a link, or the folder symbol, in the icon slot.
pub fn node_icon(theme: &Theme, url: Option<&str>, image: Option<&str>, favicon_size: f32) -> El {
    let slot = el().size(panel::ICON_SLOT, panel::ICON_SLOT).center();
    match url {
        Some(url) => {
            let mut props = FaviconProps::new(url);
            props.favicon = image.map(Into::into);
            props.size = favicon_size;
            props.profile_id = Some("default".into());
            slot.child(favicon(&*PlaceholderFavicons::themed(theme.dark), &props))
        }
        None => slot.child(symbol(
            "folder",
            panel::ICON_SIZE,
            WeightName::Regular,
            theme.icon,
        )),
    }
}

/// What a row draws.
#[derive(Clone, Debug)]
struct RowData {
    id: String,
    title: String,
    url: Option<String>,
    favicon: Option<String>,
    folder: bool,
    /// Its child menu shows.
    open: bool,
    drop_into: bool,
    dragging: bool,
    offset: f32,
}

/// `FolderMenu` (`FolderMenu.tsx:43-170`): the panel at its place, with its list, the drop line and the footer. A
/// retained panel stays built, hidden and without input.
pub fn folder_menu<S: Host>(
    bar: &PlaceholderBar,
    menus: &FolderMenus,
    panel: &FolderMenuPanel,
    layer: MenuRect,
) -> El {
    let size = size();
    let laid = lay(bar, menus, panel, layer);
    let place = laid.fit.place;
    let child_open = menus
        .live()
        .find(|p| p.level == panel.level + 1)
        .map(|p| p.parent.clone());
    let drop_into = match &bar.ui.spot {
        Some(DropSpot::Into(id)) => Some(id.clone()),
        _ => None,
    };
    let rows: Vec<RowData> = laid
        .ids
        .iter()
        .zip(&laid.offsets)
        .filter_map(|(id, offset)| {
            let node = bar.bookmarks.nodes.get(id)?;
            let (title, url, image) = node_parts(node);
            Some(RowData {
                id: id.clone(),
                title: if title.is_empty() {
                    url.unwrap_or("").to_owned()
                } else {
                    title.to_owned()
                },
                url: url.map(str::to_owned),
                favicon: image.map(str::to_owned),
                folder: url.is_none(),
                open: child_open.as_deref() == Some(id),
                drop_into: drop_into.as_deref() == Some(id),
                dragging: laid.dragged.as_deref() == Some(id),
                offset: *offset,
            })
        })
        .collect();
    let any_drag = bar.ui.drag.is_some();
    let line_y = laid.slot.map(|s| {
        menu_line_y(
            &laid.ids,
            &laid.offsets,
            laid.dragged.as_deref(),
            s,
            size.menu_row,
        )
    });
    let (key, level, parent) = (panel.key.clone(), panel.level, panel.parent.clone());
    let content = move || {
        let theme = use_theme();
        let mut body = col().w(place.width).child(list::<S>(
            &theme, &laid, rows, &key, level, any_drag, line_y,
        ));
        if let Some(footer) = laid.footer {
            body = body.child(footer_rows::<S>(&theme, &parent, footer));
        }
        body
    };
    let mut out = el()
        .key(format!("folder-menu-{}:{}", panel.level, panel.key))
        .absolute(place.x - layer[0], place.y - layer[1])
        .w(place.width)
        .child(popover_surface(false, content))
        .transition(popover_transition(false, false));
    if panel.retained {
        out = out.opacity(0.0).inert().a11y_hidden();
    }
    out
}

/// The scrolling list of a panel, its Empty row and its drop line (`FolderMenu.tsx:96-145`).
fn list<S: Host>(
    theme: &Theme,
    laid: &Laid,
    rows: Vec<RowData>,
    panel_key: &str,
    level: usize,
    any_drag: bool,
    line_y: Option<f32>,
) -> El {
    let size = size();
    let width = laid.fit.place.width;
    let zone = laid.zone.clone();
    let mut viewport = col()
        .key(format!("{}/list", laid.zone))
        .w(width)
        .h(laid.fit.list)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(move |pos: ScrollPos| {
            with_menus(|m| {
                m.scroll.insert(zone.clone(), pos.offset[1]);
            })
        })
        .child(el().h(PAD));
    let extra = if laid.slot.is_some() && laid.dragged.is_none() {
        size.menu_row
    } else {
        0.0
    };
    if rows.is_empty() {
        // `FolderMenu.tsx:139-145`: a folder without children shows Empty.
        viewport = viewport.child(
            row_frame(width).child(
                Text::new("Empty")
                    .size(TypeSize::Body)
                    .color(theme.text_tertiary)
                    .lines(1)
                    .build(),
            ),
        );
    } else {
        let rows = Rc::new(rows);
        let (key_rows, build_rows) = (rows.clone(), rows.clone());
        let (theme, panel_key) = (theme.clone(), panel_key.to_owned());
        viewport = viewport.child(
            col()
                .key(format!("{}/rows", laid.zone))
                .w(width)
                .growth(GrowthSpec {
                    spring: Spring::NONE,
                    ..GrowthSpec::default()
                })
                .virtual_rows(
                    rows.len(),
                    size.menu_row,
                    move |_: &S, i| Cow::Owned(format!("folder-row-{level}-{}", key_rows[i].id)),
                    move |_: &S, i| {
                        folder_row::<S>(&theme, &build_rows[i], &panel_key, level, width, any_drag)
                    },
                ),
        );
    }
    viewport = viewport.child(el().h(PAD + extra));
    // `MenuLine` (`FolderMenu.tsx:189-209`): the accent line eases in and springs to its y.
    let line = el()
        .absolute(FAVICON_LEFT, -bookmarks_bar::DROP_LINE / 2.0)
        .w(width - FAVICON_LEFT - panel::INSET)
        .h(bookmarks_bar::DROP_LINE)
        .radius(bookmarks_bar::drop_line_radius())
        .fill(theme.accent)
        .offset(0.0, line_y.unwrap_or(0.0) - laid.scroll)
        .offset_motion(slide())
        .opacity(if line_y.is_some() { 1.0 } else { 0.0 })
        .opacity_motion(eased(line_y.is_some()))
        .inert();
    el().w(width).h(laid.fit.list).child(viewport).child(line)
}

/// `RowFrame` (`FolderMenu.tsx:211-223`): a `menuRow` tall row inset in the panel, with the hover and press plate.
fn row_frame(width: f32) -> El {
    let size = size();
    row()
        .w(width - panel::ROW_INSET * 2.0)
        .h(size.menu_row)
        .mx(panel::ROW_INSET)
        .px(panel::ROW_PADDING)
        .gap(panel::ICON_GAP)
        .items_center()
        .radius(row_radius())
}

/// The hover and press fills of a row (`menuRowFill`), eased like the plate of a chip.
fn lit(frame: El, theme: &Theme) -> El {
    let fill = menu_row_fill(theme, false);
    frame
        .hover(fill)
        .press(press_over(fill, menu_row_fill(theme, true)))
        .hover_motion(eased(true), eased(false))
}

/// A full-size layer of a row that eases in while `on`: the plate or the drop ring.
fn row_layer(on: bool) -> El {
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(row_radius())
        .opacity(if on { 1.0 } else { 0.0 })
        .opacity_motion(eased(on))
        .inert()
}

/// The frame of a row: the plate, the drop ring, the icon, the title and the chevron of a folder.
fn row_body(theme: &Theme, d: &RowData, width: f32, any_drag: bool) -> El {
    // `(hovered && !anyDrag) || open || dropInto` shows the plate.
    let plate = row_layer(d.open || d.drop_into).fill(menu_row_fill(theme, false));
    let ring = row_layer(d.drop_into).border(bookmarks_bar::DROP_RING, theme.accent);
    let mut frame = row_frame(width)
        .child(plate)
        .child(ring)
        .child(node_icon(
            theme,
            d.url.as_deref(),
            d.favicon.as_deref(),
            folder_menu::FAVICON,
        ))
        .child(
            Text::new(d.title.as_str())
                .size(TypeSize::Body)
                .color(theme.text_primary)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
        );
    if d.folder {
        frame = frame.child(
            el().size(folder_menu::CHEVRON_BOX, folder_menu::CHEVRON_BOX)
                .center()
                .child(symbol(
                    "chevron.right",
                    font(TypeSize::Caption).size - 1.0,
                    WeightName::Semibold,
                    theme.text_secondary,
                )),
        );
    }
    if any_drag { frame } else { lit(frame, theme) }
}

/// The press of a row: a link opens in the mode of the press, a folder opens its child menu. Rune also sends the
/// release that ended the drag of the row as its press; that press does nothing.
fn press_row<S: Host>(s: &mut S, id: &str, url: Option<&str>, panel_key: &str, mods: rune::Mods) {
    if !with_source(|bar| bar.ui.takes_press(id)) {
        return;
    }
    match url {
        Some(url) => press_link(s, url, mods, false),
        None => with_fixture(|f| open_child(f, panel_key, id, false)),
    }
}

/// A rest of `hoverOpenMs` on a row without a drag: a folder opens its child menu, a link closes the deeper menus.
fn rest_on_row(id: &str, folder: bool, panel_key: &str, level: usize) {
    with_fixture(|f| {
        if f.bar.ui.drag.is_some() {
            return;
        }
        if folder {
            open_child(f, panel_key, id, false);
        } else {
            f.menus.close_above(level);
        }
    })
}

/// `FolderRow` (`FolderMenu.tsx:244-323`): the icon, the title and the chevron of a folder. A press opens a folder
/// or a link, a rest of `hoverOpenMs` opens a folder or closes the deeper menus, and a drag moves the bookmark.
fn folder_row<S: Host>(
    theme: &Theme,
    d: &RowData,
    panel_key: &str,
    level: usize,
    width: f32,
    any_drag: bool,
) -> El {
    let (id, url, key, folder) = (d.id.clone(), d.url.clone(), panel_key.to_owned(), d.folder);
    let (press_id, press_url, press_key) = (id.clone(), url.clone(), key.clone());
    let (hover_id, hover_key) = (id.clone(), key.clone());
    let (drag_id, menu_id) = (id.clone(), id.clone());
    let mut out = el()
        .key(format!("folder-row-{level}-{id}"))
        .w(width)
        .child(row_body(theme, d, width, any_drag))
        .role("menuitem")
        .label(d.title.clone())
        .offset(0.0, d.offset)
        .offset_motion(slide())
        .opacity(if d.dragging { 0.0 } else { 1.0 })
        .on_press_tx(move |s: &mut S, tx: &mut rune::Tx| {
            press_row(s, &press_id, press_url.as_deref(), &press_key, tx.mods())
        })
        .on_secondary_press(move |s: &mut S, _, _| {
            context_menu(s, MenuTarget::Node(menu_id.clone()))
        })
        .hover_delays(
            Duration::from_millis(folder_menu::HOVER_OPEN_MS),
            Duration::ZERO,
        )
        .on_hover_change(move |_: &mut S, on: bool, _: &mut rune::Tx| {
            if on {
                rest_on_row(&hover_id, folder, &hover_key, level);
            }
        })
        .on_drag(move |s: &mut S, g: &mut rune::Drag, tx: &mut rune::Tx| {
            drag_row(s, &drag_id, &key, g, tx)
        });
    if let Some(url) = url {
        out = out
            .help(url.clone())
            .on_middle_press(move |s: &mut S, tx: &mut rune::Tx| {
                press_link(s, &url, tx.mods(), true)
            });
    }
    out
}

/// The footer of a full folder (`FolderMenu.tsx:146-167`): the three Open All rows and Add to Sidebar as Group.
fn footer_rows<S: Host>(theme: &Theme, parent: &str, footer: Footer) -> El {
    let width = size().menu_width;
    let mut out = col().w(width).pb(PAD).child(menu_separator());
    for item in open_all_items(footer.links, None) {
        let mode = match item.id.as_str() {
            "openAllWindow" => OpenAllMode::Window,
            "openAllIncognito" => OpenAllMode::Incognito,
            _ => OpenAllMode::Tabs,
        };
        let folder = parent.to_owned();
        out = out.child(action_row::<S>(
            theme,
            width,
            item.symbol.as_deref(),
            &item.title,
            false,
            move |s: &mut S| {
                close_menus(s);
                with_fixture(|f| {
                    f.act(FolderMenuAction::OpenAll {
                        folder: folder.clone(),
                        mode,
                    })
                });
            },
        ));
    }
    let folder = parent.to_owned();
    out.child(action_row::<S>(
        theme,
        width,
        Some("sidebar.left"),
        "Add to Sidebar as Group",
        !footer.group,
        move |s: &mut S| {
            close_menus(s);
            with_fixture(|f| f.act(FolderMenuAction::AddToSidebar(folder.clone())));
        },
    ))
}

/// `ActionRow` (`FolderMenu.tsx:225-242`): a symbol and a title; a disabled row is faded and takes no input.
fn action_row<S: Host>(
    theme: &Theme,
    width: f32,
    icon: Option<&str>,
    title: &str,
    disabled: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let slot = el().size(panel::ICON_SLOT, panel::ICON_SLOT).center();
    let slot = match icon {
        Some(name) => slot.child(symbol(
            name,
            panel::ICON_SIZE,
            WeightName::Regular,
            theme.icon,
        )),
        None => slot,
    };
    let frame = row_frame(width).child(slot).child(
        Text::new(title)
            .size(TypeSize::Body)
            .color(theme.text_primary)
            .lines(1)
            .build()
            .grow(1.0)
            .shrink(),
    );
    let out = el().w(width).role("menuitem").label(title.to_owned());
    if disabled {
        return out.child(frame).opacity(opacity::DISABLED).inert();
    }
    out.child(lit(frame, theme)).on_press(on_press)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::bar::source::BarDrag;

    const LAYER: MenuRect = [0.0, 0.0, 1000.0, 600.0];

    fn panel(parent: &str, from: usize) -> FolderMenuPanel {
        FolderMenuPanel {
            key: super::super::source::panel_key(parent, from),
            parent: parent.into(),
            from,
            anchor: [40.0, 40.0, 60.0, 24.0],
            level: 0,
            retained: false,
        }
    }

    #[test]
    fn a_full_folder_has_a_footer_and_an_overflow_menu_starts_at_its_first_hidden_row() {
        let bar = PlaceholderBar::filled();
        let menus = FolderMenus::default();
        let work = lay(&bar, &menus, &panel("work", 0), LAYER);
        assert_eq!(work.ids, ["ria", "rune", "reading"]);
        assert_eq!(
            work.footer,
            Some(Footer {
                links: 3,
                group: true
            })
        );
        let more = lay(&bar, &menus, &panel("bar", 6), LAYER);
        assert_eq!(more.ids, ["rust", "ddg", "spotify"]);
        assert_eq!(more.footer, None);
        let empty = lay(&bar, &menus, &panel("news", 0), LAYER);
        assert!(empty.ids.is_empty());
        assert_eq!(empty.footer, None);
        assert_eq!(empty.fit.list, size().menu_row + PAD * 2.0);
    }

    #[test]
    fn a_drag_over_a_panel_finds_a_slot_or_a_folder_and_opens_room() {
        let mut bar = PlaceholderBar::filled();
        let mut menus = FolderMenus::default();
        let p = panel("work", 0);
        let laid = lay(&bar, &menus, &p, LAYER);
        let row = size().menu_row;
        let top = laid.fit.place.y + PAD;
        let x = laid.fit.place.x + 20.0;
        let at = |i: f32| [x, top + i * row];
        assert_eq!(
            hit(&laid, &p, &bar.bookmarks, at(1.2), Some("gh")),
            Some(DropSpot::Slot {
                parent: "work".into(),
                slot: 1
            })
        );
        assert_eq!(
            hit(&laid, &p, &bar.bookmarks, at(2.5), Some("gh")),
            Some(DropSpot::Into("reading".into()))
        );
        assert_eq!(hit(&laid, &p, &bar.bookmarks, [x, 0.0], Some("gh")), None);
        bar.ui.drag = Some(BarDrag {
            id: "gh".into(),
            grab: [0.0, 0.0],
            at: at(1.2),
            sidebar_edge: Default::default(),
        });
        bar.ui.spot = Some(DropSpot::Slot {
            parent: "work".into(),
            slot: 1,
        });
        menus.spot_zone = Some(zone_key(&p));
        let open = lay(&bar, &menus, &p, LAYER);
        assert_eq!(open.offsets, [0.0, row, row]);
        assert_eq!(open.fit.list, laid.fit.list + row);
    }

    #[test]
    fn a_scrolled_list_moves_the_anchor_of_a_row() {
        let bar = PlaceholderBar::filled();
        let mut menus = FolderMenus::default();
        let p = panel("work", 0);
        let flat = lay(&bar, &menus, &p, LAYER);
        menus.scroll.insert(zone_key(&p), 10.0);
        let scrolled = lay(&bar, &menus, &p, LAYER);
        assert_eq!(row_anchor(&scrolled, 2)[1], row_anchor(&flat, 2)[1] - 10.0);
    }
}
