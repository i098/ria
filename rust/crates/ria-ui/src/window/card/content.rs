// Ported from ardia apps/browser/src/components/window/ContentCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The content card of the browser window: the rounded card inside the window frame, a pane for each tab that
//! shows, the bar of each pane, the window toolbar over the focused pane, the split dividers and the focus ring
//! (`ContentCard.tsx:46-238`).
//!
//! Changes from Ardia:
//! - The stores are [`CardStore`] over the placeholder card and the window's split source; `RIA_CARD` seeds a proof
//!   scene (see [`super::state`]), and ⇧⌘S (`Show Tabs in Sidebar`) moves the tabs and the address field between
//!   the strip and the sidebar, which drops or gives back the toolbar.
//! - `TabPane` (#324) and the toolbar (#319) are not built: a pane draws the tab's title and address in place of
//!   its page, an empty tab the split's empty state or [`super::empty_card`], and the toolbar row draws its controls
//!   at the geometry of the pane. The peek, the plugin page bars, the frozen page and the beside-peek popovers are
//!   their own issues.
//! - The card measures itself with `on_layout`, so the dock hold (`whenDockStill`) has no dock to wait for until
//!   the sidebar dock (#315) lands, and the toolbar extensions width is zero until the extensions store reports it.
//! - The new tab page does not linger yet: no tab switch of the placeholder opens a page over a new tab.

use rune::{Cx, El, Key, KeyEvent, Tx, col, el};

use super::chrome::{CardChrome, PaneBar, developer_bar_shown};
use super::empty_card;
use super::frame::card_frame_of;
use super::geometry::{GeometryOptions, NO_TOOLBAR, Rect, ToolbarGeometry, toolbar_geometry};
use super::overlays_root::window_overlays;
use super::pane_layout::PaneLayout;
use super::state::{
    CardSource, CardStore, PlaceholderCard, chrome_of, measure, pane_bars, pane_rects, rect_of,
    with_card,
};
use super::theme_scope::{ThemeFacts, profile_theme, theme_scope};
use super::window_profile::{self, NativeProfile};
use crate::host::Host;
use crate::plugins::chrome::page_bar_buttons::bar as developer_bar;
use crate::sidebar::address_bar::placeholder::set_url_anchor;
use crate::sidebar::kit::hover::Rect as AnchorRect;
use crate::split_view::focus_ring::ring;
use crate::split_view::placeholder::{PlaceholderSplits, SplitCase};
use crate::split_view::{self, SplitState, WINDOW_RADIUS, dividers, drop_zones, empty_pane, toast};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::theme::opaque_tint;
use crate::ui::theme::{ToolbarRow, TypeSize, WeightName, space, use_theme, use_toolbar_row};

/// The key of the measured card area.
const AREA: &str = "window-card";
/// The key of the shell's window column, whose size is the window's.
const WINDOW: &str = "window";

/// `TOOLBAR_TRAILING` (`lib/toolbarRow.ts:24`).
const ITEM_GAP: f32 = 2.0;
const EXTENSION_ICON: f32 = 16.0;
const SPLIT_GLYPH: f32 = 15.0;

/// `fieldAloneInsetOf` (`lib/toolbarRow.ts:27-30`): the field keeps clear of the card's rounded corner.
fn field_alone_inset(row: ToolbarRow, card_radius: f32) -> f32 {
    let top = row.center - row.field / 2.0;
    if top + row.field_radius >= card_radius {
        top
    } else {
        card_radius - row.field_radius
    }
}

/// `urlFieldRight` (`Toolbar.tsx:59-60`, `toolbarTrailing` of `lib/toolbarRow.ts:32-44`): the room right of the
/// address field.
// shortcut: no pinned extensions (width 0), add the pinned width when the extensions store reports it.
pub fn url_field_right(split: bool, row: ToolbarRow, card_radius: f32) -> f32 {
    if !split {
        return field_alone_inset(row, card_radius);
    }
    let icon_inset = (row.extension_button - EXTENSION_ICON) / 2.0;
    let ink_gap = ITEM_GAP + 2.0 * icon_inset;
    let split_inset = (row.button - SPLIT_GLYPH) / 2.0;
    let split_ink = ink_gap - split_inset + 2.0 * row.button - split_inset;
    split_ink + ink_gap
}

