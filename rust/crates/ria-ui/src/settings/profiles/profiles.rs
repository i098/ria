// Ported from ardia apps/browser/src/components/settings/panes/Profiles.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ProfilesPane`: the detail page of the place, or the overview of the selected profile.
//!
//! Changes from Ardia:
//! - `ProfileIconPicker` is not wired to this pane's profiles yet, so the badge and "Add…"/"Change…" step the icon
//!   through the first symbols of `PROFILE_SYMBOLS`.
//! - "Clear…" opens the route `clear-data-dialog`, which draws `ClearDataDialog`, in place of the settings sheet slot:
//!   the slot keeps an element builder with no host state.
//! - The kit `TextField` has no blur event, so the name commits on Enter and when a pill or "+" changes the
//!   selected profile, not when the field loses focus.

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, TextEdit, Tx, col, el, row};

use super::export_bookmarks_row::export_bookmarks_row;
use super::placeholder::{
    Placeholder, Profile, ProfileDataSource, ProfilesSource, SyncSource, placeholder,
};
use super::preload_pages_row::preload_pages_row;
use super::profile_switcher::{list_of, profile_bar, shared_with};
use super::{ProfilesUi, commit_name, current_profile, knob, name_draft};
use crate::host::Host;
use crate::profiles::create::create_profile::color_stack;
use crate::profiles::switcher::icons::{BadgeProfile, PROFILE_SYMBOLS, icon_symbol, profile_badge};
use crate::route::Route;
use crate::settings::autofill::profile_autofill::{addresses_page, cards_page};
use crate::settings::form::{Anchor, AnchorShape, Row, SectionHeader, group, setting_toggle};
use crate::settings::index::{SettingId, SettingsPane, setting};
use crate::settings::passwords::{passwords_page, passwords_section};
use crate::settings::profile_extensions::{extension_page, extensions_section};
use crate::settings::search_engines::{other_engines_page, search_section};
use crate::settings::sites::{site_page::site_page, sites_page::sites_page};
use crate::settings::tabs::placeholder::intern;
use crate::settings::theme::theme_section;
use crate::settings::window::nav::{DetailKind, detail, detail_value};
use crate::ui::controls::{FieldKeys, PickOption, PopUp, Push, PushKind, Switch, TextField};
use crate::ui::primitives::Text;
use crate::ui::theme::{ProfileLook, TypeSize, WeightName, profile_accent, space, use_theme};

/// How many symbols the placeholder icon picker steps through.
const PICKER_SYMBOLS: usize = 6;

/// `ProfilesPane` (Profiles.tsx:37-49).
pub fn profiles_pane<S: Host>(state: &S, profile_id: &str, place_detail: Option<&str>) -> El {
    let ui = state.ui();
    match place_detail {
        Some(detail::OTHER_ENGINES) => return other_engines_page::<S>(),
        Some(detail::PASSWORDS) => return passwords_page::<S>(&ui.passwords),
        Some(detail::ADDRESSES) => return addresses_page::<S>(&ui.autofill),
        Some(detail::CARDS) => return cards_page::<S>(&ui.autofill),
        Some(detail::SITES) => return sites_page::<S>(),
        _ => {}
    }
    if let Some(origin) = detail_value(place_detail, DetailKind::Site) {
        return col()
            .key(format!("site-{origin}"))
            .child(site_page::<S>(origin));
    }
    if let Some(extension) = detail_value(place_detail, DetailKind::Extension) {
        return col()
            .key(format!("extension-{extension}"))
            .child(extension_page::view::<S>(
                &ui.profile_extensions,
                profile_id,
                extension,
            ));
    }
    overview::<S>(state, profile_id)
}

/// `ProfileOverview` (Profiles.tsx:51-68). The sections under the bar are keyed by the profile.
fn overview<S: Host>(state: &S, profile_id: &str) -> El {
    let src = placeholder();
    let mut top = all_profiles_section::<S>(&src);
    top.push(
        Anchor::new(Some(SettingId::ProfilesProfiles))
            .keep()
            .shape(AnchorShape::Card)
            .build::<S>(profile_bar::<S>(profile_id)),
    );
    let mut sections = this_profile_section::<S>(&state.ui().profiles_pane, &src, profile_id);
    sections.extend(search_section::<S>().into_iter().map(Some));
    sections.push(Some(passwords_section::<S>(profile_id)));
    sections.push(Some(extensions_section::<S>(state, profile_id)));
    sections.extend(data_section::<S>(
        &state.ui().profiles_pane,
        &src,
        profile_id,
    ));
    col().children(top.into_iter().flatten()).child(
        col()
            .key(format!("profile-sections-{profile_id}"))
            .children(sections.into_iter().flatten()),
    )
}

