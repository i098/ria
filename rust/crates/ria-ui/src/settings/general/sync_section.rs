// Ported from ardia apps/browser/src/components/settings/panes/SyncSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// Also ported from ardia apps/browser/src/state/sync/syncDoc.ts (`DATA_TYPES`), state/sync/folderMove.ts
// (`folderMoveMessage`) and state/sync/devices.ts (`deviceDetail`) at 551d3c13c.

//! `SyncSection`: the Sync section of General, off, on or unavailable.
//!
//! Changes from Ardia:
//! - `turnOnSync` answers at once, so the Turn On button has no "Turning On…" state.
//! - `pickSyncFolder`'s prompt is the title of the folder dialog.
//! - `failure` and `moved` live in [`GeneralUi`]; the 30 s tick of the relative times runs in [`super::poll`].

use std::rc::Rc;

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use ria_state::shared::time::ago;
use ria_state::sync::{StateTypes, SyncStatus, SyncedDevice};
use rune::{El, FileDialogOptions, PopupItem, PopupMenu, Tx, el, row};

use super::placeholder::{FolderInfo, FolderMoveResult, now_ms, platform, with_sync};
use super::sync_sheets::{
    add_all_remote_profiles, choose_folder_then_enter, confirm_remove_device, folder_label,
    looking_for_profiles, recovery_kit_sheet, remote_profile_row, show_connect_device,
    show_phrase_entry, show_stop_sync,
};
use super::{GeneralUi, caption, push_tx, show_sheet};
use crate::host::Host;
use crate::settings::form::placeholder::placeholder_profiles;
use crate::settings::form::{ChecklistItem, Row, SectionHeader, checklist, group};
use crate::settings::index::SettingId;
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::{Content, Text, dot, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// `SYNC_ICON` (SyncSection.tsx:291).
const SYNC_ICON: f32 = 28.0;

/// `DATA_TYPES` (syncDoc.ts:9-37): the id and title of each type the platform offers, in order.
pub fn data_types() -> Vec<(&'static str, &'static str)> {
    [
        ("bookmarks", "Bookmarks"),
        ("history", "History"),
        ("tabs", "Open Tabs"),
        ("pinned", "Pinned Tabs and Groups"),
        ("passwords", "Passwords"),
        ("extensions", "Extensions"),
        ("settings", "Settings"),
    ]
    .into_iter()
    .filter(|(id, _)| *id != "passwords" || platform().syncs_passwords)
    .collect()
}

/// `types[id]`.
fn type_on(types: &StateTypes, id: &str) -> bool {
    match id {
        "bookmarks" => types.bookmarks,
        "history" => types.history,
        "tabs" => types.tabs,
        "pinned" => types.pinned,
        "passwords" => types.passwords,
        "extensions" => types.extensions,
        "settings" => types.settings,
        _ => false,
    }
}

/// `statusLine` (SyncSection.tsx:22-39).
pub fn status_line(
    status: SyncStatus,
    last_synced_at: Option<f64>,
    pending: u32,
    now: f64,
) -> String {
    let since = last_synced_at.map(|at| ago(at, now));
    let line = match status {
        SyncStatus::Starting => "Starting up".to_owned(),
        SyncStatus::Updating => "Updating".to_owned(),
        SyncStatus::Offline => "Offline".to_owned(),
        SyncStatus::Stalled | SyncStatus::Locked => match since {
            Some(since) => format!("Not syncing · last synced {since}"),
            None => "Not syncing".to_owned(),
        },
        _ => match since {
            Some(since) if since != "just now" => format!("Updated {since}"),
            _ => "Updated just now".to_owned(),
        },
    };
    match pending {
        0 => line,
        1 => format!("{line} · waiting for 1 file to download"),
        n => format!("{line} · waiting for {n} files to download"),
    }
}

/// `folderMoveMessage` (folderMove.ts:149-174), and whether the move failed.
pub fn folder_move_message(
    result: &FolderMoveResult,
    label: &str,
    previous: &str,
) -> (String, bool) {
    let ok = |text: String| (text, false);
    let failed = |text: &str| (text.to_owned(), true);
    match result {
        FolderMoveResult::Moved => ok(format!(
            "Moved. Sync now uses {label}. The old folder at {previous} stays as it was for devices that still sync through it; delete it once they’ve moved too."
        )),
        FolderMoveResult::Joined => ok(format!(
            "Sync now uses {label}, which already holds this sync data."
        )),
        FolderMoveResult::Same => ok(format!("Sync already uses {label}.")),
        FolderMoveResult::OtherData => failed(
            "That folder holds sync data from a different recovery phrase. Choose an empty folder, or the one your other devices sync through.",
        ),
        FolderMoveResult::Nested => failed(
            "Choose a folder that isn’t inside the current sync folder, and doesn’t hold it.",
        ),
        FolderMoveResult::Arriving => failed(
            "Some sync files are still downloading into the current folder. Try again once they’ve arrived.",
        ),
        FolderMoveResult::Unreadable => failed(
            "The current sync folder can’t be read, so its files can’t be copied. Choose the folder that holds them now.",
        ),
        FolderMoveResult::NotWritable => {
            failed("Ria can’t write to that folder. Choose another one.")
        }
        FolderMoveResult::Busy => failed("Sync is busy. Try again in a moment."),
        FolderMoveResult::Locked => {
            failed("Enter your recovery phrase before moving the sync folder.")
        }
        FolderMoveResult::Failed(message) => (
            format!("Couldn’t move the sync folder: {message}. Sync still uses {previous}."),
            true,
        ),
    }
}

/// `deviceDetail` (devices.ts:35-38).
pub fn device_detail(device: &SyncedDevice, now: f64) -> String {
    let seen = match &device.last_seen {
        Some(at) => format!("last synced {}", ago(at.0, now)),
        None => "hasn’t synced yet".to_owned(),
    };
    let version = device.version.as_ref().map(|v| format!("Ria {v}"));
    std::iter::once(seen)
        .chain(version)
        .chain(device.os.clone())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// `SyncIcon` (SyncSection.tsx:65-72).
fn sync_icon(on: bool) -> El {
    let roles = &use_theme().roles;
    let glyph = symbol(
        "arrow.triangle.2.circlepath",
        13.0,
        WeightName::Semibold,
        if on { roles.on_accent } else { roles.icon },
    );
    if on {
        dot(SYNC_ICON, roles.form_accent, None, Some(glyph))
    } else {
        dot(
            SYNC_ICON,
            roles.control,
            Some((roles.control_border, 1.0)),
            Some(glyph),
        )
    }
}

fn header() -> Option<El> {
    SectionHeader::new().title("Sync").build::<()>()
}

/// `SyncSection` (SyncSection.tsx:41-63).
pub fn sync_section<S: Host>(ui: &GeneralUi) -> Vec<El> {
    let state = with_sync(|x| x.state());
    if state.status == SyncStatus::Unavailable {
        let row = Row::<S>::new()
            .anchor(SettingId::GeneralSync)
            .description("Sync isn’t available in this build.")
            .build();
        return header().into_iter().chain(group(None, [row])).collect();
    }
    if state.enabled {
        sync_on::<S>(ui)
    } else {
        sync_off::<S>(ui)
    }
}

/// `turnOn` (SyncSection.tsx:85-93): a failure shows under the group; a success opens the Recovery Kit.
fn turn_on<S: Host>(s: &mut S, path: &str) {
    s.ui_mut().general.sync_failure = None;
    match with_sync(|x| x.turn_on(path)) {
        Err(error) => s.ui_mut().general.sync_failure = Some(error),
        Ok(()) => show_sheet(s, recovery_kit_sheet::<S>),
    }
}

/// `chooseSyncFolder` alone.
fn choose_folder<S: Host>(tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose Sync Folder".into(),
        ..Default::default()
    };
    tx.open_folder(options, |_: &mut S, answer, _| {
        if let Ok(Some(path)) = answer {
            with_sync(|x| x.set_folder(&path.to_string_lossy()));
        }
    });
}

/// `turnOnAsking` (SyncSection.tsx:98-106): a folder with sync data asks for the phrase, another turns on.
fn turn_on_asking<S: Host>(tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Use Folder".into(),
        ..Default::default()
    };
    tx.open_folder(options, |s: &mut S, answer, _| {
        s.ui_mut().general.sync_failure = None;
        let Ok(Some(path)) = answer else { return };
        let path = path.to_string_lossy().into_owned();
        with_sync(|x| x.set_folder(&path));
        let info = with_sync(|x| x.state().info);
        if info.as_ref().is_some_and(|i| i.has_sync_data) {
            show_phrase_entry(s, info, Some(true));
        } else {
            turn_on(s, &path);
        }
    });
}

