// Ported from ardia apps/browser/src/components/settings/panes/WebKitLimitsSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The About Engines sheet: what WebKit pages cannot do.
//!
//! Changes from Ardia:
//! - `noteWebKitLimits` (telemetry) is not sent: Ria has no usage telemetry yet.
//! - `getPasskeyAccess` is [`placeholder_passkey_entitled`].

use std::rc::Rc;

use rune::{El, ScrollSpec, col, el, row};

use super::placeholder::placeholder_passkey_entitled;
use crate::host::Host;
use crate::settings::filter_lists::use_content_blocker;
use crate::settings::form::tokens::ABOUT_ENGINES_LABEL_WIDTH;
use crate::settings::window::SettingsUi;
use crate::settings::window::sheet::{close_settings_sheet, show_settings_sheet};
use crate::ui::controls::{Push, PushKind};
use crate::ui::floating::{SheetSize, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, WeightName, use_theme};

/// `ABOUT_ENGINES_TITLE` (WebKitLimitsSheet.tsx:10).
pub const ABOUT_ENGINES_TITLE: &str = "About Engines";

const AUTOMATIC: &str = "Automatic opens most sites in Chromium, where every extension and the full ad blocker run. Netflix and other sites whose video needs FairPlay (Apple's DRM) open in WebKit.";

/// `Limit` (WebKitLimitsSheet.tsx:15): a label and its detail.
type Limit = (&'static str, &'static str);

const PASSKEYS: Limit = ("Passkeys", "No passkeys or security keys");

/// `WEBKIT_LIMITS` (WebKitLimitsSheet.tsx:19-39): title, whether it shows only while blocking, and the limits.
const WEBKIT_LIMITS: [(&str, bool, &[Limit]); 3] = [
    (
        "WebKit Pages",
        false,
        &[
            ("Picture in Picture", "Videos only"),
            PASSKEYS,
            ("Client Hints", "Sites see Safari's browser details"),
            ("Web MIDI and Casting", "Not supported"),
            ("Offline Data", "Kept per engine, so some apps sign out"),
        ],
    ),
    (
        "WebKit Extensions",
        false,
        &[("Extensions", "Not supported")],
    ),
    (
        "WebKit Ad Blocking",
        true,
        &[("uBlock Filters", "No stand-ins, removeparam, headers")],
    ),
];

/// `showWebKitLimits` (WebKitLimitsSheet.tsx:41-44).
pub fn show_webkit_limits<S: Host>(ui: &mut SettingsUi) {
    show_settings_sheet(ui, Rc::new(webkit_limits_sheet::<S>));
}

/// `WebKitLimitsSheet` (WebKitLimitsSheet.tsx:46-74).
fn webkit_limits_sheet<S: Host>() -> El {
    let theme = use_theme();
    let (blocker, _) = use_content_blocker();
    let blocking_off = blocker.is_some_and(|b| !b.enabled);
    let passkeys_work = placeholder_passkey_entitled();
    let mut sections = col()
        .gap(space::XXL)
        .pb(space::XS)
        .child(Text::new(AUTOMATIC).build());
    for (title, only_while_blocking, limits) in WEBKIT_LIMITS {
        if only_while_blocking && blocking_off {
            continue;
        }
        let mut section = col().child(
            el().mb(space::S).child(
                Text::new(title)
                    .size(TypeSize::Small)
                    .weight(WeightName::Semibold)
                    .tone(|r| r.text_secondary)
                    .build(),
            ),
        );
        for &(label, detail) in limits {
            if passkeys_work && (label, detail) == PASSKEYS {
                continue;
            }
            section = section.child(
                row()
                    .py(space::XS)
                    .label(format!("{label}. {detail}."))
                    .child(
                        el().w(ABOUT_ENGINES_LABEL_WIDTH)
                            .child(Text::new(label).build()),
                    )
                    .child(
                        el().grow(1.0)
                            .min_w(0.0)
                            .child(Text::new(detail).tone(|r| r.text_secondary).build()),
                    ),
            );
        }
        sections = sections.child(section);
    }
    let body = col()
        .w_full()
        .child(dialog_title(ABOUT_ENGINES_TITLE, None, None))
        .child(
            col()
                .mt(space::L)
                .shrink()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(sections),
        )
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Done")
                    .kind(PushKind::Primary)
                    .build(&theme, |s: &mut S| {
                        close_settings_sheet(&mut s.ui_mut().settings)
                    }),
            ],
        ));
    el().key("general-webkit-limits").w_full().h_full().child(
        sheet::<S>(SheetSize::L, true, |s: &mut S, _| {
            close_settings_sheet(&mut s.ui_mut().settings)
        })
        .build("general-webkit-limits-sheet", || body),
    )
}
