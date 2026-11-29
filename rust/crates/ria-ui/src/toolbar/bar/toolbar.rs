// Ported from ardia apps/browser/src/components/toolbar/Toolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The toolbar row of a pane (`Toolbar`), its backdrop (`ToolbarBackdrop`), and the two address fields
//! (`ToolbarUrlField`, `SidebarUrlField`).
//!
//! Changes from Ardia:
//! - The site band and the focus dim are Rune springs on the fill and the opacity: Rune lands both at once under
//!   Reduce Motion, so the reduced step change needs no code (A-098, A-099).
//! - The load fill draws the tail and the cap plates of [`super::load_drive`] at the field's laid-out width; the
//!   comet of the finish belongs to the field load fill of issue #322.
//! - `TabSwipeArea` is the row's wheel handler: a horizontal trackpad swipe of [`SWIPE`] points steps to the next
//!   or the previous tab of the strip.
//! - The url menu (`showUrlBarMenu`) has Copy and Copy as Markdown; its share and edit items need stores that are
//!   not ported. The page button is the bookmark button (`useBookmarksShown`).
//! - Ardia's address pressable has no label (Toolbar.tsx:239); Ria labels it "Edit Address".

use std::cell::Cell;
use std::rc::Rc;

use ria_state::shared::color::color_distance;
use ria_state::shared::toolbar_row::{ToolbarTrailingOptions, toolbar_row_of, toolbar_trailing};
use ria_state::shared::url::{page_host_label, url_trail, without_user_info};
use rune::{
    Color, Cx, El, GesturePhase, PointerPress, PopupItem, PopupMenu, Spring, TextStyle, Tx,
    WheelEvent, el, row, text,
};

use super::field_buttons::{field_buttons_shown, sidebar_field_buttons};
use super::handlers::{self, tooltip};
use super::load_drive::{Plate, field_load_plates, filled_at};
use super::nav_buttons::{history_button, reload_button};
use super::row::with_store_row;
use super::site_palette::site_palette;
use super::state::{
    EXTENSIONS_WINDOW, FieldButtonsMode, Insecure, Pane, with_pane_mut, with_store,
};
use super::tokens::{FIELD_LOAD, TOOLBAR_MOTION};
use crate::extensions::toolbar::fixture::fixture as extensions_fixture;
use crate::extensions::toolbar::toolbar::toolbar as toolbar_extensions;
use crate::host::{Host, StripAction};
use crate::plugins::chrome::fixture::WINDOW as PLUGINS_WINDOW;
use crate::plugins::chrome::page_bar_buttons::icon_palette;
use crate::plugins::chrome::toolbar_items::plugin_toolbar_items;
use crate::sidebar::address_bar::field_fill::{field_site_button, load_fill, sidebar_field_fill};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ButtonHit, IconLook, Lit};
use crate::ui::floating::{GlassFill, GlassState, GlassSurface, use_glass};
use crate::ui::motion::curve;
use crate::ui::primitives::{Divider, Text, gradient_fill, symbol};
use crate::ui::theme::look::{TypeSize, font, mono_face};
use crate::ui::theme::scope::{with_theme_override, with_toolbar_row};
use crate::ui::theme::theme::layout;
use crate::ui::theme::tokens::space;
use crate::ui::theme::toolbar_colors::site_scoped_theme;
use crate::ui::theme::{Theme, ToolbarPalette, ToolbarRow, ToolbarRowKind, WeightName, use_theme};

/// `LOCK` (Toolbar.tsx:61): the place of the insecure lock in the field.
const LOCK_LEFT: f32 = 7.0;
const LOCK_WIDTH: f32 = 18.0;
const LOCK_GAP: f32 = space::XS;
const LOCK_ICON: &str = "lock.open.trianglebadge.exclamationmark.fill";
/// `SIDEBAR_TEXT_GAP` and `SIDEBAR_TEXT_ALONE` (Toolbar.tsx:62-63).
const SIDEBAR_TEXT_GAP: f32 = 6.0;
const SIDEBAR_TEXT_ALONE: f32 = space::ML;
/// The horizontal swipe, in points, that steps one tab.
pub const SWIPE: f32 = 40.0;

