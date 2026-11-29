// Ported from ardia apps/browser/src/components/profiles/ProfileIndicator.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile indicator of the top tab strip (`ProfileIndicator.tsx:13-100`): the window's profile name in its
//! colour, or a person glyph when the name does not fit, that opens the switch menu.
//!
//! Changes from Ardia:
//! - Rune measures the name directly (`rune::text::measure`), so no hidden layout and no measured-width store.
//! - The glyph is `person`: the kit `GLYPHS` table has no `person.fill`.
//! - Rune's `press_scale` scales the whole glyph button; as in Ardia only the glyph form scales.

use rune::{El, el, row};

use super::{Window, open_profile_item_menu, open_switch_menu, with_switcher};
use crate::host::Host;
use crate::ui::controls::button::{hover_fill, press_scale};
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, font, profile_name_color, radius, use_theme, weight,
};

const PAD: f32 = 9.0;
const HEIGHT: f32 = 34.0;
const MIN_CUT_NAME: f32 = 52.0;
const ICON_WIDTH: f32 = 32.0;

/// What `useIndicator` decides (`ProfileIndicator.tsx:19-32`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndicatorLayout {
    pub shown: bool,
    pub show_name: bool,
    pub width: f32,
}

/// `useIndicator` (`ProfileIndicator.tsx:19-32`): shown when the host lets it, in a private window or with two
/// profiles or more, and with at least 32 points of `room`; the name shows whole, or cut when it has 52 points,
/// else the glyph does.
pub fn indicator_layout(
    room: f32,
    text_width: f32,
    profile_shown: bool,
    incognito: bool,
    profiles: usize,
) -> IndicatorLayout {
    let shown = profile_shown && (incognito || profiles >= 2) && room >= ICON_WIDTH;
    let name_room = room - 2.0 * PAD;
    let show_name = text_width > 0.0 && (text_width <= name_room || name_room >= MIN_CUT_NAME);
    let width = match (shown, show_name) {
        (false, _) => 0.0,
        (true, true) => room.min(text_width + 2.0 * PAD),
        (true, false) => ICON_WIDTH,
    };
    IndicatorLayout {
        shown,
        show_name,
        width,
    }
}

/// The width of a semibold body line of `title`, rounded up (`ProfileIndicator.tsx:53-61`).
fn name_width(title: &str) -> f32 {
    let mut style = font(TypeSize::Body);
    style.weight = weight(WeightName::Semibold);
    rune::text::measure(title, &[], style, None).0.ceil()
}

/// `useProfileIndicatorWidth` (`ProfileIndicator.tsx:34`).
pub fn profile_indicator_width(window: Window, room: f32, profile_shown: bool) -> f32 {
    let (title, incognito, count) = with_switcher(window, |s| {
        (s.indicator_title(), s.incognito, s.profiles.len())
    });
    indicator_layout(room, name_width(&title), profile_shown, incognito, count).width
}

/// `ProfileIndicator` (`ProfileIndicator.tsx:42-98`).
pub fn profile_indicator<S: Host>(window: Window, room: f32, profile_shown: bool) -> El {
    let theme = use_theme();
    let switcher = with_switcher(window, |s| s.clone());
    let title = switcher.indicator_title();
    let incognito = switcher.incognito;
    let text_width = name_width(&title);
    let layout = indicator_layout(
        room,
        text_width,
        profile_shown,
        incognito,
        switcher.profiles.len(),
    );
    if !layout.shown {
        return el();
    }
    let color = match switcher.current_profile() {
        Some(profile) if !incognito => profile_name_color(&profile.look(), theme.dark),
        _ => theme.text_primary,
    };
    let content = if layout.show_name {
        Text::new(title.clone())
            .weight(WeightName::Semibold)
            .color(color)
            .lines(1)
            .build()
            .shrink()
    } else {
        el().size(16.0, 16.0)
            .center()
            .child(symbol("person", 14.0, WeightName::Semibold, color))
    };
    let mut plate = row()
        .key("profile-indicator")
        .h(HEIGHT)
        .w(layout.width)
        .radius(radius(RadiusName::Chrome))
        .items_center()
        .justify_center()
        .px(if layout.show_name { PAD } else { 0.0 })
        .child(content)
        .role("button")
        .label(title)
        .disabled(incognito);
    if incognito {
        return plate;
    }
    let current = switcher.current.clone();
    plate = hover_fill(plate, theme.tab_hover, theme.tab_pressed)
        .help("Switch between profiles")
        .on_press_tx(move |_: &mut S, tx| open_switch_menu::<S>(window, "profile-indicator", tx))
        .on_secondary_press(move |_: &mut S, at, tx| {
            open_profile_item_menu::<S>(window, &current, at, tx)
        });
    press_scale(plate, !layout.show_name, button_motion::ICON_PRESS_SCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indicator_needs_permission_profiles_and_room() {
        assert!(!indicator_layout(200.0, 40.0, false, false, 3).shown);
        assert!(!indicator_layout(200.0, 40.0, true, false, 1).shown);
        assert!(
            indicator_layout(200.0, 40.0, true, true, 1).shown,
            "a private window always shows Incognito"
        );
        assert!(!indicator_layout(31.0, 40.0, true, false, 3).shown);
        assert_eq!(indicator_layout(31.0, 40.0, true, false, 3).width, 0.0);
    }

    #[test]
    fn the_name_shows_whole_cut_or_as_the_glyph() {
        // Fits: the name and its padding.
        assert_eq!(
            indicator_layout(200.0, 40.0, true, false, 2),
            IndicatorLayout {
                shown: true,
                show_name: true,
                width: 58.0
            }
        );
        // Too long, but 52 points of name room: cut to the room.
        assert_eq!(
            indicator_layout(80.0, 300.0, true, false, 2),
            IndicatorLayout {
                shown: true,
                show_name: true,
                width: 80.0
            }
        );
        // Too long with less than 52 points: the glyph.
        assert_eq!(
            indicator_layout(60.0, 300.0, true, false, 2),
            IndicatorLayout {
                shown: true,
                show_name: false,
                width: 32.0
            }
        );
        // A short name still shows in a small room.
        assert!(indicator_layout(40.0, 20.0, true, false, 2).show_name);
    }
}
