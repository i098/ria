// Ported from ardia apps/browser/src/components/settings/rows/profileRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{SettingSection, SettingsEnv, row};
use ria_state::settings::Settings;

fn sync_on(_: &Settings, env: &SettingsEnv) -> bool {
    env.sync_on
}

pub(super) fn profile_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    let t = p.terms;
    vec![
        SettingSection::new(
            "Profiles",
            vec![
                row(SettingId::ProfilesProfiles, "Profiles")
                .explained()
                .description(
                    "Pick a profile in the bar to change its settings. Drag to reorder. ⌃1–⌃9 switch between them.",
                )
                .keywords(
                    &[
                        "create profile",
                        "new profile",
                        "delete profile",
                        "reorder",
                        "work",
                        "personal",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "For all profiles",
            vec![
                row(SettingId::ProfilesDefaultProfile, "Default profile")
                .description("Used for new windows.")
                .keywords(&["new window"]),
                row(SettingId::ProfilesShowProfileDots, "Show the profile switcher in the sidebar")
                .explained()
                .description("A dot for each profile, or its icon if you gave it one.")
                .keywords(
                    &[
                        "dots",
                        "pager",
                        "profile switcher",
                        "page dots",
                        "sidebar footer",
                        "hide",
                        "show profile dots",
                        "spaces",
                        "space icons",
                        "profile dots",
                        "switcher",
                        "emoji",
                        "symbol",
                        "arc",
                        "show profile icons instead of dots",
                        "profile icons",
                        "switcher in the sidebar shows",
                        "nothing",
                    ],
                ),
                row(SettingId::ProfilesShareTopApps, "Share Top Apps")
                .keywords(&["pinned tabs", "favorites", "essentials", "spaces", "shared"]),
                row(SettingId::ProfilesSpacesFollowAppearance, "Profile colors follow the theme")
                .explained()
                .description("Every profile follows this, whatever its theme says.")
                .keywords(
                    &[
                        "space",
                        "profile theme",
                        "arc theme",
                        "follow system",
                        "profile themes follow this appearance",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "This profile",
            vec![
                row(SettingId::ProfilesThemeColor, "Colour")
                .description(
                    "Pick a theme colour and edit it: colours, intensity, blur, noise and direction.",
                )
                .keywords(
                    &[
                        "theme",
                        "theme colour",
                        "theme color",
                        "color",
                        "gradient",
                        "custom theme",
                        "custom colour",
                        "edit theme",
                        "reset theme",
                        "intensity",
                        "pass-through blur",
                        "noise",
                        "grain",
                        "direction",
                        "tint",
                    ],
                ),
                row(SettingId::ProfilesSyncThisProfile, "Sync this profile")
                .keywords(&["sync profile", "sync"])
                .shown(sync_on)
                .needs("Turn on Sync to use this"),
                row(SettingId::ProfilesProfileDownloadsFolder, "Downloads folder")
                .keywords(&["download location", "save to", "folder"])
                .shown(|s, _| s.separate_download_folders)
                .needs("Turn on Separate folder for each profile in General"),
                row(SettingId::ProfilesPreloadPages, "Preload pages")
                .explained()
                .description("Links open faster, but pages you may never visit are fetched too.")
                .keywords(
                    &[
                        "preload",
                        "prerender",
                        "preconnect",
                        "prefetch",
                        "speed",
                        "faster",
                        "slow connection",
                        "latency",
                        "network predictions",
                    ],
                )
                .shown(move |_, _| f.preload_pages),
                row(SettingId::ProfilesSiteSettings, "Site settings")
                .description("Permissions, autoplay, notifications and zoom.")
                .keywords(
                    &[
                        "camera",
                        "microphone",
                        "location",
                        "popups",
                        "cookies",
                        "javascript",
                        "clear site data",
                        "website settings",
                        "site permissions",
                        "autoplay",
                        "auto play",
                        "videos playing",
                        "stop videos",
                        "media autoplay",
                        "muted autoplay",
                        "block autoplay on every site",
                        "push notifications",
                        "notification prompts",
                        "notification requests",
                        "stop asking",
                        "notification spam",
                        "block requests to send notifications",
                        "zoom levels",
                        "permissions",
                        "notifications",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Search",
            vec![
                row(SettingId::ProfilesSearchEngine, "Search engine")
                .description("Used by the command bar and the New Tab page.")
                .keywords(
                    &["google", "duckduckgo", "bing", "kagi", "ecosia", "default search engine"],
                ),
                row(SettingId::ProfilesOtherEngines, "Other search engines")
                .description("Type a shortcut and press Tab to search a site directly.")
                .keywords(&["custom search", "site search", "keyword"]),
                row(SettingId::ProfilesSuggestWhileTyping, "Suggest while typing")
                .explained()
                .description("Searches and pages from your history.")
                .keywords(
                    &[
                        "autocomplete",
                        "show search suggestions",
                        "history",
                        "visited pages",
                        "browsing history",
                        "hide history",
                        "autofill",
                        "inline completion",
                        "recent pages",
                        "command bar",
                        "omnibox",
                        "suggest pages from history",
                        "search suggestions",
                        "history suggestions",
                    ],
                ),
                row(SettingId::ProfilesShowSelectionSearch, "Search button on selected text")
                .description("Shows a Search button over text you select.")
                .keywords(
                    &[
                        "selection",
                        "selected text",
                        "popover",
                        "popup",
                        "highlight",
                        "show search button when selecting text",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Passwords and autofill",
            vec![
                row(SettingId::ProfilesPasswordManager, "Password manager")
                .description(
                    "Ardia's own, a password manager plugin, or none when an extension handles logins.",
                )
                .keywords(
                    &[
                        "password manager",
                        "passwords app",
                        "passkeys",
                        "verification codes",
                        "2fa",
                        "one time code",
                        "autofill passwords",
                    ],
                )
                .shown(move |_, _| f.system_password_managers && f.plugins),
                row(SettingId::ProfilesOfferToSavePasswords, "Save and fill passwords")
                .description("Offers to save logins and fills saved ones.")
                .keywords(
                    &[
                        "password manager",
                        "logins",
                        "credentials",
                        "keychain",
                        "offer to save and fill passwords",
                    ],
                )
                .shown(move |_, _| f.password_autofill_switch),
                row(SettingId::ProfilesPasswords, "Passwords")
                .description("Saved passwords, import and export.")
                .keywords(
                    &[
                        "csv",
                        "logins",
                        "import passwords",
                        "backup",
                        "export passwords",
                        "saved passwords",
                        "never saved",
                        "1password",
                        "bitwarden",
                        "password manager",
                    ],
                ),
                row(SettingId::ProfilesAddresses, "Save and fill addresses")
                .description("Names, addresses, email addresses and phone numbers.")
                .keywords(&["forms", "contact", "phone", "email", "add address", "addresses"]),
                row(SettingId::ProfilesSavedAddresses, "Saved addresses")
                .description("Names, addresses, email addresses and phone numbers.")
                .keywords(&["edit address", "add address", "contact", "phone", "email"]),
                row(SettingId::ProfilesCards, "Save and fill cards")
                .explained()
                .description(format!("Showing or filling a card asks for {}.", t.device_unlock))
                .keywords(
                    &[
                        "payment",
                        "debit card",
                        "forms",
                        "save and fill credit cards",
                        "credit cards",
                    ],
                ),
                row(SettingId::ProfilesSavedCards, "Saved cards")
                .keywords(&["edit card", "add card", "payment", "credit card", "debit card"]),
            ],
        ),
        SettingSection::new(
            "Extensions",
            vec![
                row(SettingId::ProfilesExtensions, "Installed extensions")
                .description("From the Chrome Web Store. Each profile has its own.")
                .keywords(
                    &[
                        "add ons",
                        "plugins",
                        "installed",
                        "extensions",
                        "install extension",
                        "url",
                        "add from a link",
                        "developer mode",
                        "load unpacked extension",
                    ],
                ),
                row(SettingId::ProfilesWebStore, "Get extensions")
                .description("Add to Ardia installs into this profile.")
                .keywords(&["install extension", "chrome web store"]),
            ],
        ),
        SettingSection::new(
            "Data",
            vec![
                row(SettingId::ProfilesExportBookmarks, "Export bookmarks")
                .description("As an HTML file any browser can import.")
                .keywords(
                    &["backup", "html", "netscape", "bookmarks.html", "save bookmarks", "transfer"],
                )
                .shown(move |_, _| f.exports_bookmarks_and_passwords),
                row(SettingId::ProfilesClearBrowsingData, "Clear browsing data")
                .keywords(&["clear history", "cookies", "cache", "delete data"]),
            ],
        ),
    ]
}
