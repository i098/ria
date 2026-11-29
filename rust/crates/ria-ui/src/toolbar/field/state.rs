// Ported from ardia apps/browser/src/state/windows/toolbarAutoHide.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The auto-hide state of each tab (`toolbarMode`, `setToolbarPeek`, `revealToolbar`) and the placeholder store of
//! the auto-hide bar, the developer bar and the field load fill.
//!
//! Changes from Ardia: the tabs, pages and settings stores are not ported yet, so [`FieldBarStore`] is the one
//! source of these bars and a later `ria-state` tabs and settings module replaces [`Placeholder`]. The page facts
//! (`has_page`, `site_colour`, `developer_mode`) come from the toolbar store of issue #319, and
//! `hides_toolbar_while_scrolling` from the settings placeholder that Settings > Tabs writes, so each fact has one
//! copy. The peek timers of Ardia (`peekTimer`, a `useRef`) are the
//! delays of the peek animation in `auto_hide.rs`: Rune cancels a delayed animation that a newer one retargets, as
//! `clearTimeout` does. The store keeps the developer bar presses, which Ardia counts in `noteDeveloperBarPress`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use ria_state::splits::splits::split_view_available;
use rune::Color;

use crate::commands::catalog::Cmd;
use crate::settings::tabs::placeholder::{TabsSettingsSource, placeholder_tabs_settings};
use crate::toolbar::bar::motion::{PageCover, ToolbarMode, page_cover};
use crate::toolbar::bar::row::with_store_row;
use crate::toolbar::bar::state::with_store as with_toolbar;

/// `STRIP_HEIGHT` (toolbarAutoHide.ts:5): the strip that a collapsed bar keeps at the top of the page.
pub const AUTO_HIDE_STRIP: f32 = 20.0;

/// `ToolbarModeInput` (toolbarAutoHide.ts:49-55).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeInput {
    pub enabled: bool,
    pub has_page: bool,
    pub scrolled_down: bool,
    pub peek: bool,
    pub needs_bar: bool,
}

/// `toolbarMode` (toolbarAutoHide.ts:57-60).
pub fn toolbar_mode(i: ModeInput) -> ToolbarMode {
    if !i.enabled || !i.has_page || !i.scrolled_down || i.needs_bar {
        return ToolbarMode::Shown;
    }
    if i.peek {
        ToolbarMode::Peeking
    } else {
        ToolbarMode::Collapsed
    }
}

/// `addressFieldShownIn` (toolbarAutoHide.ts:62).
pub fn address_field_shown_in(mode: ToolbarMode) -> bool {
    mode != ToolbarMode::Collapsed
}

/// A developer bar press (`DeveloperBarAction`, `state/telemetry/developerModeCounts.ts`), or a developer tools
/// panel that a press opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeveloperPress {
    SiteControls,
    Address,
    CopyLink,
    Console,
    Network,
    Inspect,
    Extensions,
    Split,
}

/// The auto-hide flags and the load of one tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldTab {
    /// `scrolledDown[tabId]`: the page scrolled down since the bar last showed.
    pub scrolled_down: bool,
    /// `peek[tabId]`: the pointer peeks the collapsed bar.
    pub peek: bool,
    /// `useToolbarHeld`: a popover or a drag holds the bar out.
    pub needs_bar: bool,
    /// The identity of the page document; a new document drops the tall page (`tallPage`).
    pub document: String,
    /// `pageProgressOf(tabId)`, 0 to 1.
    pub load_progress: f32,
    /// `watchLastingLoad`: the load lasts long enough to show the fill.
    pub load_lasting: bool,
    /// `usePageEngine(tabId) === "webkit"`: WebKit has no developer tools panels.
    pub webkit: bool,
}

