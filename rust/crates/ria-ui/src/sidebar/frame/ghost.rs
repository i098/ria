// Ported from ardia apps/browser/src/components/sidebar/DragGhost.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The drag ghost (`DragGhost.tsx`): the lifted picture of the dragged row or tile that follows the pointer over
//! the sidebar, with a count badge for more than one tab.
//!
//! Changes from Ardia:
//! - The frame draws the ghost of its provider. Its place is the ghost's `position` at the clock time; the
//!   morph of `useLookMorph` into a tile, a row or a split pane (A-137, A-138) needs the drop targets of the drag
//!   controller, which the frame does not mount yet, so the ghost keeps its own shape.
//! - Live folder, group and folder tile faces need the live, group and pins stores; the face of a row or a tile
//!   is its tab icon and title.

use std::rc::Rc;

use rune::{El, el, row};

use crate::sidebar::drag::model::{Ghost, Item, ItemSpec, Kind, Section, Value};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::FixtureImages;
use crate::sidebar::kit::tokens::{
    GHOST_OPACITY, GHOST_OVER_PROFILES, sidebar_shadow, sidebar_tokens, tab_row,
};
use crate::sidebar::rows::SELECTED;
use crate::sidebar::rows::placeholder::fixture_tabs;
use crate::sidebar::rows::surfaces::profile_surfaces;
use crate::ui::floating::Panel;
use crate::ui::primitives::{Badge, BadgeSize, BadgeTone, Text};
use crate::ui::theme::{RadiusName, Theme, layout, radius, space, tokens::hairline};

/// `COUNT_BADGE` (`DragGhost.tsx:121`): the badge sits over the top-right corner.
const BADGE_TOP: f32 = -6.0;
const BADGE_RIGHT: f32 = -4.0;

/// `sample_ghost`: a drag of two tabs, the selected row and the one after it, half way down the sidebar.
pub fn sample_ghost() -> Option<Ghost> {
    let tabs = fixture_tabs();
    let at = tabs.iter().position(|r| r.flags & SELECTED != 0)?;
    let ids: Vec<&str> = tabs[at..].iter().take(2).map(|r| r.id.as_str()).collect();
    let height = layout::row_height();
    let width = 190.0 - layout::SIDEBAR_INSET * 2.0;
    let spec = ItemSpec::new(Kind::Row, Section::List, &ids);
    Some(Ghost {
        item: Rc::new(Item::new(ids[0], spec, 0.0)),
        count: ids.len(),
        width,
        height,
        grab: (width / 2.0, height / 2.0),
        position: Rc::new((Value::new(layout::SIDEBAR_INSET + 12.0), Value::new(220.0))),
        landing: false,
    })
}

/// The opacity of the ghost (`DragGhost.tsx:77`): hidden while the tab drag is on the page, faded over the
/// profile icons.
pub fn ghost_opacity(on_page: bool, over_profiles: bool) -> f32 {
    if on_page {
        0.0
    } else if over_profiles {
        GHOST_OVER_PROFILES
    } else {
        1.0
    }
}

/// `DragGhost` (`DragGhost.tsx:22-118`): the ghost at clock time `now`.
pub fn ghost_view(
    theme: &Rc<Theme>,
    ghost: &Ghost,
    now: f64,
    over_profiles: bool,
    on_page: bool,
) -> Vec<El> {
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let surfaces = profile_surfaces(theme);
    let tile = matches!(ghost.item.kind(), Kind::Tile { .. });
    let corner = radius(if tile {
        RadiusName::Pinned
    } else {
        RadiusName::Chrome
    });
    let tab_id = ghost
        .item
        .spec
        .borrow()
        .tab_ids
        .first()
        .cloned()
        .unwrap_or_default();
    let tab = fixture_tabs().into_iter().find(|r| r.id == tab_id);
    let icon = tab.as_ref().map(|t| {
        tab_icon(
            theme,
            &FixtureImages,
            &TabIcon {
                tab_id: Some(t.id.clone()),
                url: t.data.url.clone(),
                favicon: t.data.favicon.clone(),
                icon: t.data.custom_icon.clone(),
                in_sidebar: true,
                ..TabIcon::default()
            },
        )
    });
    let mut face = row()
        .w_full()
        .h_full()
        .items_center()
        .radius(corner)
        .border(hairline::PANEL, tokens.drag_border)
        .fill(surfaces.ghost)
        .opacity(GHOST_OPACITY);
    if tile {
        face = face.justify_center().children(icon);
    } else {
        let title = tab
            .as_ref()
            .map_or_else(String::new, |t| t.data.title.clone());
        face = face
            .pl(tab_row::CONTENT_LEFT)
            .pr(tab_row::TRAILING)
            .gap(space::M)
            .children(icon)
            .child(
                el().grow(1.0)
                    .min_w(0.0)
                    .h(tab_row::title_height())
                    .child(Text::new(title).color(surfaces.ghost_text).lines(1).build()),
            );
    }
    let (x, y) = ghost.at(now);
    let mut out = el()
        .key("sidebar-drag-ghost")
        .absolute(x, y)
        .w(ghost.width)
        .h(ghost.height)
        .opacity(ghost_opacity(on_page, over_profiles))
        .inert()
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(
                Panel::new(corner)
                    .fill(surfaces.ghost)
                    .border(None)
                    .shadow(sidebar_shadow::DRAG_GHOST)
                    .build(),
            ),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .child(face),
        );
    if ghost.count > 1 {
        out = out.child(
            el().pin(None, Some(BADGE_TOP), Some(BADGE_RIGHT), None)
                .child(
                    Badge::new(ghost.count)
                        .tone(BadgeTone::Accent)
                        .size(BadgeSize::M)
                        .build(),
                ),
        );
    }
    vec![out]
}