fn badge_of(profile: &Profile) -> BadgeProfile {
    BadgeProfile {
        name: profile.name.clone(),
        look: look_of(profile),
        icon: profile.icon.clone(),
    }
}

fn look_of(profile: &Profile) -> ProfileLook {
    ProfileLook {
        color: profile.color,
        custom: None,
    }
}

fn names(src: &Placeholder, ids: &[String]) -> Vec<String> {
    ids.iter()
        .map(|id| src.profile(id).map(|p| p.name).unwrap_or_default())
        .collect()
}

/// `useDataSharingProfileIds` (state/profiles/hooks.ts:27): the profiles that share data with another, in order.
fn data_sharing_ids(src: &Placeholder) -> Vec<String> {
    src.order()
        .into_iter()
        .filter(|id| !src.sharing_with(id).is_empty())
        .collect()
}

/// `AllProfilesSection` (Profiles.tsx:70-101).
fn all_profiles_section<S: Host>(src: &Placeholder) -> Vec<Option<El>> {
    let theme = use_theme();
    let options = src
        .profiles()
        .iter()
        .map(|p| PickOption::new(intern(&p.id), intern(&p.name)))
        .collect();
    let default = PopUp::new(
        "profiles-default-profile",
        intern(&src.default_profile_id()),
        options,
    )
    .min_width(160.0)
    .accessibility_label(setting(SettingId::ProfilesDefaultProfile).title.clone())
    .build(&theme, |_: &mut S, id| placeholder().set_default(id));
    let shareable = data_sharing_ids(src);
    let share_row = Row::<S>::new()
        .anchor(SettingId::ProfilesShareTopApps)
        .description(if shareable.is_empty() {
            "For profiles that share data with another. None do yet."
        } else {
            "For profiles that share data: the same Top Apps, one live page each."
        })
        .build();
    let mut rows = vec![
        Row::<S>::new()
            .anchor(SettingId::ProfilesDefaultProfile)
            .child(default)
            .build(),
        setting_toggle::<S>(SettingId::ProfilesShowProfileDots, None),
        share_row,
    ];
    rows.extend(
        shareable
            .iter()
            .filter_map(|id| src.profile(id))
            .map(|p| share_top_apps_row::<S>(src, &p)),
    );
    rows.push(setting_toggle::<S>(
        SettingId::ProfilesSpacesFollowAppearance,
        None,
    ));
    vec![
        SectionHeader::new()
            .title("All profiles")
            .description(
                "Each profile keeps its own history, logins, cookies and extensions, unless it was created to share \
                 another's data.",
            )
            .build::<S>(),
        group(None, rows),
    ]
}

/// `useTopAppsDescription` (Profiles.tsx:103-111).
fn top_apps_description(src: &Placeholder, profile: &Profile) -> String {
    if !profile.share_top_apps {
        return "Keeps its own Top Apps.".to_owned();
    }
    // `topAppSiblings` (state/pins/topApps.ts:35-36).
    let siblings: Vec<String> = src
        .sharing_with(&profile.id)
        .into_iter()
        .filter(|id| src.profile(id).is_some_and(|p| p.share_top_apps))
        .collect();
    if siblings.is_empty() {
        let others: Vec<String> = shared_with(src, &profile.id)
            .into_iter()
            .filter(|id| *id != profile.id)
            .collect();
        format!("Shares once {} does.", list_of(&names(src, &others), "or"))
    } else {
        format!(
            "Same Top Apps as {}, one live page each.",
            list_of(&names(src, &siblings), "and")
        )
    }
}

/// `ShareTopAppsRow` (Profiles.tsx:113-122).
fn share_top_apps_row<S: Host>(src: &Placeholder, profile: &Profile) -> Option<El> {
    let id = profile.id.clone();
    let toggle = Switch::new(profile.share_top_apps)
        .label(format!("Share Top Apps in {}", profile.name))
        .build(
            &use_theme(),
            &knob(&format!("share-top-apps-{id}")),
            move |_: &mut S, share| placeholder().set_share_top_apps(&id, share),
        );
    Row::<S>::new()
        .icon(profile_badge(&badge_of(profile), 20.0))
        .title(profile.name.clone())
        .description(top_apps_description(src, profile))
        .child(toggle)
        .build()
}