/// What the auto-hide bar, the developer bar and the load fill read, and the writes they make.
pub trait FieldBarStore {
    /// The `hideToolbarWhileScrolling` setting.
    fn hides_toolbar_while_scrolling(&self) -> bool;
    fn scrolled_down(&self, tab: &str) -> bool;
    fn peek(&self, tab: &str) -> bool;
    fn needs_bar(&self, tab: &str) -> bool;
    /// The tab has a url (`!!s.tabs[tabId]?.url`).
    fn has_page(&self, tab: &str) -> bool;
    fn document(&self, tab: &str) -> String;
    /// `pageCover` of the row and the room below it (`extra`, the bookmarks bar) over [`AUTO_HIDE_STRIP`].
    fn page_cover(&self, extra: f32) -> PageCover;
    /// Developer mode is on for the site of the tab (`useDeveloperMode`).
    fn developer_mode(&self, tab: &str) -> bool;
    fn load_progress(&self, tab: &str) -> f32;
    fn load_lasting(&self, tab: &str) -> bool;
    fn webkit(&self, tab: &str) -> bool;
    /// The `theme-color` of the page.
    fn site_colour(&self, tab: &str) -> Option<Color>;
    /// The key of Copy URL (`useShortcutHint("copyUrl")`).
    fn copy_hint(&self) -> Option<&'static str>;
    /// `splitViewAvailable`.
    fn split_available(&self) -> bool;
    /// `setScrolledDown`: the page reports its scroll direction.
    fn set_scrolled_down(&mut self, tab: &str, down: bool);
    /// `setToolbarPeek` (toolbarAutoHide.ts:31-38).
    fn set_peek(&mut self, tab: &str, on: bool);
    /// `revealToolbar` (toolbarAutoHide.ts:40-47): the bar shows until the page scrolls down again.
    fn reveal(&mut self, tab: &str);
    /// `noteDeveloperBarPress`.
    fn note_press(&mut self, press: DeveloperPress);
}

/// The placeholder store: a tab in each auto-hide state that the proof of issue #322 shows, and a loading tab.
#[derive(Clone, Debug, Default)]
pub struct Placeholder {
    pub tabs: BTreeMap<String, FieldTab>,
    /// The presses of [`FieldBarStore::note_press`], oldest first.
    pub presses: Vec<DeveloperPress>,
}

impl Placeholder {
    /// The seed: `rest` follows the setting, `band` is scrolled down, `hover` peeks and `loading` loads at 40 percent.
    pub fn seeded() -> Placeholder {
        let tab = |document: &str| FieldTab {
            document: document.to_owned(),
            ..FieldTab::default()
        };
        let mut band = tab("band-1");
        band.scrolled_down = true;
        let mut hover = tab("hover-1");
        (hover.scrolled_down, hover.peek) = (true, true);
        let mut fill = tab("fill-1");
        (fill.load_lasting, fill.load_progress) = (true, 0.4);
        Placeholder {
            tabs: BTreeMap::from([
                ("rest".to_owned(), tab("rest-1")),
                ("band".to_owned(), band),
                ("hover".to_owned(), hover),
                ("loading".to_owned(), fill),
            ]),
            ..Placeholder::default()
        }
    }

    fn tab(&self, tab: &str) -> FieldTab {
        self.tabs.get(tab).cloned().unwrap_or_default()
    }

    fn tab_mut(&mut self, tab: &str) -> &mut FieldTab {
        self.tabs.entry(tab.to_owned()).or_default()
    }
}

/// A fact of the pane `tab` of the toolbar store.
fn pane_fact<R: Default>(tab: &str, f: impl FnOnce(&crate::toolbar::bar::state::Pane) -> R) -> R {
    with_toolbar(|s| s.panes().iter().find(|p| p.tab == tab).map(f)).unwrap_or_default()
}

