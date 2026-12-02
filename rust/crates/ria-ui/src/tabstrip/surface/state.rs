// Ported from ardia apps/browser/src/state/tabs/topStrip.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The placeholder store of the top tab strip: the strip entries of `topStrip.ts:29-32` and the [`StripStore`]
//! trait that the surface reads, over one window of placeholder tabs.
//!
//! Changes from Ardia:
//! - A later `ria-state` tabs and profiles module replaces [`StripFixture`]; the surface reads it only through
//!   [`StripStore`] and the session fields (drag, scroll, hold, peek), which are the transient UI state of Ardia's
//!   refs.
//! - A member keeps its tabs in `tab_ids` for every kind, so a tab member holds its own id.
//! - The group chip and the folder chip are measured from their titles here, as their views (issue #320) are not
//!   built: the left padding, the title up to its cap, and the right padding.
//! - `RIA_TOP_STRIP` picks the launch case: `narrow` (a 560 point window, so tabs overflow), `drag` (a tab held
//!   mid-drag), `lift` (the held tab pulled below the strip), `peek` (the strip hidden and the top-edge peek panel
//!   open) or `glow` (a tab of another window over the strip).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use rune::text::measure;

use super::tokens::{
    FOLDER_PAD, FOLDER_TITLE_GAP, FOLDER_TITLE_MAX, GROUP_CHIP_PAD, GROUP_TITLE_MAX,
    GROUP_TITLE_TIGHT, STRIP_FOLDER_SIDE,
};
use crate::ui::theme::{TypeSize, WeightName, font, weight};

/// The kind of a strip member (`StripMember.kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    Tab,
    Split,
    Folder,
}

/// `StripMember`: a tab, a split of two tabs or a folder of tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct StripMember {
    pub kind: MemberKind,
    pub id: String,
    pub tab_ids: Vec<String>,
    pub group: Option<String>,
}

impl StripMember {
    pub fn tab(id: &str, group: Option<&str>) -> StripMember {
        StripMember {
            kind: MemberKind::Tab,
            id: id.to_owned(),
            tab_ids: vec![id.to_owned()],
            group: group.map(str::to_owned),
        }
    }
}

/// `StripGroupEntry`: a tab group with its title, its fold and its members.
#[derive(Clone, Debug, PartialEq)]
pub struct StripGroupEntry {
    pub id: String,
    pub title: String,
    pub collapsed: bool,
    pub members: Vec<StripMember>,
    /// The tabs of the group before the overflow took some out (`memberTabIds`).
    pub member_tab_ids: Option<Vec<String>>,
}

/// `StripDock`: the pinned cells, and the tabs of each folder cell.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StripDock {
    pub ids: Vec<String>,
    pub members: HashMap<String, Vec<String>>,
}

/// `StripEntry`.
#[derive(Clone, Debug, PartialEq)]
pub enum StripEntry {
    Dock(StripDock),
    Group(StripGroupEntry),
    Member(StripMember),
}

/// `StripMeasures`: the measured group and folder chips, and the tabs that need a title.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StripMeasures {
    pub group_chip: HashMap<String, f32>,
    pub folder_chip: HashMap<String, f32>,
    pub needs_title: BTreeSet<String>,
}

impl StripMeasures {
    pub fn needs(&self, tab_id: &str) -> bool {
        self.needs_title.contains(tab_id)
    }
}

/// `Wide`: the wide tab and its slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Wide {
    pub tab_id: String,
    pub slot: usize,
}

/// The drag of one chip (the refs `drag` and `look` of the hook).
#[derive(Clone, Debug, PartialEq)]
pub struct DragState {
    pub tab_id: String,
    /// The top slot the chip started in.
    pub from: usize,
    /// The travel passed the slop.
    pub started: bool,
    /// The travel of the chip, the scroll since the press included, clamped to the row.
    pub dx: f32,
    pub lifted: bool,
    /// The farthest the pointer went from the press.
    pub far: f32,
    /// The scroll of the strip at the press.
    pub scrolled: f32,
}

impl DragState {
    /// The launch case `drag`: the tab "t5" held two slots to the left, mid-drag; `lifted` pulls it below the strip.
    pub fn sample(lifted: bool) -> DragState {
        DragState {
            started: true,
            dx: -150.0,
            lifted,
            far: 150.0,
            ..DragState::press("t5", 3, 0.0)
        }
    }
}