/// `iconTitle` (Profiles.tsx:124-128).
fn icon_title(icon: Option<&str>) -> String {
    if let Some(symbol) = icon_symbol(icon) {
        return PROFILE_SYMBOLS
            .iter()
            .find(|(name, _)| *name == symbol)
            .map_or("Symbol", |&(_, title)| title)
            .to_owned();
    }
    icon.unwrap_or("None").to_owned()
}

/// `homeRelative` (Profiles.tsx:130): `/Users/<name>` at the start becomes `~`.
fn home_relative(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("/Users/") {
        let (user, tail) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if !user.is_empty() {
            return format!("~{tail}");
        }
    }
    path.to_owned()
}

/// The icon after `icon` in the placeholder picker's symbols.
fn next_icon(icon: Option<&str>) -> String {
    let symbols = &PROFILE_SYMBOLS[..PICKER_SYMBOLS];
    let at = icon_symbol(icon).and_then(|s| symbols.iter().position(|(name, _)| *name == s));
    let next = at.map_or(0, |i| (i + 1) % symbols.len());
    // The `symbol:` prefix of lib/customIcon.
    format!("symbol:{}", symbols[next].0)
}

/// `pickIcon` (Profiles.tsx:168) on the placeholder picker.
fn pick_icon(id: &str) {
    let src = placeholder();
    let icon = src.profile(id).and_then(|p| p.icon);
    src.set_icon(id, Some(next_icon(icon.as_deref())));
}

/// The head of `ThisProfileSection` (Profiles.tsx:178-192): the badge that opens the icon picker, the name and the
/// stats.
fn profile_head<S: Host>(src: &Placeholder, profile: &Profile) -> El {
    let pick_id = profile.id.clone();
    col()
        .items_center()
        .gap(space::ML)
        .mt(space::XXL)
        .child(
            el().child(profile_badge(&badge_of(profile), 64.0))
                .role("button")
                .label("Change Icon")
                .help("Change Icon")
                .on_press(move |_: &mut S| pick_icon(&pick_id)),
        )
        .child(
            col()
                .items_center()
                .gap(space::XXS)
                .child(
                    Text::new(profile.name.clone())
                        .size(TypeSize::Title)
                        .weight(WeightName::Semibold)
                        .build(),
                )
                .child(
                    Text::new(src.data_stats(&profile.id))
                        .size(TypeSize::Small)
                        .tone(|r| r.text_secondary)
                        .build(),
                ),
        )
}

/// The "Name" row (Profiles.tsx:196-198): the draft when it was made from this profile and name, else the name.
fn name_row<S: Host>(ui: &ProfilesUi, profile: &Profile) -> Option<El> {
    let fresh;
    let draft = match &ui.name_from {
        Some((from_id, from_name)) if *from_id == profile.id && *from_name == profile.name => {
            &ui.name
        }
        _ => {
            fresh = TextEdit::new(profile.name.clone());
            &fresh
        }
    };
    let name = TextField::new(
        draft,
        |s: &mut S| {
            let id = current_profile(&*s);
            let saved = placeholder()
                .profile(&id)
                .map(|p| p.name)
                .unwrap_or_default();
            name_draft(&mut s.ui_mut().profiles_pane, &id, &saved)
        },
        "",
    )
    .width(220.0)
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| commit_name(s))),
        ..FieldKeys::default()
    });
    Row::<S>::new()
        .title("Name")
        .child(name.build(&use_theme()))
        .build()
}

/// The "Icon" row (Profiles.tsx:199-206): "Remove" only with an icon, then "Add…" or "Change…".
fn icon_row<S: Host>(profile: &Profile) -> Option<El> {
    let theme = use_theme();
    let mut buttons = row().gap(space::S);
    if profile.icon.is_some() {
        let remove_id = profile.id.clone();
        buttons = buttons.child(Push::new("Remove").build(&theme, move |_: &mut S| {
            placeholder().set_icon(&remove_id, None)
        }));
    }
    let change_id = profile.id.clone();
    let change = if profile.icon.is_some() {
        "Change…"
    } else {
        "Add…"
    };
    buttons =
        buttons.child(Push::new(change).build(&theme, move |_: &mut S| pick_icon(&change_id)));
    Row::<S>::new()
        .title("Icon")
        .description(icon_title(profile.icon.as_deref()))
        .child(buttons)
        .build()
}

