// Ported from ardia apps/browser/src/components/sidebar/AddressBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SidebarAddressRow`, `PageField`, `FieldExtensions` and `EmptyField` (AddressBar.tsx:130-225): the field row
//! under the header tools.
//!
//! Changes from Ardia:
//! - The page field is the `SidebarUrlField` of the toolbar (#319) cut to what the row shows: the site button, the
//!   host and the accessory. A press, or Return while it has focus, opens the command bar (#268), where the text is
//!   edited and Return navigates, as Ardia's press does. Escape gives the focus back to the page.
//! - `onLayout` and the place watch (`watchSidebarFieldPlace`, `onInterfaceScaleSettled`) are one Rune
//!   `on_layout`: Rune reports the field rect again whenever it moves or resizes, which covers a side change, a
//!   controls row and a right sidebar in a resized window. [`FieldPlace`] keeps the place rule of the watch.
//! - `TabSwipeArea` listens to a trackpad swipe; Rune has no wheel handler on a plain element at the pinned
//!   revision, so a horizontal drag of the field steps to the next or the previous tab.

use std::rc::Rc;

use ria_state::browser::SidebarSide;
use ria_state::shared::window_chrome::WINDOW_CHROME;
use rune::{Cx, Drag, El, Key, KeyEvent, Phase, Tx, el, row};

use super::field_fill::{field_site_button, load_fill, sidebar_field_fill};
use super::header_tools::{
    HeaderToggleState, header_toggle_x_in, header_tools, icon_palette, toggle_button,
};
use super::placeholder::{
    ActiveTab, AddressButtons, EXTENSION_BUTTON, EXTENSION_GAP, FieldItem, PLACEHOLDER_WINDOW,
    SidebarFieldSource, set_url_anchor, with_source,
};
use crate::host::Host;
use crate::route::Route;
use crate::sidebar::kit::geometry::sidebar_field;
use crate::sidebar::kit::hover::Rect;
use crate::sidebar::kit::row_look::sidebar_text_scope;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconPalette, Lit};
use crate::ui::primitives::Text;
use crate::ui::theme::scope::with_toolbar_row;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, ToolbarRowKind, TypeSize, layout, use_theme};

/// The room the host label keeps before the extensions take any (AddressBar.tsx:173).
pub const HOST_ROOM: f32 = 84.0;
/// The width of a drag that steps to the next tab.
const SWIPE: f32 = 40.0;
const OVERLAY_LAYER: &str = "overlays";
/// The window width before the overlay layer reports one.
const PLACEHOLDER_WINDOW_WIDTH: f32 = 1000.0;

/// `extensionsFitting` (ToolbarExtensions.tsx:55): how many extension buttons fit `room`, at least one.
pub fn extensions_fitting(room: f32) -> usize {
    (((room + EXTENSION_GAP) / (EXTENSION_BUTTON + EXTENSION_GAP)).floor() as usize).max(1)
}

/// The width of `count` buttons in a row.
fn buttons_width(count: usize) -> f32 {
    if count == 0 {
        0.0
    } else {
        count as f32 * (EXTENSION_BUTTON + EXTENSION_GAP) - EXTENSION_GAP
    }
}

/// `FieldExtensions` (AddressBar.tsx:189-203): the shown extensions and plugin items, and their total width.
pub fn accessory_items(
    extensions: &[FieldItem],
    plugins: &[FieldItem],
    plugin_toolbar: bool,
    field_width: f32,
) -> (usize, usize, f32) {
    let plugin_count = if plugin_toolbar { plugins.len() } else { 0 };
    let plugins_width = buttons_width(plugin_count);
    let limit = extensions_fitting(field_width - 10.0 - 3.0 - HOST_ROOM - plugins_width);
    let shown = extensions.len().min(limit);
    let gap = if shown > 0 && plugin_count > 0 {
        EXTENSION_GAP
    } else {
        0.0
    };
    (
        shown,
        plugin_count,
        buttons_width(shown) + gap + plugins_width,
    )
}

/// `sidebarFieldButtons` (`components/toolbar/fieldButtons.ts`): the extensions of the empty field show on hover,
/// always, or while an extension holds them open.
pub fn empty_field_extensions_shown(mode: AddressButtons, hovered: bool, held: bool) -> bool {
    hovered || mode == AddressButtons::Always || held
}

