// Ported from ardia apps/browser/src/components/settings/panes/General.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings General pane (issue #295) and the screen of the route `settings-general`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws panes, the route draws the pane alone on the Settings window fill, as the
//!   Tabs route does, with the Settings sheet slot over it. The `appearance` setting picks the theme.
//! - The `useState` values of the pane and its sheets live in [`GeneralUi`], a field of [`crate::host::Ui`]. A sheet
//!   builder gets no state, so it reads the copy the last view kept ([`shown_ui`]), as the Filter lists sheet does.
//! - The reloads on app activate and window focus have no event in Ria yet: each frame reads the placeholders.
//! - `pickFolder`'s "Use Folder" prompt is the title of the folder dialog: Rune's dialog has no prompt field.
//! - The confirms (`confirm` of state/app/system) are sheets in the Settings sheet slot: Ria has no system alert.
//! - The 30 s refresh of relative times runs in [`poll`], as the Filter lists timers do.

pub mod engine_mode_row;
pub mod placeholder;
pub mod setup_code_row;
pub mod sync_code_frame;
pub mod sync_section;
pub mod sync_sheets;
pub mod updates_section;
pub mod webkit_limits_sheet;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ria_state::settings::SettingsAppearance;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{Cx, El, FileDialogOptions, ScrollSpec, TextEdit, Tx, col, el};

use crate::host::Host;
use crate::route::Route;
use crate::settings::crash_details::{crash_report_details, share_diagnostics_toggle};
use crate::settings::filter_lists::filter_lists_sheet::refresh as refresh_blocker;
use crate::settings::filter_lists::placeholder::FilterListCategory;
use crate::settings::filter_lists::{
    CATEGORIES, filter_lists_page, use_content_blocker, write_blocker,
};
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    ChecklistItem, Row, SectionHeader, begin_frame, checklist, group, pane_sub_page,
    use_settings_colors, with_settings_pane,
};
use crate::settings::index::{SettingId, SettingsPane};
use crate::settings::window::nav::detail;
use crate::settings::window::sheet::{close_settings_sheet, show_settings_sheet};
use crate::ui::controls::{Knob, Lit, PickOption, PopUp, Push, PushKind, Switch};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, theme_for, use_theme, with_theme_override};
use placeholder::{
    FolderInfo, LoginItem, every_profile, general_settings, placeholder_default_browser,
    placeholder_download_settings, placeholder_login_item, platform, set_blocking_category,
    set_downloads_for, set_launch_at_login, update_settings, with_sync,
};

/// `APP` (General.tsx:28).
pub const APP: &str = "Ria";

/// The time between two refreshes of the relative times of Sync (SyncSection.tsx:185-188).
const TICK: f64 = 30.0;

/// The state of the recovery phrase sheet (`PhraseSheet`, SyncSheets.tsx:131-192).
#[derive(Clone, Default)]
pub struct PhraseUi {
    pub text: TextEdit,
    pub error: Option<String>,
    pub joined: bool,
    pub folder: Option<FolderInfo>,
    /// The sheet has a "Change…" button (`onChooseFolder`), and whether it asks for a folder then for the phrase.
    pub change: Option<bool>,
}

/// The pane's state in the host: the fields, notes and sheet states that Ardia keeps in `useState`.
#[derive(Clone, Default)]
pub struct GeneralUi {
    /// `code` of `SetupCodeRow`.
    pub setup_code: TextEdit,
    /// `result` of `SetupCodeRow`: the applied lines, or the error.
    pub setup_result: Option<Result<Vec<String>, String>>,
    /// `failure` of `SyncOff`.
    pub sync_failure: Option<String>,
    /// `moved` of `SyncOn`: the text, and whether the move failed.
    pub moved: Option<(String, bool)>,
    pub phrase: PhraseUi,
    /// `qr` and `words` of `ConnectDeviceSheet`.
    pub qr_shown: bool,
    pub words_shown: bool,
    /// `understood` of `DeleteDataSheet`.
    pub understood: bool,
    /// `saved` of `RecoveryKitSheet`.
    pub kit_saved: Option<String>,
    /// The next refresh of the relative times.
    pub tick: Option<f64>,
}