/// The "Shared data" row (Profiles.tsx:207-212), only when the profile shares its data.
fn shared_row<S: Host>(src: &Placeholder, shared: &[String]) -> Option<El> {
    if shared.len() <= 1 {
        return None;
    }
    let colors: Vec<rune::Color> = shared
        .iter()
        .filter_map(|id| src.profile(id))
        .map(|p| profile_accent(Some(&look_of(&p))))
        .collect();
    Row::<S>::new()
        .icon(color_stack(&colors, 14.0))
        .title("Shared data")
        .description(format!(
            "{} share Cookies, Passwords, Extensions, Bookmarks, and History. Each keeps its own tabs.",
            list_of(&names(src, shared), "and")
        ))
        .build()
}

/// The "Sync this profile" row and, when it syncs, "Sync All Open Tabs" (Profiles.tsx:213-224).
fn sync_rows<S: Host>(src: &Placeholder, profile: &Profile, sharing: bool) -> [Option<El>; 2] {
    let theme = use_theme();
    let id = profile.id.clone();
    let link = src.link(&id);
    let sync_id = id.clone();
    let mut sync_row = Row::<S>::new()
        .anchor(SettingId::ProfilesSyncThisProfile)
        .child(
            Switch::new(link == Some(true))
                .disabled(link.is_none())
                .label(setting(SettingId::ProfilesSyncThisProfile).title.clone())
                .build(
                    &theme,
                    &knob(&format!("sync-{id}")),
                    move |_: &mut S, on| placeholder().set_profile_synced(&sync_id, on),
                ),
        );
    if sharing {
        sync_row = sync_row.description(
            "Its tabs sync here; the data it shares syncs with the profile that owns it.",
        );
    }
    if !(src.sync_on() && link == Some(true)) {
        return [sync_row.build(), None];
    }
    let tabs_id = id.clone();
    let tabs_row = Row::<S>::new()
        .title("Sync All Open Tabs")
        .description(format!(
            "Every open tab in this profile, not just pinned ones, is the same on all your {}s.",
            PLATFORM_TERMS.synced_computer
        ))
        .child(
            Switch::new(profile.sync_tabs)
                .disabled(!src.tabs_on())
                .label("Sync All Open Tabs")
                .build(
                    &theme,
                    &knob(&format!("sync-tabs-{id}")),
                    move |_: &mut S, on| placeholder().set_open_tabs_synced(&tabs_id, on),
                ),
        );
    [sync_row.build(), tabs_row.build()]
}

/// `changeDownloads` (Profiles.tsx:170-174).
fn change_downloads(id: &str) {
    let src = placeholder();
    let Some(downloads) = src.downloads(id) else {
        return;
    };
    if let Some(folder) = src.pick_folder(&downloads.folder, "Use Folder") {
        src.set_downloads_folder(id, &folder);
    }
}

/// The "Downloads folder" row (Profiles.tsx:225-229).
fn downloads_row<S: Host>(src: &Placeholder, profile_id: &str) -> Option<El> {
    let downloads = src.downloads(profile_id);
    let folder_id = profile_id.to_owned();
    let mut row = Row::<S>::new()
        .anchor(SettingId::ProfilesProfileDownloadsFolder)
        .child(
            Push::new("Change…")
                .disabled(downloads.as_ref().is_none_or(|d| d.managed))
                .build(&use_theme(), move |_: &mut S| change_downloads(&folder_id)),
        );
    if let Some(d) = &downloads {
        let folder = home_relative(&d.folder);
        row = row.description(if d.managed {
            format!("{folder}, set by your organization.")
        } else {
            folder
        });
    }
    row.build()
}

/// The "Site settings" row (Profiles.tsx:231): it opens the Sites page of the profile.
fn site_settings_row<S: Host>(profile_id: &str) -> Option<El> {
    let sites_id = profile_id.to_owned();
    Row::<S>::new()
        .anchor(SettingId::ProfilesSiteSettings)
        .on_press(move |s: &mut S| {
            s.ui_mut().settings.nav.go_to(
                SettingsPane::Profiles,
                Some(sites_id.clone()),
                Some(detail::SITES.to_owned()),
            )
        })
        .build()
}

