// Ported from ardia apps/browser/src/components/toolbar/fieldLoadDrive.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The plates of the field load fill and the driver that shows, moves and finishes it as a page loads.
//!
//! Changes from Ardia: `watchLastingLoad` and `watchPageProgress` are store subscriptions. Rune has none, so
//! [`FieldLoadDrive`] takes the same two events as calls: [`FieldLoadDrive::lasting`] when the load starts or ends
//! to last, and [`FieldLoadDrive::refit`] when the progress moves. `notePageOverlay` is telemetry and is not built.

use crate::ui::primitives::GradientStop;

use super::tokens::FIELD_LOAD;

/// `lined`: the glow squeezed above the bottom line of `FIELD_LOAD.line` points, then the line at full alpha.
pub fn lined(glow: &[GradientStop], height: f32) -> Vec<GradientStop> {
    let line_top = 1.0 - FIELD_LOAD.line / height;
    glow.iter()
        .map(|&(at, alpha)| (at * line_top, alpha))
        .chain([(line_top, 1.0), (1.0, 1.0)])
        .collect()
}

/// `TAIL_GLOW`: the glow up to `FIELD_LOAD.tailCeiling`.
pub fn tail_glow() -> Vec<GradientStop> {
    FIELD_LOAD
        .glow
        .iter()
        .map(|&(at, alpha)| (at, alpha.min(FIELD_LOAD.tail_ceiling)))
        .collect()
}

/// `CAP_GLOW`: the glow above the ceiling of the tail.
pub fn cap_glow() -> Vec<GradientStop> {
    FIELD_LOAD
        .glow
        .iter()
        .map(|&(at, alpha)| (at, alpha - alpha.min(FIELD_LOAD.tail_ceiling)))
        .collect()
}

/// `fadingPast`: full alpha over `body`, then `falloff` spread over the `front` past it.
pub fn fading_past(body: f32, front: f32, falloff: &[f32]) -> Vec<GradientStop> {
    let steps = (falloff.len() - 1) as f32;
    std::iter::once((0.0, 1.0))
        .chain(
            falloff
                .iter()
                .enumerate()
                .map(|(i, &alpha)| ((body + front * i as f32 / steps) / (body + front), alpha)),
        )
        .collect()
}

/// The tail and the cap of the front, scaled down in a narrow field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub tail: f32,
    pub cap: f32,
}

/// `frontOf`.
pub fn front_of(width: f32) -> Front {
    let scale = (width * FIELD_LOAD.front_share_of_field / FIELD_LOAD.tail).min(1.0);
    Front {
        tail: FIELD_LOAD.tail * scale,
        cap: FIELD_LOAD.cap * scale,
    }
}

/// One plate of the fill: its vertical stops, its horizontal fade and how far it reaches past the filled width.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub stops: Vec<GradientStop>,
    pub fade: Vec<GradientStop>,
    pub extra: f32,
}

/// `FieldLoadPlates`.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldLoadPlates {
    pub tail: Plate,
    pub cap: Plate,
    pub comet: Plate,
}

/// `fieldLoadPlates`: the three plates of a field `width` by `height`.
pub fn field_load_plates(width: f32, height: f32) -> FieldLoadPlates {
    let Front { tail, cap } = front_of(width);
    let cap_fade = fading_past(width, cap, &FIELD_LOAD.cap_fade);
    let comet_fade = std::iter::once((0.0, 0.0))
        .chain(cap_fade.iter().skip(1).copied())
        .collect();
    FieldLoadPlates {
        tail: Plate {
            stops: tail_glow(),
            fade: fading_past(width, tail, &FIELD_LOAD.tail_fade),
            extra: tail,
        },
        cap: Plate {
            stops: lined(&cap_glow(), height),
            fade: cap_fade,
            extra: cap,
        },
        comet: Plate {
            stops: lined(&FIELD_LOAD.glow, height),
            fade: comet_fade,
            extra: cap,
        },
    }
}

