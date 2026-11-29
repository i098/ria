// Ported from ardia apps/browser/src/state/browser/types.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The facts that the group chips read (`GroupStore`): the groups of the strip (`TabGroup` of `types.ts`), their
//! members, the active tab and the measures of the members.
//!
//! Changes from Ardia:
//! - Ardia reads each fact through its own hook (`useGroup`, `useGroupCloseControl`, `useIsActiveTab`, `useTab`,
//!   the measures of `stripGroups.ts`). [`GroupStore`] names them in one trait, so a later `ria-state` tab groups
//!   and split module replaces the placeholder store of [`super::placeholder_group`] without a change in a view.
//! - The close control of a group (`closeControl.ts:12-13`) is a field of the group, [`CloseMode`].
//! - The interaction state of the strip (hover, member drag, a frozen glide frame) is [`GroupsUi`]; Ardia keeps it
//!   in refs and in `reachableHover.ts`.

pub use crate::sidebar::kit::tokens::GroupColor;
pub use crate::tabstrip::surface::state::{MemberKind, StripMember};

/// The close control of a group (`groupCloseControl`, `closeControl.ts:36-40`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseMode {
    /// `CLOSE_GROUP`: the group closes; the button is `xmark.square`.
    Close,
    /// `UNLOAD_GROUP`: the open pages of a pinned group unload, and its tabs tuck away; the button is `minus.square`.
    Unload,
}

impl CloseMode {
    pub fn icon(self) -> &'static str {
        match self {
            CloseMode::Close => "xmark.square",
            CloseMode::Unload => "minus.square",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            CloseMode::Close => "Close Group",
            CloseMode::Unload => "Unload Tabs",
        }
    }
}

/// A tab group (`TabGroup`, `types.ts:106-120`) as the strip draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub color: Option<GroupColor>,
    /// The custom icon of the group, as the store keeps it; `None` draws the folder.
    pub icon: Option<String>,
    pub collapsed: bool,
    /// `None` when the group shows no close button.
    pub close: Option<CloseMode>,
    /// The count of tabs in the group, which names a group without a name.
    pub tab_count: usize,
}

impl Group {
    /// The name the header draws: the group name, or the count of its tabs (`StripGroup.tsx:191`).
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let unit = if self.tab_count == 1 { "Tab" } else { "Tabs" };
        format!("{} {unit}", self.tab_count)
    }
}

/// A tab as a member chip draws it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct GroupTab {
    pub id: String,
    pub title: String,
    pub url: String,
}

/// What the group chips read.
pub trait GroupStore {
    /// The groups of the strip, in order.
    fn groups(&self) -> Vec<Group>;
    /// The members of a group, in order.
    fn members(&self, group: &str) -> Vec<StripMember>;
    /// The shown tab of the window.
    fn active_tab(&self) -> String;
    /// The panes of a split member.
    fn split_tab_ids(&self, member: &str) -> Vec<String>;
    /// The width of each pane of a split member.
    fn pane_widths(&self, member: &str) -> Vec<f32>;
    /// The width of a member, from the fit of the strip.
    fn width(&self, member: &str) -> f32;
    /// The left of the slot of a group in the strip row.
    fn left(&self, group: &str) -> f32;
    /// The cap of the group name: `GROUP_TITLE_MAX`, or `GROUP_TITLE_TIGHT` when the strip is tight.
    fn cap(&self, group: &str) -> f32;
    /// The tabs of a group that the overflow moved to the open tabs menu.
    fn overflow(&self, group: &str) -> usize;
    fn tab(&self, id: &str) -> Option<GroupTab>;
}

/// A drag of a member inside its group.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberDrag {
    pub group: String,
    pub from: usize,
    pub dx: f32,
    pub started: bool,
}

/// The interaction state of the group chips.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupsUi {
    /// The header or folder chip under the pointer (`useChipHovered`).
    pub hover: Option<String>,
    pub drag: Option<MemberDrag>,
    /// A group drawn frozen at progress `t` of its glide, for a still frame of the toggle.
    pub frame: Option<(String, f32)>,
}
