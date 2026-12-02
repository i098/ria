// Ported from ardia apps/browser/src/components/settings/panes/ConnectAccountSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bodies of the sheet, one per source: `GithubConnect` (ConnectAccountSheet.tsx:80-131), `BitbucketConnect`
//! (:133-153), `NotionConnect` (:155-170), `ConfluenceConnect` (:172-196) and `GoogleConnect` (:198-225).

use rune::{Align, El, TextEdit, Tx, col, text};

use super::connect_sheet::{ConnectUi, close, help, run};
use super::placeholder::{
    AccountConnector, Connect, LiveSourceId, copy_text, focus_window, open_url_from_settings,
    placeholder_connector, settings_browser_window, update_config,
};
use crate::host::Host;
use crate::settings::form::form_field;
use crate::settings::form::tokens::settings_type;
use crate::ui::controls::{FieldKeys, Push, PushKind, TextField};
use crate::ui::floating::dialog_actions;
use crate::ui::primitives::Divider;
use crate::ui::theme::{WeightName, space, use_theme, weight};

/// Which field of [`ConnectUi`] a text field edits.
#[derive(Clone, Copy)]
enum Slot {
    Token,
    User,
    Site,
    Email,
    ClientId,
    Secret,
}

impl Slot {
    fn of(self, ui: &ConnectUi) -> &TextEdit {
        match self {
            Slot::Token => &ui.token,
            Slot::User => &ui.user,
            Slot::Site => &ui.site,
            Slot::Email => &ui.email,
            Slot::ClientId => &ui.client_id,
            Slot::Secret => &ui.secret,
        }
    }

    fn of_mut(self, ui: &mut ConnectUi) -> &mut TextEdit {
        match self {
            Slot::Token => &mut ui.token,
            Slot::User => &mut ui.user,
            Slot::Site => &mut ui.site,
            Slot::Email => &mut ui.email,
            Slot::ClientId => &mut ui.client_id,
            Slot::Secret => &mut ui.secret,
        }
    }
}

/// The body of the sheet's source.
pub fn body<S: Host>(ui: &ConnectUi) -> El {
    match ui.source {
        LiveSourceId::Github => github::<S>(ui),
        LiveSourceId::Bitbucket => bitbucket::<S>(ui),
        LiveSourceId::Notion => notion::<S>(ui),
        LiveSourceId::Confluence => confluence::<S>(ui),
        LiveSourceId::Gdrive => google::<S>(ui),
    }
}

/// The connect that the fields of the sheet's source make (`go` of each body). The GitHub token connect, as Google's
/// needs a browser window.
pub fn request(ui: &ConnectUi) -> Connect {
    let text = |edit: &TextEdit| edit.text.clone();
    match ui.source {
        LiveSourceId::Github => Connect::Github {
            token: text(&ui.token),
        },
        LiveSourceId::Bitbucket => Connect::Bitbucket {
            user: text(&ui.user),
            token: text(&ui.token),
        },
        LiveSourceId::Notion => Connect::Notion {
            token: text(&ui.token),
        },
        LiveSourceId::Confluence => Connect::Confluence {
            site: text(&ui.site),
            email: text(&ui.email),
            token: text(&ui.token),
        },
        LiveSourceId::Gdrive => Connect::Google {
            window: settings_browser_window().unwrap_or_default(),
            client_id: text(&ui.client_id),
            secret: text(&ui.secret),
        },
    }
}

/// `go`: the connect of the fields. A second Enter while one runs does nothing.
fn go<S: Host>(s: &mut S) {
    let ui = &s.ui().connect_account;
    if ui.busy() {
        return;
    }
    let connect = request(ui);
    run(s, Ok(connect));
}

/// A labeled field of the sheet; Enter runs `submit` when there is one.
fn field<S: Host>(
    ui: &ConnectUi,
    label: &str,
    slot: Slot,
    placeholder: &str,
    secure: bool,
    submit: Option<fn(&mut S)>,
) -> El {
    let mut input = TextField::new(
        slot.of(ui),
        move |s: &mut S| slot.of_mut(&mut s.ui_mut().connect_account),
        placeholder,
    );
    if secure {
        input = input.secure();
    }
    if let Some(submit) = submit {
        input = input.keys(FieldKeys {
            submit: Some(Box::new(move |s: &mut S, _shift, _tx: &mut Tx| submit(s))),
            ..FieldKeys::default()
        });
    }
    form_field(label, false, input.build(&use_theme()))
}

