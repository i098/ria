// Ported from ardia apps/browser/src/components/settings/panes/ShareDiagnostics.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `WhatsSentGroups` and `WhatsSentSheet` (ShareDiagnostics.tsx:126-192): the list of what Ria sends.
//!
//! Changes from Ardia:
//! - `WhatsSentSheet` runs no `refreshLegacyInstalls`: Ria has no legacy plugin installs, so the disclosures come
//!   only from [`placeholder_plugin_disclosures`]. Only [`show_whats_sent_sheet`] opens it, as only the dev harness
//!   does in Ardia (components/dev/devHarness.ts:202).

use std::rc::Rc;

use rune::{El, ScrollSpec, col};

use super::placeholder::{
    INSTALLS_COMMAND_ITSELF, PluginDisclosure, SELF_INSTALLED_COMMAND_SENT, SHARING_OFF_TITLE,
    SentGroup, WHATS_SENT, local_copy, placeholder_plugin_disclosures, plugin_sent_copy,
    sharing_copy,
};
use crate::host::Host;
use crate::settings::form::{Row, group};
use crate::settings::window::SettingsUi;
use crate::settings::window::sheet::{close_settings_sheet, show_settings_sheet};
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::dialog::{Note, SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{TypeSize, WeightName, line_height, space, use_theme};

/// One group of the list (`SentGroup & { heading?: boolean }`, ShareDiagnostics.tsx:126, 137).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    title: &'static str,
    attribution: Option<String>,
    items: &'static [&'static str],
    heading: bool,
}

fn plain(group: &SentGroup) -> Shown {
    Shown {
        title: group.title,
        attribution: None,
        items: group.items,
        heading: false,
    }
}

/// `toGroup` (ShareDiagnostics.tsx:130).
fn of_plugin(d: &PluginDisclosure) -> Shown {
    Shown {
        title: d.title,
        attribution: Some(plugin_sent_copy::attribution(d.plugin_title, d.official)),
        items: d.items,
        heading: false,
    }
}

/// The groups in order (ShareDiagnostics.tsx:128-137): the browser groups with the program groups put before "Even
/// with sharing off", "Kept on this Mac", the last browser group, then the added plugins under their heading.
fn groups(disclosures: &[PluginDisclosure]) -> Vec<Shown> {
    let programs = INSTALLS_COMMAND_ITSELF
        .then(|| plain(&SELF_INSTALLED_COMMAND_SENT))
        .into_iter()
        .chain(disclosures.iter().filter(|d| d.official).map(of_plugin));
    let (last, browser) = WHATS_SENT.split_last().expect("WHATS_SENT has groups");
    let mut shown: Vec<Shown> = match WHATS_SENT.iter().position(|g| g.title == SHARING_OFF_TITLE) {
        // Ardia drops the program groups when no group is sent with sharing off.
        None => browser.iter().map(plain).collect(),
        Some(at) => browser[..at]
            .iter()
            .map(plain)
            .chain(programs)
            .chain(browser[at..].iter().map(plain))
            .collect(),
    };
    shown.push(Shown {
        title: sharing_copy::KEPT_ON_THIS_MAC,
        attribution: None,
        items: local_copy::ITEMS,
        heading: false,
    });
    shown.push(plain(last));
    let mut added = disclosures
        .iter()
        .filter(|d| !d.official)
        .map(of_plugin)
        .peekable();
    if added.peek().is_some() {
        shown.push(Shown {
            title: plugin_sent_copy::ADDED_TITLE,
            attribution: Some(plugin_sent_copy::ADDED_NOTE.to_owned()),
            items: &[],
            heading: true,
        });
        shown.extend(added);
    }
    shown
}

/// `SENT_TITLE` (ShareDiagnostics.tsx:195).
fn sent_title(text: El) -> El {
    text.mb(space::S).px(space::XXS)
}

