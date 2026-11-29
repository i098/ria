// Ria original, no Ardia source.
//! The placeholder store of the window controls (issue #323). Ardia reads these values from the window chrome
//! (`WINDOW_CHROME`, `windowButtonsChoosable`), the browser store (`useWindowMaximized`, the window's `fullScreen`
//! and `kind`), the layout (`windowControlsPlace`, `windowControlsLeading`, `windowControlsInset`,
//! `usePageFrameInset`), the toolbar (`usePaneChrome(...).mode` and `.fade`) and the site palette
//! (`useSitePalette`); a later `ria-state` window module replaces [`Placeholder`] behind [`WindowChromeStore`].
//!
//! The Mac draws no window buttons (`WINDOW_CHROME` of `platformChrome.ts:18`), so the placeholder takes the
//! browser layout of the other desktops (`BROWSER_BUTTON_LAYOUT`: menu, minimize, maximize, close) and the toolbar
//! place of `windowControlsPlace` (`layout.ts:144-145`). `RIA_WINDOW_CONTROLS` picks the launch case: a comma list
//! of `mac` (the Mac chrome: nothing draws), `maximized`, `collapsed` (the toolbar collapsed), `fullscreen`,
//! `leading` (the controls at the leading edge), `band` (no toolbar: the plain band host), `small` (a small
//! window), `site` (a site colour on the toolbar band), `render-error` (the view fails, so a debug build shows the
//! dev error screen; a release build has no boundary, as in Ardia) and `skew` (the native API skew screen).

use std::cell::RefCell;

use ria_state::shared::window_button_layout::BROWSER_BUTTON_LAYOUT;
use ria_state::shared::window_chrome::{
    WINDOW_BUTTONS_CHOOSABLE, WINDOW_CHROME, WINDOW_CONTROLS, WindowChrome, window_controls_width,
};
use ria_state::shared::window_layout::CARD_INSET;
use rune::Color;

use crate::ui::theme::TOOLBAR_ROWS;
use crate::ui::theme::tokens::from_srgb;

/// `WindowControlsHost` (`layout.ts:129`): the part of the window the controls sit over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsHost {
    Toolbar,
    Sidebar,
    Strip,
    Band,
}

/// `WindowControlsPlace` (`layout.ts:130`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsPlace {
    pub center_y: f32,
    pub size: f32,
    pub host: ControlsHost,
}

/// What the window controls read from the stores of the window.
pub trait WindowChromeStore {
    /// `WINDOW_CHROME`: the buttons the app draws at each edge.
    fn chrome(&self) -> WindowChrome;
    /// `windowButtonsChoosable`: the user can pick the style of the window buttons.
    fn choosable(&self) -> bool;
    /// `useWindowMaximized`.
    fn maximized(&self) -> bool;
    /// `windowControlsPlace` (`layout.ts:132`): `None` in full screen or where the chrome leaves no room.
    fn place(&self) -> Option<ControlsPlace>;
    /// `windowControlsLeading`: the controls sit at the leading edge.
    fn leading(&self) -> bool;
    /// `windowControlsInset`: the room between the edge and the controls.
    fn inset(&self) -> f32;
    /// `w.kind === "small"`.
    fn small(&self) -> bool;
    /// `usePageFrameInset`.
    fn frame_inset(&self) -> f32;
    /// `usePaneChrome(windowId).fade` of the active pane: 0 with the toolbar shown, 1 collapsed. `None` when no
    /// pane of the active tab is live.
    fn toolbar_fade(&self) -> Option<f32>;
    /// `usePaneChrome(windowId).mode === "collapsed"`.
    fn collapsed(&self) -> bool;
    /// The site colour of the active tab that tints the toolbar band (`useSitePalette`).
    fn site_color(&self) -> Option<Color>;

    /// `toggleWindowMaximized(windowId)`.
    fn toggle_maximized(&mut self);
}

/// The launch case of a [`Placeholder`] that does not draw the controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Controls,
    RenderError,
    Skew,
}

/// The placeholder provider of the window controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Placeholder {
    pub mac: bool,
    pub maximized: bool,
    pub collapsed: bool,
    pub full_screen: bool,
    pub leading: bool,
    pub band: bool,
    pub small: bool,
    pub site: bool,
    pub screen: Screen,
}

