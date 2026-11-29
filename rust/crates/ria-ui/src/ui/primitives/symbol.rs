// Ported from ardia apps/browser/src/components/ui/Symbol.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `symbol`, the spinner and `tinted_image`.
//!
//! Changes from Ardia:
//! - Ardia draws SF Symbols natively. Ria draws each name as a small SVG `rune::Icon` from [`GLYPHS`].
//!   shortcut: only the names in [`GLYPHS`] are drawn (133 names, 72.4% of the 958 literal symbol uses in the Ardia browser source), and a name outside it draws a placeholder square (logged once);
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
