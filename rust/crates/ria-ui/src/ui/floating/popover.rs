// Ported from ardia apps/browser/src/components/ui/Popover.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The popover: its metrics (`PANEL`), its pop motion, its placement and dismissal, its surface, its header row,
//! its value control and its close button.
//!
//! Changes from Ardia:
//! - Presence is Rune's: the owner builds the popover while it is open and stops building it to close it, and
//!   Rune plays the close motion on the removed element, which takes no input while it leaves. So `closing`,
//!   `onClosed`, `usePopoverPresence`, `usePanelsPresence` and `usePopoverMotion` have no port.
//! - A timing of `duration` milliseconds runs as a critically damped spring of that perceptual duration
//!   ([`timing_spring`]): Rune's enter and exit run on springs, so the curve of the timing is dropped.
//! - Dismissal is Rune's modal: a press outside the popover and Escape both dismiss, and focus stays inside the
//!   popover while it shows. `modal = false` has no port: Rune has an outside press only with a modal, so a
//!   popover with a dismissal is always modal; one without a dismissal is never modal.
//! - The `fitHeight` scroll keeps Rune's overlay scroll bar: Rune has no switch to hide it.
//! - The content is a closure, built under the surface theme, because a Rune theme scope reaches only the
//!   views built inside it.
//! - `PanelHeader` computes the height of its text from the line heights instead of measuring it.
//! - The `fitHeight` room is the overlay layer under the popover: the popover is pinned from `top` to
//!   [`POPOVER_MARGIN`] above the bottom and is as tall as its content up to that room.

use rune::{
    El, ScrollSpec, Spring, SpringPair, SystemMaterial, Transition, Tx, Vec2, col, el, row,
};

use super::panel::Panel;
use crate::ui::controls::button_kinds::PANEL_CLOSE_SIZE;
use crate::ui::controls::{Close, CloseLook};
use crate::ui::motion::duration;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, concentric, font, line_height, popover_width, radius, shadow,
    space, surface_theme, use_theme, with_theme_override,
};

/// The room a popover keeps from the bottom of the overlay layer (`Popover.tsx:16`).
pub const POPOVER_MARGIN: f32 = space::M;

/// The metrics of a panel and of the rows inside it (`Popover.tsx:24-58`).
pub mod panel {
    use crate::ui::theme::space;

    pub const INSET: f32 = space::XL;
    pub const ROW_INSET: f32 = space::S;
    pub const ROW_PADDING: f32 = INSET - ROW_INSET;
    pub const ROW_HEIGHT: f32 = 32.0;
    pub const ICON_SLOT: f32 = 20.0;
    pub const ICON_SIZE: f32 = 13.0;
    pub const ICON_GAP: f32 = space::ML;
    pub const TEXT_COLUMN: f32 = INSET + ICON_SLOT + ICON_GAP;
    pub const LIST_PADDING: f32 = INSET - (ROW_HEIGHT - ICON_SLOT) / 2.0;
    pub const HEADER_GAP: f32 = space::M;
    pub const SEPARATOR_GAP: f32 = 5.0;
    pub const LARGE_ICON: f32 = 32.0;
}

/// `PANEL.radius`: the panel radius of the active look.
pub fn panel_radius() -> f32 {
    radius(RadiusName::Panel)
}

/// `PANEL.rowRadius`: a row's radius, concentric with the panel's at the row inset.
pub fn row_radius() -> f32 {
    concentric(panel_radius(), panel::ROW_INSET)
}

/// A spring that reads as a timing of `ms` milliseconds.
pub fn timing_spring(ms: f32) -> Spring {
    Spring::new(ms / 1000.0, 0.0)
}

/// `POPOVER_MOTION` and `usePopoverMotionStyle` (`Popover.tsx:60-63`, `:99-111`), A-021: in over 150 ms and out
/// over 100 ms, fading, scaling from 0.94 about a top corner (the top right one when `from_right`), and moving
/// 4 points down into place, or up when the popover opens `upward`.
pub fn popover_transition(from_right: bool, upward: bool) -> Transition {
    let anchor = Vec2::new(if from_right { 1.0 } else { 0.0 }, 0.0);
    Transition::scale_anchor(0.94, anchor)
        .combined(Transition::offset(0.0, if upward { 4.0 } else { -4.0 }))
        .springs(SpringPair::new(
            timing_spring(duration::BASE),
            timing_spring(duration::FAST),
        ))
}

/// The width of a popover (`POPOVER_WIDTH`, tokens.ts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PopoverWidth {
    S,
    M,
    L,
    Points(f32),
}

impl PopoverWidth {
    pub fn points(self) -> f32 {
        match self {
            PopoverWidth::S => popover_width::S,
            PopoverWidth::M => popover_width::M,
            PopoverWidth::L => popover_width::L,
            PopoverWidth::Points(w) => w,
        }
    }
}

