// Ported from ardia apps/browser/src/components/tabstrip/StripGroup.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The groups and split chips of the top tab strip (issue #320), and [`view`], the screen of
//! `Route::TabStripGroups`: the strip of the placeholder group store ([`placeholder_group`]), each group
//! ([`group`]) with its members ([`member`]) and split chips ([`split_chip`]), and the geometry of the toggle
//! ([`toggle`]).
//!
//! Changes from Ardia: Ardia draws the groups inside the strip page (`StripPage.tsx`). Until the strip surface of
//! issue #316 reads the group store, this view draws the groups alone in a strip row, with the context menu over
//! it; the colour that the group menu picks is read back into the placeholder store each frame.

pub mod group;
pub mod member;
pub mod placeholder_group;
pub mod split_chip;
pub mod state;
pub mod toggle;

use rune::{Cx, El, el, row};

use self::group::strip_group;
use self::placeholder_group::with_groups;
use self::state::GroupStore;
use crate::host::Host;
use crate::menus::popup::popup;
use crate::tabstrip::surface::tokens::TOP_STRIP_HEIGHT;
use crate::ui::theme::use_theme;

/// The key of the route's root.
const ROOT: &str = "tab-strip-groups";
/// The leading pad of the strip.
const STRIP_PAD: f32 = 8.0;

/// Take the colour and the name that the group menu set (`crate::menus`) into the placeholder store.
fn take_menu_choices() {
    let chosen: Vec<_> = crate::menus::source::read(|m| {
        m.groups
            .iter()
            .map(|g| (g.id.clone(), g.name.clone(), g.color))
            .collect()
    });
    with_groups(|s| {
        for (group, _) in &mut s.groups {
            if let Some((_, name, color)) = chosen.iter().find(|(id, _, _)| *id == group.id) {
                group.name.clone_from(name);
                group.color = *color;
            }
        }
    });
}

/// The screen of `Route::TabStripGroups`: the groups of the placeholder store in one strip row.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    take_menu_choices();
    let store = with_groups(|g| g.clone());
    let cx = &*cx;
    let strip = row()
        .h(TOP_STRIP_HEIGHT)
        .pl(STRIP_PAD)
        .items_center()
        .fill(theme.window_tint[0])
        .children(
            store
                .groups()
                .iter()
                .map(|g| strip_group::<S>(&store, &store.ui, g, cx)),
        );
    let [w, h] = cx.layout_size(ROOT).unwrap_or([1200.0, 800.0]);
    let mut root = el().key(ROOT).w_full().h_full().child(strip);
    if let Some(menu) = popup::<S>([0.0, 0.0, w, h]) {
        root = root.child(menu);
    }
    root
}
