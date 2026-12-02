// Ported from ardia apps/browser/src/components/unread/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Colours, sizes and motion of the unread count and dot (`components/unread/tokens.ts`).
//!
//! Changes from Ardia:
//! - `font.caption`, `font.badge` and `weight.semibold` come from the UI kit (`look.ts`, `themeLook.ts:5-6`). The theme
//!   issue (#218) is not on `main` yet, so this file holds their default values until the kit replaces them.
//! - `springs.bouncy` and `springs.snappy` come from kit motion (`ui/motion.ts:133-136`, #220). They are the same
//!   `Spring::from_response(response, damping)` the kit builds; this file builds them until #220 lands.

use rune::{Color, Spring, SpringPair};

/// One set of unread colours (`DARK` and `LIGHT`, `tokens.ts:4-18`).
#[derive(Clone, Copy, Debug)]
pub struct UnreadColors {
    pub row_fill: Color,
    pub row_ink: Color,
    pub row_dot: Color,
    pub tile_fill: Color,
}

fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("static colour")
}

/// `unreadColors` (`tokens.ts:20`). `rgba(255,255,255,0.16)` is `#FFFFFF29` and `rgba(0,0,0,0.11)` is `#0000001C`.
pub fn unread_colors(dark: bool) -> UnreadColors {
    if dark {
        UnreadColors {
            row_fill: hex("#FFFFFF29"),
            row_ink: hex("#FFFFFFE6"),
            row_dot: hex("#FFFFFFCC"),
            tile_fill: hex("#55555A"),
        }
    } else {
        UnreadColors {
            row_fill: hex("#0000001C"),
            row_ink: hex("#000000CC"),
            row_dot: hex("#000000A6"),
            tile_fill: hex("#D4D4D8"),
        }
    }
}

/// Where a pill sits: in a row, or on a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Row,
    Tile,
}

/// The size of a pill (`UNREAD_PILL`, `tokens.ts:22-25`).
#[derive(Clone, Copy, Debug)]
pub struct Pill {
    pub height: f32,
    pub pad_x: f32,
    pub font_size: f32,
    pub line: f32,
}

/// `UNREAD_PILL[place]`. `font.caption` is 11 and `font.badge` is 9 (`themeLook.ts:5`).
pub fn pill(place: Place) -> Pill {
    match place {
        Place::Row => Pill {
            height: 16.0,
            pad_x: 5.0,
            font_size: 11.0,
            line: 16.0,
        },
        Place::Tile => Pill {
            height: 11.0,
            pad_x: 3.0,
            font_size: 9.0,
            line: 11.0,
        },
    }
}

/// `weight.semibold` (`themeLook.ts:6`).
pub const WEIGHT_SEMIBOLD: f32 = 600.0;
/// `UNREAD_TILE.inset` (`tokens.ts:27`): a count pill's inset from the tile corner.
pub const TILE_INSET: f32 = 2.0;
/// `UNREAD_TILE.dotInset`: a dot's inset from the tile corner.
pub const TILE_DOT_INSET: f32 = 5.5;
/// `UNREAD_DOT` (`tokens.ts:28`).
pub const DOT: f32 = 6.0;
/// `UNREAD_INLINE_GAP` (`tokens.ts:29`).
pub const INLINE_GAP: f32 = 6.0;
/// `unreadMotion.hiddenScale` (`tokens.ts:31`).
pub const HIDDEN_SCALE: f32 = 0.5;

/// `unreadMotion` (`tokens.ts:31`): the pill enters with `springs.bouncy` and leaves with `springs.snappy`.
/// `springs.bouncy` is `{ response: 0.3, damping: 0.6 }` and `springs.snappy` is `{ response: 0.2, damping: 0.9 }`.
pub fn motion() -> SpringPair {
    SpringPair::new(
        Spring::from_response(0.3, 0.6),
        Spring::from_response(0.2, 0.9),
    )
}

/// `capsule(height)` (`ui/tokens.ts:309`).
pub fn capsule(height: f32) -> f32 {
    height / 2.0
}
