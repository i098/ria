// Ria original, no Ardia source.

//! The placeholder data of the tab list (issue #267): the entries of the page, the groups, the pinned section, the
//! settings that the list reads, and the clean-up count. The stores `state/sidebar/hooks`, `state/sidebar/entries`,
//! `state/sidebar/geometry`, `state/browser/store` and `state/groups/actions` replace it later.
//!
//! The tabs themselves are the rows of the placeholder store of the rows (`RowsUi`, issue #235): an entry names a
//! tab by its id, and a tab that the rows store closed leaves the list. The pinned tiles are the cells of the
//! pinned placeholder (issue #234), so a press on a tile works as on `Route::SidebarPinned`.

use std::cell::RefCell;

use crate::sidebar::kit::geometry::{GROUP_BORDER, group_members_pad_bottom};
use crate::sidebar::kit::tokens::GroupColor;
use crate::sidebar::pinned::placeholder::{self as pinned, TileEntry};
use crate::sidebar::rows::placeholder::{FixtureRow, RowSource};
use crate::ui::theme::layout;

/// The profile of the page.
pub const PROFILE: &str = "p1";
/// The profile of an incognito page (`isIncognitoProfile`).
pub const INCOGNITO_PROFILE: &str = "incognito";
/// The group that the meeting of the live placeholder runs in, so its header shows the countdown.
pub const MEETING_GROUP: &str = "group-1";

/// One entry of a list (`entryKey`, `state/sidebar/entryKey.ts`): a tab, a split keyed by its first pane, a group,
/// or a live folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ListEntry {
    Tab(String),
    Split(String),
    Group(String),
    Live(String),
}

impl ListEntry {
    /// The key of the entry (`entryKey`).
    pub fn key(&self) -> String {
        match self {
            ListEntry::Tab(id) => format!("tab:{id}"),
            ListEntry::Split(id) => format!("split:{id}"),
            ListEntry::Group(id) => format!("group:{id}"),
            ListEntry::Live(id) => format!("live:{id}"),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            ListEntry::Tab(id)
            | ListEntry::Split(id)
            | ListEntry::Group(id)
            | ListEntry::Live(id) => id,
        }
    }
}

/// One cell of the pinned grid.
pub type PinnedEntry = TileEntry;

/// A tab group (`Group`, `state/browser/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub color: Option<GroupColor>,
    /// The custom icon of the group; `None` draws the folder.
    pub icon: Option<String>,
    pub collapsed: bool,
    /// The group is shared with other people (`SharedFolderMark`).
    pub shared: bool,
    /// The tabs that a collapsed group shows (`shownTabIds`).
    pub shown_tab_ids: Vec<String>,
    pub members: Vec<ListEntry>,
}

/// The settings that the list reads (`state/settings/settings.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListSettings {
    /// "Show Clear Button" (`showClearButton`, `settings.ts:114`).
    pub show_clear_button: bool,
    /// `tidyTabs`.
    pub tidy_tabs: bool,
    /// "Suggest Clean Up" (`suggestCleanUp`, `settings.ts:95`).
    pub suggest_clean_up: bool,
    /// A daily clean-up is set (`cleanUpInactiveTabsAfterMinutes !== null`).
    pub daily_clean_up: bool,
    /// The New Tab row sits on top of the list (`useNewTabAtTop`).
    pub new_tab_at_top: bool,
    /// The address bar sits in the sidebar (`useAddressBarInSidebar`).
    pub address_bar_in_sidebar: bool,
}

impl Default for ListSettings {
    fn default() -> ListSettings {
        ListSettings {
            show_clear_button: true,
            tidy_tabs: true,
            suggest_clean_up: true,
            daily_clean_up: false,
            new_tab_at_top: false,
            address_bar_in_sidebar: true,
        }
    }
}

/// What the list reads of the browser store.
pub trait ListStore {
    /// The entries of the list of `profile`, in order (`useCapturedSidebarEntries`).
    fn entries(&self, profile: &str) -> Vec<ListEntry>;
    /// The groups, with the members that still exist.
    fn groups(&self) -> Vec<Group>;
    /// Every unpinned tab of the list, in groups too.
    fn tabs(&self) -> Vec<String>;
    /// The cells of the pinned grid.
    fn pinned(&self) -> Vec<PinnedEntry>;
    fn settings(&self) -> ListSettings;
}

/// The clock of the list, in milliseconds.
pub trait ListClock {
    fn now_ms(&self) -> f64;
}

/// The clock of the live placeholder, which the countdown reads too.
pub struct SystemClock;

impl ListClock for SystemClock {
    fn now_ms(&self) -> f64 {
        crate::live::fixture::now()
    }
}

