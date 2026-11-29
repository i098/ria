// Ported from ardia apps/browser/src/components/settings/ChoicePreviews.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//
// Also ported from ardia apps/browser/src/components/settings/MiniWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `MiniWindow`, the small drawing of a browser window that a choice card shows, and the choice previews built on
//! it.
//!
//! Changes from Ardia:
//! - A mini window grows to the room its parent gives it, as Ardia's `flex: 1` does.

use ria_state::commands::CtrlTabPreset;
use ria_state::settings::{SettingsAddressBar, SettingsCommandBarPlacement};
use rune::{Color, El, col, el, row};

use super::colors::use_settings_colors;
use super::tokens::{
    MiniWindowGeometry, MiniWindowSize, SideWidth, choice_preview as p, mini_window,
};
use crate::ui::primitives::symbol;
use crate::ui::theme::tokens::capsule;
use crate::ui::theme::{RadiusName, WeightName, radius, use_theme};

/// `MiniWindowLook` (MiniWindow.tsx:6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniWindowLook {
    pub window: Color,
    pub bar: Color,
    pub page: Color,
    pub field: Option<Color>,
    pub accent: Option<Color>,
    pub edge: Option<Color>,
}

/// `FAINT_ALPHA` (MiniWindow.tsx:10): the hex alpha byte 0x59.
const FAINT_ALPHA: f32 = 0x59 as f32 / 255.0;

/// `chromeRadius` (MiniWindow.tsx:13).
fn chrome_radius(g: &MiniWindowGeometry, height: f32) -> f32 {
    (radius(RadiusName::Chrome) * g.scale).min(capsule(height))
}

/// The layout of a mini window (MiniWindow.tsx:28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiniLayout {
    Side,
    Top,
    None,
}

/// Where a mini window shows its address field (MiniWindow.tsx:33).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPlace {
    Side,
    Toolbar,
}

/// `MiniWindow` (MiniWindow.tsx:15-85).
pub struct MiniWindow {
    layout: MiniLayout,
    right: bool,
    bars: Vec<f32>,
    accent_bar: Option<usize>,
    faint_bar: Option<usize>,
    field: Option<FieldPlace>,
    field_lit: bool,
    look: MiniWindowLook,
    size: MiniWindowSize,
    children: Option<El>,
    overlay: Option<El>,
}

impl MiniWindow {
    /// Three full bars, size m, sidebar on the left.
    pub fn new(layout: MiniLayout, look: MiniWindowLook) -> Self {
        MiniWindow {
            layout,
            right: false,
            bars: vec![1.0; 3],
            accent_bar: None,
            faint_bar: None,
            field: None,
            field_lit: true,
            look,
            size: MiniWindowSize::M,
            children: None,
            overlay: None,
        }
    }
    /// The sidebar on the right.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }
    /// The width of each bar, as a fraction (Ardia's `bars` array; a count is that many 1s).
    pub fn bars(mut self, bars: &[f32]) -> Self {
        self.bars = bars.to_vec();
        self
    }
    pub fn accent_bar(mut self, index: usize) -> Self {
        self.accent_bar = Some(index);
        self
    }
    pub fn faint_bar(mut self, index: usize) -> Self {
        self.faint_bar = Some(index);
        self
    }
    pub fn field(mut self, field: Option<FieldPlace>) -> Self {
        self.field = field;
        self
    }
    /// The field without its accent edge (`fieldLit={false}`).
    pub fn field_unlit(mut self) -> Self {
        self.field_lit = false;
        self
    }
    pub fn size(mut self, size: MiniWindowSize) -> Self {
        self.size = size;
        self
    }
    /// Content in place of the page area (MiniWindow.tsx:68).
    pub fn children(mut self, children: El) -> Self {
        self.children = Some(children);
        self
    }
    /// A drawing centred over the page.
    pub fn overlay(mut self, overlay: El) -> Self {
        self.overlay = Some(overlay);
        self
    }

    fn bar_color(&self, i: usize) -> Color {
        match self.look.accent {
            Some(accent) if Some(i) == self.accent_bar => accent,
            Some(accent) if Some(i) == self.faint_bar => accent.alpha(FAINT_ALPHA),
            _ => self.look.bar,
        }
    }

    fn field_el(&self, g: &MiniWindowGeometry, height: f32) -> El {
        let field = el()
            .h(height)
            .radius(chrome_radius(g, height))
            .fill(self.look.field.unwrap_or(self.look.bar));
        match self.look.accent.filter(|_| self.field_lit) {
            Some(edge) => field.border(1.0, edge),
            None => field,
        }
    }