/// `DialogActions` with Cancel and the primary connect button.
fn actions<S: Host>(ui: &ConnectUi, ready: bool, title: &str, busy_title: &str) -> El {
    let theme = use_theme();
    let busy = ui.busy();
    dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, close::<S>),
            Push::new(if busy { busy_title } else { title })
                .kind(PushKind::Primary)
                .disabled(!ready || busy)
                .build(&theme, go::<S>),
        ],
    )
}

fn filled(edit: &TextEdit) -> bool {
    !edit.text.trim().is_empty()
}

/// `GithubConnect` (ConnectAccountSheet.tsx:80-131): the device code while a flow waits, else the token and the
/// OAuth parts.
fn github<S: Host>(ui: &ConnectUi) -> El {
    if let Some(flow) = &ui.flow {
        return device_code::<S>(&flow.user_code);
    }
    let theme = use_theme();
    let submit: fn(&mut S) = |s| {
        if !s.ui().connect_account.token.text.is_empty() {
            go(s);
        }
    };
    col()
        .w_full()
        .child(help(
            "Paste a personal access token (classic: \"repo\" and \"read:org\" scopes; fine-grained: read access to pull requests, checks and metadata).",
        ))
        .child(field::<S>(
            ui,
            "Personal access token",
            Slot::Token,
            "ghp_…",
            true,
            Some(submit),
        ))
        .child(actions::<S>(ui, filled(&ui.token), "Connect", "Checking…"))
        // A stretched line takes the width of a column; inside a row box it would take the height.
        .child(Divider::new().thick().build().my(space::XL))
        .child(help(
            "Or sign in with your own GitHub OAuth app (Settings › Developer settings › OAuth Apps, with Device Flow enabled).",
        ))
        .child(field::<S>(
            ui,
            "OAuth app client ID",
            Slot::ClientId,
            "Iv1.…",
            false,
            None,
        ))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Sign In with GitHub…")
                    .disabled(!filled(&ui.client_id) || ui.busy())
                    .build(&theme, sign_in::<S>),
            ],
        ))
}

/// `signIn` (ConnectAccountSheet.tsx:86-94): saves the client ID, starts the flow, copies the code and opens the
/// page; the sheet stays busy until the code is approved.
fn sign_in<S: Host>(s: &mut S) {
    let client_id = s.ui().connect_account.client_id.text.trim().to_owned();
    update_config(|c| c.github_client_id = client_id.clone());
    match placeholder_connector().start_github_device_flow(&client_id) {
        Ok(flow) => {
            copy_text(&flow.user_code);
            open_url_from_settings(&flow.verification_uri);
            s.ui_mut().connect_account.flow = Some(flow);
            run(s, Ok(Connect::GithubDevice));
        }
        Err(message) => run(s, Err(message)),
    }
}

/// The device code state (ConnectAccountSheet.tsx:96-108): the code, large, selectable and centred.
fn device_code<S: Host>(code: &str) -> El {
    let theme = use_theme();
    let mut style = settings_type::code();
    style.weight = weight(WeightName::Semibold);
    col()
        .w_full()
        .child(help(
            "Enter this code on GitHub (it's on your clipboard), then approve Ria. This sheet closes when you're signed in.",
        ))
        .child(
            text(code.to_owned())
                .font(style)
                .color(theme.roles.text_primary)
                .selection_color(theme.roles.selection)
                .align(Align::Center)
                .selectable(true)
                .w_full()
                .mt(space::XL),
        )
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Cancel").build(&theme, cancel_flow::<S>),
                Push::new("Open GitHub")
                    .kind(PushKind::Primary)
                    .build(&theme, |s: &mut S| {
                        if let Some(flow) = &s.ui().connect_account.flow {
                            open_url_from_settings(&flow.verification_uri);
                        }
                    }),
            ],
        ))
}

