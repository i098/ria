// Ria original, no Ardia source.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar kit: the tokens, the geometry and the parts that the modules of the sidebar build on. The kit
//! has no route of its own. A part takes the theme and its facts as arguments, so a module of the sidebar
//! gives them to it.
//!
//! - [`tokens`]: the colours, the shadows, the sizes and the type of the sidebar.
//! - [`geometry`]: the layout of the sidebar and the frame of its parts.
//! - [`row_look`] and [`row`]: the look of a row and its surface.
//! - [`labels`]: the titles of a section, a folder header and a row that is away.
//! - [`icons`]: the icon of a tab or a folder, and the marks of its status.
//! - [`hover`]: the hover cell of a row and the store of the hover cards.
//! - [`press`]: the press area of a tab row.
//! - [`scroll_edge`]: the line that shows at the top edge of a list that the user scrolled.
//! - [`placeholder`]: the facts that the stores give the parts, and the fixtures that show them.

pub mod geometry;
pub mod hover;
pub mod icons;
pub mod labels;
pub mod placeholder;
pub mod press;
pub mod row;
pub mod row_look;
pub mod scroll_edge;
pub mod tokens;

#[cfg(test)]
mod tests;
