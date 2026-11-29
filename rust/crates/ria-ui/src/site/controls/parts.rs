// Ported from ardia apps/browser/src/components/site/SiteControlsParts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts of Site Controls: the metrics (`SITE_PANEL`), the tile plate (`Tile`), the grids and rows of tiles,
//! the action and extension tiles, the setting row, the footer chip and the More button.
//!
//! Changes from Ardia:
//! - Rune draws hover and press as element tracks, so a tile is a plate with its rest, hover and pressed fills
//!   ([`hover_swap`]) instead of a component that reads its hover state. An open tile rests at its pressed fill.
//! - In glass the fills are the control glass tints over the panel, not a `GlassFill` layer per tile.
//! - The press motion is [`press_scale`] with Ardia's scales (A-205 to A-209).

use rune::{El, Tx, el, row};

use super::tokens::site_tokens;
use crate::plugins::chrome::page_bar_buttons::icon_palette;
use crate::ui::controls::button::{IconButton, hover_swap, press_scale};
use crate::ui::controls::{ContextMenu, IconLook, Lit};
use crate::ui::floating::popover::panel as metrics;
use crate::ui::floating::{GlassState, GlassSurface, control_glass_tint, menu_row_fill, use_glass};
use crate::ui::motion::press::button_motion::{CONTROL_PRESS_SCALE, ICON_PRESS_SCALE};
use crate::ui::primitives::{Text, dot, symbol};
use crate::ui::theme::{
    RadiusName, Theme, ToolbarPalette, TypeSize, WeightName, capsule, hairline, radius, space,
};

/// `SITE_PANEL` (SiteControlsParts.tsx:8-19).
pub mod site_panel {
    use crate::ui::theme::space;

    pub const WIDTH: f32 = 288.0;
    pub const GAP: f32 = space::M;
    pub const ACTION_HEIGHT: f32 = 40.0;
    pub const CAPTION_HEIGHT: f32 = 44.0;
    pub const EXTENSION_HEIGHT: f32 = 36.0;
    pub const SECTION_TOP: f32 = space::XL;
    pub const SECTION_GAP: f32 = space::M;
    pub const SETTING_HEIGHT: f32 = 42.0;
    pub const SETTING_BADGE: f32 = 26.0;
    pub const FOOTER_CONTROL: f32 = 26.0;
}

/// `TileShape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Tile,
    Row,
    Capsule,
}

/// How a tile looks besides hover and press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileLook {
    pub open: bool,
    pub quiet: bool,
    pub stroke: bool,
    /// Draws no hover or press: a row with no action.
    pub inert: bool,
}

/// The handler of a row or a tile: the state and the transaction of the press.
pub type Press<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// The key of the address field control the Site Controls panel and its menus drop from.
pub const ANCHOR_KEY: &str = "site-field-site-controls";

/// `Tile` (SiteControlsParts.tsx:23-56): a plate of `shape` and `height` under `content`.
pub fn tile(theme: &Theme, shape: Shape, height: f32, look: TileLook, content: El) -> El {
    let corner = match shape {
        Shape::Tile => radius(RadiusName::Tile),
        Shape::Row => crate::ui::floating::row_radius(),
        Shape::Capsule => capsule(height),
    };
    let glass = use_glass(GlassSurface::Panes);
    let [rest, hover, pressed] = tile_fills(theme, shape, look, glass);
    let mut plate = el().h(height).radius(corner).child(content);
    if look.stroke && !glass {
        plate = plate.border(hairline::RING, site_tokens(theme.roles.dark).tile_stroke);
    }
    if look.inert {
        return plate.fill(rest);
    }
    hover_swap(plate, rest, hover, pressed)
}

/// The fill of a tile at rest, on hover and when pressed.
fn tile_fills(theme: &Theme, shape: Shape, look: TileLook, glass: bool) -> [rune::Color; 3] {
    let site = site_tokens(theme.roles.dark);
    if shape == Shape::Row || look.quiet {
        // A row and a quiet tile draw only when lit (`menuRowFill`).
        let lit = menu_row_fill(theme, true);
        [
            if look.open {
                lit
            } else {
                rune::Color::TRANSPARENT
            },
            menu_row_fill(theme, false),
            lit,
        ]
    } else if glass {
        let tint = |state| control_glass_tint(theme, state, 1.0);
        let rest = tint(if look.open {
            GlassState::Pressed
        } else {
            GlassState::Rest
        });
        [rest, tint(GlassState::Lit), tint(GlassState::Pressed)]
    } else {
        let rest = if look.open {
            site.tile_pressed
        } else {
            site.tile
        };
        [rest, site.tile_hover, site.tile_pressed]
    }
}

/// `gridColumns` (SiteControlsParts.tsx:58-60): three columns under three action tiles, else four.
pub fn grid_columns(action_count: usize) -> usize {
    if action_count == 3 { 3 } else { 4 }
}