thread_local! {
    /// The state of the last pane view, for the sheets, whose builders get no state.
    static SHOWN: RefCell<Option<GeneralUi>> = const { RefCell::new(None) };
    static SCENE_DONE: Cell<bool> = const { Cell::new(false) };
    static KNOBS: RefCell<HashMap<&'static str, Knob>> = RefCell::new(HashMap::new());
    static LITS: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
}

/// The state of the last pane view, or a fresh one.
pub fn shown_ui() -> GeneralUi {
    SHOWN.with(|s| s.borrow().clone()).unwrap_or_default()
}

/// The knob of the toggle `key`, kept across frames.
pub(crate) fn knob(key: &'static str) -> Knob {
    KNOBS.with(|k| k.borrow_mut().entry(key).or_default().clone())
}

/// The hover handle of the text button `key`, kept across frames.
pub(crate) fn lit(key: &str) -> Lit {
    LITS.with(|l| {
        l.borrow_mut()
            .entry(key.to_owned())
            .or_insert_with(|| Lit::new(false))
            .clone()
    })
}

/// A push button whose press gets the `Tx`; a disabled one takes no press.
pub(crate) fn push_tx<S: 'static>(
    push: Push,
    disabled: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let built = push.disabled(disabled).build(&use_theme(), |_: &mut S| {});
    if disabled {
        built
    } else {
        built.on_press_tx(on_press)
    }
}

/// `showSettingsSheet`.
pub(crate) fn show_sheet<S: Host>(s: &mut S, sheet: fn() -> El) {
    show_settings_sheet(&mut s.ui_mut().settings, Rc::new(sheet));
}

/// `closeSettingsSheet`.
pub(crate) fn close_sheet<S: Host>(s: &mut S) {
    close_settings_sheet(&mut s.ui_mut().settings);
}

/// A caption under a group (`FAILURE`, SyncSection.tsx:295).
pub(crate) fn caption(text: &str, failed: bool) -> El {
    let text = Text::new(text).size(TypeSize::Caption);
    let text = if failed {
        text.tone(|r| r.destructive)
    } else {
        text.tone(|r| r.text_secondary)
    };
    el().mt(space::M).child(text.build())
}

/// A confirm sheet (`confirm` of state/app/system): title, message, Cancel and the confirm button.
pub(crate) fn confirm_sheet<S: Host>(
    key: &str,
    title: &str,
    message: &str,
    confirm: &str,
    destructive: bool,
    on_confirm: impl Fn(&mut S) + 'static,
) -> El {
    let theme = use_theme();
    let kind = if destructive {
        PushKind::Destructive
    } else {
        PushKind::Primary
    };
    let body = col()
        .w_full()
        .child(dialog_title(
            title,
            None,
            Some(Subtitle::Text(message.to_owned())),
        ))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Cancel").build(&theme, close_sheet::<S>),
                Push::new(confirm)
                    .kind(kind)
                    .build(&theme, move |s: &mut S| {
                        close_sheet(s);
                        on_confirm(s);
                    }),
            ],
        ));
    el().key(key.to_owned())
        .w_full()
        .h_full()
        .child(sheet::<S>(SheetSize::Xs, false, |s: &mut S, _| close_sheet(s)).build(key, || body))
}

/// `homeRelative` (General.tsx:131): the home folder as "~".
pub fn home_relative(path: &str) -> String {
    let Some(rest) = path.strip_prefix("/Users/") else {
        return path.to_owned();
    };
    match rest.find('/') {
        Some(i) => format!("~{}", &rest[i..]),
        None => "~".to_owned(),
    }
}