/// `enterPhrase` (SyncSection.tsx:107-108).
fn enter_phrase<S: Host>(s: &mut S, tx: &mut Tx, asks_where: bool, info: Option<FolderInfo>) {
    if asks_where {
        choose_folder_then_enter::<S>(tx, Some(true));
    } else {
        show_phrase_entry(s, info, Some(false));
    }
}

const MORE_KEY: &str = "general-sync-more";
const ADVANCED_KEY: &str = "general-sync-advanced";

/// `SyncOff` (SyncSection.tsx:74-168).
fn sync_off<S: Host>(ui: &GeneralUi) -> Vec<El> {
    let theme = use_theme();
    let roles = &theme.roles;
    let state = with_sync(|x| x.state());
    let info = state.info.clone();
    let f = platform();
    let has_data = info.as_ref().is_some_and(|i| i.has_sync_data);
    let asks_where = !f.default_cloud_drive && state.folder.is_none() && !has_data;
    let no_icloud = !asks_where
        && info
            .as_ref()
            .is_some_and(|i| i.path == i.default_path && !i.icloud_available);
    let description = match (&state.error, state.status) {
        (Some(error), SyncStatus::Reset) => error.clone(),
        _ if has_data => "This folder has synced data already. To sync with your other devices, enter the recovery phrase from one of them.".to_owned(),
        _ if asks_where => format!(
            "Off. Your {}s meet in a folder you choose, end-to-end encrypted. Turn On asks where: pick one that {} keeps in sync, or one on a shared drive, and Ria keeps its files in a “Ria Sync” folder there.",
            PLATFORM_TERMS.synced_computer, PLATFORM_TERMS.cloud_drive
        ),
        _ => {
            let place = info
                .as_ref()
                .map(|i| format!("Syncs through {}.", folder_label(&i.path, i.in_icloud)))
                .unwrap_or_default();
            format!(
                "Off. Your {}s meet in a folder you choose, end-to-end encrypted. {place}",
                PLATFORM_TERMS.synced_computer
            )
        }
    };
    let menu_info = info.clone();
    let more = el().key(MORE_KEY).child(push_tx(
        Push::new("More"),
        false,
        move |_: &mut S, tx: &mut Tx| {
            let mut menu = PopupMenu::new()
                .item(PopupItem::new("folder", "Choose Sync Folder…"))
                .separator();
            if has_data {
                menu = menu.item(
                    PopupItem::new("new", "Set Up Without Another Device").enabled(!no_icloud),
                );
            }
            menu = menu.item(PopupItem::new("phrase", "Enter Recovery Phrase…"));
            let info = menu_info.clone();
            tx.popup_menu(menu, MORE_KEY, move |s: &mut S, picked, tx| match picked {
                Some("folder") => choose_folder::<S>(tx),
                Some("new") => {
                    if let Some(i) = &info {
                        turn_on(s, &i.path);
                    }
                }
                Some("phrase") => enter_phrase(s, tx, asks_where, info),
                _ => {}
            });
        },
    ));
    let primary = if has_data {
        let info = info.clone();
        push_tx(
            Push::new("Enter Recovery Phrase…").kind(PushKind::Primary),
            false,
            move |s: &mut S, tx: &mut Tx| enter_phrase(s, tx, asks_where, info.clone()),
        )
    } else {
        let path = info.as_ref().map(|i| i.path.clone());
        push_tx(
            Push::new(if asks_where { "Turn On…" } else { "Turn On" }).kind(PushKind::Primary),
            no_icloud || info.is_none(),
            move |s: &mut S, tx: &mut Tx| {
                if asks_where {
                    turn_on_asking::<S>(tx);
                } else if let Some(path) = &path {
                    turn_on(s, path);
                }
            },
        )
    };
    let mut rows = vec![
        Row::<S>::new()
            .icon(sync_icon(false))
            .anchor(SettingId::GeneralSync)
            .description(description)
            .child(more)
            .child(primary)
            .build(),
    ];
    if no_icloud {
        let mut warning = Row::<S>::new()
            .icon(el().size(28.0, 20.0).center().child(symbol(
                "exclamationmark.icloud",
                14.0,
                WeightName::Regular,
                roles.warning,
            )))
            .title(format!(
                "{} is off on this {}",
                PLATFORM_TERMS.cloud_drive, PLATFORM_TERMS.computer
            ))
            .description(format!(
                "{}, or pick any folder that syncs, like Dropbox.",
                PLATFORM_TERMS.turn_on_cloud_drive
            ));
        if !PLATFORM_TERMS.cloud_drive_settings_url.is_empty() {
            warning = warning.child(push_tx(
                Push::new("Open iCloud Settings"),
                false,
                |_: &mut S, tx: &mut Tx| {
                    let _ = tx.open_url(PLATFORM_TERMS.cloud_drive_settings_url);
                },
            ));
        }
        warning = warning.child(push_tx(
            Push::new("Choose…"),
            false,
            |_: &mut S, tx: &mut Tx| choose_folder::<S>(tx),
        ));
        rows.push(warning.build());
    }
    let mut out: Vec<El> = header().into_iter().chain(group(None, rows)).collect();
    if let Some(failure) = &ui.sync_failure {
        out.push(caption(failure, true));
    }
    out
}