/// The width of one of `columns` equal cells across the panel, as `flex: 1` with a zero basis lays them out.
// shortcut: Rune has no flex basis, so the cells take this width; upgrade when the panel width is not fixed.
fn cell_width(columns: usize) -> f32 {
    let n = columns.max(1) as f32;
    (site_panel::WIDTH - 2.0 * metrics::INSET - (n - 1.0) * site_panel::GAP) / n
}

/// `TileGrid` (SiteControlsParts.tsx:62-77): `cells` in rows of `columns`; a short last row keeps its cells the
/// width of the ones above with empty spacers.
pub fn tile_grid(columns: usize, cells: Vec<El>) -> El {
    let columns = columns.max(1);
    let w = cell_width(columns);
    let mut grid = rune::col().gap(site_panel::GAP).px(metrics::INSET);
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        let line: Vec<El> = cells.by_ref().take(columns).map(|c| c.w(w)).collect();
        let spacers = columns - line.len();
        grid = grid.child(
            row()
                .w_full()
                .gap(site_panel::GAP)
                .children(line)
                .children((0..spacers).map(|_| el().w(w))),
        );
    }
    grid
}

/// `TileRow` (SiteControlsParts.tsx:79-81).
pub fn tile_row(tiles: Vec<El>) -> El {
    let w = cell_width(tiles.len());
    row()
        .w_full()
        .gap(site_panel::GAP)
        .px(metrics::INSET)
        .children(tiles.into_iter().map(|t| t.w(w)))
}

fn cell(el: El) -> El {
    el.min_w(0.0)
}

/// `ActionTile` (SiteControlsParts.tsx:87-128): a stroked tile with a 15-point glyph, the label as its tooltip and
/// its accessibility label, in the accent when `active`. `active` is its selected state when it has one.
pub fn action_tile<S: 'static>(
    theme: &Theme,
    key: &str,
    icon: &str,
    label: &str,
    active: Option<bool>,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let on = active == Some(true);
    let glyph = el().size(22.0, 22.0).center().inert().child(symbol(
        icon,
        15.0,
        WeightName::Regular,
        if on {
            theme.roles.accent
        } else {
            theme.roles.icon
        },
    ));
    let look = TileLook {
        stroke: true,
        ..TileLook::default()
    };
    let plate = tile(
        theme,
        Shape::Tile,
        site_panel::ACTION_HEIGHT,
        look,
        glyph.w_full().h_full(),
    );
    let mut button = press_scale(plate, true, CONTROL_PRESS_SCALE)
        .key(format!("site-action-{key}"))
        .role("button")
        .label(label)
        .help(label)
        .on_press_tx(on_press);
    if let Some(on) = active {
        button = button.checked(on);
    }
    cell(button)
}

/// `ExtensionTile` (SiteControlsParts.tsx:133-169): an unstroked tile with the extension's icon, or `fallback` as
/// a symbol, and its name as tooltip. A secondary press opens `on_context_menu` at the pointer.
pub fn extension_tile<S: 'static>(
    theme: &Theme,
    key: &str,
    name: &str,
    icon: Option<El>,
    fallback: &str,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
    on_context_menu: Option<ContextMenu<S>>,
) -> El {
    let face = match icon {
        Some(icon) => icon,
        None => el().size(20.0, 20.0).center().child(symbol(
            fallback,
            14.0,
            WeightName::Regular,
            theme.roles.icon,
        )),
    };
    let content = el().w_full().h_full().center().inert().child(face);
    let plate = tile(
        theme,
        Shape::Tile,
        site_panel::EXTENSION_HEIGHT,
        TileLook::default(),
        content,
    );
    let mut button = press_scale(plate, true, CONTROL_PRESS_SCALE)
        .key(format!("site-extension-{key}"))
        .role("button")
        .label(name)
        .help(name)
        .on_press_tx(on_press);
    if let Some(menu) = on_context_menu {
        button = button.on_secondary_press(move |s: &mut S, p, tx| menu(s, p, tx));
    }
    cell(button)
}

