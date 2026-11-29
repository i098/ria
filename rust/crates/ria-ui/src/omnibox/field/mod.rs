// Ported from ardia apps/browser/src/components/omnibox/ at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The pieces of the command bar: the panel and dropdown frames, the bar field, the scope chip and its pulse, the
//! go button, the add chip and their tokens. `omnibox::bar` composes them into the bar and owns the route.
//!
//! Changes from Ardia:
//! - The props that the bar reads from the stores are placeholder values that a store replaces: [`BarChrome`]
//!   (`ria_state::browser` for the window kind, `ria_state::omnibox` for the scope), [`pulse_ink::ScopeInk`]
//!   (`ria_state::favicons`), [`scope_pulse::ScopePulseClock`] (the overlay display link), [`go_button::GoState`]
//!   and [`add_chip::open_targets`] (`ria_state::tabs`), and [`bar_field::FieldText`] (`ria_state::omnibox`).
//! - [`view`] draws the sidebar bar, the panel bar, the hero bar and the panel bar with the glass controls, with
//!   the placeholder data, in the dark and the light theme, until the bar of `omnibox::bar` composes the pieces.

pub mod add_chip;
pub mod bar_field;
pub mod chrome;
pub mod claim_follows_focus;
pub mod frame;
pub mod go_button;
pub mod pulse_ink;
pub mod revert_repair;
pub mod reverted_text;
pub mod scope_chip;
pub mod scope_pulse;
pub mod tokens;

pub use chrome::{BarChrome, BarVariant};

use ria_core::search::site_search::{ScopeKind, SearchScope};
use rune::{Cx, El, col, el, text};

use crate::favicon::PlaceholderFavicons;
use crate::host::Host;
use crate::ui::floating::{GlassLook, glass_look, set_glass_look};
use crate::ui::theme::look::{TypeSize, font};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, with_theme_override};

/// A demo scope: a site search of YouTube.
pub fn demo_scope() -> SearchScope {
    SearchScope {
        kind: ScopeKind::Site,
        name: "YouTube".into(),
        host: "youtube.com".into(),
        url: "https://www.youtube.com/results?search_query=%s".into(),
        engine_id: None,
        provider_id: None,
    }
}

/// The demo of the pieces: the sidebar bar, the panel bar, the hero bar, and the panel bar with the glass controls,
/// each in the dark and the light theme. Nothing in it acts; `omnibox::bar` builds the bar that does.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let mut page = col()
        .key("omnibox-field")
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(space::XL);
    for dark in [true, false] {
        let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
        let label = if dark { "Dark" } else { "Light" };
        let favicons = PlaceholderFavicons::themed(dark);
        page = page.child(with_theme_override(theme.clone(), || {
            let mut block = col()
                .gap(space::M)
                .padding(space::L)
                .radius(space::L)
                .fill(theme.roles.panel)
                .child(
                    text(label)
                        .font(font(TypeSize::Small))
                        .color(theme.roles.text_secondary),
                );
            let samples: [(&str, f32, BarChrome, bool); 4] = [
                (
                    "Sidebar",
                    360.0,
                    BarChrome {
                        variant: BarVariant::Sidebar,
                        floating: true,
                        scope: Some(demo_scope()),
                        site_controls: true,
                        ..BarChrome::default()
                    },
                    false,
                ),
                (
                    "Panel",
                    640.0,
                    BarChrome {
                        floating: true,
                        scope: Some(demo_scope()),
                        ..BarChrome::default()
                    },
                    false,
                ),
                (
                    "Hero",
                    640.0,
                    BarChrome {
                        variant: BarVariant::Hero,
                        ..BarChrome::default()
                    },
                    false,
                ),
                (
                    "Panel, glass controls",
                    640.0,
                    BarChrome {
                        floating: true,
                        scope: Some(demo_scope()),
                        ..BarChrome::default()
                    },
                    true,
                ),
            ];
            for (name, width, chrome, glass) in samples {
                block = block.child(
                    text(name)
                        .font(font(TypeSize::Small))
                        .color(theme.roles.text_secondary),
                );
                let outer = glass_look();
                if glass {
                    set_glass_look(GlassLook {
                        controls: true,
                        panes: true,
                        tint: 0.0,
                    });
                }
                block = block.child(
                    el().w(width)
                        .child(frame::demo::<S>(&chrome, &*favicons, 0.0)),
                );
                if glass {
                    set_glass_look(outer);
                }
            }
            block
        }));
    }
    page
}
