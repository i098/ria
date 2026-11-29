// Ria original, no Ardia source.

//! The Create a Profile sheet ([`create_profile`], `Route::CreateProfile`) and the profile icon picker
//! ([`profile_icon_picker`], `Route::ProfileIconPicker`) of issue #283, over the placeholder data of this module.
//!
//! The placeholders, until the profile stores land:
//! - [`create_profile_request`] stands in for `state/profiles/createProfileRequest`: the window that asks and the
//!   preset. Opening `Route::CreateProfile` in a window is the request of that window.
//! - [`sample_profile_groups`] stands in for `useProfileRecords`, `useProfileOrder` and `dataGroups` of
//!   `state/profiles/hooks` and `state/profiles/profiles`. [`create_profile`] records a new profile here and in the
//!   switcher's placeholder profiles, in memory only.
//! - [`profile_picker_request`] stands in for `useProfileIconPicker` of `state/profiles/iconPicker`. The profile and
//!   its icon are the switcher's placeholder profiles ([`with_switcher`]), so a choice shows in the switcher.
//!
//! `RIA_CREATE_PROFILE` seeds the sheet once, for a proof render: a comma list of `one` (one data group, so the
//! single-profile label), `share` (the preset shares data with the current profile) and `name=<text>` (the preset
//! name). `RIA_PROFILE_ICON_PICKER` picks the profile of the picker: `symbol` (default, a symbol icon), `emoji` or
//! `none` (no icon), `icon=<icon>` gives it that icon first, and `settings` opens it from Settings, so No Icon shows
//! the text glyph.

pub mod create_profile;
pub mod profile_icon_picker;

use std::cell::RefCell;

use rune::TextEdit;

use crate::icon_picker::source::AnchorRect;
use crate::profiles::switcher::menu::MenuPlace;
use crate::profiles::switcher::{ProfileMark, Window, with_switcher};
use crate::ui::controls::Knob;
use crate::ui::theme::ProfileColor;
use crate::windows::WindowKind;

pub use create_profile::view;

/// `CreateProfilePreset` (`createProfileRequest.ts:4`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateProfilePreset {
    pub name: Option<String>,
    pub share_with: Option<String>,
}

/// `CreateProfileRequest` (`createProfileRequest.ts:5`) without its promise: the window that asks, and the preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateProfileRequest {
    pub window: WindowKind,
    pub preset: CreateProfilePreset,
}

/// One profile of a data group: the fields the sheet draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupProfile {
    pub id: String,
    pub name: String,
    pub color: ProfileColor,
}

/// One entry of `dataGroups` (`profiles.ts:34-43`): the profiles that share one data id, in profile order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileGroup {
    pub data_id: String,
    pub profiles: Vec<GroupProfile>,
}

/// The data groups and the profile that `useCreateProfileShareDefault` gives the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileGroups {
    pub groups: Vec<ProfileGroup>,
    pub current: String,
}

impl ProfileGroups {
    /// The group that holds `id`, else the first (`CreateProfile.tsx:44`).
    pub fn selected(&self, id: &str) -> Option<&ProfileGroup> {
        self.groups
            .iter()
            .find(|g| g.profiles.iter().any(|p| p.id == id))
            .or(self.groups.first())
    }
}

/// `ProfileIconPicker` (`iconPicker.ts:8`): the profile, the window, the place it opens from and its anchor.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePickerRequest {
    pub profile_id: String,
    pub window: WindowKind,
    pub place: MenuPlace,
    pub anchor: Option<AnchorRect>,
}

/// The comma list of `var`.
fn flags(var: &str) -> Vec<String> {
    std::env::var(var)
        .unwrap_or_default()
        .split(',')
        .map(|f| f.trim().to_owned())
        .collect()
}

fn profile(id: &str, name: &str, color: ProfileColor) -> GroupProfile {
    GroupProfile {
        id: id.into(),
        name: name.into(),
        color,
    }
}

/// The seed of [`sample_profile_groups`]: one group of one profile, or three groups with a pair and a stack of six.
fn seed_groups(one: bool) -> ProfileGroups {
    let personal = ProfileGroup {
        data_id: "personal".into(),
        profiles: vec![profile("personal", "Personal", ProfileColor::Blue)],
    };
    if one {
        return ProfileGroups {
            groups: vec![personal],
            current: "personal".into(),
        };
    }
    let mut pair = personal;
    pair.profiles
        .push(profile("travel", "Travel", ProfileColor::Purple));
    let work = ProfileGroup {
        data_id: "work".into(),
        profiles: vec![profile("work", "Work", ProfileColor::Orange)],
    };
    let studio = ProfileGroup {
        data_id: "studio".into(),
        profiles: vec![
            profile("studio", "Studio", ProfileColor::Green),
            profile("design", "Design", ProfileColor::Pink),
            profile("research", "Research", ProfileColor::Red),
            profile("archive", "Archive", ProfileColor::Yellow),
            profile("clients", "Clients", ProfileColor::Neutral),
            profile("lab", "Lab", ProfileColor::Plum),
        ],
    };
    ProfileGroups {
        groups: vec![pair, work, studio],
        current: "personal".into(),
    }
}

