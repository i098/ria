// Ported from ardia apps/browser/src/components/settings/panes/ProfilePasswords.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PasswordsSection` (the Passwords and autofill section of a profile) and `PasswordsPage`.
//!
//! Changes from Ardia:
//! - The query and the import and export notes are the window's [`PasswordsUi`], not React state.
//! - The list reads the placeholder store each frame, so `load` and `onChanged` have nothing to do.
//! - `useGrowingRows` is a fixed cap of [`ROW_CAP`] rows.
//! - The product is Ria, so the 1Password note names Ria.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::browser::plural;
use rune::{El, TextEdit, col};

use super::kept_by_extension::kept_by_extension_note;
use super::password_manager_row::{offer_to_save_handed_over, password_manager_row};
use super::password_sheet::PasswordSheet;
use super::placeholder::{
    AutofillKind, AutofillPrefs, ExportStatus, ImportResult, PasswordManagerSource,
    PasswordsSource, in_applications_folder, placeholder_autofill_prefs,
    placeholder_password_manager, placeholder_passwords, scene_has,
};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::pages::layout::{host_label, matches_query};
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page};
use crate::settings::index::placeholder::placeholder_platform;
use crate::settings::index::{SettingId, SettingsPane, setting};
use crate::settings::window::nav::detail;
use crate::ui::controls::{Knob, Push, PushKind, SearchField, Switch};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{TypeSize, WeightName, space, use_theme};

/// The rows the page draws at most.
// shortcut: a fixed cap instead of `useGrowingRows`, until a real store can hold more logins than this.
pub const ROW_CAP: usize = 200;
/// The width of the search field (ProfilePasswords.tsx:167).
const SEARCH_WIDTH: f32 = 200.0;

/// The window state of the Passwords page.
#[derive(Clone)]
pub struct PasswordsUi {
    pub query: TextEdit,
    pub import_status: String,
    pub export_status: String,
    /// The password sheet that shows, if any.
    pub sheet: Option<PasswordSheet>,
}

impl Default for PasswordsUi {
    /// The scene tokens `no-match`, `sheet` and `edit` of `RIA_PASSWORDS_SCENE` seed a proof render.
    fn default() -> Self {
        let query = if scene_has("no-match") { "zzz" } else { "" };
        let sheet = (scene_has("sheet") || scene_has("edit"))
            .then(|| placeholder_passwords().list().into_iter().next())
            .flatten()
            .map(|saved| PasswordSheet {
                editing: scene_has("edit"),
                ..PasswordSheet::new(saved)
            });
        PasswordsUi {
            query: TextEdit::new(query),
            import_status: String::new(),
            export_status: String::new(),
            sheet,
        }
    }
}

thread_local! {
    /// The knob of each switch of the section, kept across frames.
    static KNOBS: RefCell<HashMap<SettingId, Knob>> = RefCell::new(HashMap::new());
}

/// `passwordManagerAppsNote` (ProfilePasswords.tsx:38-43).
pub fn password_manager_apps_note(computer: &str, in_applications: Option<bool>) -> String {
    let apps = format!(
        "1Password, Bitwarden, KeePassXC and Proton Pass extensions connect to their {computer} apps."
    );
    if in_applications == Some(false) {
        format!(
            "{apps} For 1Password, move Ria to your Applications folder and reopen it (1Password only connects to \
             browsers there), then in the 1Password app open Settings › Browser › Add Browser and choose it."
        )
    } else {
        format!(
            "{apps} For 1Password, add Ria once: in the 1Password app, open Settings › Browser › Add Browser and \
             choose Ria."
        )
    }
}

/// `importCsv`'s note (ProfilePasswords.tsx:106-116). `None` when the user cancelled.
pub fn import_note(result: Result<ImportResult, String>) -> Option<String> {
    match result {
        Ok(ImportResult::Cancelled) => None,
        Ok(ImportResult::Imported { saved, skipped }) => {
            let skipped = if skipped > 0 {
                format!(" {} couldn't be saved.", plural(skipped, "login"))
            } else {
                String::new()
            };
            Some(format!("Imported {}.{skipped}", plural(saved, "password")))
        }
        Err(e) => Some(format!("Couldn't import that file: {e}")),
    }
}

