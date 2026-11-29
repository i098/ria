// Ported from ardia apps/browser/src/components/plugins/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sizes of the plugin surfaces (`SURFACE`, tokens.ts:5).
//!
//! Changes from Ardia:
//! - Only `SURFACE` is here: the side panel, toolbar and overlay tokens belong to the screens that draw them.

/// The glyph size of a surface icon.
pub const ICON: f32 = 14.0;
/// The box a surface icon sits in.
pub const ICON_BOX: f32 = 18.0;
/// The minimum height of a sidebar header row.
pub const ROW_HEIGHT: f32 = 28.0;
/// The height of a list item row.
pub const ITEM_HEIGHT: f32 = 36.0;
/// The glyph size of a metadata icon.
pub const SMALL_ICON: f32 = 12.0;
/// The size of the loading spinners.
pub const SPINNER: f32 = 12.0;

/// The narrowest a select's pop-up draws (`PopUp` minWidth, Field.tsx:205).
pub const SELECT_MIN_WIDTH: f32 = 120.0;

/// The tallest a list's rows draw before they scroll.
pub const LIST_MAX_HEIGHT: f32 = 420.0;
/// The part of a list's width that the detail pane takes.
pub const DETAIL_WIDTH: f32 = 0.55;
/// The width of a metadata label.
pub const META_LABEL: f32 = 96.0;
/// The glyph size of a disclosure chevron.
pub const CHEVRON: f32 = 9.0;
/// The indent of one nesting level.
pub const INDENT: f32 = 16.0;