/// One group: a heading, or a title, its attribution and a group of plain text rows (ShareDiagnostics.tsx:138-170).
fn group_view<S: 'static>(shown: Shown) -> El {
    let section = col().mt(space::L);
    if shown.heading {
        let title = Text::new(shown.title)
            .size(TypeSize::Small)
            .weight(WeightName::Semibold)
            .tone(|r| r.text_primary)
            .build();
        let note = Text::new(shown.attribution.unwrap_or_default())
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .build();
        return section.child(sent_title(title)).child(sent_title(note));
    }
    let title = Text::new(shown.title)
        .size(TypeSize::Small)
        .weight(WeightName::Medium)
        .tone(|r| r.text_secondary)
        .build();
    let attribution = shown.attribution.map(|text| {
        sent_title(
            Text::new(text)
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build(),
        )
    });
    let rows = shown.items.iter().map(|item| {
        let text = Text::new(*item)
            .size(TypeSize::Small)
            .line_height(prose_line_height::small())
            .build();
        Row::<S>::new().title(text).build()
    });
    section
        .child(sent_title(title))
        .children(attribution)
        .children(group(None, rows))
}

/// `WhatsSentGroups` (ShareDiagnostics.tsx:128-173).
pub fn whats_sent_groups<S: 'static>() -> Vec<El> {
    groups(&placeholder_plugin_disclosures())
        .into_iter()
        .map(group_view::<S>)
        .collect()
}

/// `SHARING_COPY.footnote` in caption tertiary text (`FOOTNOTE`, ShareDiagnostics.tsx:197).
pub fn footnote() -> El {
    Text::new(sharing_copy::FOOTNOTE)
        .size(TypeSize::Caption)
        .tone(|r| r.text_tertiary)
        .line_height(line_height(TypeSize::Caption))
        .build()
}

fn close<S: Host>(s: &mut S) {
    close_settings_sheet(&mut s.ui_mut().settings);
}

/// `WhatsSentSheet` (ShareDiagnostics.tsx:175-192): the large sheet of the groups, with the footnote and "Done".
pub fn whats_sent_sheet<S: Host>() -> El {
    let subtitle = format!(
        "Only while “{}” is on, except what’s under “{SHARING_OFF_TITLE}”, “{}” and “{}”.",
        sharing_copy::TOGGLE,
        sharing_copy::KEPT_ON_THIS_MAC,
        plugin_sent_copy::ADDED_TITLE
    );
    let done = Push::new("Done")
        .kind(PushKind::Primary)
        .build(&use_theme(), close::<S>);
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| close(s)).build("whats-sent-sheet", || {
        col()
            .w_full()
            .min_h(0.0)
            .shrink()
            .child(dialog_title(
                sharing_copy::WHATS_SENT,
                None,
                Some(Subtitle::Text(subtitle)),
            ))
            .child(
                col()
                    .min_h(0.0)
                    .shrink()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .children(whats_sent_groups::<S>()),
            )
            .child(dialog_actions(
                None,
                Some(Note::View(footnote())),
                vec![done],
            ))
    })
}

/// `showSettingsSheet(<WhatsSentSheet />)`: the dev harness's way in.
pub fn show_whats_sent_sheet<S: Host>(ui: &mut SettingsUi) {
    show_settings_sheet(ui, Rc::new(whats_sent_sheet::<S>));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(shown: &[Shown]) -> Vec<&'static str> {
        shown.iter().map(|g| g.title).collect()
    }

    #[test]
    fn official_programs_go_before_sharing_off_and_added_plugins_last() {
        let shown = groups(&placeholder_plugin_disclosures());
        let t = titles(&shown);
        let at = |title: &str| t.iter().position(|x| *x == title).unwrap();
        assert_eq!(at("The ardia command") + 1, at(SHARING_OFF_TITLE));
        let n = WHATS_SENT.len();
        assert_eq!(
            t[at(SHARING_OFF_TITLE)..at(SHARING_OFF_TITLE) + 4],
            [
                SHARING_OFF_TITLE,
                WHATS_SENT[n - 2].title,
                sharing_copy::KEPT_ON_THIS_MAC,
                WHATS_SENT[n - 1].title
            ]
        );
        assert_eq!(
            t[t.len() - 2..],
            [plugin_sent_copy::ADDED_TITLE, "Weather forecasts"]
        );
        assert!(shown[t.len() - 2].heading);
    }

    #[test]
    fn no_added_plugin_means_no_added_heading() {
        let official: Vec<_> = placeholder_plugin_disclosures()
            .into_iter()
            .filter(|d| d.official)
            .collect();
        let t = titles(&groups(&official));
        assert!(!t.contains(&plugin_sent_copy::ADDED_TITLE));
        assert_eq!(t.len(), WHATS_SENT.len() + 2);
    }
}