/// `ThisProfileSection` (Profiles.tsx:132-235).
fn this_profile_section<S: Host>(
    ui: &ProfilesUi,
    src: &Placeholder,
    profile_id: &str,
) -> Vec<Option<El>> {
    let Some(profile) = src.profile(profile_id) else {
        return Vec::new();
    };
    let shared = shared_with(src, profile_id);
    let [sync_row, tabs_row] = sync_rows::<S>(src, &profile, shared.len() > 1);
    let rows = vec![
        name_row::<S>(ui, &profile),
        icon_row::<S>(&profile),
        shared_row::<S>(src, &shared),
        sync_row,
        tabs_row,
        downloads_row::<S>(src, profile_id),
        preload_pages_row::<S>(profile_id),
        site_settings_row::<S>(profile_id),
    ];
    vec![
        Some(profile_head::<S>(src, &profile)),
        SectionHeader::new().title("This profile").build::<S>(),
        group(None, rows),
        theme_section::<S>(
            &format!("profiles-{profile_id}"),
            profile_id,
            SettingId::ProfilesThemeColor,
        ),
    ]
}

/// `DataSection` (Profiles.tsx:237-271).
fn data_section<S: Host>(ui: &ProfilesUi, src: &Placeholder, profile_id: &str) -> Vec<Option<El>> {
    let theme = use_theme();
    let only = src.order().len() <= 1;
    let sharing = shared_with(src, profile_id).len() > 1;
    let id = profile_id.to_owned();
    let rows = vec![
        export_bookmarks_row::<S>(ui, profile_id),
        Row::<S>::new()
            .anchor(SettingId::ProfilesClearBrowsingData)
            .description(if sharing {
                "History, cookies, site data and cached files, for every profile that shares them."
            } else {
                "History, cookies, site data and cached files for this profile."
            })
            .child(Push::new("Clear…").build(&theme, |s: &mut S| {
                s.ui_mut().open(Route::ClearDataDialog);
            }))
            .build(),
        Row::<S>::new()
            .title("Delete profile")
            .description(if only {
                "You can't delete your only profile."
            } else if sharing {
                "Removes its tabs. The data it shares stays."
            } else {
                "Removes its tabs, history, bookmarks and site data."
            })
            .child(
                Push::new("Delete…")
                    .kind(PushKind::Destructive)
                    .disabled(only)
                    .build(&theme, move |s: &mut S| {
                        let src = placeholder();
                        src.delete(&id);
                        if src.profile(&id).is_none() {
                            s.ui_mut().settings.nav.replace(None, None);
                        }
                    }),
            )
            .build(),
    ];
    vec![
        SectionHeader::new().title("Data").build::<S>(),
        group(None, rows),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_relative_folds_only_a_user_folder() {
        assert_eq!(home_relative("/Users/you/Downloads"), "~/Downloads");
        assert_eq!(home_relative("/Users/you"), "~");
        assert_eq!(home_relative("/Users/"), "/Users/");
        assert_eq!(home_relative("/Volumes/Data"), "/Volumes/Data");
    }

    #[test]
    fn icon_titles_name_symbols_emoji_and_none() {
        assert_eq!(icon_title(Some("symbol:house.fill")), "Home");
        assert_eq!(icon_title(Some("symbol:no.such")), "Symbol");
        assert_eq!(icon_title(Some("🐙")), "🐙");
        assert_eq!(icon_title(None), "None");
    }

    #[test]
    fn the_placeholder_picker_cycles() {
        let first = next_icon(None);
        let mut icon = first.clone();
        for _ in 0..PICKER_SYMBOLS {
            icon = next_icon(Some(&icon));
        }
        assert_eq!(icon, first);
    }

    #[test]
    fn top_apps_descriptions() {
        let src = placeholder();
        let school = src.profile("p-3").unwrap();
        let work = src.profile("p-1").unwrap();
        assert_eq!(top_apps_description(&src, &work), "Keeps its own Top Apps.");
        assert_eq!(
            top_apps_description(&src, &school),
            "Shares once Work does."
        );
        src.set_share_top_apps("p-1", true);
        let school = src.profile("p-3").unwrap();
        assert_eq!(
            top_apps_description(&src, &school),
            "Same Top Apps as Work, one live page each."
        );
    }
}
