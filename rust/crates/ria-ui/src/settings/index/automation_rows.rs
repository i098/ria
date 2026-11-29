// Ported from ardia apps/browser/src/components/settings/rows/automationRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{SettingSection, row};

const LINK_WORDS: &[&str] = &[
    "arc",
    "air traffic control",
    "atc",
    "links from other apps",
    "route links",
    "open links in profile",
    "default browser",
];

pub(super) fn automation_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    vec![
        SettingSection::new(
            "Calendar",
            vec![
                row(SettingId::AutomationsCalendarAccess, "Calendar access")
                    .keywords(&["connect calendar", "google calendar", "outlook", "icloud"])
                    .shown(move |_, _| f.calendar),
                row(SettingId::AutomationsMeetingAlert, "Meeting alert")
                    .keywords(&["reminder", "join", "popup", "show next meeting alert"])
                    .shown(move |_, env| f.calendar && env.calendar_access)
                    .needs("Allow calendar access to use this"),
                row(SettingId::AutomationsMeetingAlertCondition, "Show alerts")
                    .explained()
                    .description("With Always, alerts also show while you're in another app.")
                    .keywords(&["system alerts", "banner"])
                    .shown(move |_, env| f.calendar && env.calendar_access)
                    .needs("Allow calendar access to use this"),
                row(
                    SettingId::AutomationsCalendarPreview,
                    "Show calendar preview",
                )
                .description("Hover a pinned calendar tab to see your day.")
                .keywords(&["hover"])
                .shown(move |_, env| f.calendar && env.calendar_access)
                .needs("Allow calendar access to use this"),
                row(SettingId::AutomationsCountdown, "Countdown to next meeting")
                    .description("How long before a meeting the badge appears.")
                    .keywords(&[
                        "countdown",
                        "minutes",
                        "lead time",
                        "next meeting",
                        "start countdown",
                        "now",
                        "dismiss",
                        "show time to next meeting",
                    ])
                    .shown(move |_, env| f.calendar && env.calendar_access)
                    .needs("Allow calendar access to use this"),
                row(
                    SettingId::AutomationsGroupMeetingTabs,
                    "Group tabs for meetings",
                )
                .description("Joining a call puts its tabs in a group.")
                .keywords(&[
                    "zoom",
                    "meet",
                    "call",
                    "tab groups",
                    "automatically group tabs for meetings",
                    "calendar",
                ])
                .shown(move |_, env| f.calendar && env.calendar_access)
                .needs("Allow calendar access to use this"),
            ],
        ),
        SettingSection::new(
            "Live folders",
            vec![
                row(SettingId::AutomationsLiveFolders, "Live folders")
                    .explained()
                    .description("Right-click the sidebar and choose New Live Folder.")
                    .keywords(&[
                        "new live folder",
                        "hidden",
                        "refresh",
                        "stack",
                        "stacked pull requests",
                        "group stacked pull requests",
                        "completed",
                        "merged",
                        "closed",
                        "show completed pull requests",
                    ]),
                row(SettingId::AutomationsGithub, "GitHub")
                    .description("Your pull requests and review requests.")
                    .keywords(&["pull requests", "connect"]),
                row(SettingId::AutomationsBitbucket, "Bitbucket")
                    .description("Your open pull requests.")
                    .keywords(&["pull requests", "connect"]),
                row(SettingId::AutomationsNotion, "Notion")
                    .description("Recently edited pages.")
                    .keywords(&["documents", "connect"]),
                row(SettingId::AutomationsConfluence, "Confluence")
                    .description("Pages you created, edited or watch.")
                    .keywords(&["documents", "atlassian", "connect"]),
                row(SettingId::AutomationsGdrive, "Google Drive")
                    .description("Recently changed documents.")
                    .keywords(&["documents", "docs", "connect"]),
            ],
        ),
        SettingSection::new(
            "Link routing",
            vec![
                row(SettingId::AutomationsLinkRules, "Rules")
                    .explained()
                    .description("The first rule that matches a link decides where it opens.")
                    .keywords(
                        &[
                            LINK_WORDS,
                            &[
                                "work profile",
                                "rule",
                                "add rule",
                                "tab group",
                                "group",
                                "link rules",
                                "hooks",
                                "hooks.json",
                                "link.opening",
                                "automation",
                                "link hooks from hooks.json",
                            ],
                        ]
                        .concat(),
                    ),
                row(SettingId::AutomationsTestLink, "Test a link")
                    .explained()
                    .description("See where a link would open, without opening it.")
                    .keywords(&[
                        "air traffic control",
                        "atc",
                        "test",
                        "preview",
                        "check",
                        "try a link",
                    ]),
                row(SettingId::AutomationsLinkFallback, "Links no rule catches")
                    .explained()
                    .description("Where links open when no rule decides.")
                    .keywords(&[
                        "everything else",
                        "fallback",
                        "otherwise",
                        "air traffic control",
                        "links from other apps",
                    ]),
                row(SettingId::AutomationsLinkFallbackGroup, "Tab group")
                    .description("The group these links join.")
                    .keywords(&["everything else", "fallback", "tab group", "group"]),
                row(SettingId::AutomationsAppLinks, "Apps that open links")
                    .explained()
                    .description("Sites that open another app without asking first.")
                    .keywords(&[
                        "external apps",
                        "protocol handlers",
                        "zoom links",
                        "apps allowed to open links",
                    ]),
            ],
        ),
    ]
}
