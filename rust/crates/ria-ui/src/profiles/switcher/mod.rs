// Ria original, no Ardia source.
//! The profile switcher (issue #243): the footer marks ([`dots`]), the top-strip indicator ([`indicator`]), the
//! profile menus ([`menu`]) and the badge ([`icons`]), over the placeholder profiles of this module.
//!
//! Ardia mounts these parts in the sidebar footer and the top tab strip. Until those frames mount them, this
//! module's [`view`] lays them out on one screen (`Route::ProfileIconPicker`, `RIA_OPEN=profile-icon-picker`):
//! an ample and a narrow footer, the indicator at several widths, a private window and the badges.

pub mod dot_reorder;
pub mod dots;
pub mod dots_row;
pub mod icons;
pub mod indicator;
pub mod menu;
pub mod reorder_gesture;
pub mod tokens;

use std::cell::RefCell;

use rune::{Cx, El, PopupAnchor, Tx, col, el, row};

use crate::host::Host;
use crate::route::Route;
use crate::ui::primitives::Text;
use crate::ui::theme::{
    ProfileColor, ProfileLook, TypeSize, WeightName, profile_accent, use_theme,
};
use icons::{BadgeProfile, profile_badge};
use menu::{
    MenuPlace, ProfileChoice, ProfileMenuState, SwitchChoice, SwitchProfile, popup_menu,
    profile_menu_items, switch_menu_items,
};
use reorder_gesture::ReorderGesture;

/// One profile as the switcher draws it (`Profile` of `state/browser/types.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileMark {
    pub id: String,
    pub name: String,
    pub color: ProfileColor,
    /// A `symbol:` name or an emoji.
    pub icon: Option<String>,
    /// The profile asked for a dot in the switcher even with an icon.
    pub switcher_dot: bool,
    pub share_top_apps: bool,
}

impl ProfileMark {
    pub fn look(&self) -> ProfileLook {
        ProfileLook {
            color: self.color,
            custom: None,
        }
    }

    /// `switcherIconOf` (`state/profiles/switcherMark.ts:4`).
    pub fn switcher_icon(&self) -> Option<String> {
        self.icon.clone().filter(|_| !self.switcher_dot)
    }
}

/// The window a switcher belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Main,
    Private,
}

/// The profiles and the switcher state of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct Switcher {
    /// In stored order (`profileOrder`).
    pub profiles: Vec<ProfileMark>,
    /// The profile of the window.
    pub current: String,
    pub default_id: String,
    pub incognito: bool,
    /// The `showProfileDots` setting.
    pub show_dots: bool,
    /// The pager position, in slots (`profilePager` `pos`).
    pub pager: f32,
    pub hovered: Option<String>,
    /// The mark that was pressed; its tooltip stays hidden until the pointer leaves.
    pub pressed: Option<String>,
    pub reorder: ReorderGesture,
    /// Haptic ticks asked of the host.
    pub haptic_ticks: u32,
    /// The last action sent to an owner that is not built yet, for example "Rename Work".
    pub last_action: Option<String>,
}

/// `sample_profile_marks`: three profiles with a symbol, an emoji, no icon and a long name.
// shortcut: placeholder profiles; read state/profiles/hooks, state/profiles/switcherMark and state/browser/hooks when the store lands.
pub fn sample_profile_marks() -> Vec<ProfileMark> {
    let mark = |id: &str, name: &str, color, icon: Option<&str>| ProfileMark {
        id: id.into(),
        name: name.into(),
        color,
        icon: icon.map(str::to_owned),
        switcher_dot: false,
        share_top_apps: false,
    };
    vec![
        mark(
            "personal",
            "Personal",
            ProfileColor::Blue,
            Some("symbol:star"),
        ),
        mark(
            "work",
            "Work at the Studio on Long Projects",
            ProfileColor::Orange,
            Some("🌿"),
        ),
        mark("side", "Side", ProfileColor::Green, None),
    ]
}

impl Switcher {
    /// The normal window: the sample profiles, the first one current.
    pub fn sample() -> Switcher {
        let profiles = sample_profile_marks();
        let current = profiles[0].id.clone();
        let mut switcher = Switcher {
            default_id: current.clone(),
            current,
            profiles,
            incognito: false,
            show_dots: true,
            pager: 0.0,
            hovered: None,
            pressed: None,
            reorder: ReorderGesture::default(),
            haptic_ticks: 0,
            last_action: None,
        };
        switcher.pager = switcher.pager_position();
        switcher
    }

    /// A private window over the same profiles.
    pub fn private() -> Switcher {
        Switcher {
            incognito: true,
            ..Switcher::sample()
        }
    }

    pub fn current_profile(&self) -> Option<&ProfileMark> {
        self.profiles.iter().find(|p| p.id == self.current)
    }

    fn profile(&self, id: &str) -> Option<&ProfileMark> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// `pager_position`: the slot of the window's profile.
    // shortcut: the pager rests on the current slot; read state/windows/profilePager when paging lands.
    pub fn pager_position(&self) -> f32 {
        self.profiles
            .iter()
            .position(|p| p.id == self.current)
            .unwrap_or(0) as f32
    }

