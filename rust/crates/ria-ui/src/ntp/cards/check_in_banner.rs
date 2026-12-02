// Ported from ardia apps/browser/src/components/ntp/CheckInBanner.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CheckInBanner`: the default-browser check-in card at the top left of the New Tab page. A press leaves
//! feedback and dismisses the card; its close button only dismisses it.
//!
//! Changes from Ardia:
//! - `leaveFeedback` also opens Report a Problem (`reportProblem(windowId, "check_in")`): the handler opens
//!   `Route::ReportSheet`, and [`super::CardsHost::leave_feedback`] dismisses the card.

use rune::{Color, El, col, el, row};

use super::card::{self, Card, Edge};
use super::postage_stamp::app_icon;
use super::{Cards, act};
use crate::host::Host;
use crate::ntp::page::tokens::{color, ntp_colors};
use crate::route::Route;
use crate::ui::primitives::{IconTile, Text, TileSize};
use crate::ui::theme::{TypeSize, space, use_theme};

/// `CHECK_IN_COPY` (`state/onboarding/defaultBrowserCheckIn.ts:12`).
pub mod copy {
    pub const TITLE: &str = "How are you liking Ardia?";
    pub const ACTION: &str = "Leave us feedback";
}

/// `FRAME` (`CheckInBanner.tsx:10`).
pub const WIDTH: f32 = 282.0;
pub const HEIGHT: f32 = 69.0;
const ICON_SIZE: f32 = 36.0;
const KEY: &str = "ntp-check-in";

/// `CheckInBanner` (`CheckInBanner.tsx:13-22`): `None` in a private window and while the check-in is not due.
pub fn check_in_banner<S: Host>(
    cards: &dyn Cards,
    window: &str,
    incognito: bool,
    covers: bool,
) -> Option<El> {
    if incognito || !cards.check_in(window).visible {
        return None;
    }
    let body = body::<S>();
    let card = card::card::<S>(
        Card {
            key: KEY,
            appear_delay: 300.0,
            lift: true,
            on_close: || act(|h| h.dismiss_check_in()),
        },
        body,
    );
    Some(card::slot(
        KEY,
        WIDTH,
        Some(HEIGHT),
        Edge::Top,
        covers,
        card.w_full().h_full(),
    ))
}

/// `Card` (`CheckInBanner.tsx:24-55`).
fn body<S: Host>() -> El {
    let colors = ntp_colors(use_theme().roles.dark);
    let action = row()
        .items_center()
        .gap(space::XS)
        .child(
            Text::new(copy::ACTION)
                .size(TypeSize::Small)
                .color(color(colors.body))
                .build(),
        )
        .child(
            el().size(11.0, 11.0)
                .center()
                .child(card::arrow_up_right(9.0, color(colors.arrow))),
        );
    let text = col()
        .grow(1.0)
        .pl(space::XS)
        .gap(space::XXS)
        .child(card::title(copy::TITLE))
        .child(action);
    let content = row()
        .w_full()
        .h_full()
        .px(space::ML)
        .gap(space::ML)
        .items_center()
        .child(
            IconTile::new(TileSize::L)
                .fill(Color::TRANSPARENT)
                .child(app_icon(ICON_SIZE))
                .build(),
        )
        .child(text);
    el().w_full()
        .h_full()
        .role("button")
        .label(format!("{} {}", copy::TITLE, copy::ACTION))
        .focusable(true)
        .child(card::surface())
        .child(content)
        .on_press(|s: &mut S| {
            act(|h| h.leave_feedback());
            s.ui_mut().open(Route::ReportSheet);
        })
        .no_window_drag()
}