/// `TabWidths`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabWidths {
    pub chip: f32,
    pub titled: f32,
    pub selected: f32,
}

/// `StripOverflow`: the hidden tabs and the minimum widths of the fit.
#[derive(Clone, Debug, PartialEq)]
pub struct StripOverflow {
    pub hidden: BTreeSet<String>,
    pub selected_min: f32,
    pub titled_min: f32,
    pub compact_min: f32,
}

/// One profile page of the window (`usePagerPages`): its place in the pager and whether it rests off screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePage {
    pub id: String,
    pub slot: f32,
    pub resting: bool,
}

/// The tabs of one profile: the strip entries, the shown tab and the tabs that need a title.
#[derive(Clone, Debug, PartialEq)]
pub struct PageTabs {
    pub entries: Vec<StripEntry>,
    pub active: String,
    pub needs_title: BTreeSet<String>,
    pub titles: HashMap<String, String>,
}

/// A tab of another window over this one (`beginExternalDrag`): how many tabs and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncomingTab {
    pub count: usize,
    pub at: [f32; 2],
}

/// What the strip reads: the stores of `state/tabs/topStrip`, `state/windows/profilePager`,
/// `state/windows/measuredWidths` and `state/drag/tabDrag`.
pub trait StripStore {
    fn profile_pages(&self) -> Vec<ProfilePage>;
    fn current_profile(&self) -> String;
    fn entries(&self, profile: &str) -> Vec<StripEntry>;
    fn active_tab(&self, profile: &str) -> String;
    /// The measured widths of the group and folder chips, and the tabs that need a title.
    fn tab_widths(&self, profile: &str, tight_names: bool) -> StripMeasures;
    fn needs_title(&self, profile: &str) -> BTreeSet<String>;
    /// The width of the window, when the launch case caps it.
    fn window_width(&self) -> Option<f32>;
    fn full_screen(&self) -> bool;
    fn incoming_tab(&self) -> Option<IncomingTab>;
    fn dragging_tab(&self) -> Option<String>;
}

/// The scroll of the strip as the scroll view last reported it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripScrollState {
    pub offset: f32,
    pub max: f32,
    pub viewport: f32,
    /// The window x of the viewport.
    pub left: f32,
    pub user_scroll_at: f64,
    pub own_scroll_until: f64,
}

/// `Hold` (`StripPage.tsx:29`): the fit that holds while the pointer stays after a close.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    pub widths: TabWidths,
    pub end: f32,
    pub tail_edge: Option<f32>,
    pub wide: Wide,
    pub needs_title: BTreeSet<String>,
    pub overflow: StripOverflow,
}

/// `last` (`StripPage.tsx:57`): the fit of the last view.
#[derive(Clone, Debug, PartialEq)]
pub struct LastFit {
    pub count: usize,
    pub page_width: f32,
    pub widths: TabWidths,
    pub overflow: StripOverflow,
    pub end: f32,
    pub last_slot: Option<String>,
    pub wide: Wide,
}

/// The placeholder provider of the strip.
#[derive(Clone, Debug)]
pub struct StripFixture {
    pub pages: Vec<ProfilePage>,
    pub current: String,
    pub tabs: HashMap<String, PageTabs>,
    pub width_cap: Option<f32>,
    /// The strip is hidden and the top-edge peek band shows it (`TopStripPeek`).
    pub hidden: bool,
    pub peek_open: bool,
    pub incoming: Option<IncomingTab>,
    pub drag: Option<DragState>,
    pub scroll: StripScrollState,
    pub pointer_in: bool,
    pub held: Option<Hold>,
    pub last: Option<LastFit>,
    pub tight_names: bool,
    /// What the placeholder did that a real store would do: reorders, hand-offs, drops.
    pub log: Vec<String>,
}

thread_local! {
    static FIXTURE: RefCell<StripFixture> = RefCell::new(strip_fixture(std::env::var("RIA_TOP_STRIP").ok().as_deref()));
}

