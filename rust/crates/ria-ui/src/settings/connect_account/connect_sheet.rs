// Ported from ardia apps/browser/src/components/settings/panes/ConnectAccountSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ConnectAccountSheet` (ConnectAccountSheet.tsx:17-63) and `Help` (:72-78), and the state of the sheet.
//!
//! Changes from Ardia:
//! - React keeps `busy`, `error`, the fields and the device flow in component state. Rune binds a field to the host
//!   state, so they live in [`ConnectUi`], a field of [`crate::host::Ui`].
//! - `run` awaits a promise. Here it keeps the outcome of the connect and when it is due. The view asks for a wake at
//!   that time, then shows a body under a new key whose `on_visible` settles it, as the import steps advance.

use std::time::{Duration, Instant};

use rune::{El, TextEdit, col, el};

use super::forms;
use super::placeholder::{
    AccountConnector, BAD_SECRET, Connect, DeviceFlow, LiveSourceId, placeholder_connector,
    placeholder_device_flow, placeholder_live_config, placeholder_source,
};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::{Host, Ui};
use crate::route::Route;
use crate::ui::floating::{SheetSize, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, look, space, use_theme};

const SHEET_KEY: &str = "connect-account-sheet";

/// A connect that runs: what it gives, and when. A due of `None` never settles (the busy fixture).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub due: Option<Instant>,
    pub outcome: Result<(), String>,
}

/// The state of the sheet: the source, the connect that runs, the error, the device code and the fields.
#[derive(Clone)]
pub struct ConnectUi {
    pub source: LiveSourceId,
    pub pending: Option<Pending>,
    pub error: Option<String>,
    pub flow: Option<DeviceFlow>,
    /// The token, API token or integration secret.
    pub token: TextEdit,
    /// The Bitbucket email or username.
    pub user: TextEdit,
    pub site: TextEdit,
    pub email: TextEdit,
    /// The GitHub OAuth app or Google client ID.
    pub client_id: TextEdit,
    /// The Google client secret.
    pub secret: TextEdit,
}

impl Default for ConnectUi {
    /// The fixture of `RIA_OPEN=settings-connect-account`: see [`ConnectUi::fixture`].
    fn default() -> Self {
        ConnectUi::fixture(&std::env::var("RIA_CONNECT_ACCOUNT").unwrap_or_default())
    }
}

impl ConnectUi {
    /// The sheet as it opens for `source`, with the fields that the config prefills.
    pub fn opened(source: LiveSourceId) -> ConnectUi {
        let config = placeholder_live_config();
        let client_id = match source {
            LiveSourceId::Gdrive => config.google_client_id,
            _ => config.github_client_id,
        };
        ConnectUi {
            source,
            pending: None,
            error: None,
            flow: None,
            token: TextEdit::new(""),
            user: TextEdit::new(config.bitbucket_user),
            site: TextEdit::new(config.confluence_site),
            email: TextEdit::new(config.confluence_email),
            client_id: TextEdit::new(client_id),
            secret: TextEdit::new(""),
        }
    }

