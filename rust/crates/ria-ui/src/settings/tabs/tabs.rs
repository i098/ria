// Ported from ardia apps/browser/src/components/settings/panes/Tabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `TabsPane`: Layout, Tabs and Top Apps, New tabs, Links and Clean up.
//!
//! Changes from Ardia:
//! - A section is a list of parts, empty when it is hidden; a hidden row builds to `None` (as in `form.rs`).
//! - `NewTabUrlRow` keeps its draft in [`super::TabsUi`], as a text field edits a `TextEdit` of the host state. The
//!   draft follows the saved value as Ardia's `editedFrom` does: a draft made from an older value is replaced by the
//!   saved one before the next edit. Enter saves; the kit `TextField` has no blur event, so leaving the field does
//!   not save (ui/controls/field.rs:16-17).
//! - `keyText("⌘S")` and `keyText("⌘O")` are the macOS text. `APP` is "Ria".

use ria_core::identity::telemetry_wire::js_number_to_string;
use ria_state::kernel::Number;
use ria_state::settings::{
    Settings, SettingsNewTabButtonPosition, SettingsNewTabLinksOpenIn, SettingsNewTabOpens,
    SettingsNewTabPosition, SettingsPeekButtons, SettingsSidebarSide, SettingsTabLayout,
};
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, TextEdit, Tx, col, row};

use super::TabsUi;
use super::clean_up_sheet::show_clean_up_sheet;
use super::placeholder::{
    CUSTOM_CLEAN_UP, DAILY_CLEAN_UP_MINUTES, TabsSettingsSource, choose_scroll_toolbar,
    choose_sidebar_side, choose_tab_layout, clean_up_choices, intern, placeholder_tabs_settings,
    update_settings, valid_custom_new_tab_url,
};
use crate::host::Host;
use crate::settings::appearance::appearance::choice_pop_up;
use crate::settings::form::tokens::MiniWindowSize;
use crate::settings::form::{
    Anchor, AnchorShape, MiniLayout, MiniWindow, MiniWindowLook, PictureChoice, PictureSize, Row,
    SectionHeader, form_field, group, scroll_toolbar_preview, setting_toggle, use_settings_colors,
};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{
    Checkbox, ClickModifiers, FieldKeys, Knob, PickOption, PopUp, SegmentOption, Segmented, Switch,
    TextField,
};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `APP` (Tabs.tsx:21).
const APP: &str = "Ria";

/// `SleepingLook` (Tabs.tsx:28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepingLook {
    Normal,
    Fade,
    Strike,
    Both,
}

/// `SLEEPING_LOOKS` (Tabs.tsx:30-35).
const SLEEPING_LOOKS: &[(SleepingLook, &str)] = &[
    (SleepingLook::Normal, "Look normal"),
    (SleepingLook::Fade, "Fade icon"),
    (SleepingLook::Strike, "Strike through"),
    (SleepingLook::Both, "Both"),
];

/// `NEW_TAB_OPENS` (Tabs.tsx:37-40).
const NEW_TAB_OPENS: [(SettingsNewTabOpens, &str, &str); 2] = [
    (SettingsNewTabOpens::Page, "page", "New Tab page"),
    (SettingsNewTabOpens::CommandBar, "commandBar", "Command bar"),
];

/// `NEW_TABS_DOWN` (Tabs.tsx:42-46).
const NEW_TABS_DOWN: &[(SettingsNewTabPosition, &str)] = &[
    (SettingsNewTabPosition::Bottom, "At the bottom"),
    (SettingsNewTabPosition::Top, "At the top"),
    (
        SettingsNewTabPosition::NextToCurrent,
        "Below the current tab",
    ),
];

/// `NEW_TABS_ACROSS` (Tabs.tsx:48-52).
const NEW_TABS_ACROSS: &[(SettingsNewTabPosition, &str)] = &[
    (SettingsNewTabPosition::Bottom, "On the right"),
    (SettingsNewTabPosition::Top, "On the left"),
    (
        SettingsNewTabPosition::NextToCurrent,
        "Next to the current tab",
    ),
];

