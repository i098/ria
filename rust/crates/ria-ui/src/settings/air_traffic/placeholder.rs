// Ported from ardia apps/browser/src/state/airTraffic/rules.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What the rule sheet reads from stores that Ria does not have yet. Each item names the Ardia code that replaces it.
//!
//! - [`RuleStore`] and [`placeholder_rule_store`]: `tryAddAirTrafficRule`, `updateAirTrafficRule` and
//!   `removeAirTrafficRule` of state/airTraffic/store, and `siteHost`, `patternProblem` and `linkTextProblem` of
//!   state/airTraffic/rules. The rules live in memory.
//! - [`placeholder_routable_profiles`] and [`placeholder_route_groups`]: `useRoutableProfiles` and `useRouteGroups`
//!   of state/airTraffic/hooks.
//! - [`placeholder_source_apps`], [`COMMON_APPS`], [`source_app_key`] and [`pickable_apps`]: `useRecentSourceApps`
//!   of state/airTraffic/hooks and state/airTraffic/sourceApps.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ria_state::air_traffic::{
    AirTrafficRule, AirTrafficRuleOpen, LinkCondition, RuleDraft, RuleDraftOpen, SourceApp,
};
use ria_state::shared::match_pattern::parse_match_pattern;
use ria_state::shared::url_parts::url_parts;

use crate::settings::form::placeholder::{ProfileSummary, placeholder_profiles};

/// `MAX_AIR_TRAFFIC_RULES` (rules.ts:10).
pub const MAX_AIR_TRAFFIC_RULES: usize = 100;
/// `MAX_LINK_TEXT` (rules.ts:39).
pub const MAX_LINK_TEXT: usize = 2048;

/// Why the store refused a new rule (`RuleAdded`, store.ts:73).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Full,
    Exists,
    Unsaved,
}

/// The rule store and the rule checks the sheet calls.
pub trait RuleStore {
    fn rules(&self) -> Vec<AirTrafficRule>;
    /// `tryAddAirTrafficRule`: the new rule's id, or why it was refused.
    fn try_add(&mut self, draft: RuleDraft) -> Result<String, Refused>;
    /// `updateAirTrafficRule`: false when the rule could not be saved.
    fn update(&mut self, id: &str, draft: RuleDraft) -> bool;
    /// `removeAirTrafficRule`.
    fn remove(&mut self, id: &str);
    /// `siteHost` (rules.ts:25-37): the host a site rule keeps, or `None` for no site.
    fn site_host(&self, input: &str) -> Option<String> {
        site_host(input)
    }
    /// `patternProblem` (rules.ts:79-85).
    fn pattern_problem(&self, pattern: &str) -> Option<String> {
        pattern_problem(pattern)
    }
    /// `linkTextProblem` (rules.ts:65-71); `kind` is `contains` or `equals`.
    fn link_text_problem(&self, kind: &str, text: &str) -> Option<String> {
        link_text_problem(kind, text)
    }
}

/// The rules in memory.
pub struct PlaceholderRuleStore {
    pub rules: Vec<AirTrafficRule>,
    /// The most rules it keeps: [`MAX_AIR_TRAFFIC_RULES`], lower to show the "full" error.
    pub limit: usize,
    next_id: u32,
}

impl PlaceholderRuleStore {
    pub fn new(rules: Vec<AirTrafficRule>, limit: usize) -> PlaceholderRuleStore {
        PlaceholderRuleStore {
            rules,
            limit,
            next_id: 0,
        }
    }
}

impl RuleStore for PlaceholderRuleStore {
    fn rules(&self) -> Vec<AirTrafficRule> {
        self.rules.clone()
    }

    fn try_add(&mut self, draft: RuleDraft) -> Result<String, Refused> {
        if self.rules.len() >= self.limit {
            return Err(Refused::Full);
        }
        self.next_id += 1;
        let id = format!("rule-{}", self.next_id);
        if self.rules.iter().any(|r| r.id == id) {
            return Err(Refused::Exists);
        }
        self.rules.push(rule_of(id.clone(), draft));
        Ok(id)
    }

    fn update(&mut self, id: &str, draft: RuleDraft) -> bool {
        let Some(rule) = self.rules.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        *rule = rule_of(id.to_owned(), draft);
        true
    }

    fn remove(&mut self, id: &str) {
        self.rules.retain(|r| r.id != id);
    }
}

