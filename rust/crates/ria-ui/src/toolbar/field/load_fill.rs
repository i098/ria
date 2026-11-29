// Ported from ardia apps/browser/src/components/toolbar/FieldLoadFill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `FieldLoadFill`: the fill that runs through the address field while a page loads. The tail and the cap move to
//! the progress; when the load ends the comet sweeps to the end, holds, and the fill fades out.
//!
//! Changes from Ardia:
//! - `animatedSink` writes three `Animated.Value`s. Here [`Targets`] is the [`LoadSink`]: the drive of #319
//!   (`FieldLoadDrive`) sets the values the fill glides to, and Rune runs each glide on its element.
//! - The load of a tab is the store's `load_lasting` and `load_progress`: a tab that does not last and has
//!   progress has finished, one with no progress never loaded.
//! - Ria has no native glow host, so `fieldGlowAvailable` is false and this is the fill (see `glow_fill.rs`).

use rune::{Anim, AnimExt, Color, El, el};

use super::state::with_store;
use crate::toolbar::bar::load_drive::{
    FieldLoadDrive, LoadSink, field_load_plates, filled_at, front_of,
};
use crate::toolbar::bar::tokens::{FIELD_LOAD, Timing};
use crate::ui::motion::source::reduce_motion;
use crate::ui::primitives::gradient_fill;

/// The values the fill glides to, and the glide of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Targets {
    /// The opacity of the fill.
    pub opacity: f32,
    /// The filled share of the field, 0 to 1.
    pub filled: f32,
    /// 0 shows the tail and the cap, 1 the comet.
    pub comet: f32,
    pub opacity_anim: Anim,
    pub filled_anim: Anim,
    /// The field width and the tail of its front, for `filledAt`.
    width: f32,
    tail: f32,
}

fn timed(t: &Timing, still: bool) -> Anim {
    if still {
        Anim::INSTANT
    } else {
        Anim::from(t.easing.tween(t.duration))
    }
}

impl Targets {
    /// The fill of a field `width` wide that never showed.
    pub fn hidden(width: f32) -> Targets {
        Targets {
            opacity: 0.0,
            filled: 0.0,
            comet: 0.0,
            opacity_anim: Anim::INSTANT,
            filled_anim: Anim::INSTANT,
            width,
            tail: front_of(width).tail,
        }
    }
}

impl LoadSink for Targets {
    fn show(&mut self) {
        (self.filled, self.comet, self.opacity) = (0.0, 0.0, 1.0);
        self.opacity_anim = Anim::from(
            FIELD_LOAD
                .motion
                .show
                .easing
                .tween(FIELD_LOAD.motion.show.duration),
        );
    }
    fn progress(&mut self, progress: f32, still: bool) {
        if self.width <= 0.0 {
            return;
        }
        self.filled = filled_at(progress, self.width, self.tail);
        self.filled_anim = timed(&FIELD_LOAD.motion.progress, still);
    }
    fn finish(&mut self, still: bool) {
        let m = &FIELD_LOAD.motion;
        (self.filled, self.comet, self.opacity) = (1.0, 1.0, 0.0);
        self.filled_anim = timed(&m.finish, still);
        let sweep = if still { 0.0 } else { m.finish.duration };
        self.opacity_anim =
            Anim::from(m.hide.easing.tween(m.hide.duration)).delay((sweep + m.hold) / 1000.0);
    }
    fn reset(&mut self) {
        self.opacity = 0.0;
        self.opacity_anim = Anim::INSTANT;
    }
}

/// The targets of the load of `tab` in a field `width` wide.
pub fn targets(tab: &str, width: f32) -> Targets {
    let (lasting, progress) = with_store(|s| (s.load_lasting(tab), s.load_progress(tab)));
    let mut out = Targets::hidden(width);
    if lasting || progress > 0.0 {
        let still = reduce_motion() == Some(true);
        let mut drive = FieldLoadDrive::default();
        drive.lasting(&mut out, true, progress, still);
        if !lasting {
            drive.lasting(&mut out, false, progress, still);
        }
    }
    out
}

/// `JsFieldLoadFill` (FieldLoadFill.tsx:60-89): the fill of `tab` over a field `width` by `height` with corner
/// `radius`, in `color` (`loadFillColor`).
pub fn load_fill(tab: &str, color: Color, width: f32, height: f32, radius: f32) -> El {
    let t = targets(tab, width);
    let mut root = el()
        .key(format!("field-load-fill-{tab}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(radius)
        .inert();
    if width <= 0.0 {
        return root;
    }
    let plates = field_load_plates(width, height);
    let comet_anim = t.filled_anim;
    let plate = |key: &str, p: &crate::toolbar::bar::load_drive::Plate| {
        gradient_fill(color, &p.stops, Some(p.fade.as_slice()))
            .key(format!("field-load-{key}-{tab}"))
            .pin(Some(0.0), Some(0.0), None, Some(0.0))
            .w(width + p.extra)
    };
    let body = el()
        .key(format!("field-load-body-{tab}"))
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(width + plates.tail.extra)
        .opacity(t.opacity)
        .opacity_motion(t.opacity_anim)
        .offset(t.filled * width - width, 0.0)
        .offset_motion(t.filled_anim)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .opacity(1.0 - t.comet)
                .opacity_motion(comet_anim)
                .child(plate("tail", &plates.tail))
                .child(plate("cap", &plates.cap)),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .opacity(t.comet)
                .opacity_motion(comet_anim)
                .child(plate("comet", &plates.comet)),
        );
    root = root.child(body);
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lasting_load_shows_the_fill_at_its_progress() {
        let mut t = Targets::hidden(400.0);
        let mut drive = FieldLoadDrive::default();
        drive.lasting(&mut t, true, 0.4, false);
        assert_eq!((t.opacity, t.comet), (1.0, 0.0));
        assert!((t.filled - 0.4).abs() < 1e-6);
        drive.refit(&mut t, 0.02, true);
        assert_eq!(t.filled, FIELD_LOAD.floor);
        assert_eq!(t.filled_anim, Anim::INSTANT);
    }

    #[test]
    fn a_finished_load_sweeps_then_fades_after_the_hold() {
        let mut t = Targets::hidden(400.0);
        let mut drive = FieldLoadDrive::default();
        drive.lasting(&mut t, true, 0.5, false);
        drive.lasting(&mut t, false, 0.5, false);
        assert_eq!((t.opacity, t.filled, t.comet), (0.0, 1.0, 1.0));
        let m = &FIELD_LOAD.motion;
        assert!((t.opacity_anim.delay - (m.finish.duration + m.hold) / 1000.0).abs() < 1e-6);
    }
}
