// Ported from ardia apps/browser/src/components/sidebar/TabSwitcher.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab switcher overlay (`TabSwitcher`, `SwitcherRow`, `TabSwitcher.tsx:23-124`): a panel in the middle of the
//! window with one row of cards, and the keys of the switcher (`MenuKeyboard.h:109`, `:146-157`, `effects.ts:41-43`).
//!
//! Changes from Ardia:
//! - The width of the window is the laid-out width of the overlay (`Cx::layout_with`), not a prop.
//! - The keys come to the overlay, which takes focus: Right and Left (and Ctrl+Tab, Ctrl+Shift+Tab) step,
//!   Escape cancels, Ctrl+W or ⌘W closes the pointed tab, and the release of Control commits. The release reaches
//!   Rune only where the host turns on `App::modifier_keys`.
//! - A window that resigns active commits (`effects.ts:41`) through [`window_focus`]. The root of the app calls it
//!   from `El::on_window_focus`: Rune gives that handler to the root of the view only.
//! - A press outside the cards cancels, in place of the native `switcherMouseUp` of the switcher capture.
//! - The row places its first offset and follows a resize in `on_layout_tx` (`onContentSizeChange`).
//! - Rune draws its own overlay scroll bar, by the setting of the system; it has no switch per viewport.

use rune::{Cx, El, Key, KeyEvent, Modifier, SpringPair, Transition, Tx, el, row};

use super::card::{self, Card, ROW_HEIGHT};
use super::placeholder::{self, SHOW_AFTER_MS};
use super::scroll::SCROLL_KEY;
use crate::host::Host;
use crate::sidebar::kit::tokens::{sidebar_shadow, tab_switcher as t, tab_switcher_colors};
use crate::ui::floating::Panel;
use crate::ui::theme::use_theme;

const ROOT_KEY: &str = "tab-switcher";
/// The width the overlay assumes before its first layout.
const FIRST_WIDTH: f32 = 1200.0;

/// How many cards fit in a window `width` wide, at least one (`TabSwitcher.tsx:34`).
pub fn fits(width: f32) -> usize {
    (((width - t::WINDOW_MARGIN - 2.0 * t::PAD + t::GAP) / (t::CARD + t::GAP)).floor() as usize)
        .max(1)
}

/// The width of a viewport of `count` cards (`TabSwitcher.tsx:36`).
pub fn viewport_of(count: usize) -> f32 {
    count as f32 * t::CARD + count.saturating_sub(1) as f32 * t::GAP
}

/// `TabSwitcher`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let Some(switcher) = placeholder::current() else {
        return el();
    };
    let theme = use_theme();
    let colors = tab_switcher_colors(theme.dark);
    let width = cx.layout_with(ROOT_KEY, |r| r[2]).unwrap_or(FIRST_WIDTH);
    let count = fits(width).min(switcher.ids.len());
    let viewport = viewport_of(count);
    let overflows = count < switcher.ids.len();
    placeholder::with_model(|m| m.viewport = if overflows { viewport } else { 0.0 });
    let active = placeholder::with_source(|s| s.active_tab(&switcher.window_id));
    let cards = switcher.ids.iter().enumerate().filter_map(|(index, id)| {
        // A tab with no data draws no card (`TabSwitcher.tsx:142`).
        let tab = placeholder::with_source(|s| s.tab(id))?;
        Some(card::view::<S>(
            Card {
                current: active.as_deref() == Some(id.as_str()),
                focused: index == switcher.index,
                index,
                tab: &tab,
            },
            &theme,
            &colors,
        ))
    });
    let cards = row().gap(t::GAP).children(cards);
    let strip = if overflows {
        el().key(SCROLL_KEY)
            .size(viewport, ROW_HEIGHT)
            .scroll_x()
            .child(cards)
            .on_scroll_offset(|pos| placeholder::with_model(|m| m.offset = pos.offset[0]))
            .on_layout_tx(|_: &mut S, _, tx| placeholder::reveal(tx, false))
    } else {
        cards.size(viewport, ROW_HEIGHT)
    };
    let mut panel = Panel::new(t::PANEL_RADIUS)
        .fill(colors.fill)
        .shadow(sidebar_shadow::TAB_SWITCHER)
        .build()
        .key("tab-switcher-panel")
        .size(2.0 * t::PAD + viewport, 2.0 * t::PAD + ROW_HEIGHT)
        .padding(t::PAD)
        .label("Tab switcher")
        .child(strip)
        // The show is instant (`TabSwitcher.tsx:49`): opacity 0 to 1 with no tween.
        .transition(Transition::opacity().springs(SpringPair::NONE))
        // The panel owns the keyboard while the switcher is open (`setSwitcherCapture`, `switcher.ts`).
        .focusable(true)
        .autofocus()
        .no_focus_ring()
        .on_key(on_key::<S>)
        // Rune sends a lone modifier's release to `on_key_up` handlers, not to `on_key`.
        .on_key_up(|state: &mut S, ev: &KeyEvent, tx| {
            matches!(ev.key, Key::Modifier { .. }) && on_key(state, ev, tx)
        });
    if switcher.delayed() {
        panel = panel.enter_delay(SHOW_AFTER_MS as f32 / 1000.0);
    }
    // A modal: focus stays in the panel, and Escape or a press outside it cancels.
    el().key(ROOT_KEY)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .modal(true, |state: &mut S| placeholder::cancel(state))
        .child(panel)
}

