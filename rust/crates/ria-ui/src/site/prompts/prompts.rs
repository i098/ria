// Ported from ardia apps/browser/src/components/site/Prompts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The page prompts: permission, blocked pop-ups, password, card and address, verification code and external app,
//! with the shared `PromptBody`.
//!
//! Changes from Ardia:
//! - Each prompt reads the fixture tab of [`super::fixture`] in place of `usePage(tabId, …)`, and its local state
//!   (`chosen`, `always`) lives there too, keyed to the shown request.
//! - A prompt without a dismissal is a Rune popover without a modal, which is Ardia's `modal={false}`; the blocked
//!   pop-ups popover dismisses on an outside press and on Escape, as `dismissPopoverByPress` does.
//! - The password mask draws with Rune text at the wide tracking, because the kit `Text` has no tracking.

#![allow(clippy::module_inception)] // the issue names `prompts/prompts.rs`

use rune::{El, col, el, row, text};

use super::fixture::{
    self, AutofillAnswer, AutofillKind, AutofillPrompt, PasswordAnswer, PasswordPrompt,
    PasswordState, SitePrompts, describe_permission, verification_code_copy,
};
use super::parts::{admit, check_row, guarded, present, prompt_icon, well};
use crate::ui::controls::Pill;
use crate::ui::floating::panel_close_button;
use crate::ui::floating::popover::panel;
use crate::ui::floating::{MenuRow, Popover, PopoverWidth, dialog_actions, menu_separator};
use crate::ui::primitives::{Role, Text, symbol};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, font, radius, space, tracking, use_theme,
};
use ria_state::shared::url::host_or_origin;

/// `PROMPT_IMAGE`.
const PROMPT_IMAGE: f32 = 32.0;
/// `CHECK_GLYPH` of `UsernameChoice`.
const CHECK_GLYPH: f32 = 14.0;

pub const PERMISSION_PROMPT_WIDTH: PopoverWidth = PopoverWidth::S;
pub const EXTERNAL_APP_WIDTH: PopoverWidth = PopoverWidth::M;
pub const BLOCKED_POPUPS_WIDTH: PopoverWidth = PopoverWidth::L;

/// `PromptBody` (`Prompts.tsx:24-61`): the image and icon row, the title and the optional message, the detail and
/// the actions, at the panel inset.
pub fn prompt_body(
    icons: &[&str],
    image: Option<El>,
    title: &str,
    message: Option<&str>,
    detail: Option<El>,
    actions: Vec<El>,
) -> El {
    let mut icon_row = row().gap(space::S);
    if let Some(image) = image {
        icon_row = icon_row.child(image);
    }
    let icon_row = icon_row.children(icons.iter().map(|i| prompt_icon(i)));
    let mut copy = col()
        .gap(space::XS)
        .child(Text::new(title).weight(WeightName::Semibold).build());
    if let Some(message) = message {
        copy = copy.child(
            Text::new(message)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        );
    }
    let mut top = col().gap(space::ML).child(icon_row).child(copy);
    if let Some(detail) = detail {
        top = top.child(detail);
    }
    col()
        .w_full()
        .padding(panel::INSET)
        .child(top)
        .child(dialog_actions(None, None, actions))
}

/// A prompt pill.
fn pill<S: 'static>(title: &str, primary: bool, on_press: impl Fn(&mut S) + 'static) -> El {
    Pill::prompt(title)
        .primary(primary)
        .build(&use_theme(), on_press)
}

/// The popover's content: the body with the panel close button over its top right corner.
pub fn with_close(body: El, close: El) -> El {
    col().w_full().child(body).child(close)
}

