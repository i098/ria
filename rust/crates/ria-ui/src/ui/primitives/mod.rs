// Ported from ardia apps/browser/src/components/ui/*.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The shared building blocks of every screen: text, boxes, symbols, badges, swatches, key caps, rows, empty states and progress bars (issue #221).

pub mod badge;
pub mod empty_state;
pub mod frame;
pub mod gallery;
pub mod key_cap;
pub mod rows;
pub mod swatch;
pub mod symbol;
pub mod text;

pub use badge::{Badge, BadgeSize, BadgeTone};
pub use empty_state::{GradientStop, ProgressTrack, empty_state, gradient_fill};
pub use frame::{Divider, Frame, dot};
pub use gallery::gallery;
pub use key_cap::{IconTile, KeyCap, TileSize};
pub use rows::{Content, ListRow, ListRowState, Row, SelectedTone, group};
pub use swatch::Swatch;
pub use symbol::{icon_name, spinner, symbol, tinted_image, tinted_image_key};
pub use text::{FADE_WIDTH, Role, Text, TextScope, text_scope, with_text_scope};
