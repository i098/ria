// Ria original, no Ardia source.
// The placeholder store of the swipe overlays (issue #317). Ardia reads these values from its navigation, tab,
// settings, window and profile pager stores; a later `ria-state` navigation and profiles module replaces this file.

//! The data the swipe overlays read and the actions they run, behind [`SwipeStore`], and the [`Placeholder`] that
//! feeds them now: a history of six pages, four tabs and three profiles. Each action changes the placeholder the
//! way the real store would, so a swipe shows its result.

use std::cell::RefCell;

use ria_state::bookmarks::OpenMode;
use ria_state::kernel::Number;
use ria_state::tabs::{HistoryItem, HistoryItemOffset};

use crate::ui::theme::{ProfileColor, ProfileLook};

use super::Direction;

/// `swipeHaptic` (`state/app/system.ts`): the trackpad feedback of a swipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haptic {
    /// The swipe crossed the limit and confirmed its direction.
    LevelChange,
    /// The history list showed.
    Generic,
    /// The list picked another row.
    Alignment,
}

/// One profile page of the pager (`PagerPage`, `profilePager.ts:198-205`).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePage {
    pub id: String,
    pub name: String,
    pub look: ProfileLook,
    /// The place of the profile in the order.
    pub slot: i32,
}

/// `useProfileNeighbours`: a previous profile, a next profile, and more than one profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Neighbours {
    pub previous: bool,
    pub next: bool,
    pub multiple: bool,
}

/// `useHistoryMenu`: the history list that shows under the back or the forward button.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryMenu {
    pub direction: Direction,
    pub items: Vec<HistoryItem>,
}

/// What the swipe overlays read and do. Ardia keys each value by its tab or window; Ria's placeholder has one of
/// each, so the methods take no id.
pub trait SwipeStore {
    /// `useHistoryAvailability(tabId).back`.
    fn can_go_back(&self) -> bool;
    fn can_go_forward(&self) -> bool;
    /// `useHistoryAvailability(tabId).backCloses`: a back swipe closes the pane (the icon is a cross).
    fn back_closes_pane(&self) -> bool;
    /// `useSwipeClose()`: the pane has a swipe close (a pane that a link opened in a split).
    fn has_swipe_close(&self) -> bool;
    /// `historyItems(tabId, direction)`: the pages behind or ahead of the current page, the nearest first.
    fn history_items(&self, direction: Direction) -> Vec<HistoryItem>;
    /// The title and the URL of the current page.
    fn current_page(&self) -> (String, String);
    fn history_menu(&self) -> Option<HistoryMenu>;
    /// `useSettings((s) => s.swipeBetweenTabs) && PLATFORM_FEATURES.trackpadGestures`.
    fn swipe_between_tabs(&self) -> bool;
    /// The titles of the tabs of the window and the index of the active one.
    fn tabs(&self) -> (Vec<String>, usize);
    fn profile_neighbours(&self) -> Neighbours;
    /// `usePagerPages(windowId).pages`.
    fn profile_pages(&self) -> Vec<ProfilePage>;
    /// `pager.pos`: the position in slots, a fraction while the pages slide.
    fn pager_position(&self) -> f32;
    /// `usePagerPages(windowId).paging`: the pager shows its pages.
    fn paging(&self) -> bool;
    /// `usePagerNativeConfig`: the platform drives the pager. Ria has no native pager yet.
    fn native_pager(&self) -> bool;

    fn go_back(&mut self);
    fn go_forward(&mut self);
    /// `goToHistoryItem`.
    fn go_to_history_item(&mut self, item: &HistoryItem);
    /// `openUrl(url, windowId, mode)`.
    fn open_url(&mut self, url: &str, mode: OpenMode);
    /// `openHistoryMenu`.
    fn open_history_menu(&mut self, direction: Direction);
    /// `closeHistoryMenu`.
    fn close_history_menu(&mut self);
    /// `swipeToNeighbourTab`: activate the next or previous tab. Returns its title, or `None` at an end.
    fn swipe_to_neighbour_tab(&mut self, delta: i32) -> Option<String>;
    /// `pager.step`: move one page.
    fn pager_step(&mut self, delta: i32);
    /// `pager.wheel`: move by a wheel delta over a page `width` wide.
    fn pager_wheel(&mut self, dx: f32, width: f32);
    fn haptic(&mut self, haptic: Haptic);
    /// The swipe close of the pane (`SwipeCloseContext`).
    fn close_pane(&mut self);
}

/// A page of the placeholder history.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub url: String,
}