/// `GeneralPane` (General.tsx:30-55): a detail page, or the sections in order.
pub fn general_pane<S: Host>(state: &S, place_detail: Option<&str>) -> El {
    if place_detail == Some(detail::FILTER_LISTS) {
        return filter_lists_page::<S>(&state.ui().filter_lists);
    }
    if place_detail == Some(detail::CRASH_DETAILS) {
        return pane_sub_page(None, crash_report_details::<S>());
    }
    let ui = &state.ui().general;
    let f = platform();
    let mut out = col().w_full();
    let mut add = |part: Vec<El>| {
        for p in part {
            out = std::mem::replace(&mut out, col()).child(p);
        }
    };
    add(default_browser_section::<S>());
    add(startup_section::<S>());
    if f.web_kit {
        add(section(
            "Web engine",
            [engine_mode_row::engine_mode_row::<S>(
                SettingId::GeneralEngineMode,
            )],
        ));
    }
    add(downloads_section::<S>());
    if f.content_blocker {
        add(content_blocking_section::<S>());
    }
    if f.sync {
        add(sync_section::sync_section::<S>(ui));
    }
    add(updates_section::updates_section::<S>());
    add(crash_reports_section::<S>());
    add(import_section::<S>(ui));
    out
}

/// A section header over one group.
fn section(title: &str, rows: impl IntoIterator<Item = Option<El>>) -> Vec<El> {
    SectionHeader::new()
        .title(title)
        .build::<()>()
        .into_iter()
        .chain(group(None, rows))
        .collect()
}

/// `DefaultBrowserSection` (General.tsx:57-81): only when Ria is not the default browser.
fn default_browser_section<S: Host>() -> Vec<El> {
    if placeholder_default_browser() != Some(false) {
        return Vec::new();
    }
    let title = if platform().sets_default_browser {
        format!("Set {APP} as Default")
    } else {
        format!("Choose in {} Settings…", PLATFORM_TERMS.os)
    };
    let button = Push::new(title)
        .kind(PushKind::Primary)
        .build(&use_theme(), |_: &mut S| {
            placeholder::make_default_browser()
        });
    section(
        "Default browser",
        [Row::<S>::new()
            .anchor(SettingId::GeneralDefaultBrowser)
            .child(button)
            .build()],
    )
}

/// `StartupSection` (General.tsx:83-129).
fn startup_section<S: Host>() -> Vec<El> {
    let theme = use_theme();
    let s = general_settings();
    let login = placeholder_login_item();
    let login_toggle = Switch::new(matches!(
        login,
        LoginItem::Enabled | LoginItem::RequiresApproval
    ))
    .label(format!("Open {APP} at login"))
    .build(&theme, &knob("general.openAtLogin"), |_: &mut S, on| {
        set_launch_at_login(on)
    });
    let mut login_row = Row::<S>::new()
        .anchor(SettingId::GeneralOpenAtLogin)
        .child(login_toggle);
    if login == LoginItem::RequiresApproval {
        login_row = login_row.description(format!(
            "Allow it in {}.",
            PLATFORM_TERMS.login_items_settings
        ));
    }
    let windows = PopUp::new(
        "general-windows-and-tabs",
        if s.restore_session { "keep" } else { "close" },
        vec![
            PickOption::new("keep", "Keep windows and tabs"),
            PickOption::new("close", "Start fresh"),
        ],
    )
    .min_width(190.0)
    .build(&theme, |_: &mut S, v| {
        update_settings(|s| s.restore_session = v == "keep")
    });
    let quit = if platform().quits_with_last_window {
        "Quitting when you close the last window".to_owned()
    } else {
        "Quitting with ⌘Q".to_owned()
    };
    type Field = fn(&mut ria_state::settings::Settings) -> &mut bool;
    let items: [(&str, String, bool, Field); 5] = [
        ("quit", quit, s.warn_before_quitting, |s| {
            &mut s.warn_before_quitting
        }),
        (
            "window",
            "Closing a window with several tabs".to_owned(),
            s.warn_before_closing_window,
            |s| &mut s.warn_before_closing_window,
        ),
        (
            "lastTab",
            "Closing the last tab in a profile".to_owned(),
            s.warn_before_closing_last_tab,
            |s| &mut s.warn_before_closing_last_tab,
        ),
        (
            "group",
            "Closing a tab group".to_owned(),
            s.warn_before_closing_tab_group,
            |s| &mut s.warn_before_closing_tab_group,
        ),
        (
            "move",
            "Moving tabs to another profile".to_owned(),
            s.warn_before_moving_tabs_to_profile,
            |s| &mut s.warn_before_moving_tabs_to_profile,
        ),
    ];
    let items = items
        .into_iter()
        .map(|(key, label, value, field)| ChecklistItem::<S> {
            key: key.to_owned(),
            label,
            value,
            mixed: false,
            disabled: false,
            on_change: Rc::new(move |_: &mut S, on| update_settings(|s| *field(s) = on)),
        })
        .collect();
    section(
        "Startup and quitting",
        [
            login_row.build(),
            Row::<S>::new()
                .anchor(SettingId::GeneralWindowsAndTabs)
                .child(windows)
                .build(),
            checklist(SettingId::GeneralAskBefore, None, items),
        ],
    )
}