/// Cancel of the device code: the flow stops, its wait fails with "Cancelled" (sources.ts:184), and the form shows.
fn cancel_flow<S: Host>(s: &mut S) {
    s.ui_mut().connect_account.flow = None;
    run(s, Err("Cancelled".into()));
}

/// `BitbucketConnect` (ConnectAccountSheet.tsx:133-153).
fn bitbucket<S: Host>(ui: &ConnectUi) -> El {
    col()
        .w_full()
        .child(help(
            "Create an API token (bitbucket.org › Personal settings › API tokens, with read access to pull requests and repositories), then enter your Atlassian account email with it. Bitbucket can't search review requests across repositories, so the folder lists your own pull requests.",
        ))
        .child(field::<S>(
            ui,
            "Email or username",
            Slot::User,
            "you@example.com",
            false,
            None,
        ))
        .child(field::<S>(ui, "API token", Slot::Token, "", true, Some(go::<S>)))
        .child(actions::<S>(
            ui,
            filled(&ui.user) && filled(&ui.token),
            "Connect",
            "Checking…",
        ))
}

/// `NotionConnect` (ConnectAccountSheet.tsx:155-170).
fn notion<S: Host>(ui: &ConnectUi) -> El {
    col()
        .w_full()
        .child(help(
            "Create an internal integration at notion.so/my-integrations (read content; read user information for editor names), copy its secret, and share the pages or teamspaces you want with it (••• › Connections).",
        ))
        .child(field::<S>(
            ui,
            "Internal integration secret",
            Slot::Token,
            "ntn_…",
            true,
            Some(go::<S>),
        ))
        .child(actions::<S>(ui, filled(&ui.token), "Connect", "Checking…"))
}

/// `ConfluenceConnect` (ConnectAccountSheet.tsx:172-196).
fn confluence<S: Host>(ui: &ConnectUi) -> El {
    col()
        .w_full()
        .child(help(
            "Create an API token at id.atlassian.com › Security › API tokens, then enter your Confluence Cloud site and account email.",
        ))
        .child(field::<S>(
            ui,
            "Site",
            Slot::Site,
            "https://your-team.atlassian.net",
            false,
            None,
        ))
        .child(field::<S>(
            ui,
            "Email",
            Slot::Email,
            "you@example.com",
            false,
            None,
        ))
        .child(field::<S>(ui, "API token", Slot::Token, "", true, Some(go::<S>)))
        .child(actions::<S>(
            ui,
            filled(&ui.site) && filled(&ui.email) && filled(&ui.token),
            "Connect",
            "Checking…",
        ))
}

/// `GoogleConnect` (ConnectAccountSheet.tsx:198-225).
fn google<S: Host>(ui: &ConnectUi) -> El {
    col()
        .w_full()
        .child(help(
            "In Google Cloud Console, enable the Drive API and create an OAuth client of type \"Desktop app\" (add yourself as a test user). Ria opens Google's consent page in a tab and reads the result from its redirect; it asks only to see your files' names and dates.",
        ))
        .child(field::<S>(
            ui,
            "Client ID",
            Slot::ClientId,
            "…apps.googleusercontent.com",
            false,
            None,
        ))
        .child(field::<S>(ui, "Client secret", Slot::Secret, "", true, None))
        .child(actions_google::<S>(ui))
}

fn actions_google<S: Host>(ui: &ConnectUi) -> El {
    let theme = use_theme();
    let busy = ui.busy();
    let ready = filled(&ui.client_id) && filled(&ui.secret);
    dialog_actions(
        None,
        None,
        vec![
            Push::new("Cancel").build(&theme, close::<S>),
            Push::new(if busy {
                "Waiting for Google…"
            } else {
                "Sign In with Google…"
            })
            .kind(PushKind::Primary)
            .disabled(!ready || busy)
            .build(&theme, go_google::<S>),
        ],
    )
}

/// `go` of Google (ConnectAccountSheet.tsx:201-206): no browser window fails; else that window comes first.
fn go_google<S: Host>(s: &mut S) {
    let connect = match settings_browser_window() {
        None => Err("Open a browser window first".to_owned()),
        Some(window) => {
            focus_window(&window);
            Ok(request(&s.ui().connect_account))
        }
    };
    run(s, connect);
}