/// `OTHER_SITE_LINKS` (Tabs.tsx:54-59): `true` is "peek".
const OTHER_SITE_LINKS: &[(bool, &str)] = &[(false, "Same tab"), (true, "Peek")];

/// `NEW_TAB_LINKS` (Tabs.tsx:61-65).
const NEW_TAB_LINKS: &[(SettingsNewTabLinksOpenIn, &str)] = &[
    (SettingsNewTabLinksOpenIn::Tab, "New tab"),
    (SettingsNewTabLinksOpenIn::Peek, "Peek"),
    (SettingsNewTabLinksOpenIn::LittleArdia, "Little Ardia"),
];

/// `PEEK_BUTTONS` (Tabs.tsx:67-71).
const PEEK_BUTTONS: &[(SettingsPeekButtons, &str)] = &[
    (SettingsPeekButtons::Top, "In the title bar"),
    (SettingsPeekButtons::Left, "On the left"),
    (SettingsPeekButtons::Right, "On the right"),
];

/// `NEVER_CLEAN_UP` (Tabs.tsx:73).
const NEVER_CLEAN_UP: &str = "never";

/// `SCROLL_TOOLBAR` (Tabs.tsx:122-125).
const SCROLL_TOOLBAR: [(bool, &str, &str); 2] = [
    (
        false,
        "Keep the toolbar",
        "Stays put while the page scrolls.",
    ),
    (
        true,
        "Shrink while scrolling",
        "Shrinks to a strip as you scroll down.",
    ),
];

thread_local! {
    static BADGES_KNOB: Knob = Knob::new();
}

/// `sleepingLookOf` (Tabs.tsx:157).
pub fn sleeping_look_of(fade: bool, strike: bool) -> SleepingLook {
    match (fade, strike) {
        (true, true) => SleepingLook::Both,
        (true, false) => SleepingLook::Fade,
        (false, true) => SleepingLook::Strike,
        (false, false) => SleepingLook::Normal,
    }
}

/// The sleeping look's patch (Tabs.tsx:175).
pub fn apply_sleeping_look(settings: &mut Settings, look: SleepingLook) {
    settings.fade_unloaded_tabs = matches!(look, SleepingLook::Fade | SleepingLook::Both);
    settings.strike_sleeping_tabs = matches!(look, SleepingLook::Strike | SleepingLook::Both);
}

/// `choosePosition` (Tabs.tsx:200-201): a position other than next to the current tab also moves the new tab
/// button.
pub fn apply_new_tab_position(settings: &mut Settings, position: SettingsNewTabPosition) {
    settings.new_tab_position = position;
    match position {
        SettingsNewTabPosition::Top => {
            settings.new_tab_button_position = SettingsNewTabButtonPosition::Top
        }
        SettingsNewTabPosition::Bottom => {
            settings.new_tab_button_position = SettingsNewTabButtonPosition::Bottom
        }
        SettingsNewTabPosition::NextToCurrent => {}
    }
}

/// `TabsPane` (Tabs.tsx:81-91).
pub fn tabs_pane<S: Host>(ui: &TabsUi) -> El {
    col()
        .children(layout_section::<S>())
        .children(tabs_and_top_apps_section::<S>())
        .children(new_tabs_section::<S>(ui))
        .children(links_section::<S>())
        .children(clean_up_section::<S>())
}

/// A section header over its body.
fn section<S: 'static>(title: &str, body: Option<El>) -> Vec<El> {
    SectionHeader::new()
        .title(title)
        .build::<S>()
        .into_iter()
        .chain(body)
        .collect()
}

