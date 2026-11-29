// Ported from ardia apps/browser/src/state/sidebar/sidebarUi.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the sidebar Change Icon picker reads from stores that Ria does not have yet.
//!
//! - [`IconTargetSource`] stands in for `sidebarUi.iconPicker` (state/sidebar/sidebarUi), `useIconPickerCurrent`
//!   and `useIsPinnedRow` (state/sidebar/hooks), the live folder icons (state/live/store), `setIcon` and the row
//!   measure of `openIconPicker` (state/sidebar/actions), and the sidebar side and width (state/browser/hooks,
//!   state/sidebar/hooks).
//! - [`PlaceholderTargets`] keeps the icons of [`placeholder_icon_targets`] in memory, so a choice shows at the
//!   next open.
//!
//! Changes from Ardia: the target is `ria_state::sidebar::StateIconPicker`, the Rust type of
//! `sidebarUi.iconPicker`. `RIA_ICON_PICKER_TARGET` (a target id) and `RIA_ICON_PICKER_SIDE` (`right`) choose the
//! target and the side of the first open, so each state can be opened with `RIA_OPEN=sidebar-icon-picker`.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use ria_state::shared::custom_icon::symbol_icon;
use ria_state::sidebar::{Anchor, StateIconPicker, StateIconPickerKind};

use crate::icon_picker::source::PickerSymbol;
use crate::ui::theme::layout;

/// The target of the picker: a tab, a group or a live folder, with its window and anchor (`sidebarUi.ts:13`).
pub type IconTarget = StateIconPicker;

/// The placeholder window: the only window of the Rune shell.
pub const PLACEHOLDER_WINDOW: &str = "w1";

/// `NO_ROW_ICON` (`state/pins/rowIcons.ts:6`): the icon of a pinned row that shows only its title.
pub fn no_row_icon() -> String {
    symbol_icon("ardia:no-icon")
}

/// `NO_GROUP_ICON` (`state/groups/groupIcons.ts:3`): the icon a group draws when it has none of its own.
pub fn no_group_icon() -> String {
    symbol_icon("square.stack.fill")
}

/// `hasOwnGroupIcon` (`state/groups/groupIcons.ts:4`).
pub fn has_own_group_icon(icon: Option<&str>) -> bool {
    icon.is_some_and(|icon| icon != no_group_icon())
}

/// The folder id of a live target id `<source>|<folder>` (`IconPicker.tsx:40`, `actions.ts:116`).
pub fn live_folder_id(id: &str) -> &str {
    id.split('|').nth(1).unwrap_or("")
}

/// The data and the writes of the picker. A store replaces [`PlaceholderTargets`] with its own implementation.
pub trait IconTargetSource {
    /// `sidebarUi.iconPicker`: the open picker, of any window.
    fn picker(&self) -> Option<IconTarget>;
    /// `setSidebarUi({ iconPicker })`.
    fn set_picker(&mut self, picker: Option<IconTarget>);
    /// `useIconPickerCurrent` with the live folder icon (`IconPicker.tsx:40-41`, `hooks.ts:41-42`): the stored icon
    /// of the target, before the group rule of [`has_own_group_icon`].
    fn current_icon(&self, target: &IconTarget) -> Option<String>;
    /// `useIsPinnedRow` (`hooks.ts:51`): a tab that shows as a pinned row.
    fn is_pinned_row(&self, target: &IconTarget) -> bool;
    /// `setIcon` (`actions.ts:115-120`): `None` resets the icon.
    fn set_icon(&mut self, target: &IconTarget, icon: Option<String>);
    /// `measureRow` (`actions.ts:111`): the frame of the target's row in the window, when it shows.
    fn anchor_of(&self, window: &str, id: &str) -> Option<Anchor>;
    /// `useSidebarSide` (`state/browser/hooks`).
    fn sidebar_side(&self, window: &str) -> SidebarSide;
    /// `useSidebarWidth` (`state/sidebar/hooks`).
    fn sidebar_width(&self, window: &str) -> f32;
}

fn anchor(x: f64, y: f64, width: f64, height: f64) -> Anchor {
    Anchor {
        x: Number(x),
        y: Number(y),
        width: Number(width),
        height: Number(height),
    }
}

fn target(kind: StateIconPickerKind, id: &str, y: f64) -> IconTarget {
    IconTarget {
        kind,
        id: id.into(),
        window_id: PLACEHOLDER_WINDOW.into(),
        anchor: Some(anchor(40.0, y, 240.0, 36.0)),
    }
}

/// The first target: a tab with the custom icon `star`, its row at (40, 220, 240, 36), in a left sidebar.
pub fn placeholder_icon_target() -> IconTarget {
    target(StateIconPickerKind::Tab, "t1", 220.0)
}

/// Every placeholder target: the tab of [`placeholder_icon_target`], a group with no own icon, a pinned tab with
/// the text-only icon, and a live folder with a bolt icon.
pub fn placeholder_icon_targets() -> Vec<IconTarget> {
    vec![
        placeholder_icon_target(),
        target(StateIconPickerKind::Group, "g1", 256.0),
        target(StateIconPickerKind::Tab, "t2", 120.0),
        target(StateIconPickerKind::Live, "github|f1", 292.0),
    ]
}