/// `DownloadsSection` (General.tsx:133-191).
fn downloads_section<S: Host>() -> Vec<El> {
    let theme = use_theme();
    let s = general_settings();
    let profile = s.default_profile_id.clone();
    let every = every_profile(&profile);
    // The auto-turn-on of "Separate folder" (General.tsx:155-162).
    if !s.separate_download_folders
        && every.len() > 1
        && placeholder::download_folders_differ(&every)
    {
        update_settings(|s| s.separate_download_folders = true);
    }
    let current = placeholder_download_settings(&profile);
    let locked = current.as_ref().is_none_or(|c| c.managed);
    let description = current.as_ref().map(|c| {
        if c.managed {
            format!("{}, set by your organization.", home_relative(&c.folder))
        } else {
            home_relative(&c.folder)
        }
    });
    let start = current.as_ref().map(|c| c.folder.clone());
    let targets = every.clone();
    let change = push_tx(
        Push::new("Change…"),
        locked,
        move |_: &mut S, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "Use Folder".into(),
                directory: start.clone().map(Into::into),
                ..Default::default()
            };
            let targets = targets.clone();
            tx.open_folder(options, move |_: &mut S, answer, _| {
                if let Ok(Some(path)) = answer {
                    set_downloads_for(Some(&path.to_string_lossy()), None, &targets);
                }
            });
        },
    );
    let mut folder_row = Row::<S>::new()
        .anchor(SettingId::GeneralDownloadsFolder)
        .child(change);
    if let Some(description) = description {
        folder_row = folder_row.description(description);
    }
    let others: Vec<String> = every.iter().filter(|p| **p != profile).cloned().collect();
    let kept = current.clone();
    let separate = Switch::new(s.separate_download_folders)
        .label("Separate folder for each profile")
        .build(
            &theme,
            &knob("general.separateDownloadFolders"),
            move |_: &mut S, on| {
                update_settings(|s| s.separate_download_folders = on);
                if let (false, Some(c)) = (on, kept.as_ref().filter(|c| !c.managed)) {
                    set_downloads_for(Some(&c.folder), Some(c.ask_where_to_save), &others);
                }
            },
        );
    let ask = Switch::new(current.as_ref().is_some_and(|c| c.ask_where_to_save))
        .label(
            crate::settings::index::setting(SettingId::GeneralAskWhereToSave)
                .title
                .clone(),
        )
        .disabled(locked)
        .build(
            &theme,
            &knob("general.askWhereToSave"),
            move |_: &mut S, on| set_downloads_for(None, Some(on), &every),
        );
    section(
        "Downloads",
        [
            folder_row.build(),
            Row::<S>::new()
                .anchor(SettingId::GeneralSeparateDownloadFolders)
                .child(separate)
                .build(),
            Row::<S>::new()
                .anchor(SettingId::GeneralAskWhereToSave)
                .child(ask)
                .build(),
        ],
    )
}

