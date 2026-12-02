// Ported from ardia apps/browser/src/components/settings/panes/SyncSheets.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sheets of Sync: Recovery Kit, recovery phrase, joined, Connect Another Device, Stop and Delete Sync Data, and
//! the remote profile rows that the pane shares with them.
//!
//! Changes from Ardia:
//! - The `useState` values live in [`super::GeneralUi`]; a sheet builder reads them through [`shown_ui`].
//! - The confirms are sheets in the Settings sheet slot: Ria has no system alert.
//! - Ria has no PDF writer, so "Save…" and "Save as Text…" both save the kit as text, and the preview shows the
//!   words of the kit. "Share…" is left out: Ria has no share sheet in Settings yet.
//! - Ria has no QR encoder yet: "Show Code" turns the frame white and shows the recovery phrase in it as text.
//! - `enterRecoveryPhrase` answers at once, so the sheet has no "Connecting…" state.

use std::rc::Rc;

use ria_state::shared::platform_terms::PLATFORM_TERMS;
use ria_state::sync::{RemoteProfile, RemoteProfileColor};
use rune::{El, FileDialogOptions, PopupItem, PopupMenu, Span, Tx, col, el, rich, row, text};

use super::placeholder::{FolderInfo, PhraseError, WORDS, phrase_words, platform, with_sync};
use super::sync_code_frame::{SYNC_CODE_SIZE, sync_code_frame};
use super::{close_sheet, push_tx, shown_ui};
use crate::host::Host;
use crate::profiles::switcher::icons::{BadgeProfile, profile_badge};
use crate::settings::form::{Row, group, use_settings_colors};
use crate::settings::window::sheet::show_settings_sheet;
use crate::ui::controls::{Checkbox, FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{
    ProfileColor, ProfileLook, RadiusName, TypeSize, WeightName, font, radius, use_theme, with_mono,
};

/// Show `build` in the Settings sheet slot.
fn show_with<S: Host>(s: &mut S, build: impl Fn() -> El + 'static) {
    show_settings_sheet(&mut s.ui_mut().settings, Rc::new(build));
}

/// A sheet in the slot, closed by its backdrop or Escape through `on_close`.
fn slot_sheet<S: Host>(
    key: &str,
    size: SheetSize,
    on_close: impl Fn(&mut S) + 'static,
    body: El,
) -> El {
    el().key(key.to_owned())
        .w_full()
        .h_full()
        .child(sheet::<S>(size, true, move |s: &mut S, _| on_close(s)).build(key, || body))
}

fn subtitle(text: impl Into<String>) -> Option<Subtitle> {
    Some(Subtitle::Text(text.into()))
}

/// `Body` (SyncSheets.tsx:29-35): small secondary prose under the title.
fn body_text(text: String) -> El {
    el().mt(space::ML).child(
        Text::new(text)
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .build(),
    )
}

/// The kit as text: what `saveRecoveryKit("text")` writes.
fn kit_text() -> String {
    let words = with_sync(|x| x.recovery_words());
    format!(
        "Ria Recovery Kit\n\nKeep this somewhere safe. With it you can recover your synced data on a new device.\n\nRecovery phrase:\n{}\n",
        words.join(" ")
    )
}

/// `saveRecoveryKit`: ask where, then write the kit; the path lands in `kit_saved`.
fn save_kit<S: Host>(tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Save Recovery Kit".into(),
        file_name: Some("Ria Recovery Kit.txt".into()),
        ..Default::default()
    }
    .filter("Text", &["txt"]);
    tx.save_file(options, |s: &mut S, answer, _| {
        if let Ok(Some(path)) = answer
            && std::fs::write(&path, kit_text()).is_ok()
        {
            s.ui_mut().general.kit_saved = Some(path.to_string_lossy().into_owned());
        }
    });
}

/// The key of the "Other Options" button, the anchor of its menu.
const KIT_MORE_KEY: &str = "general-kit-more";

