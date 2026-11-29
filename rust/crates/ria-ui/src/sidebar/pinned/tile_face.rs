// Ported from ardia apps/browser/src/components/sidebar/TileFace.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The face of a pinned tile (`TileFace.tsx`): the letter tile of quiet rows, the glass tile, the selected
//! tiles, the resting tile, the folder drop ring and the slot of a tile in the grid.
//!
//! Changes from Ardia:
//! - Ardia draws the active tile of a site with a tile theme in `DockSelection`, a native view that takes its
//!   colours from the favicon. Ria has no tile theme store yet (`state/favicons/tileTheme`), so every tile has
//!   none: an active tile draws the selected look of the setting (the rim, the fill or the outline), and an active
//!   glass tile draws a ring of [`GLASS_RING`] in the selected fill.
//! - `TabBadges` (the media badges under the icon) has no port yet, so the icon has no badge under it.
//! - The hover and the press of a tile come from the view, as Ardia's hover controller and press area give
//!   them; the fills fade with `HoverSwap`.
//! - `useSlotPosition` keeps an `Animated.ValueXY`. Rune moves an element on its layout spring, so
//!   [`slot_spring`] picks that spring: [`slide`] when the slot changes and the width does not, else none. Rune
//!   drops the motion of an element that leaves the tree, which is the stop on unmount.

use rune::{Color, El, Spring, el, text};

use super::placeholder::{TileData, TopAppLook};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::row::sidebar_style;
use crate::sidebar::kit::tokens::{SidebarTokens, TILE_RIM, sidebar_tokens, tile_glow};
use crate::ui::floating::glass::{GlassFill, GlassState};
use crate::ui::motion::hover_swap;
use crate::ui::theme::{
    RadiusName, Theme, TypeSize, WeightName, hairline, layout, radius, with_alpha,
};
use ria_state::shared::tile_letter::tile_letter_of;

/// `SELECTION_STROKE` (`TileFace.tsx:20`).
pub const SELECTION_STROKE: f32 = 3.0;
/// `GLASS_RING` (`TileFace.tsx:21`).
pub const GLASS_RING: f32 = 2.0;
/// `LETTER_SCALE` (`TileFace.tsx:30`): the letter of a quiet tile at 12 points on a 34-point tile.
pub const LETTER_SCALE: f32 = 12.0 / 34.0;
/// `ASLEEP_LETTER` (`TileFace.tsx:31`).
pub const ASLEEP_LETTER: f32 = 0.45;
/// `RING_OUTSET` (`TileFace.tsx:227`).
pub const RING_OUTSET: f32 = 3.0;
/// The scale of the folder drop ring and of the folder panel when they are hidden (`TileFace.tsx:251`).
pub const HIDDEN_SCALE: f32 = 0.92;

/// `SLIDE` (`tabstrip/tokens.ts:82`): a critically damped spring of response `2π / 90`, stiffness 8100 and
/// damping 180 at mass 1.
pub fn slide() -> Spring {
    Spring::from_omega_zeta(90.0, 1.0)
}

/// What a face shows (`FaceState`, `TileFace.tsx:23`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceState {
    pub width: f32,
    pub active: bool,
    pub selected: bool,
    pub hovered: bool,
    pub pressed: bool,
}

impl FaceState {
    /// The tile shows its fill: pressed, active, selected or hovered.
    pub fn lit(&self) -> bool {
        self.pressed || self.active || self.selected || self.hovered
    }
}

/// The settings that pick the style of a face: quiet rows, glass, and the look of the selected top app.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceLook {
    pub quiet: bool,
    pub glass: bool,
    pub top_app: TopAppLook,
}

/// The style of a face (`TileFace.tsx:26-27, 65-152`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceStyle {
    Letter,
    Glass,
    PlainSelected,
    RimSelected,
    Resting,
}