/// `toggleCategory` (General.tsx:195-207), after any confirm.
fn write_category(category: FilterListCategory, on: bool) {
    let (blocker, _) = use_content_blocker();
    if let Some(blocker) = blocker {
        write_blocker(|src| set_blocking_category(src, &blocker, category, on));
    }
}

/// The "Turn Off Ad Blocker?" confirm (General.tsx:198-205).
fn ad_blocker_confirm<S: Host>() -> El {
    confirm_sheet::<S>(
        "general-ad-blocker-confirm",
        "Turn Off Ad Blocker?",
        &format!("{APP}'s Ad Blocker hides ads so pages load faster and feel cleaner."),
        "Turn Off",
        false,
        |_: &mut S| write_category(FilterListCategory::Ads, false),
    )
}

/// `ContentBlockingSection` (General.tsx:193-226).
fn content_blocking_section<S: Host>() -> Vec<El> {
    let theme = use_theme();
    let (blocker, unavailable) = use_content_blocker();
    let mut rows: Vec<Option<El>> = CATEGORIES
        .iter()
        .filter_map(|c| c.anchor.map(|anchor| (c.id, anchor)))
        .map(|(id, anchor)| {
            let on = blocker
                .as_ref()
                .is_some_and(|b| placeholder::category_on(b, id));
            let mut toggle = Switch::new(on)
                .label(crate::settings::index::setting(anchor).title.clone())
                .disabled(blocker.is_none());
            if id == FilterListCategory::Ads {
                // Turning ads off waits for the confirm; Cancel leaves the toggle on.
                toggle = toggle.asks_first();
            }
            let knob = KNOBS.with(|k| k.borrow_mut().entry(anchor.as_str()).or_default().clone());
            let toggle = toggle.build(&theme, &knob, move |s: &mut S, on| {
                if !on && id == FilterListCategory::Ads {
                    show_sheet(s, ad_blocker_confirm::<S>);
                } else {
                    write_category(id, on);
                }
            });
            Row::<S>::new().anchor(anchor).child(toggle).build()
        })
        .collect();
    rows.push(
        Row::<S>::new()
            .anchor(SettingId::GeneralFilterLists)
            .on_press(|s: &mut S| {
                s.ui_mut().settings.nav.go_to(
                    SettingsPane::General,
                    None,
                    Some(detail::FILTER_LISTS.to_owned()),
                )
            })
            .build(),
    );
    if unavailable {
        rows.push(
            Row::<S>::new()
                .title("uBlock Origin isn't answering")
                .description(
                    "Its settings show here once it responds. Pages keep the blocking they had.",
                )
                .child(Push::new("Try Again").build(&theme, |_: &mut S| refresh_blocker()))
                .build(),
        );
    }
    section("Content blocking", rows)
}

/// `CrashReportsSection` (General.tsx:228-238).
fn crash_reports_section<S: Host>() -> Vec<El> {
    section(
        "Crash reports",
        [
            share_diagnostics_toggle::<S>(),
            Row::<S>::new()
                .anchor(SettingId::GeneralCrashDetails)
                .on_press(|s: &mut S| {
                    s.ui_mut().settings.nav.go_to(
                        SettingsPane::General,
                        None,
                        Some(detail::CRASH_DETAILS.to_owned()),
                    )
                })
                .build(),
        ],
    )
}

/// `ImportSection` (General.tsx:240-255).
fn import_section<S: Host>(ui: &GeneralUi) -> Vec<El> {
    let theme = use_theme();
    section(
        "Import",
        [
            Row::<S>::new()
                .anchor(SettingId::GeneralImportBrowser)
                .child(Push::new("Import…").build(&theme, |s: &mut S| {
                    s.ui_mut().open(Route::Import);
                }))
                .build(),
            setup_code_row::setup_code_row::<S>(ui),
            Row::<S>::new()
                .anchor(SettingId::GeneralRedoSetup)
                .child(Push::new("Redo Setup…").build(&theme, |s: &mut S| {
                    s.ui_mut().open(Route::Onboarding);
                }))
                .build(),
        ],
    )
}

