// Ported from ardia apps/browser/src/components/settings/panes/WebEngineSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Web engine, Switching engines and WebKit pages sections of the Advanced pane, the Add/Edit Rule sheet and
//! the How engines differ sheet.
//!
//! Changes from Ardia:
//! - `siteOf`, `defaultEngine` and `setWebsiteEngine` of state/engines are ported here, without the site cache;
//!   Ria has no engines store yet.
//! - The streaming sites row draws the `tv` symbol: the symbol set has no `play.tv`.
//! - The rule sheet's state is [`RuleSheet`], kept in [`super::AdvancedUi`].

use std::collections::HashMap;

use ria_core::omnibox::omnibox::resolve_input;
use ria_state::settings::{
    Settings, SettingsEngineMode, SettingsPageEngine, SettingsWebsiteEnginesValue,
};
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::url_parts::{host_with_port, web_url};
use rune::{El, TextEdit, Tx, col, el};

use super::passkey_access_row::passkey_access_row;
use super::placeholder::{
    ABOUT_ENGINES_TITLE, AdvancedSettings, PROTECTED_VIDEO_SITES, placeholder_advanced_settings,
    scheme_len, show_webkit_limits, update_settings,
};
use super::{AdvancedSheet, close_sheet, icon_button, section, show_sheet, site_favicon};
use crate::host::Host;
use crate::settings::form::{Row, form_field, group, setting_toggle};
use crate::settings::index::SettingId;
use crate::settings::tabs::placeholder::intern;
use crate::ui::controls::{FieldKeys, PickOption, PopUp, Push, PushKind, TextField};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// `SHOWN_STREAMING_SITES` (WebEngineSection.tsx:23).
const SHOWN_STREAMING_SITES: usize = 5;

/// The error of the rule sheet (WebEngineSection.tsx:97).
pub const RULE_ERROR: &str = "Enter a website address, like netflix.com.";

/// `PASSKEYS_WAITING` (WebEngineSection.tsx:136).
const PASSKEYS_WAITING: &str = "WebKit pages can't use passkeys until Apple grants Ria its browser passkey \
                                entitlement. Sign in with a passkey in Chromium meanwhile.";

/// The pop-up value and the `ENGINE_NAMES` title of an engine (WebEngineSection.tsx:16-19).
fn engine_option(engine: SettingsWebsiteEnginesValue) -> (&'static str, &'static str) {
    match engine {
        SettingsWebsiteEnginesValue::Chromium => ("chromium", "Chromium"),
        SettingsWebsiteEnginesValue::Webkit => ("webkit", "WebKit"),
    }
}

/// The engine of a pop-up value.
fn engine_of(value: &str) -> SettingsWebsiteEnginesValue {
    if value == "webkit" {
        SettingsWebsiteEnginesValue::Webkit
    } else {
        SettingsWebsiteEnginesValue::Chromium
    }
}

const ENGINES: [SettingsWebsiteEnginesValue; 2] = [
    SettingsWebsiteEnginesValue::Chromium,
    SettingsWebsiteEnginesValue::Webkit,
];

/// `ENGINE_OPTIONS` (WebEngineSection.tsx:16-19).
fn engine_options() -> Vec<PickOption> {
    ENGINES
        .iter()
        .map(|&e| {
            let (value, title) = engine_option(e);
            PickOption::new(value, title)
        })
        .collect()
}

/// `DEFAULT_ENGINE_OPTIONS` (WebEngineSection.tsx:21): "(recommended)" on `RECOMMENDED_ENGINE`, Chromium.
fn default_engine_options() -> Vec<PickOption> {
    vec![
        PickOption::new("chromium", "Chromium (recommended)"),
        PickOption::new("webkit", "WebKit"),
    ]
}

/// `siteOf` (engines.ts:30-38): the lower-case scheme, host and port of an `http` or `https` URL.
pub fn site_of(url: &str) -> Option<String> {
    let parts = web_url(url)?;
    Some(format!("{}://{}", parts.scheme, host_with_port(&parts)).to_lowercase())
}

