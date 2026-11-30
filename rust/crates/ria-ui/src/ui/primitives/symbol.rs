// Ported from ardia apps/browser/src/components/ui/Symbol.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `symbol`, the spinner and `tinted_image`.
//!
//! Changes from Ardia:
//! - Ardia draws SF Symbols natively. Ria draws each name as a small SVG `rune::Icon` from [`GLYPHS`].
//!   shortcut: only the names in [`GLYPHS`] are drawn (284 names, each name that a ria-ui screen draws), and a name outside it draws a placeholder square (logged once);
//!   upgrade by adding the glyph for the name, or by drawing SF Symbols through the platform symbol path (`NSImage(systemSymbolName:)` in `ria-host-mac`).
//! - A symbol's weight sets its stroke width; SF Symbols pick a different outline per weight.
//! - The spinner turns once in `period.spinner` (900 ms, `motion.ts:54`), as issue #221 asks. `ActivitySpinner.swift:65` turns in 1.88 s (rust/ANIMATIONS.md A-030).
//! - `tinted_image` recolours the pixels instead of setting `tintColor`, so a changed tint is a new image and the `key` of Ardia is `tinted_image_key`.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use rune::{Color, El, Icon, LoopSpec, Pixels, el, icon};

use crate::ui::theme::look::{WeightName, weight};