fn seed_preset() -> CreateProfilePreset {
    let flags = flags("RIA_CREATE_PROFILE");
    CreateProfilePreset {
        name: flags
            .iter()
            .find_map(|f| f.strip_prefix("name=").map(str::to_owned)),
        share_with: flags
            .iter()
            .any(|f| f == "share")
            .then(|| "personal".to_owned()),
    }
}

fn seed_picker() -> Option<ProfilePickerRequest> {
    let flags = flags("RIA_PROFILE_ICON_PICKER");
    let has = |name: &str| flags.iter().any(|f| f == name);
    // The switcher's placeholder profiles: Personal has a symbol, Work an emoji and Side no icon.
    let profile_id = if has("emoji") {
        "work"
    } else if has("none") {
        "side"
    } else {
        "personal"
    };
    let place = if has("settings") {
        MenuPlace::Settings
    } else {
        MenuPlace::Sidebar
    };
    // `icon=<icon>` gives the profile that icon first, so a proof shows a current symbol of the picker.
    if let Some(icon) = flags.iter().find_map(|f| f.strip_prefix("icon=")) {
        with_switcher(Window::Main, |s| {
            if let Some(p) = s.profiles.iter_mut().find(|p| p.id == profile_id) {
                p.icon = Some(icon.to_owned());
            }
        });
    }
    Some(ProfilePickerRequest {
        profile_id: profile_id.into(),
        window: WindowKind::Browser,
        place,
        // shortcut: a fixed frame by the first mark of the switcher's 190 pt footer; measure the pressed mark when the item menu opens the picker.
        anchor: Some(AnchorRect {
            x: 44.0,
            y: 150.0,
            width: 26.0,
            height: 26.0,
        }),
    })
}

thread_local! {
    // shortcut: one placeholder store per UI thread; replace with state/profiles when the store lands.
    static GROUPS: RefCell<ProfileGroups> =
        RefCell::new(seed_groups(flags("RIA_CREATE_PROFILE").iter().any(|f| f == "one")));
    static PRESET: CreateProfilePreset = seed_preset();
    static PICKER: RefCell<Option<ProfilePickerRequest>> = RefCell::new(seed_picker());
}

/// The request of the browser window: opening `Route::CreateProfile` there asks for the sheet.
pub fn create_profile_request() -> CreateProfileRequest {
    CreateProfileRequest {
        window: WindowKind::Browser,
        preset: PRESET.with(Clone::clone),
    }
}

/// The data groups of the placeholder profiles.
pub fn sample_profile_groups() -> ProfileGroups {
    GROUPS.with(|g| g.borrow().clone())
}

/// `unusedProfileColor` (`profiles.ts:27`): the first starting colour that no profile has, else blue.
pub fn unused_profile_color(groups: &ProfileGroups) -> ProfileColor {
    const COLORS: [ProfileColor; 7] = [
        ProfileColor::Blue,
        ProfileColor::Green,
        ProfileColor::Orange,
        ProfileColor::Purple,
        ProfileColor::Red,
        ProfileColor::Yellow,
        ProfileColor::Pink,
    ];
    COLORS
        .into_iter()
        .find(|c| {
            !groups
                .groups
                .iter()
                .flat_map(|g| &g.profiles)
                .any(|p| p.color == *c)
        })
        .unwrap_or(ProfileColor::Blue)
}

/// `createProfile` (`profiles.ts:57-77`): a blank name becomes `Profile <n>`, and a profile that shares data joins
/// the group of `share_with`. Returns the new id.
pub fn create_profile(name: &str, color: ProfileColor, share_with: Option<&str>) -> String {
    let created = GROUPS.with(|g| {
        let mut g = g.borrow_mut();
        let count = g.groups.iter().map(|x| x.profiles.len()).sum::<usize>() + 1;
        let name = match name.trim() {
            "" => format!("Profile {count}"),
            name => name.to_owned(),
        };
        let created = profile(&format!("p{count}"), &name, color);
        let shared = share_with.and_then(|id| {
            g.groups
                .iter()
                .position(|x| x.profiles.iter().any(|p| p.id == id))
        });
        match shared {
            Some(i) => g.groups[i].profiles.push(created.clone()),
            None => g.groups.push(ProfileGroup {
                data_id: created.id.clone(),
                profiles: vec![created.clone()],
            }),
        }
        created
    });
    with_switcher(Window::Main, |s| {
        s.profiles.push(ProfileMark {
            id: created.id.clone(),
            name: created.name.clone(),
            color,
            icon: None,
            switcher_dot: false,
            share_top_apps: false,
        })
    });
    created.id
}