    pub fn build(self) -> El {
        let g = mini_window(self.size);
        let mut parts = Vec::new();
        match self.layout {
            MiniLayout::Side => {
                let side = col()
                    .gap(g.bar_gap)
                    .pt(if self.field == Some(FieldPlace::Side) {
                        g.side_field_top
                    } else {
                        g.side_top
                    });
                let mut side = match g.side {
                    SideWidth::Points(w) => side.w(w),
                    SideWidth::Fraction(f) => side.w_frac(f),
                };
                if self.field == Some(FieldPlace::Side) {
                    side = side.child(self.field_el(&g, g.side_field));
                }
                for (i, &w) in self.bars.iter().enumerate() {
                    side = side.child(
                        el().w_frac(w)
                            .h(g.bar)
                            .radius(capsule(g.bar))
                            .fill(self.bar_color(i)),
                    );
                }
                parts.push(side);
            }
            MiniLayout::Top => {
                let mut tabs = row().h(g.tab).gap(g.bar_gap).pl(g.tabs_left);
                for (i, &w) in self.bars.iter().enumerate() {
                    tabs = tabs.child(
                        el().grow(w)
                            .radius(chrome_radius(&g, g.tab))
                            .fill(self.bar_color(i)),
                    );
                }
                parts.push(tabs);
            }
            MiniLayout::None => {}
        }
        let page = match self.children {
            Some(children) => children,
            None => {
                let corner = radius(RadiusName::Chrome) * g.scale;
                let mut page = col()
                    .grow(1.0)
                    .radius(corner)
                    .fill(self.look.page)
                    .clip_rounded(corner);
                if let Some(edge) = self.look.edge {
                    page = page.border(1.0, edge);
                }
                if self.field == Some(FieldPlace::Toolbar) {
                    let line = self.look.field.unwrap_or(self.look.bar);
                    page = page.child(
                        row()
                            .h(g.toolbar)
                            .center_y()
                            .px(g.bar_gap)
                            .gap(g.bar_gap)
                            .border_sides([0.0, 0.0, 1.0, 0.0], line)
                            .child(
                                el().size(g.nav.0, g.nav.1)
                                    .radius(capsule(g.nav.1))
                                    .fill(self.look.bar),
                            )
                            .child(self.field_el(&g, g.toolbar_field).grow(1.0)),
                    );
                }
                if let Some(overlay) = self.overlay {
                    page = page.child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .center()
                            .inert()
                            .child(overlay),
                    );
                }
                page
            }
        };
        parts.push(page);
        if self.right {
            parts.reverse();
        }
        let window = if self.layout == MiniLayout::Top {
            col()
        } else {
            row()
        };
        window
            .grow(1.0)
            .items_stretch()
            .padding(g.pad)
            .gap(g.gap)
            .fill(self.look.window)
            .children(parts)
    }
}

/// `useLook` (ChoicePreviews.tsx:11-15): the mini window look and the form accent.
fn use_look() -> MiniWindowLook {
    let colors = use_settings_colors();
    MiniWindowLook {
        window: colors.mini_window,
        bar: colors.mini_bar,
        page: colors.mini_page,
        field: None,
        accent: Some(use_theme().roles.form_accent),
        edge: None,
    }
}

/// `fieldPlaceOf` (ChoicePreviews.tsx:17).
fn field_place_of(address_bar: SettingsAddressBar) -> FieldPlace {
    match address_bar {
        SettingsAddressBar::Sidebar => FieldPlace::Side,
        SettingsAddressBar::Toolbar => FieldPlace::Toolbar,
    }
}

/// The size-l side window that every preview draws.
fn side_window(bars: &[f32], look: MiniWindowLook) -> MiniWindow {
    MiniWindow::new(MiniLayout::Side, look)
        .size(MiniWindowSize::L)
        .bars(bars)
}

/// The corner of a preview panel: `radius.tile * P.scale`.
fn panel_corner() -> f32 {
    radius(RadiusName::Tile) * p::SCALE
}

/// A line of text in a preview (`LINE`).
fn line(width: f32, color: Color) -> El {
    el().w_frac(width)
        .h(p::LINE)
        .radius(capsule(p::LINE))
        .fill(color)
}

