// Ported from ardia apps/browser/src/components/settings/rows/types.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Row and section types of the Settings index, and the constants that several row files share.
//!
//! Ardia keys each row by its object key; here a row carries its `id`, and a section keeps its rows
//! in a `Vec`, so the source order stays the order of the TypeScript object. The `shown` rules read
//! the settings store of ria-state.

use std::fmt;
use std::sync::Arc;

use ria_state::settings::Settings;

use super::SettingId;

/// What every `shown` rule reads besides the settings (`SettingsEnv`, rows/types.ts:3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsEnv {
    /// The tabs are across the top, not in the sidebar.
    pub top: bool,
    pub glass: bool,
    pub sync_on: bool,
    pub calendar_access: bool,
    /// The names of the official plugins that this build offers.
    pub official_plugins: Vec<String>,
}

/// A `shown` rule (`shown`, rows/types.ts:4): false hides the row in the given settings and env.
pub type Shown = Arc<dyn Fn(&Settings, &SettingsEnv) -> bool + Send + Sync>;

/// One Settings row (`SettingRow`, rows/types.ts:4), with the id that its object key gives it in
/// Ardia.
#[derive(Clone)]
pub struct SettingRow {
    pub id: SettingId,
    pub title: String,
    pub description: Option<String>,
    pub explained: bool,
    pub keywords: Vec<String>,
    pub shown: Option<Shown>,
    pub needs: Option<String>,
}

impl fmt::Debug for SettingRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingRow")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("description", &self.description)
            .field("explained", &self.explained)
            .field("keywords", &self.keywords)
            .field("shown", &self.shown.is_some())
            .field("needs", &self.needs)
            .finish()
    }
}

/// Starts a row with its id and title. The methods of [`SettingRow`] add the optional fields.
pub fn row(id: SettingId, title: impl Into<String>) -> SettingRow {
    SettingRow {
        id,
        title: title.into(),
        description: None,
        explained: false,
        keywords: Vec::new(),
        shown: None,
        needs: None,
    }
}

impl SettingRow {
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn explained(mut self) -> Self {
        self.explained = true;
        self
    }

    pub fn keywords<S: AsRef<str>>(mut self, keywords: &[S]) -> Self {
        self.keywords = keywords.iter().map(|k| k.as_ref().to_owned()).collect();
        self
    }

    pub fn shown(
        mut self,
        rule: impl Fn(&Settings, &SettingsEnv) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.shown = Some(Arc::new(rule));
        self
    }

    pub fn needs(mut self, needs: impl Into<String>) -> Self {
        self.needs = Some(needs.into());
        self
    }
}

/// A titled group of rows in a pane (`SettingSection`, rows/types.ts:5).
#[derive(Debug, Clone)]
pub struct SettingSection {
    pub section: &'static str,
    pub rows: Vec<SettingRow>,
}

impl SettingSection {
    pub fn new(section: &'static str, rows: Vec<SettingRow>) -> Self {
        Self { section, rows }
    }
}

/// The app name in Settings text (`APP`, rows/types.ts:7).
pub const APP: &str = "Ardia";

/// Keywords of every row that tells what WebKit pages cannot do (`WEBKIT_LIMITS_KEYWORDS`,
/// rows/types.ts:9).
pub const WEBKIT_LIMITS_KEYWORDS: &[&str] = &[
    "webkit limitations",
    "limitations",
    "not supported",
    "unsupported",
    "passkeys",
    "security keys",
    "picture in picture",
    "client hints",
    "midi",
    "casting",
    "chromecast",
    "chrome.debugger",
    "webrequest",
    "removeparam",
    "about engines",
    "how automatic works",
];

/// The title and keywords of the engine-mode row of General (`ENGINE_MODE_ROW`,
/// rows/types.ts:11-14).
pub struct EngineModeRow {
    pub title: &'static str,
    pub keywords: &'static [&'static str],
}

pub const ENGINE_MODE_ROW: EngineModeRow = EngineModeRow {
    title: "Engine",
    keywords: &[
        "engine mode",
        "only",
        "just",
        "chromium only",
        "webkit only",
        "safari",
        "automatic",
        "always",
    ],
};
