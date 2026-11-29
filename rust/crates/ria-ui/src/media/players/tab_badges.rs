// Ported from ardia apps/browser/src/components/media/TabBadges.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The capture badges on a tab icon (`components/media/TabBadges.tsx`): a large mark with a rectangle glyph while the
//! tab captures or shares the screen, a small ringed dot for camera or microphone, and the separate Peek mark slot.
//!
//! Changes from Ardia:
//! - `PeekMark` belongs to the Peek screen (`components/peek/PeekMark.tsx`), which is not ported yet. The caller
//!   passes the mark it draws, and the badges keep its slot after the capture mark.
//! - A badge is inert, as `pointerEvents="none"`; its label names the capture for a screen reader.

use rune::{El, el};

use super::fixture::MediaTab;
use super::tokens::capture_dot_rim;
use crate::ui::primitives::{dot, symbol};
use crate::ui::theme::look::WeightName;
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::ink;

/// What a tab captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// The tab shares the screen or is shared: the large mark.
    Screen,
    /// The tab uses the camera or the microphone: the small dot.
    Media,
}

/// `CaptureBadge` (`TabBadges.tsx:20-41`): which mark a tab shows, or none without access or sharing.
pub fn capture_of(tab: &MediaTab) -> Option<Capture> {
    if tab.shared || tab.access.is_some_and(|a| a.screen) {
        return Some(Capture::Screen);
    }
    tab.access
        .filter(|a| a.camera || a.microphone)
        .map(|_| Capture::Media)
}

/// The size of the large mark and of the small dot on an icon `size` points wide.
pub fn badge_size(capture: Capture, size: f32) -> f32 {
    match capture {
        Capture::Screen => (size * 0.72).round(),
        Capture::Media => (size * 0.44).round().max(6.0),
    }
}

/// The capture mark of `tab` on an icon `size` points wide, pinned past the icon's bottom right corner.
pub fn capture_badge(tab: &MediaTab, size: f32) -> Option<El> {
    let capture = capture_of(tab)?;
    let theme = use_theme();
    let d = badge_size(capture, size);
    let (mark, out, label) = match capture {
        Capture::Screen => (
            dot(
                d,
                theme.destructive,
                None,
                Some(symbol(
                    "rectangle.inset.filled",
                    d * 0.5,
                    WeightName::Bold,
                    ink::WHITE,
                )),
            ),
            d / 3.0,
            "Sharing screen",
        ),
        Capture::Media => (
            dot(d, theme.destructive, Some((capture_dot_rim(), 1.0)), None),
            d / 4.0,
            "Using camera or microphone",
        ),
    };
    Some(
        el().pin(None, None, Some(-out), Some(-out))
            .inert()
            .label(label)
            .child(mark),
    )
}

/// `TabBadges` (`TabBadges.tsx:11-18`): the capture mark, then the Peek mark slot.
pub fn tab_badges(tab: &MediaTab, size: f32, peek_mark: Option<El>) -> Vec<El> {
    capture_badge(tab, size)
        .into_iter()
        .chain(peek_mark)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::players::fixture::{MediaAccess, media_players_fixture};

    #[test]
    fn screen_capture_wins_and_no_access_shows_nothing() {
        let p = media_players_fixture();
        let mut tab = p.tab("music").unwrap().clone();
        assert_eq!(capture_of(&tab), None);
        tab.access = Some(MediaAccess {
            microphone: true,
            ..Default::default()
        });
        assert_eq!(capture_of(&tab), Some(Capture::Media));
        tab.access = Some(MediaAccess {
            microphone: true,
            screen: true,
            ..Default::default()
        });
        assert_eq!(capture_of(&tab), Some(Capture::Screen));
        tab.access = None;
        tab.shared = true;
        assert_eq!(
            capture_of(&tab),
            Some(Capture::Screen),
            "a shared tab shows the screen mark"
        );
        assert_eq!(badge_size(Capture::Screen, 16.0), 12.0);
        assert_eq!(badge_size(Capture::Media, 16.0), 7.0);
        assert_eq!(
            badge_size(Capture::Media, 8.0),
            6.0,
            "the dot is at least 6 points"
        );
    }
}