    /// `reorder_profiles` (`state/profiles/actions` `reorderProfiles`).
    // shortcut: reorders the placeholder list; call state/profiles/actions when the store lands.
    pub fn reorder_profiles(&mut self, order: &[String]) {
        self.profiles.sort_by_key(|p| {
            order
                .iter()
                .position(|id| *id == p.id)
                .unwrap_or(usize::MAX)
        });
        self.pager = self.pager_position();
    }

    /// The indicator title (`ProfileIndicator.tsx:24`).
    pub fn indicator_title(&self) -> String {
        if self.incognito {
            "Incognito".into()
        } else {
            self.current_profile()
                .map(|p| p.name.clone())
                .unwrap_or_default()
        }
    }

    /// The state of the item menu of `id` (`showProfileMenu`, `profileMenu.ts:57-69`).
    pub fn menu_state(&self, id: &str, place: MenuPlace) -> Option<ProfileMenuState> {
        let profile = self.profile(id)?;
        Some(ProfileMenuState {
            place,
            has_icon: profile.icon.is_some(),
            color: Some(profile.color),
            is_default: self.default_id == id,
            only: self.profiles.len() <= 1,
            shares_top_apps: (self.profiles.len() > 1).then_some(profile.share_top_apps),
        })
    }

    /// The profiles of the switch menu, with the placeholder shortcuts ⌃⌘1… and their new-window alternates.
    pub fn switch_profiles(&self) -> Vec<SwitchProfile> {
        self.profiles
            .iter()
            .enumerate()
            .map(|(i, p)| SwitchProfile {
                id: p.id.clone(),
                name: p.name.clone(),
                swatch: profile_accent(Some(&p.look())),
                shortcut: (i < 9).then(|| format!("mod+ctrl+{}", i + 1)),
                alternate: (i < 9).then(|| format!("mod+ctrl+alt+{}", i + 1)),
            })
            .collect()
    }
}

thread_local! {
    // shortcut: one placeholder store per UI thread; replace with the profile stores when they land.
    static SWITCHERS: RefCell<(Switcher, Switcher)> = RefCell::new((Switcher::sample(), Switcher::private()));
}

/// Read or change the switcher of `window`.
pub fn with_switcher<R>(window: Window, f: impl FnOnce(&mut Switcher) -> R) -> R {
    SWITCHERS.with(|s| {
        let mut s = s.borrow_mut();
        f(match window {
            Window::Main => &mut s.0,
            Window::Private => &mut s.1,
        })
    })
}

/// `switchProfile(windowId, id, true)`.
pub fn switch_profile(window: Window, id: &str) {
    with_switcher(window, |s| {
        if s.profile(id).is_some() {
            s.current = id.to_owned();
            s.pager = s.pager_position();
        }
    });
}

/// `openProfileItemMenu` (`profileMenu.ts:8-10`): the item menu of `id` at `anchor`.
pub fn open_profile_item_menu<S: Host>(
    window: Window,
    id: &str,
    anchor: impl Into<PopupAnchor>,
    tx: &mut Tx,
) {
    let Some(state) = with_switcher(window, |s| {
        (!s.incognito)
            .then(|| s.menu_state(id, MenuPlace::Sidebar))
            .flatten()
    }) else {
        return;
    };
    let id = id.to_owned();
    tx.popup_menu(
        popup_menu(&profile_menu_items(&state)),
        anchor,
        move |s: &mut S, picked, _| {
            if let Some(choice) = picked.and_then(ProfileChoice::parse) {
                profile_choice(s, window, &id, choice);
            }
        },
    );
}

/// Run a choice of the item menu (`profileMenu.ts:70-78`).
pub fn profile_choice<S: Host>(state: &mut S, window: Window, id: &str, choice: ProfileChoice) {
    match choice {
        ProfileChoice::Settings | ProfileChoice::Details => {
            state.ui_mut().open(Route::SettingsProfiles);
        }
        ProfileChoice::Color(color) => edit(window, id, |p| p.color = color),
        ProfileChoice::TopApps => edit(window, id, |p| p.share_top_apps = !p.share_top_apps),
        ProfileChoice::Default => with_switcher(window, |s| s.default_id = id.to_owned()),
        ProfileChoice::Delete => delete_profile(window, id),
        // shortcut: the rename prompt and the icon picker are not built; the choice is recorded for them.
        ProfileChoice::Rename => record(window, id, "Rename"),
        ProfileChoice::Icon => record(window, id, "Change the icon of"),
    }
}

/// Change the profile `id` when it exists.
fn edit(window: Window, id: &str, change: impl FnOnce(&mut ProfileMark)) {
    with_switcher(window, |s| {
        if let Some(profile) = s.profiles.iter_mut().find(|p| p.id == id) {
            change(profile);
        }
    });
}