/// `PermissionPrompt` (`Prompts.tsx:68-84`).
pub fn permission<S: 'static>(p: &SitePrompts, left: f32, top: f32) -> Option<El> {
    let request = p.permission.as_ref()?;
    let id = request.id;
    present("permission", &id.to_string());
    let (icons, question) = describe_permission(request);
    let answer = |a: &'static str| {
        guarded::<S>("permission", move || {
            fixture::with(|p| p.answer_permission(id, a))
        })
    };
    let body = prompt_body(
        &icons,
        None,
        &question,
        Some("Click the lock to change this any time"),
        None,
        vec![
            pill("Don't Allow", false, answer("deny")),
            pill("Allow", true, answer("accept")),
        ],
    );
    Some(
        Popover::<S>::new(PERMISSION_PROMPT_WIDTH, top)
            .left(left)
            .build(&format!("permission-{id}"), || {
                with_close(body, panel_close_button(None, answer("dismiss")))
            }),
    )
}

/// `BlockedPopupsPrompt` (`Prompts.tsx:88-151`): the three choices, then the last five blocked pop-ups.
pub fn blocked_popups<S: 'static>(p: &SitePrompts, right: f32, top: f32) -> Option<El> {
    let first = p.popups.first().filter(|_| p.popups_open)?;
    let site = host_or_origin(&first.origin);
    let body = prompt_body(
        &["macwindow.badge.plus"],
        None,
        &format!("Always allow pop-ups from {site}?"),
        Some(&format!(
            "Allow {site} to always open pop-up windows, choose every time, or always deny pop-ups."
        )),
        None,
        vec![
            pill("Always Deny", false, |_: &mut S| {
                fixture::with(SitePrompts::popups_always_deny)
            }),
            pill("Only Once", false, |_: &mut S| {
                fixture::with(|p| p.popups_open_all(false))
            }),
            pill("Always Allow", true, |_: &mut S| {
                fixture::with(|p| p.popups_open_all(true))
            }),
        ],
    );
    let shown = p.popups.len().saturating_sub(5);
    let rows = p.popups[shown..].iter().map(|popup| {
        let id = popup.id;
        let title = match popup
            .url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
        {
            "" => "about:blank".to_owned(),
            rest => rest.to_owned(),
        };
        MenuRow::new(title)
            .icon("arrow.up.forward.app")
            .on_press(move |_: &mut S| fixture::with(|p| p.open_popup(id)))
            .build()
    });
    let mut content = col()
        .w_full()
        .pb(panel::LIST_PADDING)
        .child(body)
        .child(menu_separator())
        .children(rows);
    if p.popups.len() > 5 {
        content = content.child(
            el().pl(panel::TEXT_COLUMN).pt(space::XXS).child(
                Text::new(format!("and {} more", p.popups.len() - 5))
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .build(),
            ),
        );
    }
    Some(
        Popover::<S>::new(BLOCKED_POPUPS_WIDTH, top)
            .right(right)
            .on_dismiss(|_: &mut S, _| fixture::with(|p| p.popups_open = false))
            .build("blocked-popups", || content),
    )
}

/// `PasswordPrompt` (`Prompts.tsx:153-202`).
pub fn password<S: 'static>(p: &SitePrompts, right: f32, top: f32) -> Option<El> {
    let prompt = p.password.as_ref()?;
    let key = prompt.key();
    present("password", &key);
    let site = host_or_origin(&prompt.origin);
    let update = prompt.state == PasswordState::Update;
    let username = p
        .password_choice
        .clone()
        .unwrap_or_else(|| prompt.username.clone());
    let answer = |a: PasswordAnswer| {
        let username = username.clone();
        guarded::<S>("password", move || {
            fixture::with(|p| p.answer_password(a, &username))
        })
    };
    let detail = password_detail::<S>(prompt, &username, update);
    let mut actions = Vec::new();
    if !update {
        actions.push(pill(
            "Never on This Site",
            false,
            answer(PasswordAnswer::Never),
        ));
    }
    actions.push(pill(
        "Not Now",
        false,
        answer(if update {
            PasswordAnswer::Nope
        } else {
            PasswordAnswer::Dismiss
        }),
    ));
    actions.push(pill(
        if update { "Update" } else { "Save" },
        true,
        answer(if update {
            PasswordAnswer::Update
        } else {
            PasswordAnswer::Save
        }),
    ));
    let (title, message) = if update {
        (
            "Update saved password?".to_owned(),
            format!("It will be auto-filled on {site}"),
        )
    } else {
        (
            format!("Save password for {site}?"),
            "That way, it'll be auto-filled next time".to_owned(),
        )
    };
    let body = prompt_body(
        &["key.fill"],
        None,
        &title,
        Some(&message),
        Some(detail),
        actions,
    );
    let width = if update {
        PopoverWidth::S
    } else {
        PopoverWidth::M
    };
    Some(
        Popover::<S>::new(width, top)
            .right(right)
            .build(&format!("password-{key}"), || {
                with_close(
                    body,
                    panel_close_button(None, answer(PasswordAnswer::Dismiss)),
                )
            }),
    )
}

