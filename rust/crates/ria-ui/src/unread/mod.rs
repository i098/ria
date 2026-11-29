// Ported from ardia apps/browser/src/components/unread/UnreadBadge.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The unread folder of Ardia (`apps/browser/src/components/unread`).

pub mod source;
pub mod tokens;
pub mod unread_badge;

pub use source::{PlaceholderUnread, UnreadSource};
pub use tokens::{DOT, INLINE_GAP, TILE_DOT_INSET, TILE_INSET, UnreadColors, unread_colors};
pub use unread_badge::{tile_unread, unread_count};