/// `RecoveryKitSheet` (SyncSheets.tsx:57-105).
pub fn recovery_kit_sheet<S: Host>() -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let ui = shown_ui();
    let warning_text = "Save a copy of your Recovery Kit to another device or to the cloud. You’ll need it if you lose access to this device.";
    let another = warning_text.find("another").unwrap_or(0) as u32;
    let warning = row()
        .gap(space::M)
        .padding(space::ML)
        .mt(space::XL)
        .radius(radius(RadiusName::Panel))
        .fill(use_settings_colors().warning_fill)
        .child(el().size(16.0, 16.0).center().child(symbol(
            "exclamationmark.triangle.fill",
            12.0,
            WeightName::Regular,
            roles.warning,
        )))
        .child(
            el().grow(1.0).min_w(0.0).child(
                rich(
                    warning_text,
                    vec![Span {
                        start: another,
                        end: another + "another".len() as u32,
                        underline: Some(roles.text_primary),
                        ..Span::default()
                    }],
                )
                .font(font(TypeSize::Small))
                .color(roles.text_primary),
            ),
        );
    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .child(dialog_title(
            "Save Your Recovery Kit",
            None,
            subtitle("Your Recovery Kit contains all you need to recover your data should you lose access to this device."),
        ))
        .child(warning);
    if let Some(saved) = &ui.kit_saved {
        left = left.child(body_text(format!(
            "Saved to {}.",
            super::home_relative(saved)
        )));
    }
    // `PREVIEW_FRAME` (SyncSheets.tsx:37): a page of the kit.
    let preview = col()
        .size(168.0, 217.0)
        .radius(radius(RadiusName::Control))
        .border(1.0, roles.group_border)
        .fill(crate::ui::theme::ink::WHITE)
        .padding(space::M)
        .gap(space::S)
        .label("Recovery kit preview")
        .child(
            text("Ria Recovery Kit")
                .font(font(TypeSize::Caption))
                .color(crate::ui::theme::ink::BLACK),
        )
        .child(
            text(with_sync(|x| x.recovery_words()).join(" "))
                .font(with_mono(font(TypeSize::Badge)))
                .color(crate::ui::theme::ink::BLACK),
        );
    let more = el().key(KIT_MORE_KEY).child(push_tx(
        Push::new("Other Options"),
        false,
        |_: &mut S, tx: &mut Tx| {
            let menu = PopupMenu::new()
                .item(PopupItem::new("copy", "Copy").symbol("doc.on.doc"))
                .separator()
                .item(PopupItem::new("text", "Save as Text…").symbol("doc.plaintext"));
            tx.popup_menu(menu, KIT_MORE_KEY, |_: &mut S, picked, tx| match picked {
                Some("copy") => {
                    tx.copy(kit_text());
                }
                Some("text") => save_kit::<S>(tx),
                _ => {}
            });
        },
    ));
    let body = col()
        .w_full()
        .child(row().gap(space::XL).child(left).child(preview))
        .child(dialog_actions(
            Some(more),
            None,
            vec![
                Push::new("Close").build(&theme, close_sheet::<S>),
                push_tx(
                    Push::new("Save…").kind(PushKind::Primary),
                    false,
                    |_: &mut S, tx: &mut Tx| save_kit::<S>(tx),
                ),
            ],
        ));
    slot_sheet::<S>("general-recovery-kit", SheetSize::L, close_sheet::<S>, body)
}

/// `showPhraseEntry` (SyncSheets.tsx:107-109). `change` adds the "Change…" button: true picks a folder and asks
/// again with it (`pickThenEnter`), false chooses the sync folder and asks again without the button.
pub fn show_phrase_entry<S: Host>(s: &mut S, folder: Option<FolderInfo>, change: Option<bool>) {
    s.ui_mut().general.phrase = super::PhraseUi {
        folder,
        change,
        ..Default::default()
    };
    show_with(s, phrase_sheet::<S>);
}

