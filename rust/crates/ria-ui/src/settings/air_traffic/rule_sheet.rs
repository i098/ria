// Ported from ardia apps/browser/src/components/settings/panes/AirTrafficSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `RuleSheet` and `Line` (AirTrafficSheet.tsx:56-186): the sheet that adds or edits one link routing rule.
//!
//! Changes from Ardia:
//! - The `useState` values of `RuleSheet` live in [`RuleSheet`], in the window's `Ui`, because a text field edits a
//!   `TextEdit` of the host state.
//! - The sheet closes by taking `Route::SettingsAirTraffic` off the overlays (`closeSettingsSheet`).

use ria_state::air_traffic::{
    AirTrafficRule, AirTrafficRuleOpen, LinkCondition, RuleDraft, RuleDraftOpen, SourceApp,
};
use rune::{El, TextEdit, col, el, row};

use super::pickers::{
    AppPick, NO_GROUP, OPEN_OPTIONS, USED_LAST, USED_LAST_VALUE, app_picker, group_picker, intern,
    open_of, open_value, option, profile_options,
};
use super::placeholder::{Refused, RuleStore, placeholder_routable_profiles};
use super::{close, sheet_mut};
use crate::host::Host;
use crate::ui::controls::{FieldKeys, PickOption, PopUp, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// `KIND_OPTIONS` (AirTrafficSheet.tsx:56-62).
const KIND_OPTIONS: [PickOption; 5] = [
    option("any", "Any link"),
    option("site", "Links to a site"),
    option("pattern", "Links matching a pattern"),
    option("contains", "Links containing"),
    option("equals", "Links to exactly"),
];

/// `UNSAVED` (AirTrafficSheet.tsx:64).
const UNSAVED: &str = "Ria couldn't save the rule. Your changes are still here; try again.";
const FULL: &str = "That's the most rules Ria keeps. Remove one first.";

/// `LABEL_WIDTH` (AirTrafficSheet.tsx:182).
const LABEL_WIDTH: f32 = 52.0;

/// The condition field's placeholder of each kind (`PLACEHOLDERS`, AirTrafficSheet.tsx:69-74).
fn placeholder_of(kind: &str) -> &'static str {
    match kind {
        "site" => "github.com",
        "pattern" => "*github* or https://*.example.com/docs/*",
        "contains" => "meet.google.com",
        _ => "example.com/docs",
    }
}

/// `conditionText` (AirTrafficSheet.tsx:66-67).
fn condition_text(when: &LinkCondition) -> &str {
    match when {
        LinkCondition::Any => "",
        LinkCondition::Site { host } => host.as_str(),
        LinkCondition::Pattern { pattern } => pattern.as_str(),
        LinkCondition::Contains { text } | LinkCondition::Equals { text } => text.as_str(),
    }
}

fn kind_of(when: &LinkCondition) -> &'static str {
    match when {
        LinkCondition::Any => "any",
        LinkCondition::Site { .. } => "site",
        LinkCondition::Pattern { .. } => "pattern",
        LinkCondition::Contains { .. } => "contains",
        LinkCondition::Equals { .. } => "equals",
    }
}

/// The draft's copy of `open`: `ria-state` gives a draft its own enum.
fn draft_open(open: AirTrafficRuleOpen) -> RuleDraftOpen {
    match open {
        AirTrafficRuleOpen::Tab => RuleDraftOpen::Tab,
        AirTrafficRuleOpen::Window => RuleDraftOpen::Window,
        AirTrafficRuleOpen::LittleArdia => RuleDraftOpen::LittleArdia,
    }
}

/// `typedApp` (AirTrafficSheet.tsx:76-80): a name with dots between word parts is a bundle id.
fn typed_app(text: &str) -> Option<SourceApp> {
    let typed = text.trim();
    if typed.is_empty() {
        return None;
    }
    let word = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    let bundle = typed.contains('.') && typed.split('.').all(word);
    Some(SourceApp {
        bundle_id: bundle.then(|| typed.to_owned()),
        name: typed.to_owned(),
    })
}