/// `defaultEngine` (engines.ts:62): the engine of a single-engine mode, else the page engine; WebKit only where
/// the platform offers it.
pub fn default_engine(s: &Settings) -> SettingsWebsiteEnginesValue {
    let engine = match (s.engine_mode, s.page_engine) {
        (SettingsEngineMode::Chromium, _) => SettingsWebsiteEnginesValue::Chromium,
        (SettingsEngineMode::Webkit, _) | (_, SettingsPageEngine::Webkit) => {
            SettingsWebsiteEnginesValue::Webkit
        }
        _ => SettingsWebsiteEnginesValue::Chromium,
    };
    if PLATFORM_FEATURES.web_kit {
        engine
    } else {
        SettingsWebsiteEnginesValue::Chromium
    }
}

/// `setWebsiteEngine` (engines/actions.ts:85-92): set or, with `None`, drop the rule of the URL's site.
pub fn set_website_engine(url: &str, engine: Option<SettingsWebsiteEnginesValue>) {
    let Some(site) = site_of(url) else { return };
    update_settings(|s| match engine {
        Some(engine) => {
            s.website_engines.insert(site, engine);
        }
        None => {
            s.website_engines.remove(&site);
        }
    });
}

/// `siteLabel` (WebEngineSection.tsx:25).
fn site_label(site: &str) -> &str {
    site.strip_prefix("https://").unwrap_or(site)
}

/// The rule sites in the order of their labels (WebEngineSection.tsx:32).
pub fn sorted_sites(rules: &HashMap<String, SettingsWebsiteEnginesValue>) -> Vec<String> {
    let mut sites: Vec<String> = rules.keys().cloned().collect();
    sites.sort_by(|a, b| site_label(a).cmp(site_label(b)));
    sites
}

/// `WebEngineSection` (WebEngineSection.tsx:27-61).
pub fn web_engine_section<S: Host>() -> Vec<El> {
    let s = placeholder_advanced_settings().settings();
    let theme = use_theme();
    let automatic = s.engine_mode == SettingsEngineMode::Automatic;
    let protected_video = s.protected_video_in_web_kit;
    let (engine, _) = engine_option(default_engine(&s));
    let page_engine = PopUp::new("advanced-page-engine", engine, default_engine_options())
        .min_width(190.0)
        .build(&theme, |_: &mut S, picked| {
            let engine = if picked == "webkit" {
                SettingsPageEngine::Webkit
            } else {
                SettingsPageEngine::Chromium
            };
            update_settings(|s| s.page_engine = engine);
        });
    let mut rules_row = Row::<S>::new().anchor(SettingId::AdvancedWebsiteEngines);
    if !protected_video {
        rules_row = rules_row.child(Push::new("Add Streaming Sites").build(&theme, |_: &mut S| {
            update_settings(|s| s.protected_video_in_web_kit = true)
        }));
    }
    rules_row = rules_row.child(
        Push::new("Add Rule…")
            .icon("plus")
            .build(&theme, |s: &mut S| {
                show_sheet(s, AdvancedSheet::Rule(RuleSheet::new(None)))
            }),
    );
    let rule_rows: Vec<Option<El>> = if automatic {
        sorted_sites(&s.website_engines)
            .into_iter()
            .map(|site| {
                let engine = s.website_engines[&site];
                rule_row::<S>(site, engine)
            })
            .collect()
    } else {
        Vec::new()
    };
    let engine_rows = [
        Row::<S>::new()
            .anchor(SettingId::AdvancedPageEngine)
            .child(page_engine)
            .build(),
        rules_row.build(),
    ]
    .into_iter()
    .chain((automatic && protected_video).then(streaming_sites_row::<S>))
    .chain(rule_rows)
    .chain([setting_toggle::<S>(
        SettingId::AdvancedOfferWebKitForProtectedVideo,
        None,
    )]);
    let switching = group(
        None,
        [
            setting_toggle::<S>(SettingId::AdvancedEngineSwitchKeepsPage, None),
            setting_toggle::<S>(SettingId::AdvancedEngineSwitchAsksAboutUnsavedWork, None),
            setting_toggle::<S>(SettingId::AdvancedEngineSwitchCarriesSiteData, None),
        ],
    );
    let webkit_pages = group(
        None,
        [
            setting_toggle::<S>(SettingId::AdvancedWebKitFraudWarnings, None),
            Row::<S>::new()
                .anchor(SettingId::AdvancedEnginesDiffer)
                .on_press(|s: &mut S| show_sheet(s, AdvancedSheet::EnginesDiffer))
                .build(),
        ],
    );
    section::<S>("Web engine", group(None, engine_rows))
        .into_iter()
        .chain(section::<S>("Switching engines", switching))
        .chain(section::<S>("WebKit pages", webkit_pages))
        .collect()
}

