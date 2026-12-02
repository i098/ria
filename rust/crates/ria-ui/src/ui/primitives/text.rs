// Ported from ardia apps/browser/src/components/ui/Text.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Text` and `FadeLabel`.
//!
//! Changes from Ardia:
//! - `TextScopeContext` is a scope stack, as the theme scope is: [`with_text_scope`] runs a body in the sidebar
//!   scope and [`text_scope`] reads it.
//! - `lines(1)` ends with an ellipsis. `FadeLabel` is the one-line label that fades instead.
//! - A text with no line limit, or with more than one line, wraps as a React Native `Text` does. It also shrinks to the room
//!   its parent has (`El::shrink`), because a Rune element does not shrink unless it is asked to.

use std::cell::RefCell;

use ria_state::shared::single_line::single_line;
use rune::{Color, El, TextStyle, text};

use crate::ui::theme::look::{TypeSize, WeightName, font, sidebar_font, sidebar_points, weight};
use crate::ui::theme::{ColorRoles, use_theme};

/// Which type scale a text draws in (Text.tsx:6-8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextScope {
    #[default]
    App,
    Sidebar,
}

thread_local! {
    static SCOPE: RefCell<TextScope> = const { RefCell::new(TextScope::App) };
}

/// `TextScopeContext.Provider` (Text.tsx:8): runs `body` with texts in `scope`.
pub fn with_text_scope<R>(scope: TextScope, body: impl FnOnce() -> R) -> R {
    let last = SCOPE.with(|s| s.replace(scope));
    let out = body();
    SCOPE.with(|s| *s.borrow_mut() = last);
    out
}

/// `useContext(TextScopeContext)` (Text.tsx:22).
pub fn text_scope() -> TextScope {
    SCOPE.with(|s| *s.borrow())
}

/// The width in points of the trailing fade of a `FadeLabel` (FadeLabel.tsx:27).
pub const FADE_WIDTH: f32 = 24.0;

/// A colour role by name, as a tone of a text or of a progress track names one (Text.tsx:13 `ColorRole`).
pub type Role = fn(&ColorRoles) -> Color;

/// Text.tsx:10-26.
#[derive(Clone)]
pub struct Text {
    content: String,
    size: TypeSize,
    weight: Option<WeightName>,
    tone: Role,
    color: Option<Color>,
    lines: usize,
    line_height: Option<f32>,
    scale: f32,
}

impl Text {
    pub fn new(content: impl Into<String>) -> Text {
        Text {
            content: content.into(),
            size: TypeSize::Body,
            weight: None,
            tone: |roles| roles.text_primary,
            color: None,
            lines: 0,
            line_height: None,
            scale: 1.0,
        }
    }
    pub fn size(mut self, size: TypeSize) -> Text {
        self.size = size;
        self
    }
    /// The weight goes through the look weights (`look.weights`), as every text weight does.
    pub fn weight(mut self, weight: WeightName) -> Text {
        self.weight = Some(weight);
        self
    }
    /// Any colour role, for example `|roles| roles.text_secondary`.
    pub fn tone(mut self, tone: Role) -> Text {
        self.tone = tone;
        self
    }
    /// An explicit colour wins over the tone.
    pub fn color(mut self, color: Color) -> Text {
        self.color = Some(color);
        self
    }
    /// Stops after `lines` lines with an ellipsis; 0 shows every line. The text wraps at the room its parent gives it.
    pub fn lines(mut self, lines: usize) -> Text {
        self.lines = lines;
        self
    }
    /// Multiplies the font size, as a fitted badge or a scaled key cap does.
    pub fn scale(mut self, scale: f32) -> Text {
        self.scale = scale;
        self
    }

    /// A line height in points, as the description of a row sets one. Without it a line is 1.25 times the size.
    pub fn line_height(mut self, points: f32) -> Text {
        self.line_height = Some(points);
        self
    }

    /// The label in `scope`, and its text style.
    fn drawn(&self, content: &str, roles: &ColorRoles, scope: TextScope) -> (El, TextStyle) {
        let mut style = match scope {
            TextScope::App => font(self.size),
            TextScope::Sidebar => sidebar_font(self.size),
        };
        if let Some(w) = self.weight {
            style.weight = weight(w);
        }
        if let Some(h) = self.line_height {
            style.line_height = h;
        }
        style.size *= self.scale;
        let ink = self.color.unwrap_or((self.tone)(roles));
        (text(content).font(style).color(ink), style)
    }

    pub fn build(&self) -> El {
        let theme = use_theme();
        let (label, _) = self.drawn(&self.content, &theme.roles, text_scope());
        match self.lines {
            1 => label.truncate(),
            n => label.max_lines(n).shrink(),
        }
    }

    /// FadeLabel.tsx:10-38: one line, newlines become spaces, and the trailing edge fades over [`FADE_WIDTH`]
    /// points (scaled in the sidebar scope) instead of an ellipsis.
    pub fn build_fading(&self) -> El {
        let theme = use_theme();
        let (label, style) = self.drawn(&single_line(&self.content), &theme.roles, text_scope());
        let fade = match text_scope() {
            TextScope::App => FADE_WIDTH,
            TextScope::Sidebar => sidebar_points(FADE_WIDTH),
        };
        label.truncate_fade_width(fade / style.size)
    }
}