/// `chooseSyncFolder`, then the phrase sheet for the new folder.
pub fn choose_folder_then_enter<S: Host>(tx: &mut Tx, change: Option<bool>) {
    let options = FileDialogOptions {
        title: "Choose Sync Folder".into(),
        ..Default::default()
    };
    tx.open_folder(options, move |s: &mut S, answer, _| {
        if let Ok(Some(path)) = answer {
            with_sync(|x| x.set_folder(&path.to_string_lossy()));
            show_phrase_entry(s, with_sync(|x| x.state().info), change);
        }
    });
}

/// `phraseError` (SyncSheets.tsx:111-129).
pub fn phrase_error(error: &PhraseError) -> Option<String> {
    Some(match error {
        PhraseError::WordCount => "Recovery phrase must be exactly 24 words.".to_owned(),
        PhraseError::UnknownWord(word) => format!("“{word}” is not a valid recovery phrase word."),
        PhraseError::Checksum => "This recovery phrase is not valid. Please check for typos.".to_owned(),
        PhraseError::Mismatch => "This recovery phrase doesn’t match the synced data in this folder. Check the phrase, or choose the folder your other devices sync to.".to_owned(),
        PhraseError::NoData => "There’s no synced data in this folder yet. Choose the folder your other devices sync to, or wait for it to finish downloading.".to_owned(),
        PhraseError::Keychain => format!("Couldn’t save the sync key in {}.", PLATFORM_TERMS.secret_store),
        PhraseError::Unavailable => "Sync isn’t available in this build.".to_owned(),
    })
}

/// `submit` (SyncSheets.tsx:140-151).
fn submit_phrase<S: Host>(s: &mut S) {
    let joining = !with_sync(|x| x.state().enabled);
    let ui = &mut s.ui_mut().general.phrase;
    let Some(folder) = ui.folder.clone() else {
        return;
    };
    if phrase_words(&ui.text.text).len() != WORDS {
        return;
    }
    match with_sync(|x| x.enter_recovery_phrase(&folder.path, &ui.text.text)) {
        Err(error) => ui.error = phrase_error(&error),
        Ok(()) if joining => ui.joined = true,
        Ok(()) => close_sheet(s),
    }
}

/// `PhraseSheet` (SyncSheets.tsx:131-192), or `JoinedSheet` once it joined.
fn phrase_sheet<S: Host>() -> El {
    let ui = shown_ui().phrase;
    if ui.joined {
        return joined_sheet::<S>();
    }
    let theme = use_theme();
    let count = phrase_words(&ui.text.text).len();
    let mut field = TextField::new(
        &ui.text,
        |s: &mut S| {
            let ui = &mut s.ui_mut().general.phrase;
            ui.error = None;
            &mut ui.text
        },
        "Enter your 24-word recovery phrase",
    )
    .multiline()
    .mono()
    .autofocus()
    .keys(FieldKeys {
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| close_sheet(s))),
        ..FieldKeys::default()
    });
    if ui.error.is_some() {
        field = field.invalid();
    }
    let error = Text::new(ui.error.clone().unwrap_or_default()).size(TypeSize::Caption);
    let error = if ui.error.is_some() {
        error.tone(|r| r.destructive)
    } else {
        error.tone(|r| r.text_secondary)
    };
    let counter = Text::new(if count > WORDS {
        "too many words".to_owned()
    } else {
        format!("{count}/{WORDS} words")
    })
    .size(TypeSize::Caption);
    let counter = if count > WORDS {
        counter.tone(|r| r.destructive)
    } else {
        counter.tone(|r| r.text_tertiary)
    };
    let mut body = col()
        .w_full()
        .child(dialog_title(
            "Connect with Recovery Phrase",
            None,
            subtitle("Enter your 24-word recovery phrase to sync with another device."),
        ))
        .child(el().mt(space::L).child(field.build(&theme)))
        .child(
            row()
                .mt(space::S)
                .gap(space::M)
                .child(el().grow(1.0).min_w(0.0).child(error.build()))
                .child(counter.build()),
        );
    if let Some(folder) = &ui.folder {
        let mut folder_row = row()
            .items_center()
            .gap(space::S)
            .mt(space::ML)
            .child(el().size(14.0, 14.0).center().child(symbol(
                "folder",
                11.0,
                WeightName::Regular,
                theme.roles.text_secondary,
            )))
            .child(
                el().grow(1.0).min_w(0.0).child(
                    Text::new(folder_label(&folder.path, folder.in_icloud))
                        .size(TypeSize::Caption)
                        .tone(|r| r.text_secondary)
                        .lines(1)
                        .build(),
                ),
            );
        if let Some(change) = ui.change {
            folder_row = folder_row.child(push_tx(
                Push::new("Change…").kind(PushKind::Plain),
                false,
                move |_: &mut S, tx: &mut Tx| {
                    choose_folder_then_enter::<S>(tx, change.then_some(true))
                },
            ));
        }
        body = body.child(folder_row);
    }
    let ready = count == WORDS && ui.folder.is_some();
    body = body.child(dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, close_sheet::<S>),
            Push::new("Connect")
                .kind(PushKind::Primary)
                .disabled(!ready)
                .build(&theme, submit_phrase::<S>),
        ],
    ));
    slot_sheet::<S>("general-phrase", SheetSize::M, close_sheet::<S>, body)
}

