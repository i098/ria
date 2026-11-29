// Ported from ardia apps/browser/src/components/settings/rows/advancedRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{SettingSection, WEBKIT_LIMITS_KEYWORDS, row};
use ria_state::settings::SettingsEngineMode;

const NEEDS_AUTOMATIC: &str = "Set Engine to Automatic in General to use this";
const NEEDS_WEBKIT: &str = "Set Engine to Automatic or WebKit in General to use this";

pub(super) fn advanced_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    vec![
        SettingSection::new(
            "Browsing",
            vec![
                row(SettingId::AdvancedShowFullUrl, "Show full URL in the address bar")
                .description("Instead of the site alone.")
                .keywords(&["address", "url", "https"]),
                row(SettingId::AdvancedChromeSettings, "Chromium settings")
                .explained()
                .description("Chrome's own settings, for zoom, fonts, languages and more.")
                .keywords(
                    &[
                        "chrome://settings",
                        "zoom",
                        "page zoom",
                        "font",
                        "font size",
                        "fonts",
                        "accessibility",
                        "languages",
                        "default zoom",
                        "chrome settings",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Performance",
            vec![
                row(SettingId::AdvancedMemorySaver, "Memory Saver")
                .explained()
                .description("How hard Ardia works to free memory.")
                .keywords(
                    &[
                        "sleep",
                        "sleeping tabs",
                        "tab sleeping",
                        "discard",
                        "hibernate",
                        "memory",
                        "ram",
                        "inactive tabs",
                        "unload",
                        "suspend",
                        "performance",
                        "moderate",
                        "balanced",
                        "maximum",
                        "memory savings",
                        "profiles",
                        "launch",
                        "extensions",
                        "lazy",
                        "defer",
                        "load profiles when opened",
                        "idle",
                        "inactive",
                        "timeout",
                        "unload inactive profiles",
                    ],
                ),
                row(SettingId::AdvancedKeepActiveSites, "Keep these sites awake")
                .explained()
                .description("These sites never go to sleep.")
                .keywords(
                    &[
                        "sleep",
                        "never sleep",
                        "keep awake",
                        "exceptions",
                        "discard",
                        "hibernate",
                        "memory saver",
                        "memory",
                        "always keep these sites active",
                    ],
                )
                .shown(|s, _| s.memory_saver)
                .needs("Turn on Memory Saver to use this"),
                row(SettingId::AdvancedBatterySaver, "Battery Saver")
                .keywords(&["energy", "energy saver", "low power mode", "performance", "power"]),
            ],
        ),
        SettingSection::new(
            "Web engine",
            vec![
                row(SettingId::AdvancedPageEngine, "Open pages in")
                .explained()
                .description("Unless a website rule says otherwise.")
                .keywords(
                    &[
                        "engine",
                        "webkit",
                        "chromium",
                        "safari",
                        "drm",
                        "netflix",
                        "fairplay",
                        "widevine",
                        "reset",
                        "recommended",
                        "use recommended default",
                    ],
                )
                .shown(move |s, _| f.web_kit && s.engine_mode == SettingsEngineMode::Automatic)
                .needs(NEEDS_AUTOMATIC),
                row(SettingId::AdvancedWebsiteEngines, "Engine per site")
                .description("Sites that always open in a chosen engine.")
                .keywords(
                    &[
                        "opens in",
                        "site engine",
                        "rule",
                        "webkit",
                        "chromium",
                        "website rules",
                        "drm",
                        "netflix",
                        "disney",
                        "hbo",
                        "max",
                        "prime video",
                        "hulu",
                        "spotify",
                        "apple tv",
                        "apple music",
                        "fairplay",
                        "widevine",
                        "streaming",
                        "tencent video",
                        "v.qq.com",
                        "audible",
                        "audiobooks",
                        "canal+",
                        "canalplus",
                        "mycanal",
                        "youtube tv",
                        "tv.youtube.com",
                        "osn+",
                        "osnplus",
                        "anghami",
                        "open streaming sites in webkit",
                    ],
                )
                .shown(move |s, _| f.web_kit && s.engine_mode == SettingsEngineMode::Automatic)
                .needs(NEEDS_AUTOMATIC),
                row(
                    SettingId::AdvancedOfferWebKitForProtectedVideo,
                    "Offer WebKit when a video won't play",
                )
                .explained()
                .description(
                    "When a Chromium page can't play protected video, Ardia offers to open it in WebKit.",
                )
                .keywords(
                    &[
                        "drm",
                        "protected video",
                        "prompt",
                        "open in webkit",
                        "fairplay",
                        "streaming",
                        "stay on page",
                        "drm prompt",
                    ],
                )
                .shown(move |s, _| f.web_kit && s.engine_mode == SettingsEngineMode::Automatic)
                .needs(NEEDS_AUTOMATIC),
            ],
        ),
        SettingSection::new(
            "Switching engines",
            vec![
                row(
                    SettingId::AdvancedEngineSwitchKeepsPage,
                    "Keep the page on screen while it switches",
                )
                .explained()
                .description(
                    "The old page stays up, at the same scroll position, until the other engine has drawn it, for up to 3 seconds.",
                )
                .keywords(
                    &[
                        "seamless",
                        "swap",
                        "flash",
                        "blank",
                        "reload",
                        "scroll position",
                        "switch engine",
                        "switching engines",
                        "open in webkit",
                        "open in chromium",
                    ],
                )
                .shown(move |_, _| f.web_kit),
                row(
                    SettingId::AdvancedEngineSwitchAsksAboutUnsavedWork,
                    "Ask before reloading a page you've typed in",
                )
                .explained()
                .description(
                    "Switching engines reloads the page, so text you haven't sent can be lost.",
                )
                .keywords(
                    &[
                        "unsaved",
                        "form",
                        "input",
                        "confirm",
                        "warn",
                        "stay on page",
                        "switch engine",
                        "switching engines",
                    ],
                )
                .shown(move |_, _| f.web_kit),
                row(SettingId::AdvancedEngineSwitchCarriesSiteData, "Bring sign-ins along")
                .explained()
                .description(
                    "A page that switches engines takes its site's cookies and saved data with it, so you stay signed in.",
                )
                .keywords(
                    &[
                        "bring sign-ins",
                        "cookies",
                        "site data",
                        "sign in",
                        "logged out",
                        "local storage",
                        "session",
                        "switch engine",
                        "separate sign-ins",
                    ],
                )
                .shown(move |_, _| f.web_kit),
            ],
        ),
        SettingSection::new(
            "WebKit pages",
            vec![
                row(SettingId::AdvancedWebKitFraudWarnings, "Warn about fraudulent websites")
                .explained()
                .description(
                    "WebKit pages check addresses against Google's or Tencent's Safe Browsing lists and warn before a deceptive site opens.",
                )
                .keywords(
                    &[
                        "safe browsing",
                        "phishing",
                        "malware",
                        "fraud",
                        "deceptive",
                        "security",
                        "warning",
                    ],
                )
                .shown(move |s, _| f.web_kit && s.engine_mode != SettingsEngineMode::Chromium)
                .needs(NEEDS_WEBKIT),
                row(SettingId::AdvancedEnginesDiffer, "How engines differ")
                .explained()
                .description("Sign-ins, passkeys, and what WebKit pages can't do.")
                .keywords(
                    &[
                        &[
                        "cookies",
                        "site data",
                        "sign in",
                        "logged out",
                        "separate sign-ins",
                        "extensions",
                        "ad blocker",
                        "ublock",
                        "content blocker",
                        "passkey",
                        "webauthn",
                        "icloud keychain",
                        "passwords app",
                        "security key",
                        "passkeys",
                        "widevine",
                        "streaming",
                    ][..],
                        WEBKIT_LIMITS_KEYWORDS,
                    ]
                .concat(),
                )
                .shown(move |s, _| f.web_kit && s.engine_mode != SettingsEngineMode::Chromium)
                .needs(NEEDS_WEBKIT),
            ],
        ),
        SettingSection::new(
            "Command line and automation",
            vec![
                row(SettingId::AdvancedProgramControl, "Let programs control Ardia")
                .explained()
                .description(
                    "Programs you run, like the ardia command or an agent, can open, read and act in your pages, with your logins.",
                )
                .keywords(
                    &[
                        "control",
                        "cli",
                        "automation",
                        "agent",
                        "stop",
                        "turn control back on",
                        "devtools",
                        "remote debugging",
                        "control pill",
                        "let the ardia command control ardia",
                    ],
                )
                .shown(move |_, _| f.plugins),
                row(SettingId::AdvancedPrograms, "Programs on your PATH")
                .keywords(
                    &[
                        "cli",
                        "command line",
                        "terminal",
                        "shell",
                        "path",
                        "programs",
                        "commands",
                        "plugin programs",
                        "try again",
                        "relink",
                    ],
                )
                .shown(move |_, _| f.plugins),
                row(SettingId::AdvancedArdiaCommand, "ardia command")
                .keywords(
                    &[
                        "cli",
                        "command line",
                        "terminal",
                        "shell",
                        "install",
                        "the ardia command",
                        "devtools",
                        "automation",
                        "remote debugging",
                        "let the ardia command control ardia",
                    ],
                )
                .shown(move |_, _| f.ardia_command && !f.plugins),
                row(SettingId::AdvancedCompactCliPill, "Show the control pill as an icon and Stop")
                .explained()
                .description("While a program drives Ardia, the pill shows just an icon and Stop.")
                .keywords(
                    &[
                        "cli",
                        "control pill",
                        "is controlling",
                        "agent",
                        "claude code",
                        "codex",
                        "hide",
                        "smaller",
                        "compact",
                        "minimize",
                        "indicator",
                        "stop",
                    ],
                )
                .shown(move |_, _| f.ardia_command),
                row(SettingId::AdvancedAutomationRules, "Automation rules")
                .explained()
                .description(
                    "Rules from hooks.json and config.json stay off until you approve them.",
                )
                .keywords(
                    &[
                        "hooks",
                        "hooks.json",
                        "approve",
                        "launchActions",
                        "address bar providers",
                        "rules",
                    ],
                ),
            ],
        ),
    ]
}
