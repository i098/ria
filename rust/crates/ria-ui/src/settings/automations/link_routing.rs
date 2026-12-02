// Ported from ardia apps/browser/src/components/settings/panes/LinkRoutingSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `LinkRoutingSection`: the link rules and hooks, the test link, the fallback and the apps that open links.
//!
//! Changes from Ardia:
//! - "Automation…" opens the route of the Advanced pane, as Settings has no pane navigation in this window yet.
//! - An allowance shows the favicon of its site; the placeholder has no app icons.
//! - The test link shows no hooks.json rewrite note (`openingNote`): the placeholder hooks rewrite no link.

use ria_state::air_traffic::{AirTrafficRule, AirTrafficRuleOpen, SourceApp};
use rune::{El, PopupItem, PopupMenu, Tx, col, el, row};

use super::placeholder::{
    AppLink, Caught, Fallback, LinkHook, LinkHookState, LinkPreview, LinkRoutingSource,
    placeholder_app_links, placeholder_link_routing, remove_app_link,
};
use super::{AutomationsUi, knob, lit, toggle};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::route::Route;
use crate::settings::air_traffic::pickers::{open_label, open_of, open_value};
use crate::settings::air_traffic::placeholder::placeholder_routable_profiles;
use crate::settings::air_traffic::{
    AppPick, CLOSED_GROUP, OPEN_OPTIONS, USED_LAST, app_picker, condition_label, from_label,
    group_picker, profile_options,
};
use crate::settings::form::placeholder::ProfileSummary;
use crate::settings::form::{Row, SectionHeader, group, profile_picker, use_settings_profile};
use crate::settings::index::SettingId;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, PickOption, PopUp, Push, TextField};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// The fallback's "Ardia's usual routing" value (LinkRoutingSection.tsx:21).
const USUAL: &str = "usual";
const GROUP_CLOSED: &str = "Its tab group isn't open, so links open as a plain tab in this profile. Edit it to pick another.";
const FALLBACK_GROUP_CLOSED: &str =
    "That tab group isn't open, so these links open as a plain tab in this profile. Pick another.";
/// `RESULT_ICON` (LinkRoutingSection.tsx:25) and the symbols in it.
const RESULT_ICON: f32 = 20.0;
const ROW_GLYPH: f32 = 13.0;
/// The fallback pop-up's `minWidth` (LinkRoutingSection.tsx:149).
const FALLBACK_WIDTH: f32 = 180.0;

/// `targetLabel` (LinkRoutingSection.tsx:27-31): `None` when the profile is gone.
fn target_label(
    profile_id: Option<&str>,
    open: AirTrafficRuleOpen,
    group_key: Option<&str>,
    profiles: &[ProfileSummary],
    group_name: Option<&str>,
) -> Option<String> {
    let profile = match profile_id {
        None => USED_LAST,
        Some(id) => profiles.iter().find(|p| p.id == id)?.name,
    };
    Some(match group_key {
        Some(_) => format!("{profile} › {}", group_name.unwrap_or(CLOSED_GROUP)),
        None => format!("{profile} · {}", open_label(open)),
    })
}

/// `ruleProblem` (LinkRoutingSection.tsx:33-36).
fn rule_problem(target: Option<&str>, group_gone: bool) -> Option<&'static str> {
    match target {
        None => Some("Its profile is gone, so this rule is skipped. Edit it to pick another."),
        Some(_) => group_gone.then_some(GROUP_CLOSED),
    }
}

fn row_symbol(name: &str) -> El {
    el().size(RESULT_ICON, RESULT_ICON).center().child(symbol(
        name,
        ROW_GLYPH,
        WeightName::Regular,
        use_theme().roles.icon,
    ))
}

