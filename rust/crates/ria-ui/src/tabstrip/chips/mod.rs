// Ported from ardia apps/browser/src/components/tabstrip/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The chips of the top tab strip (issue #318): the tokens of the chip from `tokens.ts`, and [`view`], the screen
//! of `Route::TabStripChips`. The view draws the strip of the chip store ([`state`]): each chip ([`tab_chip`])
//! with the incoming gap before its slot ([`incoming`]), the new tab pair ([`new_tab_button`]), the window drop
//! glow ([`drop_glow`]) and the hover card of the chip under the pointer ([`hover_card`]).
//!
//! Changes from Ardia:
//! - Only the chip tokens are here; the strip surface (scroller, fit, edge fade, drag engine) is issue #316, which
//!   draws these chips in its own strip.

pub mod drop_glow;
pub mod fade_in;
pub mod hover;
pub mod hover_card;
pub mod incoming;
pub mod new_tab_button;
pub mod placeholder_chips;
pub mod selected_tab;
pub mod state;
pub mod tab_chip;

use rune::{Cx, El, Spring, el, row};

use self::drop_glow::{DropGlowPlace, window_drop_glow};
use self::fade_in::fade_in_transition;
use self::hover_card::{card_left, strip_hover_card};
use self::incoming::incoming_gap;
use self::new_tab_button::new_tab_button;
use self::state::{ChipStore, with_chips};
use self::tab_chip::{ChipFacts, chip_key, tab_chip};
use crate::host::Host;
use crate::ui::floating::timing_spring;
use crate::ui::motion::duration;
use crate::ui::motion::motion::SpringSpec;
use crate::ui::theme::{RadiusName, radius, use_theme};

pub const TOP_STRIP_HEIGHT: f32 = 42.0;
pub const MID: f32 = 21.0;
pub const ITEM_HEIGHT: f32 = 32.0;
pub const ITEM_TOP: f32 = MID - ITEM_HEIGHT / 2.0;
pub const TAB_TOP: f32 = 3.0;
pub const FLARE: f32 = 15.0;
pub const RIM_HEIGHT: f32 = 27.5;
pub const RIM_WIDTH: f32 = 0.5;
pub const TITLE_MIN_CHIP: f32 = 80.0;
pub const TITLE_FADE_MIN: f32 = 8.0;
pub const TITLE_FADE_MAX: f32 = 24.0;
pub const CLOSE_MIN_CHIP: f32 = 84.0;
pub const MAX_CHIP: f32 = 173.0;
pub const GAP: f32 = 4.0;
pub const CHIP_PAD_LEFT: f32 = 9.5;
pub const CHIP_PAD_RIGHT: f32 = 6.0;
pub const FAVICON: f32 = 16.0;
pub const AUDIO_BADGE: f32 = 12.0;
pub const CHIP_LABEL_GAP: f32 = 5.0;
pub const CHIP_HAIRLINE: f32 = 0.5;
pub const GROUP_TRAY_ALPHA: f32 = 0.18;
pub const DROP_RING_WIDTH: f32 = 1.5;
pub const NEW_TAB_ICON: f32 = 13.0;
pub const LIFT_SLOP: f32 = 12.0;
pub const STRIP_CARD_WIDTH: f32 = 264.0;
pub const STRIP_CARD_GAP: f32 = 4.0;
pub const STRIP_CARD_MARGIN: f32 = 8.0;
pub const DROP_GLOW_MS: f32 = duration::BASE;
pub const INCOMING_GAP_MS: f32 = duration::FAST;
pub const FADE_IN_MS: f32 = duration::FAST;
/// `stripToggle.ts:6`.
pub const TOGGLE_MS: f32 = 180.0;
const REORDER_OMEGA: f32 = 90.0;
/// The left and right pad of the strip.
const STRIP_PAD: f32 = 8.0;
const STRIP_KEY: &str = "tab-strip-chips";

/// `tabRadius`.
pub fn tab_radius() -> f32 {
    radius(RadiusName::Chrome)
}

/// `SLIDE` (`tokens.ts:33`): the critically damped reorder spring, A-036.
pub fn reorder_spring() -> Spring {
    SpringSpec {
        response: std::f32::consts::TAU / REORDER_OMEGA,
        damping: 1.0,
    }
    .rune()
}

/// The ease of the site band of a chip (`useEasedColor`, 150 ms), A-051.
pub fn band_spring() -> Spring {
    timing_spring(duration::BASE)
}

/// The strip of the chip store: the chips, the new tab pair, the drop glow and the hover card.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let (chips, incoming, drop_over, new_tab_hover, card) = with_chips(|c| {
        let store = &*c;
        let chips: Vec<ChipFacts> = store
            .ids()
            .iter()
            .filter_map(|id| ChipFacts::read(store, &store.ui, id, store.floating))
            .collect();
        let card = store
            .ui
            .card
            .clone()
            .filter(|_| store.ui.on_stage && store.ui.drag.is_none())
            .and_then(|id| store.tab(&id));
        (
            chips,
            store.ui.incoming,
            store.ui.drop_over,
            store.ui.new_tab_hover,
            card,
        )
    });
    let slots = chips.len();
    let mut strip = row()
        .key(STRIP_KEY)
        .w_full()
        .h(TOP_STRIP_HEIGHT)
        .px(STRIP_PAD)
        .gap(GAP)
        .fill(theme.window_tint[0]);
    for (i, facts) in chips.iter().enumerate() {
        strip = strip
            .child(slot_gap(i, incoming))
            .child(tab_chip::<S>(&theme, facts).transition(fade_in_transition()));
    }
    strip = strip
        .child(slot_gap(slots, incoming))
        .child(new_tab_button::<S>(&theme, new_tab_hover));
    let mut stack = el()
        .key("tab-strip-chips-stack")
        .w_full()
        .child(strip)
        .child(window_drop_glow(
            &theme,
            DropGlowPlace {
                pins: [Some(0.0), Some(0.0), Some(0.0), Some(0.0)],
                radius: tab_radius(),
            },
            drop_over,
        ));
    if let Some(tab) = card {
        let [sx, _, sw, _] = cx.layout(STRIP_KEY).unwrap_or_default();
        let [cx_, _, cw, _] = cx.layout(&chip_key(&tab.id)).unwrap_or_default();
        stack = stack.child(strip_hover_card(
            &tab,
            card_left(cx_ - sx, cw, sw),
            TOP_STRIP_HEIGHT,
        ));
    }
    el().key("tab-strip-chips-screen")
        .w_full()
        .h_full()
        .child(stack)
}

/// The incoming gap at slot `i`, open while another window's tab aims there.
fn slot_gap(i: usize, incoming: Option<(usize, f32)>) -> El {
    let width = incoming.filter(|(at, _)| *at == i).map(|(_, w)| w);
    incoming_gap(width.is_some(), width.unwrap_or(0.0)).key(format!("tab-strip-incoming-{i}"))
}
