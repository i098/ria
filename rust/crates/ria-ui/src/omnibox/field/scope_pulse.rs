// Ported from ardia apps/browser/src/components/omnibox/ScopePulse.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The scope pulse: a glow in the colour of the scope behind the bar. A new scope glows in to full and settles to a
//! rest; a cleared scope fades out (rust/ANIMATIONS.md A-092, A-093).
//!
//! Changes from Ardia:
//! - The glow is a value of time, not an `Animated.Value`: [`ScopePulseClock`] gives it for the time since the
//!   change, and the bar keeps a [`ScopePulse`] and draws it each frame while it moves ([`ScopePulse::moving`]).
//!   The overlay display link replaces the clock later.
//! - Ardia waits up to `SCOPE_PULSE.waitForColor` (150 ms) while the favicon accent loads. [`ScopeInk`] answers at
//!   once, so the glow starts at the change; `ria_state::favicons` brings the pending accent and the wait.
//! - A scope change compares the scopes by value; Ardia compares the objects.

use ria_core::search::site_search::SearchScope;
use rune::{Color, El, el};

use super::chrome::BarVariant;
use super::pulse_ink::{InkTheme, ScopeInk, pulse_ink};
use super::tokens::{PULSE_RISE_CURVE, PULSE_SETTLE_CURVE, pulse, pulse_radius};
use crate::ui::motion::{curve, duration, motion_allowed};
use crate::ui::theme::tokens::with_alpha;
use crate::ui::theme::{Theme, use_theme};

/// The fixed sequence of the glow: rise to 1, settle to `rest`; or fade from `rest` to 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScopePulseClock {
    pub rest: f32,
    pub rise_ms: f32,
    pub settle_ms: f32,
}

impl Default for ScopePulseClock {
    fn default() -> Self {
        ScopePulseClock {
            rest: pulse::REST,
            rise_ms: pulse::RISE_MS,
            settle_ms: pulse::SETTLE_MS,
        }
    }
}

impl ScopePulseClock {
    /// The glow `elapsed_ms` after the change: in (`rising`) 0 → 1 on `curve.enter`, then 1 → `rest` on
    /// `curve.move`; out, `rest` → 0 in `duration.base` on `curve.exit`.
    pub fn glow(&self, elapsed_ms: u32, rising: bool) -> f32 {
        let t = elapsed_ms as f32;
        if !rising {
            let k = (t / duration::BASE).min(1.0);
            return self.rest * (1.0 - curve::EXIT.eval(k));
        }
        if t < self.rise_ms {
            return PULSE_RISE_CURVE.eval(t / self.rise_ms);
        }
        let k = ((t - self.rise_ms) / self.settle_ms).min(1.0);
        1.0 + (self.rest - 1.0) * PULSE_SETTLE_CURVE.eval(k)
    }

    /// How long the sequence runs.
    pub fn span_ms(&self, rising: bool) -> f32 {
        if rising {
            self.rise_ms + self.settle_ms
        } else {
            duration::BASE
        }
    }
}

/// The pulse of one bar: the last ink, the scope it shows and when that scope changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScopePulse {
    clock: ScopePulseClock,
    ink: Option<Color>,
    seen: Option<SearchScope>,
    since_ms: f64,
    /// The glow when the scope cleared, so the fade starts where the glow was.
    from: f32,
}

impl ScopePulse {
    /// The pulse of a bar that mounts with `scope`: it rests at once, as `new Animated.Value(scope ? rest : 0)`.
    pub fn mounted<I: ScopeInk>(scope: Option<&SearchScope>, theme: &Theme) -> ScopePulse {
        ScopePulse {
            ink: scope.map(|s| scope_ink::<I>(s, theme)),
            seen: scope.cloned(),
            since_ms: f64::MIN,
            ..ScopePulse::default()
        }
    }

    /// Show `scope` at `now_ms` (`ScopePulse.tsx:20-46`). A changed scope starts the glow in, or out when it
    /// cleared; the ink follows the scope and stays after it clears, for the fade.
    pub fn update<I: ScopeInk>(&mut self, scope: Option<&SearchScope>, theme: &Theme, now_ms: f64) {
        if let Some(scope) = scope {
            self.ink = Some(scope_ink::<I>(scope, theme));
        }
        if self.seen.as_ref() == scope {
            return;
        }
        self.from = self.glow(now_ms);
        self.seen = scope.cloned();
        self.since_ms = now_ms;
    }

    /// The glow at `now_ms`. Under Reduce Motion it is the rest or 0 at once (`ScopePulse.tsx:28`, `:47`).
    pub fn glow(&self, now_ms: f64) -> f32 {
        let rising = self.seen.is_some();
        if !motion_allowed() {
            return if rising { self.clock.rest } else { 0.0 };
        }
        let elapsed = (now_ms - self.since_ms).max(0.0) as u32;
        let glow = self.clock.glow(elapsed, rising);
        if rising {
            glow
        } else {
            glow * self.from / self.clock.rest
        }
    }

    /// Whether the glow still moves at `now_ms`, so the bar draws another frame.
    pub fn moving(&self, now_ms: f64) -> bool {
        motion_allowed() && now_ms - self.since_ms < self.clock.span_ms(self.seen.is_some()) as f64
    }

    /// The pulse layer at `now_ms` (`ScopePulse.tsx:57-73`). No ink yet draws nothing.
    pub fn view(&self, shape: BarVariant, now_ms: f64) -> El {
        match self.ink {
            Some(ink) => pulse_layer(ink, shape, self.glow(now_ms)),
            None => el(),
        }
    }
}

/// The ink of `scope` (`ScopePulse.tsx:12-21`): its brand colour, else its favicon accent, through `pulseInk`.
pub fn scope_ink<I: ScopeInk>(scope: &SearchScope, theme: &Theme) -> Color {
    let host = scope.host.as_str();
    let color = (!host.is_empty())
        .then(|| I::brand_color(host).or_else(|| I::accent(host)))
        .flatten();
    pulse_ink(
        color,
        InkTheme {
            dark: theme.roles.dark,
            neutral: theme.roles.text_primary,
            fallback: theme.power_up_color.unwrap_or(theme.roles.accent),
        },
    )
}

/// The glow layer: an absolute fill behind the bar with a 1 pt ring, at `glow` opacity. It takes no clicks.
pub fn pulse_layer(ink: Color, shape: BarVariant, glow: f32) -> El {
    let theme = use_theme();
    let pick = |(dark, light): (f32, f32)| if theme.roles.dark { dark } else { light };
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(pulse_radius(shape))
        .fill(with_alpha(ink, pick(pulse::FILL)))
        .border(pulse::RING_WIDTH, with_alpha(ink, pick(pulse::RING)))
        .opacity(glow)
        .inert()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_rises_to_full_then_settles_to_rest() {
        let clock = ScopePulseClock::default();
        assert_eq!(clock.glow(0, true), 0.0);
        assert!((clock.glow(100, true) - 1.0).abs() < 1e-6);
        assert!(clock.glow(300, true) < 1.0 && clock.glow(300, true) > clock.rest);
        assert!((clock.glow(500, true) - clock.rest).abs() < 1e-6);
        assert!((clock.glow(9000, true) - clock.rest).abs() < 1e-6);
    }

    #[test]
    fn the_glow_fades_from_rest_to_zero_in_150_ms() {
        let clock = ScopePulseClock::default();
        assert!((clock.glow(0, false) - clock.rest).abs() < 1e-6);
        assert_eq!(clock.glow(150, false), 0.0);
    }
}