/// The place of the sidebar field that moves its anchor (`watchSidebarFieldPlace`, `state/windows/layout.ts:262`):
/// the side, the controls row, and the window width only for a right sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldPlace {
    pub side: SidebarSide,
    pub controls_row: f32,
    pub right_width: Option<f32>,
}

impl FieldPlace {
    pub fn of(side: SidebarSide, controls_row: f32, window_width: f32) -> FieldPlace {
        FieldPlace {
            side,
            controls_row,
            right_width: (side == SidebarSide::Right).then_some(window_width),
        }
    }
}

/// The left edge of the sidebar in a window `window_width` wide.
pub fn sidebar_left(side: SidebarSide, window_width: f32, sidebar_width: f32) -> f32 {
    match side {
        SidebarSide::Left => 0.0,
        SidebarSide::Right => window_width - sidebar_width,
    }
}

/// The left edge of the field in the window: the sidebar edge plus the inset.
pub fn field_anchor_left(side: SidebarSide, window_width: f32, sidebar_width: f32) -> f32 {
    sidebar_left(side, window_width, sidebar_width) + layout::SIDEBAR_INSET
}

/// The host of `url` without `www.`, as the field shows it.
pub fn host_label(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// Open the command bar at the field (`openEmptySidebarField`, `focusUrlField`).
fn open_command_bar<S: Host>(s: &mut S) {
    s.ui_mut().open(Route::CommandBar);
}

/// The press, Return, Escape and swipe of a field surface.
fn field_surface<S: Host>(surface: El) -> El {
    surface
        .on_press(open_command_bar::<S>)
        .on_key(|s: &mut S, key: &KeyEvent, tx: &mut Tx| match key.key {
            Key::Enter => {
                open_command_bar(s);
                true
            }
            Key::Escape => {
                tx.blur();
                true
            }
            _ => false,
        })
        .on_drag(|_: &mut S, drag: &mut Drag, _| {
            if drag.phase != Phase::Up || drag.cancelled() || drag.dx.abs() < SWIPE {
                return;
            }
            with_source(|source| {
                let next = if drag.dx < 0.0 {
                    source.active + 1
                } else {
                    source.active.wrapping_sub(1)
                };
                source.select(next);
            })
        })
}

fn item_button<S: 'static>(theme: &Theme, palette: IconPalette, item: &FieldItem) -> El {
    IconButton::new(item.icon)
        .toolbar()
        .palette(palette)
        .tooltip(item.name.clone())
        .build(theme, &Lit::new(false), |_: &mut S, _| {}, None)
        .w(EXTENSION_BUTTON)
}

/// `FieldExtensions` (AddressBar.tsx:189-203): nothing when it has no width and no plugin toolbar.
fn field_extensions<S: 'static>(theme: &Rc<Theme>, field_width: f32) -> Option<El> {
    let (items, plugins, toolbar) = with_source(|source| {
        let items = source.field_extensions(PLACEHOLDER_WINDOW);
        (
            items.extensions,
            items.plugin_items,
            source.plugin_toolbar_shown(),
        )
    });
    let (shown, plugin_count, total) = accessory_items(&items, &plugins, toolbar, field_width);
    if total == 0.0 && !toolbar {
        return None;
    }
    let palette = icon_palette(theme);
    Some(
        row()
            .key("sidebar-field-extensions")
            .w(total)
            .h(if total > 0.0 { EXTENSION_BUTTON } else { 0.0 })
            .gap(EXTENSION_GAP)
            .items_center()
            .children(
                items[..shown]
                    .iter()
                    .map(|i| item_button::<S>(theme, palette, i)),
            )
            .children(
                plugins[..plugin_count]
                    .iter()
                    .map(|i| item_button::<S>(theme, palette, i)),
            ),
    )
}