/// `move` (SyncSection.tsx:193-200): pick a folder, move the sync data there and say how it went.
fn move_folder<S: Host>(tx: &mut Tx, info: FolderInfo) {
    let options = FileDialogOptions {
        title: "Move Sync Folder".into(),
        directory: Some(info.path.clone().into()),
        ..Default::default()
    };
    tx.open_folder(options, move |s: &mut S, answer, _| {
        s.ui_mut().general.moved = None;
        let Ok(Some(target)) = answer else { return };
        let target = target.to_string_lossy().into_owned();
        let result = with_sync(|x| x.move_folder(&target));
        let label = folder_label(&target, false);
        let previous = folder_label(&info.path, info.in_icloud);
        s.ui_mut().general.moved = Some(folder_move_message(&result, &label, &previous));
    });
}

/// `SyncOn` (SyncSection.tsx:170-289).
fn sync_on<S: Host>(ui: &GeneralUi) -> Vec<El> {
    let theme = use_theme();
    let roles = &theme.roles;
    let state = with_sync(|x| x.state());
    let info = state.info.clone();
    let now = now_ms();
    let locked = state.status == SyncStatus::Locked;
    let moves = platform().moves_sync_folder;

    let lead = if locked {
        let info = info.clone();
        Push::new("Enter Recovery Phrase…")
            .kind(PushKind::Primary)
            .build(&theme, move |s: &mut S| {
                show_phrase_entry(s, info.clone(), None)
            })
    } else {
        Push::new("Connect Another Device…").build(&theme, show_connect_device::<S>)
    };
    let menu_info = info.clone();
    let advanced = el().key(ADVANCED_KEY).child(push_tx(
        Push::new("Advanced…"),
        false,
        move |_: &mut S, tx: &mut Tx| {
            let mut menu = PopupMenu::new()
                .item(
                    PopupItem::new("kit", "Save Recovery Kit…")
                        .symbol("arrow.down.doc")
                        .enabled(!locked),
                )
                .item(
                    PopupItem::new("copy", "Copy Recovery Code")
                        .symbol("doc.on.doc")
                        .enabled(!locked),
                )
                .separator()
                .item(PopupItem::new("now", "Sync Now").symbol("arrow.triangle.2.circlepath"))
                .item(
                    PopupItem::new(
                        "reveal",
                        format!("Show Sync Folder in {}", PLATFORM_TERMS.file_manager),
                    )
                    .symbol("folder")
                    .enabled(menu_info.as_ref().is_some_and(|i| i.exists)),
                );
            if moves {
                menu = menu.item(
                    PopupItem::new("move", "Move Sync Folder…")
                        .symbol("arrow.right.circle")
                        .enabled(!locked && menu_info.is_some()),
                );
            }
            menu = menu
                .separator()
                .item(PopupItem::new("stop", "Stop Syncing…").symbol("xmark.circle"));
            let info = menu_info.clone();
            tx.popup_menu(menu, ADVANCED_KEY, move |s: &mut S, picked, tx| {
                match (picked, info) {
                    (Some("kit"), _) => show_sheet(s, recovery_kit_sheet::<S>),
                    (Some("copy"), _) => {
                        tx.copy(with_sync(|x| x.recovery_words()).join(" "));
                    }
                    (Some("now"), _) => with_sync(|x| x.sync_now()),
                    (Some("reveal"), Some(i)) => with_sync(|x| x.reveal_folder(&i.path)),
                    (Some("move"), Some(i)) => move_folder::<S>(tx, i),
                    (Some("stop"), _) => show_stop_sync(s),
                    _ => {}
                }
            });
        },
    ));
    let sync_row = Row::<S>::new()
        .icon(sync_icon(!locked))
        .anchor(SettingId::GeneralSync)
        .description(status_line(
            state.status,
            state.last_synced_at,
            state.pending,
            now,
        ))
        .child(lead)
        .child(advanced)
        .build();

    let mut folder_row = Row::<S>::new()
        .anchor(SettingId::GeneralSyncFolder)
        .description(
            info.as_ref()
                .map_or_else(|| " ".to_owned(), |i| folder_label(&i.path, i.in_icloud)),
        );
    if moves {
        let target = info.clone();
        folder_row = folder_row.child(push_tx(
            Push::new("Move…"),
            locked || info.is_none(),
            move |_: &mut S, tx: &mut Tx| {
                if let Some(i) = &target {
                    move_folder::<S>(tx, i.clone());
                }
            },
        ));
    }

    // `synced` and `allTabs` (SyncSection.tsx:214-215): the local profiles that sync, and those with all tabs.
    let synced: Vec<(String, bool)> = placeholder_profiles()
        .iter()
        .filter_map(|p| state.profiles.iter().find(|l| l.id == p.id && l.enabled))
        .map(|l| (l.id.clone(), l.sync_tabs))
        .collect();
    let all_tabs = synced.iter().filter(|(_, tabs)| *tabs).count();
    let mut items: Vec<ChecklistItem<S>> = data_types()
        .into_iter()
        .map(|(id, title)| ChecklistItem {
            key: id.to_owned(),
            label: title.to_owned(),
            value: type_on(&state.types, id),
            mixed: false,
            disabled: false,
            on_change: Rc::new(move |_: &mut S, on| with_sync(|x| x.set_type_synced(id, on))),
        })
        .collect();
    let ids: Vec<String> = synced.iter().map(|(id, _)| id.clone()).collect();
    items.push(ChecklistItem {
        key: "allOpenTabs".to_owned(),
        label: "All open tabs, not just pinned ones".to_owned(),
        value: !synced.is_empty() && all_tabs == synced.len(),
        mixed: all_tabs > 0 && all_tabs < synced.len(),
        disabled: !state.types.tabs || synced.is_empty(),
        on_change: Rc::new(move |_: &mut S, on| {
            for id in &ids {
                with_sync(|x| x.set_open_tabs_synced(id, on));
            }
        }),
    });
    // Ardia passes `description={null}`: no description over the checks.
    let what_syncs = checklist::<S>(
        SettingId::GeneralWhatSyncs,
        Some(Content::Node(el())),
        items,
    );

    let mut devices_row = Row::<S>::new().anchor(SettingId::GeneralSyncDevices);
    if state.devices.is_empty() {
        devices_row = devices_row.description(format!(
            "Just this {} so far. Other devices show here once they sync.",
            PLATFORM_TERMS.computer
        ));
    }
    let mut rows = vec![
        sync_row,
        folder_row.build(),
        what_syncs,
        devices_row.build(),
    ];
    for d in &state.devices {
        let row = if d.current {
            Row::<S>::new()
                .title(format!(
                    "{} (This {})",
                    d.name, PLATFORM_TERMS.computer_title
                ))
                .description(status_line(state.status, state.last_synced_at, 0, now))
        } else {
            let (name, id) = (d.name.clone(), d.id.clone());
            Row::<S>::new()
                .title(d.name.clone())
                .description(device_detail(d, now))
                .child(Push::new("Remove…").build(&theme, move |s: &mut S| {
                    confirm_remove_device(s, name.clone(), id.clone())
                }))
        };
        rows.push(row.build());
    }

    let mut out: Vec<El> = header().into_iter().chain(group(None, rows)).collect();
    if let Some((text, failed)) = &ui.moved {
        out.push(caption(text, *failed));
    }
    let shown_error = state
        .error
        .as_ref()
        .filter(|_| state.status != SyncStatus::Updated);
    if let Some(error) = shown_error {
        out.push(
            row()
                .mt(space::M)
                .gap(space::S)
                .px(space::XXS)
                .child(el().size(14.0, 15.0).center().child(symbol(
                    "exclamationmark.circle.fill",
                    11.0,
                    WeightName::Regular,
                    roles.destructive,
                )))
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        Text::new(error.clone())
                            .size(TypeSize::Caption)
                            .tone(|r| r.text_secondary)
                            .build(),
                    ),
                ),
        );
    }
    let remote = state.remote_profiles;
    if state.joining || !remote.is_empty() {
        let description = if state.joining {
            looking_for_profiles(state.pending)
        } else {
            format!(
                "Add them to this {}. Choose which profiles sync on each profile's page.",
                PLATFORM_TERMS.computer
            )
        };
        let mut remote_header = SectionHeader::new()
            .title("Profiles on your other devices")
            .description(description);
        if remote.iter().filter(|p| p.waiting != Some(true)).count() > 1 {
            let all = remote.clone();
            remote_header = remote_header.action(
                Push::new("Add All").build(&theme, move |_: &mut S| add_all_remote_profiles(&all)),
            );
        }
        out.extend(remote_header.build::<S>());
        out.extend(group(None, remote.iter().map(remote_profile_row::<S>)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_line_counts_the_files_still_downloading() {
        let now = 1_000_000.0;
        assert_eq!(
            status_line(SyncStatus::Updated, Some(now), 0, now),
            "Updated just now"
        );
        assert_eq!(
            status_line(SyncStatus::Stalled, None, 1, now),
            "Not syncing · waiting for 1 file to download"
        );
        assert_eq!(
            status_line(SyncStatus::Updating, None, 3, now),
            "Updating · waiting for 3 files to download"
        );
    }

    #[test]
    fn a_failed_move_is_marked_failed() {
        let (text, failed) = folder_move_message(&FolderMoveResult::Same, "~/Sync", "~/Old");
        assert_eq!(text, "Sync already uses ~/Sync.");
        assert!(!failed);
        assert!(folder_move_message(&FolderMoveResult::Busy, "a", "b").1);
    }
}
