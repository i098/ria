// Ported from ardia apps/browser/src/components/sidebar/ClearDivider.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The divider between the pinned section and the list (`ClearDivider.tsx`): a dashed line, the "Pinned" fold at
//! its left, and "Tidy" and "Clear" at its right on hover.
//!
//! Changes from Ardia:
//! - The hover of the band and the fold button is in the list placeholder ([`super::model`]); the press colour of
//!   a button is its hover colour, as Rune draws no held state for a plain press area.
//! - The broom of "Tidy" is the `wand.and.rays` symbol: Ria has no tinted image asset for it.
//! - The line is the dashed border of a box `DASH_BOX_HEIGHT` tall, clipped to its bottom point, as Ardia draws
//!   it: Rune dashes a border on every side.
//! - The sidebar menu of a secondary press is a popover of the page with the rows of the list (pinned fold,
//!   Tidy, Close All Tabs), as the pinned folder menu draws its menu, in place of the native menu.

use rune::{El, PointerPress, Tx, el, row, text};

use super::model::{self, ListFixture, ListStore};
use crate::host::Host;
use crate::sidebar::kit::tokens::tab_row;
use crate::ui::floating::menu::{MenuRow, menu_separator};
use crate::ui::floating::popover::{Popover, PopoverWidth};
use crate::ui::motion::curve;
use crate::ui::primitives::{Divider, symbol};
use crate::ui::theme::look::{TypeSize, WeightName, sidebar_font, sidebar_line_height, weight};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, use_theme};

/// The clearance above and below the label (`LABEL_CLEARANCE`).
const LABEL_CLEARANCE: f32 = space::XS;
/// The pad of the band (`PADDING`, `TAB_ROW.contentLeft`).
const PADDING: f32 = tab_row::CONTENT_LEFT;
/// The box whose bottom border draws the line (`DASH_BOX_HEIGHT`).
const DASH_BOX_HEIGHT: f32 = 8.0;
/// The turn of the fold chevron (A-112).
const FOLD_TURN_MS: f32 = 150.0;

/// `PINNED_FOLD_TITLES` (`state/sidebar/pinnedFold.ts:11`).
pub const COLLAPSE_PINNED: &str = "Collapse Pinned Tabs";
pub const EXPAND_PINNED: &str = "Expand Pinned Tabs";

/// `bandHeight`: the tiny line height with its clearance.
pub fn band_height() -> f32 {
    sidebar_line_height(TypeSize::Tiny) + 2.0 * LABEL_CLEARANCE
}

/// What the divider shows (`DividerProps`).
pub struct DividerParts {
    /// The divider moves up by this much under docked tiles.
    pub lift: f32,
    pub clear: bool,
    pub tidy: bool,
    /// The pinned section shows, folded or not.
    pub pinned: Option<bool>,
}

/// `ClearDivider` (`ClearDivider.tsx:24-80`).
pub fn clear_divider<S: Host>(fixture: &ListFixture, parts: DividerParts) -> El {
    let theme = use_theme();
    let shown = fixture.divider_hovered;
    let fold = parts
        .pinned
        .filter(|collapsed| shown || *collapsed)
        .map(|collapsed| fold_button::<S>(&theme, collapsed, fixture.fold_hovered));
    let line = el().grow(1.0).h(1.0).clip_rounded(0.0).child(
        el().absolute(0.0, 1.0 - DASH_BOX_HEIGHT)
            .w_full()
            .h(DASH_BOX_HEIGHT)
            .border(1.0, theme.pinned_divider)
            .border_dash(2.0, 2.0),
    );
    let mut actions = Vec::new();
    if shown && parts.tidy {
        actions.push(divider_button::<S>(
            &theme,
            "Tidy",
            "Tidy Tabs",
            "wand.and.rays",
            |_| model::update(model::tidy),
        ));
    }
    if shown && parts.tidy && parts.clear {
        actions.push(
            Divider::new()
                .vertical()
                .thick()
                .length(9.0)
                .build()
                .ml(space::M),
        );
    }
    if shown && parts.clear {
        actions.push(divider_button::<S>(
            &theme,
            "Clear",
            "Clear unpinned tabs",
            "arrow.down",
            close_all_tabs::<S>,
        ));
    }
    let band = row()
        .key("clear-divider")
        .h(band_height())
        .mt(-parts.lift)
        .items_center()
        .px(PADDING)
        .children(fold)
        .child(line)
        .children(actions)
        .on_hover_change(|_: &mut S, inside, _: &mut Tx| {
            model::update(|f| f.divider_hovered = inside)
        })
        .on_secondary_press(|_: &mut S, at: PointerPress, _: &mut Tx| {
            model::update(|f| f.menu = Some((SIDEBAR_MENU.to_owned(), [at.x, at.y])))
        });
    band
}

