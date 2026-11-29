// Ria original, no Ardia source.

//! The secondary windows of the app, as `state/settings/settingsWindows.ts:1-9` opens them: `Settings`, `Import`
//! and the small `LittleArdiaWindow`.
//!
//! Each window is its own `WindowHost` (ADR-S2: one Rune host per window). This module holds only the pure model
//! that says which windows are open and which route each shows; the host (`ria-host-mac`) owns the native windows
//! and asks this model what to open and what to close.

use crate::route::Route;

/// The kind of a window, as `App.tsx:36-41` and `:53` choose the root it draws: the utility window of an id, the
/// small window, else the browser window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WindowKind {
    #[default]
    Browser,
    /// `LittleArdiaWindow`: the small browser window.
    Small,
    /// `UtilityWindow`: Settings or Import, each a window of its own.
    Utility(Kind),
}

/// A window of its own. The browser window is not one: it is always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// The Settings window (`SETTINGS_WINDOW_ID`).
    Settings,
    /// The import window (`IMPORT_WINDOW_ID`).
    Import,
    /// The small `LittleArdiaWindow`.
    LittleArdia,
}

impl Kind {
    /// The route a window of this kind shows first.
    pub fn route(self) -> Route {
        match self {
            Kind::Settings => Route::Settings,
            Kind::Import => Route::Import,
            Kind::LittleArdia => Route::LittleArdia,
        }
    }

    /// The window id, as Ardia's `settingsWindows.ts` names it.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Settings => "settings",
            Kind::Import => "import",
            Kind::LittleArdia => "little-ardia",
        }
    }

    /// The window of a route, when the route opens one.
    pub fn of(route: &Route) -> Option<Kind> {
        match route {
            Route::Settings => Some(Kind::Settings),
            Route::Import => Some(Kind::Import),
            Route::LittleArdia => Some(Kind::LittleArdia),
            _ => None,
        }
    }
}

/// The result of [`Windows::open`] for the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// Show the window that is open; it already shows `route`.
    Show,
    /// Create the window and show `route` in it.
    Create,
    /// The route shows in the browser window, not in a window of its own.
    Browser,
}

/// Which secondary windows are open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Windows {
    open: Vec<Kind>,
}

impl Windows {
    /// What the host does to show `route`. A route that is no window shows in the browser window.
    pub fn open(&mut self, route: &Route) -> Open {
        let Some(kind) = Kind::of(route) else {
            return Open::Browser;
        };
        if self.open.contains(&kind) {
            Open::Show
        } else {
            self.open.push(kind);
            Open::Create
        }
    }

    /// The user closed the window. The next `open` of its route creates it again.
    pub fn close(&mut self, kind: Kind) {
        self.open.retain(|open| *open != kind);
    }

    pub fn is_open(&self, kind: Kind) -> bool {
        self.open.contains(&kind)
    }

    /// The windows that are open, in the order they opened.
    pub fn opened(&self) -> &[Kind] {
        &self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_route_opens_its_window_once() {
        let mut windows = Windows::default();
        assert_eq!(windows.open(&Route::Settings), Open::Create);
        assert_eq!(
            windows.open(&Route::Settings),
            Open::Show,
            "the window is open: show it"
        );
        assert_eq!(windows.open(&Route::Import), Open::Create);
        assert_eq!(windows.opened(), [Kind::Settings, Kind::Import]);
        windows.close(Kind::Settings);
        assert!(!windows.is_open(Kind::Settings));
        assert_eq!(
            windows.open(&Route::Settings),
            Open::Create,
            "a closed window opens again"
        );
    }

    #[test]
    fn other_routes_stay_in_the_browser_window() {
        let mut windows = Windows::default();
        for route in [
            Route::home(),
            Route::Find,
            Route::HistoryPage,
            Route::KitGallery,
            Route::SettingsGeneral,
        ] {
            assert_eq!(windows.open(&route), Open::Browser, "{route:?}");
        }
        assert!(windows.opened().is_empty());
    }

    #[test]
    fn each_kind_opens_on_its_own_route() {
        for kind in [Kind::Settings, Kind::Import, Kind::LittleArdia] {
            assert_eq!(Kind::of(&kind.route()), Some(kind));
            assert!(kind.route().is_window());
        }
        // Ardia's window ids (`settingsWindows.ts:5-6`).
        assert_eq!(Kind::Settings.id(), "settings");
        assert_eq!(Kind::Import.id(), "import");
    }
}
