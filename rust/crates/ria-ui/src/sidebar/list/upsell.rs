// Ported from ardia apps/browser/src/components/sidebar/CleanUpUpsell.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The clean-up card at the end of the list (`CleanUpUpsell.tsx`): when ten or more tabs went unused for a day,
//! it offers to close them now or every day.
//!
//! Changes from Ardia:
//! - The count, the session decline and the settings are in the list placeholder ([`super::model`]). The card
//!   reads the count on each view; the poll of the page runs a view every 60 seconds ([`super::pages::poll`]).
//! - The unused tabs of the placeholder are its sleeping rows. The undo offer of a clean-up is a line in place of
//!   the card, as Ria has no undo toast yet; "Undo" puts the closed rows back.
//! - Telemetry (`noteCleanUp`) is not ported.

use std::cell::RefCell;

use rune::{El, col, el, row, text};

use super::model::{self, ListFixture};
use crate::host::Host;
use crate::sidebar::kit::tokens::SidebarTokens;
use crate::sidebar::rows::{SLEEPING, store};
use crate::ui::controls::{Close, CloseLook, Lit, Pill, PillSize, TextButton, TextLook};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, WeightName, font, weight};
use crate::ui::theme::tokens::{hairline, space};
use crate::ui::theme::{RadiusName, Theme, radius};
use ria_state::browser::plural;

/// The fewest unused tabs that show the card (`UPSELL_MIN`).
pub const UPSELL_MIN: usize = 10;

/// The card shows: the offer is on, no daily clean-up is set, it was not declined, and enough tabs are unused
/// (`CleanUpUpsell.tsx:32-43`).
pub fn showing(f: &ListFixture) -> bool {
    let s = f.settings;
    !f.declined
        && !s.daily_clean_up
        && s.suggest_clean_up
        && model::clean_up_candidate_count() >= UPSELL_MIN
}

thread_local! {
    static LITS: RefCell<(Lit, Lit)> = RefCell::new((Lit::new(false), Lit::new(false)));
}

/// `CleanUpUpsell`: the card, the undo offer of the last clean-up, or nothing.
pub fn clean_up_upsell<S: Host>(
    theme: &Theme,
    tokens: &SidebarTokens,
    f: &ListFixture,
) -> Option<El> {
    if let Some((count, _)) = &f.undo {
        return Some(undo_line::<S>(theme, *count));
    }
    showing(f).then(|| card::<S>(theme, tokens, model::clean_up_candidate_count()))
}

/// `cleanUpWithUndo` (`state/sidebar/clearTabs.ts:16-31`): the unused tabs close, and the undo offer keeps them.
pub fn clean_up<S: Host>(s: &mut S) {
    let rows = store(s);
    let closed: Vec<_> = rows
        .tabs
        .iter()
        .filter(|r| r.flags & SLEEPING != 0)
        .cloned()
        .collect();
    for row in &closed {
        rows.close(&row.id);
    }
    model::update(|f| {
        f.undo = Some((f.unused, closed));
        f.unused = 0;
    });
}

/// The undo of the last clean-up: the closed rows come back.
fn undo<S: Host>(s: &mut S) {
    let Some((count, rows)) = model::update(|f| f.undo.take()) else {
        return;
    };
    store(s).tabs.extend(rows);
    model::update(|f| f.unused = count);
}

/// `SuggestionCard` (`CleanUpUpsell.tsx:80-109`).
fn card<S: Host>(theme: &Theme, tokens: &SidebarTokens, count: usize) -> El {
    let mut title = font(TypeSize::Small);
    title.weight = weight(WeightName::Semibold);
    let header = row()
        .items_center()
        .gap(space::S)
        .child(el().size(16.0, 16.0).center().child(symbol(
            "wand.and.stars",
            12.0,
            WeightName::Regular,
            theme.icon,
        )))
        .child(
            text(format!("{count} unused tabs"))
                .font(title)
                .color(theme.text_primary)
                .grow(1.0),
        )
        .child(
            Close::new(CloseLook::Panel)
                .tooltip("Not Now")
                .build(theme, |_: &mut S| model::update(|f| f.declined = true))
                .my(-space::XS)
                .mr(-space::XS),
        );
    let body = text("Auto Clean Up clears any tab unused for a day.")
        .font(font(TypeSize::Small))
        .color(theme.text_secondary)
        .wrap();
    let actions = col()
        .gap(space::S)
        .child(
            Pill::chip("Clean Up Now")
                .primary(true)
                .size(PillSize::M)
                .build(theme, |s: &mut S| {
                    clean_up(s);
                    model::update(|f| f.declined = true);
                }),
        )
        .child(
            Pill::chip("Auto Clean Up")
                .size(PillSize::M)
                .build(theme, |s: &mut S| {
                    model::update(|f| f.settings.daily_clean_up = true);
                    clean_up(s);
                }),
        );
    let lit = LITS.with_borrow(|l| l.0.clone());
    let never = TextButton::new("Don’t show again")
        .look(TextLook::Panel)
        .tone(theme.text_tertiary)
        .hover_tone(theme.text_secondary)
        .build(theme, &lit, |_: &mut S| {
            model::update(|f| f.settings.suggest_clean_up = false)
        })
        .self_center()
        .mt(-space::XXS);
    col()
        .key("clean-up-card")
        .w_full()
        .min_w(0.0)
        .mt(space::ML)
        .radius(radius(RadiusName::Panel))
        .padding(space::ML)
        .fill(tokens.group_fill)
        .border(hairline::PANEL, tokens.group_stroke)
        .gap(space::S)
        .child(header)
        .child(body)
        .child(actions)
        .child(never)
}

/// The undo offer of a clean-up (`showUndoToast`, `clearTabs.ts:20`).
fn undo_line<S: Host>(theme: &Theme, count: usize) -> El {
    let lit = LITS.with_borrow(|l| l.1.clone());
    row()
        .key("clean-up-undo")
        .mt(space::ML)
        .items_center()
        .gap(space::S)
        .child(symbol(
            "wand.and.stars",
            12.0,
            WeightName::Regular,
            theme.icon,
        ))
        .child(
            text(format!("Cleaned Up {}", plural(count, "Tab")))
                .font(font(TypeSize::Small))
                .color(theme.text_secondary)
                .grow(1.0),
        )
        .child(
            TextButton::new("Undo")
                .look(TextLook::Panel)
                .build(theme, &lit, undo::<S>),
        )
}