/// `PageField` (AddressBar.tsx:175-187): the site button, the host, the accessory and the load fill.
fn page_field<S: Host>(theme: &Rc<Theme>, tab: &ActiveTab, hovered: bool, width: f32) -> El {
    let url = tab.url.as_deref().unwrap_or_default();
    let secure = url.starts_with("https://");
    let site = field_site_button::<S>(
        theme,
        if secure { "lock" } else { "globe" },
        "View Site Information",
        false,
        icon_palette(theme),
        |_| {},
    );
    let host = Text::new(host_label(url))
        .size(TypeSize::Body)
        .color(theme.text_primary)
        .build_fading();
    let label = field_surface::<S>(
        el().key("sidebar-field-host")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .pl(space::S)
            .justify_center()
            .child(host),
    );
    row()
        .key("sidebar-page-field")
        .w_full()
        .h(sidebar_field::height())
        .items_center()
        .child(sidebar_field_fill(theme, hovered))
        .children(tab.loading.then(|| load_fill(theme, tab.progress)))
        .child(site)
        .child(label)
        .children(field_extensions::<S>(theme, width).map(|e| e.pr(space::XS)))
}

/// `EmptyField` (AddressBar.tsx:205-225): the placeholder, a press that opens the empty field, and the
/// extensions on hover or always, per `addressBarButtons`.
fn empty_field<S: Host>(
    theme: &Rc<Theme>,
    tab: Option<&ActiveTab>,
    hovered: bool,
    width: f32,
) -> El {
    let mode = with_source(|source| source.address_button_mode());
    let shown = empty_field_extensions_shown(mode, hovered, false);
    let placeholder = Text::new("Search or enter address")
        .size(TypeSize::Body)
        .color(theme.placeholder)
        .build_fading();
    let label = field_surface::<S>(
        el().key("sidebar-field-placeholder")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .pl(space::L)
            .justify_center()
            .label("Search or enter address")
            .child(placeholder.ml(-space::XXS)),
    );
    row()
        .key("sidebar-empty-field")
        .w_full()
        .h(sidebar_field::height())
        .items_center()
        .child(sidebar_field_fill(theme, hovered))
        .child(label)
        .children(
            (tab.is_some() && shown)
                .then(|| field_extensions::<S>(theme, width))
                .flatten()
                .map(|e| e.pr(space::XS)),
        )
}

/// `SidebarAddressRow` (AddressBar.tsx:130-170): the field at `top`, inset from both sides of a sidebar `width`
/// wide. It reports its window rect as the anchor of the command bar.
pub fn address_row<S: Host>(theme: &Rc<Theme>, width: f32, top: f32) -> El {
    let (tab, hovered) =
        with_source(|source| (source.active_tab(PLACEHOLDER_WINDOW), source.hovered));
    let field_width = width - 2.0 * layout::SIDEBAR_INSET;
    let field = sidebar_text_scope(false, || {
        with_toolbar_row(ToolbarRowKind::Regular, || match &tab {
            Some(t) if t.url.is_some() => page_field::<S>(theme, t, hovered, field_width),
            _ => empty_field::<S>(theme, tab.as_ref(), hovered, field_width),
        })
    });
    el().key("sidebar-address-row")
        .absolute(layout::SIDEBAR_INSET, top)
        .w(field_width)
        .h(sidebar_field::height())
        .label("Address")
        .on_hover_change(|_: &mut S, on, _| with_source(|source| source.hovered = on))
        .on_layout(|_: &mut S, [x, y, width, height]| {
            if width > 0.0 {
                set_url_anchor(Rect {
                    x,
                    y,
                    width,
                    height,
                });
            }
        })
        .child(field)
}

/// The screen of `Route::SidebarAddressBar`: a sidebar on its side of the window with the header tools and the
/// address row. With the sidebar hidden only the Show Tabs button stays (`state/windows/layout.ts:43-49`: the
/// toolbar owns the field then).
pub fn screen<S: Host>(cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let window_width = cx
        .layout_size(OVERLAY_LAYER)
        .map_or(PLACEHOLDER_WINDOW_WIDTH, |[width, _]| width);
    let (side, open, width) = with_source(|source| {
        (
            source.sidebar_side(PLACEHOLDER_WINDOW),
            source.sidebar_open(PLACEHOLDER_WINDOW),
            source.width,
        )
    });
    let left = sidebar_left(side, window_width, width);
    let sidebar = el()
        .key("sidebar-address-bar")
        .absolute(left, 0.0)
        .w(width)
        .h_full();
    if !open {
        let right = side == SidebarSide::Right;
        return sidebar.child(toggle_button::<S>(
            &theme,
            right,
            false,
            header_toggle_x_in(HeaderToggleState::default(), &WINDOW_CHROME),
        ));
    }
    sidebar
        .fill(theme.panel)
        .children(header_tools::<S>(&theme, width))
        .child(address_row::<S>(&theme, width, sidebar_field::TOP))
}