thread_local! {
    /// The horizontal travel of the swipe that runs, since its last step.
    static SWIPE_DX: Cell<f32> = const { Cell::new(0.0) };
}

/// `urlTextLeft` (Toolbar.tsx:64): where the text of the field starts.
pub fn url_text_left(insecure: bool) -> f32 {
    if insecure {
        LOCK_LEFT + LOCK_WIDTH + LOCK_GAP
    } else {
        8.0
    }
}

/// `ToolbarGeometry` (`window/geometry.ts:79-87`): the centres of the buttons and the left of the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub sidebar_button: Option<f32>,
    pub back: f32,
    pub forward: f32,
    pub reload: f32,
    pub url_left: f32,
    pub card_radius: Option<f64>,
}

/// `computeToolbarGeometry` (`window/geometry.ts:100-107`): without the sidebar button the nav buttons move left by
/// one slot.
pub fn geometry(sidebar_button: bool) -> Geometry {
    let [c0, c1, c2, c3] = layout::TOOLBAR_ICON_CENTERS;
    let shift = if sidebar_button { 0.0 } else { c1 - c0 };
    Geometry {
        sidebar_button: sidebar_button.then_some(c0),
        back: c1 - shift,
        forward: c2 - shift,
        reload: c3 - shift,
        url_left: layout::BREADCRUMB_X - 8.0 - shift,
        card_radius: None,
    }
}

/// The settings that a row reads, once per build.
#[derive(Clone, Copy, Debug)]
struct Reads {
    theme_look: bool,
    compact: bool,
    buttons: FieldButtonsMode,
    show_full_url: bool,
    trailing_width: f32,
    sidebar_open: bool,
}

fn reads() -> Reads {
    let sidebar_open = crate::window::dock::state::with_store(|dock| dock.sidebar_open());
    with_store(|s| Reads {
        theme_look: s.theme_look(),
        compact: s.compact_toolbar(),
        buttons: s.address_bar_buttons(),
        show_full_url: s.show_full_url(),
        trailing_width: s.extension_width() + s.plugins_width(),
        sidebar_open,
    })
}

/// The palette of a pane (`useSitePalette`).
pub fn pane_palette(theme: &Rc<Theme>, pane: &Pane) -> Rc<ToolbarPalette> {
    let extend = with_store(|s| s.theme_look());
    site_palette(theme, extend, !pane.url.is_empty(), pane.site_colour)
}

/// `useEasedColor` of the band: the colour springs over 150 ms (A-098).
fn band(palette: &ToolbarPalette) -> El {
    el().key("toolbar-band")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(palette.background.unwrap_or(Color::TRANSPARENT))
        .motion(Spring::smooth(0.15, 0.0))
        .inert()
}

/// The bottom hairline (Toolbar.tsx:170, `BOTTOM_LINE`).
fn bottom_line(palette: &ToolbarPalette) -> El {
    Divider::new()
        .color(palette.divider)
        .build()
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
}

/// `ToolbarBackdrop` (Toolbar.tsx:177-185): the band, and the hairline when the tab has a url.
pub fn toolbar_backdrop(pane: &Pane) -> El {
    let theme = use_theme();
    let palette = pane_palette(&theme, pane);
    let height = with_store_row(|row| row.height);
    el().w_full()
        .h(height)
        .inert()
        .child(band(&palette))
        .children((!pane.url.is_empty()).then(|| bottom_line(&palette)))
}

/// `TabSwipeArea` (`window/TabSwipe.tsx`): a horizontal swipe steps to the next tab, or the previous one with the
/// fingers to the right.
fn tab_swipe<S: Host>(s: &mut S, e: WheelEvent) -> bool {
    if e.momentum || e.dx.abs() <= e.dy.abs() {
        return false;
    }
    let travel = SWIPE_DX.with(|dx| {
        let travel = if e.phase == GesturePhase::Began {
            e.dx
        } else {
            dx.get() + e.dx
        };
        dx.set(travel);
        travel
    });
    if travel.abs() < SWIPE {
        return true;
    }
    SWIPE_DX.with(|dx| dx.set(0.0));
    let tabs = s.tabs();
    if let Some(at) = tabs.iter().position(|t| t.active) {
        let next = if travel > 0.0 {
            at.checked_sub(1)
        } else {
            Some(at + 1)
        };
        if let Some(tab) = next.and_then(|i| tabs.get(i)) {
            s.strip(StripAction::Select(tab.key.clone()));
        }
    }
    true
}

