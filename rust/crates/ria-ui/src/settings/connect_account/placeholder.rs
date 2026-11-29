// Ported from ardia apps/browser/src/components/settings/panes/ConnectAccountSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder stores of the Connect Account sheet. Each item names the Ardia store that replaces it.
//!
//! - [`AccountConnector`] and [`placeholder_connector`]: `state/live/sources` (`connectGithub`, `connectBitbucket`,
//!   `connectNotion`, `connectConfluence`, `startGithubDeviceFlow`) and `state/live/googleAuth`
//!   (`connectGoogleDrive`).
//! - [`placeholder_live_config`] and [`update_config`]: `live().config` and `updateConfig` of `state/live/store`.
//! - [`placeholder_source`]: `SOURCES` of `state/live/sources`.
//! - [`placeholder_device_flow`]: the device code that GitHub returns.
//! - [`copy_text`], [`open_url_from_settings`], [`settings_browser_window`] and [`focus_window`]: `state/app/system`,
//!   `state/settings/settingsWindows` and `state/windows/nativeWindow`. They only log.

use std::cell::RefCell;

/// `LiveSourceId` (`state/live/types.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveSourceId {
    #[default]
    Github,
    Bitbucket,
    Notion,
    Confluence,
    Gdrive,
}

impl LiveSourceId {
    pub const ALL: [LiveSourceId; 5] = [
        LiveSourceId::Github,
        LiveSourceId::Bitbucket,
        LiveSourceId::Notion,
        LiveSourceId::Confluence,
        LiveSourceId::Gdrive,
    ];

    /// The Ardia id: `github`, `bitbucket`, `notion`, `confluence` or `gdrive`.
    pub fn id(self) -> &'static str {
        match self {
            LiveSourceId::Github => "github",
            LiveSourceId::Bitbucket => "bitbucket",
            LiveSourceId::Notion => "notion",
            LiveSourceId::Confluence => "confluence",
            LiveSourceId::Gdrive => "gdrive",
        }
    }

    pub fn parse(id: &str) -> Option<LiveSourceId> {
        LiveSourceId::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// The name and site of a source (`LiveSource`, sources.ts:10-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveSource {
    pub name: &'static str,
    pub site: &'static str,
}

/// `SOURCES[id]` (sources.ts:33-150).
pub fn placeholder_source(id: LiveSourceId) -> LiveSource {
    let (name, site) = match id {
        LiveSourceId::Github => ("GitHub", "https://github.com"),
        LiveSourceId::Bitbucket => ("Bitbucket", "https://bitbucket.org"),
        LiveSourceId::Notion => ("Notion", "https://www.notion.so"),
        LiveSourceId::Confluence => ("Confluence", "https://www.atlassian.com"),
        LiveSourceId::Gdrive => ("Google Drive", "https://drive.google.com"),
    };
    LiveSource { name, site }
}

/// `LiveConfig` (store.ts:8-14): the values that the sheet prefills.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveConfig {
    pub github_client_id: String,
    pub bitbucket_user: String,
    pub confluence_site: String,
    pub confluence_email: String,
    pub google_client_id: String,
}

thread_local! {
    /// Ardia's default config is empty (store.ts:57); the placeholder has values so that the prefill shows.
    static CONFIG: RefCell<LiveConfig> = RefCell::new(LiveConfig {
        github_client_id: "Iv1.4f2c9a7e1b3d5068".into(),
        bitbucket_user: "you@example.com".into(),
        confluence_site: "https://your-team.atlassian.net".into(),
        confluence_email: "you@example.com".into(),
        google_client_id: "1234-ria.apps.googleusercontent.com".into(),
    });
}

/// `live().config`.
pub fn placeholder_live_config() -> LiveConfig {
    CONFIG.with(|c| c.borrow().clone())
}

/// `updateConfig`: changes the config in memory.
pub fn update_config(change: impl FnOnce(&mut LiveConfig)) {
    CONFIG.with(|c| change(&mut c.borrow_mut()));
}

/// The shown part of `DeviceFlow` (sources.ts:161). `done` and `cancel` are the pending connect of the sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceFlow {
    pub user_code: String,
    pub verification_uri: String,
}