#[cfg(test)]
mod tests {
    use super::*;

    // sidebarFieldPlace.test.mjs: a sidebar 190 wide, inset 10.
    const SIDEBAR: f32 = 190.0;

    #[test]
    fn the_anchor_follows_the_side_and_a_right_sidebars_window_width() {
        let inset = layout::SIDEBAR_INSET;
        assert_eq!(field_anchor_left(SidebarSide::Left, 1000.0, SIDEBAR), inset);
        assert_eq!(
            field_anchor_left(SidebarSide::Right, 1000.0, SIDEBAR),
            1000.0 - SIDEBAR + inset
        );
        assert_eq!(
            field_anchor_left(SidebarSide::Right, 800.0, SIDEBAR),
            800.0 - SIDEBAR + inset
        );
        assert_eq!(
            field_anchor_left(SidebarSide::Right, 1200.0, SIDEBAR),
            1200.0 - SIDEBAR + inset
        );
        assert_eq!(field_anchor_left(SidebarSide::Left, 1200.0, SIDEBAR), inset);
    }

    #[test]
    fn the_place_moves_only_on_side_controls_row_or_a_right_sidebars_width() {
        let left = FieldPlace::of(SidebarSide::Left, 0.0, 1000.0);
        assert_eq!(
            left,
            FieldPlace::of(SidebarSide::Left, 0.0, 1400.0),
            "a left sidebar ignores the width"
        );
        let right = FieldPlace::of(SidebarSide::Right, 0.0, 1400.0);
        assert_ne!(left, right, "the side moved");
        assert_ne!(
            right,
            FieldPlace::of(SidebarSide::Right, 0.0, 1500.0),
            "a right sidebar moves with the width"
        );
        assert_ne!(
            left,
            FieldPlace::of(SidebarSide::Left, 32.0, 1000.0),
            "the controls row moves it"
        );
    }

    #[test]
    fn extensions_fit_the_field_less_the_host_room() {
        let item = |id: &str| FieldItem {
            id: id.into(),
            name: id.into(),
            icon: "key.fill",
        };
        let three = [item("a"), item("b"), item("c")];
        let plugin = [item("p")];
        // 256 wide: 256 - 13 - 84 - 28 = 131 fits four, so all three show beside the plugin item.
        assert_eq!(accessory_items(&three, &plugin, true, 256.0), (3, 1, 118.0));
        // 170 wide: 170 - 97 - 28 = 45 fits one.
        assert_eq!(accessory_items(&three, &plugin, true, 170.0), (1, 1, 58.0));
        // No plugin toolbar: the plugin item neither shows nor takes room.
        assert_eq!(accessory_items(&three, &plugin, false, 170.0), (2, 0, 58.0));
        // At least one extension always fits.
        assert_eq!(extensions_fitting(-50.0), 1);
        assert_eq!(accessory_items(&[], &[], true, 256.0), (0, 0, 0.0));
    }

    #[test]
    fn the_empty_fields_extensions_follow_the_setting() {
        assert!(!empty_field_extensions_shown(
            AddressButtons::Hover,
            false,
            false
        ));
        assert!(empty_field_extensions_shown(
            AddressButtons::Hover,
            true,
            false
        ));
        assert!(empty_field_extensions_shown(
            AddressButtons::Always,
            false,
            false
        ));
        assert!(empty_field_extensions_shown(
            AddressButtons::Hover,
            false,
            true
        ));
    }

    #[test]
    fn the_host_drops_scheme_path_and_www() {
        assert_eq!(
            host_label("https://www.github.com/i098/ria?x=1"),
            "github.com"
        );
        assert_eq!(host_label("http://a.example"), "a.example");
        assert_eq!(host_label("about:blank"), "about:blank");
    }
}