/// `SYMBOLS` (`IconPicker.tsx:12-20`): the 78 symbols of the Symbols tab, from `star` to `person.2`.
pub fn placeholder_symbols() -> Vec<PickerSymbol> {
    const NAMES: [&str; 78] = [
        "star",
        "heart",
        "bookmark",
        "flag",
        "pin",
        "bolt",
        "flame",
        "leaf",
        "globe",
        "house",
        "briefcase",
        "cart",
        "bag",
        "creditcard",
        "dollarsign.circle",
        "chart.bar",
        "chart.line.uptrend.xyaxis",
        "calendar",
        "clock",
        "alarm",
        "envelope",
        "bubble.left",
        "phone",
        "video",
        "music.note",
        "headphones",
        "gamecontroller",
        "paintbrush",
        "camera",
        "film",
        "tv",
        "airplane",
        "map",
        "car",
        "fork.knife",
        "cup.and.saucer",
        "figure.run",
        "sportscourt",
        "pawprint",
        "tree",
        "sun.max",
        "moon",
        "cloud",
        "snowflake",
        "sparkles",
        "gift",
        "trophy",
        "target",
        "brain",
        "eye",
        "laptopcomputer",
        "desktopcomputer",
        "keyboard",
        "hammer",
        "wrench.and.screwdriver",
        "gearshape",
        "testtube.2",
        "ant",
        "lock",
        "key",
        "puzzlepiece",
        "shippingbox",
        "folder",
        "archivebox",
        "newspaper",
        "link",
        "magnifyingglass",
        "safari",
        "tag",
        "lightbulb",
        "questionmark.circle",
        "exclamationmark.triangle",
        "book",
        "graduationcap",
        "doc.text",
        "list.bullet",
        "checkmark.circle",
        "person.2",
    ];
    NAMES
        .iter()
        .map(|name| PickerSymbol {
            name: (*name).into(),
            title: None,
        })
        .collect()
}

/// The targets and their icons in memory.
pub struct PlaceholderTargets {
    picker: Option<IconTarget>,
    /// The icon of each tab and group by id, and of each live folder by folder id.
    icons: HashMap<(StateIconPickerKind, String), String>,
    pinned_rows: Vec<String>,
    side: SidebarSide,
}

impl Default for PlaceholderTargets {
    fn default() -> Self {
        let first = std::env::var("RIA_ICON_PICKER_TARGET").ok();
        let picker = placeholder_icon_targets()
            .into_iter()
            .find(|t| first.as_deref().is_some_and(|id| id == t.id))
            .unwrap_or_else(placeholder_icon_target);
        let side = match std::env::var("RIA_ICON_PICKER_SIDE").as_deref() {
            Ok("right") => SidebarSide::Right,
            _ => SidebarSide::Left,
        };
        let icons = [
            (StateIconPickerKind::Tab, "t1", symbol_icon("star")),
            (StateIconPickerKind::Group, "g1", no_group_icon()),
            (StateIconPickerKind::Tab, "t2", no_row_icon()),
            (StateIconPickerKind::Live, "f1", symbol_icon("bolt")),
        ]
        .into_iter()
        .map(|(kind, id, icon)| ((kind, id.to_owned()), icon))
        .collect();
        PlaceholderTargets {
            picker: Some(picker),
            icons,
            pinned_rows: vec!["t2".into()],
            side,
        }
    }
}

impl PlaceholderTargets {
    fn key(target: &IconTarget) -> (StateIconPickerKind, String) {
        let id = match target.kind {
            StateIconPickerKind::Live => live_folder_id(&target.id),
            _ => &target.id,
        };
        (target.kind, id.to_owned())
    }
}

impl IconTargetSource for PlaceholderTargets {
    fn picker(&self) -> Option<IconTarget> {
        self.picker.clone()
    }

    fn set_picker(&mut self, picker: Option<IconTarget>) {
        self.picker = picker;
    }

    fn current_icon(&self, target: &IconTarget) -> Option<String> {
        self.icons.get(&Self::key(target)).cloned()
    }

    fn is_pinned_row(&self, target: &IconTarget) -> bool {
        target.kind == StateIconPickerKind::Tab && self.pinned_rows.contains(&target.id)
    }

    fn set_icon(&mut self, target: &IconTarget, icon: Option<String>) {
        let key = Self::key(target);
        match icon {
            Some(icon) => self.icons.insert(key, icon),
            None => self.icons.remove(&key),
        };
    }

    fn anchor_of(&self, window: &str, id: &str) -> Option<Anchor> {
        placeholder_icon_targets()
            .into_iter()
            .find(|t| t.window_id == window && t.id == id)
            .and_then(|t| t.anchor)
    }

    fn sidebar_side(&self, _window: &str) -> SidebarSide {
        self.side
    }

    fn sidebar_width(&self, _window: &str) -> f32 {
        layout::sidebar_width()
    }
}

thread_local! {
    static SOURCE: RefCell<Box<dyn IconTargetSource>> = RefCell::new(Box::new(PlaceholderTargets::default()));
}

/// Run `f` on the source of this thread.
pub fn with_source<T>(f: impl FnOnce(&mut dyn IconTargetSource) -> T) -> T {
    SOURCE.with(|source| f(source.borrow_mut().as_mut()))
}

/// Put a store in place of the placeholder.
pub fn set_source(source: Box<dyn IconTargetSource>) {
    SOURCE.with(|slot| *slot.borrow_mut() = source);
}