type Dismiss<S> = Box<dyn Fn(&mut S, &mut Tx)>;

/// `Popover` (`Popover.tsx:113-154`): a popover placed in the overlay layer, `top` points from its top and
/// `right` or `left` points from one side.
pub struct Popover<S> {
    width: PopoverWidth,
    top: f32,
    right: Option<f32>,
    left: Option<f32>,
    on_dismiss: Option<Dismiss<S>>,
    fit_height: bool,
    glass: bool,
}

impl<S: 'static> Popover<S> {
    pub fn new(width: PopoverWidth, top: f32) -> Popover<S> {
        Popover {
            width,
            top,
            right: None,
            left: None,
            on_dismiss: None,
            fit_height: false,
            glass: false,
        }
    }
    pub fn right(mut self, points: f32) -> Self {
        self.right = Some(points);
        self
    }
    pub fn left(mut self, points: f32) -> Self {
        self.left = Some(points);
        self
    }
    /// Runs on a press outside the popover and on Escape.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(f));
        self
    }
    /// As tall as the content up to the room under `top`, scrolling the rest.
    pub fn fit_height(mut self, on: bool) -> Self {
        self.fit_height = on;
        self
    }
    pub fn glass(mut self, on: bool) -> Self {
        self.glass = on;
        self
    }

    /// The popover with `content` on its surface, keyed `key`.
    pub fn build(self, key: &str, content: impl FnOnce() -> El) -> El {
        let from_right = self.right.is_some();
        let width = self.width.points();
        let surface = popover_surface(self.glass, || {
            if self.fit_height {
                col()
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .min_h(0.0)
                    .child(content())
            } else {
                content()
            }
        });
        let mut surface = surface.w(width);
        if let Some(dismiss) = self.on_dismiss {
            surface = surface.modal_tx(true, move |s: &mut S, tx| dismiss(s, tx));
        }
        let placed = if self.fit_height {
            col()
                .pin(self.left, Some(self.top), self.right, Some(POPOVER_MARGIN))
                .w(width)
                .child(surface.min_h(0.0).shrink())
        } else {
            surface.pin(self.left, Some(self.top), self.right, None)
        };
        placed
            .key(key)
            .transition(popover_transition(from_right, false))
    }
}

/// `PopoverSurface` (`Popover.tsx:156-176`): the panel of a popover, in the surface theme. By default the
/// popover fill and border, the popover shadow, the popover material and the popover tint over it; with `glass`
/// and pane glass on, the panel fill in glass. `content` is built under the surface theme.
pub fn popover_surface(glass: bool, content: impl FnOnce() -> El) -> El {
    let theme = surface_theme(&use_theme());
    with_theme_override(theme.clone(), || {
        let r = panel_radius();
        let wants_glass = glass && super::glass::use_glass(super::glass::GlassSurface::Panes);
        if wants_glass {
            return Panel::new(r)
                .glass(true)
                .fill(theme.panel)
                .build()
                .child(content());
        }
        Panel::new(r)
            .fill(theme.popover_fill)
            .border(Some(theme.popover_border))
            .shadow(shadow::POPOVER)
            .material(SystemMaterial::Popover)
            .build()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(r)
                    .fill(theme.popover_tint)
                    .inert(),
            )
            .child(content())
    })
}

/// `PanelHeader` (`Popover.tsx:178-221`): an icon in its slot, a one-line title and an optional subtitle, and
/// an optional accessory at the right. A large header has a 32 point icon, a title-size title one point taller,
/// and a two-line subtitle.
pub struct PanelHeader {
    icon: El,
    title: String,
    subtitle: Option<String>,
    large: bool,
    accessory: Option<El>,
}

impl PanelHeader {
    pub fn new(icon: El, title: impl Into<String>) -> PanelHeader {
        PanelHeader {
            icon,
            title: title.into(),
            subtitle: None,
            large: false,
            accessory: None,
        }
    }
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
    pub fn large(mut self, on: bool) -> Self {
        self.large = on;
        self
    }
    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }

    /// The top padding: the inset, less half of what the text stands taller than the icon.
    pub fn top_padding(&self) -> f32 {
        let icon = self.icon_size();
        let title_line = self.title_line();
        let text = title_line
            + if self.subtitle.is_some() {
                line_height(TypeSize::Caption)
            } else {
                0.0
            };
        panel::INSET - ((text - icon) / 2.0).max(0.0)
    }

    fn icon_size(&self) -> f32 {
        if self.large {
            panel::LARGE_ICON
        } else {
            panel::ICON_SLOT
        }
    }

    fn title_line(&self) -> f32 {
        let line = line_height(TypeSize::Body);
        if self.large { line + 1.0 } else { line }
    }

    pub fn build(self) -> El {
        let icon = self.icon_size();
        let top = self.top_padding();
        let title_size = if self.large {
            TypeSize::Title
        } else {
            TypeSize::Body
        };
        let title = Text::new(self.title.clone())
            .size(TypeSize::Body)
            .scale(font(title_size).size / font(TypeSize::Body).size)
            .line_height(self.title_line())
            .weight(WeightName::Semibold)
            .lines(1)
            .build();
        let mut text = col().grow(1.0).min_w(0.0).child(title);
        if let Some(subtitle) = &self.subtitle {
            text = text.child(
                Text::new(subtitle.clone())
                    .size(TypeSize::Caption)
                    .line_height(line_height(TypeSize::Caption))
                    .tone(|r| r.text_secondary)
                    .lines(if self.large { 2 } else { 1 })
                    .build(),
            );
        }
        let mut header = row()
            .items_center()
            .gap(panel::ICON_GAP)
            .px(panel::INSET)
            .pt(top)
            .pb(panel::HEADER_GAP)
            .child(el().size(icon, icon).center().child(self.icon))
            .child(text);
        if let Some(accessory) = self.accessory {
            header = header.child(accessory);
        }
        header
    }
}

