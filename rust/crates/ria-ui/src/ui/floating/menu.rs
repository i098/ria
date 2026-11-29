// Ported from ardia apps/browser/src/components/ui/Menu.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of a menu or a popover list (`MenuRow`), and the line between groups of rows (`MenuSeparator`).
//!
//! Changes from Ardia:
//! - The hover and press fills are Rune's `El::hover` and `El::press` overlays, so the row keeps no hover state.
//!   They draw over a selected row's fill instead of replacing it, and with glass on the row lights with the same
//!   overlays instead of a glass fill: a glass fill per state needs the hover state Rune keeps to itself.
//! - The press handler is attached by [`MenuRow::action`], a function of the row's element, so a row works in a
//!   view of any state type; [`MenuRow::on_press`] attaches a plain `on_press`.

use rune::{Color, El, col, el, row};

use super::popover::{panel, row_radius};
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::{Theme, TypeSize, WeightName, opacity, space, use_theme};

/// `menuRowFill` (`Menu.tsx:11`): the fill of a lit row.
pub fn menu_row_fill(theme: &Theme, pressed: bool) -> Color {
    if pressed {
        theme.popover_row_pressed
    } else {
        theme.row_hover
    }
}

const RING_WIDTH: f32 = 1.5;

type Action = Box<dyn FnOnce(El) -> El>;

/// `MenuRow` (`Menu.tsx:15-100`).
pub struct MenuRow {
    icon: Option<String>,
    leading: Option<El>,
    icon_color: Option<Color>,
    title: String,
    detail: Option<String>,
    accessory: Option<El>,
    action: Option<Action>,
    disabled: bool,
    destructive: bool,
    selected: bool,
    min_height: f32,
    ring: bool,
    tooltip: Option<String>,
}

impl MenuRow {
    pub fn new(title: impl Into<String>) -> MenuRow {
        MenuRow {
            icon: None,
            leading: None,
            icon_color: None,
            title: title.into(),
            detail: None,
            accessory: None,
            action: None,
            disabled: false,
            destructive: false,
            selected: false,
            min_height: panel::ROW_HEIGHT,
            ring: false,
            tooltip: None,
        }
    }
    /// A symbol in the icon slot.
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }
    /// A view in the icon slot, in place of the symbol.
    pub fn leading(mut self, leading: El) -> Self {
        self.leading = Some(leading);
        self
    }
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }
    /// A second line of up to two lines, in the caption size.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }
    /// Attaches the press handler to the row's element, for example `|row| row.on_press(close)`. A row without
    /// one draws no hover fill.
    pub fn action(mut self, attach: impl FnOnce(El) -> El + 'static) -> Self {
        self.action = Some(Box::new(attach));
        self
    }
    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.action(move |row| row.on_press(f))
    }
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    pub fn min_height(mut self, points: f32) -> Self {
        self.min_height = points;
        self
    }
    /// A 1.5 point accent ring.
    pub fn ring(mut self, on: bool) -> Self {
        self.ring = on;
        self
    }
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn build(mut self) -> El {
        let theme = use_theme();
        let tint = if self.destructive {
            theme.destructive
        } else {
            theme.text_primary
        };
        let r = row_radius();
        let mut body = row()
            .min_h(self.min_height)
            .mx(panel::ROW_INSET)
            .px(panel::ROW_PADDING)
            .radius(r)
            .items_center()
            .gap(panel::ICON_GAP)
            .opacity(if self.disabled {
                opacity::DISABLED
            } else {
                1.0
            });
        if self.selected {
            body = body.fill(theme.row_selected);
        }
        if self.ring {
            body = body.border(RING_WIDTH, theme.accent);
        }
        if let Some(slot) = self.leading_slot(&theme, tint) {
            body = body.child(slot);
        }
        body = body.child(text_column(self.title, self.detail, tint));
        if let Some(accessory) = self.accessory {
            body = body.child(accessory);
        }
        if let Some(tip) = self.tooltip {
            body = body.help(tip);
        }
        match self.action {
            Some(attach) if !self.disabled => attach(
                body.hover(menu_row_fill(&theme, false))
                    .press(menu_row_fill(&theme, true)),
            ),
            _ => body,
        }
    }

    /// The icon slot: the `leading` element, else the symbol `icon`, else nothing.
    fn leading_slot(&mut self, theme: &Theme, tint: Color) -> Option<El> {
        let slot = el().size(panel::ICON_SLOT, panel::ICON_SLOT).center();
        if let Some(leading) = self.leading.take() {
            return Some(slot.child(leading));
        }
        let icon = self.icon.as_ref()?;
        let color = self
            .icon_color
            .unwrap_or(if self.destructive { tint } else { theme.icon });
        Some(slot.child(symbol(icon, panel::ICON_SIZE, WeightName::Regular, color)))
    }
}

/// The title of a row and its optional two-line detail.
fn text_column(title: String, detail: Option<String>, tint: Color) -> El {
    let text = col()
        .grow(1.0)
        .min_w(0.0)
        .py(space::S)
        .child(Text::new(title).color(tint).lines(1).build());
    match detail {
        Some(detail) => text.child(
            Text::new(detail)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .lines(2)
                .build(),
        ),
        None => text,
    }
}

/// `MenuSeparator` (`Menu.tsx:102-106`): a divider inset 16 points with 5 points above and below.
pub fn menu_separator() -> El {
    Divider::new()
        .inset(space::XL)
        .build()
        .my(panel::SEPARATOR_GAP)
}
