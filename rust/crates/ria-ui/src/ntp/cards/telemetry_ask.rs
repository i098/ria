// Ported from ardia apps/browser/src/components/ntp/TelemetryAsk.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `TelemetryAsk`: the crash and usage sharing ask at the bottom left of the New Tab page.
//!
//! Changes from Ardia:
//! - `shownTabs` is the set of tabs that showed the ask in the fixture, so a tab counts once however often the
//!   page draws.
//! - The card height comes from `cx.layout` ([`KEY`]) in place of `onLayout`.
//! - "What's Sent" opens Settings › General through `settings::window::nav::open_settings` and records
//!   `open_settings general`.

use rune::{Cx, El, Link, LinkPaint, Span, col, el, rich, row};

use super::card::{self, Card, Edge};
use super::{Cards, act, with};
use crate::host::Host;
use crate::ntp::page::tokens::{color, ntp_colors};
use crate::settings::crash_details::placeholder::sharing_copy;
use crate::settings::index::SettingsPane;
use crate::settings::window::nav::open_settings;
use crate::ui::controls::Pill;
use crate::ui::primitives::{IconTile, TileSize};
use crate::ui::theme::{TypeSize, font, line_height, space, use_theme};

/// `SHARING_COPY.ask` (`state/telemetry/copy.ts:10-15`).
pub mod copy {
    pub const TITLE: &str = "Help fix Ardia?";
    pub const BODY: &str =
        "Share anonymous crash reports and usage stats. No sites, searches or typing. Ever.";
    pub const SHARE: &str = "Share";
    pub const NOT_NOW: &str = "Not now";
}

/// `FRAME` (`TelemetryAsk.tsx:16`).
pub const WIDTH: f32 = 300.0;
pub const ESTIMATED_HEIGHT: f32 = 118.0;
const CLEAR_OF_BAR: f32 = space::XXXL;
/// The layout key of the card.
pub const KEY: &str = "ntp-telemetry-ask";
/// `ask_place` (`TelemetryAsk.tsx:20`).
pub const ASK_PLACE: &str = "new_tab_corner";

/// `clearOfBar` (`TelemetryAsk.tsx:22-26`): the card of `height` at the bottom left clears the bar `[x, y, w, h]`.
pub fn clear_of_bar(size: [f32; 2], bar: [f32; 4], height: f32) -> bool {
    let top = size[1] - space::M - height;
    let right = space::M + WIDTH;
    bar[0] >= right + CLEAR_OF_BAR || bar[1] + bar[3] + CLEAR_OF_BAR <= top
}

/// `TelemetryAsk` (`TelemetryAsk.tsx:28-55`): `None` unless the ask is due for a user who finished onboarding
/// (`onboardingCompletedAt`), outside a private window and a running onboarding, with no check-in card and no
/// pending release notes, and with room beside the bar.
#[allow(clippy::too_many_arguments)]
pub fn telemetry_ask<S: Host>(
    cards: &dyn Cards,
    window: &str,
    tab: &str,
    incognito: bool,
    covers: bool,
    size: [f32; 2],
    bar: [f32; 4],
    cx: &mut Cx<S>,
) -> Option<El> {
    let ask = cards.telemetry(window);
    let asking = ask.due
        && ask.completed
        && !incognito
        && !ask.onboarding
        && !cards.check_in(window).visible
        && cards.release_notes(window).is_none();
    let height = cx.layout(KEY).map_or(ESTIMATED_HEIGHT, |r| r[3]);
    if !(asking && clear_of_bar(size, bar, height)) {
        return None;
    }
    with(|x| {
        if !x.ask_tabs.contains(tab) {
            x.ask_tabs.insert(tab.to_owned());
        }
    });
    let card = card::card::<S>(
        Card {
            key: KEY,
            appear_delay: 600.0,
            lift: false,
            on_close: || act(|h| h.dismiss_ask()),
        },
        body::<S>(),
    );
    Some(card::slot(KEY, WIDTH, None, Edge::Bottom, covers, card))
}

/// `Card` (`TelemetryAsk.tsx:57-96`).
fn body<S: Host>() -> El {
    let theme = use_theme();
    let colors = ntp_colors(theme.roles.dark);
    let content = format!("{} {}", copy::BODY, sharing_copy::WHATS_SENT);
    let link = copy::BODY.len() + 1..content.len();
    let body_color = color(colors.body);
    let text = rich(
        content,
        vec![
            Span {
                start: link.start as u32,
                end: link.end as u32,
                ..Span::default()
            }
            .underline(body_color),
        ],
    )
    .font(rune::TextStyle {
        line_height: line_height(TypeSize::Caption),
        ..font(TypeSize::Caption)
    })
    .color(body_color)
    .wrap()
    .link(
        Link::new(link, "whats-sent")
            .role("link")
            .hover(LinkPaint::new()),
    )
    .on_link(|s: &mut S, _, _| {
        act(|h| h.open_settings("general"));
        let _ = open_settings(s.ui_mut(), Some(SettingsPane::General), None, None);
    });
    let head = row()
        .gap(space::ML)
        .child(
            IconTile::new(TileSize::M)
                .child(card::stethoscope(13.0, color(colors.badge_glyph)))
                .fill(color(colors.badge))
                .build(),
        )
        .child(
            col()
                .grow(1.0)
                .gap(space::XXS)
                .child(card::title(copy::TITLE))
                .child(text),
        );
    // `AskButton` (`TelemetryAsk.tsx:98-104`): each button fills half the row, its title centred.
    let button = |title: &'static str, on_press: fn()| {
        Pill::prompt(title)
            .build::<S>(&theme, move |_| on_press())
            .grow(1.0)
            .center()
    };
    let buttons = row()
        .w_full()
        .gap(space::M)
        .child(button(copy::NOT_NOW, || act(|h| h.not_now())))
        .child(button(copy::SHARE, || {
            let tabs = with(|x| x.ask_tabs.len()) as u32;
            act(|h| h.share(ASK_PLACE, tabs));
        }));
    el().child(card::surface()).child(
        col()
            .padding(space::L)
            .gap(space::L)
            .child(head)
            .child(buttons),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ask_needs_room_beside_or_above_the_bar() {
        let size = [1200.0, 800.0];
        // A bar in the middle of the page leaves the bottom left corner free.
        assert!(clear_of_bar(
            size,
            [300.0, 300.0, 600.0, 112.0],
            ESTIMATED_HEIGHT
        ));
        // A bar that reaches down into the corner and starts at its left does not.
        assert!(!clear_of_bar(
            size,
            [100.0, 600.0, 600.0, 112.0],
            ESTIMATED_HEIGHT
        ));
    }
}
