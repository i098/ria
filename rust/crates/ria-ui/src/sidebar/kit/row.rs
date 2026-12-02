// Ported from ardia apps/browser/src/components/sidebar/SidebarRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts of a row of the sidebar: the frame of its title, its surface, its label, and a row of a list
//! (`SidebarRow.tsx`).
//!
//! Changes from Ardia:
//! - `useRowSurfaceLayer` keeps one React element per look. A Rust view puts [`row_surface`] in `rune::memo`
//!   with [`row_surface_version`] as the version. The children of a row are not in the version.
//! - `rowSurfaceFrame` and the frames of the title cache one style object per key. A Rust view builds the frame
//!   each time; Rune diff paints only a change.
//! - `drawnFadeLabel` is [`fade_label`] here. It draws in the sidebar text scope.

use rune::memo::digest;
use rune::{Color, El, TextStyle, el, memo, row, text};

use super::tokens::{SELECTED_ROW_SHADOW_OFFSET, SLEEPING_TITLE_OPACITY, tab_row};
use crate::ui::primitives::FADE_WIDTH;
use crate::ui::theme::look::{TypeSize, WeightName, sidebar_line_height, weight};
use crate::ui::theme::{
    RadiusName, SelectedTabGlow, Theme, layout, radius, sidebar_font, sidebar_points, with_alpha,
};
use ria_state::shared::single_line::single_line;

/// The height of the frame of the title of a row (`rowTitleFrame`, `SidebarRow.tsx:8`): the taller of the
/// title and a body line with 2 points.
pub fn row_title_height() -> f32 {
    tab_row::title_height().max(sidebar_line_height(TypeSize::Body) + 2.0)
}

/// The height of the frame of the title of a compact row (`compactTitleFrame`, `SidebarRow.tsx:10`).
pub fn compact_title_height() -> f32 {
    tab_row::compact_title_height().max(sidebar_line_height(TypeSize::Small) + 2.0)
}

/// Puts `label` in the frame of the title of a row: the width that is left, the height of the frame, and the
/// gap of the title on its left (`SidebarRow.tsx:8-10`).
pub fn in_title_frame(label: El, compact: bool) -> El {
    let height = if compact {
        compact_title_height()
    } else {
        row_title_height()
    };
    label.grow(1.0).h(height).ml(tab_row::TITLE_GAP)
}

/// The style of a text in the sidebar: the size of a type step, with the weight of the row labels.
pub(crate) fn sidebar_style(size: TypeSize, weight_name: Option<WeightName>) -> TextStyle {
    let mut style = sidebar_font(size);
    if let Some(name) = weight_name {
        style.weight = weight(name);
    }
    style
}

/// `drawnFadeLabel` (`ui/FadeLabel.tsx:33-38`): one line, with the trailing edge fading over 24 points.
pub(crate) fn fade_label(content: &str, style: TextStyle, color: Color) -> El {
    text(single_line(content))
        .font(style)
        .color(color)
        .truncate_fade_width(sidebar_points(FADE_WIDTH) / style.size)
        .transition(rune::Transition::none())
}

/// A label that a press or a fade can strike through, in the colour of its text.
pub(crate) fn struck(label: El, content: &str) -> El {
    label.strike(0, single_line(content).len(), None)
}

/// The look of the surface of a row, without its children (`useRowSurfaceLayer`, `SidebarRow.tsx:49-61`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSurface {
    pub fill: Color,
    pub selected: bool,
    /// The width of the border in points. 0 draws no border.
    pub border: f32,
    /// The colour of the border when the row is not selected.
    pub stroke: Option<Color>,
    pub corner_radius: f32,
}

impl Default for RowSurface {
    /// The defaults of `SidebarRowSurface` (`SidebarRow.tsx:12-20`): no fill, not selected, no border, and
    /// the chrome radius.
    fn default() -> RowSurface {
        RowSurface {
            fill: Color::TRANSPARENT,
            selected: false,
            border: 0.0,
            stroke: None,
            corner_radius: radius(RadiusName::Chrome),
        }
    }
}