/// `LayoutSection` (Tabs.tsx:93-120).
fn layout_section<S: 'static>() -> Vec<El> {
    let source = placeholder_tabs_settings();
    let top = source.tab_layout() == SettingsTabLayout::Top;
    let side = source.settings().sidebar_side;
    let cards = row()
        .gap(space::XL)
        .child(layout_choice::<S>(
            SettingsTabLayout::Sidebar,
            "Vertical sidebar",
            !top,
            side,
        ))
        .child(layout_choice::<S>(
            SettingsTabLayout::Top,
            "Horizontal row",
            top,
            SettingsSidebarSide::Left,
        ));
    let sides = Segmented::new(
        "tabs-sidebar-side",
        vec![
            SegmentOption::new("left", "Left"),
            SegmentOption::new("right", "Right"),
        ],
        if side == SettingsSidebarSide::Right {
            "right"
        } else {
            "left"
        },
    )
    .build(&use_theme(), |_: &mut S, value| {
        choose_sidebar_side(if value == "right" {
            SettingsSidebarSide::Right
        } else {
            SettingsSidebarSide::Left
        })
    });
    let rows = group(
        None,
        [
            setting_toggle::<S>(
                SettingId::TabsAutoHideTabs,
                Some(
                    format!(
                        "Tabs slide away until you point at the window's {}. ⌘S toggles them in one window.",
                        if top { "top edge" } else { "edge" }
                    )
                    .into(),
                ),
            ),
            Row::<S>::new()
                .anchor(SettingId::TabsSidebarSide)
                .child(sides)
                .build(),
            buttons_row::<S>(top),
        ],
    );
    let body = col()
        .gap(space::XL)
        .children(
            Anchor::new(Some(SettingId::TabsLayout))
                .shape(AnchorShape::Card)
                .build::<S>(cards),
        )
        .children(rows)
        .children(scroll_toolbar_choices::<S>());
    section::<S>("Layout", Some(body))
}

/// `ScrollToolbarChoices` (Tabs.tsx:127-142).
fn scroll_toolbar_choices<S: 'static>() -> Option<El> {
    let hides = placeholder_tabs_settings()
        .settings()
        .hide_toolbar_while_scrolling;
    let mut cards = row().gap(space::XL).role("radiogroup");
    for (value, title, caption) in SCROLL_TOOLBAR {
        cards = cards.child(
            PictureChoice::new(title, hides == value, PictureSize::L)
                .caption(caption)
                .build::<S>(
                    format!("tabs-scroll-toolbar-{title}"),
                    scroll_toolbar_preview(value),
                    move |_| choose_scroll_toolbar(value),
                ),
        );
    }
    let id = SettingId::TabsHideToolbarWhileScrolling;
    Anchor::new(Some(id))
        .shape(AnchorShape::Card)
        .build::<S>(form_field(setting(id).title.clone(), false, cards))
}

/// `ButtonsRow` (Tabs.tsx:144-155): the Clear check is a sidebar button only.
fn buttons_row<S: 'static>(top: bool) -> Option<El> {
    let s = placeholder_tabs_settings().settings();
    let theme = use_theme();
    let mut checks = row().gap(space::L).items_center().child(
        Checkbox::new(s.show_sidebar_button)
            .label("Hide Tabs")
            .build(
                &theme,
                Some(|_: &mut S, on, _: ClickModifiers| {
                    update_settings(|s| s.show_sidebar_button = on)
                }),
            ),
    );
    if !top {
        checks = checks.child(Checkbox::new(s.show_clear_button).label("Clear").build(
            &theme,
            Some(|_: &mut S, on, _: ClickModifiers| update_settings(|s| s.show_clear_button = on)),
        ));
    }
    let mut row = Row::<S>::new().anchor(SettingId::TabsButtons).child(checks);
    if top {
        row = row.description("Hide Tabs in the toolbar.");
    }
    row.build()
}

