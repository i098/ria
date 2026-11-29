// Ria original, no Ardia source.
//! The placeholder store of the sidebar dock (issue #315). Ardia reads these values from the window, browser,
//! sidebar and settings stores (`useSidebarDockState`, `useSidebarSide`, `useShownSidebarWidth`,
//! `sidebarUi().dragWidth`, `useWindowFullScreen`, `useShowsEmptyWindow`, `useToolbarLightsCenter`); a later
//! `ria-state` window module replaces [`Placeholder`] behind [`DockStore`].
//!
//! The width, the live drag width and the side come from the sidebar frame of issue #291
//! ([`crate::sidebar::frame::frame::fixture`]), so a drag of its resize handle moves the dock. `RIA_DOCK` picks the
//! launch case: a comma list of `closed`, `arc` (address bar in the sidebar), `fullscreen` (window full screen),
//! `page-fullscreen`, `empty` (an empty window, which peeks once) and `peek` (the peek shows at launch).

use std::cell::RefCell;

use ria_state::browser::SidebarSide;
use ria_state::shared::window_layout::CARD_INSET;

use crate::sidebar::frame::frame::{SidebarStore, fixture};
use crate::sidebar::kit::geometry::toolbar_lights_center;

/// What the dock reads from the stores of the window.
pub trait DockStore {
    /// `useSidebarDockState()[0]`: the sidebar shows docked (Auto-Hide Tabs is off).
    fn sidebar_open(&self) -> bool;
    /// `useSidebarDockState()[1]`: the address bar sits in the sidebar (the Arc layout).
    fn address_in_sidebar(&self) -> bool;
    /// `useShownSidebarWidth`: the saved width of the sidebar.
    fn shown_width(&self) -> f32;
    /// `sidebarUi().dragWidth[windowId]`: the live width while the user drags the resize handle.
    fn drag_width(&self) -> Option<f32>;
    fn side(&self) -> SidebarSide;
    fn window_full_screen(&self) -> bool;
    /// A page in HTML full screen: the dock draws off the window, as in window full screen.
    fn page_full_screen(&self) -> bool;
    /// The peek shows at launch (`RIA_DOCK=peek`), for a render of the peek panel.
    fn peek_live(&self) -> bool;
    /// `useToolbarLightsCenter`: the centre of the traffic lights over the toolbar row.
    fn lights_center(&self) -> [f32; 2];
    /// `useShowsEmptyWindow`: the window shows no tab, so the dock peeks once.
    fn empty_window(&self) -> bool;
    /// How many empty-window peeks this window showed (`noteSidebarEmptyWindowPeek`).
    fn empty_window_peeks(&self) -> u32;
    /// The inset of the page frame (`useCardFrame().inset`).
    fn card_inset(&self) -> f32;

    /// `toggleSidebar(windowId)`: View > Auto-Hide Tabs (⌘S).
    fn toggle_sidebar(&mut self);
    fn note_empty_window_peek(&mut self);
}

/// The placeholder provider of the dock.
#[derive(Clone, Debug, PartialEq)]
pub struct Placeholder {
    pub open: bool,
    pub arc: bool,
    pub window_full_screen: bool,
    pub page_full_screen: bool,
    pub peek: bool,
    pub empty: bool,
    pub empty_peeks: u32,
}

impl Placeholder {
    /// The store of a launch case (`RIA_DOCK`, see the module notes).
    pub fn of(case: &str) -> Placeholder {
        let has = |flag: &str| case.split(',').any(|f| f.trim() == flag);
        Placeholder {
            open: !has("closed") && !has("peek") && !has("empty"),
            arc: has("arc"),
            window_full_screen: has("fullscreen"),
            page_full_screen: has("page-fullscreen"),
            peek: has("peek"),
            empty: has("empty"),
            empty_peeks: 0,
        }
    }
}

impl DockStore for Placeholder {
    fn sidebar_open(&self) -> bool {
        self.open
    }
    fn address_in_sidebar(&self) -> bool {
        self.arc
    }
    fn shown_width(&self) -> f32 {
        fixture().saved_width
    }
    fn drag_width(&self) -> Option<f32> {
        fixture().gesture.live()
    }
    fn side(&self) -> SidebarSide {
        fixture().side()
    }
    fn window_full_screen(&self) -> bool {
        self.window_full_screen
    }
    fn page_full_screen(&self) -> bool {
        self.page_full_screen
    }
    fn peek_live(&self) -> bool {
        self.peek
    }
    fn lights_center(&self) -> [f32; 2] {
        toolbar_lights_center(false, CARD_INSET as f32)
    }
    fn empty_window(&self) -> bool {
        self.empty
    }
    fn empty_window_peeks(&self) -> u32 {
        self.empty_peeks
    }
    fn card_inset(&self) -> f32 {
        CARD_INSET as f32
    }

    fn toggle_sidebar(&mut self) {
        self.open = !self.open;
    }
    fn note_empty_window_peek(&mut self) {
        self.empty_peeks += 1;
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> =
        RefCell::new(Placeholder::of(&std::env::var("RIA_DOCK").unwrap_or_default()));
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn DockStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn DockStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_case_sets_the_dock() {
        assert!(Placeholder::of("").open);
        let closed = Placeholder::of("closed, arc");
        assert!(!closed.open && closed.arc);
        let empty = Placeholder::of("empty");
        assert!(!empty.open && empty.empty && !empty.peek);
        let mut store = Placeholder::of("fullscreen");
        assert!(store.window_full_screen && store.open);
        store.toggle_sidebar();
        assert!(!store.sidebar_open());
    }
}