/// The style that `TileFace` draws for `state` and `look`. A tile theme would add `DockSelection` before the
/// plain selected tile; Ria has none yet.
pub fn face_style(state: &FaceState, look: &FaceLook) -> FaceStyle {
    if look.quiet {
        FaceStyle::Letter
    } else if look.glass {
        FaceStyle::Glass
    } else if state.active && look.top_app != TopAppLook::Ring {
        FaceStyle::PlainSelected
    } else if state.active {
        FaceStyle::RimSelected
    } else {
        FaceStyle::Resting
    }
}

/// The colour a fill takes under a press, or its hover colour at rest.
fn press_or(pressed: bool, down: Color, rest: Color) -> Color {
    if pressed { down } else { rest }
}

/// A box of the tile size with its content in the middle.
fn tile_box(width: f32) -> El {
    el().w(width)
        .h(layout::pinned_height())
        .center()
        .transition(rune::Transition::none())
}

/// The icon of the tab of a tile (`TabIcon` in `RichTileFace`).
fn tile_icon(theme: &Theme, images: &dyn IconImages, tile: &TileData, tab_id: &str) -> El {
    let mut icon = TabIcon::from_facts(tile, true);
    icon.tab_id = Some(tab_id.to_owned());
    tab_icon(theme, images, &icon)
}

/// `TileFace` (`TileFace.tsx:26-28`): the letter tile in quiet rows, else the rich face. `badge` sits over the
/// face, as the folder glyph does; a pinned tile passes none and draws its overlays after its press area.
pub fn tile_face(
    theme: &Theme,
    images: &dyn IconImages,
    tab_id: &str,
    tile: &TileData,
    state: FaceState,
    look: FaceLook,
    badge: Option<El>,
) -> El {
    let face = match face_style(&state, &look) {
        FaceStyle::Letter => letter_tile(theme, tile, state, badge),
        style => {
            let icon = tile_icon(theme, images, tile, tab_id);
            let content: Vec<El> = std::iter::once(icon).chain(badge).collect();
            match style {
                FaceStyle::Glass => glass_tile(theme, state, look.top_app, tile.closed, content),
                FaceStyle::PlainSelected => plain_selected_tile(
                    theme,
                    state.width,
                    look.top_app == TopAppLook::Outline,
                    content,
                ),
                FaceStyle::RimSelected => rim_selected_tile(theme, state.width, content),
                _ => resting_tile(theme, state, look, tile.closed, content),
            }
        }
    };
    face.label(tile.title.clone())
}

/// `LetterTile` (`TileFace.tsx:33-62`): the first letter of the site or the title, at [`LETTER_SCALE`] of the
/// tile, which a sleeping tab draws at [`ASLEEP_LETTER`].
fn letter_tile(theme: &Theme, tile: &TileData, state: FaceState, badge: Option<El>) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let FaceState {
        width,
        active,
        selected,
        hovered,
        pressed,
    } = state;
    let height = layout::pinned_height();
    let ring = if selected && !active { 1.0 } else { 0.0 };
    let swap = hover_swap(Some(if active {
        tokens.quiet_tile_live
    } else {
        tokens.quiet_tile
    }))
    .shown(!active && (pressed || hovered || selected))
    .instant(active || selected)
    .color(press_or(pressed, tokens.quiet_pressed, tokens.quiet_wash))
    .radius(radius(RadiusName::Pinned))
    .under_border(ring)
    .build();
    let mut style = sidebar_style(TypeSize::Small, Some(WeightName::Medium));
    style.size = (width.min(height) * LETTER_SCALE * 2.0).round() / 2.0;
    let letter = text(tile_letter_of(&tile.url, &tile.title))
        .font(style)
        .color(with_alpha(
            theme.text_tab,
            if active {
                tokens.quiet_active_text
            } else {
                tokens.quiet_text
            },
        ))
        .opacity(if tile.sleeping && !active {
            ASLEEP_LETTER
        } else {
            1.0
        })
        .transition(rune::Transition::none());
    tile_box(width)
        .radius(radius(RadiusName::Pinned))
        .border(ring, tokens.drag_border)
        .child(swap)
        .child(letter)
        .children(badge)
}

