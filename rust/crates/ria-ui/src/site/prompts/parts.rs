// Ported from ardia apps/browser/src/components/site/PromptParts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts every page prompt shares: the icon tile, the detail well, the check row and the input guard.
//!
//! Changes from Ardia:
//! - The input guard keeps its two times per prompt slot in a thread-local map, because a Rune view keeps no
//!   refs: [`present`] is the layout effect that the view runs each frame, and [`admit`] is the guarded call.
//! - Window activation comes in through [`window_focus`], which the root of the app calls from
//!   `El::on_window_focus` (Rune gives that handler to the root only), as `sidebar::tab_switcher::window_focus`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use rune::{Color, El, col, el, row};

use crate::ui::controls::{Checkbox, ClickModifiers};
use crate::ui::motion::duration;
use crate::ui::primitives::{IconTile, Text, TileSize};
use crate::ui::theme::{RadiusName, TypeSize, line_height, radius, space, use_theme};

/// `useSiteTokens().well` (`site/tokens.ts:10`, `:22`).
fn well_fill(dark: bool) -> Color {
    if dark {
        Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.06,
        }
    } else {
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.04,
        }
    }
}

/// `PromptIcon` (`PromptParts.tsx:8-10`): a symbol on the `iconTile` fill, which is the kit's `promptFill`.
pub fn prompt_icon(icon: &str) -> El {
    IconTile::new(TileSize::M).symbol(icon).build()
}

/// `Well` (`PromptParts.tsx:12-19`): the tinted box under a prompt's text. A `list` well has no side padding,
/// so its rows reach the edges.
pub fn well(list: bool, gap: f32, children: Vec<El>) -> El {
    let theme = use_theme();
    let body = col()
        .w_full()
        .radius(radius(RadiusName::Tile))
        .py(if list { space::XS } else { space::M })
        .gap(gap)
        .fill(well_fill(theme.dark))
        .children(children);
    if list { body } else { body.px(space::ML) }
}

/// `CheckRow` (`PromptParts.tsx:24-35`): a check and its label; a press anywhere on the row flips it.
pub fn check_row<S: 'static>(value: bool, label: &str, on_change: impl Fn(bool) + 'static) -> El {
    let theme = use_theme();
    let on_change = std::rc::Rc::new(on_change);
    let flip = std::rc::Rc::clone(&on_change);
    row()
        .w_full()
        .gap(space::M)
        .items_start()
        .child(Checkbox::new(value).build(
            &theme,
            Some(move |_: &mut S, next: bool, _: ClickModifiers| on_change(next)),
        ))
        .child(
            el().grow(1.0).min_w(0.0).child(
                Text::new(label)
                    .size(TypeSize::Small)
                    .line_height(line_height(TypeSize::Body))
                    .build(),
            ),
        )
        .on_press(move |_: &mut S| flip(!value))
}

/// `PROMPT_INPUT_DELAY_MS` (`PromptParts.tsx:37`).
pub const PROMPT_INPUT_DELAY_MS: u64 = 500;
const DELAY: Duration = Duration::from_millis(PROMPT_INPUT_DELAY_MS);

/// The refs of one `usePromptInputGuard`: the shown prompt's key, when it counts as visible, and the last input.
struct Guard {
    key: String,
    visible_at: Instant,
    last_input: Option<Instant>,
}

thread_local! {
    static GUARDS: RefCell<HashMap<&'static str, Guard>> = RefCell::new(HashMap::new());
    /// `windowActivatedAt` (`state/site/promptGuard.ts`).
    static ACTIVATED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The layout effect of `usePromptInputGuard` (`PromptParts.tsx:42-45`): a new `key` in `slot` becomes visible
/// once the popover's open motion (`duration.base`) ends. The same key again changes nothing.
pub fn present(slot: &'static str, key: &str) {
    GUARDS.with(|g| {
        let mut g = g.borrow_mut();
        if g.get(slot).is_some_and(|guard| guard.key == key) {
            return;
        }
        let last_input = g.get(slot).and_then(|guard| guard.last_input);
        let visible_at = Instant::now() + Duration::from_secs_f32(duration::BASE / 1000.0);
        g.insert(
            slot,
            Guard {
                key: key.to_owned(),
                visible_at,
                last_input,
            },
        );
    });
}

/// `watchWindowActivation`: the window became active at this moment.
pub fn window_focus(focused: bool) {
    if focused {
        ACTIVATED_AT.with(|a| a.set(Some(Instant::now())));
    }
}

/// The guard's test (`PromptParts.tsx:49-53`): an input may act once the prompt and the window settled, and when
/// the input before it is at least the delay old.
pub fn settled(
    now: Instant,
    visible_at: Instant,
    activated_at: Option<Instant>,
    previous: Option<Instant>,
) -> bool {
    let settle_from = activated_at.map_or(visible_at, |a| a.max(visible_at));
    let rapid = previous.is_some_and(|p| now.saturating_duration_since(p) < DELAY);
    now >= settle_from + DELAY && !rapid
}

/// The guarded call: records the input in `slot` and tells whether its action may run. A slot that shows no
/// prompt admits nothing.
pub fn admit(slot: &'static str) -> bool {
    let now = Instant::now();
    let activated = ACTIVATED_AT.with(Cell::get);
    GUARDS.with(|g| {
        let mut g = g.borrow_mut();
        let Some(guard) = g.get_mut(slot) else {
            return false;
        };
        let previous = guard.last_input.replace(now);
        settled(now, guard.visible_at, activated, previous)
    })
}

/// A press handler that runs `action` only when the guard of `slot` admits it.
pub fn guarded<S: 'static>(
    slot: &'static str,
    action: impl Fn() + 'static,
) -> impl Fn(&mut S) + 'static {
    move |_: &mut S| {
        if admit(slot) {
            action();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_waits_for_presentation_activation_and_spacing() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        // Not before the prompt settled.
        assert!(!settled(ms(400), t0, None, None));
        assert!(settled(ms(500), t0, None, None));
        // A later window activation moves the settle time.
        assert!(!settled(ms(700), t0, Some(ms(300)), None));
        assert!(settled(ms(800), t0, Some(ms(300)), None));
        // A repeat within the delay is dropped, even after settling.
        assert!(!settled(ms(1000), t0, None, Some(ms(700))));
        assert!(settled(ms(1200), t0, None, Some(ms(700))));
    }
}
