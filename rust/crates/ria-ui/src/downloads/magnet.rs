// Ported from ardia apps/browser/src/components/downloads/Downloads.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DownloadMagnet` (`Downloads.tsx:272-330`, A-275): when a new download arrives, its file icon flies from the
//! middle of the page to the downloads button over 400 ms, fading in and out and shrinking as it lands. It takes
//! no input.
//!
//! Changes from Ardia:
//! - Ardia samples an arc (a sine bump of [`flight::ARC`] points) at five points. Rune moves the icon with two
//!   insertion offsets: the horizontal one on the flight's timing, the vertical one on a spring that settles in
//!   [`RISE`] of it, so the icon rises early and glides in, which draws the arc.
//! - The opacity and scale run as one Rune [`Sequence`] at Ardia's keyframes.

use rune::{Beat, El, Sequence, SpringPair, Transition, el};

use crate::sidebar::kit::geometry::{LIGHTS_CENTER, SIDEBAR_FOOTER_DOWNLOADS};
use crate::ui::floating::timing_spring;

use super::download_view::file_icon;
use super::source::{DownloadAnchor, Flight};
use super::tokens::flight;

/// The default sidebar width (`DEFAULT_SIDEBAR_WIDTH`, `lib/windowLayout.ts`).
pub const SIDEBAR_WIDTH: f32 = 190.0;

/// The share of the flight that the vertical move takes.
const RISE: f32 = 0.55;

/// Ardia's opacity (`[0, 0.1, 0.8, 1]` to `[0, 1, 1, 0]`) and scale (`[0, 0.15, 1]` to `[0.6, 1.1, 0.3]`) over the
/// 400 ms flight, merged into one list of poses.
static BEATS: [Beat; 5] = [
    Beat::new(0.0).opacity(0.0).scale(0.6),
    Beat::new(0.04).opacity(1.0).scale(0.933),
    Beat::new(0.06).opacity(1.0).scale(1.1),
    Beat::new(0.32).opacity(1.0).scale(0.488),
    Beat::new(0.4).opacity(0.0).scale(0.3),
];

/// Where the magnet lands in a window of `size`: the top strip button, the sidebar footer, the sidebar toolbar,
/// or the corner of a closed sidebar (`Downloads.tsx:293-304`).
pub fn target(size: [f32; 2], anchor: DownloadAnchor) -> [f32; 2] {
    let right = anchor.sidebar_right();
    let sidebar_left = if right { size[0] - SIDEBAR_WIDTH } else { 0.0 };
    let footer = SIDEBAR_FOOTER_DOWNLOADS;
    match anchor {
        DownloadAnchor::TopStrip => [size[0] - flight::TOP_STRIP_RIGHT, flight::TOP_STRIP_Y],
        DownloadAnchor::Footer => [
            sidebar_left + footer.left + footer.size / 2.0,
            size[1] - footer.bottom - footer.size / 2.0,
        ],
        DownloadAnchor::SidebarLeft | DownloadAnchor::SidebarRight => [
            sidebar_left + SIDEBAR_WIDTH - flight::SIDEBAR_RIGHT,
            LIGHTS_CENTER[1],
        ],
        DownloadAnchor::Closed => flight::CLOSED,
    }
}

/// Where the magnet starts: the middle of the page, a little above the centre.
pub fn start(size: [f32; 2], anchor: DownloadAnchor) -> [f32; 2] {
    let sidebar = if !anchor.top_strip() && anchor.sidebar_open() {
        SIDEBAR_WIDTH
    } else {
        0.0
    };
    let left = if anchor.sidebar_right() { 0.0 } else { sidebar };
    [
        left + (size[0] - sidebar) / 2.0,
        size[1] * flight::START_SHARE,
    ]
}

/// The magnet of `flight` in a window of `size`, or nothing once it landed. `slow` stretches it for a proof.
pub fn magnet(size: [f32; 2], anchor: DownloadAnchor, flight: Option<&Flight>, slow: bool) -> El {
    let layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
    let Some(flight) = flight else {
        return layer;
    };
    let (from, to) = (start(size, anchor), target(size, anchor));
    let half = flight::ICON / 2.0;
    let ms = flight::FLIGHT as f32 * 1000.0;
    let across = Transition::offset(from[0] - to[0], 0.0)
        .springs(SpringPair::new(timing_spring(ms), timing_spring(ms)));
    let rise = Transition::offset(0.0, from[1] - to[1]).springs(SpringPair::new(
        timing_spring(ms * RISE),
        timing_spring(ms * RISE),
    ));
    let icon = el()
        .size(flight::ICON, flight::ICON)
        .child(file_icon(&flight.path, flight::ICON))
        .sequence(Sequence::new(&BEATS))
        .transition(rise)
        .key(format!("magnet-rise-{}", flight.id));
    let flying = el()
        .pin(Some(to[0] - half), Some(to[1] - half), None, None)
        .size(flight::ICON, flight::ICON)
        .child(icon)
        .transition(across)
        .key(format!("magnet-{}", flight.id));
    layer
        .time_scale(if slow { 0.05 } else { 1.0 })
        .child(flying)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [1000.0, 700.0];

    #[test]
    fn lands_on_the_button_of_each_anchor() {
        assert_eq!(target(SIZE, DownloadAnchor::TopStrip), [975.0, 21.0]);
        assert_eq!(target(SIZE, DownloadAnchor::Closed), [24.0, 24.0]);
        assert_eq!(target(SIZE, DownloadAnchor::SidebarRight)[0], 1000.0 - 24.0);
        let footer = target(SIZE, DownloadAnchor::Footer);
        assert!(footer[1] > SIZE[1] / 2.0 && footer[0] < SIDEBAR_WIDTH);
    }

    #[test]
    fn starts_in_the_middle_of_the_page() {
        assert_eq!(start(SIZE, DownloadAnchor::TopStrip), [500.0, 315.0]);
        assert_eq!(start(SIZE, DownloadAnchor::SidebarLeft), [595.0, 315.0]);
        assert_eq!(start(SIZE, DownloadAnchor::SidebarRight), [405.0, 315.0]);
    }
}