/// `StreamingSitesRow` (WebEngineSection.tsx:63-77).
fn streaming_sites_row<S: Host>() -> Option<El> {
    let theme = use_theme();
    let shown =
        PROTECTED_VIDEO_SITES[..SHOWN_STREAMING_SITES.min(PROTECTED_VIDEO_SITES.len())].join(", ");
    let more = PROTECTED_VIDEO_SITES
        .len()
        .saturating_sub(SHOWN_STREAMING_SITES);
    let more = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    Row::<S>::new()
        .icon(el().size(20.0, 20.0).center().child(symbol(
            "tv",
            14.0,
            WeightName::Regular,
            theme.roles.icon,
        )))
        .title("Streaming sites")
        .description(format!(
            "{shown}{more} open in WebKit, which plays their protected video."
        ))
        .child(Text::new("WebKit").tone(|r| r.text_secondary).build())
        .child(icon_button::<S>(
            "streaming-sites",
            "trash",
            "Remove",
            |_| update_settings(|s| s.protected_video_in_web_kit = false),
        ))
        .build()
}

/// `RuleRow` (WebEngineSection.tsx:79-87).
fn rule_row<S: Host>(site: String, engine: SettingsWebsiteEnginesValue) -> Option<El> {
    let (value, _) = engine_option(engine);
    let picked_site = site.clone();
    let pop_up = PopUp::new(
        intern(&format!("advanced-rule:{site}")),
        value,
        engine_options(),
    )
    .min_width(110.0)
    .build(&use_theme(), move |_: &mut S, picked| {
        set_website_engine(&picked_site, Some(engine_of(picked)))
    });
    let (edited, removed) = (site.clone(), site.clone());
    Row::<S>::new()
        .icon(site_favicon(site.clone()))
        .title(site_label(&site).to_owned())
        .child(pop_up)
        .child(icon_button::<S>(
            &format!("rule-edit:{site}"),
            "pencil",
            "Edit",
            move |s| {
                let sheet = RuleSheet::new(Some((edited.clone(), engine)));
                show_sheet(s, AdvancedSheet::Rule(sheet))
            },
        ))
        .child(icon_button::<S>(
            &format!("rule-remove:{site}"),
            "trash",
            "Remove",
            move |_| set_website_engine(&removed, None),
        ))
        .build()
}

/// The state of `RuleSheet` (WebEngineSection.tsx:89-92): the edited site, the address field, the engine and the
/// error.
#[derive(Clone)]
pub struct RuleSheet {
    pub site: Option<String>,
    pub address: TextEdit,
    pub engine: SettingsWebsiteEnginesValue,
    pub error: Option<&'static str>,
}