/// `Toolbar` (Toolbar.tsx:75-174): the row of one pane. `bare` draws no band and no hairline; `width` is the laid-out
/// width of the row, which places the load fill.
pub fn toolbar<S: Host>(
    pane: &Pane,
    geometry: &Geometry,
    bare: bool,
    load_fill: bool,
    width: Option<f32>,
) -> El {
    let theme = use_theme();
    let r = reads();
    let palette = site_palette(&theme, r.theme_look, !pane.url.is_empty(), pane.site_colour);
    let scoped = site_scoped_theme(&theme, &palette);
    let look = Look {
        theme: &scoped,
        palette: &palette,
        reads: r,
    };
    with_store_row(|row| {
        with_theme_override(Rc::clone(&scoped), || {
            toolbar_row::<S>(&look, pane, geometry, row, bare, load_fill, width)
        })
    })
}

/// What every part of one row draws with.
struct Look<'a> {
    theme: &'a Rc<Theme>,
    palette: &'a ToolbarPalette,
    reads: Reads,
}

fn toolbar_row<S: Host>(
    look: &Look,
    pane: &Pane,
    geometry: &Geometry,
    row_: ToolbarRow,
    bare: bool,
    load_fill: bool,
    width: Option<f32>,
) -> El {
    let (theme, palette, r) = (look.theme, look.palette, &look.reads);
    let top = row_.center - row_.button / 2.0;
    let hit = ButtonHit {
        width: row_.button,
        height: row_.button,
        plate_x: 0.0,
        plate_y: 0.0,
        box_: Some(row_.button),
        radius: Some(row_.button_radius),
    };
    let left_of = |center: f32| center - row_.button / 2.0;
    let trailing = toolbar_trailing(
        &toolbar_row_of(r.compact),
        &ToolbarTrailingOptions {
            pinned_width: f64::from(r.trailing_width),
            split: pane.in_split,
            card_radius: geometry.card_radius,
        },
    );
    let ext_top = row_.center - row_.extension_button / 2.0;

    let mut layer = el()
        .key("toolbar-dim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(if pane.focused { 1.0 } else { 0.5 })
        .opacity_motion(curve::ENTER.tween(TOOLBAR_MOTION.dim));
    if let Some(center) = geometry.sidebar_button {
        let title = if r.sidebar_open {
            "Hide Tabs"
        } else {
            "Show Tabs"
        };
        let button = IconButton::new("sidebar.left")
            .toolbar()
            .hit(hit)
            .palette(icon_palette(palette))
            .tooltip(tooltip(title, "toggleSidebar"))
            .build(
                theme,
                &Lit::new(true),
                |_: &mut S, _| handlers::toggle_tabs(),
                None,
            );
        layer = layer.child(button.absolute(left_of(center), top));
    }
    layer = layer
        .child(
            history_button::<S>(theme, palette, pane, -1, hit)
                .absolute(left_of(geometry.back), top),
        )
        .child(
            history_button::<S>(theme, palette, pane, 1, hit)
                .absolute(left_of(geometry.forward), top),
        )
        .child(
            reload_button::<S>(theme, palette, pane, hit).absolute(left_of(geometry.reload), top),
        );

    let extensions = extensions_fixture();
    let ext_tab = extensions
        .window(EXTENSIONS_WINDOW)
        .map(|w| w.tab.clone())
        .unwrap_or_default();
    let extensions_right = trailing.extensions_right as f32;
    layer = layer
        .child(
            el().pin(None, Some(ext_top), Some(extensions_right), None)
                .child(toolbar_extensions::<S>(
                    &extensions,
                    EXTENSIONS_WINDOW,
                    &ext_tab,
                    usize::MAX,
                )),
        )
        .child(plugin_toolbar_items::<S>(
            PLUGINS_WINDOW,
            palette,
            ext_top,
            extensions_right + with_store(|s| s.extension_width()),
        ));
    if !pane.url.is_empty() {
        let right = trailing.field_right as f32;
        let field_width = width.map(|w| (w - geometry.url_left - right).max(0.0));
        let field = url_field::<S>(look, pane, row_, load_fill, field_width);
        layer = layer.child(field.pin(
            Some(geometry.url_left),
            Some(row_.center - row_.field / 2.0),
            Some(right),
            None,
        ));
    }
    if pane.in_split {
        layer = layer.child(split_buttons::<S>(theme, palette, pane, hit).pin(
            None,
            Some(top),
            Some(trailing.split_right as f32),
            None,
        ));
    }

    el().key(format!("toolbar-{}", pane.tab))
        .w_full()
        .h(row_.height)
        .window_drag()
        .on_wheel(|s: &mut S, e: WheelEvent, _: &mut Tx| tab_swipe(s, e))
        .children((!bare).then(|| band(palette)))
        .child(layer)
        .children((!pane.url.is_empty() && !bare).then(|| bottom_line(palette)))
}

/// The split-view and close-pane buttons of a split pane (Toolbar.tsx:162-168).
fn split_buttons<S: Host>(
    theme: &Rc<Theme>,
    palette: &ToolbarPalette,
    pane: &Pane,
    hit: ButtonHit,
) -> El {
    let key = format!("toolbar-split-{}", pane.tab);
    let (anchor, tab) = (key.clone(), pane.tab.clone());
    let split = IconButton::new("rectangle.split.2x1")
        .toolbar()
        .hit(hit)
        .palette(icon_palette(palette))
        .tooltip("Split View")
        .build(theme, &Lit::new(true), |_: &mut S, _| {}, None)
        .key(key)
        .on_press_tx(move |_: &mut S, tx: &mut Tx| {
            handlers::show_split_menu::<S>(tx, &anchor, &tab)
        });
    let tab = pane.tab.clone();
    let close = IconButton::new("xmark")
        .toolbar()
        .hit(hit)
        .palette(icon_palette(palette))
        .tooltip("Close Pane")
        .build(
            theme,
            &Lit::new(true),
            move |_: &mut S, _| handlers::close_pane(&tab),
            None,
        );
    row().child(split).child(close)
}

/// `loadFillColor` (Toolbar.tsx:198): the accent, or the text colour when the accent is too near the band.
fn load_fill_color(palette: &ToolbarPalette, accent: Color) -> Color {
    match palette.background {
        Some(band)
            if color_distance(&accent.hex(), &band.hex()) < FIELD_LOAD.accent_apart_from_band =>
        {
            palette.text
        }
        _ => accent,
    }
}

/// The load fill of a field `width` by `height`: the tail and the cap of [`field_load_plates`], moved to `progress`
/// over `FIELD_LOAD.motion.progress`.
fn load_plates(color: Color, progress: f32, width: f32, height: f32, radius: f32) -> El {
    let plates = field_load_plates(width, height);
    let filled = filled_at(progress, width, plates.tail.extra) * width;
    let timing = &FIELD_LOAD.motion.progress;
    let (easing, duration) = (timing.easing, timing.duration);
    let plate = |key: &str, p: &Plate| {
        gradient_fill(color, &p.stops, Some(p.fade.as_slice()))
            .key(key)
            .pin(Some(0.0), Some(0.0), None, Some(0.0))
            .w(width + p.extra)
            .offset(filled - width, 0.0)
            .offset_motion(easing.tween(duration))
    };
    el().key("toolbar-field-load")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(radius)
        .inert()
        .child(plate("tail", &plates.tail))
        .child(plate("cap", &plates.cap))
}

/// The hover flag of a field, kept in the store.
fn track_hover<S: Host>(field: El, tab: &str) -> El {
    let tab = tab.to_owned();
    field.on_hover_change(move |_: &mut S, inside: bool, _: &mut Tx| {
        with_pane_mut(&tab, |p| p.hovered = inside)
    })
}

/// `showUrlBarMenu` (`state/omnibox/paste.ts:42-50`), cut to the copy items.
fn url_menu<S: Host>(tx: &mut Tx, at: PointerPress, url: &str, title: &str) {
    let markdown = format!("[{title}]({url})");
    let url = url.to_owned();
    let menu = PopupMenu::new()
        .item(PopupItem::new("copy", "Copy"))
        .item(PopupItem::new("copyMarkdown", "Copy as Markdown"));
    tx.popup_menu(menu, at, move |_: &mut S, picked, tx| match picked {
        Some("copy") => {
            tx.copy(url.clone());
        }
        Some("copyMarkdown") => {
            tx.copy(markdown.clone());
        }
        _ => {}
    });
}

/// The press area of the address text: a press focuses the pane and opens the command bar; a secondary press opens
/// the url menu.
fn address_press<S: Host>(content: El, pane: &Pane, left: f32, height: f32) -> El {
    let (tab, url, title) = (pane.tab.clone(), pane.url.clone(), pane.title.clone());
    let press_tab = tab.clone();
    el().grow(1.0)
        .min_w(0.0)
        .h(height)
        .pl(left)
        .items_center()
        .role("button")
        .label("Edit Address")
        .focusable(true)
        .no_window_drag()
        .on_press(move |s: &mut S| handlers::open_command_bar(s, &press_tab))
        .on_secondary_press(move |_: &mut S, at: PointerPress, tx: &mut Tx| {
            handlers::focus(&tab);
            url_menu::<S>(tx, at, &url, &title)
        })
        .child(content)
}

/// The host in medium weight with its head truncated.
fn host_label(palette: &ToolbarPalette, host: String) -> El {
    Text::new(host)
        .lines(1)
        .weight(WeightName::Medium)
        .color(palette.text)
        .build()
        .truncate_head()
}

/// The host and the trail in the secondary colour.
fn host_and_trail(palette: &ToolbarPalette, pane: &Pane, hovered: bool, full: bool) -> El {
    let host = page_host_label(&pane.url).unwrap_or_default();
    let trail = url_trail(&pane.url, &pane.title, hovered, full).unwrap_or_default();
    row()
        .min_w(0.0)
        .items_center()
        .child(host_label(palette, host))
        .children((!trail.is_empty()).then(|| {
            Text::new(trail)
                .lines(1)
                .color(palette.secondary)
                .build()
                .min_w(0.0)
        }))
}

/// The plate behind the field: glass when the controls draw glass, else the pill fill on hover (Toolbar.tsx:223-226).
fn field_plate(theme: &Theme, palette: &ToolbarPalette, radius: f32, hovered: bool) -> Option<El> {
    let plate = if use_glass(GlassSurface::Controls) {
        let state = if hovered {
            GlassState::Lit
        } else {
            GlassState::Rest
        };
        GlassFill::new(radius).state(state).build(theme)
    } else if hovered {
        el().radius(radius).fill(palette.pill)
    } else {
        return None;
    };
    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(plate.w_full().h_full()),
    )
}