/// `SettingRow` (SiteControlsParts.tsx:173-218): a row with a 26-point badge, accent when `on`, the title and the
/// value under it. A row without `on_press` draws no hover and takes no press.
pub fn setting_row<S: 'static>(
    theme: &Theme,
    key: &str,
    icon: &str,
    title: &str,
    value: &str,
    on: bool,
    on_press: Option<Press<S>>,
) -> El {
    let roles = &theme.roles;
    let site = site_tokens(roles.dark);
    let glyph = el().size(18.0, 18.0).center().child(symbol(
        icon,
        12.0,
        WeightName::Medium,
        if on { roles.on_accent } else { roles.icon },
    ));
    let badge = dot(
        site_panel::SETTING_BADGE,
        if on { roles.accent } else { site.tile_hover },
        None,
        Some(glyph),
    );
    let badge = press_scale(
        el().inert().child(badge),
        on_press.is_some(),
        ICON_PRESS_SCALE,
    );
    let text = rune::col()
        .grow(1.0)
        .min_w(0.0)
        .child(Text::new(title).weight(WeightName::Medium).lines(1).build())
        .child(
            Text::new(value)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .lines(1)
                .build(),
        );
    let content = row()
        .w_full()
        .h_full()
        .px(metrics::ROW_PADDING)
        .items_center()
        .gap(metrics::ICON_GAP)
        .child(badge)
        .child(text);
    let look = TileLook {
        inert: on_press.is_none(),
        ..TileLook::default()
    };
    let plate = tile(theme, Shape::Row, site_panel::SETTING_HEIGHT, look, content)
        .mx(metrics::ROW_INSET)
        .key(format!("site-setting-{key}"));
    match on_press {
        None => plate,
        Some(press) => plate
            .role("button")
            .label(format!("{title}: {value}"))
            .on_press_tx(move |s: &mut S, tx| press(s, tx)),
    }
}

/// `ChipButton` (SiteControlsParts.tsx:222-257): a footer chip with a glyph and a title in `color`.
#[allow(clippy::too_many_arguments)]
pub fn chip_button<S: 'static>(
    theme: &Theme,
    key: &str,
    icon: &str,
    title: &str,
    color: Option<rune::Color>,
    open: bool,
    tooltip: Option<&str>,
    on_press: Option<Press<S>>,
) -> El {
    let ink = color.unwrap_or(theme.roles.icon);
    let content = row()
        .h_full()
        .px(space::M)
        .items_center()
        .gap(space::XS)
        .inert()
        .child(
            el().size(14.0, 16.0)
                .center()
                .child(symbol(icon, 11.0, WeightName::Medium, ink)),
        )
        .child({
            let label = Text::new(title)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .lines(1);
            match color {
                Some(c) => label.color(c).build(),
                None => label.build(),
            }
        });
    let look = TileLook {
        open,
        inert: on_press.is_none(),
        ..TileLook::default()
    };
    let plate = tile(
        theme,
        Shape::Tile,
        site_panel::FOOTER_CONTROL,
        look,
        content,
    );
    let mut chip = press_scale(plate, on_press.is_some(), CONTROL_PRESS_SCALE)
        .key(format!("site-chip-{key}"))
        .role("button")
        .label(title)
        .expanded(open);
    if let Some(tip) = tooltip {
        chip = chip.help(tip);
    }
    match on_press {
        Some(press) => chip.on_press_tx(move |s: &mut S, tx| press(s, tx)),
        None => chip,
    }
}

/// `MoreButton` (SiteControlsParts.tsx:263-283): the capsule with an ellipsis that opens and closes More.
pub fn more_button<S: 'static>(
    theme: &Theme,
    open: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label = if open {
        "Fewer Site Controls"
    } else {
        "More Site Controls"
    };
    let glyph = el()
        .w(site_panel::FOOTER_CONTROL)
        .h_full()
        .center()
        .inert()
        .child(symbol(
            "ellipsis",
            12.0,
            WeightName::Semibold,
            theme.roles.icon,
        ));
    let look = TileLook {
        open,
        ..TileLook::default()
    };
    let plate = tile(
        theme,
        Shape::Capsule,
        site_panel::FOOTER_CONTROL,
        look,
        glyph,
    )
    .w(site_panel::FOOTER_CONTROL);
    press_scale(plate, true, CONTROL_PRESS_SCALE)
        .key("site-more")
        .role("button")
        .label(label)
        .help(label)
        .expanded(open)
        .on_press(on_press)
}

/// A toolbar button inside the address field (`Button variant="icon" toolbar look="field"`): the zoom, Reader and
/// translate buttons. `color` tints the glyph, as the accent of an active Reader or translation.
#[allow(clippy::too_many_arguments)]
pub fn field_button<S: 'static>(
    theme: &Theme,
    key: &str,
    icon: &'static str,
    palette: &ToolbarPalette,
    active: bool,
    color: Option<rune::Color>,
    tooltip: String,
    on_press: impl Fn(&mut S) + 'static,
    on_context_menu: Option<ContextMenu<S>>,
) -> El {
    let mut button = IconButton::new(icon)
        .look(IconLook::Field)
        .palette(icon_palette(palette))
        .active(active)
        .tooltip(tooltip)
        .toolbar();
    if let Some(color) = color {
        button = button.color(color);
    }
    button
        .build(
            theme,
            &Lit::new(false),
            move |s: &mut S, _| on_press(s),
            on_context_menu,
        )
        .key(format!("site-field-{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_actions_make_three_columns() {
        assert_eq!(grid_columns(3), 3);
        assert_eq!(grid_columns(2), 4);
        assert_eq!(grid_columns(4), 4);
    }
}
