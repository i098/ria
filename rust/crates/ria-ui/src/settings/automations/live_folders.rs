// Ported from ardia apps/browser/src/components/settings/panes/LiveFoldersSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `LiveFoldersSection`: the live folders, their pull request options and the connected accounts.

use rune::{El, col, row};

use super::placeholder::{Account, LiveFolderRow, LiveFoldersSource, placeholder_live_folders};
use super::{knob, toggle};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::settings::connect_account::connect_sheet;
use crate::settings::connect_account::placeholder::{LiveSourceId, placeholder_source};
use crate::settings::form::placeholder::placeholder_profiles;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingId;
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, use_theme};

/// `PR_OPTIONS` (LiveFoldersSection.tsx:17-20).
const GROUP_STACKS: (&str, &str) = (
    "Group stacked pull requests",
    "Pull requests based on each other's branches sit together under one row.",
);
const SHOW_COMPLETED: (&str, &str) = (
    "Show completed pull requests",
    "Merged, closed and reviewed pull requests stay listed for a day under Completed.",
);
/// The favicon of an account row (LiveFoldersSection.tsx:94).
const ACCOUNT_ICON: f32 = 18.0;

/// `LiveFoldersSection` (LiveFoldersSection.tsx:22-55).
pub fn live_folders_section<S: Host>() -> El {
    let source = placeholder_live_folders();
    let source = source.borrow();
    let folders = source.folders();
    let mut section = col().w_full().children(
        SectionHeader::new()
            .anchor(SettingId::AutomationsLiveFolders)
            .build::<S>(),
    );
    section = if folders.is_empty() {
        section.children(group(
            None,
            [Row::<S>::new().title("No live folders yet").build()],
        ))
    } else {
        section.child(
            col()
                .w_full()
                .gap(space::XL)
                .children(folders.iter().filter_map(folder_group::<S>)),
        )
    };
    section = section
        .children(
            SectionHeader::new()
                .title("Connected accounts")
                .description("Live folders read from these accounts.")
                .build::<S>(),
        )
        .children(group(
            None,
            LiveSourceId::ALL.map(|id| account_row::<S>(id, source.account(id))),
        ));
    if source.mocked() {
        section = section.child(
            Text::new("Development build: services are served by ARDIA_TEST liveMock.")
                .size(TypeSize::Caption)
                .tone(|r| r.warning)
                .build()
                .mt(space::ML),
        );
    }
    section
}

/// `FolderGroup` (LiveFoldersSection.tsx:57-74).
fn folder_group<S: Host>(folder: &LiveFolderRow) -> Option<El> {
    let theme = use_theme();
    let profile = placeholder_profiles()
        .into_iter()
        .find(|p| p.id == folder.profile_id)
        .map_or("Profile", |p| p.name);
    let sources: Vec<&str> = folder
        .sources
        .iter()
        .map(|&s| placeholder_source(s).name)
        .collect();
    let (refresh_id, delete_id) = (folder.id.clone(), folder.id.clone());
    let buttons = row()
        .gap(space::S)
        .child(Push::new("Refresh").build(&theme, move |_: &mut S| {
            placeholder_live_folders().borrow_mut().refresh(&refresh_id)
        }))
        .child(
            Push::new("Delete")
                .kind(PushKind::Destructive)
                .build(&theme, move |_: &mut S| {
                    placeholder_live_folders().borrow_mut().delete(&delete_id)
                }),
        );
    let mut rows = vec![
        Row::<S>::new()
            .title(folder.name.clone())
            .description(format!(
                "{profile} · {} · {}",
                sources.join(", "),
                folder.status
            ))
            .child(buttons)
            .build(),
    ];
    if folder.pull_requests {
        let (stacks_id, completed_id) = (folder.id.clone(), folder.id.clone());
        rows.push(folder_option::<S>(
            &folder.id,
            GROUP_STACKS,
            folder.group_stacks,
            move |on| {
                placeholder_live_folders()
                    .borrow_mut()
                    .set_group_stacks(&stacks_id, on)
            },
        ));
        rows.push(folder_option::<S>(
            &folder.id,
            SHOW_COMPLETED,
            folder.show_completed,
            move |on| {
                placeholder_live_folders()
                    .borrow_mut()
                    .set_show_completed(&completed_id, on)
            },
        ));
    }
    group(None, rows)
}

/// `FolderOption` (LiveFoldersSection.tsx:76-83).
fn folder_option<S: Host>(
    folder_id: &str,
    (title, description): (&str, &str),
    value: bool,
    on_change: impl Fn(bool) + 'static,
) -> Option<El> {
    let switch = toggle::<S>(
        &knob(&format!("{folder_id}:{title}")),
        value,
        title,
        move |_, on| on_change(on),
    );
    Row::<S>::new()
        .title(title)
        .description(description)
        .child(switch)
        .build()
}

/// `connectedAs` (LiveFoldersSection.tsx:85-88).
fn connected_as(id: LiveSourceId, account: &Account) -> String {
    match account.name.as_deref() {
        None => account.login.clone(),
        Some(name) if name.is_empty() || name == account.login => account.login.clone(),
        Some(name) if matches!(id, LiveSourceId::Github | LiveSourceId::Gdrive) => {
            format!("{name} ({})", account.login)
        }
        Some(name) => name.to_owned(),
    }
}

/// `AccountRow` (LiveFoldersSection.tsx:90-98).
fn account_row<S: Host>(id: LiveSourceId, account: Option<&Account>) -> Option<El> {
    let theme = use_theme();
    let source = placeholder_source(id);
    let props = FaviconProps {
        size: ACCOUNT_ICON,
        ..FaviconProps::new(source.site)
    };
    let icon = favicon(&*PlaceholderFavicons::themed(theme.dark), &props);
    let anchor = match id {
        LiveSourceId::Github => SettingId::AutomationsGithub,
        LiveSourceId::Bitbucket => SettingId::AutomationsBitbucket,
        LiveSourceId::Notion => SettingId::AutomationsNotion,
        LiveSourceId::Confluence => SettingId::AutomationsConfluence,
        LiveSourceId::Gdrive => SettingId::AutomationsGdrive,
    };
    let row = Row::<S>::new().anchor(anchor).icon(icon).title(source.name);
    let row = match account {
        Some(account) => row
            .description(format!("Connected as {}", connected_as(id, account)))
            .child(Push::new("Disconnect").build(&theme, move |_: &mut S| {
                placeholder_live_folders().borrow_mut().disconnect(id)
            })),
        None => row.child(
            Push::new("Connect…")
                .build(&theme, move |s: &mut S| connect_sheet::open(s.ui_mut(), id)),
        ),
    };
    row.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_shows_its_login_and_a_distinct_name() {
        let account = |name: Option<&str>| Account {
            login: "mantra".to_owned(),
            name: name.map(str::to_owned),
        };
        assert_eq!(connected_as(LiveSourceId::Github, &account(None)), "mantra");
        assert_eq!(
            connected_as(LiveSourceId::Github, &account(Some("mantra"))),
            "mantra"
        );
        assert_eq!(
            connected_as(LiveSourceId::Gdrive, &account(Some("Mantra Patel"))),
            "Mantra Patel (mantra)"
        );
        assert_eq!(
            connected_as(LiveSourceId::Notion, &account(Some("Mantra Patel"))),
            "Mantra Patel"
        );
    }
}
