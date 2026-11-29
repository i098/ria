// Ria original, no Ardia source.

//! The groups that `RIA_OPEN=tab-strip-groups` opens with: the expanded group "Trip" with a split member, the
//! collapsed group "Work", and the expanded group "Reading" with a folder member and three tabs in the overflow.
//! [`with_groups`] holds them for the thread. `RIA_TAB_STRIP_GROUPS=mid` freezes "Trip" halfway through its
//! collapse, for a still frame of the glide.

use std::cell::RefCell;
use std::collections::HashMap;

use super::state::{
    CloseMode, Group, GroupColor, GroupStore, GroupTab, GroupsUi, MemberKind, StripMember,
};
use crate::tabstrip::surface::layout::{GROUP_MARGIN_LEFT, GROUP_MARGIN_RIGHT};
use crate::tabstrip::surface::tokens::{GAP, GROUP_TITLE_MAX};

/// The placeholder store: the groups with their members, the tabs, the measures and the active tab.
#[derive(Clone, Debug, Default)]
pub struct PlaceholderGroups {
    pub groups: Vec<(Group, Vec<StripMember>)>,
    pub tabs: HashMap<String, GroupTab>,
    pub widths: HashMap<String, f32>,
    pub panes: HashMap<String, Vec<f32>>,
    pub overflow: HashMap<String, usize>,
    pub active: String,
    pub ui: GroupsUi,
    /// What the placeholder did that a real store would do.
    pub log: Vec<String>,
}

impl PlaceholderGroups {
    fn group_mut(&mut self, id: &str) -> Option<&mut (Group, Vec<StripMember>)> {
        self.groups.iter_mut().find(|(g, _)| g.id == id)
    }

    /// `updateGroup(id, { collapsed })`: a press on the header folds or unfolds the group.
    pub fn toggle(&mut self, id: &str) {
        if let Some((g, _)) = self.group_mut(id) {
            g.collapsed = !g.collapsed;
        }
        if self.ui.frame.as_ref().is_some_and(|(f, _)| f == id) {
            self.ui.frame = None;
        }
    }

    /// `selectTab`: a press on a member shows its tab.
    pub fn select(&mut self, tab: &str) {
        if self.tabs.contains_key(tab) {
            self.active = tab.to_owned();
        }
    }

    /// `pressGroupClose`: a closed group leaves the strip; an unloaded group folds away.
    pub fn close_group(&mut self, id: &str) {
        let Some(mode) = self.group_mut(id).and_then(|(g, _)| g.close) else {
            return;
        };
        match mode {
            CloseMode::Close => self.groups.retain(|(g, _)| g.id != id),
            CloseMode::Unload => {
                if let Some((g, _)) = self.group_mut(id) {
                    g.collapsed = true;
                }
            }
        }
        self.log.push(format!("{} {id}", mode.tooltip()));
    }

    /// `moveInGroup`: the member at `from` lands at `to` in its group.
    pub fn move_member(&mut self, id: &str, from: usize, to: usize) {
        if let Some((_, members)) = self.group_mut(id)
            && from < members.len()
            && to < members.len()
            && from != to
        {
            let m = members.remove(from);
            members.insert(to, m);
        }
    }
}

impl GroupStore for PlaceholderGroups {
    fn groups(&self) -> Vec<Group> {
        self.groups.iter().map(|(g, _)| g.clone()).collect()
    }

    fn members(&self, group: &str) -> Vec<StripMember> {
        self.groups
            .iter()
            .find(|(g, _)| g.id == group)
            .map(|(_, m)| m.clone())
            .unwrap_or_default()
    }

    fn active_tab(&self) -> String {
        self.active.clone()
    }

    fn split_tab_ids(&self, member: &str) -> Vec<String> {
        self.groups
            .iter()
            .flat_map(|(_, m)| m)
            .find(|m| m.id == member && m.kind == MemberKind::Split)
            .map(|m| m.tab_ids.clone())
            .unwrap_or_default()
    }

    fn pane_widths(&self, member: &str) -> Vec<f32> {
        self.panes.get(member).cloned().unwrap_or_default()
    }

    fn width(&self, member: &str) -> f32 {
        self.widths.get(member).copied().unwrap_or(120.0)
    }

    /// The groups sit one after another from the leading pad, each `GROUP_MARGIN_LEFT + box + GROUP_MARGIN_RIGHT`
    /// wide; the box is measured by its view, so the placeholder counts the members at their widths.
    fn left(&self, group: &str) -> f32 {
        let mut x = 0.0;
        for (g, members) in &self.groups {
            x += GROUP_MARGIN_LEFT;
            if g.id == group {
                return x;
            }
            let shown: f32 = members.iter().map(|m| self.width(&m.id) + GAP).sum();
            x += shown + GROUP_MARGIN_RIGHT + GAP;
        }
        x
    }

    fn cap(&self, _group: &str) -> f32 {
        GROUP_TITLE_MAX
    }

    fn overflow(&self, group: &str) -> usize {
        self.overflow.get(group).copied().unwrap_or(0)
    }

    fn tab(&self, id: &str) -> Option<GroupTab> {
        self.tabs.get(id).cloned()
    }
}

