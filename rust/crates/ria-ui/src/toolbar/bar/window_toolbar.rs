// Ported from ardia apps/browser/src/components/toolbar/WindowToolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `WindowToolbar`: the one toolbar of a window, drawn for the pane that the window publishes as its chrome.
//!
//! Changes from Ardia: the pane chrome is the tab and its [`ToolbarMode`], not two `Animated.Value`s; the row takes
//! the bar and fade values of [`rest_step`] as Rune motion targets, so a mode change glides over
//! `TOOLBAR_MOTION.hide` or `show`. `AutoHideToolbar` of issue #317 owns the peek and its hover zone.

use std::cell::RefCell;
use std::collections::BTreeMap;

use rune::{El, el};

use super::motion::{ToolbarMode, rest_step};
use super::row::with_store_row;
use super::state::{Pane, with_store};
use super::tokens::TOOLBAR_MOTION;
use super::toolbar::{Geometry, toolbar};
use crate::host::Host;
use crate::ui::motion::curve;

/// `PaneChrome` (WindowToolbar.tsx:9): the pane whose row the window draws, and its mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneChrome {
    pub tab: String,
    pub mode: ToolbarMode,
}

thread_local! {
    static CHROMES: RefCell<BTreeMap<String, PaneChrome>> = const { RefCell::new(BTreeMap::new()) };
}

/// `publishPaneChrome` (WindowToolbar.tsx:18-23): the chrome of `window`; an equal chrome changes nothing.
pub fn publish_pane_chrome(window: &str, chrome: PaneChrome) {
    CHROMES.with(|c| {
        let mut chromes = c.borrow_mut();
        if chromes.get(window) != Some(&chrome) {
            chromes.insert(window.to_owned(), chrome);
        }
    });
}

/// `usePaneChrome` (WindowToolbar.tsx:25).
pub fn pane_chrome(window: &str) -> Option<PaneChrome> {
    CHROMES.with(|c| c.borrow().get(window).cloned())
}

/// `chromes.delete(windowId)` when the window closes (WindowToolbar.tsx:30).
pub fn forget_pane_chrome(window: &str) {
    CHROMES.with(|c| c.borrow_mut().remove(window));
}

/// `WindowToolbar` (WindowToolbar.tsx:27-51): nothing until the window publishes a chrome; a shown row draws in
/// place, a collapsed one slides up by its height and fades.
pub fn window_toolbar<S: Host>(window: &str, geometry: &Geometry, width: Option<f32>) -> El {
    let Some(chrome) = pane_chrome(window) else {
        return el();
    };
    let Some(mut pane) = with_store(|s| s.panes().iter().find(|p| p.tab == chrome.tab).cloned())
    else {
        return el();
    };
    pane.focused = true;
    let row: El = toolbar::<S>(&pane, geometry, false, true, width);
    if chrome.mode == ToolbarMode::Shown {
        return row;
    }
    auto_hide(row, &pane, chrome.mode)
}

fn auto_hide(row: El, pane: &Pane, mode: ToolbarMode) -> El {
    let step = rest_step(mode);
    let (bar, fade) = (step.set.bar.unwrap_or(0.0), step.set.fade.unwrap_or(0.0));
    let ms = if bar > 0.0 {
        TOOLBAR_MOTION.hide
    } else {
        TOOLBAR_MOTION.show
    };
    let height = with_store_row(|r| r.height);
    el().key(format!("window-toolbar-{}", pane.tab))
        .w_full()
        .h(height)
        .offset(0.0, -bar * height)
        .offset_motion(curve::ENTER.tween(ms))
        .opacity(1.0 - fade)
        .opacity_motion(curve::ENTER.tween(ms))
        .child(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chrome_is_kept_per_window_until_it_is_forgotten() {
        let chrome = PaneChrome {
            tab: "rest".into(),
            mode: ToolbarMode::Collapsed,
        };
        publish_pane_chrome("w", chrome.clone());
        assert_eq!(pane_chrome("w"), Some(chrome));
        assert_eq!(pane_chrome("other"), None);
        forget_pane_chrome("w");
        assert_eq!(pane_chrome("w"), None);
    }
}
