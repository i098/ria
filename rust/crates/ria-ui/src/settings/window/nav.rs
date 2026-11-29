// Ported from ardia apps/browser/src/state/settings/settingsWindows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The place the Settings window shows, its back and forward history, and the opening of the window.
//!
//! Changes from Ardia:
//! - The nav store is [`Nav`] in [`super::SettingsUi`], so its functions take the state they change.
//! - `openWindow` is the scaffold's window opener, [`Ui::open`] with `Route::Settings`: it returns the window the host
//!   must create. The import half of the file (`openImport`, `useImportRequest`) belongs to the import window.
//! - `settingsProfileFor` (state/extensions/store.ts:73-74) is here, next to the place it reads.

use std::cell::RefCell;

use ria_state::telemetry::ConsentToken;

use super::SettingsUi;
use super::placeholder::consent_token;
use super::search_state::{DropWhy, drop_settings_search};
use crate::host::Ui;
use crate::route::Route;
use crate::settings::index::{PANES, SettingsPane};
use crate::windows::Kind;

/// `SETTINGS_WINDOW_ID` (settingsWindows.ts:6).
pub const SETTINGS_WINDOW_ID: &str = "settings";
/// `IMPORT_WINDOW_ID` (settingsWindows.ts:7).
pub const IMPORT_WINDOW_ID: &str = "import";

/// `isUtilityWindowId` (settingsWindows.ts:9-10).
pub fn is_utility_window_id(id: Option<&str>) -> bool {
    matches!(id, Some(SETTINGS_WINDOW_ID | IMPORT_WINDOW_ID))
}

/// `SETTINGS_PANES` (settingsWindows.ts:12): every pane in sidebar order.
pub fn settings_panes() -> impl Iterator<Item = SettingsPane> {
    PANES.iter().map(|look| look.id)
}

/// `SettingsPlace` (settingsWindows.ts:17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsPlace {
    pub pane: SettingsPane,
    pub profile_id: Option<String>,
    pub detail: Option<String>,
}

impl SettingsPlace {
    pub fn new(pane: SettingsPane, profile_id: Option<String>, detail: Option<String>) -> Self {
        SettingsPlace {
            pane,
            profile_id,
            detail,
        }
    }
}

/// The most places that `back` keeps (`slice(-30)`, settingsWindows.ts:28).
pub const BACK_CAP: usize = 30;

/// `useSettingsNav` (settingsWindows.ts:19-23): the current place and its history, General at first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nav {
    pub place: SettingsPlace,
    pub back: Vec<SettingsPlace>,
    pub forward: Vec<SettingsPlace>,
}