/// The insecure lock (Toolbar.tsx:228-237): destructive for a certificate error; a press opens Site Controls.
fn lock_button<S: Host>(
    theme: &Theme,
    palette: &ToolbarPalette,
    pane: &Pane,
    height: f32,
) -> Option<El> {
    let color = match pane.insecure? {
        Insecure::CertificateError => theme.destructive,
        Insecure::Insecure => palette.secondary,
    };
    let tab = pane.tab.clone();
    Some(
        el().pl(LOCK_LEFT)
            .role("button")
            .label("Connection is not secure")
            .help("Connection is not secure")
            .on_press(move |s: &mut S| handlers::toggle_site_controls(s, &tab))
            .child(el().size(LOCK_WIDTH, height).center().child(symbol(
                LOCK_ICON,
                12.0,
                WeightName::Regular,
                color,
            ))),
    )
}

/// The text of the field: the full url in monospace in developer mode (Toolbar.tsx:240-244), else the host and
/// the trail.
fn field_text(palette: &ToolbarPalette, pane: &Pane, hovered: bool, full: bool) -> El {
    if !pane.developer_mode {
        return host_and_trail(palette, pane, hovered, full);
    }
    let style = TextStyle {
        family: mono_face(),
        ..font(TypeSize::Body)
    };
    text(without_user_info(&pane.url))
        .font(style)
        .color(palette.text)
        .single_line()
        .truncate_middle()
}

