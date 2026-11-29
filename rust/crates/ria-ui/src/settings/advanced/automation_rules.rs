// Ported from ardia apps/browser/src/components/settings/panes/AutomationRules.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The automation rule rows of the Command line and automation section, and the `AutomationRules` section.
//!
//! Changes from Ardia:
//! - The rules come from [`placeholder_automation_rules`]; a press acts on the rule's key.

use std::iter::once;

use rune::El;

use super::icon_button;
use super::placeholder::{
    AutomationRuleRow, approve_automation_rule, placeholder_automation_rules,
    remove_automation_rule,
};
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::Push;
use crate::ui::theme::use_theme;

/// `RuleRow` (AutomationRules.tsx:7-15).
fn rule_row<S: Host>(rule: &AutomationRuleRow, pending: bool) -> Option<El> {
    let mut row = Row::<S>::new()
        .title(rule.name.clone())
        .description(rule.summary.clone());
    if pending {
        let key = rule.key.clone();
        row = row.child(
            Push::new("Approve")
                .build(&use_theme(), move |_: &mut S| approve_automation_rule(&key)),
        );
    }
    let key = rule.key.clone();
    row.child(icon_button::<S>(
        &format!("automation-rule:{}", rule.key),
        "trash",
        if pending { "Remove" } else { "Revoke" },
        move |_| remove_automation_rule(&key),
    ))
    .build()
}

/// `useAutomationRuleRows` (AutomationRules.tsx:17-24): the "Automation rules" row, then the pending rules, then the
/// approved ones.
pub fn automation_rule_rows<S: Host>() -> Vec<Option<El>> {
    let (pending, approved) = placeholder_automation_rules();
    let mut head = Row::<S>::new().anchor(SettingId::AdvancedAutomationRules);
    if pending.is_empty() && approved.is_empty() {
        let about = setting(SettingId::AdvancedAutomationRules)
            .description
            .clone()
            .unwrap_or_default();
        head = head.description(format!("{about} Nothing is waiting for approval."));
    }
    once(head.build())
        .chain(pending.iter().map(|rule| rule_row::<S>(rule, true)))
        .chain(approved.iter().map(|rule| rule_row::<S>(rule, false)))
        .collect()
}

/// `AutomationRules` (AutomationRules.tsx:26-34). No Ardia file draws it today.
pub fn automation_rules<S: Host>() -> Vec<El> {
    SectionHeader::new()
        .anchor(SettingId::AdvancedAutomationRules)
        .build::<S>()
        .into_iter()
        .chain(group(
            Some(SettingId::AdvancedAutomationRules),
            automation_rule_rows::<S>(),
        ))
        .collect()
}
