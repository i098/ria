// Ria original, no Ardia source.

//! The chips of the top tab strip (issue #318): the tokens of the chip ([`tokens`]), and [`view`], the screen
//! of `Route::TabStripChips`. The view draws the strip of the chip store ([`state`]): each chip ([`tab_chip`])
//! with the incoming gap before its slot ([`incoming`]), the new tab pair ([`new_tab_button`]), the window drop
//! glow ([`drop_glow`]) and the hover card of the chip under the pointer ([`hover_card`]).
//! The strip surface (scroller, fit, edge fade, drag engine) is issue #316, which draws these chips in its own
//! strip.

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
pub mod tokens;

use rune::{Cx, El, el, row};

use self::drop_glow::{DropGlowPlace, window_drop_glow};
use self::fade_in::fade_in_transition;
use self::hover_card::{card_left, strip_hover_card};
use self::incoming::incoming_gap;
use self::new_tab_button::new_tab_button;
use self::placeholder_chips::with_chips;
use self::state::ChipStore;
use self::tab_chip::{ChipFacts, chip_key, tab_chip};
use self::tokens::{GAP, TOP_STRIP_HEIGHT, tab_radius};
use crate::host::Host;
use crate::ui::theme::use_theme;

/// The left and right pad of the strip.
const STRIP_PAD: f32 = 8.0;
const STRIP_KEY: &str = "tab-strip-chips";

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
        .child(new_tab_button::<S>(
            &theme,
            new_tab_hover,
            self::new_tab_button::open_new_tab::<S>,
        ));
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