const VALUE_PAD: f32 = space::S;

/// `PopoverValue` (`Popover.tsx:225-238`): a 22 point value control with a small secondary title and a 9 point
/// chevron, and the toolbar hover under the pointer.
pub fn popover_value<S: 'static>(
    title: &str,
    chevron: Option<&str>,
    tooltip: Option<&str>,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let theme = use_theme();
    let chevron = chevron.unwrap_or("chevron.up.chevron.down");
    let glyph_weight = if chevron == "chevron.down" {
        WeightName::Semibold
    } else {
        WeightName::Regular
    };
    let value = row()
        .items_center()
        .gap(space::XS)
        .h(22.0)
        .pl(space::M)
        .pr(VALUE_PAD)
        .mr(-VALUE_PAD)
        .radius(radius(RadiusName::Control))
        .hover(theme.toolbar_hover)
        .child(
            Text::new(title)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build(),
        )
        .child(el().size(8.0, 14.0).center().child(symbol(
            chevron,
            9.0,
            glyph_weight,
            theme.text_secondary,
        )))
        .on_press(on_press);
    match tooltip {
        Some(tip) => value.help(tip),
        None => value,
    }
}

/// `PANEL_CLOSE_GLYPH` (ButtonKinds.tsx:171): the width of the close glyph.
const PANEL_CLOSE_GLYPH: f32 = 7.0;
/// `PANEL_CLOSE_OFFSET` (`Popover.tsx:240`): the glyph lines up with the panel inset.
pub const PANEL_CLOSE_OFFSET: f32 = panel::INSET - (PANEL_CLOSE_SIZE - PANEL_CLOSE_GLYPH) / 2.0;

/// `PanelCloseButton` (`Popover.tsx:243-245`): the panel close button pinned at the top right of its panel.
/// `tooltip` is "Dismiss" when `None`.
pub fn panel_close_button<S: 'static>(
    tooltip: Option<&str>,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let mut close = Close::new(CloseLook::Panel);
    if let Some(tip) = tooltip {
        close = close.tooltip(tip);
    }
    close.build(&use_theme(), on_press).pin(
        None,
        Some(PANEL_CLOSE_OFFSET),
        Some(PANEL_CLOSE_OFFSET),
        None,
    )
}

/// The real Rune runtime, headless: Escape and a press outside the popover both dismiss it.
#[cfg(test)]
mod headless {
    use rune::{Cx, Env, Key, KeyEvent, Runtime};

    use super::*;

    fn view(open: &bool, _: &mut Cx<bool>) -> El {
        let root = el().w_full().h_full();
        if !*open {
            return root;
        }
        root.child(
            Popover::new(PopoverWidth::S, 40.0)
                .left(0.0)
                .on_dismiss(|open: &mut bool, _| *open = false)
                .build("pop", || el().h(100.0)),
        )
    }

    fn run(rt: &mut Runtime<bool>) {
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn escape_dismisses_the_popover() {
        let mut rt = Runtime::new(true, view, (500.0, 500.0), Env::new(true, 1.0));
        run(&mut rt);
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Default::default(),
        });
        run(&mut rt);
        assert!(!rt.state);
    }

    #[test]
    fn a_press_outside_dismisses_and_a_press_inside_does_not() {
        let mut rt = Runtime::new(true, view, (500.0, 500.0), Env::new(true, 1.0));
        run(&mut rt);
        rt.pointer_down(50.0, 90.0);
        rt.pointer_up(50.0, 90.0);
        run(&mut rt);
        assert!(rt.state, "a press inside keeps the popover");
        rt.pointer_down(450.0, 450.0);
        rt.pointer_up(450.0, 450.0);
        run(&mut rt);
        assert!(!rt.state, "a press outside dismisses it");
    }
}
