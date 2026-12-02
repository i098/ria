// Ported from ardia apps/browser/src/components/sidebar/TabPressArea.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The press area of a tab row (`TabPressArea.tsx`): a press goes through the state of the held press, the
//! middle button closes the tab, and the right button dismisses the hover card and opens the menu of the tab.
//!
//! Changes from Ardia:
//! - The five store calls are callbacks in [`TabPressActions`]. A later port of `state/sidebar/heldTabPress.ts`,
//!   `clearTabs.ts`, `menus.ts` and `hover.ts` gives each one.
//! - Ardia's `Pressable` reports press in, press and press out as three events. Rune reports one press, so the
//!   element runs the three steps in Ardia's order when the press ends. The hold of a press starts there: a
//!   press that the pointer holds down does not start a hold before it ends.
//! - The point of a press is the last point that the pointer moved to over the row, which the element records.
//! - `nativeID` and `hitSlop` have no equivalent in Rune, and are not here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ria_state::sidebar::TabPress;
use rune::{El, PointerPress, el};

/// `titleTooltip` (`TabPressArea.tsx:78-81`): the title of the tab, and under it the host of its page.
pub fn title_tooltip(title: &str, host: &str) -> String {
    if host.is_empty() {
        title.to_owned()
    } else {
        format!("{title}\n{host}")
    }
}

type OnTab<S> = Rc<dyn Fn(&mut S, &str)>;
type OnWindowTab<S> = Rc<dyn Fn(&mut S, &str, &str, PointerPress)>;
type HoldFn<S> = dyn Fn(&mut S, &str, &str, PointerPress, Option<TabPress>) -> Option<TabPress>;
type ClickFn<S> = dyn Fn(&mut S, &str, &str, PointerPress, Option<TabPress>);
type PressOutFn<S> = dyn Fn(&mut S, Option<TabPress>, PointerPress);
/// The handler of a change of the press of a row: whether the row is pressed.
pub type OnPressChange<S> = dyn Fn(&mut S, bool);

/// What a press on a tab does (`TabPressArea.tsx:48-66`).
pub struct TabPressActions<S: 'static> {
    /// `middleClickTab(tab.id)`: closes the tab.
    pub middle_click: OnTab<S>,
    /// `dismissHover()` and then `openTabMenu(windowId, tab)` at the press.
    pub context_menu: OnWindowTab<S>,
    /// `holdTabPress(windowId, tab.id, e, press.current)`: starts the hold of a press.
    pub hold: Rc<HoldFn<S>>,
    /// `clickHeldTabPress(windowId, tab.id, e, press.current)`: activates the tab of the held press.
    pub click: Rc<ClickFn<S>>,
    /// `pressOutTabPress(press.current, e)`: ends the hold. A press that moved does not activate its tab.
    pub press_out: Rc<PressOutFn<S>>,
}

/// The held press of one tab row (`press`, `TabPressArea.tsx:27`), and the last point of the pointer over it.
#[derive(Clone)]
pub struct HeldPress {
    current: Rc<RefCell<Option<TabPress>>>,
    pointer: Rc<Cell<PointerPress>>,
}

impl Default for HeldPress {
    fn default() -> HeldPress {
        HeldPress {
            current: Rc::default(),
            pointer: Rc::new(Cell::new(PointerPress { x: 0.0, y: 0.0 })),
        }
    }
}

/// A press area of a tab row (`tabPressView`, `TabPressArea.tsx:33-46`).
#[derive(Clone, Debug, PartialEq)]
pub struct TabPressArea {
    pub window_id: String,
    pub tab_id: String,
    /// A tooltip that replaces the plain title tooltip.
    pub tooltip: Option<String>,
    /// The hover menu is off, so the row shows the title and the host of the tab.
    pub plain_tooltip: bool,
    pub title: String,
    pub host: String,
}

impl TabPressArea {
    /// `tooltip ?? (plainTooltip ? titleTooltip(tab) : undefined)` (`TabPressArea.tsx:70`).
    pub fn tooltip(&self) -> Option<String> {
        match &self.tooltip {
            Some(tooltip) => Some(tooltip.clone()),
            None if self.plain_tooltip => Some(title_tooltip(&self.title, &self.host)),
            None => None,
        }
    }
}

/// `onPressIn` (`TabPressArea.tsx:57-60`): the row is pressed, and the hold of the press starts.
pub fn press_in<S: 'static>(
    state: &mut S,
    actions: &TabPressActions<S>,
    held: &HeldPress,
    window_id: &str,
    tab_id: &str,
    on_press_change: Option<&OnPressChange<S>>,
) {
    if let Some(change) = on_press_change {
        change(state, true);
    }
    let press = held.current.borrow_mut().take();
    let at = held.pointer.get();
    *held.current.borrow_mut() = (actions.hold)(state, window_id, tab_id, at, press);
}

/// `onPress` (`TabPressArea.tsx:61`): the press activates the tab of its hold.
pub fn press<S: 'static>(
    state: &mut S,
    actions: &TabPressActions<S>,
    held: &HeldPress,
    window_id: &str,
    tab_id: &str,
) {
    let at = held.pointer.get();
    (actions.click)(state, window_id, tab_id, at, held.current.borrow().clone());
}

/// `onPressOut` (`TabPressArea.tsx:62-65`): the row is not pressed, and the hold ends.
pub fn press_out<S: 'static>(
    state: &mut S,
    actions: &TabPressActions<S>,
    held: &HeldPress,
    on_press_change: Option<&OnPressChange<S>>,
) {
    if let Some(change) = on_press_change {
        change(state, false);
    }
    let press = held.current.borrow_mut().take();
    (actions.press_out)(state, press, held.pointer.get());
}

/// The press area of a tab row (`tabPressView`, `TabPressArea.tsx:47-75`). The middle button closes the tab.
/// The right button dismisses the hover card and opens the menu of the tab. A press runs [`press_in`],
/// [`press`] and [`press_out`]. The tooltip is the one of the area.
pub fn tab_press_area<S: 'static>(
    area: &TabPressArea,
    held: &HeldPress,
    actions: Rc<TabPressActions<S>>,
    on_press_change: Option<Rc<OnPressChange<S>>>,
    child: El,
) -> El {
    let (window_id, tab_id) = (area.window_id.clone(), area.tab_id.clone());
    let mut el = el().transition(rune::Transition::none()).child(child);
    if let Some(tooltip) = area.tooltip() {
        el = el.help(tooltip);
    }
    el.on_pointer_move({
        let held = held.clone();
        move |_: &mut S, at| held.pointer.set(at)
    })
    .on_middle_press({
        let (actions, tab_id) = (actions.clone(), tab_id.clone());
        move |state: &mut S, _: &mut rune::Tx| (actions.middle_click)(state, &tab_id)
    })
    .on_secondary_press({
        let (actions, window_id, tab_id) = (actions.clone(), window_id.clone(), tab_id.clone());
        move |state: &mut S, at: PointerPress, _: &mut rune::Tx| {
            (actions.context_menu)(state, &window_id, &tab_id, at)
        }
    })
    .on_press_tx({
        let held = held.clone();
        move |state: &mut S, _: &mut rune::Tx| {
            let change = on_press_change.as_deref();
            press_in(state, &actions, &held, &window_id, &tab_id, change);
            press(state, &actions, &held, &window_id, &tab_id);
            press_out(state, &actions, &held, change);
        }
    })
}