/// `CtrlTabPreview` (ChoicePreviews.tsx:19-37).
pub fn ctrl_tab_preview(preset: CtrlTabPreset) -> El {
    let look = use_look();
    if preset == CtrlTabPreset::Step {
        return side_window(p::TAB_ROWS, look)
            .faint_bar(1)
            .accent_bar(2)
            .build();
    }
    let accent = look.accent.unwrap_or(look.bar);
    let mut switcher = row()
        .gap(p::GAP)
        .padding(p::GAP)
        .w_frac(0.78)
        .radius(panel_corner())
        .fill(look.window);
    for focused in p::SWITCHER_CARDS {
        let card = el()
            .grow(1.0)
            .h(p::SWITCHER_CARD)
            .radius(panel_corner() * 0.75);
        switcher = switcher.child(if focused {
            card.border(p::LIT_BORDER, accent)
                .fill(accent.alpha(p::LIT_ALPHA))
        } else {
            card.border(p::LIT_BORDER, Color::TRANSPARENT)
                .fill(look.bar)
        });
    }
    side_window(
        p::TAB_ROWS,
        MiniWindowLook {
            accent: None,
            ..look
        },
    )
    .overlay(switcher)
    .build()
}

/// `AddressBarPreview` (ChoicePreviews.tsx:39-42).
pub fn address_bar_preview(address_bar: SettingsAddressBar) -> El {
    side_window(p::SHORT_TAB_ROWS, use_look())
        .field(Some(field_place_of(address_bar)))
        .build()
}

/// `CommandBarPreview` (ChoicePreviews.tsx:44-66).
pub fn command_bar_preview(
    placement: SettingsCommandBarPlacement,
    address_bar: SettingsAddressBar,
) -> El {
    let look = use_look();
    let window = side_window(p::SHORT_TAB_ROWS, look).field(Some(field_place_of(address_bar)));
    if placement == SettingsCommandBarPlacement::Field {
        return window.build();
    }
    let mut bar = col()
        .gap(p::GAP)
        .padding(p::GAP)
        .w_frac(0.7)
        .radius(panel_corner())
        .fill(look.window)
        .child(
            el().h(p::COMMAND_FIELD)
                .radius(capsule(p::COMMAND_FIELD))
                .border(p::LIT_BORDER / 1.5, look.accent.unwrap_or(look.bar))
                .fill(look.page),
        );
    for &w in p::RESULT_LINES {
        bar = bar.child(line(w, look.bar));
    }
    window.field_unlit().overlay(bar).build()
}

/// `ScrollToolbarPreview` (ChoicePreviews.tsx:68-100).
pub fn scroll_toolbar_preview(hides: bool) -> El {
    let look = use_look();
    let mut text = col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .gap(p::GAP)
        .px(p::PAGE_PAD)
        .pt(if hides {
            p::STRIP_TOP
        } else {
            p::BELOW_TOOLBAR
        });
    if hides {
        text = text.child(
            el().h(p::STRIP)
                .mx(-p::PAGE_PAD + p::STRIP_INSET)
                .mb(p::GAP)
                .radius(capsule(p::STRIP))
                .fill(look.bar),
        );
    }
    for &w in p::PAGE_LINES {
        text = text.child(line(w, look.bar));
    }
    if hides {
        text = text.child(
            el().pin(None, None, Some(p::PAGE_PAD), Some(p::PAGE_PAD))
                .size(p::SCROLL_MARK, p::SCROLL_MARK)
                .child(symbol(
                    "arrow.down",
                    p::SCROLL_MARK,
                    WeightName::Regular,
                    use_theme().roles.text_tertiary,
                )),
        );
    }
    side_window(
        p::SHORT_TAB_ROWS,
        MiniWindowLook {
            accent: None,
            ..look
        },
    )
    .field((!hides).then_some(FieldPlace::Toolbar))
    .overlay(text)
    .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> MiniWindowLook {
        MiniWindowLook {
            window: Color::BLACK,
            bar: Color::WHITE,
            page: Color::BLACK,
            field: None,
            accent: Some(Color::TRANSPARENT),
            edge: None,
        }
    }

    #[test]
    fn the_accent_and_faint_bars_need_an_accent() {
        let window = MiniWindow::new(MiniLayout::Side, look())
            .accent_bar(2)
            .faint_bar(1);
        assert_eq!(window.bar_color(2), Color::TRANSPARENT);
        assert_eq!(window.bar_color(1), Color::TRANSPARENT.alpha(FAINT_ALPHA));
        assert_eq!(window.bar_color(0), Color::WHITE);
        let plain = MiniWindow::new(
            MiniLayout::Side,
            MiniWindowLook {
                accent: None,
                ..look()
            },
        )
        .accent_bar(2);
        assert_eq!(plain.bar_color(2), Color::WHITE);
    }
}
