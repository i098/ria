// Ported from ardia apps/browser/src/components/window/useDockLights.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! Where the traffic lights sit as the dock and the peek move (`useSidebarLights`, `slidingCenter`), with
//! `lightsCenter` and `sidebarLightsCenter` of `state/windows/dockMotion.ts:20-29`.
//!
//! Changes from Ardia:
//! - Ardia moves the lights on every frame of the slide (an `Animated` listener). A Rune view runs on a change of
//!   state, not on a frame of a tween, so the lights move to where the slide ends.
//!   shortcut: the lights jump to the end of the slide; follow the slide when Rune gives a view the frames of a tween.
//! - `snappedToDevicePixels` snaps to the half point of a 2x display.
//! - `useTopStripLights` belongs to the top tab strip (issue #316) and is not here.

use rune::{Chrome, Cx, Titlebar};

use crate::host::STRIP_HEIGHT;

/// The inputs of `slidingCenter` (`SidebarLights`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarLights {
    pub width: f32,
    pub peeking: bool,
    pub fullscreen: bool,
    pub lights: [f32; 2],
    pub right: bool,
    pub peek_left: f32,
    pub peek_top: f32,
}

/// `LightsPlace`: the centre of the lights, and whether it counts from the right edge of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightsPlace {
    pub center: [f32; 2],
    pub right: bool,
}

fn snapped(offset: f32) -> f32 {
    (offset * 2.0).round() / 2.0
}

/// `lightsCenter` (`dockMotion.ts:20-23`).
fn lights_center(offset: f32, down: f32, base: [f32; 2]) -> [f32; 2] {
    [base[0] - snapped(offset), base[1] + down]
}

/// `sidebarLightsCenter` (`dockMotion.ts:25-29`).
fn sidebar_lights_center(
    right: bool,
    width: f32,
    offset: f32,
    down: f32,
    base: [f32; 2],
) -> LightsPlace {
    if !right {
        return LightsPlace {
            center: lights_center(offset, down, base),
            right: false,
        };
    }
    let [x, y] = lights_center(-offset, down, base);
    LightsPlace {
        center: [width - x, y],
        right: true,
    }
}

/// `slidingCenter` (`useDockLights.ts:65-68`): the lights at dock value `dock` and peek slide `slide`.
pub fn sliding_center(o: &SidebarLights, dock: f32, slide: f32) -> LightsPlace {
    let offset = if o.fullscreen {
        0.0
    } else if o.peeking {
        (o.width + 12.0) * (1.0 - slide) - o.peek_left
    } else {
        o.width * (1.0 - dock)
    };
    let down = if o.peeking && !o.fullscreen {
        o.peek_top
    } else {
        0.0
    };
    sidebar_lights_center(o.right && !o.fullscreen, o.width, offset, down, o.lights)
}

/// `setTrafficLightsCenter`: place the close button of the window so the lights centre on `place`. A place that
/// counts from the right of the sidebar counts from the right edge of the window, `window_width` wide.
pub fn set_lights<S>(cx: &mut Cx<S>, place: LightsPlace, window_width: f32) {
    let [x, y] = place.center;
    let x = if place.right { window_width - x } else { x };
    let half = Chrome::TRAFFIC_LIGHT / 2.0;
    cx.set_titlebar(Titlebar::new(STRIP_HEIGHT).traffic_lights(x - half, y - half));
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHTS: [f32; 2] = [25.0, 30.0];

    fn lights(peeking: bool, right: bool) -> SidebarLights {
        SidebarLights {
            width: 200.0,
            peeking,
            fullscreen: false,
            lights: LIGHTS,
            right,
            peek_left: 9.0,
            peek_top: 9.0,
        }
    }

    #[test]
    fn the_lights_ride_the_dock_and_the_peek() {
        let docked = sliding_center(&lights(false, false), 1.0, 0.0);
        assert_eq!(docked.center, LIGHTS);
        let away = sliding_center(&lights(false, false), 0.0, 0.0);
        assert_eq!(away.center, [25.0 - 200.0, 30.0]);
        let peek = sliding_center(&lights(true, false), 0.0, 1.0);
        assert_eq!(peek.center, [34.0, 39.0]);
        let right = sliding_center(&lights(false, true), 1.0, 0.0);
        assert_eq!(
            right,
            LightsPlace {
                center: [175.0, 30.0],
                right: true
            }
        );
        let full = SidebarLights {
            fullscreen: true,
            ..lights(true, true)
        };
        assert_eq!(sliding_center(&full, 0.0, 0.0).center, LIGHTS);
    }
}