/// The scene tokens of the sheets: `engines`, `kit`, `phrase-error`, `words`, `stop` and `delete`.
fn open_scene_sheet<S: Host>(s: &mut S, _rect: [f32; 4], tx: &mut Tx) {
    if SCENE_DONE.replace(true) {
        tx.live_only();
        return;
    }
    let scene = placeholder::scene();
    let has = |t: &str| scene.iter().any(|x| x == t);
    if has("engines") {
        webkit_limits_sheet::show_webkit_limits::<S>(&mut s.ui_mut().settings);
    } else if has("kit") {
        show_sheet(s, sync_sheets::recovery_kit_sheet::<S>);
    } else if has("phrase-error") {
        sync_sheets::show_phrase_entry(s, with_sync(|x| x.state().info), None);
        let ui = &mut s.ui_mut().general.phrase;
        ui.text = TextEdit::new(
            "orbit velvet canyon lemon harbor pixel meadow violin ember quartz tunnel saddle copper glacier radish falcon marble thunder basket willow anchor pepper summit lanterns",
        );
        ui.error =
            sync_sheets::phrase_error(&placeholder::PhraseError::UnknownWord("lanterns".into()));
    } else if has("words") {
        s.ui_mut().general.words_shown = true;
        s.ui_mut().general.qr_shown = true;
        show_sheet(s, sync_sheets::connect_device_sheet::<S>);
    } else if has("stop") {
        show_sheet(s, sync_sheets::stop_sheet::<S>);
    } else if has("delete") {
        show_sheet(s, sync_sheets::delete_data_sheet::<S>);
    }
}

/// The pane's timer, run from the host's poll hook: refresh the relative times of Sync every 30 s while sync is on.
/// True when it fired.
pub fn poll<S: Host>(s: &mut S, tx: &mut Tx) -> bool {
    let now = tx.clock();
    let on = with_sync(|x| x.state().enabled);
    let ui = &mut s.ui_mut().general;
    let fired = match ui.tick {
        _ if !on => {
            ui.tick = None;
            false
        }
        Some(at) if now < at => false,
        due => {
            ui.tick = Some(now + TICK);
            due.is_some()
        }
    };
    if let Some(at) = ui.tick {
        tx.wake_after(Duration::from_secs_f64((at - now).max(0.0)));
    }
    fired
}

/// The pane at the Settings window's place: its detail page, or its sections.
pub fn body<S: Host>(state: &S) -> El {
    SHOWN.with(|s| *s.borrow_mut() = Some(state.ui().general.clone()));
    let place = &state.ui().settings.nav.place;
    let place_detail = (place.pane == SettingsPane::General)
        .then_some(place.detail.as_deref())
        .flatten();
    general_pane::<S>(state, place_detail)
}

/// The screen of the route `settings-general`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let dark = match general_settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::General, || {
            let pane = col()
                .key("settings-general")
                .w_full()
                .h_full()
                .items_center()
                .fill(use_settings_colors().window_fill)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .on_layout_tx(open_scene_sheet::<S>)
                .child(
                    col()
                        .w_full()
                        .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                        .padding(space::XXL)
                        .pb(settings_layout::PANE_BOTTOM)
                        .child(body::<S>(state)),
                );
            let mut root = el().w_full().h_full().child(pane);
            if let Some(sheet) = &state.ui().settings.sheet {
                root = root.child(el().absolute(0.0, 0.0).w_full().h_full().child(sheet()));
            }
            root
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_shows_as_a_tilde() {
        assert_eq!(home_relative("/Users/ana/Downloads"), "~/Downloads");
        assert_eq!(home_relative("/Users/ana"), "~");
        assert_eq!(
            home_relative("/Volumes/Data/Downloads"),
            "/Volumes/Data/Downloads"
        );
    }
}