/// `PlainSelectedTile` (`TileFace.tsx:154-172`): the selected fill, or a [`SELECTION_STROKE`] outline in it.
fn plain_selected_tile(theme: &Theme, width: f32, outline: bool, content: Vec<El>) -> El {
    let tile = tile_box(width).radius(radius(RadiusName::Pinned));
    let tile = if outline {
        tile.border(SELECTION_STROKE, theme.pinned_selected_fill)
    } else {
        tile.fill(theme.pinned_selected_fill)
    };
    tile.children(content)
}

/// The rimmed selected tile (`TileFace.tsx:118-145`): the rim colour [`TILE_RIM`] around the selected fill,
/// with its outline on the top edge and the tile glow under it.
fn rim_selected_tile(theme: &Theme, width: f32, mut content: Vec<El>) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let opacity = if theme.dark {
        tile_glow::OPACITY_DARK
    } else {
        tile_glow::OPACITY_LIGHT
    };
    let icon = content.remove(0);
    let inner = el()
        .grow(1.0)
        .w_full()
        .radius(radius(RadiusName::Pinned) - TILE_RIM)
        .fill(theme.pinned_selected_fill)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.pinned_selected_outline)
        .center()
        .child(icon);
    el().w(width)
        .h(layout::pinned_height())
        .padding(TILE_RIM)
        .radius(radius(RadiusName::Pinned))
        .fill(theme.pinned_selected_rim)
        .shadow(
            tile_glow::OFFSET[1],
            2.0 * tile_glow::RADIUS,
            with_alpha(tokens.tile_glow, opacity),
        )
        .transition(rune::Transition::none())
        .child(inner)
        .children(content)
}

/// `RestingTile` (`TileFace.tsx:174-219`): a quiet tile in quiet rows, the glass tile when glass is on, no
/// plate for a closed top app at rest, else the resting fill with a hairline border. A selected tile shows the
/// hover fill at once, with a 1-point drag border.
pub fn resting_tile(
    theme: &Theme,
    state: FaceState,
    look: FaceLook,
    bare: bool,
    content: Vec<El>,
) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let FaceState {
        width,
        selected,
        hovered,
        pressed,
        ..
    } = state;
    let pinned = radius(RadiusName::Pinned);
    let shown = pressed || hovered || selected;
    if look.quiet {
        let ring = if selected { 1.0 } else { 0.0 };
        return tile_box(width)
            .radius(pinned)
            .border(ring, tokens.drag_border)
            .child(
                hover_swap(Some(tokens.quiet_tile))
                    .shown(shown)
                    .instant(selected)
                    .color(press_or(pressed, tokens.quiet_pressed, tokens.quiet_wash))
                    .radius(pinned)
                    .under_border(ring)
                    .build(),
            )
            .children(content);
    }
    if look.glass {
        return glass_tile(
            theme,
            FaceState {
                active: false,
                ..state
            },
            TopAppLook::Ring,
            bare,
            content,
        );
    }
    if bare && !shown {
        return tile_box(width).children(content);
    }
    let border = if selected { 1.0 } else { hairline::RING };
    tile_box(width)
        .radius(pinned)
        .border(
            border,
            if selected {
                tokens.drag_border
            } else {
                theme.pinned_resting_stroke
            },
        )
        .child(
            hover_swap(Some(theme.pinned_resting))
                .shown(shown)
                .instant(selected)
                .color(press_or(pressed, theme.tab_pressed, theme.tab_hover))
                .radius(pinned)
                .under_border(border)
                .build(),
        )
        .children(content)
}