/// The surface of a row (`useRowSurfaceLayer`, `SidebarRow.tsx:49-83`): its fill at its corner radius, its
/// stroke, and when the row is selected the border of the theme with its top and bottom colours and the glow
/// at `(0, 0.5)`. The surface takes no pointer.
pub fn row_surface(theme: &Theme, glow: &SelectedTabGlow, surface: &RowSurface) -> El {
    let el = el()
        .fill(surface.fill)
        .radius(surface.corner_radius)
        .inert()
        .transition(rune::Transition::none());
    let el = if surface.selected {
        el.border_gradient(
            surface.border,
            theme.tab_selected_border[0],
            theme.tab_selected_border[1],
        )
    } else {
        match surface.stroke {
            Some(stroke) => el.border(surface.border, stroke),
            None => el,
        }
    };
    if surface.selected {
        el.shadow(
            SELECTED_ROW_SHADOW_OFFSET[1],
            2.0 * glow.shadow_radius,
            // A layer shadow multiplies the alpha of its colour (0.15) by its opacity, so the glow stays faint.
            with_alpha(glow.shadow_color, glow.shadow_color.a * glow.shadow_opacity),
        )
    } else {
        el
    }
}

/// What makes the surface of a row build again: its look alone (`SidebarRow.tsx:81`), so that a change in the
/// children of the row keeps the surface.
pub fn row_surface_version(
    theme: &Theme,
    glow: &SelectedTabGlow,
    surface: &RowSurface,
) -> (u64, u64) {
    digest(&(
        bits(surface.fill),
        surface.selected,
        surface.border.to_bits(),
        surface.stroke.map(bits),
        surface.corner_radius.to_bits(),
        theme.tab_selected_border.map(bits),
        bits(glow.shadow_color),
        glow.shadow_opacity.to_bits(),
        glow.shadow_radius.to_bits(),
    ))
}

/// The surface of a row in the tree under `id`, built again only when its look changes.
pub fn row_surface_layer(
    id: impl Into<String>,
    theme: &Theme,
    glow: &SelectedTabGlow,
    surface: &RowSurface,
) -> El {
    memo(id, row_surface_version(theme, glow, surface), || {
        row_surface(theme, glow, surface)
    })
}

/// The frame of a row (`rowSurfaceFrame`, `SidebarRow.tsx:42-47`): the row height, with its items centred and
/// the pads on its left and right.
pub fn row_surface_frame(pad_left: f32, pad_right: f32) -> El {
    row()
        .h(layout::row_height())
        .items_center()
        .pl(pad_left)
        .pr(pad_right)
}

/// A row with its surface under its children (`SidebarRowSurface`, `SidebarRow.tsx:12-38`): content left 9
/// and trailing 6.
pub fn sidebar_row(
    theme: &Theme,
    glow: &SelectedTabGlow,
    surface: &RowSurface,
    children: impl IntoIterator<Item = El>,
) -> El {
    row_surface_frame(tab_row::CONTENT_LEFT, tab_row::TRAILING)
        .child(row_surface_layer("row-surface", theme, glow, surface).pin(
            Some(0.0),
            Some(0.0),
            Some(0.0),
            Some(0.0),
        ))
        .children(children)
}

/// The label of a row (`SidebarRowLabel`, `SidebarRow.tsx:85-92`): a fading label at the size of the sidebar,
/// medium or regular, which a sleeping or unloaded tab strikes at the opacity of a sleeping title.
pub fn sidebar_row_label(
    content: &str,
    color: Color,
    weight_name: WeightName,
    compact: bool,
    is_struck: bool,
) -> El {
    let size = if compact {
        TypeSize::Small
    } else {
        TypeSize::Body
    };
    let mut label = fade_label(content, sidebar_style(size, Some(weight_name)), color);
    if is_struck {
        label = struck(label, content).opacity(SLEEPING_TITLE_OPACITY);
    }
    in_title_frame(label, compact)
}

/// A row of a list (`SidebarListRow`, `SidebarRow.tsx:94-105`): a fixed height at the tile radius, with
/// content left 9, the pad on its right, and an optional fill.
pub fn sidebar_list_row(
    height: f32,
    fill: Option<Color>,
    pad_right: f32,
    children: impl IntoIterator<Item = El>,
) -> El {
    row()
        .h(height)
        .radius(radius(RadiusName::Tile))
        .items_center()
        .pl(tab_row::CONTENT_LEFT)
        .pr(pad_right)
        .fill(fill.unwrap_or(Color::TRANSPARENT))
        .children(children)
}

/// The bits of a colour, so that a look can be hashed.
fn bits(color: Color) -> [u32; 4] {
    [
        color.r.to_bits(),
        color.g.to_bits(),
        color.b.to_bits(),
        color.a.to_bits(),
    ]
}