/// `exportCsv`'s note (ProfilePasswords.tsx:118-125).
pub fn export_note(status: &ExportStatus) -> String {
    match status {
        ExportStatus::Succeeded { path } => {
            let folder = path
                .as_deref()
                .and_then(|p| p.rsplit(['/', '\\']).nth(1))
                .unwrap_or("");
            format!("Saved to “{folder}”. Delete the file once you're done with it.")
        }
        ExportStatus::WriteFailed => "Couldn't write the file. Try another folder.".to_owned(),
        ExportStatus::InProgress => "An export is already running.".to_owned(),
        ExportStatus::Cancelled | ExportStatus::ReauthFailed => String::new(),
    }
}

/// A switch row of the section, bound to `on_change`.
fn toggle_row<S: 'static>(
    anchor: SettingId,
    value: bool,
    disabled: bool,
    description: Option<String>,
    on_change: impl Fn(bool) + 'static,
) -> Option<El> {
    let knob = KNOBS.with(|k| k.borrow_mut().entry(anchor).or_default().clone());
    let toggle = Switch::new(value)
        .disabled(disabled)
        .label(setting(anchor).title.clone())
        .build(&use_theme(), &knob, move |_: &mut S, on| on_change(on));
    let mut row = Row::<S>::new().anchor(anchor).child(toggle);
    if let Some(description) = description {
        row = row.description(description);
    }
    row.build()
}