/// `cleanRule` (rules.ts:132-135): a group only for a named profile opening a new tab.
fn rule_of(id: String, draft: RuleDraft) -> AirTrafficRule {
    let open = match draft.open {
        RuleDraftOpen::Tab => AirTrafficRuleOpen::Tab,
        RuleDraftOpen::Window => AirTrafficRuleOpen::Window,
        RuleDraftOpen::LittleArdia => AirTrafficRuleOpen::LittleArdia,
    };
    let grouped = draft.profile_id.is_some() && open == AirTrafficRuleOpen::Tab;
    AirTrafficRule {
        profile_id: draft.profile_id,
        open,
        group_key: draft.group_key.filter(|_| grouped),
        id,
        enabled: draft.enabled,
        from: draft.from,
        when: draft.when,
    }
}

thread_local! {
    static STORE: Rc<RefCell<PlaceholderRuleStore>> = Rc::new(RefCell::new(PlaceholderRuleStore::new(
        vec![AirTrafficRule {
            profile_id: Some("p-1".to_owned()),
            open: AirTrafficRuleOpen::Tab,
            group_key: Some("g-standup".to_owned()),
            id: "rule-0".to_owned(),
            enabled: true,
            from: Some(SourceApp {
                bundle_id: Some("com.tinyspeck.slackmacgap".to_owned()),
                name: "Slack".to_owned(),
            }),
            when: LinkCondition::Site {
                host: "github.com".to_owned(),
            },
        }],
        MAX_AIR_TRAFFIC_RULES,
    )));
}

/// The window's rule store: one rule, from Slack to github.com in Work's "Standup" group.
pub fn placeholder_rule_store() -> Rc<RefCell<PlaceholderRuleStore>> {
    STORE.with(Rc::clone)
}

/// `useRoutableProfiles`: the profiles that are not incognito.
pub fn placeholder_routable_profiles() -> Vec<ProfileSummary> {
    placeholder_profiles()
}

/// A tab group a rule can open links in (`RouteGroup`, groups.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteGroup {
    pub key: &'static str,
    pub name: &'static str,
}

/// `useRouteGroups`: the open tab groups of the profile.
pub fn placeholder_route_groups(profile_id: &str) -> Vec<RouteGroup> {
    let group = |key, name| RouteGroup { key, name };
    match profile_id {
        "p-1" => vec![
            group("g-standup", "Standup"),
            group("g-research", "Research"),
        ],
        "p-2" => vec![group("g-travel", "Travel")],
        _ => Vec::new(),
    }
}

/// `useRecentSourceApps`: the apps that sent links lately, newest first.
pub fn placeholder_source_apps() -> Vec<SourceApp> {
    let app = |bundle_id: &str, name: &str| SourceApp {
        bundle_id: Some(bundle_id.to_owned()),
        name: name.to_owned(),
    };
    vec![
        app("com.figma.Desktop", "Figma"),
        app("com.tinyspeck.slackmacgap", "Slack"),
    ]
}

/// `COMMON_APPS` (sourceApps.ts:10-23).
pub const COMMON_APPS: [(&str, &str); 12] = [
    ("com.tinyspeck.slackmacgap", "Slack"),
    ("com.apple.mail", "Mail"),
    ("com.apple.MobileSMS", "Messages"),
    ("notion.id", "Notion"),
    ("com.linear", "Linear"),
    ("com.hnc.Discord", "Discord"),
    ("com.microsoft.teams2", "Microsoft Teams"),
    ("us.zoom.xos", "Zoom"),
    ("com.apple.iCal", "Calendar"),
    ("com.microsoft.Outlook", "Microsoft Outlook"),
    ("ru.keepcoder.Telegram", "Telegram"),
    ("net.whatsapp.WhatsApp", "WhatsApp"),
];

/// `sourceAppKey` (sourceApps.ts:25).
pub fn source_app_key(app: &SourceApp) -> String {
    app.bundle_id
        .clone()
        .unwrap_or_else(|| format!("name:{}", app.name))
        .to_lowercase()
}

/// `pickableApps` (sourceApps.ts:53-59): the recent apps and `extras`, then the common apps, each app once.
pub fn pickable_apps(
    recent: &[SourceApp],
    extras: &[Option<SourceApp>],
) -> (Vec<SourceApp>, Vec<SourceApp>) {
    let mut seen = HashSet::new();
    let listed = recent
        .iter()
        .chain(extras.iter().flatten())
        .filter(|app| seen.insert(source_app_key(app)))
        .cloned()
        .collect();
    let common = COMMON_APPS
        .iter()
        .map(|(bundle_id, name)| SourceApp {
            bundle_id: Some((*bundle_id).to_owned()),
            name: (*name).to_owned(),
        })
        .filter(|app| seen.insert(source_app_key(app)))
        .collect();
    (listed, common)
}