fn sharing_description(p: &RemoteProfile) -> String {
    if p.waiting == Some(true) {
        return "On your other devices. Waiting for the profile it shares data with to sync."
            .to_owned();
    }
    match &p.shares_with {
        None => "On your other devices".to_owned(),
        Some(w) if w.added => format!(
            "On your other devices. Shares data with {}, which is added too.",
            w.name
        ),
        Some(w) => format!("On your other devices. Shares data with {}.", w.name),
    }
}

/// `remoteProfileDescription` (SyncSheets.tsx:201-205).
pub fn remote_profile_description(p: &RemoteProfile) -> String {
    let sharing = sharing_description(p);
    if p.shared_by_others != Some(true) {
        return sharing;
    }
    let sharing = if sharing.ends_with('.') {
        sharing
    } else {
        format!("{sharing}.")
    };
    format!("{sharing} To remove it, first remove the profiles that share its data.")
}

/// `addAllRemoteProfiles` (SyncSheets.tsx:207-209).
pub fn add_all_remote_profiles(profiles: &[RemoteProfile]) {
    for p in profiles.iter().filter(|p| p.waiting != Some(true)) {
        with_sync(|x| x.add_remote_profile(&p.sync_id));
    }
}

/// `confirmRemoveFromSync` (SyncSheets.tsx:211-219).
fn confirm_remove_from_sync<S: Host>(s: &mut S, profile: RemoteProfile) {
    show_with(s, move || {
        let id = profile.sync_id.clone();
        super::confirm_sheet::<S>(
            "general-remove-profile",
            &format!("Remove “{}” from Sync?", profile.name),
            "It leaves this list on all your devices. A device that still has this profile keeps it, and it comes back here.",
            "Remove",
            true,
            move |_: &mut S| with_sync(|x| x.remove_remote_profile(&id)),
        )
    });
}

/// `confirmRemoveDevice` (SyncSheets.tsx:221-229).
pub fn confirm_remove_device<S: Host>(s: &mut S, name: String, id: String) {
    show_with(s, move || {
        let id = id.clone();
        super::confirm_sheet::<S>(
            "general-remove-device",
            &format!("Remove “{name}” from Sync?"),
            "It leaves this list on all your devices, with the tabs it shared. Its data stays on it, and if it still syncs, it comes back here.",
            "Remove",
            true,
            move |_: &mut S| with_sync(|x| x.remove_device(&id)),
        )
    });
}

fn profile_color(color: RemoteProfileColor) -> ProfileColor {
    match color {
        RemoteProfileColor::Plum => ProfileColor::Plum,
        RemoteProfileColor::Blue => ProfileColor::Blue,
        RemoteProfileColor::Purple => ProfileColor::Purple,
        RemoteProfileColor::Pink => ProfileColor::Pink,
        RemoteProfileColor::Red => ProfileColor::Red,
        RemoteProfileColor::Orange => ProfileColor::Orange,
        RemoteProfileColor::Yellow => ProfileColor::Yellow,
        RemoteProfileColor::Green => ProfileColor::Green,
        RemoteProfileColor::Neutral => ProfileColor::Neutral,
    }
}

