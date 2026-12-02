// Ported from ardia apps/browser/src/components/omnibox/PanelBox.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The box of the floating panel: its frame in the window, the surface behind it and the clip of its content.
//!
//! Changes from Ardia:
//! - The surface is a built element ([`super::command_panel::panel_surface`]) in the place of the props of a
//!   `Surface`.
//! - `noteCommandBarOpenRelayout` (telemetry) is not ported: [`RelayoutWatch`] reports the one width change and
//!   the panel logs it in a debug build.

use rune::{El, col, el};

use super::command_panel::Frame;

/// `OPEN_SETTLE_MS` (`PanelBox.tsx:7`).
pub const OPEN_SETTLE_MS: f64 = 250.0;

/// The key of the panel box (`testID="ardia-command-panel"`).
pub const KEY: &str = "ardia-command-panel";

/// `PanelBox` (`PanelBox.tsx:9-27`): `content` over `surface`, at `frame`, clipped at `clip_radius`.
pub fn panel_box(frame: Frame, surface: El, clip_radius: Option<f32>, content: El) -> El {
    let mut inner = col().w_full().child(content);
    if let Some(radius) = clip_radius {
        inner = inner.clip_rounded(radius);
    }
    col()
        .key(KEY)
        .absolute(frame.left, frame.top)
        .w(frame.width)
        .child(surface.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        .child(inner)
}

/// `openRelayoutWatch` (`PanelBox.tsx:29-40`): the first layout starts the watch; one width change inside
/// [`OPEN_SETTLE_MS`] is reported once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RelayoutWatch {
    opened_at: Option<f64>,
    width: f32,
    counted: bool,
}

impl RelayoutWatch {
    /// A layout of `width` at `now_ms`: whether it is the relayout to report.
    pub fn layout(&mut self, width: f32, now_ms: f64) -> bool {
        let Some(opened_at) = self.opened_at else {
            self.opened_at = Some(now_ms);
            self.width = width;
            return false;
        };
        if self.counted || now_ms - opened_at > OPEN_SETTLE_MS || width == self.width {
            return false;
        }
        self.counted = true;
        true
    }

    /// Whether the first layout has come.
    pub fn started(&self) -> bool {
        self.opened_at.is_some()
    }
}

/// An empty element, for a panel that draws nothing.
pub fn none() -> El {
    el()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_width_change_inside_the_settle_time_is_reported_once() {
        let mut watch = RelayoutWatch::default();
        assert!(!watch.layout(420.0, 1_000.0));
        assert!(!watch.layout(420.0, 1_050.0));
        assert!(watch.layout(480.0, 1_100.0));
        assert!(!watch.layout(500.0, 1_120.0));
        let mut late = RelayoutWatch::default();
        late.layout(420.0, 0.0);
        assert!(!late.layout(480.0, 300.0));
    }
}