/// `LinkRoutingSection` (LinkRoutingSection.tsx:38-68).
pub fn link_routing_section<S: Host>(ui: &AutomationsUi, profile_id: Option<&str>) -> El {
    let theme = use_theme();
    let source = placeholder_link_routing();
    let source = source.borrow();
    let rules = source.rules();
    let hooks = source.hooks();
    let profiles = placeholder_routable_profiles();

    let mut buttons = row().gap(space::S);
    if !hooks.is_empty() {
        buttons = buttons.child(Push::new("Automation…").build(&theme, |s: &mut S| {
            s.ui_mut().open(Route::SettingsAdvanced);
        }));
    }
    buttons = buttons.child(
        Push::new("Add Rule…")
            .icon("plus")
            .build(&theme, |s: &mut S| {
                crate::settings::air_traffic::open(s, None)
            }),
    );
    let mut list = vec![
        Row::<S>::new()
            .anchor(SettingId::AutomationsLinkRules)
            .child(buttons)
            .build(),
    ];
    list.extend(hooks.iter().map(hook_row::<S>));
    if rules.is_empty() {
        list.push(
            Row::<S>::new()
                .title("No rules yet")
                .description("Add one to send links from an app, or links to a site, to a profile.")
                .build(),
        );
    } else {
        let last = rules.len() - 1;
        list.extend(
            rules
                .iter()
                .enumerate()
                .map(|(i, rule)| rule_row::<S>(&*source, rule, i, i == last, &profiles)),
        );
    }

    col()
        .w_full()
        .children(
            SectionHeader::new()
                .title("Link routing")
                .description("Choose where links from other apps open.")
                .build::<S>(),
        )
        .child(
            col()
                .w_full()
                .gap(space::XL)
                .children(group(None, list))
                .children(test_link::<S>(ui, &*source, &rules))
                .children(fallback_group::<S>(&*source, &profiles)),
        )
        .child(app_links::<S>(ui, profile_id))
}

/// `RuleRow` (LinkRoutingSection.tsx:70-87).
fn rule_row<S: Host>(
    source: &dyn LinkRoutingSource,
    rule: &AirTrafficRule,
    index: usize,
    last: bool,
    profiles: &[ProfileSummary],
) -> Option<El> {
    let theme = use_theme();
    let group_name = source.group_name(rule.profile_id.as_deref(), rule.group_key.as_deref());
    let target = target_label(
        rule.profile_id.as_deref(),
        rule.open,
        rule.group_key.as_deref(),
        profiles,
        group_name.as_deref(),
    );
    let group_gone = rule.group_key.is_some() && group_name.is_none();
    let title = format!(
        "{} · {} → {}",
        from_label(rule.from.as_ref()),
        condition_label(&rule.when),
        target.as_deref().unwrap_or("a deleted profile")
    );
    let id = rule.id.clone();
    let enabled = toggle::<S>(
        &knob(&format!("rule:{id}")),
        rule.enabled,
        "Use this rule",
        move |_, on| placeholder_link_routing().borrow_mut().set_enabled(&id, on),
    );
    let edited = rule.clone();
    let edit = IconButton::new("pencil")
        .size(IconSize::M)
        .tooltip("Edit")
        .build(
            &theme,
            &lit(&format!("edit:{}", rule.id)),
            move |s: &mut S, _| crate::settings::air_traffic::open(s, Some(edited.clone())),
            None,
        );
    let menu_key = format!("rule-more:{}", rule.id);
    let (menu_rule, anchor) = (rule.clone(), menu_key.clone());
    let more = el().key(menu_key.clone()).child(
        IconButton::new("ellipsis.circle")
            .size(IconSize::M)
            .tooltip("Move or Delete")
            .build(&theme, &lit(&menu_key), |_: &mut S, _| {}, None)
            .on_press_tx(move |_: &mut S, tx: &mut Tx| {
                open_rule_menu::<S>(tx, &anchor, menu_rule.clone(), index, last)
            }),
    );
    let removed = rule.id.clone();
    let delete = IconButton::new("trash")
        .size(IconSize::M)
        .tooltip("Delete")
        .build(
            &theme,
            &lit(&format!("delete:{}", rule.id)),
            move |_: &mut S, _| placeholder_link_routing().borrow_mut().remove(&removed),
            None,
        );
    let mut row = Row::<S>::new()
        .title(title)
        .child(enabled)
        .child(edit)
        .child(more)
        .child(delete);
    if let Some(problem) = rule_problem(target.as_deref(), group_gone) {
        row = row.description(problem);
    }
    row.build()
}

/// The "Move or Delete" menu of a rule (LinkRoutingSection.tsx:74-79).
fn open_rule_menu<S: Host>(
    tx: &mut Tx,
    anchor: &str,
    rule: AirTrafficRule,
    index: usize,
    last: bool,
) {
    let menu = PopupMenu::new()
        .item(PopupItem::new("edit", "Edit…"))
        .separator()
        .item(PopupItem::new("up", "Move Up").enabled(index > 0))
        .item(PopupItem::new("down", "Move Down").enabled(!last))
        .separator()
        .item(PopupItem::new("delete", "Delete"));
    tx.popup_menu(menu, anchor, move |s: &mut S, picked, _| match picked {
        Some("edit") => crate::settings::air_traffic::open(s, Some(rule.clone())),
        Some("up") => placeholder_link_routing()
            .borrow_mut()
            .move_rule(&rule.id, -1),
        Some("down") => placeholder_link_routing()
            .borrow_mut()
            .move_rule(&rule.id, 1),
        Some("delete") => placeholder_link_routing().borrow_mut().remove(&rule.id),
        _ => {}
    });
}

