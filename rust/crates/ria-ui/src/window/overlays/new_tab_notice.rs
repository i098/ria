// Ported from ardia apps/browser/src/components/window/NewTabNotice.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The new tab notice (`NewTabNotice.tsx:9-50`; ANIMATIONS.md A-067): when a tab opens in the background of this
//! pane, a capsule at the top right says "New tab opened". Hover holds it open and a press goes to the new tab.
//!
//! Changes from Ardia:
//! - The presence is a Rune `Transition` (opacity, 6 pt drop, scale from 0.96) on springs of `duration.base`.
//! - The hover fill is the row's Rune hover colour and the arrow brightens through a hover group, so hover needs
//!   no view state; `on_hover_change` still tells the store to hold the notice.
//! - The pressed opacity of 0.7 is a press overlay of the status fill at 0.3 over the row: Rune has no press
//!   opacity, and the fill under the row is the status fill, so the row reads at 0.7 on its plate.

use rune::{Cursor, El, Spring, SpringPair, Transition, col, el, row};

use crate::ui::motion::motion::duration;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::{capsule, space, with_alpha};
use crate::ui::theme::use_theme;

use super::hud::{Shape, hud, window_colors};
use super::state::{with_store, with_store_mut};

/// `NEW_TAB_NOTICE` (`window/tokens.ts:77-82`).
pub mod geometry {
    pub const HEIGHT: f32 = 28.0;
    pub const RISE: f32 = 6.0;
    pub const PRESSED_OPACITY: f32 = 0.7;
    pub const HIDDEN_SCALE: f32 = 0.96;
}

use geometry::*;

const ICON: f32 = 14.0;

fn presence() -> Transition {
    let base = Spring::new(duration::BASE / 1000.0, 0.0);
    Transition::opacity()
        .combined(Transition::offset(0.0, -RISE))
        .combined(Transition::scale(HIDDEN_SCALE))
        .springs(SpringPair::new(base, base))
}

/// The layer of the notice over the page, with the notice `right` and `top` from its corner while a new tab of
/// this pane waits.
pub fn new_tab_notice<S: 'static>(window: &str, tab: &str, right: f32, top: f32) -> El {
    let layer = col()
        .absolute(0.0, 0.0)
        .w_full()
        .items_end()
        .pt(top)
        .pr(right);
    let Some(noticed) = with_store(|store| store.new_tab_notice(window, tab)) else {
        return layer;
    };
    let theme = use_theme();
    let roles = &theme.roles;
    let colors = window_colors(theme.dark);
    let glyph = |name: &str, size: f32, color| {
        el().size(ICON, ICON)
            .center()
            .child(symbol(name, size, WeightName::Semibold, color))
    };
    let line = row()
        .h(HEIGHT)
        .radius(capsule(HEIGHT))
        .items_center()
        .gap(space::S)
        .px(space::L)
        .hover(colors.notice_hover)
        .press(with_alpha(colors.status_fill, 1.0 - PRESSED_OPACITY))
        .hover_group()
        .child(glyph("plus.square.on.square", 12.0, roles.icon))
        .child(
            Text::new("New tab opened")
                .size(TypeSize::Small)
                .weight(WeightName::Semibold)
                .lines(1)
                .build(),
        )
        .child(glyph("arrow.right", 10.0, roles.text_secondary).group_color(roles.text_primary));
    let (hold_window, hold_tab) = (window.to_string(), noticed.clone());
    let (go_window, go_tab) = (window.to_string(), noticed);
    let notice = hud(Shape::Capsule, HEIGHT, [line])
        .key("new-tab-notice")
        .cursor(Cursor::Pointer)
        .role("button")
        .label("New tab opened. Go to the new tab.")
        .on_hover_change(move |_: &mut S, hovered, _| {
            with_store_mut(|store| store.hold_new_tab_notice(&hold_window, &hold_tab, hovered))
        })
        .on_press(move |_: &mut S| {
            with_store_mut(|store| store.go_to_noticed_tab(&go_window, &go_tab))
        })
        .transition(presence());
    layer.child(notice)
}