impl Placeholder {
    /// The store of a launch case (`RIA_WINDOW_CONTROLS`, see the module notes).
    pub fn of(case: &str) -> Placeholder {
        let has = |flag: &str| case.split(',').any(|f| f.trim() == flag);
        Placeholder {
            mac: has("mac"),
            maximized: has("maximized"),
            collapsed: has("collapsed"),
            full_screen: has("fullscreen"),
            leading: has("leading"),
            band: has("band"),
            small: has("small"),
            site: has("site"),
            screen: if has("render-error") {
                Screen::RenderError
            } else if has("skew") {
                Screen::Skew
            } else {
                Screen::Controls
            },
        }
    }
}

impl WindowChromeStore for Placeholder {
    fn chrome(&self) -> WindowChrome {
        if self.mac {
            return WINDOW_CHROME.clone();
        }
        // `NATIVE_BUTTONS_CHROME` (`platformChrome.linux.ts:9-17`) over the Windows caption of
        // `platformChrome.windows.ts:4`: 171 points wide, 32 high, for four buttons.
        let trailing = BROWSER_BUTTON_LAYOUT.trailing.clone();
        let spare = 171.0 - window_controls_width(Some(4.0));
        WindowChrome {
            leading_width: 0.0,
            trailing_width: spare + window_controls_width(Some(trailing.len() as f64)),
            title_bar_height: 32.0,
            leading_buttons: Vec::new(),
            trailing_buttons: trailing,
        }
    }
    fn choosable(&self) -> bool {
        WINDOW_BUTTONS_CHOOSABLE
    }
    fn maximized(&self) -> bool {
        self.maximized
    }
    fn place(&self) -> Option<ControlsPlace> {
        let chrome = self.chrome();
        if chrome.trailing_width == 0.0 || self.full_screen {
            return None;
        }
        if self.small {
            return Some(ControlsPlace {
                center_y: chrome.title_bar_height as f32 / 2.0,
                size: WINDOW_CONTROLS.small as f32,
                host: ControlsHost::Strip,
            });
        }
        if self.band {
            return Some(ControlsPlace {
                center_y: chrome.title_bar_height as f32 / 2.0,
                size: WINDOW_CONTROLS.band as f32,
                host: ControlsHost::Band,
            });
        }
        let row = TOOLBAR_ROWS[0];
        Some(ControlsPlace {
            center_y: self.frame_inset() + row.center,
            size: row.button,
            host: ControlsHost::Toolbar,
        })
    }
    fn leading(&self) -> bool {
        self.leading
    }
    fn inset(&self) -> f32 {
        WINDOW_CONTROLS.edge as f32
    }
    fn small(&self) -> bool {
        self.small
    }
    fn frame_inset(&self) -> f32 {
        CARD_INSET as f32
    }
    fn toolbar_fade(&self) -> Option<f32> {
        Some(if self.collapsed { 1.0 } else { 0.0 })
    }
    fn collapsed(&self) -> bool {
        self.collapsed
    }
    fn site_color(&self) -> Option<Color> {
        self.site.then(|| from_srgb([38.0, 84.0, 166.0], 1.0))
    }

    fn toggle_maximized(&mut self) {
        self.maximized = !self.maximized;
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> =
        RefCell::new(Placeholder::of(&std::env::var("RIA_WINDOW_CONTROLS").unwrap_or_default()));
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn WindowChromeStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn WindowChromeStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}

/// The screen of the launch case.
pub fn screen() -> Screen {
    STORE.with(|store| store.borrow().screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_case_sets_the_place() {
        let toolbar = Placeholder::of("")
            .place()
            .expect("the browser layout has room");
        assert_eq!(toolbar.host, ControlsHost::Toolbar);
        assert_eq!(toolbar.center_y, CARD_INSET as f32 + TOOLBAR_ROWS[0].center);
        assert_eq!(toolbar.size, TOOLBAR_ROWS[0].button);
        assert_eq!(
            Placeholder::of("mac").place(),
            None,
            "the Mac chrome leaves no trailing room"
        );
        assert_eq!(Placeholder::of("fullscreen").place(), None);
        assert_eq!(
            Placeholder::of("small").place().map(|p| p.host),
            Some(ControlsHost::Strip)
        );
        assert_eq!(
            Placeholder::of("band").place().map(|p| p.host),
            Some(ControlsHost::Band)
        );
        let mut store = Placeholder::of("maximized, collapsed");
        assert!(store.maximized && store.collapsed);
        store.toggle_maximized();
        assert!(!store.maximized());
        assert_eq!(Placeholder::of("skew").screen, Screen::Skew);
    }
}