/// The glass state of a tile (`TileFace.tsx:205`).
pub fn glass_state(state: &FaceState, top_app: TopAppLook) -> GlassState {
    if state.pressed {
        GlassState::Pressed
    } else if state.active && top_app != TopAppLook::Outline {
        GlassState::Active
    } else if state.hovered || state.selected {
        GlassState::Lit
    } else {
        GlassState::Rest
    }
}

/// `GlassTile` (`TileFace.tsx:221-247`): the glass fill in the state of the tile. An active tile draws a
/// [`GLASS_RING`] ring, none for the fill look; another tile draws the hover fill and, when selected, a 1-point
/// drag border. A closed top app at rest has no plate.
fn glass_tile(
    theme: &Theme,
    state: FaceState,
    top_app: TopAppLook,
    bare: bool,
    content: Vec<El>,
) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let width = state.width;
    let pinned = radius(RadiusName::Pinned);
    if bare && !state.lit() {
        return tile_box(width).children(content);
    }
    let fill = GlassFill::new(pinned)
        .state(glass_state(&state, top_app))
        .build(theme);
    let marks = glass_marks(theme, &tokens, state, top_app, pinned);
    tile_box(width)
        .child(fill)
        .children(marks)
        .children(content)
}

/// The marks of a non-active glass tile (`GlassTile`, `TileFace.tsx:230-247`): the hover fill and, when
/// selected, a 1-point drag border; an active tile draws the selection ring instead.
fn glass_marks(
    theme: &Theme,
    tokens: &SidebarTokens,
    state: FaceState,
    top_app: TopAppLook,
    pinned: f32,
) -> Vec<El> {
    if state.active {
        let ring = if top_app == TopAppLook::Fill {
            0.0
        } else {
            GLASS_RING
        };
        return vec![
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(pinned)
                .border(ring, theme.pinned_selected_fill)
                .inert(),
        ];
    }
    let fill = hover_swap(None)
        .shown(state.hovered || state.selected || state.pressed)
        .instant(state.selected)
        .color(press_or(state.pressed, theme.tab_pressed, theme.tab_hover))
        .radius(pinned)
        .build();
    let ring = state.selected.then(|| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(pinned)
            .border(1.0, tokens.drag_border)
            .inert()
    });
    std::iter::once(fill).chain(ring).collect()
}

/// `FolderDropRing` (`TileFace.tsx:229-254`): a 2-point ring in the drop mark colour, [`RING_OUTSET`] outside
/// the tile, over the folder drop fill. It springs in on [`slide`] from [`HIDDEN_SCALE`] while a drag holds
/// over the tile, and takes no pointer.
pub fn folder_drop_ring(theme: &Theme, on: bool) -> El {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let o = -RING_OUTSET;
    el().key("folder-drop-ring")
        .pin(Some(o), Some(o), Some(o), Some(o))
        .radius(radius(RadiusName::Pinned) + RING_OUTSET)
        .border(2.0, tokens.drop_mark)
        .fill(tokens.folder_drop_fill)
        .opacity(if on { 1.0 } else { 0.0 })
        .scale(if on { 1.0 } else { HIDDEN_SCALE })
        .motion(slide())
        .inert()
}

/// How a tile reaches its slot (`useSlotPosition`, `TileFace.tsx:283-296`): at once while it is dragged, after
/// a resize or when the grid does not slide, else on [`slide`].
pub fn slot_spring(placed_width: f32, width: f32, sliding: bool, dragging: bool) -> Spring {
    let resized = placed_width != width;
    if sliding && !resized && !dragging {
        slide()
    } else {
        Spring::NONE
    }
}

/// The wrapper that places a tile at its slot (`position.getLayout()`). The folder drop ring and the face are
/// its children, so they move as one.
pub fn slot(key: String, x: f32, y: f32, spring: Spring, ring: El, face: El) -> El {
    el().key(key)
        .absolute(x, y)
        .motion(spring)
        .child(ring)
        .child(face)
}
