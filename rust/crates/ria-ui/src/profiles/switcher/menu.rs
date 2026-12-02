// Ported from ardia apps/browser/src/components/profiles/profileMenu.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports state/profiles/profileMenu.ts:14-44, :53-79, state/browser/actions.ts:263-289 (`openProfileMenu`)
// and state/app/menuSections.ts:9-16.

//! The two profile menus: the item menu of one profile (secondary click on a mark or on the indicator) and the
//! switch menu of the window (the indicator, or ⇧⌘M).
//!
//! Changes from Ardia:
//! - The menus are a plain list of [`MenuEntry`]; [`popup_menu`] hands them to Rune's native popup menu.
//! - Rune's `PopupItem` has no swatch and no Option-key alternate. The swatches stay in the model, and an alternate
//!   item ("Name ↗", open in a new window) is left out of the native menu, so the alternate is reachable only from
//!   the model.
//! - A choice comes back as the item id; [`ProfileChoice::parse`] and [`SwitchChoice::parse`] turn it back into the
//!   action, as `chooseFromMenu` turns its `value#N` ids back into values.

use rune::{Color, PopupItem, PopupMenu, Shortcut};

use crate::ui::theme::tokens::profile_color_spec;
use crate::ui::theme::{PROFILE_COLORS, ProfileColor};

/// One row of a menu (`MenuItem` of `platform/menus`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub id: String,
    pub title: String,
    pub symbol: Option<&'static str>,
    pub swatch: Option<Color>,
    pub checked: bool,
    pub enabled: bool,
    /// A shortcut in Rune's accelerator form, for example `"mod+ctrl+1"`.
    pub shortcut: Option<String>,
    /// Shown in place of the item before it while Option is held.
    pub alternate: bool,
    pub children: Vec<MenuEntry>,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> MenuItem {
        MenuItem {
            id: id.into(),
            title: title.into(),
            symbol: None,
            swatch: None,
            checked: false,
            enabled: true,
            shortcut: None,
            alternate: false,
            children: Vec::new(),
        }
    }

    fn symbol(mut self, symbol: &'static str) -> MenuItem {
        self.symbol = Some(symbol);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
}

impl MenuEntry {
    pub fn item(&self) -> Option<&MenuItem> {
        match self {
            MenuEntry::Item(item) => Some(item),
            MenuEntry::Separator => None,
        }
    }
}

/// `menuSections` (`menuSections.ts:9-16`): the shown items of each section, with a separator between two sections
/// that show anything.
pub fn menu_sections(sections: Vec<Vec<Option<MenuItem>>>) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for section in sections {
        let items: Vec<MenuItem> = section.into_iter().flatten().collect();
        if items.is_empty() {
            continue;
        }
        if !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        entries.extend(items.into_iter().map(MenuEntry::Item));
    }
    entries
}

/// `ProfileMenuPlace` (`profileMenu.ts:14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPlace {
    Sidebar,
    Settings,
}

/// `ProfileMenuState` (`profileMenu.ts:18-26`).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileMenuState {
    pub place: MenuPlace,
    pub has_icon: bool,
    pub color: Option<ProfileColor>,
    pub is_default: bool,
    pub only: bool,
    /// `None` when no other profile shares top apps, so the item does not show.
    pub shares_top_apps: Option<bool>,
}

const COLOR_ID: &str = "color:";

/// `profileMenuItems` (`profileMenu.ts:28-44`), with the colours of `PROFILE_COLORS` (`profileMenu.ts:6`).
pub fn profile_menu_items(state: &ProfileMenuState) -> Vec<MenuEntry> {
    let colors = PROFILE_COLORS
        .iter()
        .enumerate()
        .map(|(i, &color)| {
            let spec = profile_color_spec(color);
            let mut item = MenuItem::new(format!("{COLOR_ID}{i}"), spec.name);
            item.swatch = Some(spec.swatch);
            item.checked = state.color == Some(color);
            MenuEntry::Item(item)
        })
        .collect();
    let mut color = MenuItem::new("color", "Color").symbol("paintpalette");
    color.children = colors;
    let top_apps = state.shares_top_apps.map(|on| {
        let mut item = MenuItem::new("topApps", "Share Top Apps").symbol("square.grid.2x2");
        item.checked = on;
        item
    });
    let place = match state.place {
        MenuPlace::Sidebar => vec![Some(
            MenuItem::new("settings", "Profile Settings…").symbol("gearshape"),
        )],
        MenuPlace::Settings => {
            let mut default = MenuItem::new("default", "Make Default Profile").symbol("star");
            default.enabled = !state.is_default;
            vec![
                Some(MenuItem::new("details", "Show Profile Details").symbol("info.circle")),
                Some(default),
            ]
        }
    };
    let mut delete = MenuItem::new("delete", "Delete Profile…").symbol("trash");
    delete.enabled = !state.only;
    let icon_title = if state.has_icon {
        "Change Icon…"
    } else {
        "Add Icon…"
    };
    menu_sections(vec![
        vec![
            Some(MenuItem::new("rename", "Rename…").symbol("pencil")),
            Some(MenuItem::new("icon", icon_title).symbol("photo")),
            Some(color),
        ],
        vec![top_apps],
        place,
        vec![Some(delete)],
    ])
}