/// `geometryFor` (`ContentCard.tsx:98-103`): the toolbar geometry of a pane at `rect` in a card `size` large.
fn geometry_for(
    card: &dyn CardStore,
    chrome: CardChrome,
    rect: Option<Rect>,
    width: f32,
    radius: f32,
) -> ToolbarGeometry {
    let Some(rect) = rect.filter(|_| chrome != CardChrome::None) else {
        return NO_TOOLBAR;
    };
    let leading = rect.x == 0.0 && rect.y == 0.0;
    let trailing = if rect.y == 0.0 && rect.x + rect.width == width {
        card.caption_room()
    } else {
        0.0
    };
    toolbar_geometry(GeometryOptions {
        sidebar_button: leading && card.show_sidebar_button(),
        trailing,
        card_radius: radius,
    })
}

/// `Show Tabs in Sidebar` (⇧⌘S, `CommandTable`): the chord of the View menu entry.
fn is_tab_layout_chord(key: &KeyEvent) -> bool {
    let m = key.mods;
    let s = match &key.key {
        Key::Command(c) => c.eq_ignore_ascii_case(&'s'),
        Key::Text(t) => t.eq_ignore_ascii_case("s"),
        _ => false,
    };
    s && m.cmd && m.shift && !m.ctrl && !m.alt
}

fn on_key<S: Host>(state: &mut S, key: &KeyEvent, tx: &mut Tx) -> bool {
    if is_tab_layout_chord(key) {
        with_card(PlaceholderCard::toggle_tab_layout);
        return true;
    }
    split_view::chord(key).is_some_and(|c| split_view::command(state, c, tx))
}

/// `ContentCard`: the card of the window, under the theme scope of the window's profile.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let split_ui = &state.ui().split;
    let card = CardSource::new(split_ui.source());
    let facts = ThemeFacts {
        dark: card.card.dark.unwrap_or_else(|| cx.system_dark()),
        compact_toolbar: card.card.compact_toolbar,
        ..ThemeFacts::default()
    };
    let window = cx.layout_size(WINDOW).unwrap_or([0.0, 0.0]);
    theme_scope(false, profile_theme("profile-1", facts), facts, || {
        card_view::<S>(&card, split_ui, window)
    })
}

fn card_view<S: Host>(card: &CardSource, split_ui: &SplitState, window: [f32; 2]) -> El {
    let theme = use_theme();
    let row = use_toolbar_row();
    let frame = card_frame_of(card.page_frame_inset(), card.interface_scale());
    let radius = frame.page.radius as f32;
    let size = card.card.size;
    let layout = pane_rects(card, size, frame.page.split_gap as f32);
    let chrome = chrome_of(card);
    let split = card.split();
    let fullscreen = card.fullscreen_tab();
    let active = card.active_tab();
    let active_rect = active.as_deref().and_then(|tab| layout.pane(tab));
    report_url_anchor(card, chrome, active_rect, size[0], radius, row);

    let mut area = el()
        .key(AREA)
        .w_full()
        .h_full()
        .on_layout(move |_: &mut S, rect| measure(rect, window, WINDOW_RADIUS as f32))
        .on_key(on_key::<S>)
        .on_visible(|s: &mut S, shown, _| {
            if shown && with_card(|c| std::mem::take(&mut c.stacked)) {
                s.ui_mut().split.data = PlaceholderSplits::new(SplitCase::Stacked);
            }
        });
    // `size.width > 0 && shown.map(...)` (`ContentCard.tsx:172`): no pane draws before the first measure.
    if size[0] > 0.0 {
        let bars = pane_bars(card, &layout);
        area = area.children(bars.into_iter().filter_map(|(tab, bar)| {
            let rect = rect_of(&layout, &tab)?;
            Some(pane::<S>(
                card, split_ui, &layout, &tab, rect, bar, chrome, radius,
            ))
        }));
        if let (CardChrome::Window { .. }, Some(rect)) = (chrome, active_rect) {
            let url = active.as_deref().and_then(|t| card.tab(t)).map(|t| t.url);
            let g = geometry_for(card, chrome, Some(rect), size[0], radius);
            area = area.child(
                toolbar(
                    g,
                    rect.width,
                    split.is_some(),
                    row,
                    &url.unwrap_or_default(),
                )
                .key("window-toolbar")
                .absolute(rect.x, rect.y),
            );
        }
    }
    if split.is_some() && fullscreen.is_none() {
        area = area.children(dividers::view::<S>(split_ui, &layout.dividers, size));
        if let (Some(rect), Some(origin)) = (active_rect, card.card.origin) {
            let r = ring(rect, &frame.page, origin, window, WINDOW_RADIUS as f32);
            let color = theme.power_up_color.unwrap_or(theme.accent);
            area = area.child(
                el().key("split-focus-ring")
                    .absolute(r.rect.x, r.rect.y)
                    .size(r.rect.width, r.rect.height)
                    .corners(r.corners)
                    .border(r.width, color),
            );
        }
    }
    if fullscreen.is_none() {
        area = area.children(drop_zones::view::<S>(split_ui, size));
    }
    let profile = NativeProfile {
        selection: active.unwrap_or_default(),
        ..NativeProfile::default()
    };
    let overlays = window_overlays(toast::view::<S>(split_ui.source()).into_iter().collect());
    el().key("content-card")
        .w_full()
        .h_full()
        .padding(frame.page.inset as f32)
        .fill(opaque_tint(&theme.backdrop, theme.dark)[0])
        .child(area)
        .child(window_profile::view(&profile))
        .children(overlays)
}