/// The placeholder store. The fields are public so a proof scene can set them.
#[derive(Clone, Debug)]
pub struct Placeholder {
    pub entries: Vec<Entry>,
    pub current: usize,
    /// `page.backToNewTab`: back from the first page shows the new tab page.
    pub back_to_new_tab: bool,
    pub new_tab_shown: bool,
    /// The pane closes on a back swipe from its first page, as a pane that a link opened.
    pub closes_on_back: bool,
    pub closed: bool,
    pub menu: Option<HistoryMenu>,
    pub swipe_between_tabs: bool,
    pub tabs: Vec<String>,
    pub active_tab: usize,
    pub profiles: Vec<ProfilePage>,
    pub position: f32,
    /// Every haptic, the newest last.
    pub haptics: Vec<Haptic>,
    /// Every URL opened in another tab or window, the newest last.
    pub opened: Vec<(String, OpenMode)>,
}

/// `historyItems` takes at most this many items (`navigation.ts:145`).
const MAX_ITEMS: usize = 15;

fn entry(title: &str, url: &str) -> Entry {
    Entry {
        title: title.into(),
        url: url.into(),
    }
}

fn profile(id: &str, name: &str, color: ProfileColor, slot: i32) -> ProfilePage {
    ProfilePage {
        id: id.into(),
        name: name.into(),
        look: ProfileLook {
            color,
            custom: None,
        },
        slot,
    }
}

impl Default for Placeholder {
    fn default() -> Self {
        Placeholder {
            entries: vec![
                entry("Ria", "https://github.com/i098/ria"),
                entry("Rust Programming Language", "https://www.rust-lang.org/"),
                entry("The Rust Book", "https://doc.rust-lang.org/book/"),
                entry("Hacker News", "https://news.ycombinator.com/"),
                entry(
                    "Web browser - Wikipedia",
                    "https://en.wikipedia.org/wiki/Web_browser",
                ),
                entry("Example Domain", "https://example.com/"),
            ],
            current: 4,
            back_to_new_tab: true,
            new_tab_shown: false,
            closes_on_back: false,
            closed: false,
            menu: None,
            swipe_between_tabs: true,
            tabs: vec!["Inbox".into(), "Docs".into(), "Music".into(), "News".into()],
            active_tab: 1,
            profiles: vec![
                profile("personal", "Personal", ProfileColor::Plum, 0),
                profile("work", "Work", ProfileColor::Blue, 1),
                profile("side", "Side", ProfileColor::Green, 2),
            ],
            position: 0.0,
            haptics: Vec::new(),
            opened: Vec::new(),
        }
    }
}

impl Placeholder {
    /// The store of a launch case (`RIA_SWIPE`, a comma list): `popover` opens the back history list under the
    /// back button, `close` makes the pane one that a back swipe from its first page closes.
    pub fn of(case: &str) -> Placeholder {
        let has = |flag: &str| case.split(',').any(|f| f.trim() == flag);
        let mut store = Placeholder {
            closes_on_back: has("close"),
            ..Placeholder::default()
        };
        if has("popover") {
            store.open_history_menu(Direction::Back);
        }
        store
    }

    fn item(&self, i: usize) -> HistoryItem {
        let e = &self.entries[i];
        HistoryItem {
            key: i.to_string(),
            title: if e.title.is_empty() {
                e.url.clone()
            } else {
                e.title.clone()
            },
            url: e.url.clone(),
            offset: HistoryItemOffset::Number(Number(i as f64 - self.current as f64)),
        }
    }

    fn slots(&self) -> (i32, i32) {
        let first = self.profiles.first().map_or(0, |p| p.slot);
        let last = self.profiles.last().map_or(0, |p| p.slot);
        (first, last)
    }
}