impl RuleSheet {
    /// A sheet that adds a rule, or edits the rule `(site, engine)`.
    pub fn new(rule: Option<(String, SettingsWebsiteEnginesValue)>) -> RuleSheet {
        let (site, engine) = match rule {
            Some((site, engine)) => (Some(site), engine),
            None => (None, SettingsWebsiteEnginesValue::Webkit),
        };
        RuleSheet {
            address: TextEdit::new(site.as_deref().map_or("", site_label)),
            site,
            engine,
            error: None,
        }
    }
}

/// The rule sheet's state while it shows; the handlers run only then.
fn rule_sheet_mut<S: Host>(s: &mut S) -> &mut RuleSheet {
    match &mut s.ui_mut().advanced.sheet {
        Some(AdvancedSheet::Rule(sheet)) => sheet,
        _ => unreachable!("the rule sheet is open"),
    }
}

/// `save` (WebEngineSection.tsx:93-101). Editing to a new address drops the old rule.
fn save_rule<S: Host>(s: &mut S) {
    let sheet = rule_sheet_mut(s);
    let typed = sheet.address.text.trim();
    let url = if scheme_len(typed) > 0 {
        typed.to_owned()
    } else {
        resolve_input(typed, "")
    };
    let Some(target) = site_of(&url) else {
        sheet.error = Some(RULE_ERROR);
        return;
    };
    if let Some(site) = sheet.site.clone().filter(|site| *site != target) {
        set_website_engine(&site, None);
    }
    set_website_engine(&target, Some(sheet.engine));
    close_sheet(s);
}

/// `RuleSheet` (WebEngineSection.tsx:89-134).
pub fn rule_sheet<S: Host>(state: &RuleSheet) -> El {
    let theme = use_theme();
    let field = TextField::new(
        &state.address,
        |s: &mut S| &mut rule_sheet_mut(s).address,
        "netflix.com",
    )
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| save_rule(s))),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| close_sheet(s))),
        ..FieldKeys::default()
    })
    .build(&theme);
    let (value, _) = engine_option(state.engine);
    let opens_in = PopUp::new("advanced-rule-sheet-engine", value, engine_options())
        .build(&theme, |s: &mut S, picked| {
            rule_sheet_mut(s).engine = engine_of(picked)
        });
    let mut body = col()
        .w_full()
        .child(dialog_title(
            if state.site.is_some() { "Edit Rule" } else { "Add Rule" },
            None,
            Some(Subtitle::Text(
                "A rule matches the site's address exactly: its scheme, host and port. Subdomains need their own \
                 rule."
                    .to_owned(),
            )),
        ))
        .child(form_field("Website", false, field))
        .child(form_field("Opens in", true, opens_in));
    if let Some(error) = state.error {
        body = body.child(
            Text::new(error)
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML),
        );
    }
    let remove = state.site.clone().map(|site| {
        Push::new("Remove")
            .kind(PushKind::Destructive)
            .build(&theme, move |s: &mut S| {
                set_website_engine(&site, None);
                close_sheet(s);
            })
    });
    let save_title = if state.site.is_some() { "Save" } else { "Add" };
    body = body.child(dialog_actions(
        remove,
        None,
        vec![
            Push::new("Cancel").build(&theme, close_sheet::<S>),
            Push::new(save_title)
                .kind(PushKind::Primary)
                .build(&theme, save_rule::<S>),
        ],
    ));
    sheet::<S>(SheetSize::M, true, |s: &mut S, _| close_sheet(s))
        .build("advanced-rule-sheet", || body)
}