/// `TabsAndTopAppsSection` (Tabs.tsx:159-193).
fn tabs_and_top_apps_section<S: 'static>() -> Vec<El> {
    let s = placeholder_tabs_settings().settings();
    let badges = Switch::new(s.show_unread_counts || s.show_top_app_badges)
        .label("Badges")
        .build(
            &use_theme(),
            &BADGES_KNOB.with(Knob::clone),
            |_: &mut S, on| {
                update_settings(|s| {
                    s.show_unread_counts = on;
                    s.show_top_app_badges = on;
                })
            },
        );
    let mut rows = vec![
        Row::<S>::new()
            .anchor(SettingId::TabsBadges)
            .child(badges)
            .build(),
        Row::<S>::new()
            .anchor(SettingId::TabsSleepingTabs)
            .child(choice_pop_up::<S, _>(
                "tabs-sleeping-tabs",
                sleeping_look_of(s.fade_unloaded_tabs, s.strike_sleeping_tabs),
                SLEEPING_LOOKS,
                150.0,
                |look| update_settings(|s| apply_sleeping_look(s, look)),
            ))
            .build(),
    ];
    for id in [
        SettingId::TabsKeepTopAppsRunning,
        SettingId::TabsClosedTopAppTiles,
        SettingId::TabsBalancedTopApps,
        SettingId::TabsTopAppFolders,
        SettingId::TabsTabReorderHaptics,
        SettingId::TabsSwipeBetweenTabs,
        SettingId::TabsShowTabHoverMenu,
        SettingId::TabsShowFullUrlInTabHoverMenu,
        SettingId::TabsAutoPictureInPicture,
        SettingId::TabsPlayingNowAcrossProfiles,
        SettingId::TabsVideoUpscaling,
    ] {
        rows.push(setting_toggle::<S>(id, None));
    }
    section::<S>("Tabs and Top Apps", group(None, rows))
}

/// `NewTabsSection` (Tabs.tsx:195-218).
fn new_tabs_section<S: Host>(ui: &TabsUi) -> Vec<El> {
    let source = placeholder_tabs_settings();
    let s = source.settings();
    let top = source.tab_layout() == SettingsTabLayout::Top;
    let minimal = s.minimalism_mode;
    let shown = if minimal {
        SettingsNewTabOpens::CommandBar
    } else {
        s.new_tab_opens
    };
    let value = NEW_TAB_OPENS
        .iter()
        .find(|(v, _, _)| *v == shown)
        .map_or("page", |&(_, key, _)| key);
    let options = NEW_TAB_OPENS
        .iter()
        .map(|&(_, key, title)| PickOption::new(key, title))
        .collect();
    let mut opens = PopUp::new("tabs-new-tab-opens", value, options).min_width(160.0);
    if minimal {
        opens = opens.disabled();
    }
    let opens = opens.build(&use_theme(), |_: &mut S, picked| {
        if let Some(&(v, _, _)) = NEW_TAB_OPENS.iter().find(|(_, key, _)| *key == picked) {
            update_settings(|s| s.new_tab_opens = v);
        }
    });
    let mut opens_row = Row::<S>::new()
        .anchor(SettingId::TabsNewTabOpens)
        .child(opens);
    if minimal {
        opens_row = opens_row.description(
            "Minimalism mode opens the command bar. Your choice here comes back when you turn it off.",
        );
    }
    let rows = group(
        None,
        [
            opens_row.build(),
            new_tab_url_row::<S>(ui, &s.new_tab_url),
            Row::<S>::new()
                .anchor(SettingId::TabsNewTabPosition)
                .child(choice_pop_up::<S, _>(
                    "tabs-new-tab-position",
                    s.new_tab_position,
                    if top { NEW_TABS_ACROSS } else { NEW_TABS_DOWN },
                    190.0,
                    |position| update_settings(|s| apply_new_tab_position(s, position)),
                ))
                .build(),
            setting_toggle::<S>(SettingId::TabsAppLinksFirst, None),
            setting_toggle::<S>(SettingId::TabsShareTabsAcrossWindows, None),
        ],
    );
    section::<S>("New tabs", rows)
}

