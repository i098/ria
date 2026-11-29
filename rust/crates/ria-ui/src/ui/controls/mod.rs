// Ported from ardia apps/browser/src/components/ui/Button.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The kit controls: buttons, switches, radios, segments, fields, pickers and checks (issue #223).
//!
//! Ardia draws each control as a React component that owns its hover, press and animation state. Rune keeps hover
//! and press as element tracks that never re-run the view, so each control here is a stateless builder: a screen
//! builds it each frame from its state, and Rune fades the hover and press fills and springs the press scale.

pub mod button;
pub mod button_kinds;
pub mod field;
pub mod gallery;
pub mod pick;
pub mod radio;
pub mod segment;
pub mod switch;

pub use button::{
    Button, ButtonHit, ClickModifiers, ContextMenu, IconLook, IconMetrics, IconPalette, IconSize,
    Lit, TextButton, TextLook, TextPlate,
};
pub use button_kinds::{Close, CloseLook, Pill, PillSize, PillTone, Push, PushKind, Stepper};
pub use field::{ExtraKey, FieldKey, FieldKeys, SearchField, SearchLook, TextField};
pub use pick::{CheckLook, CheckSize, Checkbox, PickOption, PopUp};
pub use radio::{RadioLook, radio};
pub use segment::{SegmentOption, Segmented};
pub use switch::{Knob, Switch, SwitchKind, SwitchLook};

use std::cell::Cell;

use rune::{El, TextStyle};

use crate::ui::theme::look::{self, TypeSize, WeightName};

/// `typeScale[size]` with a `fontWeight` of its own: the scale's style at the look's weight (Ardia sets both).
pub(crate) fn font(size: TypeSize, weight: WeightName) -> TextStyle {
    TextStyle {
        weight: look::weight(weight),
        ..look::font(size)
    }
}

thread_local! {
    static INERT: Cell<bool> = const { Cell::new(false) };
}

/// Whether the controls are being built for a picture (the kit gallery), which carries no handlers: a handler is
/// typed to the state of its screen, and Rune panics when one fires on another state.
pub(crate) fn inert() -> bool {
    INERT.with(Cell::get)
}

/// The controls part of the kit gallery (`controls::gallery` of #217): every control in each state, inert.
pub fn gallery() -> El {
    INERT.with(|inert| inert.set(true));
    let view = gallery::Gallery::new().view();
    INERT.with(|inert| inert.set(false));
    view
}