/// `RemoteProfileRow` (SyncSheets.tsx:231-245).
pub fn remote_profile_row<S: Host>(profile: &RemoteProfile) -> Option<El> {
    let theme = use_theme();
    let badge = profile_badge(
        &BadgeProfile {
            name: profile.name.clone(),
            look: ProfileLook {
                color: profile_color(profile.color),
                custom: None,
            },
            icon: profile.icon.clone(),
        },
        24.0,
    );
    let removed = profile.clone();
    let id = profile.sync_id.clone();
    let buttons = row()
        .gap(space::S)
        .child(
            Push::new("Remove…")
                .disabled(profile.shared_by_others == Some(true))
                .build(&theme, move |s: &mut S| {
                    confirm_remove_from_sync(s, removed.clone())
                }),
        )
        .child(
            Push::new(format!("Add to This {}", PLATFORM_TERMS.computer_title))
                .disabled(profile.waiting == Some(true))
                .build(&theme, move |_: &mut S| {
                    with_sync(|x| x.add_remote_profile(&id))
                }),
        );
    Row::<S>::new()
        .icon(badge)
        .title(profile.name.clone())
        .description(remote_profile_description(profile))
        .child(buttons)
        .build()
}

fn files(pending: u32) -> String {
    if pending == 1 {
        "1 file".to_owned()
    } else {
        format!("{pending} files")
    }
}

/// `lookingForProfiles` (SyncSheets.tsx:247-250).
pub fn looking_for_profiles(pending: u32) -> String {
    let looking = "Looking for the profiles on your other devices…";
    if pending > 0 {
        format!("{looking} Waiting for {} to download.", files(pending))
    } else {
        looking.to_owned()
    }
}

/// `joinedMessage` (SyncSheets.tsx:252-257).
fn joined_message(found: usize, joining: bool, pending: u32, error: Option<&str>) -> String {
    if found > 0 {
        let passwords = if platform().syncs_passwords {
            " and passwords"
        } else {
            ""
        };
        return format!(
            "These profiles are on your other devices. Add them to this {} to sync their pinned tabs, bookmarks, history{passwords} here too.",
            PLATFORM_TERMS.computer
        );
    }
    if let Some(error) = error {
        return error.to_owned();
    }
    if joining {
        return looking_for_profiles(pending);
    }
    format!(
        "Every profile on your other devices is on this {} too.",
        PLATFORM_TERMS.computer
    )
}

/// `JoinedSheet` (SyncSheets.tsx:259-282).
fn joined_sheet<S: Host>() -> El {
    let theme = use_theme();
    let state = with_sync(|x| x.state());
    let remote = state.remote_profiles;
    let error = (state.status == ria_state::sync::SyncStatus::Stalled)
        .then_some(state.error.as_deref())
        .flatten();
    let addable = remote.iter().filter(|p| p.waiting != Some(true)).count();
    let mut body = col().w_full().child(dialog_title(
        &format!("This {} Is Syncing", PLATFORM_TERMS.computer_title),
        None,
        subtitle(joined_message(
            remote.len(),
            state.joining,
            state.pending,
            error,
        )),
    ));
    if !remote.is_empty() {
        body = body.child(
            el().mt(space::XL)
                .w_full()
                .child(group(None, remote.iter().map(remote_profile_row::<S>)).unwrap_or_else(el)),
        );
    }
    let mut actions = vec![
        Push::new("Done")
            .kind(if addable > 1 {
                PushKind::Default
            } else {
                PushKind::Primary
            })
            .build(&theme, close_sheet::<S>),
    ];
    if addable > 1 {
        actions.push(
            Push::new("Add All")
                .kind(PushKind::Primary)
                .build(&theme, move |_: &mut S| add_all_remote_profiles(&remote)),
        );
    }
    body = body.child(dialog_actions(None, None, actions));
    slot_sheet::<S>("general-joined", SheetSize::L, close_sheet::<S>, body)
}