/// The draft of the new tab URL, replaced by `saved` when it was made from another value (Tabs.tsx:224-227).
fn synced_draft<'a>(ui: &'a mut TabsUi, saved: &str) -> &'a mut TextEdit {
    if ui.edited_from.as_deref() != Some(saved) {
        ui.edited_from = Some(saved.to_owned());
        ui.new_tab_url = TextEdit::new(saved);
    }
    &mut ui.new_tab_url
}

/// `save` (Tabs.tsx:229-232): the trimmed draft, written only when it changed.
fn save_new_tab_url<S: Host>(s: &mut S) {
    let saved = placeholder_tabs_settings().settings().new_tab_url;
    let value = synced_draft(&mut s.ui_mut().tabs_pane, &saved)
        .text
        .trim()
        .to_owned();
    if value != saved {
        update_settings(|s| s.new_tab_url = value);
    }
}

/// `NewTabUrlRow` (Tabs.tsx:220-238).
fn new_tab_url_row<S: Host>(ui: &TabsUi, saved: &str) -> Option<El> {
    let fresh;
    let draft = if ui.edited_from.as_deref() == Some(saved) {
        &ui.new_tab_url
    } else {
        fresh = TextEdit::new(saved);
        &fresh
    };
    let invalid = !draft.text.trim().is_empty() && !valid_custom_new_tab_url(&draft.text);
    let mut field = TextField::new(
        draft,
        |s: &mut S| {
            let saved = placeholder_tabs_settings().settings().new_tab_url;
            synced_draft(&mut s.ui_mut().tabs_pane, &saved)
        },
        "New Tab page",
    )
    .width(220.0)
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| {
            save_new_tab_url(s)
        })),
        ..FieldKeys::default()
    });
    if invalid {
        field = field.invalid();
    }
    Row::<S>::new()
        .anchor(SettingId::TabsNewTabUrl)
        .child(field.build(&use_theme()))
        .build()
}

/// `LinksSection` (Tabs.tsx:240-272).
fn links_section<S: 'static>() -> Vec<El> {
    let s = placeholder_tabs_settings().settings();
    let examples = PLATFORM_TERMS.link_source_examples;
    let little_ardia = if s.open_links_in_little_ardia {
        format!(
            "A link from {examples} opens in Little Ardia, a small window of its own. ⌘O moves it into {APP}; closing it throws it away."
        )
    } else {
        format!("A link from {examples} opens as a new tab in the {APP} window you used last.")
    };
    let rows = group(
        None,
        [
            setting_toggle::<S>(
                SettingId::TabsOpenLinksInLittleArdia,
                Some(little_ardia.into()),
            ),
            setting_toggle::<S>(SettingId::TabsLittleArdiaOpensNewTabLinks, None),
            setting_toggle::<S>(SettingId::TabsLittleArdiaShortcutFromAnyApp, None),
            Row::<S>::new()
                .anchor(SettingId::TabsPeekLinksToOtherSites)
                .child(choice_pop_up::<S, _>(
                    "tabs-peek-other-sites",
                    s.peek_links_to_other_sites,
                    OTHER_SITE_LINKS,
                    120.0,
                    |peek| update_settings(|s| s.peek_links_to_other_sites = peek),
                ))
                .build(),
            Row::<S>::new()
                .anchor(SettingId::TabsNewTabLinksOpenIn)
                .child(choice_pop_up::<S, _>(
                    "tabs-new-tab-links",
                    s.new_tab_links_open_in,
                    NEW_TAB_LINKS,
                    120.0,
                    |v| update_settings(|s| s.new_tab_links_open_in = v),
                ))
                .build(),
            setting_toggle::<S>(SettingId::TabsPopupsOpenAsTabs, None),
            Row::<S>::new()
                .anchor(SettingId::TabsPeekButtons)
                .child(choice_pop_up::<S, _>(
                    "tabs-peek-buttons",
                    s.peek_buttons,
                    PEEK_BUTTONS,
                    120.0,
                    |v| update_settings(|s| s.peek_buttons = v),
                ))
                .build(),
        ],
    );
    section::<S>("Links", rows)
}