/// A choice of the profile item menu (`showProfileMenu`, `profileMenu.ts:70-78`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileChoice {
    Rename,
    Icon,
    Color(ProfileColor),
    TopApps,
    Settings,
    Details,
    Default,
    Delete,
}

impl ProfileChoice {
    pub fn parse(id: &str) -> Option<ProfileChoice> {
        if let Some(i) = id.strip_prefix(COLOR_ID) {
            return PROFILE_COLORS
                .get(i.parse::<usize>().ok()?)
                .copied()
                .map(ProfileChoice::Color);
        }
        Some(match id {
            "rename" => ProfileChoice::Rename,
            "icon" => ProfileChoice::Icon,
            "topApps" => ProfileChoice::TopApps,
            "settings" => ProfileChoice::Settings,
            "details" => ProfileChoice::Details,
            "default" => ProfileChoice::Default,
            "delete" => ProfileChoice::Delete,
            _ => return None,
        })
    }
}

/// One profile of the switch menu.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchProfile {
    pub id: String,
    pub name: String,
    pub swatch: Color,
    /// `menuShortcut("switchProfile:<id>")`.
    pub shortcut: Option<String>,
    /// `menuCommandAlternate("switchProfile:<id>")`: the shortcut that opens the profile in a new window.
    pub alternate: Option<String>,
}

const SWITCH_ID: &str = "switch:";
const WINDOW_ID: &str = "window:";

/// The items of `openProfileMenu` (`actions.ts:263-279`): the profiles in stored order with their accent, a check
/// on the window's profile and their shortcut, each followed by its new-window alternate when there is one; then
/// New Profile and Edit Profiles.
pub fn switch_menu_items(profiles: &[SwitchProfile], current: &str) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = Vec::new();
    for profile in profiles {
        let mut item = MenuItem::new(format!("{SWITCH_ID}{}", profile.id), profile.name.clone());
        item.swatch = Some(profile.swatch);
        item.checked = profile.id == current;
        item.shortcut = profile.shortcut.clone();
        entries.push(MenuEntry::Item(item));
        if let Some(keys) = &profile.alternate {
            let mut alternate = MenuItem::new(
                format!("{WINDOW_ID}{}", profile.id),
                format!("{} ↗", profile.name),
            );
            alternate.swatch = Some(profile.swatch);
            alternate.shortcut = Some(keys.clone());
            alternate.alternate = true;
            entries.push(MenuEntry::Item(alternate));
        }
    }
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Item(
        MenuItem::new("new", "New Profile").symbol("plus"),
    ));
    entries.push(MenuEntry::Item(
        MenuItem::new("edit", "Edit Profiles…").symbol("pencil"),
    ));
    entries
}

/// A choice of the switch menu (`actions.ts:280-288`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchChoice {
    Switch(String),
    Window(String),
    New,
    Edit,
}

impl SwitchChoice {
    pub fn parse(id: &str) -> Option<SwitchChoice> {
        if let Some(profile) = id.strip_prefix(SWITCH_ID) {
            return Some(SwitchChoice::Switch(profile.to_owned()));
        }
        if let Some(profile) = id.strip_prefix(WINDOW_ID) {
            return Some(SwitchChoice::Window(profile.to_owned()));
        }
        match id {
            "new" => Some(SwitchChoice::New),
            "edit" => Some(SwitchChoice::Edit),
            _ => None,
        }
    }
}