/// `setUrlAnchor` (`ContentCard.tsx:106-116`): the address field of the focused pane, in window points.
fn report_url_anchor(
    card: &dyn CardStore,
    chrome: CardChrome,
    rect: Option<Rect>,
    width: f32,
    radius: f32,
    row: ToolbarRow,
) {
    let (Some(origin), Some(rect)) = (with_card(|c| c.origin), rect) else {
        return;
    };
    if chrome == CardChrome::None {
        return;
    }
    let g = geometry_for(card, chrome, Some(rect), width, radius);
    set_url_anchor(AnchorRect {
        x: origin[0] + rect.x + g.url_left,
        y: origin[1] + rect.y,
        width: rect.width
            - g.url_left
            - url_field_right(card.split().is_some(), row, g.card_radius)
            - g.trailing,
        height: row.height,
    });
}

/// One pane (`TabPane` of `ContentCard.tsx:173-207`): the card fill, the pane's bar, the developer bar and the
/// page. A pane that `fills` the card at its origin keeps the card's corners.
#[allow(clippy::too_many_arguments)]
fn pane<S: Host>(
    card: &CardSource,
    split_ui: &SplitState,
    layout: &PaneLayout,
    tab: &str,
    rect: Rect,
    bar: PaneBar,
    chrome: CardChrome,
    radius: f32,
) -> El {
    let theme = use_theme();
    let row = use_toolbar_row();
    let size = card.card.size;
    let focused = card.active_tab().as_deref() == Some(tab);
    let in_split = card
        .split()
        .is_some_and(|s| s.tabs().iter().any(|t| t == tab));
    let fullscreen = card.fullscreen_tab().as_deref() == Some(tab);
    let info = card.tab(tab);
    let url = info.as_ref().map(|t| t.url.clone()).unwrap_or_default();
    let mut body = col().w_full().h_full();
    body = match bar {
        PaneBar::Toolbar => {
            let g = geometry_for(card, chrome, Some(rect), size[0], radius);
            body.child(toolbar(g, rect.width, in_split, row, &url))
        }
        // The window toolbar draws over a backdrop; a spacer keeps the row of a pane that does not show.
        PaneBar::Backdrop | PaneBar::Spacer => body.child(el().w_full().h(row.height)),
        PaneBar::AutoHide(_) | PaneBar::None => body,
    };
    if focused
        && developer_bar_shown(
            chrome,
            card.developer_mode(),
            card.small_window(),
            fullscreen,
        )
    {
        body = body.child(developer(&url));
    }
    let page = match info {
        Some(info) if !info.url.is_empty() => page(&info.title, &info.url),
        _ if in_split => empty_pane::view::<S>(split_ui, tab, focused),
        _ if card.new_tab_card() => empty_card::view::<S>(tab),
        _ => el(),
    };
    let covered = layout.linger_id.is_some() && focused;
    el().key(format!("card-pane-{tab}"))
        .absolute(rect.x, rect.y)
        .size(rect.width, rect.height)
        .radius(radius)
        .clip_rounded(radius)
        .fill(theme.card)
        .opacity(if covered { 0.0 } else { 1.0 })
        .child(body.child(el().w_full().grow(1.0).child(page)))
}