/// `ToolbarUrlField` (Toolbar.tsx:210-279), laid out by its parent.
fn url_field<S: Host>(
    look: &Look,
    pane: &Pane,
    row_: ToolbarRow,
    load_fill: bool,
    width: Option<f32>,
) -> El {
    let (theme, palette, r) = (look.theme, look.palette, &look.reads);
    let hovered = pane.hovered || pane.site_controls;
    let loading = width.filter(|_| load_fill && pane.is_loading).map(|w| {
        let color = load_fill_color(palette, theme.accent);
        load_plates(color, pane.progress, w, row_.field, row_.field_radius)
    });
    let lock = lock_button::<S>(theme, palette, pane, row_.field);
    let text_left = if lock.is_some() {
        LOCK_GAP
    } else {
        url_text_left(false)
    };
    let content = field_text(palette, pane, hovered, r.show_full_url);
    let field = row()
        .key(format!("toolbar-field-{}", pane.tab))
        .h(row_.field)
        .radius(row_.field_radius)
        .items_center()
        .no_window_drag()
        .children(field_plate(theme, palette, row_.field_radius, hovered))
        .children(loading)
        .children(lock)
        .child(address_press::<S>(content, pane, text_left, row_.field))
        .children(
            field_buttons_shown(r.buttons, hovered)
                .then(|| field_buttons::<S>(theme, palette, pane)),
        );
    track_hover::<S>(field, &pane.tab)
}