/// The placeholder state of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListFixture {
    pub profile: String,
    /// The entries of the list section.
    pub list: Vec<ListEntry>,
    /// The entries of the pinned section (`usePinnedSequence`).
    pub pinned_rows: Vec<ListEntry>,
    pub groups: Vec<Group>,
    pub settings: ListSettings,
    /// The pinned section is folded (`usePinnedCollapsed`).
    pub pinned_collapsed: bool,
    /// The tabs unused for a day (`cleanUpCandidates`).
    pub unused: usize,
    /// The card was declined this session (`declinedThisSession`).
    pub declined: bool,
    /// The count and the rows that the last clean-up closed, for its undo offer.
    pub undo: Option<(usize, Vec<FixtureRow>)>,
    pub divider_hovered: bool,
    pub fold_hovered: bool,
    pub hovered_group: Option<String>,
    pub hovered_header: Option<String>,
    /// The group whose menu is open, at the point of the press.
    pub menu: Option<(String, [f32; 2])>,
    /// The height of the scroll viewport of the page.
    pub viewport: f32,
    /// The New Tab row is docked under the list.
    pub docked: bool,
    /// The first dock guess ran (`dockGuessed`).
    pub dock_guessed: bool,
    /// The entries mounted so far; 0 before the first paint (`mountedRows`).
    pub mounted: usize,
}

impl Default for ListFixture {
    fn default() -> ListFixture {
        ListFixture {
            profile: PROFILE.to_owned(),
            list: sample_entries(),
            pinned_rows: vec![
                ListEntry::Tab("away".into()),
                ListEntry::Tab("pinned-away".into()),
            ],
            groups: vec![Group {
                id: MEETING_GROUP.to_owned(),
                name: "Daily stand-up".to_owned(),
                color: Some(GroupColor::Blue),
                icon: None,
                collapsed: false,
                shared: true,
                shown_tab_ids: Vec::new(),
                members: ["unread", "muted", "playing"]
                    .map(|id| ListEntry::Tab(id.to_owned()))
                    .to_vec(),
            }],
            settings: ListSettings::default(),
            pinned_collapsed: false,
            unused: 12,
            declined: false,
            undo: None,
            divider_hovered: false,
            fold_hovered: false,
            hovered_group: None,
            hovered_header: None,
            menu: None,
            viewport: 0.0,
            docked: false,
            dock_guessed: false,
            mounted: 0,
        }
    }
}

/// The entries of the list: a group of three tabs, a split, a live folder and four tabs.
pub fn sample_entries() -> Vec<ListEntry> {
    let mut entries = vec![
        ListEntry::Group(MEETING_GROUP.to_owned()),
        ListEntry::Split("split-a".to_owned()),
        ListEntry::Live(crate::sidebar::live::provider::FOLDER.to_owned()),
    ];
    entries.extend(
        ["active", "selected", "sleeping", "loading"].map(|id| ListEntry::Tab(id.to_owned())),
    );
    entries
}

/// The cells of the pinned grid: the tiles of the pinned placeholder.
pub fn sample_pinned() -> Vec<PinnedEntry> {
    pinned::fixture().cells
}

/// `tidy` (`state/sidebar/tidyUi.ts:7`) on the placeholder: the plain tabs of the list move into one new group at
/// the place of the first of them.
pub fn tidy(f: &mut ListFixture) {
    let tabs: Vec<ListEntry> = f
        .list
        .iter()
        .filter(|e| matches!(e, ListEntry::Tab(_)))
        .cloned()
        .collect();
    let Some(at) = f.list.iter().position(|e| matches!(e, ListEntry::Tab(_))) else {
        return;
    };
    if tabs.len() < 2 {
        return;
    }
    let id = format!("tidied-{}", f.groups.len());
    f.list.retain(|e| !matches!(e, ListEntry::Tab(_)));
    f.list
        .insert(at.min(f.list.len()), ListEntry::Group(id.clone()));
    f.groups.push(Group {
        id,
        name: "Tidied".to_owned(),
        color: Some(GroupColor::Green),
        icon: None,
        collapsed: false,
        shared: false,
        shown_tab_ids: Vec::new(),
        members: tabs,
    });
}

thread_local! {
    static FIXTURE: RefCell<ListFixture> = RefCell::new(ListFixture::default());
}

/// The list as it is now.
pub fn fixture() -> ListFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the list.
pub fn update<R>(change: impl FnOnce(&mut ListFixture) -> R) -> R {
    FIXTURE.with(|f| change(&mut f.borrow_mut()))
}

/// Put the list back in its first state.
pub fn reset() {
    update(|f| *f = ListFixture::default());
}

/// `cleanUpCandidateCount` (`state/sidebar/current.ts:44`).
pub fn clean_up_candidate_count() -> usize {
    FIXTURE.with(|f| f.borrow().unused)
}

/// The list of one page: the placeholder entries over the tabs that the rows store still has.
pub struct Page<'a> {
    pub fixture: &'a ListFixture,
    pub rows: &'a dyn RowSource,
}

