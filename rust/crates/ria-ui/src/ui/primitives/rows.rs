// Ported from ardia apps/browser/src/components/ui/Row.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Settings `Row` and `group`, and `ListRow`.
//!
//! Changes from Ardia:
//! - A row is the element that takes the press: the caller chains `.on_press(..)` on the result, and `pressable` only draws the hover fill and the chevron.
//! - `Row`, `ListRow` and the animated `Swatch` take `hovered` and `pressed` from the caller, which drives `hovered` with Rune's `on_hover_change`. Rune has no press-in hook, so `pressed` is the caller's.

use rune::{El, col, el};

use super::frame::{Divider, THICK};
use super::symbol::symbol;
use super::text::Text;
use crate::ui::motion::hover_fill;
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, line_height, radius};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{use_native_form, use_theme};

/// A title or description: a plain string drawn in the row's own type, or any element.
#[derive(Clone)]
pub enum Content {
    Text(String),
    Node(El),
}

impl From<&str> for Content {
    fn from(s: &str) -> Content {
        Content::Text(s.to_owned())
    }
}
impl From<String> for Content {
    fn from(s: String) -> Content {
        Content::Text(s)
    }
}
impl From<El> for Content {
    fn from(e: El) -> Content {
        Content::Node(e)
    }
}

const ROW_HEIGHT: f32 = 40.0;
const NATIVE_ROW_HEIGHT: f32 = 34.0;

/// Row.tsx:11-50.
#[derive(Clone, Default)]
pub struct Row {
    title: Option<Content>,
    description: Option<Content>,
    icon: Option<El>,
    trailing: Vec<El>,
    pressable: bool,
    hovered: bool,
}

impl Row {
    pub fn new() -> Row {
        Row::default()
    }
    pub fn title(mut self, title: impl Into<Content>) -> Row {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<Content>) -> Row {
        self.description = Some(description.into());
        self
    }
    pub fn icon(mut self, icon: El) -> Row {
        self.icon = Some(icon);
        self
    }
    /// A control at the trailing edge, before the chevron.
    pub fn trailing(mut self, child: El) -> Row {
        self.trailing.push(child);
        self
    }
    /// The row takes presses: it shows a hover fill and a trailing chevron. Chain `.on_press(..)` and `.on_hover_change(..)` on the result.
    pub fn pressable(mut self) -> Row {
        self.pressable = true;
        self
    }
    /// Whether the pointer is over the row, as the caller tracks it with `on_hover_change`.
    pub fn hovered(mut self, hovered: bool) -> Row {
        self.hovered = hovered;
        self
    }
    pub fn build(self) -> El {
        let roles = &use_theme().roles;
        let native = use_native_form();
        let (min_h, pad_y) = if native {
            (NATIVE_ROW_HEIGHT, space::S)
        } else {
            (ROW_HEIGHT, space::M)
        };
        let mut body = el()
            .min_h(min_h)
            .px(space::L)
            .py(pad_y)
            .gap(space::L)
            .center_y();
        if self.pressable {
            // HoverFill with `radius: 0` (Row.tsx:26).
            body = body.child(
                hover_fill()
                    .shown(self.hovered)
                    .color(roles.row_hover)
                    .build(),
            );
        }
        if let Some(icon) = self.icon {
            body = body.child(icon);
        }
        let mut text = col().grow(1.0).min_w(0.0);
        if let Some(title) = self.title {
            text = text.child(match title {
                Content::Text(s) => Text::new(s).build(),
                Content::Node(e) => e,
            });
        }
        if let Some(description) = self.description {
            text = text.child(match description {
                Content::Text(s) => el().pt(space::XXS).child(
                    Text::new(s)
                        .size(TypeSize::Caption)
                        .line_height(line_height(TypeSize::Caption))
                        .tone(|r| r.text_secondary)
                        .build(),
                ),
                Content::Node(e) => e,
            });
        }
        body = body.child(text).children(self.trailing);
        if self.pressable {
            body = body.child(el().size(12.0, 14.0).center().child(symbol(
                "chevron.right",
                11.0,
                WeightName::Semibold,
                roles.text_tertiary,
            )));
        }
        body
    }
}

/// Row.tsx:52-65: rows in a rounded group, split by thick dividers inset 12 pt (`space.l`).
pub fn group(rows: impl IntoIterator<Item = El>) -> El {
    let roles = &use_theme().roles;
    let corner = radius(RadiusName::Panel);
    let mut g = col()
        .radius(corner)
        .fill(roles.group_fill)
        .border(THICK, roles.group_border)
        .clip_rounded(corner);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            g = g.child(Divider::new().thick().inset(space::L).build());
        }
        g = g.child(row);
    }
    g
}

/// ListRow.tsx:8: what the children of a row are told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListRowState {
    pub hovered: bool,
    pub pressed: bool,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectedTone {
    #[default]
    Row,
    Accent,
}

/// ListRow.tsx:11-65: a tile-radius row with 8 pt padding and gap. Chain `.on_press(..)` and `.on_hover_change(..)` on the result.
#[derive(Clone, Copy, Debug, Default)]
pub struct ListRow {
    selected: bool,
    tone: SelectedTone,
    height: Option<f32>,
    hovered: bool,
    pressed: bool,
}

impl ListRow {
    pub fn new() -> ListRow {
        ListRow::default()
    }
    pub fn selected(mut self, selected: bool) -> ListRow {
        self.selected = selected;
        self
    }
    pub fn tone(mut self, tone: SelectedTone) -> ListRow {
        self.tone = tone;
        self
    }
    pub fn height(mut self, height: f32) -> ListRow {
        self.height = Some(height);
        self
    }
    /// Whether the pointer is over the row, as the caller tracks it; passed on to the children.
    pub fn hovered(mut self, hovered: bool) -> ListRow {
        self.hovered = hovered;
        self
    }
    /// Whether a press is held on the row, as the caller tracks it; passed on to the children.
    pub fn pressed(mut self, pressed: bool) -> ListRow {
        self.pressed = pressed;
        self
    }

    pub fn build(self, children: impl FnOnce(ListRowState) -> El) -> El {
        let roles = &use_theme().roles;
        let mut body = el()
            .px(space::M)
            .gap(space::M)
            .center_y()
            .radius(radius(RadiusName::Tile));
        if let Some(h) = self.height {
            body = body.h(h);
        }
        let selected_fill = self.selected.then(|| {
            if self.tone == SelectedTone::Accent {
                roles.form_accent
            } else {
                roles.row_selected
            }
        });
        // HoverFill: `shown` is `hovered && !selected`, and `instant` when the row is selected (ListRow.tsx:58).
        let fill = hover_fill()
            .shown(self.hovered && !self.selected)
            .instant(self.selected)
            .color(roles.row_hover)
            .radius(radius(RadiusName::Tile))
            .build();
        let mut body = match selected_fill {
            Some(fill_color) => body.fill(fill_color),
            None => body,
        };
        body = body.child(fill);
        body.child(children(ListRowState {
            hovered: self.hovered,
            pressed: self.pressed,
            selected: self.selected,
        }))
    }
}