/// The state of `RuleSheet` (AirTrafficSheet.tsx:82-91).
#[derive(Clone, Default)]
pub struct RuleSheet {
    /// The rule being edited; `None` adds one.
    pub rule: Option<AirTrafficRule>,
    pub from: Option<SourceApp>,
    /// "Other…" is picked: the app is typed.
    pub typing: bool,
    pub typed: TextEdit,
    /// A value of [`KIND_OPTIONS`].
    pub kind: &'static str,
    pub text: TextEdit,
    /// A profile id, or [`USED_LAST_VALUE`].
    pub profile_id: String,
    pub open: AirTrafficRuleOpen,
    pub group_key: String,
    pub error: Option<String>,
}

impl RuleSheet {
    /// The sheet prefilled from `rule`; a new rule opens in the first profile (AirTrafficSheet.tsx:84-91).
    pub fn new(rule: Option<AirTrafficRule>) -> RuleSheet {
        let first = placeholder_routable_profiles()
            .first()
            .map_or(USED_LAST_VALUE, |p| p.id)
            .to_owned();
        let Some(rule) = rule else {
            return RuleSheet {
                kind: "any",
                profile_id: first,
                ..RuleSheet::default()
            };
        };
        RuleSheet {
            from: rule.from.clone(),
            kind: kind_of(&rule.when),
            text: TextEdit::new(condition_text(&rule.when)),
            profile_id: rule.profile_id.clone().unwrap_or_default(),
            open: rule.open,
            group_key: rule.group_key.clone().unwrap_or_default(),
            rule: Some(rule),
            ..RuleSheet::default()
        }
    }

    /// The group line shows: a named profile opening a new tab (AirTrafficSheet.tsx:94).
    pub fn grouped(&self) -> bool {
        !self.profile_id.is_empty() && self.open == AirTrafficRuleOpen::Tab
    }

    /// `pickApp` (AirTrafficSheet.tsx:97-100).
    pub fn pick_app(&mut self, pick: AppPick) {
        self.typing = pick == AppPick::Other;
        match pick {
            AppPick::Any => self.from = None,
            AppPick::App(app) => self.from = Some(app),
            AppPick::Other => {}
        }
    }

    fn fail(&mut self, error: impl Into<String>) -> bool {
        self.error = Some(error.into());
        false
    }

    /// The link condition of the draft, or the error text of its problem (AirTrafficSheet.tsx:104-117).
    fn condition(&self, store: &dyn RuleStore) -> Result<LinkCondition, String> {
        let text = self.text.text.trim().to_owned();
        Ok(match self.kind {
            "site" => LinkCondition::Site {
                host: store
                    .site_host(&self.text.text)
                    .ok_or("Enter a site, like github.com. Its subdomains count too.")?,
            },
            "pattern" => match store.pattern_problem(&self.text.text) {
                Some(problem) => return Err(format!("That pattern doesn't work: {problem}.")),
                None => LinkCondition::Pattern { pattern: text },
            },
            kind @ ("contains" | "equals") => {
                match store.link_text_problem(kind, &self.text.text) {
                    Some(problem) => return Err(format!("That doesn't work: {problem}.")),
                    None if kind == "contains" => LinkCondition::Contains { text },
                    None => LinkCondition::Equals { text },
                }
            }
            _ => LinkCondition::Any,
        })
    }

