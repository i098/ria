// Ported from ardia apps/browser/src/components/tabstrip/PinnedFace.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The face of a pinned tile in the strip (`PinnedFace`): the plate in the tile state, the icon or the letter,
//! the tab badges and the tile unread badge.
//!
//! Changes from Ardia:
//! - `DockSelection` is a native view that samples the favicon into a coloured ring. Here [`dock_selection`]
//!   draws the tile theme of the store: the template fill and stroke, or the emoji behind the icon. A tile with
//!   no theme draws the ring in the selected fill.

use ria_state::shared::tile_letter::tile_letter_of;
use ria_state::shared::unread::{Unread, unread_count};
use rune::{El, el, text};

use super::state::{PinnedStore, TileTheme};
use super::{
    FAVICON, ITEM_HEIGHT, PINNED_CELL, PINNED_FACE_INSET, PINNED_RING_STROKE, face_radius,
};
use crate::media::players::fixture::MediaTab;
use crate::media::players::tab_badges::tab_badges;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::IconImages;
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::sidebar::pinned::placeholder::{TileData, TopAppLook};
use crate::ui::floating::glass::{GlassFill, GlassState};
use crate::ui::motion::hover_swap;
use crate::ui::theme::{Theme, TypeSize, WeightName, text_style, weight, with_alpha};
use crate::unread::source::UnreadSource;
use crate::unread::unread_badge::tile_unread;

/// The state a face draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaceFlags {
    pub active: bool,
    pub hovered: bool,
    pub pressed: bool,
}

/// The glass state of an active glass tile (`PinnedFace.tsx:35`).
pub fn ring_glass_state(flags: FaceFlags, top_app: TopAppLook) -> GlassState {
    if flags.pressed {
        GlassState::Pressed
    } else if top_app != TopAppLook::Outline {
        GlassState::Active
    } else if flags.hovered {
        GlassState::Lit
    } else {
        GlassState::Rest
    }
}

/// The plate of the face: inset in a cell frame, the whole box in a face frame (`PinnedFace.tsx:28-30`).
fn plate(compact: bool) -> El {
    let inset = if compact { 0.0 } else { PINNED_FACE_INSET };
    el().pin(Some(inset), Some(inset), Some(inset), Some(inset))
}

/// `DockSelection` (`PinnedFace.tsx:36-49`): the tile theme in the face of an active glass tile, with its ring.
fn dock_selection(theme: &Theme, tile: Option<TileTheme>, top_app: TopAppLook) -> El {
    let stroke = if top_app == TopAppLook::Fill {
        0.0
    } else {
        PINNED_RING_STROKE
    };
    let r = face_radius();
    let ring = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(r)
        .inert();
    match tile {
        Some(TileTheme::Template { fill, stroke: line }) => {
            let ring = ring.border(stroke, line);
            if top_app == TopAppLook::Outline {
                ring
            } else {
                ring.fill(fill)
            }
        }
        Some(TileTheme::Emoji(emoji)) => ring
            .border(stroke, theme.pinned_selected_fill)
            .center()
            .child(text(emoji).font(text_style(TypeSize::Body)).opacity(0.35)),
        None => ring.border(stroke, theme.pinned_selected_fill),
    }
}

/// The unread badge reads the count of the tab (`useTabUnread`).
struct FaceUnread<'a> {
    store: &'a dyn PinnedStore,
    dark: bool,
}

impl UnreadSource for FaceUnread<'_> {
    fn unread(&self, tab_id: &str) -> Option<Unread> {
        match self.store.tab(tab_id)?.unread {
            0 => None,
            count => unread_count(count as f64, false),
        }
    }
    fn dark(&self) -> bool {
        self.dark
    }
}

/// The tab of a face as the badges read it.
fn media_tab(store: &dyn PinnedStore, id: &str, tab: &TileData, active: bool) -> MediaTab {
    MediaTab {
        id: id.to_owned(),
        title: tab.title.clone(),
        url: tab.url.clone(),
        profile_id: tab.profile_id.clone(),
        pinned: true,
        muted: tab.muted,
        shown: active,
        session: None,
        access: store.access(id),
        shared: false,
        peek: false,
        pip: tab.pip,
    }
}

