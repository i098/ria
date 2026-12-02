// Ported from ardia apps/browser/src/components/site/EnginePrompt.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `EngineOfferPrompt`: the offer to play a site's protected video in WebKit.
//!
//! Changes from Ardia: the offer and its remember check live in the fixture tab of [`super::fixture`]; the check
//! resets when the offer answers, which is the remount of `OfferPopover` under a new `offer.site` key.

use rune::El;

use super::fixture::{self, SitePrompts};
use super::parts::check_row;
use super::prompts::{prompt_body, with_close};
use crate::ui::controls::Pill;
use crate::ui::floating::{Popover, PopoverWidth, panel_close_button};
use crate::ui::theme::use_theme;

pub const ENGINE_OFFER_WIDTH: PopoverWidth = PopoverWidth::S;

/// `EngineOfferPrompt` and `OfferPopover` (`EnginePrompt.tsx:10-35`).
pub fn engine_offer<S: 'static>(p: &SitePrompts, left: f32, top: f32) -> Option<El> {
    let offer = p.engine_offer.as_ref()?;
    let remember = p.engine_remember;
    let theme = use_theme();
    let detail = offer.can_remember.then(|| {
        check_row::<S>(remember, "Don't ask again for this site", |on| {
            fixture::with(|p| p.engine_remember = on)
        })
    });
    let body = prompt_body(
        &["play.circle.fill", "safari"],
        None,
        &format!("Play {} in WebKit?", offer.host),
        Some("This site's protected video doesn't play in Chromium. It plays in WebKit."),
        detail,
        vec![
            Pill::prompt("Stay on Page").build(&theme, move |_: &mut S| {
                fixture::with(|p| p.stay_on_page(remember))
            }),
            Pill::prompt("Open in WebKit")
                .primary(true)
                .build(&theme, |_: &mut S| {
                    fixture::with(SitePrompts::accept_engine_offer)
                }),
        ],
    );
    Some(Popover::<S>::new(ENGINE_OFFER_WIDTH, top).left(left).build(
        &format!("engine-offer-{}", offer.site),
        || {
            with_close(
                body,
                panel_close_button(None, |_: &mut S| fixture::with(|p| p.stay_on_page(false))),
            )
        },
    ))
}