/// The key of the sidebar menu in [`ListFixture::menu`].
pub const SIDEBAR_MENU: &str = "sidebar";

/// `openSidebarMenu` (`state/sidebar/menus.ts`) at the point of the press: the rows that act on the list.
pub fn sidebar_menu<S: Host>(fixture: &ListFixture) -> Option<El> {
    let (key, [x, y]) = fixture.menu.clone()?;
    if key != SIDEBAR_MENU {
        return None;
    }
    let fold = if fixture.pinned_collapsed {
        EXPAND_PINNED
    } else {
        COLLAPSE_PINNED
    };
    let rows = vec![
        MenuRow::new(fold)
            .icon("rectangle.compress.vertical")
            .on_press(|_: &mut S| {
                model::update(|f| {
                    f.pinned_collapsed ^= true;
                    f.menu = None;
                })
            })
            .build(),
        MenuRow::new("Tidy Tabs")
            .icon("wand.and.rays")
            .on_press(|_: &mut S| {
                model::update(|f| {
                    model::tidy(f);
                    f.menu = None;
                })
            })
            .build(),
        menu_separator(),
        MenuRow::new("Close All Tabs")
            .icon("xmark")
            .on_press(|s: &mut S| {
                close_all_tabs(s);
                model::update(|f| f.menu = None);
            })
            .build(),
    ];
    Some(
        Popover::<S>::new(PopoverWidth::S, y)
            .left(x)
            .on_dismiss(|_: &mut S, _| model::update(|f| f.menu = None))
            .build("sidebar-menu", || rune::col().children(rows)),
    )
}

/// `closeAllTabs` (`state/sidebar/clearTabs.ts`): every unpinned tab of the list closes.
fn close_all_tabs<S: Host>(s: &mut S) {
    let page = model::fixture();
    let tabs = {
        let rows = &s.ui().rows;
        model::Page {
            fixture: &page,
            rows,
        }
        .tabs()
    };
    let rows = &mut s.ui_mut().rows;
    for id in tabs {
        rows.close(&id);
    }
}

/// `FoldButton` (`ClearDivider.tsx:82-110`): the chevron turns from −90° folded to 0° open (A-112).
fn fold_button<S: Host>(theme: &Theme, collapsed: bool, hovered: bool) -> El {
    let label = if collapsed {
        EXPAND_PINNED
    } else {
        COLLAPSE_PINNED
    };
    let color = if hovered {
        theme.text_primary
    } else {
        theme.text_tertiary
    };
    let chevron = el()
        .size(10.0, 10.0)
        .mr(space::XS)
        .center()
        .rotate(if collapsed { -90f32.to_radians() } else { 0.0 })
        .rotate_motion(curve::ENTER.tween(FOLD_TURN_MS))
        .child(symbol("chevron.down", 8.0, WeightName::Semibold, color));
    row()
        .key("pinned-fold")
        .h(band_height())
        .items_center()
        .pr(space::M)
        .child(chevron)
        .child(tiny_label("Pinned", color))
        .label(label)
        .help(label)
        .role("button")
        .expanded(!collapsed)
        .on_hover_change(|_: &mut S, inside, _: &mut Tx| model::update(|f| f.fold_hovered = inside))
        .on_press(|_: &mut S| model::update(|f| f.pinned_collapsed ^= true))
}

/// `DividerButton` (`ClearDivider.tsx:112-131`).
fn divider_button<S: Host>(
    theme: &Theme,
    title: &str,
    label: &str,
    icon: &'static str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let color = theme.text_tertiary;
    let glyph = el().size(11.0, 11.0).mr(space::XS).center().child(symbol(
        icon,
        9.0,
        WeightName::Semibold,
        color,
    ));
    row()
        .key(format!("divider-{title}"))
        .h(band_height())
        .items_center()
        .pl(space::M)
        .child(glyph)
        .child(tiny_label(title, color))
        .label(label.to_owned())
        .help(label.to_owned())
        .role("button")
        .on_press(on_press)
}

fn tiny_label(title: &str, color: rune::Color) -> El {
    let mut style = sidebar_font(TypeSize::Tiny);
    style.weight = weight(WeightName::Medium);
    text(title.to_owned()).font(style).color(color)
}
