// Ported from ardia apps/browser/src/components/live/NextMeetingBadge.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The time to the next meeting, under the icon of a pinned calendar (`components/live/NextMeetingBadge.tsx`).
//!
//! Changes from Ardia:
//! - Ardia keeps the last label in state until the hide spring ends (A-162). Rune plays the exit transition of an
//!   element that leaves the tree with its last content, so a view that returns `None` keeps the label until the
//!   hide ends.
//! - The tab is given as its pinned URL (`t.pin ? t.pinnedUrl ?? t.url : null`), not read from the tab store.

use rune::{El, SpringPair, Transition, el};

use super::fixture::{badge_text, is_calendar_url, live_fixture, now_every};
use super::tokens::{live_colors, live_motion};
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::ui::primitives::{Badge, BadgeSize, BadgeTone};
use crate::ui::theme::use_theme;

/// The badge hangs this far below the bottom of the icon (`bottom: -5`).
const DROP: f32 = 5.0;
/// The scale of a hidden badge (`outputRange: [0.5, 1]`).
const HIDDEN_SCALE: f32 = 0.5;

/// The text of the badge of a tab with pinned URL `pinned_url`, or `None` (`NextMeetingBadge.tsx:12-19`).
pub fn next_meeting_text(pinned_url: Option<&str>) -> Option<String> {
    let fixture = live_fixture();
    let calendar = pinned_url.is_some_and(is_calendar_url);
    if !calendar || !fixture.settings.show_time_to_next {
        return None;
    }
    // `useNow(15_000, calendar && on)`.
    badge_text(
        &fixture.calendar.events,
        now_every(15_000.0),
        fixture.settings.countdown_lead.0,
        &fixture.dismissed_now,
    )
}

/// `NextMeetingBadge` (`NextMeetingBadge.tsx:11-51`): a layer over the icon that holds the badge centred under it.
/// It takes no pointer input.
pub fn next_meeting_badge(pinned_url: Option<&str>) -> Option<El> {
    let label = next_meeting_text(pinned_url)?;
    let theme = use_theme();
    let colors = live_colors();
    let badge = Badge::new(&label)
        .size(BadgeSize::S)
        .ring(colors.badge_ring);
    let badge = if label == "Now" {
        badge.tone(BadgeTone::Now)
    } else {
        badge
            .fill(sidebar_tokens(theme.dark, theme.high_contrast_text).badge)
            .color(theme.on_primary)
    };
    Some(
        el().key("next-meeting-badge")
            .pin(Some(0.0), None, Some(0.0), Some(-DROP))
            .justify_center()
            .inert()
            .transition(Transition::scale(HIDDEN_SCALE).allow_small_scale().springs(
                SpringPair::new(
                    live_motion::BADGE_SPRING.rune(),
                    live_motion::BADGE_HIDE_SPRING.rune(),
                ),
            ))
            .child(badge.build()),
    )
}