/// The well of a password prompt (`Prompts.tsx:174-189`): the account choice of an update with several accounts,
/// else the username, or the federation, and the masked password.
fn password_detail<S: 'static>(prompt: &PasswordPrompt, username: &str, update: bool) -> El {
    if update && prompt.usernames.len() > 1 {
        return well(
            true,
            0.0,
            prompt
                .usernames
                .iter()
                .map(|name| username_choice::<S>(name, name == username))
                .collect(),
        );
    }
    let shown = if !username.is_empty() {
        username.to_owned()
    } else if let Some(federation) = &prompt.federation {
        format!("Signed in with {}", host_or_origin(federation))
    } else {
        "No username".to_owned()
    };
    let mut lines = vec![
        Text::new(shown)
            .size(TypeSize::Small)
            .weight(WeightName::Medium)
            .lines(1)
            .build(),
    ];
    if prompt.password_length > 0 {
        lines.push(
            text("•".repeat(prompt.password_length.min(16)))
                .font(font(TypeSize::Small).tracking(tracking::WIDE))
                .color(use_theme().text_secondary),
        );
    }
    well(false, space::XS, lines)
}

/// `UsernameChoice` (`Prompts.tsx:313-316`): a row with a check when it is the chosen account.
fn username_choice<S: 'static>(name: &str, selected: bool) -> El {
    let slot = el().size(CHECK_GLYPH, CHECK_GLYPH).center();
    let leading = if selected {
        slot.child(symbol(
            "checkmark",
            10.0,
            WeightName::Semibold,
            use_theme().text_primary,
        ))
    } else {
        slot
    };
    let chosen = name.to_owned();
    MenuRow::new(if name.is_empty() { "No username" } else { name })
        .leading(leading)
        .on_press(move |_: &mut S| {
            let chosen = chosen.clone();
            fixture::with(|p| p.password_choice = Some(chosen))
        })
        .build()
}

/// One section of the autofill well (`Prompts.tsx:212-225`): an optional caption label over up to two-line values.
fn section(lines: &[String], label: Option<&str>) -> El {
    let mut body = col().gap(space::XS);
    if let Some(label) = label {
        body = body.child(
            Text::new(label)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        );
    }
    body.children(lines.iter().enumerate().map(|(i, line)| {
        let lead = i == 0 || label.is_some();
        let tone: Role = if lead {
            |r| r.text_primary
        } else {
            |r| r.text_secondary
        };
        Text::new(line.clone())
            .size(TypeSize::Small)
            .lines(2)
            .weight(if i == 0 && label.is_none() {
                WeightName::Medium
            } else {
                WeightName::Regular
            })
            .tone(tone)
            .build()
    }))
}

/// The sections of an autofill prompt (`Prompts.tsx:226-231`): the summary lines, or for an address update the new
/// and old values under their labels, or the new values alone.
fn autofill_sections(prompt: &AutofillPrompt) -> Vec<El> {
    let values = |to: bool| -> Vec<String> {
        prompt
            .changes
            .iter()
            .filter_map(|c| if to { c.to.clone() } else { c.from.clone() })
            .collect()
    };
    if prompt.kind != AutofillKind::UpdateAddress {
        return vec![section(&prompt.lines, None)];
    }
    match &prompt.new_label {
        Some(new) => vec![
            section(&values(true), Some(new)),
            section(&values(false), prompt.old_label.as_deref()),
        ],
        None => vec![section(&values(true), None)],
    }
}