/// `showConnectDevice` (SyncSheets.tsx:284-286): the sheet opens with the code and the words hidden.
pub fn show_connect_device<S: Host>(s: &mut S) {
    let ui = &mut s.ui_mut().general;
    ui.qr_shown = false;
    ui.words_shown = false;
    show_with(s, connect_device_sheet::<S>);
}

/// `ConnectDeviceSheet` (SyncSheets.tsx:288-329).
pub fn connect_device_sheet<S: Host>() -> El {
    let theme = use_theme();
    let ui = shown_ui();
    let words = with_sync(|x| x.recovery_words());
    let code = if ui.qr_shown {
        el().size(SYNC_CODE_SIZE, SYNC_CODE_SIZE).center().child(
            text(words.join(" "))
                .font(with_mono(font(TypeSize::Caption)))
                .color(crate::ui::theme::ink::BLACK),
        )
    } else {
        Push::new("Show Code").build(&theme, |s: &mut S| s.ui_mut().general.qr_shown = true)
    };
    let note = if platform().syncs_with_phone {
        "Click Show Code. On your iPhone, open Ria, tap Sync With Mac, and scan the code. For another Mac, you can also scan it with your iPhone’s camera and paste the words there with Universal Clipboard."
    } else {
        "Click Show Code, then scan it with your phone’s camera to copy the words and enter them on your other computer."
    };
    let mut body = col()
        .w_full()
        .child(dialog_title(
            "Connect Another Device",
            None,
            subtitle(format!(
                "On your other {}, open Ria › Settings › Sync and choose the same sync folder. Then click Enter Recovery Phrase and enter the 24 words of your recovery phrase.",
                PLATFORM_TERMS.synced_computer
            )),
        ))
        .child(
            row()
                .gap(space::XL)
                .mt(space::XL)
                .items_center()
                .child(sync_code_frame(ui.qr_shown, code))
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        Text::new(note)
                            .size(TypeSize::Small)
                            .tone(|r| r.text_secondary)
                            .build(),
                    ),
                ),
        );
    if ui.words_shown {
        // `WORDS_BOX` (SyncSheets.tsx:51): four columns of numbered words, in mono, read across the rows.
        let roles = &theme.roles;
        let mut grid = row()
            .mt(space::XL)
            .padding(space::ML)
            .radius(radius(RadiusName::Tile))
            .fill(roles.group_fill);
        for c in 0..4 {
            let mut column = col().grow(1.0).min_w(0.0);
            for (i, word) in words.iter().enumerate().skip(c).step_by(4) {
                column = column.child(
                    row()
                        .py(space::XS)
                        .gap(space::S)
                        .child(
                            text(format!("{:>2}", i + 1))
                                .font(with_mono(font(TypeSize::Small)))
                                .color(roles.text_tertiary),
                        )
                        .child(
                            text(word.clone())
                                .font(with_mono(font(TypeSize::Small)))
                                .color(roles.text_primary),
                        ),
                );
            }
            grid = grid.child(column);
        }
        body = body.child(grid);
    }
    let copy = words.join(" ");
    let leading = row()
        .gap(space::S)
        .child(
            Push::new(if ui.words_shown {
                "Hide Words"
            } else {
                "Show Words"
            })
            .build(&theme, |s: &mut S| {
                let ui = &mut s.ui_mut().general;
                ui.words_shown = !ui.words_shown;
            }),
        )
        .child(push_tx(
            Push::new("Copy Words"),
            false,
            move |_: &mut S, tx: &mut Tx| {
                tx.copy(copy.clone());
            },
        ));
    body = body.child(dialog_actions(
        Some(leading),
        None,
        vec![
            Push::new("Done")
                .kind(PushKind::Primary)
                .build(&theme, close_sheet::<S>),
        ],
    ));
    slot_sheet::<S>(
        "general-connect-device",
        SheetSize::L,
        close_sheet::<S>,
        body,
    )
}

/// `showStopSync` (SyncSheets.tsx:331-333).
pub fn show_stop_sync<S: Host>(s: &mut S) {
    show_with(s, stop_sheet::<S>);
}