/// `open(detail)` (ProfilePasswords.tsx:52): the profile's detail page in the Settings window.
fn open_detail<S: Host>(profile_id: &str, place: &'static str) -> impl Fn(&mut S) + 'static {
    let profile_id = profile_id.to_owned();
    move |s: &mut S| {
        s.ui_mut().settings.nav.go_to(
            SettingsPane::Profiles,
            Some(profile_id.clone()),
            Some(place.to_owned()),
        )
    }
}

/// `PasswordsSection` (ProfilePasswords.tsx:45-75): the Passwords and autofill section of the profile.
pub fn passwords_section<S: Host>(profile_id: &str) -> El {
    let prefs = placeholder_autofill_prefs();
    let manager = placeholder_password_manager();
    let autofill = prefs.password_autofill().unwrap_or(true);
    let enabled = prefs.enabled();
    let handed_over = offer_to_save_handed_over(&manager.effective(), &manager.manager_plugins());
    let passwords_note = handed_over
        .clone()
        .or_else(|| kept_by_extension_note(Some(autofill), prefs.asked(AutofillKind::Passwords)));
    let rows = [
        password_manager_row::<S>(),
        toggle_row::<S>(
            SettingId::ProfilesOfferToSavePasswords,
            handed_over.is_none() && autofill,
            handed_over.is_some(),
            passwords_note,
            |on| placeholder_autofill_prefs().set_password_autofill(on),
        ),
        Row::<S>::new()
            .anchor(SettingId::ProfilesPasswords)
            .on_press(open_detail::<S>(profile_id, detail::PASSWORDS))
            .build(),
        toggle_row::<S>(
            SettingId::ProfilesAddresses,
            enabled.is_none_or(|e| e.addresses),
            enabled.is_none(),
            kept_by_extension_note(
                enabled.map(|e| e.addresses),
                prefs.asked(AutofillKind::Addresses),
            ),
            |on| placeholder_autofill_prefs().set_autofill(AutofillKind::Addresses, on),
        ),
        Row::<S>::new()
            .anchor(SettingId::ProfilesSavedAddresses)
            .on_press(open_detail::<S>(profile_id, detail::ADDRESSES))
            .build(),
        toggle_row::<S>(
            SettingId::ProfilesCards,
            enabled.is_none_or(|e| e.cards),
            enabled.is_none(),
            kept_by_extension_note(enabled.map(|e| e.cards), prefs.asked(AutofillKind::Cards)),
            |on| placeholder_autofill_prefs().set_autofill(AutofillKind::Cards, on),
        ),
        Row::<S>::new()
            .anchor(SettingId::ProfilesSavedCards)
            .on_press(open_detail::<S>(profile_id, detail::CARDS))
            .build(),
    ];
    col()
        .w_full()
        .gap(space::M)
        .children(
            SectionHeader::new()
                .title("Passwords and autofill")
                .build::<S>(),
        )
        .children(group(None, rows))
}

/// The favicon of `origin` at row size.
fn origin_icon(favicons: &PlaceholderFavicons, origin: &str) -> El {
    favicon(favicons, &FaviconProps::new(origin))
}

/// The Import, Export and Password manager apps rows (ProfilePasswords.tsx:136-150).
fn file_rows<S: Host>(ui: &PasswordsUi) -> Option<El> {
    let theme = use_theme();
    let platform = placeholder_platform();
    let import = Row::<S>::new()
        .title("Import passwords")
        .description(if ui.import_status.is_empty() {
            "From a CSV exported by Chrome, Safari, Firefox, 1Password, Bitwarden…".to_owned()
        } else {
            ui.import_status.clone()
        })
        .child(Push::new("Import CSV…").build(&theme, |s: &mut S| {
            if let Some(note) = import_note(placeholder_passwords().import_csv()) {
                s.ui_mut().passwords.import_status = note;
            }
        }))
        .build();
    let export = platform
        .features
        .exports_bookmarks_and_passwords
        .then(|| {
            Row::<S>::new()
                .title("Export passwords")
                .description(if ui.export_status.is_empty() {
                    "To a CSV file. Anyone who can open the file can read your passwords."
                        .to_owned()
                } else {
                    ui.export_status.clone()
                })
                .child(Push::new("Export CSV…").build(&theme, |s: &mut S| {
                    s.ui_mut().passwords.export_status =
                        export_note(&placeholder_passwords().export_csv());
                }))
                .build()
        })
        .flatten();
    let help = el_box(
        20.0,
        symbol(
            "questionmark.circle",
            15.0,
            WeightName::Regular,
            theme.roles.icon,
        ),
    );
    let apps = Row::<S>::new()
        .icon(help)
        .title("Password manager apps")
        .description(password_manager_apps_note(
            platform.terms.computer,
            in_applications_folder(),
        ))
        .build();
    group(None, [import, export, apps])
}

/// A square of `side` points with `child` in its centre.
fn el_box(side: f32, child: El) -> El {
    rune::el().size(side, side).center().child(child)
}

/// The locked state (ProfilePasswords.tsx:152-162).
fn locked<S: Host>() -> El {
    let theme = use_theme();
    let unlock = placeholder_platform().terms.device_unlock;
    col()
        .w_full()
        .items_center()
        .gap(space::ML)
        .mt(settings_layout::EMPTY_TOP)
        .child(el_box(
            36.0,
            symbol(
                "lock.fill",
                26.0,
                WeightName::Regular,
                theme.roles.text_tertiary,
            ),
        ))
        .child(
            Text::new("Passwords are locked")
                .size(TypeSize::Title)
                .weight(WeightName::Medium)
                .build(),
        )
        .child(
            Text::new(format!("Unlock with {unlock} to see them."))
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(
            Push::new("Unlock")
                .kind(PushKind::Primary)
                .build(&theme, |_: &mut S| placeholder_passwords().unlock()),
        )
}

/// The saved logins and the never-saved origins (ProfilePasswords.tsx:164-196).
fn saved_list<S: Host>(ui: &PasswordsUi) -> El {
    let theme = use_theme();
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let store = placeholder_passwords();
    let list = store.list();
    let query = ui.query.text.as_str();
    let shown: Vec<_> = list
        .iter()
        .filter(|p| matches_query(query, &[&p.origin, &p.username]))
        .collect();
    let search = SearchField::new(
        &ui.query,
        |s: &mut S| &mut s.ui_mut().passwords.query,
        "Search",
    )
    .width(SEARCH_WIDTH)
    .build(&theme);
    let rows: Vec<Option<El>> = if shown.is_empty() {
        vec![
            Row::<S>::new()
                .title(if query.is_empty() {
                    "No saved passwords"
                } else {
                    "No passwords match"
                })
                .build(),
        ]
    } else {
        shown
            .iter()
            .take(ROW_CAP)
            .map(|&p| {
                let saved = p.clone();
                Row::<S>::new()
                    .icon(origin_icon(&favicons, &p.origin))
                    .title(host_label(&p.origin))
                    .description(if p.username.is_empty() {
                        "(no username)".to_owned()
                    } else {
                        p.username.clone()
                    })
                    .on_press(move |s: &mut S| {
                        s.ui_mut().passwords.sheet = Some(PasswordSheet::new(saved.clone()))
                    })
                    .build()
            })
            .collect()
    };
    let mut page = col()
        .w_full()
        .gap(space::M)
        .children(
            SectionHeader::new()
                .title(plural(list.len(), "Saved Password"))
                .action(search)
                .build::<S>(),
        )
        .children(group(None, rows));
    let never = store.never_save();
    if !never.is_empty() {
        let rows = never.iter().map(|origin| {
            let gone = origin.clone();
            Row::<S>::new()
                .icon(origin_icon(&favicons, origin))
                .title(host_label(origin))
                .child(Push::new("Remove").build(&theme, move |_: &mut S| {
                    placeholder_passwords().remove_never_save(&gone)
                }))
                .build()
        });
        page = page
            .children(
                SectionHeader::new()
                    .title("Never saved")
                    .description("Sites where you chose “Never on This Site”.")
                    .build::<S>(),
            )
            .children(group(None, rows));
    }
    page
}

/// `PasswordsPage` (ProfilePasswords.tsx:77-200).
pub fn passwords_page<S: Host>(ui: &PasswordsUi) -> El {
    let terms = placeholder_platform().terms;
    let body = col()
        .w_full()
        .gap(space::M)
        .children(
            SectionHeader::new()
                .title("Passwords")
                .description(format!(
                    "Saved on this {}, separately for each profile, and encrypted with {}.",
                    terms.computer, terms.password_key
                ))
                .build::<S>(),
        )
        .children(file_rows::<S>(ui))
        .child(if placeholder_passwords().unlocked() {
            saved_list::<S>(ui)
        } else {
            locked::<S>()
        });
    profile_sub_page(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_import_note_counts_and_skips() {
        assert_eq!(import_note(Ok(ImportResult::Cancelled)), None);
        assert_eq!(
            import_note(Ok(ImportResult::Imported {
                saved: 1,
                skipped: 0
            }))
            .unwrap(),
            "Imported 1 password."
        );
        assert_eq!(
            import_note(Ok(ImportResult::Imported {
                saved: 3,
                skipped: 2
            }))
            .unwrap(),
            "Imported 3 passwords. 2 logins couldn't be saved."
        );
        assert_eq!(
            import_note(Err("bad header".to_owned())).unwrap(),
            "Couldn't import that file: bad header"
        );
    }

    #[test]
    fn the_export_note_names_the_folder() {
        let saved = ExportStatus::Succeeded {
            path: Some("/Users/you/Downloads/Ria Passwords.csv".to_owned()),
        };
        assert_eq!(
            export_note(&saved),
            "Saved to “Downloads”. Delete the file once you're done with it."
        );
        assert_eq!(export_note(&ExportStatus::Cancelled), "");
        assert_eq!(
            export_note(&ExportStatus::InProgress),
            "An export is already running."
        );
    }

    #[test]
    fn the_apps_note_moves_ria_outside_applications() {
        assert!(
            password_manager_apps_note("Mac", Some(false))
                .contains("move Ria to your Applications folder")
        );
        assert!(password_manager_apps_note("Mac", None).contains("add Ria once"));
    }
}