/// `EnginesDifferSheet` (WebEngineSection.tsx:138-157).
pub fn engines_differ_sheet<S: Host>() -> El {
    let theme = use_theme();
    let rows = group(
        None,
        [
            Row::<S>::new()
                .title("Separate sign-ins")
                .description(
                    "Each engine keeps its own cookies and site data in every profile. With Bring sign-ins along \
                     on, a site's cookies and saved data follow it to the other engine; other offline data stays \
                     put.",
                )
                .build(),
            passkey_access_row::<S>(PASSKEYS_WAITING, "Passkeys"),
            Row::<S>::new()
                .title(ABOUT_ENGINES_TITLE)
                .description("How Automatic picks an engine, and what WebKit pages can't do.")
                .on_press(|_: &mut S| show_webkit_limits("enginesPane"))
                .build(),
        ],
    );
    let body = col()
        .w_full()
        .child(dialog_title(
            "How engines differ",
            None,
            Some(Subtitle::Text(
                "Every page opens in Chromium or WebKit. Here's what changes between them."
                    .to_owned(),
            )),
        ))
        .child(col().w_full().mt(space::M).children(rows))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Done")
                    .kind(PushKind::Primary)
                    .build(&theme, close_sheet::<S>),
            ],
        ));
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| close_sheet(s))
        .build("advanced-engines-differ-sheet", || body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{StripAction, StripTab, TabAction, Ui};

    #[test]
    fn a_site_is_the_lower_case_web_origin() {
        assert_eq!(
            site_of("HTTPS://Netflix.com/watch?x=1").as_deref(),
            Some("https://netflix.com")
        );
        assert_eq!(
            site_of("http://localhost:8080/").as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            site_of("https://example.com:443/").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(site_of("file:///tmp/a"), None);
    }

    #[test]
    fn rules_sort_by_their_label() {
        let rules = HashMap::from([
            (
                "https://zeta.com".to_owned(),
                SettingsWebsiteEnginesValue::Webkit,
            ),
            (
                "http://beta.com".to_owned(),
                SettingsWebsiteEnginesValue::Webkit,
            ),
            (
                "https://alpha.com".to_owned(),
                SettingsWebsiteEnginesValue::Chromium,
            ),
        ]);
        assert_eq!(
            sorted_sites(&rules),
            ["https://alpha.com", "http://beta.com", "https://zeta.com"]
        );
    }

    #[derive(Default)]
    struct State {
        ui: Ui,
        address: TextEdit,
    }

    impl Host for State {
        fn ui(&self) -> &Ui {
            &self.ui
        }
        fn ui_mut(&mut self) -> &mut Ui {
            &mut self.ui
        }
        fn address(&self) -> &TextEdit {
            &self.address
        }
        fn address_mut(&mut self) -> &mut TextEdit {
            &mut self.address
        }
        fn can_go_back(&self) -> bool {
            false
        }
        fn can_go_forward(&self) -> bool {
            false
        }
        fn tabs(&self) -> Vec<StripTab> {
            Vec::new()
        }
        fn strip(&mut self, _: StripAction) {}
        fn tab(&mut self, _: TabAction) {}
    }

    #[test]
    fn a_rule_saved_for_a_new_address_drops_the_old_one() {
        let mut s = State::default();
        let netflix = (
            "https://netflix.com".to_owned(),
            SettingsWebsiteEnginesValue::Webkit,
        );
        show_sheet(&mut s, AdvancedSheet::Rule(RuleSheet::new(Some(netflix))));
        rule_sheet_mut(&mut s).address = TextEdit::new("https://www.netflix.com");
        save_rule(&mut s);
        assert!(
            s.ui.advanced.sheet.is_none(),
            "a saved rule closes the sheet"
        );
        let rules = placeholder_advanced_settings().settings().website_engines;
        assert_eq!(
            rules.get("https://www.netflix.com"),
            Some(&SettingsWebsiteEnginesValue::Webkit)
        );
        assert!(!rules.contains_key("https://netflix.com"));
    }

    #[test]
    fn an_address_that_is_no_website_keeps_the_sheet_with_an_error() {
        let mut s = State::default();
        show_sheet(&mut s, AdvancedSheet::Rule(RuleSheet::new(None)));
        rule_sheet_mut(&mut s).address = TextEdit::new("file:///tmp/a");
        save_rule(&mut s);
        assert!(matches!(
            &s.ui.advanced.sheet,
            Some(AdvancedSheet::Rule(sheet)) if sheet.error == Some(RULE_ERROR)
        ));
    }
}