/// `AutofillPrompt` (`Prompts.tsx:204-257`).
pub fn autofill<S: 'static>(p: &SitePrompts, right: f32, top: f32) -> Option<El> {
    let prompt = p.autofill.as_ref()?;
    let id = prompt.id;
    present("autofill", &id.to_string());
    let answer = |a: AutofillAnswer| {
        guarded::<S>("autofill", move || {
            fixture::with(|p| p.answer_autofill(a, id))
        })
    };
    let mut detail =
        col()
            .w_full()
            .gap(space::ML)
            .child(well(false, space::M, autofill_sections(prompt)));
    if let Some(footer) = &prompt.footer {
        detail = detail.child(
            Text::new(footer.clone())
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .build(),
        );
    }
    let icon = if prompt.kind == AutofillKind::SaveCard {
        "creditcard.fill"
    } else {
        "mappin.and.ellipse"
    };
    let body = prompt_body(
        &[icon],
        None,
        &prompt.title,
        Some(prompt.message.as_str()).filter(|m| !m.is_empty()),
        Some(detail),
        vec![
            pill(&prompt.decline, false, answer(AutofillAnswer::Decline)),
            pill(&prompt.accept, true, answer(AutofillAnswer::Accept)),
        ],
    );
    Some(Popover::<S>::new(PopoverWidth::M, top).right(right).build(
        &format!("autofill-{id}"),
        || {
            with_close(
                body,
                panel_close_button(None, answer(AutofillAnswer::Dismiss)),
            )
        },
    ))
}

/// `VerificationCodePrompt` (`Prompts.tsx:259-276`).
pub fn verification_code<S: 'static>(p: &SitePrompts, right: f32, top: f32) -> Option<El> {
    let offer = p.verification.as_ref()?;
    present("verification", &offer.token);
    let (title, message) = verification_code_copy(&offer.app, &offer.host);
    let close = || {
        guarded::<S>("verification", || {
            fixture::with(|p| p.answer_verification(false))
        })
    };
    let body = prompt_body(
        &["key.fill"],
        None,
        &title,
        Some(&message),
        None,
        vec![
            pill("Not Now", false, close()),
            pill(
                "Set Up",
                true,
                guarded::<S>("verification", || {
                    fixture::with(|p| p.answer_verification(true))
                }),
            ),
        ],
    );
    Some(
        Popover::<S>::new(PopoverWidth::S, top)
            .right(right)
            .build(&format!("verification-{}", offer.token), || {
                with_close(body, panel_close_button(None, close()))
            }),
    )
}

/// `ExternalAppPrompt` (`Prompts.tsx:283-311`).
pub fn external_app<S: 'static>(p: &SitePrompts, left: f32, top: f32) -> Option<El> {
    let request = p.external_app.as_ref()?;
    let id = request.id;
    present("external-app", &id.to_string());
    let always = p.external_always;
    let answer = move |open: bool| {
        guarded::<S>("external-app", move || {
            fixture::with(|p| p.answer_external_app(open, open && always))
        })
    };
    let image = request.icon.map(|fill| {
        el().size(PROMPT_IMAGE, PROMPT_IMAGE)
            .radius(radius(RadiusName::Tile))
            .fill(fill)
    });
    let icons: &[&str] = if request.icon.is_some() {
        &[]
    } else {
        &["app"]
    };
    let detail = request.remember.as_deref().map(|label| {
        check_row::<S>(always, label, |on| {
            if admit("external-app") {
                fixture::with(|p| p.external_always = on);
            }
        })
    });
    let body = prompt_body(
        icons,
        image,
        &request.title,
        Some(&request.message),
        detail,
        vec![
            pill("Cancel", false, answer(false)),
            pill("Open", true, answer(true)),
        ],
    );
    Some(
        Popover::<S>::new(EXTERNAL_APP_WIDTH, top)
            .left(left)
            .build(&format!("external-app-{id}"), || {
                with_close(body, panel_close_button(None, answer(false)))
            }),
    )
}