/// The page of a tab in place of its web view: the title and the address.
fn page(title: &str, url: &str) -> El {
    col()
        .w_full()
        .h_full()
        .center()
        .gap(space::XS)
        .px(space::XL)
        .child(Text::new(title).size(TypeSize::Title).lines(1).build())
        .child(
            Text::new(url)
                .size(TypeSize::Small)
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build(),
        )
}

/// The developer bar of a pane without a toolbar (`DEVELOPER_BAR`): the address in small type.
pub fn developer(url: &str) -> El {
    el().key("developer-bar")
        .w_full()
        .h(developer_bar::HEIGHT)
        .px(developer_bar::LEADING_EDGE)
        .center_y()
        .child(
            Text::new(url)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .lines(1)
                .build(),
        )
}

/// The toolbar row of a pane at its geometry: the sidebar button, back, forward and reload at their centres, and
/// the address field from `url_left` to the trailing room.
pub fn toolbar(g: ToolbarGeometry, width: f32, split: bool, row: ToolbarRow, url: &str) -> El {
    let theme = use_theme();
    let button = |name: &'static str, center: f32| {
        el().key(name)
            .absolute(center - row.button / 2.0, row.center - row.button / 2.0)
            .size(row.button, row.button)
            .center()
            .child(symbol(name, 16.0, WeightName::Regular, theme.icon))
    };
    let field_width =
        (width - g.url_left - url_field_right(split, row, g.card_radius) - g.trailing).max(0.0);
    el().size(width, row.height)
        .children(g.sidebar_button.map(|c| button("sidebar.left", c)))
        .child(button("chevron.left", g.back))
        .child(button("chevron.right", g.forward))
        .child(button("arrow.clockwise", g.reload))
        .child(
            el().key("url-field")
                .absolute(g.url_left, row.center - row.field / 2.0)
                .size(field_width, row.field)
                .radius(row.field_radius)
                .fill(theme.url_pill)
                .px(space::M)
                .center_y()
                .child(
                    Text::new(url)
                        .size(TypeSize::Body)
                        .tone(|r| r.text_secondary)
                        .lines(1)
                        .build(),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::TOOLBAR_ROWS;

    #[test]
    fn the_field_keeps_clear_of_the_corner_and_of_the_split_buttons() {
        let row = TOOLBAR_ROWS[0];
        // The field sits 6.2 from the top; a radius past 14.2 pushes it in.
        assert!((url_field_right(false, row, 7.0) - 6.2).abs() < 1e-4);
        assert_eq!(url_field_right(false, row, 16.0), 8.0);
        // The split buttons from 6.5 to 66.5, their ink inset 7.5, and the gap of 14 past them.
        assert_eq!(url_field_right(true, row, 16.0), 73.0);
    }

    #[test]
    fn only_the_top_right_pane_keeps_room_for_the_captions() {
        let splits = PlaceholderSplits::default();
        let mut placeholder = PlaceholderCard::from_scene("sidebar");
        placeholder.address_in_sidebar = false;
        let card = CardSource {
            card: placeholder,
            splits: &splits,
        };
        let chrome = CardChrome::Pane { auto_hide: false };
        let left = geometry_for(
            &card,
            chrome,
            Some(Rect::new(0.0, 0.0, 495.0, 600.0)),
            1000.0,
            16.0,
        );
        let right = geometry_for(
            &card,
            chrome,
            Some(Rect::new(505.0, 0.0, 495.0, 600.0)),
            1000.0,
            16.0,
        );
        assert_eq!((left.sidebar_button, left.trailing), (Some(21.0), 0.0));
        assert_eq!(
            (right.sidebar_button, right.trailing),
            (None, card.caption_room())
        );
        assert_eq!(
            geometry_for(
                &card,
                CardChrome::None,
                Some(Rect::new(0.0, 0.0, 1.0, 1.0)),
                1.0,
                16.0
            ),
            NO_TOOLBAR
        );
    }

    #[test]
    fn the_tab_layout_chord_is_shift_command_s() {
        let key = |text: &str, cmd: bool, shift: bool| KeyEvent {
            key: Key::Text(text.into()),
            mods: rune::Mods {
                cmd,
                shift,
                ..rune::Mods::default()
            },
        };
        assert!(is_tab_layout_chord(&key("S", true, true)));
        assert!(!is_tab_layout_chord(&key("s", true, false)));
        assert!(!is_tab_layout_chord(&key("s", false, true)));
    }
}