/// `PinnedFace` (`PinnedFace.tsx:16-82`). `compact` is the `face` frame: the box of the face, not of the cell.
/// Nothing when the store has no such tab.
pub fn pinned_face(
    theme: &Theme,
    images: &dyn IconImages,
    store: &dyn PinnedStore,
    tab_id: &str,
    flags: FaceFlags,
    compact: bool,
) -> Option<El> {
    let tab = store.tab(tab_id)?;
    let glass = store.glass();
    let top_app = store.top_app();
    let FaceFlags {
        active,
        hovered,
        pressed,
    } = flags;
    let r = face_radius();
    let outline = top_app == TopAppLook::Outline;
    let back = if active && glass {
        plate(compact)
            .child(
                GlassFill::new(r)
                    .state(ring_glass_state(flags, top_app))
                    .build(theme),
            )
            .child(dock_selection(theme, store.tile_theme(tab_id), top_app))
    } else if glass && (hovered || pressed) {
        plate(compact).child(
            GlassFill::new(r)
                .state(if pressed {
                    GlassState::Pressed
                } else {
                    GlassState::Lit
                })
                .build(theme),
        )
    } else {
        let mut back = plate(compact).radius(r);
        if active && outline {
            back = back.border(PINNED_RING_STROKE, theme.pinned_selected_fill);
        }
        if active && !outline && !pressed {
            back = back.fill(theme.pinned_selected_fill);
        }
        back.child(
            hover_swap(None)
                .shown(pressed || (hovered && !(active && !outline)))
                .instant(active)
                .color(if pressed {
                    theme.tab_pressed
                } else {
                    theme.tab_hover
                })
                .radius(r)
                .build(),
        )
    };
    let content = if store.minimal() {
        let quiet = sidebar_tokens(theme.dark, theme.high_contrast_text);
        let mut style = text_style(TypeSize::Small);
        style.weight = weight(WeightName::Medium);
        text(tile_letter_of(&tab.url, &tab.title))
            .font(style)
            .color(with_alpha(
                theme.text_tab,
                if active {
                    quiet.quiet_active_text
                } else {
                    quiet.quiet_text
                },
            ))
    } else {
        let mut icon = TabIcon::from_facts(&tab, false);
        icon.tab_id = Some(tab_id.to_owned());
        tab_icon(theme, images, &icon)
    };
    let badges = tab_badges(&media_tab(store, tab_id, &tab, active), FAVICON, None);
    let unread = if store.badges() {
        tile_unread(
            &FaceUnread {
                store,
                dark: theme.dark,
            },
            tab_id,
        )
    } else {
        None
    };
    let inset = if compact {
        PINNED_FACE_INSET * 2.0
    } else {
        0.0
    };
    Some(
        el().w(PINNED_CELL - inset)
            .h(ITEM_HEIGHT - 1.0 - inset)
            .center()
            .label(tab.title.clone())
            .child(back.inert())
            .child(el().center().inert().child(content).children(badges))
            .children(unread),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_glass_ring_takes_the_look_of_the_top_app() {
        let rest = FaceFlags {
            active: true,
            ..Default::default()
        };
        let lit = FaceFlags {
            hovered: true,
            ..rest
        };
        let down = FaceFlags {
            pressed: true,
            ..rest
        };
        assert_eq!(ring_glass_state(rest, TopAppLook::Ring), GlassState::Active);
        assert_eq!(
            ring_glass_state(rest, TopAppLook::Outline),
            GlassState::Rest
        );
        assert_eq!(ring_glass_state(lit, TopAppLook::Outline), GlassState::Lit);
        assert_eq!(
            ring_glass_state(down, TopAppLook::Fill),
            GlassState::Pressed
        );
    }
}