/// A button of the field (`look="field"`).
fn field_button(
    palette: &ToolbarPalette,
    icon: &'static str,
    tip: String,
    active: bool,
) -> IconButton {
    IconButton::new(icon)
        .toolbar()
        .look(IconLook::Field)
        .palette(icon_palette(palette))
        .active(active)
        .tooltip(tip)
}

/// `FieldButtons` with the page, split-view and Site Controls buttons (Toolbar.tsx:259-278).
fn field_buttons<S: Host>(theme: &Rc<Theme>, palette: &ToolbarPalette, pane: &Pane) -> El {
    let lit = Lit::new(true);
    let mut buttons = row()
        .items_center()
        .pr(space::XXS)
        .child(page_button::<S>(theme, palette, pane));
    if !pane.in_split {
        let tab = pane.tab.clone();
        let tip = tooltip("Open Split View", "openSplitPane");
        buttons = buttons.child(
            field_button(palette, "rectangle.split.2x1", tip, false).build(
                theme,
                &lit,
                move |_: &mut S, _| handlers::open_split(&tab),
                None,
            ),
        );
    }
    buttons.child(site_controls_button::<S>(theme, palette, pane))
}

/// The Site Controls button of the field, lit while the popover shows.
fn site_controls_button<S: Host>(theme: &Rc<Theme>, palette: &ToolbarPalette, pane: &Pane) -> El {
    let tab = pane.tab.clone();
    field_button(
        palette,
        "slider.horizontal.3",
        "Site Controls".into(),
        pane.site_controls,
    )
    .build(
        theme,
        &Lit::new(true),
        move |s: &mut S, _| handlers::toggle_site_controls(s, &tab),
        None,
    )
}

/// `BookmarkButton` (Toolbar.tsx:339-345): the page button of the field.
fn page_button<S: Host>(theme: &Rc<Theme>, palette: &ToolbarPalette, pane: &Pane) -> El {
    let (icon, tip) = if pane.bookmarked {
        ("bookmark.fill", "Remove Bookmark".to_owned())
    } else {
        ("bookmark", tooltip("Bookmark This Page", "bookmarkPage"))
    };
    let tab = pane.tab.clone();
    field_button(palette, icon, tip, false).build(
        theme,
        &Lit::new(true),
        move |_: &mut S, _| with_pane_mut(&tab, |p| p.bookmarked = !p.bookmarked),
        None,
    )
}