fn member(kind: MemberKind, id: &str, tabs: &[&str], group: &str) -> StripMember {
    StripMember {
        kind,
        id: id.into(),
        tab_ids: tabs.iter().map(|t| (*t).to_owned()).collect(),
        group: Some(group.into()),
    }
}

const TABS: [(&str, &str, &str); 10] = [
    (
        "flights",
        "Flights to Lisbon",
        "https://flights.example.com",
    ),
    (
        "hotel",
        "Hotels in Alfama",
        "https://stay.example.com/alfama",
    ),
    ("map", "Lisbon map", "https://maps.example.com/lisbon"),
    ("notes", "Trip notes", "https://notes.example.com/trip"),
    (
        "pr",
        "Pull requests · i098/ria",
        "https://github.com/i098/ria/pulls",
    ),
    (
        "ci",
        "Actions · i098/ria",
        "https://github.com/i098/ria/actions",
    ),
    (
        "rune",
        "Rune: a UI framework",
        "https://github.com/anomalyco/rune",
    ),
    (
        "book",
        "The Rust Programming Language",
        "https://doc.rust-lang.org/book",
    ),
    (
        "paper",
        "Attention Is All You Need",
        "https://arxiv.org/abs/1706.03762",
    ),
    (
        "essay",
        "Worse is better",
        "https://dreamsongs.com/WorseIsBetter.html",
    ),
];

/// The three groups of the placeholder strip.
pub fn placeholder_groups(case: Option<&str>) -> PlaceholderGroups {
    let group =
        |id: &str, name: &str, color, icon: Option<&str>, collapsed, close, tab_count| Group {
            id: id.into(),
            name: name.into(),
            color,
            icon: icon.map(str::to_owned),
            collapsed,
            close,
            tab_count,
        };
    let groups = vec![
        (
            group(
                "trip",
                "Trip",
                Some(GroupColor::Blue),
                None,
                false,
                Some(CloseMode::Close),
                4,
            ),
            vec![
                member(MemberKind::Tab, "flights", &["flights"], "trip"),
                member(MemberKind::Tab, "hotel", &["hotel"], "trip"),
                member(MemberKind::Split, "split-map", &["map", "notes"], "trip"),
            ],
        ),
        (
            group(
                "work",
                "Work",
                None,
                Some("symbol:briefcase"),
                true,
                Some(CloseMode::Unload),
                2,
            ),
            vec![
                member(MemberKind::Tab, "pr", &["pr"], "work"),
                member(MemberKind::Tab, "ci", &["ci"], "work"),
            ],
        ),
        (
            group(
                "reading",
                "",
                Some(GroupColor::Purple),
                None,
                false,
                None,
                6,
            ),
            vec![
                member(MemberKind::Tab, "rune", &["rune"], "reading"),
                member(MemberKind::Folder, "papers", &["paper", "essay"], "reading"),
            ],
        ),
    ];
    let tabs = TABS
        .iter()
        .map(|(id, title, url)| {
            let tab = GroupTab {
                id: (*id).into(),
                title: (*title).into(),
                url: (*url).into(),
            };
            ((*id).to_owned(), tab)
        })
        .chain([(
            "papers".to_owned(),
            GroupTab {
                id: "papers".into(),
                title: "Papers".into(),
                url: String::new(),
            },
        )])
        .collect();
    let widths = [
        ("flights", 150.0),
        ("hotel", 173.0),
        ("split-map", 210.0),
        ("pr", 160.0),
        ("ci", 150.0),
        ("rune", 150.0),
        ("papers", 92.0),
    ]
    .into_iter()
    .map(|(id, w)| (id.to_owned(), w))
    .collect();
    let mut store = PlaceholderGroups {
        groups,
        tabs,
        widths,
        panes: HashMap::from([("split-map".to_owned(), vec![120.0, 90.0])]),
        overflow: HashMap::from([("reading".to_owned(), 3)]),
        active: "hotel".into(),
        ..PlaceholderGroups::default()
    };
    if case == Some("mid") {
        if let Some((g, _)) = store.group_mut("trip") {
            g.collapsed = true;
        }
        store.active = "pr".into();
        store.ui.frame = Some(("trip".into(), 0.3));
    }
    store
}

thread_local! {
    static GROUPS: RefCell<PlaceholderGroups> =
        RefCell::new(placeholder_groups(std::env::var("RIA_TAB_STRIP_GROUPS").ok().as_deref()));
}

/// Run `f` on the store of this thread.
pub fn with_groups<T>(f: impl FnOnce(&mut PlaceholderGroups) -> T) -> T {
    GROUPS.with(|g| f(&mut g.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_group_removes_it_and_unloading_folds_it() {
        let mut s = placeholder_groups(None);
        s.close_group("trip");
        assert!(s.groups().iter().all(|g| g.id != "trip"));
        s.toggle("work");
        s.close_group("work");
        assert!(s.groups().iter().any(|g| g.id == "work" && g.collapsed));
        s.close_group("reading");
        assert_eq!(s.groups().len(), 2);
    }

    #[test]
    fn a_member_moves_inside_its_group() {
        let mut s = placeholder_groups(None);
        s.move_member("trip", 0, 2);
        let ids: Vec<String> = s.members("trip").into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["hotel", "split-map", "flights"]);
    }
}
