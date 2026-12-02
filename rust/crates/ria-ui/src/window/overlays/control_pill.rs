// Ported from ardia apps/browser/src/components/window/ControlPill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The control pill (`ControlPill.tsx:15-58`; ANIMATIONS.md A-063): while a program controls the browser, a capsule
//! at the bottom of the page names it and offers "Stop". A compact setting keeps the icon and the button and moves
//! the line into the tooltip.
//!
//! Changes from Ardia:
//! - `controlLine` and `controlLineText` (`state/app/controlCaller.ts:32-37`) are here, and say "Ria".
//! - The line is three labels in a row (lead, semibold name, rest) in place of nested `Text`; the rest takes the
//!   ellipsis, where Ardia's one paragraph truncates at its end too.
//! - The presence is a Rune `Transition` (opacity, 8 pt rise, scale from 0.96) on springs of `duration.base`; a
//!   leaving pill is out of the tree, so it takes no pointer events, as Ardia's `pointerEvents` does.
//! - The app icon comes from the store (`app_icon`) in place of the `fileIcon` cache of the view.

use rune::{El, Pixels, Spring, SpringPair, SurfaceFit, Transition, col, el, row};

use crate::ui::controls::Pill;
use crate::ui::motion::motion::duration;
use crate::ui::primitives::{Text, dot, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::roles::ColorRoles;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

use super::hud::{Shape, hud};
use super::state::{ControlCaller, with_store, with_store_mut};

const PILL_HEIGHT: f32 = 32.0;
const PILL_BOTTOM: f32 = 12.0;
const TERMINAL_DOT: f32 = 20.0;
const TERMINAL_GLYPH: f32 = 14.0;
/// `CONTROL_PILL_MOTION` rise and scale (`ControlPill.tsx:34`).
const RISE: f32 = 8.0;
const HIDDEN_SCALE: f32 = 0.96;

/// `ControlLine` (`controlCaller.ts:32-35`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlLine {
    pub lead: String,
    pub name: String,
    pub rest: String,
}

/// `controlLine(caller)`.
pub fn control_line(caller: Option<&ControlCaller>) -> ControlLine {
    let rest = " is controlling Ria".to_string();
    match caller {
        None => ControlLine {
            lead: "A program".into(),
            name: String::new(),
            rest,
        },
        Some(caller) => ControlLine {
            lead: String::new(),
            name: caller.name.clone(),
            rest,
        },
    }
}

/// `controlLineText`.
pub fn control_line_text(line: &ControlLine) -> String {
    format!("{}{}{}", line.lead, line.name, line.rest)
}

/// `CONTROL_PILL_MOTION` (`window/tokens.ts:57-60`).
fn presence() -> Transition {
    let base = Spring::new(duration::BASE / 1000.0, 0.0);
    Transition::opacity()
        .combined(Transition::offset(0.0, RISE))
        .combined(Transition::scale(HIDDEN_SCALE))
        .springs(SpringPair::new(base, base))
}

/// The layer of the pill over the whole page; it holds the pill while a program controls the browser.
pub fn control_pill<S: 'static>() -> El {
    let layer = col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .justify_end()
        .items_center()
        .px(space::L)
        .pb(PILL_BOTTOM);
    let Some((caller, compact, icon)) = with_store(|store| {
        store.control_caller().map(|caller| {
            let icon = caller
                .as_ref()
                .and_then(|c| c.app.as_deref())
                .and_then(|app| store.app_icon(app));
            (caller, store.compact_cli_pill(), icon)
        })
    }) else {
        return layer;
    };
    let theme = use_theme();
    let line = control_line(caller.as_ref());
    let said = control_line_text(&line);
    let mut line_row = row()
        .h(PILL_HEIGHT)
        .items_center()
        .gap(if compact { space::S } else { space::M })
        .pl(space::S)
        .pr(space::XS)
        .child(badge(icon, &theme.roles));
    line_row = if compact {
        line_row.help(said.clone())
    } else {
        line_row.child(words(&line))
    };
    let stop = Pill::chip("Stop").build(&theme, |_: &mut S| {
        with_store_mut(|store| store.stop_control())
    });
    let pill = hud(Shape::Capsule, PILL_HEIGHT, [line_row.child(stop)])
        .key("control-pill")
        .role("alert")
        .label(said)
        .transition(presence());
    layer.child(pill)
}

/// The app icon of the caller, or the terminal glyph on a primary dot.
fn badge(icon: Option<Pixels>, roles: &ColorRoles) -> El {
    match icon {
        Some(pixels) => el()
            .size(TERMINAL_DOT, TERMINAL_DOT)
            .pixels_fit(&pixels, SurfaceFit::Fit),
        None => dot(
            TERMINAL_DOT,
            roles.text_primary,
            None,
            Some(
                el().size(TERMINAL_GLYPH, TERMINAL_GLYPH)
                    .center()
                    .child(symbol(
                        "terminal.fill",
                        9.0,
                        WeightName::Bold,
                        roles.on_primary,
                    )),
            ),
        ),
    }
}

/// The control line in words, the caller name in semibold.
fn words(line: &ControlLine) -> El {
    let label = |text: &str, weight: WeightName| {
        Text::new(text)
            .size(TypeSize::Small)
            .weight(weight)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build()
    };
    let mut words = row().items_center().shrink();
    if !line.lead.is_empty() {
        words = words.child(label(&line.lead, WeightName::Regular));
    }
    if !line.name.is_empty() {
        words = words.child(label(&line.name, WeightName::Semibold));
    }
    words.child(label(&line.rest, WeightName::Regular).shrink())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_caller_or_a_program() {
        let unknown = control_line(None);
        assert_eq!(control_line_text(&unknown), "A program is controlling Ria");
        let known = control_line(Some(&ControlCaller {
            app: None,
            name: "Terminal".into(),
        }));
        assert_eq!(known.name, "Terminal");
        assert_eq!(control_line_text(&known), "Terminal is controlling Ria");
    }
}