/// `CleanUpSection` (Tabs.tsx:274-295).
fn clean_up_section<S: Host>() -> Vec<El> {
    let minutes = placeholder_tabs_settings()
        .settings()
        .clean_up_inactive_tabs_after_minutes
        .map(|m| m.0);
    let shown = minutes.unwrap_or(DAILY_CLEAN_UP_MINUTES);
    let options = std::iter::once(PickOption::new(NEVER_CLEAN_UP, "Never"))
        .chain(
            clean_up_choices(shown)
                .into_iter()
                .map(|(value, title)| PickOption::new(intern(&value), intern(&title))),
        )
        .collect();
    let value = minutes.map_or(NEVER_CLEAN_UP, |m| intern(&js_number_to_string(m)));
    let picker = PopUp::new("tabs-clean-up", value, options)
        .min_width(130.0)
        .build(&use_theme(), move |s: &mut S, picked| match picked {
            NEVER_CLEAN_UP => update_settings(|s| s.clean_up_inactive_tabs_after_minutes = None),
            CUSTOM_CLEAN_UP => show_clean_up_sheet(&mut s.ui_mut().tabs_pane, shown),
            _ => {
                if let Ok(chosen) = picked.parse::<f64>() {
                    update_settings(|s| {
                        s.clean_up_inactive_tabs_after_minutes = Some(Number(chosen))
                    });
                }
            }
        });
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(SettingId::TabsCleanUp)
                .child(picker)
                .build(),
            setting_toggle::<S>(SettingId::TabsSuggestCleanUp, None),
            setting_toggle::<S>(SettingId::TabsTidyTabs, None),
        ],
    );
    section::<S>("Clean up", rows)
}

/// `LayoutChoice` (Tabs.tsx:347-362): the sidebar card draws its bars on the chosen side.
fn layout_choice<S: 'static>(
    layout: SettingsTabLayout,
    title: &str,
    selected: bool,
    side: SettingsSidebarSide,
) -> El {
    let colors = use_settings_colors();
    let sidebar = layout == SettingsTabLayout::Sidebar;
    let bars: &[f32] = if sidebar { &[1.0; 4] } else { &[1.0; 3] };
    let mut window = MiniWindow::new(
        if sidebar {
            MiniLayout::Side
        } else {
            MiniLayout::Top
        },
        MiniWindowLook {
            window: colors.mini_window,
            bar: colors.mini_bar,
            page: colors.mini_page,
            field: None,
            accent: Some(use_theme().roles.form_accent),
            edge: None,
        },
    )
    .size(MiniWindowSize::L)
    .bars(bars)
    .accent_bar(1);
    if side == SettingsSidebarSide::Right {
        window = window.right();
    }
    PictureChoice::new(title, selected, PictureSize::L).build::<S>(
        format!("tabs-layout-{title}"),
        window.build(),
        move |_| choose_tab_layout(layout),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sleeping_look_maps_to_two_flags_and_back() {
        let mut s = Settings::default();
        for &(look, _) in SLEEPING_LOOKS {
            apply_sleeping_look(&mut s, look);
            assert_eq!(
                sleeping_look_of(s.fade_unloaded_tabs, s.strike_sleeping_tabs),
                look
            );
        }
    }

    #[test]
    fn next_to_current_keeps_the_new_tab_button_where_it_is() {
        let mut s = Settings::default();
        apply_new_tab_position(&mut s, SettingsNewTabPosition::Bottom);
        assert_eq!(
            s.new_tab_button_position,
            SettingsNewTabButtonPosition::Bottom
        );
        apply_new_tab_position(&mut s, SettingsNewTabPosition::NextToCurrent);
        assert_eq!(s.new_tab_position, SettingsNewTabPosition::NextToCurrent);
        assert_eq!(
            s.new_tab_button_position,
            SettingsNewTabButtonPosition::Bottom
        );
    }
}
