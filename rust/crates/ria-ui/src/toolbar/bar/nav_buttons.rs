// Ported from ardia apps/browser/src/components/toolbar/NavButtons.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The Back, Forward and Reload buttons of the toolbar.
//!
//! Changes from Ardia:
//! - The handoff of the history glyph (A-106, A-107) keys the glyph by the count of presses: the old glyph leaves
//!   through `direction × travel` and the new one comes in from the other side. Rune lands both at once under
//!   Reduce Motion, which is what Ardia's `reduceMotionChanged` listener does by hand.
//! - The reload glyph (A-104, A-105) crossfades the arrow and the stop glyph and breathes the stop glyph's opacity.
//!   Rune has no scale loop beside the opacity loop on one element, so the breathe scale is not built.
//! - Rune has no long press, so the history menu opens from the context menu only.

use std::rc::Rc;

use rune::{El, LoopSpec, PointerPress, Spring, SpringPair, Transition, Tx, el};

use super::handlers::{self, tooltip};
use super::state::Pane;
use super::tokens::{
    GLYPH, HISTORY_BUTTON_MOTION, HISTORY_GLYPH, RELOAD_BUTTON_MOTION, SYMBOL_BOX,
};
use crate::host::Host;
use crate::plugins::chrome::page_bar_buttons::icon_palette;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ButtonHit, ContextMenu, Lit};
use crate::ui::motion::curve;
use crate::ui::primitives::symbol;
use crate::ui::theme::{Theme, ToolbarPalette, WeightName};

/// `HistoryButton` (NavButtons.tsx:166-268): Back for a `direction` below 0, else Forward.
pub fn history_button<S: Host>(
    theme: &Rc<Theme>,
    palette: &ToolbarPalette,
    pane: &Pane,
    direction: i8,
    hit: ButtonHit,
) -> El {
    let back = direction < 0;
    let disabled = if back {
        !pane.can_go_back()
    } else {
        !pane.can_go_forward()
    };
    let ink = if disabled {
        palette.icon_disabled
    } else {
        palette.icon
    };
    let title = match (back, pane.back_closes_pane) {
        (false, _) => "Go Forward",
        (true, true) => "Close Tab and Go Back",
        (true, false) => "Go Back",
    };
    let command = if back { "back" } else { "forward" };
    let menu: ContextMenu<S> = {
        let tab = pane.tab.clone();
        Rc::new(move |_: &mut S, at: PointerPress, tx: &mut Tx| {
            handlers::show_history_menu::<S>(tx, at, &tab, direction)
        })
    };
    let press = {
        let tab = pane.tab.clone();
        move |s: &mut S, mods| handlers::history(s, &tab, direction, mods, false)
    };
    let button = IconButton::new(if back {
        "chevron.left"
    } else {
        "chevron.right"
    })
    .toolbar()
    .palette(icon_palette(palette))
    .hit(hit)
    .disabled(disabled)
    .tooltip(tooltip(title, command))
    .child(handoff_face(back, ink, pane.handoff[usize::from(!back)]))
    .build(theme, &Lit::new(true), press, Some(menu));
    if disabled {
        return button;
    }
    let tab = pane.tab.clone();
    button.on_middle_press(move |s: &mut S, tx: &mut Tx| {
        handlers::history(s, &tab, direction, tx.mods(), true)
    })
}

/// The chevron of a history button, keyed by `presses` so that each press hands it off.
fn handoff_face(back: bool, ink: rune::Color, presses: u32) -> El {
    let travel = HISTORY_BUTTON_MOTION.travel * if back { -1.0 } else { 1.0 };
    let spring = Spring::smooth(HISTORY_BUTTON_MOTION.duration / 1000.0, 0.0);
    let hand = Transition::asymmetric(
        Transition::offset(-travel, 0.0).combined(Transition::opacity()),
        Transition::offset(travel, 0.0).combined(Transition::opacity()),
    )
    .springs(SpringPair::new(spring, spring));
    let (size, weight) = HISTORY_GLYPH;
    el().size(SYMBOL_BOX, SYMBOL_BOX).child(
        el().key(format!("handoff-{presses}"))
            .absolute(0.0, 0.0)
            .size(SYMBOL_BOX, SYMBOL_BOX)
            .center()
            .inert()
            .transition(hand)
            .child(symbol(
                if back {
                    "chevron.left"
                } else {
                    "chevron.right"
                },
                size,
                weight,
                ink,
            )),
    )
}

/// `ReloadGlyph` (NavButtons.tsx:31-121): the clockwise arrow at rest, the breathing stop glyph while loading.
fn reload_glyph(loading: bool, ink: rune::Color) -> El {
    let m = &RELOAD_BUTTON_MOTION;
    let ms = if loading { m.state_in } else { m.state_out };
    let tween = || curve::ENTER.tween(ms);
    let layer = |name: &str, shown: bool| {
        el().absolute(0.0, 0.0)
            .size(SYMBOL_BOX, SYMBOL_BOX)
            .center()
            .inert()
            .opacity(if shown { 1.0 } else { 0.0 })
            .opacity_motion(tween())
            .scale(if shown { 1.0 } else { m.hidden_scale })
            .scale_motion(tween())
            .child(symbol(name, GLYPH, WeightName::Regular, ink))
    };
    // The arrow comes back turned by `returnRotation` and settles upright.
    let arrow = layer("arrow.clockwise", !loading)
        .rotate(if loading {
            -m.return_rotation.to_radians()
        } else {
            0.0
        })
        .rotate_motion(tween());
    let stop = layer("xmark", loading);
    let stop = if loading {
        let [low, high] = m.breathe_opacity;
        el().absolute(0.0, 0.0)
            .size(SYMBOL_BOX, SYMBOL_BOX)
            .key("reload-breathe")
            .looping(LoopSpec::opacity(
                f64::from(m.breathe_cycle) / 1000.0,
                0.0,
                low,
                high,
            ))
            .child(stop)
    } else {
        stop
    };
    el().size(SYMBOL_BOX, SYMBOL_BOX).child(arrow).child(stop)
}

/// `ReloadButton` (NavButtons.tsx:123-164): stops a load, or reloads; disabled without a url.
pub fn reload_button<S: Host>(
    theme: &Rc<Theme>,
    palette: &ToolbarPalette,
    pane: &Pane,
    hit: ButtonHit,
) -> El {
    let disabled = pane.url.is_empty();
    let ink = if disabled {
        palette.icon_disabled
    } else {
        palette.icon
    };
    let tip = if pane.is_loading {
        "Stop Loading This Page".to_owned()
    } else {
        tooltip("Refresh", "reload")
    };
    let menu: ContextMenu<S> = {
        let tab = pane.tab.clone();
        Rc::new(move |_: &mut S, at: PointerPress, tx: &mut Tx| {
            handlers::show_reload_menu::<S>(tx, at, &tab)
        })
    };
    let tab = pane.tab.clone();
    IconButton::new("arrow.clockwise")
        .toolbar()
        .palette(icon_palette(palette))
        .hit(hit)
        .disabled(disabled)
        .tooltip(tip)
        .child(reload_glyph(pane.is_loading, ink))
        .build(
            theme,
            &Lit::new(true),
            move |s: &mut S, mods| handlers::reload(s, &tab, mods),
            Some(menu),
        )
        .key(format!("toolbar-reload-{}", pane.tab))
}