/// The native menu of `entries`.
// shortcut: Rune's popup has no Option-key alternates, so alternate items are left out; show them when it does.
pub fn popup_menu(entries: &[MenuEntry]) -> PopupMenu {
    entries
        .iter()
        .fold(PopupMenu::new(), |menu, entry| match entry {
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Item(item) if item.alternate => menu,
            MenuEntry::Item(item) if !item.children.is_empty() => {
                menu.submenu_enabled(item.title.clone(), popup_menu(&item.children), item.enabled)
            }
            MenuEntry::Item(item) => {
                let mut row = PopupItem::new(item.id.clone(), item.title.clone())
                    .enabled(item.enabled)
                    .checked(item.checked);
                if let Some(symbol) = item.symbol {
                    row = row.symbol(symbol);
                }
                if let Some(keys) = item
                    .shortcut
                    .as_deref()
                    .and_then(|keys| keys.parse::<Shortcut>().ok())
                {
                    row = row.key_equivalent(keys);
                }
                menu.item(row)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(entries: &[MenuEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|e| e.item().map_or("-", |i| i.id.as_str()))
            .collect()
    }

    fn state(place: MenuPlace) -> ProfileMenuState {
        ProfileMenuState {
            place,
            has_icon: false,
            color: Some(ProfileColor::Blue),
            is_default: true,
            only: false,
            shares_top_apps: None,
        }
    }

    #[test]
    fn the_item_menu_follows_its_place_and_state() {
        let sidebar = profile_menu_items(&state(MenuPlace::Sidebar));
        assert_eq!(
            ids(&sidebar),
            ["rename", "icon", "color", "-", "settings", "-", "delete"]
        );
        assert_eq!(sidebar[1].item().unwrap().title, "Add Icon…");
        let colors = &sidebar[2].item().unwrap().children;
        assert_eq!(colors.len(), PROFILE_COLORS.len());
        let checked: Vec<_> = colors
            .iter()
            .filter_map(MenuEntry::item)
            .filter(|c| c.checked)
            .collect();
        assert_eq!(checked.len(), 1);
        assert_eq!(
            ProfileChoice::parse(&checked[0].id),
            Some(ProfileChoice::Color(ProfileColor::Blue))
        );

        let mut only = state(MenuPlace::Settings);
        only.only = true;
        only.has_icon = true;
        only.shares_top_apps = Some(true);
        let settings = profile_menu_items(&only);
        assert_eq!(
            ids(&settings),
            [
                "rename", "icon", "color", "-", "topApps", "-", "details", "default", "-", "delete"
            ]
        );
        assert_eq!(settings[1].item().unwrap().title, "Change Icon…");
        assert!(settings[4].item().unwrap().checked);
        assert!(!settings[7].item().unwrap().enabled, "already the default");
        assert!(!settings[9].item().unwrap().enabled, "the only profile");
    }

    #[test]
    fn the_switch_menu_lists_profiles_with_their_alternates() {
        let profiles = [
            SwitchProfile {
                id: "home".into(),
                name: "Home".into(),
                swatch: Color::WHITE,
                shortcut: Some("mod+ctrl+1".into()),
                alternate: Some("mod+ctrl+alt+1".into()),
            },
            SwitchProfile {
                id: "work".into(),
                name: "Work".into(),
                swatch: Color::BLACK,
                shortcut: None,
                alternate: None,
            },
        ];
        let items = switch_menu_items(&profiles, "work");
        assert_eq!(
            ids(&items),
            [
                "switch:home",
                "window:home",
                "switch:work",
                "-",
                "new",
                "edit"
            ]
        );
        assert!(items[2].item().unwrap().checked && !items[0].item().unwrap().checked);
        assert_eq!(items[1].item().unwrap().title, "Home ↗");
        assert_eq!(
            SwitchChoice::parse("window:home"),
            Some(SwitchChoice::Window("home".into()))
        );
        assert_eq!(SwitchChoice::parse("edit"), Some(SwitchChoice::Edit));
        // The native menu drops the alternate and keeps the parsed shortcut.
        let native = popup_menu(&items);
        assert_eq!(
            native,
            popup_menu(&[
                items[0].clone(),
                items[2].clone(),
                MenuEntry::Separator,
                items[4].clone(),
                items[5].clone()
            ])
        );
        assert!("mod+ctrl+alt+1".parse::<Shortcut>().is_ok());
    }

    #[test]
    fn sections_drop_empty_ones_without_doubling_separators() {
        let a = || Some(MenuItem::new("a", "A"));
        assert_eq!(
            ids(&menu_sections(vec![
                vec![None],
                vec![a()],
                vec![],
                vec![a()]
            ])),
            ["a", "-", "a"]
        );
    }
}