/// `siteHost` (rules.ts:25-37).
pub fn site_host(input: &str) -> Option<String> {
    let mut text = input.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if text.contains("://") {
        text = url_parts(&text)?.host;
        if text.is_empty() {
            return None;
        }
    } else {
        text = text
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .to_owned();
    }
    let text = text.strip_prefix("*.").unwrap_or(text.as_str());
    let text = text.strip_suffix('.').unwrap_or(text);
    if text.is_empty() {
        return None;
    }
    parse_match_pattern(&format!("*://*.{text}/*"))
        .ok()
        .map(|spec| spec.host)
        .filter(|host| !host.is_empty())
}

/// The scheme of `text`, with its `://`, when it starts with one (`SCHEME`, rules.ts:41).
fn scheme_len(text: &str) -> Option<usize> {
    let end = text.find("://")?;
    let scheme = &text[..end];
    let mut chars = scheme.chars();
    let shaped = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c));
    shaped.then_some(end + 3)
}

/// `linkText` (rules.ts:43).
fn link_text(text: &str) -> String {
    let text = text.trim().to_lowercase();
    let text = &text[scheme_len(&text).unwrap_or(0)..];
    text.strip_prefix("www.").unwrap_or(text).to_owned()
}

/// Whether `exactAddress` (rules.ts:58-63) finds a web page in `text`.
// shortcut: `url_parts` stands in for the WHATWG `URL` parser, so odd hosts it normalises pass or fail differently; use the rules port of slice 2.39 when it lands.
fn is_exact_address(text: &str) -> bool {
    let raw = text.trim();
    if raw.contains(['?', '#']) {
        return false;
    }
    let address = if scheme_len(raw).is_some() {
        raw.to_owned()
    } else {
        format!("http://{raw}")
    };
    url_parts(&address).is_some_and(|parts| {
        (parts.scheme == "http" || parts.scheme == "https")
            && parts.authority
            && !parts.host.is_empty()
    })
}

/// `linkTextProblem` (rules.ts:65-71).
pub fn link_text_problem(kind: &str, text: &str) -> Option<String> {
    if link_text(text)
        .chars()
        .all(|c| c.is_whitespace() || "/?#.:;,&=".contains(c))
    {
        return Some("it matches every link; pick Any link for that".to_owned());
    }
    if text.encode_utf16().count() > MAX_LINK_TEXT {
        return Some(format!("keep it under {MAX_LINK_TEXT} characters"));
    }
    if kind == "equals" && !is_exact_address(text) {
        return Some(
            "type a web address like example.com/docs, without ? or # (http and https only)"
                .to_owned(),
        );
    }
    None
}

/// `patternProblem` (rules.ts:79-85).
pub fn pattern_problem(pattern: &str) -> Option<String> {
    let text = pattern.trim();
    if text.is_empty() {
        return Some("type one, like *github* or https://*.example.com/docs/*".to_owned());
    }
    // `isWildcardPattern` (rules.ts:77).
    if text != "<all_urls>" && !text.contains("://") {
        return text
            .contains(char::is_whitespace)
            .then(|| "a pattern can't have spaces".to_owned());
    }
    parse_match_pattern(text).err()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_keeps_only_its_host() {
        assert_eq!(
            site_host(" https://GitHub.com/x?y ").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            site_host("*.example.com./docs").as_deref(),
            Some("example.com")
        );
        assert_eq!(site_host("   "), None);
    }

    #[test]
    fn patterns_and_link_texts_name_their_problem() {
        assert_eq!(pattern_problem("*github*"), None);
        assert!(pattern_problem("a b").is_some());
        assert!(pattern_problem("https://example.com").is_some());
        assert_eq!(link_text_problem("contains", "meet.google.com"), None);
        assert!(link_text_problem("contains", "https://www./").is_some());
        assert_eq!(link_text_problem("equals", "example.com/docs"), None);
        assert!(link_text_problem("equals", "example.com/docs?x").is_some());
    }

    #[test]
    fn a_full_store_refuses_and_a_rule_drops_its_group_off_a_tab() {
        let mut store = PlaceholderRuleStore::new(Vec::new(), 1);
        let draft = RuleDraft {
            group_key: Some("g".into()),
            profile_id: Some("p-1".into()),
            open: RuleDraftOpen::Window,
            ..RuleDraft::default()
        };
        let id = store.try_add(draft.clone()).unwrap();
        assert_eq!(store.rules[0].group_key, None);
        assert_eq!(store.try_add(draft), Err(Refused::Full));
        store.remove(&id);
        assert!(store.rules.is_empty());
    }
}