    /// `RIA_CONNECT_ACCOUNT`: a source id (`github` by default, `bitbucket`, `notion`, `confluence`, `gdrive`), and
    /// after a dash `code` (the device code), `busy` (a connect that never ends) or `error` (a refused token).
    pub fn fixture(name: &str) -> ConnectUi {
        let (id, state) = name.split_once('-').unwrap_or((name, ""));
        let mut ui = ConnectUi::opened(LiveSourceId::parse(id).unwrap_or_default());
        let never = |outcome| Pending { due: None, outcome };
        match state {
            "code" => {
                ui.flow = Some(placeholder_device_flow());
                ui.pending = Some(never(Ok(())));
            }
            "busy" => {
                ui.token.replace_text("ghp_placeholder");
                ui.secret.replace_text("placeholder");
                ui.pending = Some(never(Ok(())));
            }
            "error" => {
                ui.token.replace_text(BAD_SECRET);
                ui.secret.replace_text(BAD_SECRET);
                let request = forms::request(&ui);
                ui.error = placeholder_connector().connect(&request).err();
            }
            _ => {}
        }
        ui
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Settles a connect that is due at `now`: `Some(true)` when it connected, `Some(false)` when it failed.
    pub fn settle(&mut self, now: Instant) -> Option<bool> {
        if self.pending.as_ref()?.due? > now {
            return None;
        }
        match self.pending.take()?.outcome {
            Ok(()) => Some(true),
            Err(message) => {
                self.error = Some(message);
                Some(false)
            }
        }
    }
}

/// `showSettingsSheet(<ConnectAccountSheet id={id} />)` (LiveFoldersSection.tsx:95): the sheet opens for `source`.
pub fn open(ui: &mut Ui, source: LiveSourceId) {
    ui.connect_account = ConnectUi::opened(source);
    ui.open(Route::SettingsConnectAccount);
}

/// `closeSettingsSheet`: the sheet closes, and a device flow that waits stops with it (ConnectAccountSheet.tsx:84).
pub fn close<S: Host>(s: &mut S) {
    let ui = s.ui_mut();
    ui.overlays.retain(|r| *r != Route::SettingsConnectAccount);
    ui.connect_account = ConnectUi::opened(ui.connect_account.source);
}

/// `run` (ConnectAccountSheet.tsx:21-32): the sheet is busy until the connect settles; an `Err` request fails at once.
pub fn run<S: Host>(s: &mut S, request: Result<Connect, String>) {
    let connector = placeholder_connector();
    let ui = &mut s.ui_mut().connect_account;
    ui.error = None;
    ui.pending = Some(match request {
        Ok(request) => Pending {
            due: Some(Instant::now() + Duration::from_secs_f64(connector.latency(&request))),
            outcome: connector.connect(&request),
        },
        Err(message) => Pending {
            due: Some(Instant::now()),
            outcome: Err(message),
        },
    });
}

/// Settles the connect that is due now; a success closes the sheet.
fn settle_now<S: Host>(s: &mut S) {
    if s.ui_mut().connect_account.settle(Instant::now()) == Some(true) {
        close(s);
    }
}

/// The body under a key of the phase of the connect: a busy body asks for a wake when its connect is due, and the
/// due body that follows settles it.
fn phased<S: Host>(ui: &ConnectUi, body: El) -> El {
    let now = Instant::now();
    match ui.pending.as_ref().map(|p| p.due) {
        Some(Some(due)) if due <= now => {
            body.key("connect-due").on_visible(|s: &mut S, shown, _| {
                if shown {
                    settle_now(s);
                }
            })
        }
        Some(Some(due)) => {
            let wait = due - now;
            body.key("connect-busy")
                .on_visible(move |_: &mut S, shown, tx| {
                    if shown {
                        tx.wake_after(wait);
                    }
                })
        }
        Some(None) => body.key("connect-waiting"),
        None => body.key("connect-idle"),
    }
}

/// `ConnectAccountSheet` (ConnectAccountSheet.tsx:51-62): a large sheet with the favicon and title, the body of the
/// source and the error.
pub fn connect_account_sheet<S: Host>(ui: &ConnectUi) -> El {
    let source = placeholder_source(ui.source);
    let dark = use_theme().dark;
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| close(s)).build(SHEET_KEY, || {
        let props = FaviconProps {
            size: 20.0,
            ..FaviconProps::new(source.site)
        };
        let icon = favicon(&*PlaceholderFavicons::themed(dark), &props);
        let mut content = col()
            .w_full()
            .child(dialog_title(
                &format!("Connect {}", source.name),
                Some(icon),
                None,
            ))
            .child(phased::<S>(
                ui,
                el().w_full().mt(space::L).child(forms::body::<S>(ui)),
            ));
        if let Some(error) = &ui.error {
            content = content.child(
                Text::new(error.clone())
                    .size(TypeSize::Caption)
                    .tone(|r| r.destructive)
                    .build()
                    .mt(space::ML),
            );
        }
        content
    })
}

/// `Help` (ConnectAccountSheet.tsx:72-78): small secondary text at the prose line height.
pub fn help(text: &str) -> El {
    Text::new(text)
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .line_height(look::prose_line_height::small())
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_due_connect_settles_once_and_keeps_its_error() {
        let now = Instant::now();
        let mut ui = ConnectUi::opened(LiveSourceId::Notion);
        ui.pending = Some(Pending {
            due: Some(now + Duration::from_secs(1)),
            outcome: Err("Notion didn't accept the token".into()),
        });
        assert_eq!(ui.settle(now), None);
        assert!(ui.busy());
        assert_eq!(ui.settle(now + Duration::from_secs(1)), Some(false));
        assert_eq!(ui.error.as_deref(), Some("Notion didn't accept the token"));
        assert!(!ui.busy());
        assert_eq!(ui.settle(now + Duration::from_secs(2)), None);
    }

    #[test]
    fn fixtures_open_each_state() {
        assert!(ConnectUi::fixture("github-code").flow.is_some());
        assert!(ConnectUi::fixture("notion-busy").busy());
        let error = ConnectUi::fixture("github-error");
        assert_eq!(
            error.error.as_deref(),
            Some("GitHub didn't accept the token")
        );
        assert_eq!(ConnectUi::fixture("gdrive").source, LiveSourceId::Gdrive);
        assert_eq!(ConnectUi::fixture("").source, LiveSourceId::Github);
        // A busy fixture never settles.
        assert_eq!(
            ConnectUi::fixture("github-busy").settle(Instant::now()),
            None
        );
    }
}
