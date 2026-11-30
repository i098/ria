// Ria original, no Ardia source.

//! The pinned tiles of the sidebar (issue #234): the grid, the tile faces, the tile folder and its panel, and
//! their placeholder data. `view` is the screen of `Route::SidebarPinned`: the grid of the fixture in a strip
//! the width of a sidebar, with the folder panel and the folder menu over it. The sidebar frame embeds
//! [`pinned_grid::pinned_grid`] later.

pub mod folder_panel;
pub mod folder_tile;
pub mod pinned_grid;
pub mod placeholder;
pub mod tile_face;

#[cfg(test)]
mod tests;

use rune::{Cx, El, el};

use crate::host::Host;
use crate::sidebar::kit::hover::Rect;
use crate::sidebar::kit::placeholder::FixtureImages;
use crate::ui::theme::{layout, use_theme};

/// The width of the strip of the route: a sidebar of 250 points.
pub const STRIP_WIDTH: f32 = 250.0;

/// The screen of `Route::SidebarPinned`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    screen::<S>()
}

/// The strip of the route, for any state type: the handlers keep their state in the fixture.
pub fn screen<S: 'static>() -> El {
    let theme = use_theme();
    let fixture = placeholder::fixture();
    let inset = layout::SIDEBAR_INSET;
    let grid = pinned_grid::pinned_grid::<S>(
        &theme,
        &FixtureImages,
        &fixture,
        pinned_grid::tile_actions::<S>(),
        STRIP_WIDTH - inset * 2.0,
        false,
        false,
    );
    el().key("sidebar-pinned")
        .w(STRIP_WIDTH)
        .h_full()
        .px(inset)
        .on_layout(|_: &mut S, [x, y, width, height]| {
            placeholder::update(|f| {
                f.root = Some(Rect {
                    x,
                    y,
                    width,
                    height,
                })
            })
        })
        .children(grid)
        .children(folder_panel::folder_panel::<S>(
            &theme,
            &FixtureImages,
            &fixture,
        ))
        .children(folder_panel::folder_menu::<S>(&fixture))
}
