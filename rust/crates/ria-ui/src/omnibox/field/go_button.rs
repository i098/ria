// Ported from ardia apps/browser/src/components/omnibox/GoButton.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The go button at the end of the bottom row: the destination label and the return glyph.
//!
//! Changes from Ardia:
//! - Ardia keeps the hover and the press in component state. Rune tracks them on the element: the hover opacity
//!   is a `group_opacity` of a hover group, and the glass states are two glass layers, the hover one shown by the
//!   group. The press of a glass button adds the pressed fill overlay over the hover glass, where Ardia shows the
//!   "active" glass under it.
//! - shortcut: the press keeps the hover opacity 0.9, not 0.78, because Rune has no press opacity track; upgrade
//!   when Rune gives the press an opacity, as it gives the hover `group_opacity`.
//! - The "return" glyph is drawn here ([`RETURN`]), because the kit glyph set has no "return".

use ria_core::omnibox::suggestion::Suggestion;
use rune::{Color, El, Icon, el, icon, row, text};

use super::tokens::{BarType, bar_type, go_button};
use crate::ui::floating::glass::{GlassFill, GlassState, GlassSurface, use_glass};
use crate::ui::theme::look::{WeightName, weight};
use crate::ui::theme::tokens::with_alpha;
use crate::ui::theme::{Theme, use_theme};

/// SF Symbol `return`: a hooked arrow that points left.
pub static RETURN: Icon = Icon {
    name: "ria-omnibox-return",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M13 3.5V8.5H3.5M6.5 5.5L3.5 8.5L6.5 11.5"/></g>"#,
};

/// Whether the go button acts: the bar has typed text, or a preview shows (`Omnibox.tsx` `enabled`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoState {
    pub enabled: bool,
}

impl GoState {
    /// The panel bar always acts; the hero bar acts with typed text or a preview.
    pub fn new(hero: bool, typed: &str, previewing: bool) -> GoState {
        GoState {
            enabled: !hero || !typed.trim().is_empty() || previewing,
        }
    }
}

/// `destinationLabel` (`GoButton.tsx:8-12`): the engine of a search row, "Copy" for a calculation, else "Go".
pub fn destination_label(row: Option<&Suggestion>) -> &str {
    match row {
        Some(Suggestion::Search { engine, .. }) => engine,
        Some(Suggestion::Calc { .. }) => "Copy",
        _ => "Go",
    }
}

/// The glass behind a control: `rest` glass, with `hover` glass over it while the hover group is hovered.
pub(super) fn glass_layers(
    theme: &Theme,
    radius: f32,
    rest: GlassState,
    hover: GlassState,
) -> [El; 2] {
    [
        GlassFill::new(radius).state(rest).build(theme),
        GlassFill::new(radius)
            .state(hover)
            .build(theme)
            .group_opacity(0.0, 1.0),
    ]
}

/// `GoButton` (`GoButton.tsx:14-54`).
pub fn go_button<S: 'static>(
    label: &str,
    state: GoState,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let theme = use_theme();
    let (tone, glyph) = tone(&theme, state.enabled);
    let plate = plate(&theme, &state, label, tone, glyph);
    let button = el()
        .ml(go_button::BEFORE)
        .hover_group()
        .role("button")
        .label(label.to_owned())
        .child(plate);
    if state.enabled {
        button.on_press(on_press)
    } else {
        button.disabled(true)
    }
}

/// The colours of the label and the return glyph (`GoButton.tsx:18`): the tertiary tone when idle, the primary
/// tone on glass, and the on-primary tone on the solid fill.
fn tone(theme: &Theme, enabled: bool) -> (Color, Color) {
    let roles = &theme.roles;
    let colour = if !enabled {
        roles.text_tertiary
    } else if use_glass(GlassSurface::Controls) {
        roles.text_primary
    } else {
        roles.on_primary
    };
    let glyph = if enabled {
        with_alpha(colour, colour.a * go_button::GLYPH_ALPHA)
    } else {
        colour
    };
    (colour, glyph)
}

/// The pill of the button: the glass layers when the controls draw glass, the solid fill otherwise.
fn plate(theme: &Theme, state: &GoState, label: &str, tone: Color, glyph: Color) -> El {
    let roles = &theme.roles;
    let enabled = state.enabled;
    let mut label_style = bar_type(BarType::GoLabel);
    label_style.weight = weight(WeightName::Semibold);
    let mut plate = row()
        .min_w(go_button::MIN_WIDTH)
        .h(go_button::HEIGHT)
        .px(go_button::PAD_X)
        .radius(go_button::RADIUS)
        .center()
        .gap(go_button::GAP);
    if use_glass(GlassSurface::Controls) {
        let (rest, hover) = if enabled {
            (GlassState::Lit, GlassState::Pressed)
        } else {
            (GlassState::Rest, GlassState::Rest)
        };
        for layer in glass_layers(theme, go_button::RADIUS, rest, hover) {
            plate = plate.child(layer);
        }
        if enabled {
            plate = plate.press(roles.toolbar_pressed);
        }
    } else if enabled {
        plate = plate
            .fill(roles.go_button)
            .group_opacity(1.0, go_button::HOVER_OPACITY);
    } else {
        plate = plate.fill(roles.go_button_idle);
    }
    plate
        .child(
            text(label.to_owned())
                .font(label_style)
                .color(tone)
                .single_line(),
        )
        .child(
            el().size(go_button::GLYPH_BOX, go_button::GLYPH_BOX)
                .center()
                .child(icon(&RETURN, go_button::GLYPH).color(glyph)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_destination() {
        let search = Suggestion::Search {
            query: "rust".into(),
            url: String::new(),
            engine: "DuckDuckGo".into(),
            suggested: false,
            bang: false,
        };
        assert_eq!(destination_label(Some(&search)), "DuckDuckGo");
        assert_eq!(destination_label(None), "Go");
    }

    #[test]
    fn the_hero_bar_acts_only_with_text_or_a_preview() {
        assert!(GoState::new(false, "", false).enabled);
        assert!(!GoState::new(true, "  ", false).enabled);
        assert!(GoState::new(true, "a", false).enabled);
        assert!(GoState::new(true, "", true).enabled);
    }
}
