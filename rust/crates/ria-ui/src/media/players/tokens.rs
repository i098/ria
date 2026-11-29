// Ported from ardia apps/browser/src/components/media/tokens.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The colours and motion of the media surfaces (`components/media/tokens.ts`).
//!
//! Changes from Ardia:
//! - `backgroundRgb` and `fadeStepColor` are not ported: the marquee fades its edges with a Rune clip mask, which needs
//!   no background colour (see `marquee.rs`).

use rune::Color;

use crate::ui::theme::scope::use_theme;

fn hex(value: &str) -> Color {
    rune::color::hex(value).expect("static colour")
}

/// `MediaTokens` (`tokens.ts:4-41`). `rgba(0,0,0,0.85)` is `#000000D9`, and so on.
#[derive(Clone, Copy, Debug)]
pub struct MediaTokens {
    pub label: Color,
    pub secondary: Color,
    pub track: Color,
    pub fill: Color,
    pub hover_fill: Color,
    pub art_placeholder: Color,
    pub border: Color,
    pub share_bar_border: Color,
    pub icon_tile: Color,
    pub picker_selected: Color,
    pub preview_border: Color,
    pub preview_fill: Color,
    /// `theme.panel`.
    pub background: Color,
}

/// The tokens for the light or the dark theme on `background`.
pub fn media_tokens_for(dark: bool, background: Color) -> MediaTokens {
    if dark {
        MediaTokens {
            label: hex("#FFFFFFD9"),
            secondary: hex("#FFFFFF8C"),
            track: hex("#FFFFFF33"),
            fill: hex("#FFFFFF80"),
            hover_fill: hex("#FFFFFFCC"),
            art_placeholder: hex("#FFFFFF14"),
            border: hex("#FFFFFF1A"),
            share_bar_border: hex("#FFFFFF1A"),
            icon_tile: hex("#FFFFFF14"),
            picker_selected: hex("#FFFFFF24"),
            preview_border: hex("#FFFFFF26"),
            preview_fill: hex("#FFFFFF0D"),
            background,
        }
    } else {
        MediaTokens {
            label: hex("#000000D9"),
            secondary: hex("#00000080"),
            track: hex("#0000001A"),
            fill: hex("#00000059"),
            hover_fill: hex("#00000099"),
            art_placeholder: hex("#0000000F"),
            border: hex("#0000001A"),
            share_bar_border: hex("#00000014"),
            icon_tile: hex("#0000000D"),
            picker_selected: hex("#00000014"),
            preview_border: hex("#0000001F"),
            preview_fill: hex("#00000008"),
            background,
        }
    }
}

/// `useMediaTokens` (`tokens.ts:45-50`): the tokens of the theme in scope.
pub fn media_tokens() -> MediaTokens {
    let theme = use_theme();
    media_tokens_for(theme.dark, theme.panel)
}

/// `CAPTURE_DOT_RIM` (`tokens.ts:51`): `rgba(0,0,0,0.25)`.
pub fn capture_dot_rim() -> Color {
    hex("#00000040")
}

/// `ART_HOVER_SCRIM` (`tokens.ts:52`): `rgba(0,0,0,0.5)`.
pub fn art_hover_scrim() -> Color {
    hex("#00000080")
}

/// `mediaMotion` (`tokens.ts:55`), in milliseconds and points per second.
pub mod media_motion {
    use crate::ui::motion::duration;

    pub const SHARE_BAR_SLIDE: f32 = duration::BASE;
    pub const MARQUEE_PAUSE: f32 = 1500.0;
    pub const MARQUEE_SPEED: f32 = 30.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_follow_the_theme() {
        let bg = hex("#202020");
        assert_eq!(media_tokens_for(true, bg).label, hex("#FFFFFFD9"));
        assert_eq!(media_tokens_for(false, bg).label, hex("#000000D9"));
        assert_eq!(media_tokens_for(false, bg).background, bg);
    }
}