impl SwipeStore for Placeholder {
    fn can_go_back(&self) -> bool {
        !self.new_tab_shown && (self.current > 0 || self.back_to_new_tab)
    }
    fn can_go_forward(&self) -> bool {
        self.new_tab_shown || self.current + 1 < self.entries.len()
    }
    fn back_closes_pane(&self) -> bool {
        self.closes_on_back && !self.can_go_back()
    }
    fn has_swipe_close(&self) -> bool {
        self.closes_on_back && !self.closed
    }
    fn history_items(&self, direction: Direction) -> Vec<HistoryItem> {
        let mut items: Vec<HistoryItem> = match (direction, self.new_tab_shown) {
            (Direction::Back, true) => Vec::new(),
            (Direction::Back, false) => (0..self.current).rev().map(|i| self.item(i)).collect(),
            // From the new tab page, forward goes to the first page again.
            (Direction::Forward, true) => (0..self.entries.len()).map(|i| self.item(i)).collect(),
            (Direction::Forward, false) => (self.current + 1..self.entries.len())
                .map(|i| self.item(i))
                .collect(),
        };
        items.truncate(MAX_ITEMS);
        if direction == Direction::Back
            && self.back_to_new_tab
            && !self.new_tab_shown
            && items.len() < MAX_ITEMS
        {
            items.push(HistoryItem {
                key: "newTab".into(),
                title: "New Tab".into(),
                url: String::new(),
                offset: HistoryItemOffset::String("newTab".into()),
            });
        }
        items
    }
    fn current_page(&self) -> (String, String) {
        if self.closed {
            return ("Pane closed".into(), String::new());
        }
        if self.new_tab_shown {
            return ("New Tab".into(), String::new());
        }
        let e = &self.entries[self.current];
        (e.title.clone(), e.url.clone())
    }
    fn history_menu(&self) -> Option<HistoryMenu> {
        self.menu.clone()
    }
    fn swipe_between_tabs(&self) -> bool {
        self.swipe_between_tabs
    }
    fn tabs(&self) -> (Vec<String>, usize) {
        (self.tabs.clone(), self.active_tab)
    }
    fn profile_neighbours(&self) -> Neighbours {
        let (first, last) = self.slots();
        let at = self.position.round() as i32;
        Neighbours {
            previous: at > first,
            next: at < last,
            multiple: self.profiles.len() > 1,
        }
    }
    fn profile_pages(&self) -> Vec<ProfilePage> {
        self.profiles.clone()
    }
    fn pager_position(&self) -> f32 {
        self.position
    }
    fn paging(&self) -> bool {
        self.profiles.len() > 1
    }
    fn native_pager(&self) -> bool {
        false
    }

    fn go_back(&mut self) {
        if self.current > 0 {
            self.current -= 1;
        } else if self.back_to_new_tab {
            self.new_tab_shown = true;
        }
    }
    fn go_forward(&mut self) {
        if self.new_tab_shown {
            self.new_tab_shown = false;
        } else if self.current + 1 < self.entries.len() {
            self.current += 1;
        }
    }
    fn go_to_history_item(&mut self, item: &HistoryItem) {
        match &item.offset {
            HistoryItemOffset::String(_) => self.new_tab_shown = true,
            HistoryItemOffset::Number(Number(offset)) => {
                // Each item is numbered from the current page, also from the new tab page.
                let at = self.current as f64 + offset;
                self.new_tab_shown = false;
                self.current = (at.max(0.0) as usize).min(self.entries.len() - 1);
            }
        }
    }
    fn open_url(&mut self, url: &str, mode: OpenMode) {
        self.opened.push((url.into(), mode));
    }
    fn open_history_menu(&mut self, direction: Direction) {
        let items = self.history_items(direction);
        self.menu = (!items.is_empty()).then_some(HistoryMenu { direction, items });
    }
    fn close_history_menu(&mut self) {
        self.menu = None;
    }
    fn swipe_to_neighbour_tab(&mut self, delta: i32) -> Option<String> {
        let at = self.active_tab as i32 + delta;
        let target = usize::try_from(at).ok().filter(|&i| i < self.tabs.len())?;
        self.active_tab = target;
        Some(self.tabs[target].clone())
    }
    fn pager_step(&mut self, delta: i32) {
        let (first, last) = self.slots();
        self.position = (self.position.round() as i32 + delta).clamp(first, last) as f32;
    }
    fn pager_wheel(&mut self, dx: f32, width: f32) {
        let (first, last) = self.slots();
        self.position = (self.position - dx / width.max(1.0)).clamp(first as f32, last as f32);
    }
    fn haptic(&mut self, haptic: Haptic) {
        self.haptics.push(haptic);
    }
    fn close_pane(&mut self) {
        self.closed = true;
    }
}

thread_local! {
    static STORE: RefCell<Placeholder> =
        RefCell::new(Placeholder::of(&std::env::var("RIA_SWIPE").unwrap_or_default()));
}

/// Read the store. Rune builds the views on one thread, so the store is thread local.
pub fn with_store<R>(f: impl FnOnce(&dyn SwipeStore) -> R) -> R {
    STORE.with(|store| f(&*store.borrow()))
}

/// Change the store from a handler.
pub fn with_store_mut<R>(f: impl FnOnce(&mut dyn SwipeStore) -> R) -> R {
    STORE.with(|store| f(&mut *store.borrow_mut()))
}

/// The last haptic of the placeholder, for the proof view.
pub fn last_haptic() -> Option<Haptic> {
    STORE.with(|store| store.borrow().haptics.last().copied())
}

/// Set the placeholder for a proof scene.
pub fn with_placeholder<R>(f: impl FnOnce(&mut Placeholder) -> R) -> R {
    STORE.with(|store| f(&mut store.borrow_mut()))
}