/// `SidebarUrlField` (Toolbar.tsx:280-323): the field of the sidebar, `height` tall, with the site or lock button
/// leading, the host and the fading trail, the page buttons and `accessory` (the extensions) trailing. The buttons
/// take the regular row (`ToolbarRowContext` of `TOOLBAR_ROWS.regular`).
pub fn sidebar_url_field<S: Host>(pane: &Pane, height: f32, accessory: Option<El>) -> El {
    let theme = use_theme();
    let palette = pane_palette(&theme, pane);
    let r = reads();
    let hovered = pane.hovered || pane.site_controls;
    let shown = sidebar_field_buttons(r.buttons, hovered, pane.insecure.is_some(), false);
    let mut field = row()
        .key(format!("sidebar-url-field-{}", pane.tab))
        .w_full()
        .h(height)
        .items_center()
        .child(sidebar_field_fill(&theme, hovered));
    if pane.is_loading {
        field = field.child(load_fill(&theme, pane.progress));
    }
    if shown.leading {
        let (icon, tip) = match pane.insecure {
            Some(_) => (LOCK_ICON, "Connection is not secure"),
            None => ("slider.horizontal.3", "Site Controls"),
        };
        let mut lead = icon_palette(&palette);
        if pane.insecure == Some(Insecure::CertificateError) {
            lead.icon = theme.destructive;
        }
        let tab = pane.tab.clone();
        field = field.child(field_site_button::<S>(
            &theme,
            icon,
            tip,
            pane.site_controls,
            lead,
            move |s: &mut S| handlers::toggle_site_controls(s, &tab),
        ));
    }
    let left = if shown.leading {
        SIDEBAR_TEXT_GAP
    } else {
        SIDEBAR_TEXT_ALONE
    };
    let host = page_host_label(&pane.url).unwrap_or_default();
    let trail = url_trail(&pane.url, &pane.title, hovered, r.show_full_url).unwrap_or_default();
    let label = row()
        .min_w(0.0)
        .items_center()
        .child(host_label(&palette, host))
        .child(
            Text::new(trail)
                .color(palette.secondary)
                .build_fading()
                .grow(1.0)
                .min_w(0.0),
        );
    field = field.child(address_press::<S>(label, pane, left, height));
    let buttons = with_toolbar_row(ToolbarRowKind::Regular, || {
        let mut buttons = row().items_center().pr(space::XS);
        if shown.page {
            buttons = buttons.child(page_button::<S>(&theme, &palette, pane));
        }
        if shown.site_controls {
            buttons = buttons.child(site_controls_button::<S>(&theme, &palette, pane));
        }
        buttons
    });
    let buttons = buttons.children(accessory.filter(|_| shown.extensions));
    track_hover::<S>(field.child(buttons), &pane.tab)
}

/// The width of the row of `tab` as the last layout laid it.
pub fn laid_width<S: 'static>(cx: &Cx<S>, tab: &str) -> Option<f32> {
    cx.layout_size(&format!("toolbar-{tab}")).map(|[w, _]| w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebar_button_takes_the_first_slot() {
        let with = geometry(true);
        let without = geometry(false);
        assert_eq!(with.sidebar_button, Some(layout::TOOLBAR_ICON_CENTERS[0]));
        assert_eq!(without.sidebar_button, None);
        assert_eq!(without.back, layout::TOOLBAR_ICON_CENTERS[0]);
        assert!(without.url_left < with.url_left);
    }

    #[test]
    fn the_lock_moves_the_text() {
        assert_eq!(url_text_left(false), 8.0);
        assert_eq!(url_text_left(true), LOCK_LEFT + LOCK_WIDTH + LOCK_GAP);
    }

    #[test]
    fn the_load_fill_leaves_an_accent_that_matches_the_band() {
        let theme = use_theme();
        let mut palette = *site_palette(&theme, true, true, Some(theme.accent));
        assert_eq!(load_fill_color(&palette, theme.accent), palette.text);
        palette.background = None;
        assert_eq!(load_fill_color(&palette, theme.accent), theme.accent);
    }
}
