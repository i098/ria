// Ported from ardia apps/browser/src/components/window/sidebarDockCheck.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The self-check of the sidebar dock: after the dock opens while the peek is still closing, the peek layer rests at
//! identity (opacity 1, no shift, slide 0, no tween left).
//!
//! Changes from Ardia:
//! - Ardia drives a live window through a toggle and polls the `Animated` values. Here the dock writes its probe on
//!   each view ([`note`]), a debug build asserts a settled docked dock at identity, and the test below runs the same
//!   mid-close cycles on [`Peek`] at each moment of `DOCK_MOMENTS`.
//! - The count of layers that took a plain number (`numericLayers`) has no port: a Rune layer is always plain numbers.

use std::cell::RefCell;

use super::peek::Peek;

/// The opacity and shift of the peek layer (`SidebarDockLayer`), as the view set them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub opacity: f32,
    pub offset: f32,
}

/// `SidebarDockProbe`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub peek: Peek,
    pub open: bool,
    pub moving: bool,
    pub fullscreen: bool,
    pub layer: Layer,
}

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

/// `offIdentity`: why the layer does not rest at identity, or `None` when it does.
pub fn off_identity(probe: &Probe) -> Option<String> {
    let Layer { opacity, offset } = probe.layer;
    let sliding = probe.peek.anim != Peek::default().anim;
    if opacity == 1.0 && offset == 0.0 && probe.peek.slide == 0.0 && !sliding {
        return None;
    }
    let tail = if sliding { ", still animating" } else { "" };
    Some(format!(
        "opacity {opacity}, offset {offset}, slide {}{tail}",
        probe.peek.slide
    ))
}

/// `noteSidebarDock`: keep the probe of the last view; a debug build asserts that a docked, settled dock rests at
/// identity.
pub fn note(probe: Probe) {
    if cfg!(debug_assertions) && probe.open && !probe.moving && !probe.fullscreen {
        let off = off_identity(&probe);
        debug_assert!(off.is_none(), "the peek layer rests off identity: {off:?}");
    }
    PROBE.with(|cell| *cell.borrow_mut() = Some(probe));
}

/// The probe of the last view, if the dock drew.
pub fn last() -> Option<Probe> {
    PROBE.with(|cell| *cell.borrow())
}

#[cfg(test)]
mod tests {
    use super::super::motion::{DockInput, dock_state, peek_on_screen};
    use super::super::sidebar_dock::peek_layer;
    use super::*;

    /// The probe of the view for `peek`; `closing` is the close slide still on screen.
    fn probe(peek: Peek, open: bool, closing: bool) -> Probe {
        let state = dock_state(DockInput {
            open,
            peek_live: peek.live || closing,
            peek_leaving: closing,
            ..DockInput::default()
        });
        let peeking = peek_on_screen(state);
        let (opacity, offset) = peek_layer(peek.slide, peeking, peeking, false, 200.0, 1.0);
        Probe {
            peek,
            open,
            moving: false,
            fullscreen: false,
            layer: Layer { opacity, offset },
        }
    }

    #[test]
    fn docking_mid_close_rests_the_layer_at_identity() {
        // `DOCK_MOMENTS`: each cycle docks at a later point of the closing slide; Rune has the target only, so the
        // moments differ in how many closes ran before the dock opened.
        for closes in 1..=6 {
            let mut peek = Peek::default();
            for _ in 0..closes {
                peek.show(true, false);
                assert!(peek.live && peek.slide == 1.0);
                assert!(peek.hide(false, false, false));
            }
            assert!(off_identity(&probe(peek, false, true)).is_some());
            peek.reset();
            assert_eq!(off_identity(&probe(peek, true, false)), None);
        }
    }
}
