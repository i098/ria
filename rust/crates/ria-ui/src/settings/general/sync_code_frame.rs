// Ported from ardia apps/browser/src/components/settings/panes/syncCodeFrame.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `syncCodeFrame`: the square frame of the sync code in the Connect Another Device sheet.

use rune::{El, el};

use crate::ui::theme::{RadiusName, ink, radius, use_theme};

/// `SYNC_CODE_SIZE` (syncCodeFrame.ts:3).
pub const SYNC_CODE_SIZE: f32 = 176.0;
/// `SYNC_CODE_QUIET` (syncCodeFrame.ts:4): the white margin around the code.
pub const SYNC_CODE_QUIET: f32 = 16.0;
const FRAME_SIZE: f32 = SYNC_CODE_SIZE + SYNC_CODE_QUIET * 2.0;

/// `syncCodeFrame` (syncCodeFrame.ts:8-19): white when the code shows, the group fill before.
pub fn sync_code_frame(shown: bool, child: El) -> El {
    let roles = &use_theme().roles;
    el().size(FRAME_SIZE, FRAME_SIZE)
        .radius(radius(RadiusName::Tile))
        .border(1.0, roles.group_border)
        .fill(if shown { ink::WHITE } else { roles.group_fill })
        .center()
        .child(child)
}
