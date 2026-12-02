// Ported from ardia apps/browser/src/components/ui/Toast.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The toast (A-023): a short note docked over the bottom of the page, with an optional action.
//!
//! Changes from Ardia:
//! - Presence is Rune's: the owner builds the toast while it shows and stops building it to close it; Rune fades
//!   the removed toast out and gives it no input while it leaves. So `closing` and `onClosed` have no port.
//! - The fades are Rune transitions of a 150 ms spring in and a 250 ms spring out; the timing curves are dropped
//!   (see [`super::popover::timing_spring`]).
//! - The `hudWindow` material is Rune's popover material: Rune has only the glass and popover materials.

use rune::{El, SpringPair, SystemMaterial, Transition, col, el, row};

use super::panel::Panel;
use super::popover::timing_spring;
use crate::ui::controls::Pill;
use crate::ui::motion::duration;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, radius, shadow, space, toast_layout, use_theme,
};

const ICON: f32 = 20.0;
const ICON_SIZE: f32 = 15.0;

/// The fade of a toast: in over `duration.base`, out over `duration.slow` (`Toast.tsx:15`).
pub fn toast_transition() -> Transition {
    Transition::opacity().springs(SpringPair::new(
        timing_spring(duration::BASE),
        timing_spring(duration::SLOW),
    ))
}

/// `Toast` (`Toast.tsx:17-60`).
pub struct Toast {
    title: String,
    message: Option<String>,
    icon: Option<String>,
    action: Option<El>,
}

impl Toast {
    pub fn new(title: impl Into<String>) -> Toast {
        Toast {
            title: title.into(),
            message: None,
            icon: None,
            action: None,
        }
    }
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }
    /// A chip button titled `title` at the end of the toast; with it the toast takes input.
    pub fn action<S: 'static>(
        mut self,
        title: impl Into<String>,
        on_action: impl Fn(&mut S) + 'static,
    ) -> Self {
        self.action = Some(Pill::chip(title).build(&use_theme(), on_action));
        self
    }

    /// The toast docked over the bottom of the layer, keyed `key`. Without an action it takes no input.
    pub fn build(self, key: &str) -> El {
        let theme = use_theme();
        let has_action = self.action.is_some();
        let body = Panel::new(radius(RadiusName::Panel))
            .fill(theme.toast_fill)
            .border(Some(theme.popover_border))
            .shadow(shadow::CARD)
            .material(SystemMaterial::Popover)
            .build()
            .px(space::XL)
            .py(space::ML)
            .max_w(toast_layout::MAX_WIDTH)
            .child(
                row()
                    .items_center()
                    .gap(space::ML)
                    .children(self.icon.map(|icon| {
                        el().size(ICON, ICON).center().child(symbol(
                            &icon,
                            ICON_SIZE,
                            WeightName::Regular,
                            theme.icon,
                        ))
                    }))
                    .child(
                        col()
                            .shrink()
                            .min_w(0.0)
                            .child(Text::new(self.title).weight(WeightName::Semibold).build())
                            .children(self.message.map(|message| {
                                Text::new(message)
                                    .size(TypeSize::Small)
                                    .tone(|r| r.text_secondary)
                                    .build()
                            })),
                    )
                    .children(self.action),
            );
        let dock = row()
            .key(key)
            .pin(Some(0.0), None, Some(0.0), Some(toast_layout::BOTTOM))
            .justify_center()
            .child(body.transition(toast_transition()));
        if has_action { dock } else { dock.inert() }
    }
}
