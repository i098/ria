// Ported from ardia apps/browser/src/components/settings/rows/generalRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{
    APP, ENGINE_MODE_ROW, SettingSection, SettingsEnv, WEBKIT_LIMITS_KEYWORDS, row,
};
use ria_state::settings::Settings;

fn sync_on(_: &Settings, env: &SettingsEnv) -> bool {
    env.sync_on
}

pub(super) fn general_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    let t = p.terms;
    vec![
        SettingSection::new(
            "Default browser",
            vec![
                row(SettingId::GeneralDefaultBrowser, "Default browser")
                    .description(format!("Make {APP} your default browser."))
                    .keywords(&["default", "set as default", "links"]),
            ],
        ),
        SettingSection::new(
            "Startup and quitting",
            vec![
                row(
                    SettingId::GeneralOpenAtLogin,
                    format!("Open {APP} at login"),
                )
                .keywords(&["startup", "launch", "login items", "boot"]),
                row(SettingId::GeneralWindowsAndTabs, "When Ardia quits")
                    .description(format!(
                        "What you see the next time you open it. {}",
                        if f.menu_bar {
                            "Closed windows stay in History › Recently Closed."
                        } else {
                            "⇧⌘T reopens closed windows too."
                        }
                    ))
                    .keywords(&[
                        "restore",
                        "session",
                        "reopen",
                        "preserve tabs",
                        "start fresh",
                        "windows and tabs",
                    ]),
                row(SettingId::GeneralAskBefore, "Ask before")
                    .description("Ardia asks before doing any of these.")
                    .keywords(&[
                        "quit",
                        "confirm",
                        "cmd q",
                        "last window",
                        "exit",
                        "warn before quitting",
                        "close window",
                        "warn before closing a window with multiple tabs",
                        "close tab",
                        "warn before closing last tab in a profile",
                        "close group",
                        "folder",
                        "accidentally",
                        "warn before closing a tab group",
                        "warn before moving tabs between profiles",
                        "warn",
                        "last tab",
                        "move tab",
                    ]),
            ],
        ),
        SettingSection::new(
            "Web engine",
            vec![
                row(SettingId::GeneralEngineMode, "Engine")
                    .keywords(&[ENGINE_MODE_ROW.keywords, WEBKIT_LIMITS_KEYWORDS].concat())
                    .shown(move |_, _| f.web_kit),
            ],
        ),
        SettingSection::new(
            "Downloads",
            vec![
                row(SettingId::GeneralDownloadsFolder, "Downloads folder")
                    .description("Where downloaded files are saved.")
                    .keywords(&["download location", "save to", "path", "folder"])
                    .shown(|s, _| !s.separate_download_folders)
                    .needs("Turn off Separate folder for each profile to set one folder here"),
                row(
                    SettingId::GeneralSeparateDownloadFolders,
                    "Separate folder for each profile",
                )
                .description("Each profile saves to its own folder.")
                .keywords(&[
                    "all profiles",
                    "global",
                    "download location",
                    "use these settings for every profile",
                    "per profile",
                ]),
                row(
                    SettingId::GeneralAskWhereToSave,
                    "Ask where to save each file",
                )
                .keywords(&[
                    "download location",
                    "save as",
                    "prompt",
                    "choose folder",
                ]),
            ],
        ),
        SettingSection::new(
            "Content blocking",
            vec![
                row(SettingId::GeneralBlockAds, "Block ads")
                    .keywords(&["ad blocker", "adblock", "ublock origin", "easylist"])
                    .shown(move |_, _| f.content_blocker),
                row(SettingId::GeneralBlockTrackers, "Block trackers")
                    .keywords(&["tracking", "easyprivacy", "fingerprinting"])
                    .shown(move |_, _| f.content_blocker),
                row(SettingId::GeneralBlockCookieBanners, "Block cookie banners")
                    .keywords(&["cookies", "consent", "gdpr", "popups"])
                    .shown(move |_, _| f.content_blocker),
                row(SettingId::GeneralFilterLists, "Filter lists")
                    .explained()
                    .description("Extra filter lists for the blocker.")
                    .keywords(&[
                        "filter lists",
                        "annoyances",
                        "malware",
                        "regional",
                        "ad block settings",
                        "custom filter list",
                        "add filter list",
                        "import list",
                        "subscribe",
                        "advanced settings",
                        "sites without blocking",
                        "allowlist",
                        "exceptions",
                        "hidden elements",
                        "hide element",
                    ])
                    .shown(move |_, _| f.content_blocker),
            ],
        ),
        SettingSection::new(
            "Sync",
            vec![
                row(SettingId::GeneralSync, "Sync")
                    .explained()
                    .description(format!(
                        "Keep your profiles, tabs and settings the same on every {}.",
                        t.synced_computer
                    ))
                    .keywords(&[
                        t.cloud_drive.to_lowercase().as_str(),
                        "recovery phrase",
                        "devices",
                        "turn on sync",
                        "end to end",
                        "encrypted",
                    ]),
                row(SettingId::GeneralSyncFolder, "Sync folder")
                    .keywords(&["icloud drive", "dropbox", "folder"])
                    .shown(sync_on)
                    .needs("Turn on Sync to use this"),
                row(SettingId::GeneralWhatSyncs, "What syncs")
                    .description("What to sync.")
                    .keywords(&[
                        "unpinned tabs",
                        "regular tabs",
                        "today tabs",
                        "arc",
                        "spaces",
                        format!("tabs on every {}", t.synced_computer.to_lowercase()).as_str(),
                        "same tabs",
                        format!("continue on another {}", t.synced_computer.to_lowercase())
                            .as_str(),
                        "sync all open tabs",
                        "open tabs",
                        "data types",
                    ])
                    .shown(sync_on)
                    .needs("Turn on Sync to use this"),
                row(SettingId::GeneralSyncDevices, "Devices")
                    .description("Computers syncing with this one.")
                    .keywords(&["devices", "computers", "macs", "remove device"])
                    .shown(sync_on)
                    .needs("Turn on Sync to use this"),
            ],
        ),
        SettingSection::new(
            "Updates",
            vec![
                row(
                    SettingId::GeneralAutoUpdate,
                    "Install updates automatically",
                )
                .explained()
                .description("Installs updates on the next restart.")
                .keywords(&[
                    "update",
                    "install",
                    "sparkle",
                    "check for updates automatically",
                    "automatic updates",
                ]),
                row(SettingId::GeneralUpdateChannel, "Update channel")
                    .explained()
                    .description("Nightly gets fixes first.")
                    .keywords(&["nightly", "stable", "beta"]),
                row(SettingId::GeneralVersion, "Version").keywords(&[
                    "version",
                    "update",
                    "about",
                    "check for updates now",
                    "engine",
                    "ardiacore",
                    "chromium",
                    "drm",
                    "netflix",
                    "disney",
                    "github",
                    "open source",
                    "gpl",
                    "license",
                    "source code",
                    "credits",
                    "legal",
                    "licenses",
                    "check for updates",
                    "chromium version",
                    "widevine",
                ]),
            ],
        ),
        SettingSection::new(
            "Crash reports",
            vec![
                row(
                    SettingId::GeneralShareDiagnostics,
                    "Share anonymous crash reports",
                )
                .keywords(&[
                    "telemetry",
                    "analytics",
                    "diagnostics",
                    "crash",
                    "share anonymous crash reports and usage stats",
                ]),
                row(SettingId::GeneralCrashDetails, "Details")
                    .description("What's sent and what's kept on this computer.")
                    .keywords(&[
                        "telemetry",
                        "data collection",
                        "analytics",
                        "usage data",
                        "what's sent",
                        "install id",
                        "identity",
                        "reset id",
                        "avatar",
                        "anonymous name",
                        "your anonymous id",
                        "view my data",
                        "local copy",
                        "export",
                        "download my data",
                        "telemetry log",
                        "diagnostics",
                        "events",
                        "the last 7 days",
                        "whats sent",
                        "anonymous id",
                        "logs",
                        "privacy",
                    ]),
            ],
        ),
        SettingSection::new(
            "Import",
            vec![
                row(
                    SettingId::GeneralImportBrowser,
                    "Import from another browser",
                )
                .description(format!(
                    "From Chrome, Arc, {}, Firefox and more.",
                    if f.hidden_browser_sources.contains(&"safari") {
                        "Edge"
                    } else {
                        "Safari"
                    }
                ))
                .keywords(&[
                    "migrate",
                    "switch",
                    "transfer",
                    "import from another browser",
                    "setup code",
                    "demo",
                    "ardia.dev",
                    "preset",
                    "arc",
                    "layout",
                    "apply a setup code",
                ]),
                row(SettingId::GeneralRedoSetup, format!("Set up {APP} again"))
                    .explained()
                    .description("Run setup again, starting from your current settings.")
                    .keywords(&[
                        "onboarding",
                        "setup",
                        "redo",
                        "welcome",
                        "start over",
                        "walkthrough",
                        "first run",
                    ]),
            ],
        ),
    ]
}