impl Default for Nav {
    fn default() -> Self {
        Nav {
            place: SettingsPlace::new(SettingsPane::General, None, None),
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl Nav {
    /// `goToSettingsPane` (settingsWindows.ts:25-29): nothing when the place is the same; else the old place goes
    /// onto `back`, which keeps the last [`BACK_CAP`], and `forward` empties.
    pub fn go_to(
        &mut self,
        pane: SettingsPane,
        profile_id: Option<String>,
        detail: Option<String>,
    ) {
        let next = SettingsPlace::new(pane, profile_id, detail);
        if next == self.place {
            return;
        }
        self.back.push(std::mem::replace(&mut self.place, next));
        let over = self.back.len().saturating_sub(BACK_CAP);
        self.back.drain(..over);
        self.forward.clear();
    }

    /// `replaceSettingsPlace` (settingsWindows.ts:31-36): a new profile and detail in the same pane, without a back
    /// entry; the last back entry drops when it is the new place.
    pub fn replace(&mut self, profile_id: Option<String>, detail: Option<String>) {
        let next = SettingsPlace::new(self.place.pane, profile_id, detail);
        if self.back.last() == Some(&next) {
            self.back.pop();
        }
        self.place = next;
        self.forward.clear();
    }

    /// `settingsBack` (settingsWindows.ts:38-42).
    pub fn back(&mut self) {
        if let Some(prev) = self.back.pop() {
            self.forward
                .insert(0, std::mem::replace(&mut self.place, prev));
        }
    }

    /// `settingsForward` (settingsWindows.ts:44-48).
    pub fn forward(&mut self) {
        if !self.forward.is_empty() {
            let next = self.forward.remove(0);
            self.back.push(std::mem::replace(&mut self.place, next));
        }
    }
}

/// `SETTINGS_DETAIL` (settingsWindows.ts:50-60): the details of a place.
pub mod detail {
    pub const FILTER_LISTS: &str = "filterLists";
    pub const CRASH_DETAILS: &str = "crashDetails";
    pub const SITES: &str = "sites";
    pub const PASSWORDS: &str = "passwords";
    pub const ADDRESSES: &str = "addresses";
    pub const CARDS: &str = "cards";
    pub const OTHER_ENGINES: &str = "otherEngines";

    pub fn site(origin: &str) -> String {
        format!("site:{origin}")
    }

    pub fn extension(id: &str) -> String {
        format!("extension:{id}")
    }
}

/// The kind of id that a detail can carry (`detailValue`'s `kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailKind {
    Site,
    Extension,
}

/// `detailValue` (settingsWindows.ts:62): the origin or extension id after the kind's prefix.
pub fn detail_value(detail: Option<&str>, kind: DetailKind) -> Option<&str> {
    let prefix = match kind {
        DetailKind::Site => "site:",
        DetailKind::Extension => "extension:",
    };
    detail?.strip_prefix(prefix)
}

/// A listener of a targeted open (settingsWindows.ts:64).
pub type TargetedOpen = fn(&mut SettingsUi, Option<ConsentToken>);

/// A targeted open drops the search (searchState.ts:57).
fn drop_search(ui: &mut SettingsUi, consent: Option<ConsentToken>) {
    drop_settings_search(ui, consent, DropWhy::Dropped);
}

thread_local! {
    /// `targetedOpenListeners` (settingsWindows.ts:64), with the search's listener added as its module loads.
    static TARGETED_OPEN: RefCell<Vec<TargetedOpen>> = RefCell::new(vec![drop_search as TargetedOpen]);
}

/// `onTargetedSettingsOpen` (settingsWindows.ts:66). A listener is added once.
pub fn on_targeted_settings_open(listener: TargetedOpen) {
    TARGETED_OPEN.with(|l| {
        let mut l = l.borrow_mut();
        if !l.contains(&listener) {
            l.push(listener);
        }
    });
}

/// `openSettings` (settingsWindows.ts:68-75): with a pane, every targeted-open listener hears of it and the window
/// goes there; the window opens in any case. Returns the window the host must create, if it is not open yet.
pub fn open_settings(
    ui: &mut Ui,
    pane: Option<SettingsPane>,
    profile_id: Option<String>,
    detail: Option<String>,
) -> Option<Kind> {
    if let Some(pane) = pane {
        let consent = consent_token();
        let listeners = TARGETED_OPEN.with(|l| l.borrow().clone());
        for listener in listeners {
            listener(&mut ui.settings, consent.clone());
        }
        ui.settings.nav.go_to(pane, profile_id, detail);
    }
    ui.open(Route::Settings)
}

/// `openSiteSettings` (settingsWindows.ts:77): the Profiles pane on the site's page.
pub fn open_site_settings(ui: &mut Ui, origin: &str, profile_id: &str) -> Option<Kind> {
    open_settings(
        ui,
        Some(SettingsPane::Profiles),
        Some(profile_id.to_owned()),
        Some(detail::site(origin)),
    )
}

/// `settingsProfileFor` (state/extensions/store.ts:73-74): the Profiles pane keeps the profile it shows.
pub fn settings_profile_for(pane: SettingsPane, current: &SettingsPlace) -> Option<String> {
    if pane == SettingsPane::Profiles && current.pane == SettingsPane::Profiles {
        current.profile_id.clone()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(pane: SettingsPane) -> SettingsPlace {
        SettingsPlace::new(pane, None, None)
    }

    #[test]
    fn back_keeps_the_last_30_places() {
        let mut nav = Nav::default();
        for i in 0..40 {
            nav.go_to(SettingsPane::Profiles, Some(format!("p-{i}")), None);
        }
        assert_eq!(nav.back.len(), BACK_CAP);
        // The oldest places dropped: the first kept is the 10th profile.
        assert_eq!(nav.back[0].profile_id.as_deref(), Some("p-9"));
        assert_eq!(nav.back[29].profile_id.as_deref(), Some("p-38"));
    }

    #[test]
    fn the_same_place_adds_no_history_and_a_new_one_clears_forward() {
        let mut nav = Nav::default();
        nav.go_to(SettingsPane::General, None, None);
        assert!(nav.back.is_empty());
        nav.go_to(SettingsPane::Tabs, None, None);
        nav.go_to(SettingsPane::Plugins, None, None);
        nav.back();
        assert_eq!(nav.place, place(SettingsPane::Tabs));
        assert_eq!(nav.forward, [place(SettingsPane::Plugins)]);
        nav.forward();
        assert_eq!(nav.place, place(SettingsPane::Plugins));
        assert_eq!(
            nav.back,
            [place(SettingsPane::General), place(SettingsPane::Tabs)]
        );
        nav.back();
        nav.go_to(SettingsPane::Advanced, None, None);
        assert!(nav.forward.is_empty());
        // Nothing to go back to past the first place.
        let mut first = Nav::default();
        first.back();
        assert_eq!(first, Nav::default());
    }

    #[test]
    fn replace_drops_a_back_entry_equal_to_the_new_place() {
        let mut nav = Nav::default();
        nav.go_to(SettingsPane::Profiles, Some("p-1".into()), None);
        nav.go_to(
            SettingsPane::Profiles,
            Some("p-1".into()),
            Some(detail::SITES.into()),
        );
        nav.replace(Some("p-1".into()), None);
        assert_eq!(nav.place.detail, None);
        assert_eq!(nav.back, [place(SettingsPane::General)]);
    }

    #[test]
    fn detail_values_and_utility_ids() {
        let site = detail::site("example.com");
        assert_eq!(
            detail_value(Some(&site), DetailKind::Site),
            Some("example.com")
        );
        assert_eq!(detail_value(Some(&site), DetailKind::Extension), None);
        assert_eq!(detail_value(None, DetailKind::Site), None);
        assert!(is_utility_window_id(Some("settings")) && is_utility_window_id(Some("import")));
        assert!(!is_utility_window_id(Some("w-1")) && !is_utility_window_id(None));
    }

    #[test]
    fn a_targeted_open_drops_the_search_and_goes_to_the_pane() {
        let mut ui = Ui::default();
        super::super::search_state::set_settings_query(&mut ui.settings, "dark");
        let opened = open_site_settings(&mut ui, "example.com", "p-2");
        assert_eq!(opened, Some(Kind::Settings));
        assert_eq!(ui.settings.search.query, "");
        assert_eq!(ui.settings.nav.place.pane, SettingsPane::Profiles);
        assert_eq!(
            ui.settings.nav.place.detail.as_deref(),
            Some("site:example.com")
        );
        // Without a pane the place stays and the open window opens no second one.
        assert_eq!(open_settings(&mut ui, None, None, None), None);
        assert_eq!(ui.settings.nav.place.pane, SettingsPane::Profiles);
    }
}