    /// `save` (AirTrafficSheet.tsx:101-125): check the draft and store it. True when the sheet must close.
    pub fn save(&mut self, store: &mut dyn RuleStore) -> bool {
        let app = if self.typing {
            typed_app(&self.typed.text)
        } else {
            self.from.clone()
        };
        if self.typing && app.is_none() {
            return self.fail("Type the app's name or bundle ID, like com.tinyspeck.slackmacgap.");
        }
        let when = match self.condition(store) {
            Ok(when) => when,
            Err(error) => return self.fail(error),
        };
        let draft = RuleDraft {
            group_key: Some(self.group_key.clone()).filter(|key| self.grouped() && !key.is_empty()),
            profile_id: Some(self.profile_id.clone()).filter(|id| !id.is_empty()),
            open: draft_open(self.open),
            // Adding keeps the rule on; editing keeps its switch (AirTrafficSheet.tsx:116).
            enabled: self.rule.as_ref().is_none_or(|rule| rule.enabled),
            from: app,
            when,
        };
        match &self.rule {
            Some(rule) => {
                if !store.update(&rule.id, draft) {
                    return self.fail(UNSAVED);
                }
            }
            None => {
                if let Err(refused) = store.try_add(draft) {
                    return self.fail(if refused == Refused::Full {
                        FULL
                    } else {
                        UNSAVED
                    });
                }
            }
        }
        true
    }
}

/// Save, and close the sheet when the rule is stored.
fn save<S: Host>(s: &mut S) {
    let store = super::placeholder::placeholder_rule_store();
    if sheet_mut(s).save(&mut *store.borrow_mut()) {
        close(s);
    }
}

/// Return saves and Escape closes (AirTrafficSheet.tsx:134, 142).
fn field_keys<S: Host>() -> FieldKeys<S> {
    FieldKeys {
        submit: Some(Box::new(|s: &mut S, _, _| save(s))),
        escape: Some(Box::new(|s: &mut S, _| close(s))),
        ..FieldKeys::default()
    }
}

