// Ported from ardia apps/browser/src/components/settings/rows/tabRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::{Platform, new_tab_opens_of};
use super::types::{SettingSection, SettingsEnv, row};
use ria_state::settings::{Settings, SettingsNewTabOpens};

fn in_sidebar(_: &Settings, env: &SettingsEnv) -> bool {
    !env.top
}

pub(super) fn tab_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    vec![
        SettingSection::new(
            "Layout",
            vec![
                row(SettingId::TabsLayout, "Tab layout")
                .description("In the sidebar or across the top.")
                .keywords(&["vertical tabs", "horizontal tabs", "top tabs", "sidebar"]),
                row(SettingId::TabsSidebarSide, "Sidebar position")
                .description("Left, like Dia, or right, like Arc.")
                .keywords(
                    &[
                        "right",
                        "left",
                        "side",
                        "position",
                        "flip",
                        "mirror",
                        "sidebar on the right",
                        "right sidebar",
                        "arc",
                    ],
                )
                .shown(in_sidebar),
                row(SettingId::TabsAutoHideTabs, "Auto-hide tabs")
                .explained()
                .description(
                    "Tabs slide away until you point at the window's edge. ⌘S toggles them in one window.",
                )
                .keywords(
                    &[
                        "hide tabs",
                        "hide sidebar",
                        "show sidebar",
                        "toggle sidebar",
                        "hide tab bar",
                        "tab strip",
                        "top tabs",
                        "focus mode",
                        "full screen",
                        "zen",
                    ],
                ),
                row(SettingId::TabsHideToolbarWhileScrolling, "Hide toolbar while scrolling")
                .description("Scrolling down shrinks the toolbar to a thin strip.")
                .keywords(
                    &[
                        "hide toolbar",
                        "auto hide toolbar",
                        "toolbar hides",
                        "address bar hides",
                        "collapse",
                        "compact",
                        "scroll",
                        "shrink",
                        "shrinking",
                        "address bar shrinks",
                        "toolbar shrinks",
                        "page shifts",
                        "page jumps",
                    ],
                ),
                row(SettingId::TabsButtons, "Buttons")
                .explained()
                .description("Hide Tabs and Clear in the sidebar.")
                .keywords(
                    &[
                        "toggle sidebar",
                        "sidebar button",
                        "hide tabs button",
                        "show the hide tabs button",
                        "clear unpinned tabs",
                        "close all tabs",
                        "clear today",
                        "divider",
                        "arc",
                        "show clear button",
                        "clear button",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Tabs and Top Apps",
            vec![
                row(SettingId::TabsBadges, "Badges")
                .explained()
                .description("Unread counts on tabs, and playing or muted on Top Apps.")
                .keywords(
                    &[
                        "unread",
                        "badge",
                        "badges",
                        "bubble",
                        "bubbles",
                        "count",
                        "notification",
                        "notifications",
                        "notis",
                        "dot",
                        "red",
                        "gmail",
                        "inbox",
                        "messages",
                        "arc",
                        "show unread counts on tabs",
                        "pinned tiles",
                        "favorites",
                        "indicators",
                        "unread count",
                        "speaker",
                        "audio",
                        "muted",
                        "playing",
                        "clean",
                        "dia",
                        "show tab status on top apps",
                        "unread counts",
                        "tab status",
                    ],
                ),
                row(SettingId::TabsSleepingTabs, "Sleeping and unloaded tabs")
                .description("How tabs whose page isn't loaded look.")
                .keywords(
                    &[
                        "unloaded",
                        "asleep",
                        "sleeping",
                        "discarded",
                        "dim",
                        "grey",
                        "gray",
                        "inactive",
                        "pinned",
                        "closed",
                        "fade icons of unloaded tabs",
                        "strikethrough",
                        "strike",
                        "line through",
                        "crossed out",
                        "memory saver",
                        "title",
                        "strike through sleeping tabs",
                        "fade",
                        "strike through",
                    ],
                ),
                row(SettingId::TabsKeepTopAppsRunning, "Keep Top Apps running when closed")
                .explained()
                .description(
                    "⌘W switches away but keeps the page loaded, so notifications still arrive.",
                )
                .keywords(
                    &[
                        "top apps",
                        "pinned tiles",
                        "favorites",
                        "essentials",
                        "cmd w",
                        "close",
                        "unload",
                        "keep loaded",
                        "keep running",
                        "background",
                        "arc",
                    ],
                ),
                row(SettingId::TabsClosedTopAppTiles, "Draw tiles for closed Top Apps")
                .explained()
                .description("Off, Top Apps that aren't open show a faded icon.")
                .keywords(
                    &[
                        "pinned tiles",
                        "favorites",
                        "top apps",
                        "tile",
                        "tiles",
                        "background",
                        "closed",
                        "open",
                        "unloaded",
                        "faded",
                        "contrast",
                        "prominent",
                        "quiet",
                        "subtle",
                        "dia",
                    ],
                ),
                row(SettingId::TabsBalancedTopApps, "Grow Top Apps as the sidebar widens")
                .explained()
                .description("Up to four per row, sized to the sidebar, like Arc.")
                .keywords(&["pinned tiles", "favorites", "grid", "columns", "rows", "arc"])
                .shown(in_sidebar),
                row(SettingId::TabsTopAppFolders, "Make folders in Top Apps")
                .explained()
                .description("Hold one Top App over another to make a folder.")
                .keywords(
                    &[
                        "folder",
                        "folders",
                        "top apps",
                        "pinned tiles",
                        "favorites",
                        "group",
                        "tile folder",
                        "stack",
                    ],
                ),
                row(SettingId::TabsTabReorderHaptics, "Haptic feedback when reordering tabs")
                .description(
                    "The trackpad ticks as a dragged tab moves to a new place or over another window.",
                )
                .keywords(
                    &[
                        "haptic",
                        "haptics",
                        "trackpad",
                        "force touch",
                        "tick",
                        "vibration",
                        "feedback",
                        "drag",
                        "reorder",
                        "move tabs",
                    ],
                )
                .shown(move |_, _| f.haptics),
                row(SettingId::TabsSwipeBetweenTabs, "Swipe between tabs")
                .description(
                    "Swipe left or right with two fingers on the address bar to go to the tab above or below.",
                )
                .keywords(
                    &[
                        "swipe",
                        "gesture",
                        "trackpad",
                        "two fingers",
                        "next tab",
                        "previous tab",
                        "toolbar",
                        "address bar",
                        "scroll",
                    ],
                )
                .shown(move |_, _| f.trackpad_gestures),
                row(SettingId::TabsShowTabHoverMenu, "Show tab hover menu")
                .description("Rest on a tab to see its address and quick actions.")
                .keywords(
                    &[
                        "hover",
                        "hover card",
                        "popup",
                        "pop-up",
                        "tooltip",
                        "tab actions",
                        "reset",
                        "distracting",
                        "dia",
                    ],
                ),
                row(
                    SettingId::TabsShowFullUrlInTabHoverMenu,
                    "Show full address in tab hover menu",
                )
                .description("Off, it shows only the domain.")
                .keywords(
                    &[
                        "hover",
                        "hover card",
                        "popup",
                        "url",
                        "address",
                        "link",
                        "domain",
                        "full url",
                        "path",
                    ],
                ),
                row(SettingId::TabsAutoPictureInPicture, "Automatic Picture in Picture")
                .description("Videos and calls pop out when you switch tabs or leave the window.")
                .keywords(&["pip", "video", "floating", "mini player"]),
                row(SettingId::TabsPlayingNowAcrossProfiles, "Keep Playing now across profiles")
                .explained()
                .description(
                    "Media playing in one profile stays in the sidebar of every profile, like Arc's spaces.",
                )
                .keywords(
                    &[
                        "playing now",
                        "now playing",
                        "media card",
                        "media controls",
                        "sidebar player",
                        "music",
                        "spotify",
                        "youtube",
                        "spaces",
                        "swipe",
                        "follow",
                        "persist",
                        "every space",
                        "all spaces",
                        "arc",
                    ],
                ),
                row(SettingId::TabsVideoUpscaling, "Video upscaling")
                .description(
                    "Sharpens low-resolution video in the tab you're watching, on Apple silicon.",
                )
                .keywords(&["super resolution", "sharpen", "video quality"])
                .shown(move |_, _| f.video_upscaling),
            ],
        ),
        SettingSection::new(
            "New tabs",
            vec![
                row(SettingId::TabsNewTabOpens, "New tab opens")
                .description("Command Bar opens over the page when you press ⌘T, like Arc.")
                .keywords(&["new tab page", "command bar", "cmd t"]),
                row(SettingId::TabsNewTabUrl, "Custom address")
                .explained()
                .description(
                    "A page to open instead of the New Tab page. Leave empty for the default.",
                )
                .keywords(
                    &[
                        "custom new tab",
                        "new tab url",
                        "home page",
                        "homepage",
                        "start page",
                        "custom url",
                        "cmd t",
                        "new tab page address",
                    ],
                )
                .shown(|s, _| new_tab_opens_of(s) == SettingsNewTabOpens::Page)
                .needs("Set New tab opens to New Tab page"),
                row(SettingId::TabsNewTabPosition, "Add new tabs")
                .description("Where ⌘T puts the new tab.")
                .keywords(
                    &[
                        "new tab position",
                        "next to current tab",
                        "after current tab",
                        "beside",
                        "right of",
                        "below",
                        "adjacent",
                        "end",
                        "left",
                        "top",
                        "bottom",
                        "order",
                        "cmd t",
                        "new tab button",
                        "plus",
                        "+",
                        "sticky",
                        "docked",
                        "position",
                    ],
                ),
                row(SettingId::TabsAppLinksFirst, "Put links from other apps first")
                .explained()
                .description("They go to the top, just below your pinned tabs.")
                .keywords(
                    &[
                        "external links",
                        "other apps",
                        "default browser",
                        "top",
                        "first",
                        "left",
                        "position",
                    ],
                ),
                row(SettingId::TabsShareTabsAcrossWindows, "Share tabs across windows")
                .explained()
                .description("Every window shows the same tabs, like Arc.")
                .keywords(
                    &[
                        "arc",
                        "multiple windows",
                        "same tabs",
                        "sync windows",
                        "shared sidebar",
                        "unpinned",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Links",
            vec![
                row(
                    SettingId::TabsOpenLinksInLittleArdia,
                    "Open links from other apps in Little Ardia",
                )
                .keywords(
                    &[
                        "little ardia",
                        "little arc",
                        "arc",
                        "little window",
                        "small window",
                        "mini window",
                        "external links",
                        "links from other apps",
                        "open links",
                        "discord",
                        "slack",
                        "mail",
                        "messages",
                    ],
                ),
                row(
                    SettingId::TabsLittleArdiaOpensNewTabLinks,
                    "Keep new-tab links inside a Little Ardia window",
                )
                .explained()
                .description(
                    "A link in Little Ardia that would open a new tab loads right there. ⌘-click still opens it behind.",
                )
                .keywords(&["target blank", "new tab", "links", "inside"])
                .shown(move |_, _| f.keeps_new_tab_links_in_little_ardia),
                row(
                    SettingId::TabsLittleArdiaShortcutFromAnyApp,
                    "Shortcut opens Little Ardia from other apps",
                )
                .explained()
                .description(
                    "New Little Ardia Window's shortcut opens Little Ardia while another app is in front. Off, that app keeps the shortcut.",
                )
                .keywords(
                    &[
                        "global shortcut",
                        "global hotkey",
                        "hotkey",
                        "shortcut",
                        "any app",
                        "other apps",
                        "system wide",
                        "option command n",
                        "new little ardia window",
                    ],
                )
                .shown(move |_, _| f.little_ardia_shortcut_from_any_app),
                row(SettingId::TabsPeekLinksToOtherSites, "Links to other sites open in")
                .explained()
                .description("From Top Apps and pinned tabs.")
                .keywords(
                    &[
                        "peek",
                        "preview",
                        "external links",
                        "other sites",
                        "pinned",
                        "pinned tabs",
                        "top apps",
                        "favorites",
                        "glance",
                        "arc",
                        "zen",
                        "gmail",
                        "target blank",
                        "open a peek window when clicking on links to other sites",
                    ],
                ),
                row(SettingId::TabsNewTabLinksOpenIn, "Links that would open a new tab")
                .explained()
                .description("When you click a link that would open a new tab.")
                .keywords(
                    &[
                        "peek",
                        "new tab",
                        "target blank",
                        "links",
                        "preview",
                        "open links",
                        "open new-tab links in",
                    ],
                ),
                row(SettingId::TabsPopupsOpenAsTabs, "Open pop-ups as tabs")
                .explained()
                .description("Pop-up windows from pages open as tabs instead.")
                .keywords(
                    &[
                        "popup",
                        "pop-up",
                        "pop up",
                        "window.open",
                        "new window",
                        "outlook",
                        "sign in",
                        "oauth",
                        "as tab",
                        "links",
                        "open pop-up windows as tabs",
                    ],
                ),
                row(SettingId::TabsPeekButtons, "Show Peek buttons")
                .explained()
                .description(
                    "Close, Open as Tab and Split View sit in the Peek's title bar, or float beside it on the left or right.",
                )
                .keywords(
                    &[
                        "peek",
                        "buttons",
                        "close",
                        "expand",
                        "split view",
                        "left",
                        "right",
                        "side",
                        "position",
                        "arc",
                        "zen",
                        "glance",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Clean up",
            vec![
                row(SettingId::TabsCleanUp, "Close unused tabs after")
                .description("Closes tabs you haven't used in this long.")
                .keywords(
                    &[
                        "archive",
                        "auto close",
                        "inactive tabs",
                        "duplicates",
                        "custom",
                        "minutes",
                        "clean up tabs i haven't used in",
                    ],
                ),
                row(SettingId::TabsSuggestCleanUp, "Suggest a clean-up")
                .description("Shows a card once 10 or more tabs go unused.")
                .keywords(
                    &[
                        "upsell",
                        "tidy",
                        "suggestion",
                        "don't show again",
                        "card",
                        "inactive tabs",
                        "suggest cleaning up when tabs pile up",
                    ],
                )
                .shown(|s, _| s.clean_up_inactive_tabs_after_minutes.is_none())
                .needs("Set Close unused tabs after to Never"),
                row(SettingId::TabsTidyTabs, "Tidy Tabs")
                .explained()
                .description("Groups tabs by site once you have more than six.")
                .keywords(
                    &["tidy", "broom", "organize tabs", "group by site", "clean up", "arc max"],
                )
                .shown(in_sidebar),
            ],
        ),
    ]
}