/// `hookSummary` (LinkRoutingSection.tsx:96-100).
fn hook_summary(hook: &LinkHook) -> String {
    let from = if hook.from.is_empty() {
        "Any app".to_owned()
    } else {
        format!("From {}", hook.from.join(", "))
    };
    let links = if hook.patterns.is_empty() {
        "any link".to_owned()
    } else {
        hook.patterns.join(", ")
    };
    // `HOOK_STATES` (LinkRoutingSection.tsx:89-94).
    let state = match hook.state {
        LinkHookState::Active => "On",
        LinkHookState::Approved => "Approved",
        LinkHookState::Waiting => "Waiting for approval",
        LinkHookState::Off => "Off",
    };
    format!("{from} · {links} → {} · {state}", hook.answer)
}

/// `HookRow` (LinkRoutingSection.tsx:102-112).
fn hook_row<S: Host>(hook: &LinkHook) -> Option<El> {
    Row::<S>::new()
        .icon(row_symbol("lock.fill"))
        .title(hook.name.clone())
        .description(hook_summary(hook))
        .child(
            Text::new("hooks.json")
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .build()
}

/// `FallbackGroup` (LinkRoutingSection.tsx:114-123).
fn fallback_group<S: Host>(
    source: &dyn LinkRoutingSource,
    profiles: &[ProfileSummary],
) -> Option<El> {
    let fallback = source.fallback();
    let opens_tab_in = fallback.filter(|f| {
        f.open == AirTrafficRuleOpen::Tab
            && profiles
                .iter()
                .any(|p| f.profile_id.as_deref() == Some(p.id))
    });
    group(
        None,
        [
            fallback_row::<S>(fallback, profiles),
            opens_tab_in.and_then(|f| fallback_group_row::<S>(source, f)),
        ],
    )
}

fn set_fallback(fallback: Option<Fallback>) {
    placeholder_link_routing()
        .borrow_mut()
        .set_fallback(fallback);
}

/// `FallbackRow` (LinkRoutingSection.tsx:125-151).
fn fallback_row<S: Host>(fallback: Option<&Fallback>, profiles: &[ProfileSummary]) -> Option<El> {
    let theme = use_theme();
    let mut options = vec![PickOption::new(USUAL, "Ardia's usual routing")];
    options.extend(
        profile_options(profiles, USED_LAST)
            .into_iter()
            .enumerate()
            .map(|(i, o)| PickOption {
                separator_before: i <= 1,
                ..o
            }),
    );
    let value = match fallback {
        None => USUAL,
        Some(f) => options
            .iter()
            .skip(1)
            .find(|o| o.value == f.profile_id.as_deref().unwrap_or(""))
            .map_or("", |o| o.value),
    };
    let current = fallback.cloned();
    let pick = PopUp::new("automations-fallback", value, options)
        .min_width(FALLBACK_WIDTH)
        .build(&theme, move |_: &mut S, choice| {
            set_fallback((choice != USUAL).then(|| {
                let profile_id = (!choice.is_empty()).then(|| choice.to_owned());
                let same = current
                    .as_ref()
                    .filter(|c| profile_id.is_some() && c.profile_id == profile_id);
                Fallback {
                    open: current.as_ref().map_or(AirTrafficRuleOpen::Tab, |c| c.open),
                    group_key: same.and_then(|c| c.group_key.clone()),
                    profile_id,
                }
            }))
        });
    let mut row = Row::<S>::new()
        .anchor(SettingId::AutomationsLinkFallback)
        .child(pick);
    match fallback {
        Some(f) => {
            let current = f.clone();
            row = row.child(
                PopUp::new(
                    "automations-fallback-open",
                    open_value(f.open),
                    OPEN_OPTIONS.to_vec(),
                )
                .build(&theme, move |_: &mut S, open| {
                    set_fallback(Some(Fallback {
                        open: open_of(open),
                        ..current.clone()
                    }))
                }),
            );
        }
        None => {
            row =
                row.description("They open as Settings › Tabs says, in the profile you used last.");
        }
    }
    row.build()
}

/// `FallbackGroupRow` (LinkRoutingSection.tsx:153-172): only for a fallback that opens a tab in a named profile.
fn fallback_group_row<S: Host>(source: &dyn LinkRoutingSource, fallback: &Fallback) -> Option<El> {
    let profile_id = fallback.profile_id.as_deref()?;
    let group_name = source.group_name(Some(profile_id), fallback.group_key.as_deref());
    let group_gone = fallback.group_key.is_some() && group_name.is_none();
    let current = fallback.clone();
    let picker = group_picker::<S>(
        "automations-fallback-group",
        profile_id,
        fallback.group_key.as_deref().unwrap_or(""),
        move |_: &mut S, key| {
            set_fallback(Some(Fallback {
                group_key: (!key.is_empty()).then(|| key.to_owned()),
                ..current.clone()
            }))
        },
    );
    let mut row = Row::<S>::new()
        .anchor(SettingId::AutomationsLinkFallbackGroup)
        .child(picker);
    if group_gone {
        row = row.description(FALLBACK_GROUP_CLOSED);
    }
    row.build()
}

/// `landing` (LinkRoutingSection.tsx:174-178).
fn landing(preview: &LinkPreview) -> String {
    if preview.dropped {
        return "Dropped: nothing opens.".to_owned();
    }
    let used_last = if preview.used_last {
        " (used last)"
    } else {
        ""
    };
    let group = preview
        .group_name
        .as_ref()
        .map_or(String::new(), |g| format!(" › {g}"));
    format!(
        "Opens in {}{used_last}{group} · {}",
        preview.profile_name,
        open_label(preview.open)
    )
}

/// `caughtBy` (LinkRoutingSection.tsx:186-214): the result's title and detail.
fn caught_by(preview: &LinkPreview) -> (String, String) {
    let lands = landing(preview);
    match &preview.caught {
        Caught::Cancel(hook) => (
            format!("hooks.json: {hook} blocks it"),
            "Nothing opens.".to_owned(),
        ),
        Caught::Rule { index, rule } => (
            format!(
                "Rule {}: {} · {}",
                index + 1,
                from_label(rule.from.as_ref()),
                condition_label(&rule.when)
            ),
            lands,
        ),
        Caught::Hook(hook) => (format!("hooks.json: {hook}"), lands),
        Caught::Program { hook, program } => (
            format!("hooks.json: {hook} asks {program}"),
            format!("If it doesn't answer: {lands}"),
        ),
        Caught::Fallback => ("Links no rule catches".to_owned(), lands),
        Caught::Usual => (
            "No rule catches it".to_owned(),
            format!("Ardia's usual routing. {lands}"),
        ),
    }
}

/// `TestLink` (LinkRoutingSection.tsx:216-238).
fn test_link<S: Host>(
    ui: &AutomationsUi,
    source: &dyn LinkRoutingSource,
    rules: &[AirTrafficRule],
) -> Option<El> {
    let theme = use_theme();
    let extras: Vec<Option<SourceApp>> = rules.iter().map(|r| r.from.clone()).collect();
    let picker = app_picker::<S>(
        "automations-test-app",
        ui.test_app.as_ref(),
        "An unknown app",
        false,
        &extras,
        |s: &mut S, pick| {
            s.ui_mut().automations.test_app = match pick {
                AppPick::App(app) => Some(app),
                AppPick::Any | AppPick::Other => None,
            }
        },
    );
    let field = TextField::new(
        &ui.typed,
        |s: &mut S| &mut s.ui_mut().automations.typed,
        "Paste a link, like github.com/ardia",
    )
    .build(&theme);
    let typed = ui.typed.text.trim();
    let preview = (!typed.is_empty()).then(|| source.preview_link(typed, ui.test_app.as_ref()));
    let result = preview.as_ref().and_then(|p| p.as_ref().map(caught_by));
    let (title, detail) = match result {
        Some((title, detail)) => (title, Some(detail)),
        None if preview.is_some() => ("That isn't a link Ardia can open.".to_owned(), None),
        None => ("Type a link to see where it lands.".to_owned(), None),
    };
    let icon = if detail.is_some() { "airplane" } else { "link" };
    let mut outcome = Row::<S>::new().icon(row_symbol(icon)).title(title);
    if let Some(detail) = detail {
        outcome = outcome.description(detail);
    }
    group(
        Some(SettingId::AutomationsTestLink),
        [
            Row::<S>::new()
                .anchor(SettingId::AutomationsTestLink)
                .child(picker)
                .build(),
            Row::<S>::new().title(field).build(),
            outcome.build(),
        ],
    )
}

/// `AppLinks` (LinkRoutingSection.tsx:240-269).
fn app_links<S: Host>(ui: &AutomationsUi, profile_id: Option<&str>) -> El {
    let theme = use_theme();
    let profile = use_settings_profile(ui.app_links_profile.as_deref().or(profile_id));
    let mut header = SectionHeader::new()
        .anchor(SettingId::AutomationsAppLinks)
        .title("Apps that open links");
    if let Some(picker) = profile_picker::<S>(
        "automations-app-links-profile",
        &profile,
        |s: &mut S, id| s.ui_mut().automations.app_links_profile = Some(id.to_owned()),
    ) {
        header = header.action(picker);
    }
    let rows: Vec<Option<El>> = match placeholder_app_links(&profile) {
        None => vec![Row::<S>::new().title(" ").description(" ").build()],
        Some(list) if list.is_empty() => vec![
            Row::<S>::new()
                .title("No apps yet")
                .description("Check “Always allow” when a site opens an app, and it shows up here.")
                .build(),
        ],
        Some(list) => list
            .iter()
            .map(|link| app_link_row::<S>(link, &profile, theme.dark))
            .collect(),
    };
    col()
        .w_full()
        .children(header.build::<S>())
        .children(group(Some(SettingId::AutomationsAppLinks), rows))
}

fn app_link_row<S: Host>(link: &AppLink, profile: &str, dark: bool) -> Option<El> {
    let icon = favicon(
        &*PlaceholderFavicons::themed(dark),
        &FaviconProps::new(link.origin.clone()),
    );
    let site = link
        .origin
        .strip_prefix("https://")
        .or_else(|| link.origin.strip_prefix("http://"))
        .unwrap_or(&link.origin);
    let app = link
        .app
        .as_deref()
        .unwrap_or("an app that's no longer installed");
    let (profile, origin, scheme) = (profile.to_owned(), link.origin.clone(), link.scheme.clone());
    Row::<S>::new()
        .icon(icon)
        .title(site.to_owned())
        .description(format!("Opens {}: links in {app}", link.scheme))
        .child(Push::new("Remove").build(&use_theme(), move |_: &mut S| {
            remove_app_link(&profile, &origin, &scheme)
        }))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::air_traffic::LinkCondition;

    fn preview(caught: Caught) -> LinkPreview {
        LinkPreview {
            url: "https://github.com/ardia".to_owned(),
            caught,
            dropped: false,
            profile_name: "Work".to_owned(),
            group_name: Some("Standup".to_owned()),
            used_last: false,
            open: AirTrafficRuleOpen::Tab,
        }
    }

    #[test]
    fn a_rule_target_names_its_profile_group_or_a_gone_profile() {
        let profiles = placeholder_routable_profiles();
        let tab = AirTrafficRuleOpen::Tab;
        assert_eq!(
            target_label(Some("p-1"), tab, None, &profiles, None).as_deref(),
            Some("Work · New tab")
        );
        assert_eq!(
            target_label(None, AirTrafficRuleOpen::Window, None, &profiles, None).as_deref(),
            Some("Profile you used last · New window")
        );
        let closed = target_label(Some("p-1"), tab, Some("g-x"), &profiles, None);
        assert_eq!(closed.as_deref(), Some("Work › A closed tab group"));
        assert_eq!(rule_problem(closed.as_deref(), true), Some(GROUP_CLOSED));
        assert_eq!(
            target_label(Some("p-gone"), tab, None, &profiles, None),
            None
        );
        assert!(rule_problem(None, false).is_some());
    }

    #[test]
    fn the_test_result_names_who_catches_the_link() {
        let rule = AirTrafficRule {
            when: LinkCondition::Site {
                host: "github.com".to_owned(),
            },
            ..AirTrafficRule::default()
        };
        assert_eq!(
            caught_by(&preview(Caught::Rule { index: 0, rule })),
            (
                "Rule 1: Any app · github.com".to_owned(),
                "Opens in Work › Standup · New tab".to_owned()
            )
        );
        let usual = LinkPreview {
            used_last: true,
            group_name: None,
            ..preview(Caught::Usual)
        };
        assert_eq!(
            caught_by(&usual).1,
            "Ardia's usual routing. Opens in Work (used last) · New tab"
        );
        let cancel = LinkPreview {
            dropped: true,
            ..preview(Caught::Cancel("Block".to_owned()))
        };
        assert_eq!(caught_by(&cancel).1, "Nothing opens.");
    }
}