/// The open profile icon picker, if any.
pub fn profile_picker_request() -> Option<ProfilePickerRequest> {
    PICKER.with(|p| p.borrow().clone())
}

/// `openProfileIconPicker` (`iconPicker.ts:22-25`): only for a profile that exists.
pub fn open_profile_icon_picker(request: ProfilePickerRequest) {
    if profile_icon(&request.profile_id).is_some() {
        PICKER.with(|p| *p.borrow_mut() = Some(request));
    }
}

/// `closeProfileIconPicker` (`iconPicker.ts:27`).
pub fn close_profile_icon_picker() {
    PICKER.with(|p| *p.borrow_mut() = None);
}

/// The icon of the profile `id`: `None` when the profile is gone, `Some(None)` when it has no icon.
pub fn profile_icon(id: &str) -> Option<Option<String>> {
    with_switcher(Window::Main, |s| {
        s.profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.icon.clone())
    })
}

/// `chooseProfileIcon` (`iconPicker.ts:35-38`): `chooseIcon` sets the icon and drops the switcher dot, then the
/// picker closes.
pub fn choose_profile_icon(id: &str, icon: Option<String>) {
    with_switcher(Window::Main, |s| {
        if let Some(p) = s.profiles.iter_mut().find(|p| p.id == id) {
            p.icon = icon;
            p.switcher_dot = false;
        }
    });
    close_profile_icon_picker();
}

/// The local state of the open sheet (`CreateProfile.tsx:40-43`), a field of [`crate::host::Ui`].
#[derive(Clone)]
pub struct CreateUi {
    pub request: CreateProfileRequest,
    pub name: TextEdit,
    pub color: ProfileColor,
    pub share: bool,
    pub share_with: String,
    /// The handle of the share toggle.
    pub knob: Knob,
}

impl Default for CreateUi {
    /// The state a sheet opens with: the preset name and sharing choice, and an unused colour.
    fn default() -> Self {
        let request = create_profile_request();
        let groups = sample_profile_groups();
        CreateUi {
            name: TextEdit::new(request.preset.name.clone().unwrap_or_default()),
            color: unused_profile_color(&groups),
            share: request.preset.share_with.is_some(),
            share_with: request.preset.share_with.clone().unwrap_or(groups.current),
            knob: Knob::new(),
            request,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_takes_an_unused_color_and_joins_the_shared_group() {
        let groups = sample_profile_groups();
        // Blue, Green, Orange, Purple, Red, Yellow and Pink are taken, so blue comes back.
        assert_eq!(unused_profile_color(&groups), ProfileColor::Blue);
        assert_eq!(
            unused_profile_color(&seed_groups(true)),
            ProfileColor::Green
        );
        assert_eq!(groups.selected("design").unwrap().data_id, "studio");
        assert_eq!(groups.selected("gone").unwrap().data_id, "personal");

        let shared = create_profile("  ", ProfileColor::Green, Some("work"));
        let alone = create_profile("Side Project", ProfileColor::Red, None);
        let groups = sample_profile_groups();
        let work = groups.selected(&shared).unwrap();
        assert_eq!(work.data_id, "work");
        assert_eq!(work.profiles.last().unwrap().name, "Profile 10");
        assert_eq!(groups.selected(&alone).unwrap().data_id, alone);
        assert_eq!(profile_icon(&alone), Some(None));
    }

    #[test]
    fn the_picker_sets_or_clears_an_icon_and_opens_only_for_a_profile() {
        let request = profile_picker_request().unwrap();
        choose_profile_icon(&request.profile_id, None);
        assert_eq!(profile_icon(&request.profile_id), Some(None));
        assert_eq!(profile_picker_request(), None);
        open_profile_icon_picker(ProfilePickerRequest {
            profile_id: "gone".into(),
            ..request.clone()
        });
        assert_eq!(profile_picker_request(), None);
        open_profile_icon_picker(request.clone());
        choose_profile_icon(&request.profile_id, Some("🦊".into()));
        assert_eq!(profile_icon(&request.profile_id), Some(Some("🦊".into())));
    }
}