/// `deleteProfile`: the last profile never goes, and a deleted current one falls back to the first.
fn delete_profile(window: Window, id: &str) {
    with_switcher(window, |s| {
        if s.profiles.len() <= 1 {
            return;
        }
        s.profiles.retain(|p| p.id != id);
        if s.current == id {
            s.current = s.profiles[0].id.clone();
        }
        s.pager = s.pager_position();
    });
}

/// Record the choice on the profile `id` for the owner that is not built.
fn record(window: Window, id: &str, what: &str) {
    let name = with_switcher(window, |s| {
        s.profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
    });
    if let Some(name) = name {
        with_switcher(window, |s| s.last_action = Some(format!("{what} {name}")));
    }
}

/// `openProfileMenu(windowId)` (`actions.ts:263-289`): the switch menu at `anchor`. A private window has none
/// (`commands.ts:291-292`).
pub fn open_switch_menu<S: Host>(window: Window, anchor: impl Into<PopupAnchor>, tx: &mut Tx) {
    let Some((profiles, current)) = with_switcher(window, |s| {
        (!s.incognito).then(|| (s.switch_profiles(), s.current.clone()))
    }) else {
        return;
    };
    tx.popup_menu(
        popup_menu(&switch_menu_items(&profiles, &current)),
        anchor,
        move |s: &mut S, picked, _| {
            if let Some(choice) = picked.and_then(SwitchChoice::parse) {
                switch_choice(s, window, choice);
            }
        },
    );
}

/// Run a choice of the switch menu (`actions.ts:280-288`).
pub fn switch_choice<S: Host>(state: &mut S, window: Window, choice: SwitchChoice) {
    match choice {
        SwitchChoice::Switch(id) => switch_profile(window, &id),
        // shortcut: no second window opens from the placeholder; the choice is recorded.
        SwitchChoice::Window(id) => with_switcher(window, |s| {
            s.last_action = Some(format!("Open {id} in a new window"))
        }),
        SwitchChoice::New => {
            state.ui_mut().open(Route::CreateProfile);
        }
        SwitchChoice::Edit => {
            state.ui_mut().open(Route::SettingsProfiles);
        }
    }
}

fn caption(content: impl Into<String>) -> El {
    Text::new(content)
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .build()
}

/// A labelled sample on a chrome-coloured plate.
fn sample(title: &str, body: El) -> El {
    let theme = use_theme();
    col().gap(6.0).child(caption(title)).child(
        el().fill(theme.card_edge)
            .radius(10.0)
            .padding(4.0)
            .child(body),
    )
}

/// The switcher parts laid out on one screen.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let (status, profiles) = with_switcher(Window::Main, |s| {
        let mut status = format!(
            "Profile: {}. Haptic ticks: {}.",
            s.indicator_title(),
            s.haptic_ticks
        );
        if let Some(action) = &s.last_action {
            status.push_str(&format!(" Last action: {action}."));
        }
        (status, s.profiles.clone())
    });
    let indicators = row()
        .gap(16.0)
        .items_center()
        .children([200.0, 80.0, 60.0, 31.0].map(|room| {
            sample(
                &format!("{room} pt"),
                el().h(34.0)
                    .min_w(32.0)
                    .child(indicator::profile_indicator::<S>(Window::Main, room, true)),
            )
        }));
    let mut badges: Vec<BadgeProfile> = profiles
        .iter()
        .map(|p| BadgeProfile {
            name: p.name.clone(),
            look: p.look(),
            icon: p.icon.clone(),
        })
        .collect();
    badges.push(BadgeProfile {
        name: " ".into(),
        look: ProfileLook {
            color: ProfileColor::Purple,
            custom: None,
        },
        icon: None,
    });
    let badge_rows = col()
        .gap(8.0)
        .children([16.0, 20.0, 26.0, 64.0].map(|size| {
            row()
                .gap(8.0)
                .items_center()
                .children(badges.iter().map(|b| profile_badge(b, size)))
        }));
    col()
        .key("profile-switcher")
        .w_full()
        .h_full()
        .fill(theme.card)
        .padding(32.0)
        .gap(20.0)
        .child(
            Text::new("Profile switcher")
                .size(TypeSize::Title)
                .weight(WeightName::Semibold)
                .build(),
        )
        .child(caption(status))
        .child(
            row()
                // Far apart, so the tooltip of a hovered mark in one footer does not cover the other's.
                .gap(220.0)
                .child(sample(
                    "Sidebar footer, 190 pt",
                    dots::profile_dots::<S>(Window::Main, 190.0, true),
                ))
                .child(sample(
                    "Sidebar footer, 120 pt",
                    dots::profile_dots::<S>(Window::Main, 120.0, true),
                )),
        )
        .child(caption("Top strip indicator"))
        .child(indicators)
        .child(sample(
            "Private window: Incognito, no switcher",
            row()
                .items_center()
                .gap(12.0)
                .child(indicator::profile_indicator::<S>(
                    Window::Private,
                    200.0,
                    true,
                ))
                .child(dots::profile_dots::<S>(Window::Private, 190.0, true)),
        ))
        .child(caption("Badges"))
        .child(badge_rows)
}