/// `StopSheet` (SyncSheets.tsx:335-347).
pub fn stop_sheet<S: Host>() -> El {
    let theme = use_theme();
    let body = col()
        .w_full()
        .child(dialog_title(
            "Stop Syncing This Device?",
            None,
            subtitle(format!(
                "Syncing will stop on this device. To re-enable sync, you'll need another device that is currently syncing, or the recovery phrase from your Recovery Kit. Everything on this {} stays as it is.",
                PLATFORM_TERMS.computer
            )),
        ))
        .child(dialog_actions(
            Some(Push::new("Save Recovery Kit").build(&theme, |s: &mut S| {
                show_with(s, recovery_kit_sheet::<S>)
            })),
            None,
            vec![
                Push::new("Cancel").build(&theme, close_sheet::<S>),
                Push::new("Stop Syncing")
                    .kind(PushKind::Destructive)
                    .build(&theme, |s: &mut S| {
                        s.ui_mut().general.understood = false;
                        show_with(s, delete_data_sheet::<S>);
                    }),
            ],
        ));
    slot_sheet::<S>("general-stop-sync", SheetSize::S, close_sheet::<S>, body)
}

/// `finish` (SyncSheets.tsx:351-356): stop syncing, deleting the synced data or not, then close.
fn finish<S: Host>(s: &mut S, delete: bool) {
    with_sync(|x| x.stop(delete));
    close_sheet(s);
}

/// `DeleteDataSheet` (SyncSheets.tsx:349-371): closing it keeps the data.
pub fn delete_data_sheet<S: Host>() -> El {
    let theme = use_theme();
    let understood = shown_ui().understood;
    let check = Checkbox::new(understood)
        .label("I understand this cannot be undone")
        .build(
            &theme,
            Some(|s: &mut S, on: bool, _| s.ui_mut().general.understood = on),
        );
    let body = col()
        .w_full()
        .child(dialog_title(
            "Delete Sync Data?",
            None,
            subtitle(format!(
                "Would you also like to permanently delete your synced data from the sync folder? This will stop syncing on all your other devices too. To sync again, you'll need to set up each device from scratch. Your data on each {} stays.",
                PLATFORM_TERMS.synced_computer
            )),
        ))
        .child(el().mt(space::L).child(check))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Keep Sync Data").build(&theme, |s: &mut S| finish(s, false)),
                Push::new("Delete My Sync Data")
                    .kind(PushKind::Destructive)
                    .disabled(!understood)
                    .build(&theme, |s: &mut S| finish(s, true)),
            ],
        ));
    slot_sheet::<S>(
        "general-delete-sync",
        SheetSize::S,
        |s: &mut S| finish(s, false),
        body,
    )
}

/// `folderLabel` (SyncSheets.tsx:373-384).
pub fn folder_label(path: &str, in_icloud: bool) -> String {
    if path.contains('\\') {
        let parts: Vec<&str> = path.split('\\').filter(|p| !p.is_empty()).collect();
        let root = parts
            .iter()
            .position(|p| p.starts_with(PLATFORM_TERMS.cloud_drive));
        return match root {
            Some(root) if in_icloud => std::iter::once(PLATFORM_TERMS.cloud_drive)
                .chain(parts[root + 1..].iter().copied())
                .collect::<Vec<_>>()
                .join(" › "),
            _ => path.to_owned(),
        };
    }
    if in_icloud {
        let rest = path.split("com~apple~CloudDocs").nth(1).unwrap_or_default();
        return std::iter::once("iCloud Drive")
            .chain(rest.split('/').filter(|p| !p.is_empty()))
            .collect::<Vec<_>>()
            .join(" › ");
    }
    super::home_relative(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_labels_name_icloud_drive_and_home() {
        let icloud = "/Users/ana/Library/Mobile Documents/com~apple~CloudDocs/Ria Sync";
        assert_eq!(folder_label(icloud, true), "iCloud Drive › Ria Sync");
        assert_eq!(
            folder_label("/Users/ana/Dropbox/Sync", false),
            "~/Dropbox/Sync"
        );
    }
}
