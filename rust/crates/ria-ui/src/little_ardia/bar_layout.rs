// Ported from ardia apps/browser/src/components/littleArdia/barLayout.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The bar of the small window, laid out from the window chrome.
//!
//! Changes from Ardia: an omitted `chrome` is `None`, which takes `WINDOW_CHROME`; the chrome is in `f64`, the
//! layout in Rune's `f32`.

use ria_state::shared::window_chrome::{
    TRAFFIC_LIGHTS_WIDTH, WINDOW_CHROME, WindowChrome, caption_room,
};
use ria_state::shared::window_layout::CARD_INSET;

use super::tokens::{
    NAV_CENTER_PAST_ZOOM, SMALL_BAR_BUTTON, SMALL_BAR_GAP, SMALL_BAR_HEIGHT, SMALL_FIELD_GAP,
    SMALL_FIELD_HEIGHT, SMALL_LIGHTS_CENTER, TRAFFIC_LIGHT_PITCH,
};

/// `LittleArdiaBarLayout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LittleArdiaBarLayout {
    pub height: f32,
    pub nav_left: f32,
    pub nav_pitch: f32,
    pub field_left: f32,
    pub field_top: f32,
    pub button_top: f32,
    pub trailing_room: f32,
    pub controls_right: f32,
}

/// `littleArdiaBarLayout`.
pub fn little_ardia_bar_layout(chrome: Option<&WindowChrome>) -> LittleArdiaBarLayout {
    let chrome = chrome.unwrap_or(&WINDOW_CHROME);
    let height = SMALL_BAR_HEIGHT.max(chrome.title_bar_height as f32);
    let nav_left = if chrome.leading_width != 0.0 {
        SMALL_LIGHTS_CENTER[0] + 2.0 * TRAFFIC_LIGHT_PITCH + NAV_CENTER_PAST_ZOOM
            - SMALL_BAR_BUTTON / 2.0
            + (chrome.leading_width - TRAFFIC_LIGHTS_WIDTH) as f32
    } else {
        CARD_INSET as f32
    };
    let nav_pitch = SMALL_BAR_BUTTON + SMALL_BAR_GAP;
    let trailing_room = caption_room(0.0, Some(0.0), Some(chrome)) as f32;
    LittleArdiaBarLayout {
        height,
        nav_left,
        nav_pitch,
        field_left: nav_left + nav_pitch + SMALL_BAR_BUTTON + SMALL_FIELD_GAP,
        field_top: (height - SMALL_FIELD_HEIGHT) / 2.0,
        button_top: (height - SMALL_BAR_BUTTON) / 2.0,
        trailing_room,
        controls_right: CARD_INSET as f32 + trailing_room,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mac_bar_puts_the_history_buttons_after_the_traffic_lights() {
        let bar = little_ardia_bar_layout(None);
        assert_eq!(bar.height, 38.0);
        // 20 + 2 × 23 + 27 − 14: the back button centres 27 points past the zoom control.
        assert_eq!(bar.nav_left, 79.0);
        assert_eq!(bar.nav_pitch, 30.0);
        assert_eq!(bar.field_left, 143.0);
        assert_eq!((bar.field_top, bar.button_top), (5.0, 5.0));
        assert_eq!((bar.trailing_room, bar.controls_right), (0.0, 9.0));
    }

    #[test]
    fn a_chrome_with_no_leading_room_and_caption_buttons_on_the_right() {
        let chrome = WindowChrome {
            leading_width: 0.0,
            trailing_width: 138.0,
            title_bar_height: 44.0,
            leading_buttons: Vec::new(),
            trailing_buttons: Vec::new(),
        };
        let bar = little_ardia_bar_layout(Some(&chrome));
        assert_eq!(bar.height, 44.0);
        assert_eq!(bar.nav_left, 9.0);
        assert_eq!((bar.field_top, bar.button_top), (8.0, 8.0));
        assert_eq!((bar.trailing_room, bar.controls_right), (138.0, 147.0));
    }
}