/// `RuleSheet` (AirTrafficSheet.tsx:127-169).
pub fn view<S: Host>(state: &RuleSheet) -> El {
    let theme = use_theme();
    let editing = state.rule.is_some();
    let mut body = col().w_full().child(dialog_title(
        if editing { "Edit Rule" } else { "Add Rule" },
        None,
        Some(Subtitle::Text(
            "Links from other apps that fit this rule open where you choose.".to_owned(),
        )),
    ));
    let from = (!state.typing).then_some(state.from.as_ref()).flatten();
    body = body.child(line(
        "From",
        app_picker::<S>(
            "air-traffic-from",
            from,
            "Any app",
            true,
            &[],
            |s: &mut S, pick| sheet_mut(s).pick_app(pick),
        ),
    ));
    if state.typing {
        body = body.child(field_below(
            TextField::new(
                &state.typed,
                |s: &mut S| &mut sheet_mut(s).typed,
                "App name or bundle ID",
            )
            .autofocus()
            .keys(field_keys())
            .build(&theme),
        ));
    }
    body = body.child(line(
        "Links",
        PopUp::new("air-traffic-kind", state.kind, KIND_OPTIONS.to_vec())
            .min_width(180.0)
            .build(&theme, |s: &mut S, kind| {
                let sheet = sheet_mut(s);
                sheet.kind = kind;
                sheet.error = None;
            }),
    ));
    if state.kind != "any" {
        let mut field = TextField::new(
            &state.text,
            |s: &mut S| &mut sheet_mut(s).text,
            placeholder_of(state.kind),
        )
        .keys(field_keys());
        if state.kind == "pattern" {
            field = field.mono();
        }
        body = body.child(field_below(field.build(&theme)));
    }
    body = body.child(line(
        "Open in",
        PopUp::new(
            "air-traffic-profile",
            intern(&state.profile_id),
            profile_options(&placeholder_routable_profiles(), USED_LAST),
        )
        .min_width(180.0)
        .build(&theme, |s: &mut S, id| {
            let sheet = sheet_mut(s);
            sheet.profile_id = id.to_owned();
            sheet.group_key = NO_GROUP.to_owned();
        }),
    ));
    body = body.child(line(
        "As",
        PopUp::new(
            "air-traffic-open",
            open_value(state.open),
            OPEN_OPTIONS.to_vec(),
        )
        .min_width(180.0)
        .build(&theme, |s: &mut S, open| sheet_mut(s).open = open_of(open)),
    ));
    if state.grouped() {
        body = body.child(line(
            "Group",
            group_picker::<S>(
                "air-traffic-group",
                &state.profile_id,
                &state.group_key,
                |s: &mut S, key| sheet_mut(s).group_key = key.to_owned(),
            ),
        ));
    }
    if let Some(error) = &state.error {
        body = body.child(
            Text::new(error.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    let leading = editing.then(|| {
        Push::new("Remove")
            .kind(PushKind::Destructive)
            .build(&theme, |s: &mut S| {
                let id = sheet_mut(s).rule.as_ref().map(|rule| rule.id.clone());
                if let Some(id) = id {
                    super::placeholder::placeholder_rule_store()
                        .borrow_mut()
                        .remove(&id);
                }
                close(s);
            })
    });
    body = body.child(dialog_actions(
        leading,
        None,
        vec![
            Push::new("Cancel").build(&theme, close::<S>),
            Push::new(if editing { "Save" } else { "Add" })
                .kind(PushKind::Primary)
                .build(&theme, save::<S>),
        ],
    ));
    el().key("air-traffic").w_full().h_full().child(
        sheet::<S>(SheetSize::M, true, |s: &mut S, _| close(s)).build("air-traffic-sheet", || body),
    )
}

/// `Line` (AirTrafficSheet.tsx:171-180): the right-aligned caption, then the control.
fn line(label: &str, control: El) -> El {
    row()
        .mt(space::L)
        .items_center()
        .gap(space::ML)
        .child(
            row().w(LABEL_WIDTH).justify_end().child(
                Text::new(label)
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .build(),
            ),
        )
        .child(control)
}

/// `FIELD_BELOW` (AirTrafficSheet.tsx:185): a field under a line, in from the label.
fn field_below(field: El) -> El {
    row()
        .mt(space::S)
        .ml(LABEL_WIDTH + space::ML)
        .child(field.grow(1.0).min_w(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::air_traffic::placeholder::PlaceholderRuleStore;

    #[test]
    fn typed_apps_with_dots_are_bundle_ids() {
        assert_eq!(
            typed_app(" com.acme.App ").unwrap().bundle_id.as_deref(),
            Some("com.acme.App")
        );
        assert_eq!(typed_app("Acme Chat").unwrap().bundle_id, None);
        assert_eq!(typed_app("  "), None);
    }

    #[test]
    fn save_checks_the_draft_then_adds_or_says_the_store_is_full() {
        let mut store = PlaceholderRuleStore::new(Vec::new(), 1);
        let mut sheet = RuleSheet::new(None);
        sheet.pick_app(AppPick::Other);
        assert!(!sheet.save(&mut store));
        assert!(
            sheet
                .error
                .as_deref()
                .unwrap()
                .starts_with("Type the app's name")
        );
        sheet.typed = TextEdit::new("com.acme.Chat");
        sheet.kind = "site";
        sheet.text = TextEdit::new("https://GitHub.com/docs");
        assert!(sheet.save(&mut store));
        let rule = &store.rules[0];
        assert!(rule.enabled);
        assert_eq!(
            rule.profile_id.as_deref(),
            Some(crate::settings::form::placeholder::placeholder_profiles()[0].id)
        );
        assert_eq!(
            rule.from.as_ref().unwrap().bundle_id.as_deref(),
            Some("com.acme.Chat")
        );
        assert_eq!(
            rule.when,
            LinkCondition::Site {
                host: "github.com".into()
            }
        );
        assert!(!RuleSheet::new(None).save(&mut store));
    }

    #[test]
    fn editing_keeps_the_rules_switch() {
        let mut rule = AirTrafficRule {
            id: "r".into(),
            enabled: false,
            ..AirTrafficRule::default()
        };
        let mut store = PlaceholderRuleStore::new(vec![rule.clone()], 5);
        rule.when = LinkCondition::Pattern {
            pattern: "*docs*".into(),
        };
        let mut sheet = RuleSheet::new(Some(rule));
        assert_eq!(
            (sheet.kind, sheet.text.text.as_str()),
            ("pattern", "*docs*")
        );
        assert!(sheet.save(&mut store));
        assert!(!store.rules[0].enabled);
    }
}