/// `filledAt`: the filled share of a field at `progress`, at least the floor and never past the room of the tail.
pub fn filled_at(progress: f32, width: f32, tail: f32) -> f32 {
    FIELD_LOAD.floor.max(progress.min(1.0 - tail / width))
}

/// `LoadSink`: what draws the fill.
pub trait LoadSink {
    fn show(&mut self);
    fn progress(&mut self, progress: f32, still: bool);
    fn finish(&mut self, still: bool);
    fn reset(&mut self);
}

/// `driveFieldLoad`: the state of one drive. `still` is Reduce Motion, which lands each step at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldLoadDrive {
    shown: bool,
    stopped: bool,
}

impl FieldLoadDrive {
    /// `refit`: move the fill to `progress` while it shows.
    pub fn refit(&mut self, sink: &mut dyn LoadSink, progress: f32, still: bool) {
        if self.stopped || !self.shown {
            return;
        }
        sink.progress(progress, still);
    }

    /// The lasting-load watch: a load that lasts shows the fill, its end finishes it.
    pub fn lasting(&mut self, sink: &mut dyn LoadSink, lasting: bool, progress: f32, still: bool) {
        if self.stopped {
            return;
        }
        if lasting {
            self.shown = true;
            sink.show();
            self.refit(sink, progress, still);
        } else {
            self.shown = false;
            sink.finish(still);
        }
    }

    /// `stop`: the field unmounts; nothing moves the sink again.
    pub fn stop(&mut self, sink: &mut dyn LoadSink) {
        self.stopped = true;
        sink.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);

    impl LoadSink for Log {
        fn show(&mut self) {
            self.0.push("show".into());
        }
        fn progress(&mut self, progress: f32, still: bool) {
            self.0.push(format!("progress {progress} {still}"));
        }
        fn finish(&mut self, still: bool) {
            self.0.push(format!("finish {still}"));
        }
        fn reset(&mut self) {
            self.0.push("reset".into());
        }
    }

    #[test]
    fn the_drive_shows_moves_finishes_and_stops() {
        let (mut drive, mut sink) = (FieldLoadDrive::default(), Log::default());
        drive.refit(&mut sink, 0.2, false);
        drive.lasting(&mut sink, true, 0.3, false);
        drive.refit(&mut sink, 0.5, true);
        drive.lasting(&mut sink, false, 1.0, false);
        drive.refit(&mut sink, 0.9, false);
        drive.stop(&mut sink);
        drive.lasting(&mut sink, true, 0.1, false);
        assert_eq!(
            sink.0,
            [
                "show",
                "progress 0.3 false",
                "progress 0.5 true",
                "finish false",
                "reset"
            ]
        );
    }

    #[test]
    fn the_fill_keeps_its_floor_and_the_room_of_the_tail() {
        let front = front_of(600.0);
        assert_eq!(
            front,
            Front {
                tail: 120.0,
                cap: 72.0
            }
        );
        assert_eq!(front_of(150.0).tail, 60.0);
        assert_eq!(filled_at(0.0, 600.0, front.tail), 0.1);
        assert_eq!(filled_at(1.0, 600.0, front.tail), 0.8);
        assert_eq!(filled_at(0.5, 600.0, front.tail), 0.5);
    }

    #[test]
    fn the_plates_end_on_the_line_and_fade_past_the_body() {
        let plates = field_load_plates(600.0, 30.0);
        assert_eq!(plates.cap.stops.last(), Some(&(1.0, 1.0)));
        assert_eq!(plates.cap.stops[plates.cap.stops.len() - 2], (0.95, 1.0));
        assert_eq!(plates.tail.fade[0], (0.0, 1.0));
        assert_eq!(plates.tail.fade[1], (600.0 / 720.0, 1.0));
        assert_eq!(plates.tail.fade.last(), Some(&(1.0, 0.0)));
        assert_eq!(plates.comet.fade[0], (0.0, 0.0));
        assert!(plates.tail.stops.iter().all(|&(_, a)| a <= 0.2));
        assert_eq!(cap_glow()[7], (1.0, 0.5));
    }
}