/// The device code that GitHub returns (`/login/device/code`, sources.ts:164-167).
pub fn placeholder_device_flow() -> DeviceFlow {
    DeviceFlow {
        user_code: "WDJB-MJHT".into(),
        verification_uri: "https://github.com/login/device".into(),
    }
}

/// One connect of the sheet, with the values that it sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connect {
    Github {
        token: String,
    },
    /// The wait for the approval of a device code (`flow.done`).
    GithubDevice,
    Bitbucket {
        user: String,
        token: String,
    },
    Notion {
        token: String,
    },
    Confluence {
        site: String,
        email: String,
        token: String,
    },
    Google {
        window: String,
        client_id: String,
        secret: String,
    },
}

/// The connects of the live sources. A store replaces [`PlaceholderConnector`].
pub trait AccountConnector {
    /// What the connect gives: `Err` holds the message that the sheet shows.
    fn connect(&self, request: &Connect) -> Result<(), String>;
    /// How long the connect runs, in seconds.
    fn latency(&self, request: &Connect) -> f64;
    /// `startGithubDeviceFlow(clientId)` (sources.ts:163-187).
    fn start_github_device_flow(&self, client_id: &str) -> Result<DeviceFlow, String>;
}

/// The secret that the placeholder refuses, so that the error state shows.
pub const BAD_SECRET: &str = "bad";

/// Waits a short time, then succeeds; an empty secret or [`BAD_SECRET`] fails.
pub struct PlaceholderConnector;

pub fn placeholder_connector() -> PlaceholderConnector {
    PlaceholderConnector
}

impl AccountConnector for PlaceholderConnector {
    fn connect(&self, request: &Connect) -> Result<(), String> {
        let (name, secret) = match request {
            Connect::GithubDevice => return Ok(()),
            Connect::Github { token } => ("GitHub", token),
            Connect::Bitbucket { token, .. } => ("Bitbucket", token),
            Connect::Notion { token } => ("Notion", token),
            Connect::Confluence { token, .. } => ("Confluence", token),
            // sources' Google message (googleAuth.ts:220).
            Connect::Google { secret, .. } if secret.trim() == BAD_SECRET => {
                return Err("Google didn't return a refresh token".into());
            }
            Connect::Google { .. } => return Ok(()),
        };
        // GitHub's message (sources.ts:156); the other sources say the same with their name.
        match secret.trim() {
            "" | BAD_SECRET => Err(format!("{name} didn't accept the token")),
            _ => Ok(()),
        }
    }

    fn latency(&self, request: &Connect) -> f64 {
        match request {
            // The time that a user takes to approve the code on GitHub.
            Connect::GithubDevice => 8.0,
            _ => 0.8,
        }
    }

    fn start_github_device_flow(&self, _client_id: &str) -> Result<DeviceFlow, String> {
        Ok(placeholder_device_flow())
    }
}

/// `copyText` (state/app/system).
pub fn copy_text(text: &str) {
    eprintln!("ria-ui: copy {text:?} (placeholder: no clipboard)");
}

/// `openUrlFromSettings` (settingsWindows.ts:97-102).
pub fn open_url_from_settings(url: &str) {
    eprintln!("ria-ui: open {url} in a browser tab (placeholder: no tab opens)");
}

/// `settingsBrowserWindow` (settingsWindows.ts:92-95): the browser window that Settings opens pages in.
pub fn settings_browser_window() -> Option<String> {
    Some("window-1".into())
}

/// `focusWindow` (state/windows/nativeWindow).
pub fn focus_window(id: &str) {
    eprintln!("ria-ui: focus window {id} (placeholder: nothing comes to the front)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_connector_refuses_an_empty_or_bad_secret() {
        let c = placeholder_connector();
        let notion = |token: &str| Connect::Notion {
            token: token.into(),
        };
        assert_eq!(c.connect(&notion("ntn_1")), Ok(()));
        assert_eq!(
            c.connect(&notion(" bad ")),
            Err("Notion didn't accept the token".into())
        );
        assert!(c.connect(&notion("")).is_err());
        assert!(
            LiveSourceId::ALL
                .iter()
                .all(|s| LiveSourceId::parse(s.id()) == Some(*s))
        );
    }
}