/// The keys of an open switcher.
fn on_key<S: Host>(state: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Right => placeholder::move_switcher(1, tx),
        Key::Left => placeholder::move_switcher(-1, tx),
        Key::Tab if ev.mods.ctrl => placeholder::switcher_step(state, ev.mods.shift, tx),
        Key::Escape => placeholder::cancel(state),
        Key::Command('w') => placeholder::close_row(tx),
        Key::Text(t) if ev.mods.ctrl && t.eq_ignore_ascii_case("w") => placeholder::close_row(tx),
        Key::Modifier {
            modifier: Modifier::ControlLeft | Modifier::ControlRight,
            pressed: false,
        } if !ev.mods.ctrl => placeholder::commit(state, None, tx),
        _ => return false,
    }
    true
}

/// The `resignActive` effect (`effects.ts:41`): a window that resigns active commits the switcher. The root of
/// the app calls it from `El::on_window_focus`, which Rune gives to the root of the view only.
pub fn window_focus<S: Host>(state: &mut S, focused: bool, tx: &mut Tx) {
    if !focused {
        placeholder::commit(state, None, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_fits_the_cards_of_the_window_and_at_least_one() {
        // 1440 - 80 - 16 + 4 = 1348, over a stride of 172: 7 cards.
        assert_eq!(fits(1440.0), 7);
        assert_eq!(fits(300.0), 1);
        assert_eq!(viewport_of(7), 7.0 * 168.0 + 6.0 * 4.0);
        assert_eq!(ROW_HEIGHT, 105.0 + 30.0 + 8.0);
    }
}

/// The real Rune runtime, headless: the keys of the switcher over the placeholder tabs.
#[cfg(test)]
mod headless {
    use rune::{Env, Runtime, TextEdit};

    use super::super::placeholder::{
        Model, PlaceholderSwitcher, placeholder_switcher_tabs, set_switcher_source, with_model,
        with_source,
    };
    use super::*;
    use crate::host::{StripAction, StripTab, TabAction, Ui};
    use crate::route::Route;

    #[derive(Default)]
    struct State {
        ui: Ui,
        address: TextEdit,
    }

    impl Host for State {
        fn ui(&self) -> &Ui {
            &self.ui
        }
        fn ui_mut(&mut self) -> &mut Ui {
            &mut self.ui
        }
        fn address(&self) -> &TextEdit {
            &self.address
        }
        fn address_mut(&mut self) -> &mut TextEdit {
            &mut self.address
        }
        fn can_go_back(&self) -> bool {
            false
        }
        fn can_go_forward(&self) -> bool {
            false
        }
        fn tabs(&self) -> Vec<StripTab> {
            Vec::new()
        }
        fn strip(&mut self, _: StripAction) {}
        fn tab(&mut self, _: TabAction) {}
    }

    // As the shell: the overlay draws only while its route is on the overlay layer, and the root takes the
    // window focus for the switcher.
    fn root(state: &State, cx: &mut Cx<State>) -> El {
        let shown = state.ui.overlays.contains(&Route::TabSwitcher);
        el().w_full()
            .h_full()
            .on_window_focus(window_focus::<State>)
            .child(if shown { view(state, cx) } else { el() })
    }

    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Default::default(),
        });
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
    }

    /// The window becomes active, or resigns active.
    fn focus_change(rt: &mut Runtime<State>, focused: bool) {
        rt.window_focus(focused);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn open(size: (f32, f32)) -> Runtime<State> {
        set_switcher_source(Box::new(PlaceholderSwitcher::new(
            placeholder_switcher_tabs(),
        )));
        with_model(|m| *m = Model::default());
        let mut state = State::default();
        state.ui.open(Route::TabSwitcher);
        let mut rt = Runtime::new(state, root, size, Env::new(false, 1.0));
        // The release of Control commits; the host opts into modifier keys (`App::modifier_keys`).
        rt.set_modifier_keys(true);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        rt
    }

    /// Run two seconds of frames, so that a scroll glide of the row ends.
    fn settled(rt: &mut Runtime<State>) {
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
    }

    /// The element keyed `key` is in full view of the scroll viewport of the row.
    fn in_full_view(rt: &Runtime<State>, key: &str) -> bool {
        let Some(([x, _, w, _], _)) = rt.presented(key) else {
            return false;
        };
        let Some(([left, _, viewport, _], _)) = rt.presented(SCROLL_KEY) else {
            return false;
        };
        x >= left - 0.5 && x + w <= left + viewport + 0.5
    }

    fn selected() -> Option<String> {
        with_model(|m| m.switcher.as_ref().map(|s| s.ids[s.index].clone()))
    }

    fn active() -> Option<String> {
        with_source(|s| s.active_tab(placeholder::WINDOW))
    }

    #[test]
    fn arrows_step_with_a_wrap_and_escape_cancels_with_no_change() {
        let mut rt = open((1100.0, 480.0));
        assert_eq!(selected().as_deref(), Some("t2"));
        press(&mut rt, Key::Right);
        assert_eq!(selected().as_deref(), Some("t3"));
        for _ in 0..3 {
            press(&mut rt, Key::Left);
        }
        assert_eq!(selected().as_deref(), Some("t8"));
        press(&mut rt, Key::Escape);
        assert_eq!(selected(), None);
        assert!(rt.state.ui.overlays.is_empty());
        assert_eq!(active().as_deref(), Some("t1"));
    }

    #[test]
    fn close_keeps_the_switcher_open_and_the_release_of_control_commits() {
        let mut rt = open((1100.0, 480.0));
        press(&mut rt, Key::Command('w'));
        assert_eq!(with_model(|m| m.switcher.as_ref().unwrap().ids.len()), 7);
        assert_eq!(selected().as_deref(), Some("t3"));
        assert_eq!(rt.state.ui.overlays, vec![Route::TabSwitcher]);
        press(
            &mut rt,
            Key::Modifier {
                modifier: Modifier::ControlLeft,
                pressed: false,
            },
        );
        assert_eq!(selected(), None);
        assert!(rt.state.ui.overlays.is_empty());
        assert_eq!(active().as_deref(), Some("t3"));
    }

    #[test]
    fn a_window_that_resigns_active_commits_the_selected_tab() {
        let mut rt = open((1100.0, 480.0));
        focus_change(&mut rt, true);
        assert_eq!(selected().as_deref(), Some("t2"));
        focus_change(&mut rt, false);
        assert_eq!(selected(), None);
        assert!(rt.state.ui.overlays.is_empty());
        assert_eq!(active().as_deref(), Some("t2"));
    }

    #[test]
    fn the_row_scrolls_each_selected_card_into_full_view() {
        // 420 - 80 - 16 + 4 = 328 over a stride of 172: one card in the viewport, so the
        // 8 cards overflow.
        let mut rt = open((420.0, 480.0));
        assert!(in_full_view(&rt, "switcher-card-t2"));
        for id in ["t3", "t4", "t5", "t6", "t7", "t8", "t1"] {
            press(&mut rt, Key::Right);
            settled(&mut rt);
            assert!(in_full_view(&rt, &format!("switcher-card-{id}")), "{id}");
        }
    }

    #[test]
    fn a_row_that_overflows_again_scrolls_to_its_selected_card() {
        let mut rt = open((420.0, 480.0));
        for _ in 0..6 {
            press(&mut rt, Key::Right);
        }
        settled(&mut rt);
        assert!(in_full_view(&rt, "switcher-card-t8"));
        // 1600 - 80 - 16 + 4 = 1508 over 172: all the 8 cards fit, so the row has no scroll.
        rt.set_viewport((1600.0, 480.0), 1.0);
        settled(&mut rt);
        assert!(rt.presented(SCROLL_KEY).is_none());
        rt.set_viewport((420.0, 480.0), 1.0);
        settled(&mut rt);
        assert!(in_full_view(&rt, "switcher-card-t8"));
    }
}