impl Page<'_> {
    /// The entry as the store has it now: a closed tab is gone, a split with one pane left is a tab, and a group
    /// with no member left is gone.
    pub fn resolve(&self, entry: &ListEntry) -> Option<ListEntry> {
        match entry {
            ListEntry::Tab(id) | ListEntry::Split(id) => {
                let data = self.rows.row(id)?;
                Some(if data.pane_ids.len() > 1 && data.pane_ids[0] == *id {
                    ListEntry::Split(id.clone())
                } else {
                    ListEntry::Tab(id.clone())
                })
            }
            ListEntry::Group(id) => self
                .group(id)
                .filter(|g| !g.members.is_empty())
                .map(|_| entry.clone()),
            ListEntry::Live(_) => Some(entry.clone()),
        }
    }

    /// The group `id` with the members that still exist.
    pub fn group(&self, id: &str) -> Option<Group> {
        let group = self.fixture.groups.iter().find(|g| g.id == id)?;
        Some(Group {
            members: group
                .members
                .iter()
                .filter_map(|m| self.resolve(m))
                .collect(),
            ..group.clone()
        })
    }

    /// The entries of the pinned section.
    pub fn pinned_rows(&self) -> Vec<ListEntry> {
        self.fixture
            .pinned_rows
            .iter()
            .filter_map(|e| self.resolve(e))
            .collect()
    }

    /// The members that a folded group keeps (`useKeptEntries`): the active or selected tabs and the tabs it
    /// shows.
    pub fn kept(
        &self,
        group: &Group,
        flags: &dyn crate::sidebar::rows::placeholder::RowFlags,
    ) -> Vec<ListEntry> {
        group
            .members
            .iter()
            .filter(|m| is_kept(m, &group.shown_tab_ids, flags))
            .cloned()
            .collect()
    }
}

/// A member stays while its block is folded: it is active or selected, or the group shows it.
pub fn is_kept(
    entry: &ListEntry,
    shown: &[String],
    flags: &dyn crate::sidebar::rows::placeholder::RowFlags,
) -> bool {
    use crate::sidebar::rows::{ACTIVE, SELECTED};
    match entry {
        ListEntry::Tab(id) | ListEntry::Split(id) => {
            flags.flags(id) & (ACTIVE | SELECTED) != 0 || shown.contains(id)
        }
        _ => false,
    }
}

impl ListStore for Page<'_> {
    fn entries(&self, _profile: &str) -> Vec<ListEntry> {
        self.fixture
            .list
            .iter()
            .filter_map(|e| self.resolve(e))
            .collect()
    }

    fn groups(&self) -> Vec<Group> {
        self.fixture
            .groups
            .iter()
            .filter_map(|g| self.group(&g.id))
            .collect()
    }

    fn tabs(&self) -> Vec<String> {
        let mut tabs = Vec::new();
        for entry in self.entries(&self.fixture.profile) {
            match entry {
                ListEntry::Group(id) => tabs.extend(
                    self.group(&id)
                        .into_iter()
                        .flat_map(|g| g.members)
                        .map(|m| m.id().to_owned()),
                ),
                ListEntry::Live(_) => {}
                other => tabs.push(other.id().to_owned()),
            }
        }
        tabs
    }

    fn pinned(&self) -> Vec<PinnedEntry> {
        sample_pinned()
    }

    fn settings(&self) -> ListSettings {
        self.fixture.settings
    }
}

/// `headGap` (`geometry.ts:17`): a row gap above a block whose first entry is a group.
pub fn head_gap(first: Option<&ListEntry>) -> f32 {
    if matches!(first, Some(ListEntry::Group(_))) {
        layout::row_gap()
    } else {
        0.0
    }
}

/// `entriesHeight` (`geometry.ts:33-35`): the entries with the row gap between them.
pub fn entries_height(page: &Page, entries: &[ListEntry]) -> f32 {
    let gaps = layout::row_gap() * entries.len().saturating_sub(1) as f32;
    entries.iter().map(|e| entry_height(page, e)).sum::<f32>() + gaps
}

/// `entryHeight` (`geometry.ts:28-31`): a row, or a group box with its header and the members it shows.
pub fn entry_height(page: &Page, entry: &ListEntry) -> f32 {
    let ListEntry::Group(id) = entry else {
        return layout::row_height();
    };
    let Some(group) = page.group(id) else {
        return 0.0;
    };
    let members = if group.collapsed {
        page.kept(&group, &EveryTab)
    } else {
        group.members.clone()
    };
    let stack = if members.is_empty() {
        0.0
    } else {
        head_gap(members.first())
            + entries_height(page, &members)
            + group_members_pad_bottom(members.len())
    };
    GROUP_BORDER * 2.0 + layout::row_height() + stack
}

/// No flags: the height estimate of a folded group counts only the tabs it shows.
struct EveryTab;

impl crate::sidebar::rows::placeholder::RowFlags for EveryTab {
    fn flags(&self, _tab_id: &str) -> u32 {
        0
    }
}