impl FieldBarStore for Placeholder {
    fn hides_toolbar_while_scrolling(&self) -> bool {
        placeholder_tabs_settings()
            .settings()
            .hide_toolbar_while_scrolling
    }
    fn scrolled_down(&self, tab: &str) -> bool {
        self.tab(tab).scrolled_down
    }
    fn peek(&self, tab: &str) -> bool {
        self.tab(tab).peek
    }
    fn needs_bar(&self, tab: &str) -> bool {
        self.tab(tab).needs_bar
    }
    fn has_page(&self, tab: &str) -> bool {
        pane_fact(tab, |p| !p.url.is_empty())
    }
    fn document(&self, tab: &str) -> String {
        self.tab(tab).document
    }
    fn page_cover(&self, extra: f32) -> PageCover {
        page_cover(with_store_row(|r| r.height), extra, AUTO_HIDE_STRIP)
    }
    fn developer_mode(&self, tab: &str) -> bool {
        pane_fact(tab, |p| p.developer_mode)
    }
    fn load_progress(&self, tab: &str) -> f32 {
        self.tab(tab).load_progress
    }
    fn load_lasting(&self, tab: &str) -> bool {
        self.tab(tab).load_lasting
    }
    fn webkit(&self, tab: &str) -> bool {
        self.tab(tab).webkit
    }
    fn site_colour(&self, tab: &str) -> Option<Color> {
        pane_fact(tab, |p| p.site_colour)
    }
    fn copy_hint(&self) -> Option<&'static str> {
        Cmd::CopyUrl.spec().keys.first().copied()
    }
    fn split_available(&self) -> bool {
        split_view_available()
    }
    fn set_scrolled_down(&mut self, tab: &str, down: bool) {
        let t = self.tab_mut(tab);
        t.scrolled_down = down;
        if !down {
            t.peek = false;
        }
    }
    fn set_peek(&mut self, tab: &str, on: bool) {
        self.tab_mut(tab).peek = on;
    }
    fn reveal(&mut self, tab: &str) {
        let t = self.tab_mut(tab);
        (t.scrolled_down, t.peek) = (false, false);
    }
    fn note_press(&mut self, press: DeveloperPress) {
        self.presses.push(press);
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> = RefCell::new(Placeholder::seeded());
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn FieldBarStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn FieldBarStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}

/// The mode of the bar of `tab` (`useToolbarMode`, AutoHideToolbar.tsx:27-34) when auto-hide is `enabled`.
pub fn mode_of(tab: &str, enabled: bool) -> ToolbarMode {
    with_store(|s| {
        toolbar_mode(ModeInput {
            enabled,
            has_page: s.has_page(tab),
            scrolled_down: s.scrolled_down(tab),
            peek: s.peek(tab),
            needs_bar: s.needs_bar(tab),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(scrolled_down: bool, peek: bool) -> ModeInput {
        ModeInput {
            enabled: true,
            has_page: true,
            scrolled_down,
            peek,
            needs_bar: false,
        }
    }

    #[test]
    fn the_mode_follows_the_scroll_and_the_peek() {
        assert_eq!(toolbar_mode(input(false, true)), ToolbarMode::Shown);
        assert_eq!(toolbar_mode(input(true, false)), ToolbarMode::Collapsed);
        assert_eq!(toolbar_mode(input(true, true)), ToolbarMode::Peeking);
        let held = ModeInput {
            needs_bar: true,
            ..input(true, false)
        };
        assert_eq!(toolbar_mode(held), ToolbarMode::Shown);
        let off = ModeInput {
            enabled: false,
            ..input(true, false)
        };
        assert_eq!(toolbar_mode(off), ToolbarMode::Shown);
        let blank = ModeInput {
            has_page: false,
            ..input(true, false)
        };
        assert_eq!(toolbar_mode(blank), ToolbarMode::Shown);
        assert!(!address_field_shown_in(ToolbarMode::Collapsed));
        assert!(address_field_shown_in(ToolbarMode::Peeking));
    }

    #[test]
    fn a_reveal_and_a_scroll_up_end_the_peek() {
        let mut store = Placeholder::seeded();
        store.reveal("hover");
        assert_eq!(
            (store.scrolled_down("hover"), store.peek("hover")),
            (false, false)
        );
        store.set_scrolled_down("hover", true);
        store.set_peek("hover", true);
        store.set_scrolled_down("hover", false);
        assert!(!store.peek("hover"));
    }
}
