// Ported from ardia apps/browser/src/components/tabstrip/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pinned dock of the top strip (issue #321): the dock box and plate ([`dock`]), the tab and folder cells
//! ([`dock_cell`]), the tile face ([`face`]), the pin-out and tab-in drags ([`cross`]) and their placeholder data
//! ([`state`], [`placeholder_dock`]). `view` is the screen of `Route::TabStripPinned`: the dock at the strip
//! start, then a row of strip tabs that a tile pins out to and a tab pins in from.
//!
//! Changes from Ardia:
//! - The constants are the dock rows of `tokens.ts:4-40`; the rest of that file belongs to the strip surface.
//! - The strip tabs after the dock are plain placeholder chips with one width, so the route shows both cross
//!   drags alone; the top strip of the strip surface (#316) owns the real chip row and embeds
//!   [`dock::pinned_dock`] there.
//! - The cells live in `dock_cell.rs`, not the `cell.rs` of issue #321: the sentrux gate resolves every
//!   `std::cell` import to a file named `cell.rs`.

pub mod cross;
pub mod dock;
pub mod dock_cell;
pub mod face;
pub mod placeholder_dock;
pub mod state;

use rune::{Cx, El, Spring, el};

use crate::host::Host;
use crate::sidebar::pinned::tile_face::slide;
use crate::sidebar::tab_switcher::placeholder::SwitcherImages;
use crate::ui::motion::motion_allowed;
use crate::ui::theme::{RadiusName, concentric, radius, use_theme};

/// `TOP_STRIP_HEIGHT` (`tokens.ts:4`).
pub const TOP_STRIP_HEIGHT: f32 = 42.0;
/// `ITEM_HEIGHT` (`tokens.ts:6`).
pub const ITEM_HEIGHT: f32 = 32.0;
/// `ITEM_TOP` (`tokens.ts:7`): the item top in the strip, `MID - ITEM_HEIGHT / 2`.
pub const ITEM_TOP: f32 = 21.0 - ITEM_HEIGHT / 2.0;
/// `PINNED_CELL` (`tokens.ts:19`).
pub const PINNED_CELL: f32 = 34.0;
/// `PINNED_SPACING` (`tokens.ts:20`).
pub const PINNED_SPACING: f32 = 2.0;
/// `PINNED_FACE_INSET` (`tokens.ts:21`).
pub const PINNED_FACE_INSET: f32 = 2.0;
/// `PINNED_RING_STROKE` (`tokens.ts:23`).
pub const PINNED_RING_STROKE: f32 = 2.0;
/// `DOCK_GAP` (`tokens.ts:24`).
pub const DOCK_GAP: f32 = 4.5;
/// `GAP` (`tokens.ts:35`).
pub const GAP: f32 = 4.0;
/// `FAVICON` (`tokens.ts:37`).
pub const FAVICON: f32 = 16.0;
/// `CHIP_HAIRLINE` (`tokens.ts:40`).
pub const CHIP_HAIRLINE: f32 = 0.5;
/// `MAX_CHIP` (`tokens.ts:31`).
pub const MAX_CHIP: f32 = 173.0;
/// `LIFT_SLOP` (`tokens.ts:58`): the travel before a press becomes a drag.
pub const LIFT_SLOP: f32 = 12.0;
/// The left padding of the strip before the dock (`flare` of `StripPage.tsx:306`, at rest).
pub const STRIP_PAD: f32 = 12.0;
/// The side of a face: the cell less its inset on each side (`PinnedDock.tsx:101-102`).
pub const FACE_WIDTH: f32 = PINNED_CELL - PINNED_FACE_INSET * 2.0;
/// The height of a face (`PinnedDock.tsx:102`).
pub const FACE_HEIGHT: f32 = ITEM_HEIGHT - 1.0 - PINNED_FACE_INSET * 2.0;

/// `tabRadius` (`tokens.ts:9`).
pub fn tab_radius() -> f32 {
    radius(RadiusName::Chrome)
}

/// `pinnedFaceRadius` (`tokens.ts:22`).
pub fn face_radius() -> f32 {
    concentric(radius(RadiusName::Chrome), PINNED_FACE_INSET)
}

/// `SLIDE` (`tokens.ts:82`), or a step when Reduce Motion is on.
pub fn slide_or_step() -> Spring {
    if motion_allowed() {
        slide()
    } else {
        Spring::NONE
    }
}

/// The screen of `Route::TabStripPinned`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    screen::<S>()
}

/// The strip of the route, for any state type: the handlers keep their state in the fixture.
pub fn screen<S: 'static>() -> El {
    let theme = use_theme();
    let fixture = placeholder_dock::fixture();
    let images = SwitcherImages(theme.dark);
    // The dock and the strip tabs place themselves at their slots in the strip box.
    let strip = el()
        .key("tab-strip-pinned")
        .w_full()
        .h(TOP_STRIP_HEIGHT)
        .children(dock::pinned_dock::<S>(&theme, &images, &fixture))
        .children(placeholder_dock::strip_tabs::<S>(&theme, &images, &fixture));
    el().w_full()
        .h_full()
        .fill(theme.window_tint[0])
        .child(strip)
        .children(dock_cell::folder_menu::<S>(&fixture, fixture.menu.as_ref()))
}