/// A glyph on a 16 point grid: SVG shapes that stroke with `currentColor` at the weight's width (round caps and joins).
/// A filled shape sets `fill="currentColor" stroke="none"`; a cut-out mark is one `fill-rule="evenodd"` path.
/// Ink stays 0.25 or more units inside the grid, so the icon never cuts it.
pub(super) const GLYPHS: &[(&str, &str)] = &[
    ("chevron.right", r#"<path d="M6 3.5L10.5 8L6 12.5"/>"#),
    ("chevron.left", r#"<path d="M10 3.5L5.5 8L10 12.5"/>"#),
    ("chevron.down", r#"<path d="M3.5 6L8 10.5L12.5 6"/>"#),
    ("chevron.up", r#"<path d="M3.5 10L8 5.5L12.5 10"/>"#),
    (
        "chevron.up.chevron.down",
        r#"<path d="M4 6.5L8 3L12 6.5M4 9.5L8 13L12 9.5"/>"#,
    ),
    ("plus", r#"<path d="M8 3V13M3 8H13"/>"#),
    ("minus", r#"<path d="M3 8H13"/>"#),
    ("xmark", r#"<path d="M4 4L12 12M12 4L4 12"/>"#),
    ("checkmark", r#"<path d="M3 8.5L6.5 12L13 4.5"/>"#),
    ("arrow.right", r#"<path d="M2.5 8H13M9 4L13 8L9 12"/>"#),
    ("arrow.left", r#"<path d="M13.5 8H3M7 4L3 8L7 12"/>"#),
    ("arrow.down", r#"<path d="M8 2.5V13M4 9L8 13L12 9"/>"#),
    ("arrow.up", r#"<path d="M8 13.5V3M4 7L8 3L12 7"/>"#),
    (
        "arrow.clockwise",
        r#"<path d="M13 8A5 5 0 1 1 11.5 4.5M13 2.5V5.5H10"/>"#,
    ),
    (
        "arrow.right.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M4.5 8H11.5M8.5 5L11.5 8L8.5 11"/>"#,
    ),
    (
        "arrow.down.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M8 4.5V11.5M5 8.5L8 11.5L11 8.5"/>"#,
    ),
    (
        "arrow.uturn.backward",
        r#"<path d="M6 2.5L2.5 6L6 9.5M2.5 6H9A4 4 0 0 1 13 10A4 4 0 0 1 9 14H6.5"/>"#,
    ),
    (
        "arrow.triangle.pull",
        r#"<path d="M1.5 13.5V7A1.5 1.5 0 0 1 3 5.5H6.5M9.5 13.5H13A1.5 1.5 0 0 0 14.5 12V8.5"/><path d="M8 10.5V1.5M5 4.5L8 1.5L11 4.5"/>"#,
    ),
    (
        "arrow.triangle.2.circlepath",
        r#"<path d="M12.5 7A5 5 0 0 0 3.6 5.2M3.5 2V5.5H7M3.5 9A5 5 0 0 0 12.4 10.8M12.5 14V10.5H9"/>"#,
    ),
    (
        "magnifyingglass",
        r#"<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/>"#,
    ),
    (
        "globe",
        r#"<circle cx="8" cy="8" r="6"/><path d="M2 8H14M8 2C5.5 4.5 5.5 11.5 8 14C10.5 11.5 10.5 4.5 8 2"/>"#,
    ),
    (
        "folder",
        r#"<path d="M1.5 3.5H6L7.5 5H14.5V13.5H1.5V3.5Z"/>"#,
    ),
    (
        "folder.badge.plus",
        r#"<path d="M1.5 3.5H6L7.5 5H14.5V13.5H1.5V3.5ZM8 7V11M6 9H10"/>"#,
    ),
    (
        "folder.badge.minus",
        r#"<path d="M1.5 3.5H6L7.5 5H14.5V13.5H1.5V3.5ZM6 9H10"/>"#,
    ),
    (
        "doc",
        r#"<path d="M3.5 1.5H9.5L12.5 4.5V14.5H3.5V1.5ZM9.5 1.5V4.5H12.5"/>"#,
    ),
    (
        "doc.text",
        r#"<path d="M3.5 1.5H9.5L12.5 4.5V14.5H3.5V1.5ZM9.5 1.5V4.5H12.5M5.5 7.5H10.5M5.5 10H10.5"/>"#,
    ),
    (
        "doc.plaintext",
        r#"<path d="M3.5 1.5H9.5L12.5 4.5V14.5H3.5V1.5ZM9.5 1.5V4.5H12.5M5.5 10H10.5"/>"#,
    ),
    (
        "doc.on.doc",
        r#"<path d="M5.5 3.5H2.5V14.5H10.5V12"/><path d="M5.5 1.5H10.5L13.5 4.5V12.5H5.5V1.5ZM10.5 1.5V4.5H13.5"/>"#,
    ),
    (
        "lock",
        r#"<path d="M3.5 7H12.5V14H3.5ZM5.5 7V5A2.5 2.5 0 0 1 10.5 5V7"/>"#,
    ),
    (
        "lock.fill",
        r#"<path fill="currentColor" stroke="none" d="M3.5 7H12.5V14H3.5Z"/><path d="M5.5 7V5A2.5 2.5 0 0 1 10.5 5V7"/>"#,
    ),
    (
        "unlock",
        r#"<path d="M3.5 7H12.5V14H3.5ZM5.5 7V4.5A2.5 2.5 0 0 1 10.4 5.2"/>"#,
    ),
    (
        "lock.shield",
        r#"<path d="M8 1.5L13.5 3.5V7.5C13.5 11 11.5 13.5 8 14.5C4.5 13.5 2.5 11 2.5 7.5V3.5Z"/><path d="M6 7.5H10V11H6ZM6.8 7.5V6.5A1.2 1.2 0 0 1 9.2 6.5V7.5"/>"#,
    ),
    (
        "lock.open.trianglebadge.exclamationmark.fill",
        r#"<path d="M2 6H10.5V13H2ZM3.8 6V4A2.2 2.2 0 0 1 7.9 3.2"/><path fill="currentColor" fill-rule="evenodd" stroke="none" d="M12 8.5L14.5 13.5H9.5ZM11.5 10.3H12.5V11.9H11.5ZM11.5 12.4H12.5V12.9H11.5Z"/>"#,
    ),
    ("ellipsis", r#"<path d="M3 8H3.01M8 8H8.01M13 8H13.01"/>"#),
    (
        "ellipsis.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5 8H5.01M8 8H8.01M11 8H11.01"/>"#,
    ),
    (
        "info.circle",
        r#"<circle cx="8" cy="8" r="6"/><path d="M8 7.5V11M8 5.2V5.21"/>"#,
    ),
    (
        "questionmark.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M6 6A2.02 2.02 0 0 1 10 6.5C10 7.8 8 7.8 8 9.5M8 11.8V11.81"/>"#,
    ),
    (
        "exclamationmark.triangle",
        r#"<path d="M8 2L14.5 13.5H1.5ZM8 6.5V9.5M8 11.5V11.51"/>"#,
    ),
    (
        "exclamationmark.triangle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M8 1.5L14.5 13.5H1.5ZM7.4 5.5H8.6V9.5H7.4ZM7.4 11H8.6V12.2H7.4Z"/>"#,
    ),
    (
        "exclamationmark.icloud",
        r#"<path d="M5 12.5A3 3 0 0 1 4.7 6.5A4.2 4.2 0 0 1 11.6 6.4A3.1 3.1 0 0 1 11 12.5Z"/><path d="M7.75 7V9.5M7.75 11V11.01"/>"#,
    ),
    (
        "xmark.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5.5 5.5L10.5 10.5M10.5 5.5L5.5 10.5"/>"#,
    ),
    (
        "xmark.circle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM8 6.8L9.66 5.14L10.86 6.34L9.2 8L10.86 9.66L9.66 10.86L8 9.2L6.34 10.86L5.14 9.66L6.8 8L5.14 6.34L6.34 5.14Z"/>"#,
    ),
    (
        "checkmark.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5 8L7.25 10.25L11.25 6"/>"#,
    ),
    (
        "checkmark.circle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM5.6 7.7L7.1 8L10.7 5.6L11.9 6.8L7.1 12.8L4.4 8.9Z"/>"#,
    ),
    (
        "circle.fill",
        r#"<circle cx="8" cy="8" r="6.5" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "circle.lefthalf.filled",
        r#"<circle cx="8" cy="8" r="6.5"/><path fill="currentColor" stroke="none" d="M8 1.5A6.5 6.5 0 0 0 8 14.5Z"/>"#,
    ),
    ("sidebar.left", r#"<path d="M2 3H14V13H2ZM6 3V13"/>"#),
    ("sidebar.right", r#"<path d="M2 3H14V13H2ZM10 3V13"/>"#),
    (
        "trash",
        r#"<path d="M3 4.5H13M6 4.5V3H10V4.5M4.5 4.5L5 13.5H11L11.5 4.5"/>"#,
    ),
    (
        "pencil",
        r#"<path d="M3 13L3.5 10L10.5 3L13 5.5L6 12.5Z"/>"#,
    ),
    (
        "moon",
        r#"<path d="M12.5 9.5A5 5 0 1 1 6.5 3.5A4 4 0 0 0 12.5 9.5Z"/>"#,
    ),
    (
        "moon.zzz",
        r#"<path d="M10.4 9.2A4 4 0 1 1 5.6 4.4A3.4 3.4 0 0 0 10.4 9.2Z"/><path d="M10 2.5H13L10 5.5H13M11.5 7.5H14.5L11.5 10.5H14.5"/>"#,
    ),
    (
        "sun.max",
        r#"<circle cx="8" cy="8" r="2.8"/><path d="M8 1.5V3M8 13V14.5M1.5 8H3M13 8H14.5M3.4 3.4L4.5 4.5M11.5 11.5L12.6 12.6M12.6 3.4L11.5 4.5M4.5 11.5L3.4 12.6"/>"#,
    ),
    (
        "sun",
        r#"<circle cx="8" cy="8" r="3"/><path d="M8 1.5V3.2M8 12.8V14.5M1.5 8H3.2M12.8 8H14.5M3.4 3.4L4.6 4.6M11.4 11.4L12.6 12.6M12.6 3.4L11.4 4.6M4.6 11.4L3.4 12.6"/>"#,
    ),
    (
        "link",
        r#"<path d="M6.5 9.5L9.5 6.5M7 11L5.5 12.5A2.5 2.5 0 0 1 2 9L3.5 7.5M9 5L10.5 3.5A2.5 2.5 0 0 1 14 7L12.5 8.5"/>"#,
    ),
    (
        "pin",
        r#"<path d="M5.5 2.5H10.5M6 2.5V6.5L4.5 8V9.5H11.5V8L10 6.5V2.5M8 9.5V14"/>"#,
    ),
    (
        "pin.slash",
        r#"<path d="M5.5 2.5H10.5M6 2.5V6.5L4.5 8V9.5H11.5V8L10 6.5V2.5M8 9.5V14M2.5 2.5L13.5 13.5"/>"#,
    ),
    (
        "command",
        r#"<path d="M6 6H10V10H6ZM6 6H4.5A1.5 1.5 0 1 1 6 4.5V6M10 6V4.5A1.5 1.5 0 1 1 11.5 6H10M10 10H11.5A1.5 1.5 0 1 1 10 11.5V10M6 10V11.5A1.5 1.5 0 1 1 4.5 10H6"/>"#,
    ),
    ("bookmark", r#"<path d="M4 2.5H12V13.5L8 10.5L4 13.5Z"/>"#),
    (
        "network",
        r#"<path d="M5.5 2.5H10.5V6.5H5.5ZM2 9.5H6.5V13.5H2ZM9.5 9.5H14V13.5H9.5ZM8 6.5V8M4.25 9.5V8H11.75V9.5"/>"#,
    ),
    (
        "key",
        r#"<circle cx="5" cy="8" r="3"/><path d="M8 8H14M11 8V10.5M14 8V10.5"/>"#,
    ),
    (
        "key.fill",
        r#"<circle cx="5" cy="8" r="3.5" fill="currentColor" stroke="none"/><path d="M8 8H14M11 8V10.5M14 8V10.5"/>"#,
    ),
    (
        "keyboard",
        r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1.5"/><path d="M4 6H4.01M6.5 6H6.51M9.5 6H9.51M12 6H12.01M4 8.5H4.01M6.5 8.5H6.51M9.5 8.5H9.51M12 8.5H12.01M5.5 10.8H10.5"/>"#,
    ),
    (
        "puzzlepiece",
        r#"<path d="M3 13V5.5H5.5A1.5 1.5 0 1 1 8.5 5.5H11V8A1.5 1.5 0 1 1 11 11V13Z"/>"#,
    ),
    (
        "puzzlepiece.extension",
        r#"<path d="M3 13V5.5H5.5A1.5 1.5 0 1 1 8.5 5.5H11V8A1.5 1.5 0 1 1 11 11V13ZM7 7V11M5 9H9"/>"#,
    ),
    (
        "clock",
        r#"<circle cx="8" cy="8" r="6"/><path d="M8 4.5V8L10.5 9.5"/>"#,
    ),
    (
        "clock.arrow.circlepath",
        r#"<path d="M13.5 8A5.5 5.5 0 1 1 11.6 4M11.6 1.5V4H14.1M8 5V8L10.25 9.5"/>"#,
    ),
    (
        "calendar",
        r#"<rect x="2" y="3" width="12" height="11" rx="1.5"/><path d="M2 6.5H14M5.5 1.5V4.5M10.5 1.5V4.5"/>"#,
    ),
    (
        "gearshape",
        r#"<path d="M14.44 7.1L14.44 8.9L12.84 9.25L12.31 10.54L13.19 11.91L11.91 13.19L10.54 12.31L9.25 12.84L8.9 14.44L7.1 14.44L6.75 12.84L5.46 12.31L4.09 13.19L2.81 11.91L3.69 10.54L3.16 9.25L1.56 8.9L1.56 7.1L3.16 6.75L3.69 5.46L2.81 4.09L4.09 2.81L5.46 3.69L6.75 3.16L7.1 1.56L8.9 1.56L9.25 3.16L10.54 3.69L11.91 2.81L13.19 4.09L12.31 5.46L12.84 6.75Z"/><circle cx="8" cy="8" r="2.25"/>"#,
    ),
    ("cursorarrow", r#"<path d="M3 2L13 8.5L8.5 9.5L6.5 14Z"/>"#),
    ("power", r#"<path d="M8 1.5V7.5M4 3.5A6 6 0 1 0 12 3.5"/>"#),
    (
        "hand.raised",
        r#"<path d="M5 8.5V4.5A1.25 1.25 0 0 1 7.5 4.5V7M7.5 6.5V3A1.25 1.25 0 0 1 10 3V6.5M10 6.5V4A1.25 1.25 0 0 1 12.5 4V10"/><path d="M5 8.5L4.3 7.8A1.21 1.21 0 0 0 2.6 9.5V11.5A3 3 0 0 0 5.6 14.5H9A3.5 3.5 0 0 0 12.5 11V10"/>"#,
    ),
    (
        "bell",
        r#"<path d="M8 1.8A4.5 4.5 0 0 0 3.5 6.3V9.5L2 12H14L12.5 9.5V6.3A4.5 4.5 0 0 0 8 1.8ZM6.5 12A1.5 1.5 0 0 0 9.5 12"/>"#,
    ),
    (
        "translate",
        r#"<path d="M1.5 2.5H10.5V9.5H5.5L3 11.5V9.5H1.5Z"/><path d="M6 12.5H8L10 14.5V12.5H12A2 2 0 0 0 14 10.5V6.5A2 2 0 0 0 12 4.5H10.5"/>"#,
    ),
    (
        "video",
        r#"<rect x="1.5" y="4" width="9" height="8" rx="1.5"/><path d="M10.5 7L14.5 4.5V11.5L10.5 9"/>"#,
    ),
    (
        "video.fill",
        r#"<path fill="currentColor" stroke="none" d="M3 4H9A1.5 1.5 0 0 1 10.5 5.5V10.5A1.5 1.5 0 0 1 9 12H3A1.5 1.5 0 0 1 1.5 10.5V5.5A1.5 1.5 0 0 1 3 4ZM10.5 7L14.5 4.5V11.5L10.5 9Z"/>"#,
    ),
    ("speaker", r#"<path d="M2.5 6H5L9 2.5V13.5L5 10H2.5V6Z"/>"#),
    (
        "speaker.slash",
        r#"<path d="M2.5 6H5L9 2.5V13.5L5 10H2.5V6ZM11 5.5L14.5 10.5"/>"#,
    ),
    (
        "speaker.slash.fill",
        r#"<path fill="currentColor" stroke="none" d="M2.5 6H5L9 2.5V13.5L5 10H2.5V6Z"/><path d="M11 5.5L14.5 10.5"/>"#,
    ),
    (
        "speaker.wave.2",
        r#"<path d="M2.5 6H5L9 2.5V13.5L5 10H2.5V6ZM11 5.5A3.5 3.5 0 0 1 11 10.5M12.5 4A5.5 5.5 0 0 1 12.5 12"/>"#,
    ),
    (
        "macwindow",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M1.5 5.5H14.5M3.5 4H3.51M5.5 4H5.51"/>"#,
    ),
    (
        "macwindow.badge.plus",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M1.5 5.5H14.5M8 7.5V11.5M6 9.5H10"/>"#,
    ),
    (
        "macwindow.on.rectangle",
        r#"<path d="M4.5 12.5V13.5H14.5V6.5H13.5"/><rect x="1.5" y="2.5" width="10" height="8" rx="1.5"/>"#,
    ),
    (
        "plus.app",
        r#"<rect x="2" y="2" width="12" height="12" rx="2.5"/><path d="M8 5V11M5 8H11"/>"#,
    ),
    (
        "menubar.rectangle",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path d="M1.5 6H14.5M3.5 4.5H6"/>"#,
    ),
    (
        "rectangle.split.2x1",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path d="M8 3V13"/>"#,
    ),
    (
        "rectangle.split.1x2",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M1.5 8H14.5"/>"#,
    ),
    (
        "rectangle.split.3x1",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path d="M5.83 3V13M10.17 3V13"/>"#,
    ),
    (
        "rectangle.righthalf.inset.filled",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path fill="currentColor" stroke="none" d="M8 3.75H13A0.75 0.75 0 0 1 13.75 4.5V11.5A0.75 0.75 0 0 1 13 12.25H8Z"/>"#,
    ),
    (
        "rectangle.bottomhalf.inset.filled",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path fill="currentColor" stroke="none" d="M2.25 8H13.75V11.5A0.75 0.75 0 0 1 13 12.25H3A0.75 0.75 0 0 1 2.25 11.5Z"/>"#,
    ),
    (
        "rectangle.portrait.and.arrow.right",
        r#"<rect x="2" y="2.5" width="6" height="11" rx="1.5"/><path d="M10 8H14.5M12.5 5.5L14.5 8L12.5 10.5"/>"#,
    ),
    (
        "pip",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><rect x="8" y="7.5" width="4.5" height="3.5" rx="1"/>"#,
    ),
    (
        "pip.exit",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><rect x="8.5" y="7.5" width="4" height="3.5" rx="1"/><path d="M2.5 6H6M4.5 4.5L6 6L4.5 7.5"/>"#,
    ),
    (
        "pip.enter",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><rect x="8" y="7.5" width="4.5" height="3.5" rx="1" fill="currentColor" stroke="none"/><path d="M5.5 5.5L4 4M4 4H6M4 4V6"/>"#,
    ),
    (
        "tv",
        r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1.5"/><path d="M5.5 14H10.5"/>"#,
    ),
    (
        "tv.and.mediabox",
        r#"<rect x="1.5" y="2.5" width="13" height="7" rx="1.5"/><rect x="4.5" y="11.5" width="7" height="2.5" rx="0.8"/><path d="M6.5 9.5H9.5"/>"#,
    ),
    (
        "desktopcomputer",
        r#"<rect x="1.5" y="2.5" width="13" height="9" rx="1.5"/><path d="M5.5 14H10.5M8 11.5V14"/>"#,
    ),
    (
        "macbook.and.iphone",
        r#"<path d="M12 8V4.5A1.5 1.5 0 0 0 10.5 3H3A1.5 1.5 0 0 0 1.5 4.5V10.5A1.5 1.5 0 0 0 3 12H10"/><path d="M1.5 13.5H10"/><rect x="10" y="6" width="4.5" height="8.5" rx="1.2"/>"#,
    ),
    (
        "terminal.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 2.5H13A1.5 1.5 0 0 1 14.5 4V12A1.5 1.5 0 0 1 13 13.5H3A1.5 1.5 0 0 1 1.5 12V4A1.5 1.5 0 0 1 3 2.5ZM4.46 5.04L7.67 8.25L4.46 11.46L3.54 10.54L5.83 8.25L3.54 5.96ZM8 10.35H12V11.65H8Z"/>"#,
    ),
    (
        "person",
        r#"<circle cx="8" cy="5" r="3"/><path d="M2.5 14.5V13.5A4 4 0 0 1 6.5 9.5H9.5A4 4 0 0 1 13.5 13.5V14.5"/>"#,
    ),
    (
        "person.2",
        r#"<circle cx="5.5" cy="5.5" r="2.75"/><path d="M1.5 13.5V12.5A3.5 3.5 0 0 1 5 9H6.5A3.5 3.5 0 0 1 10 12.5V13.5"/><circle cx="11.5" cy="5" r="2"/><path d="M11 9A3.25 3.25 0 0 1 14.25 12"/>"#,
    ),
    (
        "person.2.fill",
        r#"<circle cx="5.5" cy="5.5" r="2.75" fill="currentColor" stroke="none"/><circle cx="11.5" cy="5" r="2.25" fill="currentColor" stroke="none"/><path fill="currentColor" stroke="none" d="M1.5 13.5V12.5A3.5 3.5 0 0 1 5 9H6.5A3.5 3.5 0 0 1 10 12.5V13.5Z"/><path fill="currentColor" stroke="none" d="M10 13.5V11.25A3.25 3.25 0 0 1 13.25 8H13.5A0.75 0.75 0 0 1 14.25 8.75V12.5A1 1 0 0 1 13.25 13.5Z"/>"#,
    ),
    (
        "person.crop.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><circle cx="8" cy="6.3" r="2.1"/><path d="M3.9 12.2A4.6 4.6 0 0 1 12.1 12.2"/>"#,
    ),
    (
        "person.crop.circle.badge.plus",
        r#"<circle cx="7" cy="7.5" r="5.5"/><circle cx="7" cy="6" r="1.8"/><path d="M3.6 11A3.9 3.9 0 0 1 10.4 11M12.5 10V14M10.5 12H14.5"/>"#,
    ),
    (
        "square.stack",
        r#"<path d="M5.5 4.5V3A1.5 1.5 0 0 1 7 1.5H13A1.5 1.5 0 0 1 14.5 3V9A1.5 1.5 0 0 1 13 10.5H11.5"/><rect x="1.5" y="4.5" width="10" height="10" rx="1.5"/>"#,
    ),
    (
        "square.and.arrow.up",
        r#"<path d="M8 10.5V1.5M5 4.5L8 1.5L11 4.5M5 6.5H3.5V14.5H12.5V6.5H11"/>"#,
    ),
    (
        "square.and.arrow.down",
        r#"<path d="M8 1.5V8.5M5 5.5L8 8.5L11 5.5M5 6.5H3.5V14.5H12.5V6.5H11"/>"#,
    ),
    (
        "plus.square.on.square",
        r#"<rect x="5.5" y="5.5" width="9" height="9" rx="1.5"/><path d="M10.5 1.5H3A1.5 1.5 0 0 0 1.5 3V10.5M10 8V12M8 10H12"/>"#,
    ),
    (
        "archivebox",
        r#"<rect x="1.5" y="2.5" width="13" height="3.5" rx="0.8"/><path d="M3 6V12.5A1 1 0 0 0 4 13.5H12A1 1 0 0 0 13 12.5V6M6.5 9H9.5"/>"#,
    ),
    (
        "tab.move",
        r#"<path d="M1.5 13.5V6A2.5 2.5 0 0 1 4 3.5H12A2.5 2.5 0 0 1 14.5 6V13.5Z"/><path d="M5.5 8.5H10.5M8.5 6.5L10.5 8.5L8.5 10.5"/>"#,
    ),
    ("play", r#"<path d="M4.5 2.5L13 8L4.5 13.5Z"/>"#),
    ("pause", r#"<path d="M5 3V13M11 3V13"/>"#),
    (
        "mic",
        r#"<rect x="5.5" y="1.5" width="5" height="8.5" rx="2.5"/><path d="M3 7.5A5 5 0 0 0 13 7.5M8 12.5V14.5M5.5 14.5H10.5"/>"#,
    ),
    (
        "music.note",
        r#"<path d="M6.5 12.5V2.5L12.5 4.5M6.5 12.5A2 2 0 1 1 4.5 10.6"/>"#,
    ),
    (
        "photo",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><circle cx="5.5" cy="6" r="1.3"/><path d="M1.5 11.5L6 7.5L9 10.5L11.5 8.5L14.5 11.5"/>"#,
    ),
    (
        "sparkles",
        r#"<path d="M7 2.5L8.2 6.8L12.5 8L8.2 9.2L7 13.5L5.8 9.2L1.5 8L5.8 6.8ZM12.5 2.5V6M10.75 4.25H14.25M12.5 10.5V14M10.75 12.25H14.25"/>"#,
    ),
    (
        "wand.and.stars",
        r#"<path d="M2.5 13.5L8.5 7.5M9.5 1.5V5M7.75 3.25H11.25M13 5V8.5M11.25 6.75H14.5M12.5 11V14M11 12.5H14"/>"#,
    ),
    (
        "paintpalette",
        r#"<path d="M8 1.5A6.5 6.5 0 1 0 8 14.5A1.6 1.6 0 0 0 9 11.8A1.5 1.5 0 0 1 10.8 10.3H12.5A2 2 0 0 0 14.5 8.3A6.5 6.5 0 0 0 8 1.5Z"/><path d="M5 5H5.01M8.5 4H8.51M11 6H11.01M4.5 8.5H4.51"/>"#,
    ),
    (
        "eye",
        r#"<path d="M1.5 8C3 5 5.2 3.5 8 3.5C10.8 3.5 13 5 14.5 8C13 11 10.8 12.5 8 12.5C5.2 12.5 3 11 1.5 8Z"/><circle cx="8" cy="8" r="2"/>"#,
    ),
    (
        "eye.slash",
        r#"<path d="M1.5 8C3 5 5.2 3.5 8 3.5C10.8 3.5 13 5 14.5 8C13 11 10.8 12.5 8 12.5C5.2 12.5 3 11 1.5 8ZM2.5 2.5L13.5 13.5"/><circle cx="8" cy="8" r="2"/>"#,
    ),
    (
        "book",
        r#"<path d="M2.5 2.5H6A2 2 0 0 1 8 4.5V13.5A2 2 0 0 0 6 11.5H2.5Z"/><path d="M13.5 2.5H10A2 2 0 0 0 8 4.5V13.5A2 2 0 0 1 10 11.5H13.5Z"/>"#,
    ),
    (
        "star",
        r#"<path d="M8 2.1L9.53 6.2L13.9 6.38L10.47 9.1L11.64 13.32L8 10.9L4.36 13.32L5.53 9.1L2.1 6.38L6.47 6.2Z"/>"#,
    ),
    (
        "textformat",
        r#"<path d="M1.5 12.5L4.5 4L7.5 12.5M2.6 9.5H6.4"/><circle cx="11.5" cy="9.5" r="2.5"/><path d="M14 7V12.5"/>"#,
    ),
    (
        "text.magnifyingglass",
        r#"<circle cx="6.5" cy="6.5" r="5"/><path d="M10.5 10.5L14.5 14.5M4 5.5H9M4 8H7"/>"#,
    ),
    (
        "plus.magnifyingglass",
        r#"<circle cx="6.5" cy="6.5" r="5"/><path d="M10.5 10.5L14.5 14.5M6.5 4V9M4 6.5H9"/>"#,
    ),
    (
        "slider.horizontal.3",
        r#"<path d="M1.5 4H5.5M9.5 4H14.5M1.5 8H9.5M1.5 12H3.5M7.5 12H14.5"/><circle cx="7.5" cy="4" r="1.8"/><circle cx="11.5" cy="8" r="1.8"/><circle cx="5.5" cy="12" r="1.8"/>"#,
    ),
    (
        "list.bullet",
        r#"<path d="M6 4H14.5M6 8H14.5M6 12H14.5M2.5 4H2.51M2.5 8H2.51M2.5 12H2.51"/>"#,
    ),
    (
        "eyeglasses",
        r#"<circle cx="4.5" cy="9.5" r="2.8"/><circle cx="11.5" cy="9.5" r="2.8"/><path d="M7.3 9A1.5 1.5 0 0 1 8.7 9M1.9 8.6L1.5 4.5M14.1 8.6L14.5 4.5"/>"#,
    ),
    (
        "hammer",
        r#"<path d="M7 2.5H11.5L13.5 4.5V7L11.5 8.5L7 4ZM9.5 7L2.5 14"/>"#,
    ),
    (
        "airplane",
        r#"<path fill="currentColor" stroke="none" d="M8 1.5C8.6 1.5 9 2 9 2.7V6L14.5 9.2V10.8L9 9.3V12.3L10.6 13.5V14.5L8 13.8L5.4 14.5V13.5L7 12.3V9.3L1.5 10.8V9.2L7 6V2.7C7 2 7.4 1.5 8 1.5Z"/>"#,
    ),
    (
        "app.badge",
        r#"<rect x="1.5" y="3.5" width="10" height="10" rx="2"/><circle cx="12.5" cy="3.5" r="1.6" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "bookmark.fill",
        r#"<path fill="currentColor" stroke="none" d="M4.5 2H11.5A1 1 0 0 1 12.5 3V14L8 10.8L3.5 14V3A1 1 0 0 1 4.5 2Z"/>"#,
    ),
    (
        "puzzlepiece.fill",
        r#"<path fill="currentColor" stroke="none" d="M3 5.5H6V5A2 2 0 0 1 10 5V5.5H13V8.5H12.5A2 2 0 0 0 12.5 12.5H13V14.5H3Z"/>"#,
    ),
    (
        "alarm",
        r#"<circle cx="8" cy="9" r="5"/><path d="M8 6.3V9L9.8 10.2M2 4.2L4.3 2M14 4.2L11.7 2M4.6 13.2L3.4 14.6M11.4 13.2L12.6 14.6"/>"#,
    ),
    (
        "ant",
        r#"<ellipse cx="8" cy="3.6" rx="1.5" ry="1.4"/><ellipse cx="8" cy="7.2" rx="1.2" ry="1.5"/><ellipse cx="8" cy="11.9" rx="2.1" ry="2.6"/><path d="M7.1 2.5L5.6 1.2M8.9 2.5L10.4 1.2M6.8 6.8L3.6 5.4M9.2 6.8L12.4 5.4M6.8 7.9L3 9.4M9.2 7.9L13 9.4M6.2 10.2L3.4 13M9.8 10.2L12.6 13"/>"#,
    ),
    (
        "arrow.triangle.swap",
        r#"<path d="M2.5 5H12.5M10 2.5L12.5 5L10 7.5M13.5 11H3.5M6 8.5L3.5 11L6 13.5"/>"#,
    ),
    (
        "backward.end.fill",
        r#"<path fill="currentColor" stroke="none" d="M2.5 3H4.5V13H2.5ZM13.5 3V13L5 8Z"/>"#,
    ),
    (
        "forward.end.fill",
        r#"<path fill="currentColor" stroke="none" d="M13.5 3H11.5V13H13.5ZM2.5 3V13L11 8Z"/>"#,
    ),
    (
        "bag",
        r#"<path d="M3 5.5H13L12.5 14H3.5ZM5.5 5.5V4.5A2.5 2.5 0 0 1 10.5 4.5V5.5"/>"#,
    ),
    (
        "banknote.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1 4H15V12H1ZM8 6A2 2 0 1 0 8 10A2 2 0 1 0 8 6Z"/>"#,
    ),
    (
        "beach.umbrella.fill",
        r#"<path fill="currentColor" stroke="none" d="M1.5 8A6.5 6 0 0 1 14.5 8Z"/><path d="M8 8V13A1.5 1.5 0 0 1 5 13"/>"#,
    ),
    (
        "bell.fill",
        r#"<path fill="currentColor" stroke="none" d="M8 1.3A4.8 4.8 0 0 0 3.2 6.1V9.3L1.6 12.2H14.4L12.8 9.3V6.1A4.8 4.8 0 0 0 8 1.3Z"/><path d="M6.5 13.4A1.5 1.5 0 0 0 9.5 13.4"/>"#,
    ),
    (
        "bicycle",
        r#"<circle cx="3.8" cy="10.5" r="2.8"/><circle cx="12.2" cy="10.5" r="2.8"/><path d="M3.8 10.5L6.2 5.5L8.5 10.5H3.8M6.2 5.5H11L12.2 10.5M8.5 10.5L11 5.5L10.5 3.5H12M5 4H7"/>"#,
    ),
    ("bolt", r#"<path d="M9 1.5L3.5 9H7.5L7 14.5L12.5 7H8.5Z"/>"#),
    (
        "bolt.fill",
        r#"<path fill="currentColor" stroke="none" d="M9.3 1L3 9.5H7.2L6.7 15L13 6.5H8.8Z"/>"#,
    ),
    (
        "book.closed.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 1.5H13V14.5H3ZM5 1.5H5.8V14.5H5Z"/>"#,
    ),
    (
        "brain",
        r#"<path d="M8 3.2V13M8 3.5A2.5 2.5 0 0 0 3.5 4.5A2.5 2.5 0 0 0 2.5 8.5A2.5 2.5 0 0 0 4.5 12.5A2.2 2.2 0 0 0 8 13M8 3.5A2.5 2.5 0 0 1 12.5 4.5A2.5 2.5 0 0 1 13.5 8.5A2.5 2.5 0 0 1 11.5 12.5A2.2 2.2 0 0 1 8 13M5 7H6.5M11 7H9.5M5.5 10H7M10.5 10H9"/>"#,
    ),
    (
        "briefcase",
        r#"<rect x="1.5" y="4.5" width="13" height="9" rx="1.5"/><path d="M5.5 4.5V3A1 1 0 0 1 6.5 2H9.5A1 1 0 0 1 10.5 3V4.5M1.5 8.5H14.5"/>"#,
    ),
    (
        "briefcase.fill",
        r#"<path fill="currentColor" stroke="none" d="M3 4.5H13A1.5 1.5 0 0 1 14.5 6V12A1.5 1.5 0 0 1 13 13.5H3A1.5 1.5 0 0 1 1.5 12V6A1.5 1.5 0 0 1 3 4.5Z"/><path d="M5.5 4.5V3A1 1 0 0 1 6.5 2H9.5A1 1 0 0 1 10.5 3V4.5"/>"#,
    ),
    (
        "bubble.left",
        r#"<path d="M3.3 11.1A6.5 5 0 1 1 5.8 12.2L2.5 14Z"/>"#,
    ),
    (
        "bubble.left.and.bubble.right.fill",
        r#"<path fill="currentColor" stroke="none" d="M3.11 8.18A4.5 3.5 0 1 1 5.22 8.95L1.5 10Z"/><path fill="currentColor" stroke="none" d="M13.07 13.1A4 3 0 1 0 11.19 13.75L14.6 14.8Z"/>"#,
    ),
    (
        "building.2.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M2 14.5V2H9V14.5ZM9.8 14.5V6H14V14.5ZM3.5 3.5H5V5H3.5ZM6 3.5H7.5V5H6ZM3.5 6.5H5V8H3.5ZM6 6.5H7.5V8H6ZM3.5 9.5H5V11H3.5ZM6 9.5H7.5V11H6ZM11 7.5H12.8V9H11ZM11 10.5H12.8V12H11Z"/>"#,
    ),
    (
        "camera",
        r#"<path d="M1.5 5.5A1 1 0 0 1 2.5 4.5H4.8L6 2.8H10L11.2 4.5H13.5A1 1 0 0 1 14.5 5.5V12.5A1 1 0 0 1 13.5 13.5H2.5A1 1 0 0 1 1.5 12.5Z"/><circle cx="8" cy="8.8" r="2.5"/>"#,
    ),
    (
        "camera.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1 5.5A1.2 1.2 0 0 1 2.2 4.3H4.6L5.8 2.5H10.2L11.4 4.3H13.8A1.2 1.2 0 0 1 15 5.5V12.8A1.2 1.2 0 0 1 13.8 14H2.2A1.2 1.2 0 0 1 1 12.8ZM8 6A2.8 2.8 0 1 0 8 11.6A2.8 2.8 0 1 0 8 6Z"/>"#,
    ),
    (
        "car",
        r#"<path d="M2 11V8.5L3.5 4.5H12.5L14 8.5V11ZM2 8.5H14M3 11V13H5V11M11 11V13H13V11M4.5 9.8H4.51M11.5 9.8H11.51"/>"#,
    ),
    (
        "cart",
        r#"<path d="M1 2H3L4.8 10.5H12.5L14 4.5H3.6"/><circle cx="5.5" cy="13" r="1.2"/><circle cx="11.5" cy="13" r="1.2"/>"#,
    ),
    (
        "cart.fill",
        r#"<path fill="currentColor" stroke="none" d="M3.6 4.5H14L12.5 10.5H4.8Z"/><path d="M1 2H3L4.8 10.5"/><circle cx="5.5" cy="13" r="1.4" fill="currentColor" stroke="none"/><circle cx="11.5" cy="13" r="1.4" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "character.cursor.ibeam",
        r#"<path d="M1.5 12.5L5 3.5L8.5 12.5M2.7 9.5H7.3M12 3V13M10.5 2.5H13.5M10.5 13.5H13.5"/>"#,
    ),
    (
        "chart.bar",
        r#"<path d="M2 14H14M3.5 14V9H5.5V14M7 14V4H9V14M10.5 14V7H12.5V14"/>"#,
    ),
    (
        "chart.line.uptrend.xyaxis",
        r#"<path d="M2 2V14H14M4.5 10.5L7.5 7.5L9.5 9.5L13.5 5"/>"#,
    ),
    (
        "checklist",
        r#"<path d="M2 4L3.2 5.2L5.5 2.8M2 9.5L3.2 10.7L5.5 8.3M8 4H14M8 9.5H14M8 13.5H14M3 13.5H3.01"/>"#,
    ),
    (
        "chevron.left.forwardslash.chevron.right",
        r#"<path d="M5 4L1.5 8L5 12M11 4L14.5 8L11 12M9.5 2.5L6.5 13.5"/>"#,
    ),
    (
        "cloud",
        r#"<path d="M4.5 12.5A3 3 0 0 1 4.2 6.5A4.2 4.2 0 0 1 11.6 6.4A3.1 3.1 0 0 1 11.5 12.5Z"/>"#,
    ),
    (
        "creditcard",
        r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1.5"/><path d="M1.5 6.5H14.5M3.5 10H6.5"/>"#,
    ),
    (
        "creditcard.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M2.5 3H13.5A1.5 1.5 0 0 1 15 4.5V11.5A1.5 1.5 0 0 1 13.5 13H2.5A1.5 1.5 0 0 1 1 11.5V4.5A1.5 1.5 0 0 1 2.5 3ZM1 5.6V7.2H15V5.6ZM3 9.6H6.5V10.8H3Z"/>"#,
    ),
    (
        "cup.and.saucer",
        r#"<path d="M3 4.5H11V8A4 4 0 0 1 3 8ZM11 5.5H12A1.75 1.75 0 0 1 12 9H10.8M1.5 13.8H13.5"/>"#,
    ),
    (
        "cup.and.saucer.fill",
        r#"<path fill="currentColor" stroke="none" d="M2.5 4H11.5V8A4.5 4.5 0 0 1 2.5 8Z"/><path d="M11.5 5.5H12.2A1.75 1.75 0 0 1 12.2 9H11M1.5 14.3H13.5"/>"#,
    ),
    (
        "doc.text.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 1H9.8L13 4.2V15H3ZM5 7H11V8.2H5ZM5 9.8H11V11H5ZM5 12.4H9V13.6H5Z"/>"#,
    ),
    (
        "dollarsign.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M10 5.8C9.6 5.2 8.9 4.9 8 4.9C6.8 4.9 6 5.5 6 6.4C6 8.3 10 7.5 10 9.6C10 10.5 9.1 11.1 8 11.1C7 11.1 6.3 10.7 5.9 10M8 3.8V4.9M8 11.1V12.2"/>"#,
    ),
    (
        "envelope",
        r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1.5"/><path d="M2 4.5L8 9L14 4.5"/>"#,
    ),
    (
        "envelope.fill",
        r#"<path fill="currentColor" stroke="none" d="M2.5 3H13.5A1.5 1.5 0 0 1 15 4.5V4.8L8 9.6L1 4.8V4.5A1.5 1.5 0 0 1 2.5 3ZM1 6.6L8 11.4L15 6.6V11.5A1.5 1.5 0 0 1 13.5 13H2.5A1.5 1.5 0 0 1 1 11.5Z"/>"#,
    ),
    (
        "face.smiling",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5.8 6.3V6.31M10.2 6.3V6.31M5 9.5A3.4 3.4 0 0 0 11 9.5"/>"#,
    ),
    (
        "figure.run",
        r#"<circle cx="9.8" cy="2.5" r="1.3"/><path d="M4.5 6L7.5 4.5L10 6.5L12 8M7.5 4.5L6.5 9L9 11L8.5 14.5M6.5 9L4.5 12H2.5"/>"#,
    ),
    (
        "film",
        r#"<rect x="1.5" y="2" width="13" height="12" rx="1.5"/><path d="M4.5 2V14M11.5 2V14M1.5 5H4.5M1.5 8H4.5M1.5 11H4.5M11.5 5H14.5M11.5 8H14.5M11.5 11H14.5"/>"#,
    ),
    (
        "film.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M2.5 1.5H13.5A1.5 1.5 0 0 1 15 3V13A1.5 1.5 0 0 1 13.5 14.5H2.5A1.5 1.5 0 0 1 1 13V3A1.5 1.5 0 0 1 2.5 1.5ZM2.3 3.2H3.7V4.6H2.3ZM2.3 7.3H3.7V8.7H2.3ZM2.3 11.4H3.7V12.8H2.3ZM12.3 3.2H13.7V4.6H12.3ZM12.3 7.3H13.7V8.7H12.3ZM12.3 11.4H13.7V12.8H12.3ZM4.6 1.5H5.2V14.5H4.6ZM10.8 1.5H11.4V14.5H10.8Z"/>"#,
    ),
    (
        "flag",
        r#"<path d="M3 14.5V2M3 2.5H12L10.5 5.5L12 8.5H3"/>"#,
    ),
    (
        "flame",
        r#"<path d="M8 14.5A4.5 4.5 0 0 1 3.5 10C3.5 6.5 7 5.5 7 1.5C9.5 3 12.5 6 12.5 10A4.5 4.5 0 0 1 8 14.5ZM8 14.5A2 2 0 0 1 6 12.5C6 11 7.5 10.5 7.8 9C9 10 10 11 10 12.5A2 2 0 0 1 8 14.5Z"/>"#,
    ),
    (
        "flame.fill",
        r#"<path fill="currentColor" stroke="none" d="M8 15A5 5 0 0 1 3 10C3 6.3 6.8 5.2 6.8 1C9.6 2.6 13 5.8 13 10A5 5 0 0 1 8 15Z"/>"#,
    ),
    (
        "flask.fill",
        r#"<path fill="currentColor" stroke="none" d="M6 1.5H10V2.8H9.4V6L14 13.2A1.2 1.2 0 0 1 13 15H3A1.2 1.2 0 0 1 2 13.2L6.6 6V2.8H6Z"/>"#,
    ),
    (
        "fork.knife",
        r#"<path d="M3 1.5V5.5A1.75 1.75 0 0 0 6.5 5.5V1.5M4.75 1.5V14.5M11.5 14.5V1.5C10 2.5 9.5 4.5 9.5 6.5V9H11.5"/>"#,
    ),
    (
        "gamecontroller",
        r#"<path d="M4.5 4H11.5A3.5 3.5 0 0 1 14.9 8.3L14.3 11.3A1.8 1.8 0 0 1 11.2 12.1L10 10.5H6L4.8 12.1A1.8 1.8 0 0 1 1.7 11.3L1.1 8.3A3.5 3.5 0 0 1 4.5 4Z"/><path d="M4.5 6.5V8.5M3.5 7.5H5.5M10.5 7.5H10.51M12 6.5H12.01"/>"#,
    ),
    (
        "gamecontroller.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M4.5 3.5H11.5A3.8 3.8 0 0 1 15.2 8.2L14.6 11.4A2 2 0 0 1 11.1 12.6L9.9 11H6.1L4.9 12.6A2 2 0 0 1 1.4 11.4L0.8 8.2A3.8 3.8 0 0 1 4.5 3.5ZM4 6H5V7H6V8H5V9H4V8H3V7H4ZM10 7.6A0.6 0.6 0 1 0 11.2 7.6A0.6 0.6 0 1 0 10 7.6ZM11.4 6.4A0.6 0.6 0 1 0 12.6 6.4A0.6 0.6 0 1 0 11.4 6.4Z"/>"#,
    ),
    (
        "gear",
        r#"<path d="M14.44 7.1L14.44 8.9L12.84 9.25L12.31 10.54L13.19 11.91L11.91 13.19L10.54 12.31L9.25 12.84L8.9 14.44L7.1 14.44L6.75 12.84L5.46 12.31L4.09 13.19L2.81 11.91L3.69 10.54L3.16 9.25L1.56 8.9L1.56 7.1L3.16 6.75L3.69 5.46L2.81 4.09L4.09 2.81L5.46 3.69L6.75 3.16L7.1 1.56L8.9 1.56L9.25 3.16L10.54 3.69L11.91 2.81L13.19 4.09L12.31 5.46L12.84 6.75Z"/><circle cx="8" cy="8" r="2.25"/>"#,
    ),
    (
        "gearshape.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M14.44 7.1L14.44 8.9L12.84 9.25L12.31 10.54L13.19 11.91L11.91 13.19L10.54 12.31L9.25 12.84L8.9 14.44L7.1 14.44L6.75 12.84L5.46 12.31L4.09 13.19L2.81 11.91L3.69 10.54L3.16 9.25L1.56 8.9L1.56 7.1L3.16 6.75L3.69 5.46L2.81 4.09L4.09 2.81L5.46 3.69L6.75 3.16L7.1 1.56L8.9 1.56L9.25 3.16L10.54 3.69L11.91 2.81L13.19 4.09L12.31 5.46L12.84 6.75ZM8 5.75A2.25 2.25 0 1 0 8 10.25A2.25 2.25 0 1 0 8 5.75Z"/>"#,
    ),
    (
        "gift",
        r#"<rect x="1.5" y="5" width="13" height="3" rx="0.5"/><path d="M2.5 8V14H13.5V8M8 5V14M8 5C6.5 2.5 4 2.5 4.3 4C4.5 5 6.5 5 8 5C9.5 2.5 12 2.5 11.7 4C11.5 5 9.5 5 8 5"/>"#,
    ),
    (
        "gift.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 5.2H14.5V8.2H1.5ZM2.5 9H13.5V14.5H2.5ZM7.3 5.2H8.7V14.5H7.3Z"/><path d="M8 4.5C6.5 2 4 2 4.3 3.5C4.5 4.5 6.5 4.5 8 4.5C9.5 2 12 2 11.7 3.5C11.5 4.5 9.5 4.5 8 4.5"/>"#,
    ),
    (
        "gobackward.15",
        r#"<path d="M8 3A5.8 5.8 0 1 1 3.9 4.7M9.6 1.4L8 3L9.6 4.6"/><path stroke-width="0.9" d="M5.4 7.1L6.4 6.4V11M10.2 6.4H8.3L8.1 8.4C8.4 8.2 8.7 8.1 9 8.1C9.8 8.1 10.3 8.7 10.3 9.5C10.3 10.3 9.7 10.9 8.9 10.9C8.4 10.9 8 10.7 7.8 10.4"/>"#,
    ),
    (
        "goforward.15",
        r#"<path d="M8 3A5.8 5.8 0 1 0 12.1 4.7M6.4 1.4L8 3L6.4 4.6"/><path stroke-width="0.9" d="M5.4 7.1L6.4 6.4V11M10.2 6.4H8.3L8.1 8.4C8.4 8.2 8.7 8.1 9 8.1C9.8 8.1 10.3 8.7 10.3 9.5C10.3 10.3 9.7 10.9 8.9 10.9C8.4 10.9 8 10.7 7.8 10.4"/>"#,
    ),
    (
        "graduationcap",
        r#"<path d="M8 3L15 6.5L8 10L1 6.5Z"/><path d="M4 8V11.5C5.5 13 10.5 13 12 11.5V8M14 7V11"/>"#,
    ),
    (
        "graduationcap.fill",
        r#"<path fill="currentColor" stroke="none" d="M8 2.5L15.5 6.5L8 10.5L0.5 6.5Z"/><path fill="currentColor" stroke="none" d="M3.8 8.6L8 10.9L12.2 8.6V11.6C10.6 13.3 5.4 13.3 3.8 11.6Z"/><path d="M14 7V11"/>"#,
    ),
    (
        "hammer.fill",
        r#"<path fill="currentColor" stroke="none" d="M6.5 1.8H11.7L14 4.1V7.2L11.8 8.9L6.5 3.6Z"/><path stroke-width="2" d="M9.5 6.8L2.5 13.8"/>"#,
    ),
    (
        "headphones",
        r#"<path d="M2.5 11V8.5A5.5 5.5 0 0 1 13.5 8.5V11"/><rect x="1.5" y="9.5" width="3" height="5" rx="1"/><rect x="11.5" y="9.5" width="3" height="5" rx="1"/>"#,
    ),
    (
        "heart",
        r#"<path d="M8 13.5L2.6 8.2A3.4 3.4 0 0 1 8 4.2A3.4 3.4 0 0 1 13.4 8.2Z"/>"#,
    ),
    (
        "heart.fill",
        r#"<path fill="currentColor" stroke="none" d="M8 14.2L2.1 8.5A3.7 3.7 0 0 1 8 4A3.7 3.7 0 0 1 13.9 8.5Z"/>"#,
    ),
    (
        "house",
        r#"<path d="M1.5 8L8 2L14.5 8M3.5 6.5V14H6.5V10H9.5V14H12.5V6.5"/>"#,
    ),
    (
        "house.fill",
        r#"<path fill="currentColor" stroke="none" d="M8 1.3L15 7.8L14 8.9L13 8V14.5H9.8V10.5H6.2V14.5H3V8L2 8.9L1 7.8Z"/>"#,
    ),
    (
        "keyboard.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M2.5 3H13.5A1.5 1.5 0 0 1 15 4.5V11.5A1.5 1.5 0 0 1 13.5 13H2.5A1.5 1.5 0 0 1 1 11.5V4.5A1.5 1.5 0 0 1 2.5 3ZM3 5H4.5V6.5H3ZM5.75 5H7.25V6.5H5.75ZM8.75 5H10.25V6.5H8.75ZM11.5 5H13V6.5H11.5ZM3 7.75H4.5V9.25H3ZM5.75 7.75H7.25V9.25H5.75ZM8.75 7.75H10.25V9.25H8.75ZM11.5 7.75H13V9.25H11.5ZM4.5 10.4H11.5V11.4H4.5Z"/>"#,
    ),
    (
        "laptopcomputer",
        r#"<rect x="3" y="3" width="10" height="7.5" rx="1"/><path d="M1 13H15"/>"#,
    ),
    (
        "leaf",
        r#"<path d="M3 13C3 6 7 2.5 14 2.5C14 9.5 10 13 3 13ZM3 13L9 7"/>"#,
    ),
    (
        "leaf.fill",
        r#"<path fill="currentColor" stroke="none" d="M3 13C3 6 7 2.5 14 2.5C14 9.5 10 13 3 13Z"/><path d="M1.8 14.2L4.5 11.5"/>"#,
    ),
    (
        "lightbulb",
        r#"<path d="M6 11.5C6 9.8 3.5 8.8 3.5 6A4.5 4.5 0 0 1 12.5 6C12.5 8.8 10 9.8 10 11.5ZM6 13.5H10"/>"#,
    ),
    (
        "lightbulb.fill",
        r#"<path fill="currentColor" stroke="none" d="M5.6 11.5C5.6 9.8 3 8.8 3 6A5 5 0 0 1 13 6C13 8.8 10.4 9.8 10.4 11.5Z"/><path d="M6 13.6H10"/>"#,
    ),
    (
        "map",
        r#"<path d="M1.5 4L5.5 2.5L10.5 4L14.5 2.5V12L10.5 13.5L5.5 12L1.5 13.5ZM5.5 2.5V12M10.5 4V13.5"/>"#,
    ),
    (
        "map.fill",
        r#"<path fill="currentColor" stroke="none" d="M1 3.7L5 2.2V11.8L1 13.3ZM5.8 2.3L10.2 3.7V13.3L5.8 11.9ZM11 3.6L15 2.2V11.8L11 13.3Z"/>"#,
    ),
    (
        "minus.square",
        r#"<rect x="2" y="2" width="12" height="12" rx="2.5"/><path d="M5 8H11"/>"#,
    ),
    (
        "xmark.square",
        r#"<rect x="2" y="2" width="12" height="12" rx="2.5"/><path d="M5.5 5.5L10.5 10.5M10.5 5.5L5.5 10.5"/>"#,
    ),
    (
        "moon.stars.fill",
        r#"<path fill="currentColor" stroke="none" d="M11 9.5A5 5 0 1 1 5 3.5A4 4 0 0 0 11 9.5ZM12.00 1.20L12.57 2.93L14.30 3.50L12.57 4.07L12.00 5.80L11.43 4.07L9.70 3.50L11.43 2.93ZM14.00 6.60L14.35 7.65L15.40 8.00L14.35 8.35L14.00 9.40L13.65 8.35L12.60 8.00L13.65 7.65Z"/>"#,
    ),
    (
        "moon.fill",
        r#"<path fill="currentColor" stroke="none" d="M13 9.7A5.5 5.5 0 1 1 6.3 3A4.4 4.4 0 0 0 13 9.7Z"/>"#,
    ),
    (
        "mountain.2.fill",
        r#"<path fill="currentColor" stroke="none" d="M0.5 13.5L5.5 4L9 10.5L10.5 8L15.5 13.5Z"/>"#,
    ),
    (
        "newspaper",
        r#"<path d="M3.5 2.5H14.5V12A1.5 1.5 0 0 1 13 13.5H3A1.5 1.5 0 0 1 1.5 12V6.5H3.5M3.5 2.5V12A1.5 1.5 0 0 1 3 13.5M6 5.5H12M6 8H12M6 10.5H10"/>"#,
    ),
    (
        "newspaper.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 2H15V12.5A1.5 1.5 0 0 1 13.5 14H2.5A1.5 1.5 0 0 1 1 12.5V6H3ZM5.5 4.8H12.5V6H5.5ZM5.5 7.4H12.5V8.6H5.5ZM5.5 10H10V11.2H5.5Z"/>"#,
    ),
    (
        "nosign",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M3.4 3.4L12.6 12.6"/>"#,
    ),
    (
        "paintbrush",
        r#"<path d="M14 2L7.8 9.6L6.4 8.2ZM6.4 8.2C4.6 8.2 3.6 9.6 3.6 11C3.6 12.4 2.6 13.4 1.5 13.6C3 14.6 5.2 14.6 6.6 13.5C7.8 12.6 8.2 11 7.8 9.6"/>"#,
    ),
    (
        "paintpalette.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M8 1.5A6.5 6.5 0 0 0 8 14.5C9 14.5 9.5 13.8 9.5 13C9.5 12 8.8 11.5 8.8 10.8C8.8 10 9.5 9.5 10.3 9.5H12C13.4 9.5 14.5 8.4 14.5 7C14.5 3.9 11.6 1.5 8 1.5ZM4.5 7A1 1 0 1 0 4.5 9A1 1 0 1 0 4.5 7ZM6 3.8A1 1 0 1 0 6 5.8A1 1 0 1 0 6 3.8ZM9.5 3.5A1 1 0 1 0 9.5 5.5A1 1 0 1 0 9.5 3.5ZM12 5.2A1 1 0 1 0 12 7.2A1 1 0 1 0 12 5.2Z"/>"#,
    ),
    (
        "paperclip",
        r#"<path d="M12 7.5L7 12.5A3 3 0 0 1 2.8 8.2L8.5 2.5A2 2 0 0 1 11.4 5.4L6 10.8A1 1 0 0 1 4.6 9.4L9.5 4.5"/>"#,
    ),
    (
        "pause.fill",
        r#"<path fill="currentColor" stroke="none" d="M3.5 2.5H6.5V13.5H3.5ZM9.5 2.5H12.5V13.5H9.5Z"/>"#,
    ),
    (
        "play.fill",
        r#"<path fill="currentColor" stroke="none" d="M4 2.2L13.5 8L4 13.8Z"/>"#,
    ),
    (
        "pawprint",
        r#"<ellipse cx="3.6" cy="7" rx="1.3" ry="1.7"/><ellipse cx="6.3" cy="3.4" rx="1.3" ry="1.7"/><ellipse cx="9.7" cy="3.4" rx="1.3" ry="1.7"/><ellipse cx="12.4" cy="7" rx="1.3" ry="1.7"/><path d="M8 8C5.8 8 4.5 10.5 4.5 12.2C4.5 13.6 6.2 14 8 13.5C9.8 14 11.5 13.6 11.5 12.2C11.5 10.5 10.2 8 8 8Z"/>"#,
    ),
    (
        "pawprint.fill",
        r#"<g fill="currentColor" stroke="none"><ellipse cx="3.4" cy="7" rx="1.6" ry="2"/><ellipse cx="6.2" cy="3.2" rx="1.6" ry="2"/><ellipse cx="9.8" cy="3.2" rx="1.6" ry="2"/><ellipse cx="12.6" cy="7" rx="1.6" ry="2"/><path d="M8 7.6C5.5 7.6 4 10.4 4 12.3C4 14 6 14.5 8 14C10 14.5 12 14 12 12.3C12 10.4 10.5 7.6 8 7.6Z"/></g>"#,
    ),
    (
        "person.fill",
        r#"<circle cx="8" cy="5" r="3.2" fill="currentColor" stroke="none"/><path fill="currentColor" stroke="none" d="M2.2 14.5V13.6A4.2 4.2 0 0 1 6.4 9.4H9.6A4.2 4.2 0 0 1 13.8 13.6V14.5Z"/>"#,
    ),
    (
        "phone",
        r#"<path d="M4.5 1.8L6.5 4.8L5 6.5C5.8 8.3 7.7 10.2 9.5 11L11.2 9.5L14.2 11.5L13 13.8C12.6 14.4 11.8 14.6 11 14.3C6.8 12.8 3.2 9.2 1.7 5C1.4 4.2 1.6 3.4 2.2 3Z"/>"#,
    ),
    (
        "play.rectangle",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="2"/><path fill="currentColor" stroke="none" d="M6.5 5.5L10.5 8L6.5 10.5Z"/>"#,
    ),
    (
        "play.rectangle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 2.5H13A2 2 0 0 1 15 4.5V11.5A2 2 0 0 1 13 13.5H3A2 2 0 0 1 1 11.5V4.5A2 2 0 0 1 3 2.5ZM6.5 5.5V10.5L10.5 8Z"/>"#,
    ),
    (
        "record.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><circle cx="8" cy="8" r="3" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "rectangle.inset.filled",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="2"/><rect x="4" y="5" width="8" height="6" rx="0.8" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "safari",
        r#"<circle cx="8" cy="8" r="6.5"/><path fill="currentColor" stroke="none" d="M11.2 4.8L9 9L7 7Z"/><path d="M4.8 11.2L7 7L9 9Z"/>"#,
    ),
    (
        "scissors",
        r#"<circle cx="4" cy="4" r="2"/><circle cx="4" cy="12" r="2"/><path d="M5.6 5.2L14 12M5.6 10.8L14 4"/>"#,
    ),
    (
        "server.rack",
        r#"<rect x="2" y="2" width="12" height="5" rx="1"/><rect x="2" y="9" width="12" height="5" rx="1"/><path d="M4.5 4.5H4.51M4.5 11.5H4.51M7 4.5H11.5M7 11.5H11.5"/>"#,
    ),
    (
        "shield.lefthalf.filled",
        r#"<path d="M8 1.5L13.5 3.5V7.5C13.5 11 11.5 13.5 8 14.5C4.5 13.5 2.5 11 2.5 7.5V3.5Z"/><path fill="currentColor" stroke="none" d="M8 1.5V14.5C4.5 13.5 2.5 11 2.5 7.5V3.5Z"/>"#,
    ),
    (
        "shippingbox",
        r#"<path d="M8 1.5L14 4.5V11.5L8 14.5L2 11.5V4.5ZM2 4.5L8 7.5L14 4.5M8 7.5V14.5M5 3L11 6"/>"#,
    ),
    (
        "snowflake",
        r#"<path d="M8 1.5V14.5M2.4 4.75L13.6 11.25M2.4 11.25L13.6 4.75M6.5 2.3L8 3.6L9.5 2.3M6.5 13.7L8 12.4L9.5 13.7"/>"#,
    ),
    (
        "speaker.wave.2.fill",
        r#"<path fill="currentColor" stroke="none" d="M2 5.5H4.8L9 2V14L4.8 10.5H2Z"/><path d="M11 5.5A3.5 3.5 0 0 1 11 10.5M12.8 3.8A5.8 5.8 0 0 1 12.8 12.2"/>"#,
    ),
    (
        "sportscourt",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1"/><circle cx="8" cy="8" r="2"/><path d="M8 3V13M1.5 5.5H3.5V10.5H1.5M14.5 5.5H12.5V10.5H14.5"/>"#,
    ),
    (
        "sportscourt.fill",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1"/><path fill="currentColor" fill-rule="evenodd" stroke="none" d="M3 4.5H7.3V11.5H3ZM8.7 4.5H13V11.5H8.7ZM7.3 6.2A1.8 1.8 0 0 0 7.3 9.8ZM8.7 6.2A1.8 1.8 0 0 1 8.7 9.8Z"/>"#,
    ),
    (
        "square.grid.2x2",
        r#"<rect x="2" y="2" width="5" height="5" rx="1"/><rect x="9" y="2" width="5" height="5" rx="1"/><rect x="2" y="9" width="5" height="5" rx="1"/><rect x="9" y="9" width="5" height="5" rx="1"/>"#,
    ),
    (
        "square.on.square",
        r#"<path d="M5 2.5H12A1.5 1.5 0 0 1 13.5 4V11"/><rect x="2.5" y="5" width="8.5" height="8.5" rx="1.5"/>"#,
    ),
    (
        "square.on.square.fill",
        r#"<path d="M5 2.5H12A1.5 1.5 0 0 1 13.5 4V11"/><rect x="2" y="5" width="9.5" height="9.5" rx="1.5" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "star.fill",
        r#"<path fill="currentColor" stroke="none" d="M8.00 1.70L9.70 6.25L14.56 6.47L10.76 9.50L12.06 14.18L8.00 11.50L3.94 14.18L5.24 9.50L1.44 6.47L6.30 6.25Z"/>"#,
    ),
    (
        "star.square.on.square",
        r#"<path d="M5 2.5H12A1.5 1.5 0 0 1 13.5 4V11"/><rect x="2.5" y="5" width="8.5" height="8.5" rx="1.5"/><path fill="currentColor" stroke="none" d="M6.75 6.80L7.40 8.51L9.22 8.60L7.80 9.74L8.28 11.50L6.75 10.50L5.22 11.50L5.70 9.74L4.28 8.60L6.10 8.51Z"/>"#,
    ),
    (
        "stethoscope",
        r#"<path d="M3 1.5V5.5A3 3 0 0 0 9 5.5V1.5M6 8.5V10.5A3.5 3.5 0 0 0 13 10.5V9"/><circle cx="13" cy="7.5" r="1.5"/>"#,
    ),
    (
        "sun.max.fill",
        r#"<circle cx="8" cy="8" r="3.2" fill="currentColor" stroke="none"/><path d="M8 1.5V3M8 13V14.5M1.5 8H3M13 8H14.5M3.4 3.4L4.5 4.5M11.5 11.5L12.6 12.6M12.6 3.4L11.5 4.5M4.5 11.5L3.4 12.6"/>"#,
    ),
    (
        "tag",
        r#"<path d="M1.5 2.5V7.5L8.5 14.5L14.5 8.5L7.5 1.5H2.5A1 1 0 0 0 1.5 2.5Z"/><path d="M4.75 4.75H4.76"/>"#,
    ),
    (
        "target",
        r#"<circle cx="8" cy="8" r="6.5"/><circle cx="8" cy="8" r="3.8"/><circle cx="8" cy="8" r="1.2" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "testtube.2",
        r#"<path d="M3 1.5H7M4 1.5V12A1 1 0 0 0 6 12V1.5M9 1.5H13M10 1.5V12A1 1 0 0 0 12 12V1.5M4 8H6M10 6H12"/>"#,
    ),
    (
        "text.cursor",
        r#"<path d="M8 3.5V12.5M5.5 2H6.5A1.5 1.5 0 0 1 8 3.5A1.5 1.5 0 0 1 9.5 2H10.5M5.5 14H6.5A1.5 1.5 0 0 0 8 12.5A1.5 1.5 0 0 0 9.5 14H10.5"/>"#,
    ),
    (
        "tree",
        r#"<path d="M8 1.5L12.5 7H10L13.5 11.5H2.5L6 7H3.5ZM8 11.5V14.5"/>"#,
    ),
    (
        "trophy",
        r#"<path d="M4.5 2H11.5V6A3.5 3.5 0 0 1 4.5 6ZM4.5 3.5H2.5V4.5A2.5 2.5 0 0 0 4.7 7M11.5 3.5H13.5V4.5A2.5 2.5 0 0 1 11.3 7M8 9.5V12M5 14H11L10.5 12H5.5Z"/>"#,
    ),
    (
        "wand.and.rays",
        r#"<path d="M2 14L9.5 6.5M11.5 1V2.2M11.5 6.8V8M15 4.5H13.8M9.2 4.5H8M13.9 2.1L13.1 2.9M13.9 6.9L13.1 6.1M9.1 2.1L9.9 2.9"/>"#,
    ),
    (
        "wrench.and.screwdriver",
        r#"<path d="M5.5 5.5L13 13M2 4A2.5 2.5 0 0 0 5.5 5.5A2.5 2.5 0 0 0 4 2M11.5 4.5L3 13M10.5 3.5L12.5 1.5L14.5 3.5L12.5 5.5Z"/>"#,
    ),
    (
        "antenna.radiowaves.left.and.right.slash",
        r#"<path d="M8 6.5V14.5M5.5 4A3.5 3.5 0 0 0 5.5 9M10.5 4A3.5 3.5 0 0 1 10.5 9M3.5 2A6.3 6.3 0 0 0 3.5 11M12.5 2A6.3 6.3 0 0 1 12.5 11M2 2L14 14"/>"#,
    ),
    (
        "dot.radiowaves.left.and.right",
        r#"<circle cx="8" cy="8" r="1.3" fill="currentColor" stroke="none"/><path d="M5.5 5A4 4 0 0 0 5.5 11M10.5 5A4 4 0 0 1 10.5 11M3.3 2.8A7 7 0 0 0 3.3 13.2M12.7 2.8A7 7 0 0 1 12.7 13.2"/>"#,
    ),
    (
        "arrow.down.doc",
        r#"<path d="M3.5 1.5H9.5L12.5 4.5V14.5H3.5V1.5ZM9.5 1.5V4.5H12.5M8 6.5V12M5.8 9.8L8 12L10.2 9.8"/>"#,
    ),
    (
        "arrow.down.to.line",
        r#"<path d="M8 2V10.5M4.5 7L8 10.5L11.5 7M3 13.5H13"/>"#,
    ),
    (
        "arrow.up.forward",
        r#"<path d="M4 12L12 4M5.5 4H12V10.5"/>"#,
    ),
    (
        "arrow.up.forward.square",
        r#"<rect x="2" y="2" width="12" height="12" rx="2.5"/><path d="M5.5 10.5L10.5 5.5M6.5 5.5H10.5V9.5"/>"#,
    ),
    ("arrow.up.left", r#"<path d="M12 12L4 4M4 10.5V4H10.5"/>"#),
    (
        "arrow.up.left.and.arrow.down.right",
        r#"<path d="M2.5 2.5L6.5 6.5M2.5 6.5V2.5H6.5M13.5 13.5L9.5 9.5M13.5 9.5V13.5H9.5"/>"#,
    ),
    (
        "arrow.uturn.backward.circle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM4 6.5L7 4V9ZM7 5.8H9.2A2.7 2.7 0 0 1 9.2 11.2H6.5V9.9H9.2A1.4 1.4 0 0 0 9.2 7.1H7Z"/>"#,
    ),
    (
        "cable.connector",
        r#"<path d="M5.5 1.5V4M10.5 1.5V4M3.5 4H12.5V7.5A4.5 4.5 0 0 1 3.5 7.5ZM8 12V14.5"/>"#,
    ),
    (
        "checkmark.seal.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M8.00 1.00L9.50 2.40L11.50 1.94L12.10 3.90L14.06 4.50L13.60 6.50L15.00 8.00L13.60 9.50L14.06 11.50L12.10 12.10L11.50 14.06L9.50 13.60L8.00 15.00L6.50 13.60L4.50 14.06L3.90 12.10L1.94 11.50L2.40 9.50L1.00 8.00L2.40 6.50L1.94 4.50L3.90 3.90L4.50 1.94L6.50 2.40ZM4.6 8.1L5.7 7L7.2 8.5L10.4 5.3L11.5 6.4L7.2 10.7Z"/>"#,
    ),
    (
        "checkmark.shield.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M8 1L14 3.2V7.5C14 11.3 11.8 14 8 15C4.2 14 2 11.3 2 7.5V3.2ZM4.6 8.1L5.7 7L7.2 8.5L10.4 5.3L11.5 6.4L7.2 10.7Z"/>"#,
    ),
    (
        "chevron.right.2",
        r#"<path d="M3.5 3.5L8 8L3.5 12.5M8.5 3.5L13 8L8.5 12.5"/>"#,
    ),
    (
        "clock.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM7.4 4H8.6V7.7L10.9 9.1L10.3 10.1L7.4 8.4Z"/>"#,
    ),
    (
        "doc.on.clipboard",
        r#"<path d="M5.5 2.5H3.5V14.5H12.5V2.5H10.5"/><rect x="5.5" y="1.5" width="5" height="2.5" rx="0.8"/><path d="M5.5 7H10.5M5.5 9.5H10.5M5.5 12H8.5"/>"#,
    ),
    (
        "equal.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5 6.5H11M5 9.5H11"/>"#,
    ),
    (
        "exclamationmark.circle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM7.3 4H8.7V9H7.3ZM7.3 10.5H8.7V11.9H7.3Z"/>"#,
    ),
    (
        "icloud.and.arrow.down",
        r#"<path d="M4.5 11.5A3 3 0 0 1 4.2 5.5A4.2 4.2 0 0 1 11.6 5.4A3.1 3.1 0 0 1 11.5 11.5"/><path d="M8 7.5V14.5M6 12.5L8 14.5L10 12.5"/>"#,
    ),
    (
        "location.fill",
        r#"<path fill="currentColor" stroke="none" d="M14.5 1.5L8.5 14.5L7.3 8.7L1.5 7.5Z"/>"#,
    ),
    (
        "mappin.and.ellipse",
        r#"<circle cx="8" cy="5.5" r="3.5"/><path d="M8 9V12.8"/><ellipse cx="8" cy="12.8" rx="5.5" ry="1.7"/>"#,
    ),
    (
        "mic.fill",
        r#"<rect x="5.5" y="1.5" width="5" height="8.5" rx="2.5" fill="currentColor" stroke="none"/><path d="M3.5 7.5A4.5 4.5 0 0 0 12.5 7.5M8 12V14.5M5.5 14.5H10.5"/>"#,
    ),
    (
        "minus.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><path d="M5 8H11"/>"#,
    ),
    (
        "minus.magnifyingglass",
        r#"<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14M5 7H9"/>"#,
    ),
    (
        "person.badge.key",
        r#"<circle cx="6" cy="4.5" r="2.5"/><path d="M1.5 13.5V12.5A3.5 3.5 0 0 1 5 9H7.5"/><circle cx="10.5" cy="10" r="1.8"/><path d="M12.3 10H14.5M13.6 10V11.6"/>"#,
    ),
    (
        "person.crop.circle.badge.clock",
        r#"<path d="M14.4 7A6.5 6.5 0 1 0 7 14.4M3.8 12.2A4.5 4.5 0 0 1 7.5 9.6"/><circle cx="8" cy="6" r="2.2"/><circle cx="12" cy="12" r="3"/><path d="M12 10.5V12H13.2"/>"#,
    ),
    (
        "pin.fill",
        r#"<path fill="currentColor" stroke="none" d="M5.5 1.8H10.5V2.9H10V6.4L11.8 8.2V10H4.2V8.2L6 6.4V2.9H5.5Z"/><path d="M8 10V14.5"/>"#,
    ),
    (
        "play.circle.fill",
        r#"<path fill="currentColor" fill-rule="evenodd" stroke="none" d="M1.5 8A6.5 6.5 0 1 1 14.5 8A6.5 6.5 0 1 1 1.5 8ZM6.3 5V11L11 8Z"/>"#,
    ),
    (
        "rectangle.compress.vertical",
        r#"<path d="M2.5 8H13.5M8 1.5V5.5M6 3.5L8 5.5L10 3.5M8 14.5V10.5M6 12.5L8 10.5L10 12.5"/>"#,
    ),
    (
        "rectangle.leftthird.inset.filled",
        r#"<rect x="1.5" y="2.5" width="13" height="11" rx="2"/><rect x="3.5" y="4.5" width="3" height="7" rx="0.8" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "rectangle.on.rectangle",
        r#"<path d="M4.5 4V3A1 1 0 0 1 5.5 2H13.5A1 1 0 0 1 14.5 3V9A1 1 0 0 1 13.5 10H12"/><rect x="1.5" y="5.5" width="10" height="8" rx="1"/>"#,
    ),
    (
        "rectangle.split.2x1.slash",
        r#"<rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path d="M8 3V13M1.5 1.5L14.5 14.5"/>"#,
    ),
    (
        "rectangle.stack",
        r#"<rect x="1.5" y="6" width="13" height="8" rx="1.5"/><path d="M3 4H13M4.5 2H11.5"/>"#,
    ),
    (
        "square.stack.fill",
        r#"<rect x="2" y="5.5" width="12" height="9" rx="1.5" fill="currentColor" stroke="none"/><path d="M3.5 3.5H12.5M5 1.5H11"/>"#,
    ),
    (
        "stop.circle",
        r#"<circle cx="8" cy="8" r="6.5"/><rect x="5.5" y="5.5" width="5" height="5" rx="0.8" fill="currentColor" stroke="none"/>"#,
    ),
    (
        "text.alignleft",
        r#"<path d="M2 3.5H14M2 6.5H10M2 9.5H14M2 12.5H10"/>"#,
    ),
];

/// Symbol.tsx:8: names pass through the look's icon-name map. This is the identity map until the look port (lib/activeLook.ts `iconName`).
pub fn icon_name(name: &str) -> &str {
    name
}

/// The icon that `build` made for `key`, leaked once so it is `'static` as `rune::icon` needs.
fn cached(key: String, build: impl FnOnce(&'static str) -> Icon) -> &'static Icon {
    static CACHE: OnceLock<Mutex<HashMap<String, &'static Icon>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    cache
        .entry(key.clone())
        .or_insert_with(|| Box::leak(Box::new(build(Box::leak(key.into_boxed_str())))))
}

/// The stroke width in grid units for a weight: regular 1.25, semibold 1.9.
fn stroke_width(w: WeightName) -> f32 {
    (weight(w) / 400.0 * 1.25).clamp(1.0, 2.5)
}

fn glyph(name: &str, w: WeightName) -> Option<&'static Icon> {
    let (_, shapes) = GLYPHS.iter().find(|(n, _)| *n == name)?;
    let stroke = stroke_width(w);
    Some(cached(format!("ria-symbol-{name}-{stroke:.2}"), |key| {
        let body = format!(
            r#"<g fill="none" stroke="currentColor" stroke-width="{stroke:.2}" stroke-linecap="round" stroke-linejoin="round">{shapes}</g>"#
        );
        Icon {
            name: key,
            view: 16.0,
            body: Box::leak(body.into_boxed_str()),
        }
    }))
}

fn warn_once(name: &str) {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    if SEEN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(name.to_owned())
    {
        eprintln!("ria-ui: no glyph for symbol {name:?}; drawing a placeholder");
    }
}

/// Symbol.tsx:8-13: a symbol by name at `size` points in `color`.
pub fn symbol(name: &str, size: f32, w: WeightName, color: Color) -> El {
    match glyph(icon_name(name), w) {
        Some(g) => icon(g, size).color(color),
        None => {
            warn_once(name);
            el().size(size, size)
                .radius(size * 0.2)
                .border(1.0, color.alpha(color.a * 0.5))
                .inert()
        }
    }
}

const SPINNER_LINE: f32 = 1.5;
/// The path of the ring is this far from the edge (`ActivitySpinner.swift:44`).
const SPINNER_INSET: f32 = 1.25;
/// The share of the ring the moving arc covers (`ActivitySpinner.swift:18`).
const SPINNER_ARC: f32 = 0.72;

/// `ActivitySpinner` (native.ts:2): a faint ring with a round-capped arc that turns once in `period::SPINNER` ms.
/// Reduce Motion holds it still: Rune samples a loop at its first pose when motion is reduced (`rune-motion` `looping.rs`, `sample_at`).
pub fn spinner(size: f32) -> El {
    let ring = cached(format!("ria-spinner-{size:.2}"), |key| {
        let r = size / 2.0 - SPINNER_INSET;
        let arc = std::f32::consts::TAU * r * SPINNER_ARC;
        let body = format!(
            r#"<g fill="none" stroke="currentColor" stroke-width="{SPINNER_LINE}"><circle cx="{c}" cy="{c}" r="{r}" stroke-opacity="0.18"/><circle cx="{c}" cy="{c}" r="{r}" stroke-linecap="round" stroke-dasharray="{arc} {rest}"/></g>"#,
            c = size / 2.0,
            rest = std::f32::consts::TAU * r,
        );
        Icon {
            name: key,
            view: size,
            body: Box::leak(body.into_boxed_str()),
        }
    });
    icon(ring, size)
        .color(crate::ui::theme::use_theme().roles.text_secondary)
        .looping(LoopSpec::rotation(
            f64::from(crate::ui::motion::motion::period::SPINNER) / 1000.0,
        ))
}

/// TintedImage.tsx:6-12: `rgba` with every pixel drawn in `tint` and keeping its own alpha, as `tintColor` does.
pub fn tint_rgba(rgba: &[u8], tint: Color) -> Vec<u8> {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b] = [tint.r, tint.g, tint.b].map(byte);
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|px| [r, g, b, byte(f32::from(px[3]) / 255.0 * tint.a)])
        .collect()
}

/// TintedImage.tsx:6-8: a tint that changes is a different image, so a caller that caches the tinted pixels keys the cache with this.
pub fn tinted_image_key(tint: Option<Color>, identity: &str) -> String {
    format!(
        "{identity}\u{0}{}",
        tint.map_or_else(|| "untinted".to_owned(), |c| c.hex())
    )
}

/// TintedImage.tsx:10-12: `source` drawn at its own size, or in `tint` when there is one. Chain `.size(..)` to scale it.
/// shortcut: a tint copies the pixels on every build; upgrade by caching the result by [`tinted_image_key`] in the caller.
pub fn tinted_image(source: &Pixels, tint: Option<Color>) -> El {
    let Some(tint) = tint else {
        return el().pixels(source);
    };
    let tinted = Pixels::new();
    let (w, h) = source.size();
    tinted.set(w, h, tint_rgba(&source.rgba(), tint));
    el().pixels(&tinted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_replaces_colour_and_keeps_alpha() {
        let out = tint_rgba(&[10, 20, 30, 128, 1, 2, 3, 0], Color::WHITE.alpha(0.5));
        assert_eq!(out, [255, 255, 255, 64, 255, 255, 255, 0]);
    }

    #[test]
    fn a_new_tint_is_a_new_key() {
        let rest = tinted_image_key(Some(Color::BLACK), "");
        assert_ne!(rest, tinted_image_key(Some(Color::WHITE), ""));
        assert_ne!(
            tinted_image_key(None, "a.png"),
            tinted_image_key(None, "b.png")
        );
    }

    #[test]
    fn weight_thickens_the_stroke() {
        assert!(stroke_width(WeightName::Semibold) > stroke_width(WeightName::Regular));
    }

    #[test]
    fn every_glyph_name_is_unique() {
        let names: HashSet<_> = GLYPHS.iter().map(|(n, _)| n).collect();
        assert_eq!(names.len(), GLYPHS.len());
    }
}