/// The provider of this thread.
pub fn fixture() -> StripFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the provider of this thread.
pub fn update<T>(f: impl FnOnce(&mut StripFixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

const TITLES: [(&str, &str); 8] = [
    ("pin-mail", "Mail"),
    ("pin-cal", "Calendar"),
    ("t1", "Ardia — Start"),
    ("t2", "The Rust Programming Language"),
    ("t3", "Rune: a UI framework"),
    ("t4", "Pull requests · i098/ria"),
    ("t5", "Hacker News"),
    ("t6", "Weather in Lisbon"),
];

/// `strip_fixture`: one dock of two pins, one group of two tabs and six tabs, in a window of two profiles.
pub fn strip_fixture(case: Option<&str>) -> StripFixture {
    let group = "g-research";
    let entries = vec![
        StripEntry::Dock(StripDock {
            ids: vec!["pin-mail".into(), "pin-cal".into()],
            members: HashMap::new(),
        }),
        StripEntry::Member(StripMember::tab("t1", None)),
        StripEntry::Group(StripGroupEntry {
            id: group.into(),
            title: "Research".into(),
            collapsed: false,
            members: vec![
                StripMember::tab("t2", Some(group)),
                StripMember::tab("t3", Some(group)),
            ],
            member_tab_ids: None,
        }),
        StripEntry::Member(StripMember::tab("t4", None)),
        StripEntry::Member(StripMember::tab("t5", None)),
        StripEntry::Member(StripMember::tab("t6", None)),
    ];
    let titles: HashMap<String, String> = TITLES
        .iter()
        .map(|(id, t)| ((*id).to_owned(), (*t).to_owned()))
        .collect();
    let needs_title = ["t1", "t2", "t3", "t4", "t5", "t6"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let personal = PageTabs {
        entries,
        active: "t4".into(),
        needs_title,
        titles,
    };
    let work = PageTabs {
        entries: vec![StripEntry::Member(StripMember::tab("w1", None))],
        active: "w1".into(),
        needs_title: BTreeSet::from(["w1".to_owned()]),
        titles: HashMap::from([("w1".to_owned(), "Work inbox".to_owned())]),
    };
    let mut fixture = StripFixture {
        pages: vec![
            ProfilePage {
                id: "personal".into(),
                slot: 0.0,
                resting: false,
            },
            ProfilePage {
                id: "work".into(),
                slot: 1.0,
                resting: true,
            },
        ],
        current: "personal".into(),
        tabs: HashMap::from([("personal".to_owned(), personal), ("work".to_owned(), work)]),
        width_cap: None,
        hidden: false,
        peek_open: false,
        incoming: None,
        drag: None,
        scroll: StripScrollState::default(),
        pointer_in: false,
        held: None,
        last: None,
        tight_names: false,
        log: Vec::new(),
    };
    match case {
        Some("narrow") => fixture.width_cap = Some(560.0),
        Some("drag") => fixture.drag = Some(DragState::sample(false)),
        Some("lift") => fixture.drag = Some(DragState::sample(true)),
        Some("peek") => {
            fixture.hidden = true;
            fixture.peek_open = true;
        }
        Some("glow") => {
            fixture.incoming = Some(IncomingTab {
                count: 1,
                at: [400.0, 20.0],
            })
        }
        _ => {}
    }
    fixture
}

/// The width of a chip title in the small semibold font.
fn title_width(title: &str) -> f32 {
    let mut style = font(TypeSize::Small);
    style.weight = weight(WeightName::Semibold);
    measure(title, &[], style, None).0.ceil()
}

impl StripFixture {
    fn page(&self, profile: &str) -> Option<&PageTabs> {
        self.tabs.get(profile)
    }

    /// The title of a tab or a pin.
    pub fn title(&self, profile: &str, id: &str) -> String {
        self.page(profile)
            .and_then(|p| p.titles.get(id).cloned())
            .unwrap_or_else(|| id.to_owned())
    }

    /// The number of tabs of a page, the dock and the groups included (`StripPage.tsx:61`).
    pub fn tab_count(&self, profile: &str) -> usize {
        self.entries(profile)
            .iter()
            .map(|e| match e {
                StripEntry::Dock(_) => 0,
                StripEntry::Group(g) => g.members.iter().map(|m| m.tab_ids.len()).sum(),
                StripEntry::Member(m) => m.tab_ids.len(),
            })
            .sum()
    }

    /// `selectTab`: the shown tab of the current profile.
    pub fn select(&mut self, id: &str) {
        let current = self.current.clone();
        if let Some(p) = self.tabs.get_mut(&current) {
            p.active = id.to_owned();
        }
    }

    /// `closeTab`: the tab leaves its row or its group; a closed shown tab shows its neighbour.
    pub fn close(&mut self, id: &str) {
        let current = self.current.clone();
        let Some(p) = self.tabs.get_mut(&current) else {
            return;
        };
        let order: Vec<String> = p
            .entries
            .iter()
            .flat_map(|e| match e {
                StripEntry::Dock(_) => Vec::new(),
                StripEntry::Group(g) => g.members.iter().flat_map(|m| m.tab_ids.clone()).collect(),
                StripEntry::Member(m) => m.tab_ids.clone(),
            })
            .collect();
        p.entries.retain_mut(|e| match e {
            StripEntry::Dock(_) => true,
            StripEntry::Group(g) => {
                g.members.retain(|m| !m.tab_ids.iter().any(|t| t == id));
                !g.members.is_empty()
            }
            StripEntry::Member(m) => !m.tab_ids.iter().any(|t| t == id),
        });
        if p.active == id
            && let Some(at) = order.iter().position(|t| t == id)
        {
            let next = order
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|i| order.get(i)));
            if let Some(next) = next {
                p.active = next.clone();
            }
        }
        self.log.push(format!("Closed {id}"));
    }

    /// `dropTabsInSlot` (`topStrip.ts`): the row at top-level slot `from` moves to slot `to`.
    pub fn move_slot(&mut self, from: usize, to: usize) -> bool {
        let current = self.current.clone();
        let Some(p) = self.tabs.get_mut(&current) else {
            return false;
        };
        let dock = p
            .entries
            .iter()
            .position(|e| matches!(e, StripEntry::Dock(_)));
        let base = dock.map_or(0, |_| 1);
        let rows = p.entries.len() - base;
        if from == to || from >= rows || to >= rows {
            return false;
        }
        let row = p.entries.remove(base + from);
        p.entries.insert(base + to, row);
        self.log.push(format!("Moved slot {from} to {to}"));
        true
    }
}

impl StripStore for StripFixture {
    fn profile_pages(&self) -> Vec<ProfilePage> {
        self.pages.clone()
    }

    fn current_profile(&self) -> String {
        self.current.clone()
    }

    fn entries(&self, profile: &str) -> Vec<StripEntry> {
        self.page(profile)
            .map(|p| p.entries.clone())
            .unwrap_or_default()
    }

    fn active_tab(&self, profile: &str) -> String {
        self.page(profile)
            .map(|p| p.active.clone())
            .unwrap_or_default()
    }

    fn tab_widths(&self, profile: &str, tight_names: bool) -> StripMeasures {
        let mut measures = StripMeasures {
            needs_title: self.needs_title(profile),
            ..StripMeasures::default()
        };
        let cap = if tight_names {
            GROUP_TITLE_TIGHT
        } else {
            GROUP_TITLE_MAX
        };
        for e in self.entries(profile) {
            let StripEntry::Group(g) = e else { continue };
            let name = title_width(&g.title).min(cap);
            measures
                .group_chip
                .insert(g.id.clone(), GROUP_CHIP_PAD[0] + name + GROUP_CHIP_PAD[1]);
            for m in g.members.iter().filter(|m| m.kind == MemberKind::Folder) {
                let name = title_width(&self.title(profile, &m.id)).min(FOLDER_TITLE_MAX);
                let chip =
                    FOLDER_PAD[0] + STRIP_FOLDER_SIDE + FOLDER_TITLE_GAP + name + FOLDER_PAD[1];
                measures.folder_chip.insert(m.id.clone(), chip);
            }
        }
        measures
    }

    fn needs_title(&self, profile: &str) -> BTreeSet<String> {
        self.page(profile)
            .map(|p| p.needs_title.clone())
            .unwrap_or_default()
    }

    fn window_width(&self) -> Option<f32> {
        self.width_cap
    }

    fn full_screen(&self) -> bool {
        false
    }

    fn incoming_tab(&self) -> Option<IncomingTab> {
        self.incoming
    }

    fn dragging_tab(&self) -> Option<String> {
        self.drag.as_ref().map(|d| d.tab_id.clone())
    }
}
