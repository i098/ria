// Ported from ardia apps/browser/src/components/toolbar/fieldGlowMotion.mjs at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The calibration data of the field load fill: the sampled curves of `fieldGlowMotion(101)` and the plates of
//! `fieldGlowFixture()` (fieldGlowFixture.mjs), written out once from Ardia at 551d3c13c.
//!
//! Changes from Ardia: the `.mjs` files compute the data from the sources at run time; here it is fixed constants,
//! and the tests check every sample and every plate against Ria's motion table and [`super::super::bar::load_drive`].
//! The show, progress and finish steps share one curve, so they share [`ENTER_SAMPLES`].

/// One timed step of the fill: its motion token, its curve name and `Easing` expression, and the curve sampled at
/// 101 even points.
pub struct StepSamples {
    pub step: &'static str,
    pub duration: f32,
    pub curve: &'static str,
    pub expression: &'static str,
    pub samples: &'static [f32; 101],
}

/// `Easing.out(Easing.cubic)` at 101 points.
pub const ENTER_SAMPLES: [f32; 101] = [
    0.0, 0.029701, 0.058808, 0.087327, 0.115264, 0.142625, 0.169416, 0.195643, 0.221312, 0.246429,
    0.271, 0.295031, 0.318528, 0.341497, 0.363944, 0.385875, 0.407296, 0.428213, 0.448632,
    0.468559, 0.488, 0.506961, 0.525448, 0.543467, 0.561024, 0.578125, 0.594776, 0.610983,
    0.626752, 0.642089, 0.657, 0.671491, 0.685568, 0.699237, 0.712504, 0.725375, 0.737856,
    0.749953, 0.761672, 0.773019, 0.784, 0.794621, 0.804888, 0.814807, 0.824384, 0.833625,
    0.842536, 0.851123, 0.859392, 0.867349, 0.875, 0.882351, 0.889408, 0.896177, 0.902664,
    0.908875, 0.914816, 0.920493, 0.925912, 0.931079, 0.936, 0.940681, 0.945128, 0.949347,
    0.953344, 0.957125, 0.960696, 0.964063, 0.967232, 0.970209, 0.973, 0.975611, 0.978048,
    0.980317, 0.982424, 0.984375, 0.986176, 0.987833, 0.989352, 0.990739, 0.992, 0.993141,
    0.994168, 0.995087, 0.995904, 0.996625, 0.997256, 0.997803, 0.998272, 0.998669, 0.999,
    0.999271, 0.999488, 0.999657, 0.999784, 0.999875, 0.999936, 0.999973, 0.999992, 0.999999, 1.0,
];

/// `Easing.in(Easing.quad)` at 101 points.
pub const EXIT_SAMPLES: [f32; 101] = [
    0.0, 0.0001, 0.0004, 0.0009, 0.0016, 0.0025, 0.0036, 0.0049, 0.0064, 0.0081, 0.01, 0.0121,
    0.0144, 0.0169, 0.0196, 0.0225, 0.0256, 0.0289, 0.0324, 0.0361, 0.04, 0.0441, 0.0484, 0.0529,
    0.0576, 0.0625, 0.0676, 0.0729, 0.0784, 0.0841, 0.09, 0.0961, 0.1024, 0.1089, 0.1156, 0.1225,
    0.1296, 0.1369, 0.1444, 0.1521, 0.16, 0.1681, 0.1764, 0.1849, 0.1936, 0.2025, 0.2116, 0.2209,
    0.2304, 0.2401, 0.25, 0.2601, 0.2704, 0.2809, 0.2916, 0.3025, 0.3136, 0.3249, 0.3364, 0.3481,
    0.36, 0.3721, 0.3844, 0.3969, 0.4096, 0.4225, 0.4356, 0.4489, 0.4624, 0.4761, 0.49, 0.5041,
    0.5184, 0.5329, 0.5476, 0.5625, 0.5776, 0.5929, 0.6084, 0.6241, 0.64, 0.6561, 0.6724, 0.6889,
    0.7056, 0.7225, 0.7396, 0.7569, 0.7744, 0.7921, 0.81, 0.8281, 0.8464, 0.8649, 0.8836, 0.9025,
    0.9216, 0.9409, 0.9604, 0.9801, 1.0,
];

/// `fieldGlowMotion()`: the four timed steps, in the order of `FIELD_GLOW_TIMINGS`.
pub const STEPS: [StepSamples; 4] = [
    StepSamples {
        step: "show",
        duration: 200.0,
        curve: "enter",
        expression: "Easing.out(Easing.cubic)",
        samples: &ENTER_SAMPLES,
    },
    StepSamples {
        step: "progress",
        duration: 250.0,
        curve: "enter",
        expression: "Easing.out(Easing.cubic)",
        samples: &ENTER_SAMPLES,
    },
    StepSamples {
        step: "finish",
        duration: 300.0,
        curve: "enter",
        expression: "Easing.out(Easing.cubic)",
        samples: &ENTER_SAMPLES,
    },
    StepSamples {
        step: "hide",
        duration: 250.0,
        curve: "exit",
        expression: "Easing.in(Easing.quad)",
        samples: &EXIT_SAMPLES,
    },
];

/// `fieldGlowMotion().hold`: the hold between the finish and the hide, in milliseconds.
pub const HOLD: f32 = 200.0;

/// One plate of a fixture case: the colour at each vertical stop, the stops, the horizontal fade and its stops, and
/// the reach past the filled width.
pub struct PlateCase {
    pub colors: &'static [&'static str],
    pub stops: &'static [f32],
    pub fade: &'static [f32],
    pub fade_stops: &'static [f32],
    pub extra: f32,
}

/// One case of `fieldGlowFixture()`: a colour and a field size, its three plates, and the filled share at six
/// progress values (`clampOf`).
pub struct FixtureCase {
    pub color: &'static str,
    pub width: f32,
    pub height: f32,
    pub tail: PlateCase,
    pub cap: PlateCase,
    pub comet: PlateCase,
    pub clamps: [(f32, f32); 6],
}

/// `fieldGlowFixture()`: the dark accent, the neutral grey and the light accent, in a wide, a short and a narrow
/// field.
pub const FIXTURE: [FixtureCase; 3] = [
    FixtureCase {
        color: "#4A77D4",
        width: 400.0,
        height: 30.0,
        tail: PlateCase {
            colors: &[
                "#4A77D414",
                "#4A77D421",
                "#4A77D42B",
                "#4A77D433",
                "#4A77D433",
                "#4A77D433",
                "#4A77D433",
                "#4A77D433",
            ],
            stops: &[0.0, 0.07, 0.45, 0.65, 0.78, 0.87, 0.94, 1.0],
            fade: &[1.0, 1.0, 0.55, 0.38, 0.33, 0.3, 0.0],
            fade_stops: &[
                0.0, 0.7692308, 0.8153846, 0.86153847, 0.9076923, 0.95384616, 1.0,
            ],
            extra: 120.0,
        },
        cap: PlateCase {
            colors: &[
                "#4A77D400",
                "#4A77D400",
                "#4A77D400",
                "#4A77D400",
                "#4A77D414",
                "#4A77D433",
                "#4A77D466",
                "#4A77D47F",
                "#4A77D4FF",
                "#4A77D4FF",
            ],
            stops: &[
                0.0, 0.0665, 0.4275, 0.6175, 0.741, 0.8265, 0.893, 0.95, 0.95, 1.0,
            ],
            fade: &[1.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.84745765, 0.86440676, 0.88135594, 0.89830506, 0.91525424, 0.9322034,
                0.9491525, 0.9661017, 0.9830508, 1.0,
            ],
            extra: 72.0,
        },
        comet: PlateCase {
            colors: &[
                "#4A77D414",
                "#4A77D421",
                "#4A77D42B",
                "#4A77D433",
                "#4A77D447",
                "#4A77D466",
                "#4A77D499",
                "#4A77D4B3",
                "#4A77D4FF",
                "#4A77D4FF",
            ],
            stops: &[
                0.0, 0.0665, 0.4275, 0.6175, 0.741, 0.8265, 0.893, 0.95, 0.95, 1.0,
            ],
            fade: &[0.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.84745765, 0.86440676, 0.88135594, 0.89830506, 0.91525424, 0.9322034,
                0.9491525, 0.9661017, 0.9830508, 1.0,
            ],
            extra: 72.0,
        },
        clamps: [
            (0.0, 0.1),
            (0.05, 0.1),
            (0.3, 0.3),
            (0.7, 0.7),
            (0.95, 0.7),
            (1.0, 0.7),
        ],
    },
    FixtureCase {
        color: "#808080A6",
        width: 120.0,
        height: 22.0,
        tail: PlateCase {
            colors: &[
                "#8080800D",
                "#80808016",
                "#8080801C",
                "#80808021",
                "#80808021",
                "#80808021",
                "#80808021",
                "#80808021",
            ],
            stops: &[0.0, 0.07, 0.45, 0.65, 0.78, 0.87, 0.94, 1.0],
            fade: &[1.0, 1.0, 0.55, 0.38, 0.33, 0.3, 0.0],
            fade_stops: &[
                0.0, 0.71428573, 0.7714286, 0.82857144, 0.8857143, 0.94285715, 1.0,
            ],
            extra: 48.0,
        },
        cap: PlateCase {
            colors: &[
                "#80808000",
                "#80808000",
                "#80808000",
                "#80808000",
                "#8080800D",
                "#80808021",
                "#80808042",
                "#80808053",
                "#808080A6",
                "#808080A6",
            ],
            stops: &[
                0.0, 0.06522727, 0.41931817, 0.60568184, 0.7268182, 0.8106818, 0.8759091,
                0.9318182, 0.9318182, 1.0,
            ],
            fade: &[1.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.8064516, 0.827957, 0.8494624, 0.87096775, 0.8924731, 0.9139785, 0.9354839,
                0.9569892, 0.97849464, 1.0,
            ],
            extra: 28.8,
        },
        comet: PlateCase {
            colors: &[
                "#8080800D",
                "#80808016",
                "#8080801C",
                "#80808021",
                "#8080802E",
                "#80808042",
                "#80808064",
                "#80808074",
                "#808080A6",
                "#808080A6",
            ],
            stops: &[
                0.0, 0.06522727, 0.41931817, 0.60568184, 0.7268182, 0.8106818, 0.8759091,
                0.9318182, 0.9318182, 1.0,
            ],
            fade: &[0.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.8064516, 0.827957, 0.8494624, 0.87096775, 0.8924731, 0.9139785, 0.9354839,
                0.9569892, 0.97849464, 1.0,
            ],
            extra: 28.8,
        },
        clamps: [
            (0.0, 0.1),
            (0.05, 0.1),
            (0.3, 0.3),
            (0.7, 0.6),
            (0.95, 0.6),
            (1.0, 0.6),
        ],
    },
    FixtureCase {
        color: "#6395FC",
        width: 40.0,
        height: 30.0,
        tail: PlateCase {
            colors: &[
                "#6395FC14",
                "#6395FC21",
                "#6395FC2B",
                "#6395FC33",
                "#6395FC33",
                "#6395FC33",
                "#6395FC33",
                "#6395FC33",
            ],
            stops: &[0.0, 0.07, 0.45, 0.65, 0.78, 0.87, 0.94, 1.0],
            fade: &[1.0, 1.0, 0.55, 0.38, 0.33, 0.3, 0.0],
            fade_stops: &[
                0.0, 0.71428573, 0.7714286, 0.82857144, 0.8857143, 0.94285715, 1.0,
            ],
            extra: 16.0,
        },
        cap: PlateCase {
            colors: &[
                "#6395FC00",
                "#6395FC00",
                "#6395FC00",
                "#6395FC00",
                "#6395FC14",
                "#6395FC33",
                "#6395FC66",
                "#6395FC7F",
                "#6395FCFF",
                "#6395FCFF",
            ],
            stops: &[
                0.0, 0.0665, 0.4275, 0.6175, 0.741, 0.8265, 0.893, 0.95, 0.95, 1.0,
            ],
            fade: &[1.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.8064516, 0.827957, 0.8494624, 0.87096775, 0.8924731, 0.9139785, 0.9354839,
                0.9569892, 0.97849464, 1.0,
            ],
            extra: 9.6,
        },
        comet: PlateCase {
            colors: &[
                "#6395FC14",
                "#6395FC21",
                "#6395FC2B",
                "#6395FC33",
                "#6395FC47",
                "#6395FC66",
                "#6395FC99",
                "#6395FCB3",
                "#6395FCFF",
                "#6395FCFF",
            ],
            stops: &[
                0.0, 0.0665, 0.4275, 0.6175, 0.741, 0.8265, 0.893, 0.95, 0.95, 1.0,
            ],
            fade: &[0.0, 1.0, 0.78, 0.59, 0.43, 0.3, 0.19, 0.11, 0.05, 0.01, 0.0],
            fade_stops: &[
                0.0, 0.8064516, 0.827957, 0.8494624, 0.87096775, 0.8924731, 0.9139785, 0.9354839,
                0.9569892, 0.97849464, 1.0,
            ],
            extra: 9.6,
        },
        clamps: [
            (0.0, 0.1),
            (0.05, 0.1),
            (0.3, 0.3),
            (0.7, 0.6),
            (0.95, 0.6),
            (1.0, 0.6),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbar::bar::load_drive::{Plate, field_load_plates, filled_at, front_of};
    use crate::toolbar::bar::tokens::FIELD_LOAD;
    use crate::ui::motion::curve;
    use crate::ui::motion::motion::Ease;

    fn ease(name: &str) -> Ease {
        match name {
            "enter" => curve::ENTER,
            "exit" => curve::EXIT,
            other => panic!("no curve {other}"),
        }
    }

    #[test]
    fn every_sample_lies_on_the_curve_of_its_step_and_on_its_table() {
        let m = &FIELD_LOAD.motion;
        let timings = [&m.show, &m.progress, &m.finish, &m.hide];
        for (step, timing) in STEPS.iter().zip(timings) {
            let e = ease(step.curve);
            assert_eq!(
                (step.duration, e),
                (timing.duration, timing.easing),
                "{}",
                step.step
            );
            let table = e.easing();
            for (i, &sample) in step.samples.iter().enumerate() {
                let t = i as f32 / 100.0;
                assert!((e.eval(t) - sample).abs() < 1e-5, "{} at {t}", step.step);
                assert!(
                    (table.eval(t) - sample).abs() < 1e-3,
                    "{} table at {t}",
                    step.step
                );
            }
        }
        assert_eq!(HOLD, m.hold);
    }

    fn alpha_byte(color: &str) -> f32 {
        (rune::color::hex(color).expect("fixture colour").a * 255.0).round()
    }

    fn assert_plate(case: &FixtureCase, name: &str, want: &PlateCase, got: &Plate) {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let base = rune::color::hex(case.color).expect("fixture colour").a;
        assert_eq!(want.stops.len(), got.stops.len(), "{} {name}", case.color);
        for ((&at, color), &(got_at, alpha)) in want.stops.iter().zip(want.colors).zip(&got.stops) {
            assert!(near(at, got_at), "{} {name} stop {at}", case.color);
            assert!(
                (alpha_byte(color) - (base * alpha * 255.0).round()).abs() <= 1.0,
                "{} {name} {color}",
                case.color
            );
        }
        assert_eq!(
            want.fade.len(),
            got.fade.len(),
            "{} {name} fade",
            case.color
        );
        for ((&at, &alpha), &(got_at, got_alpha)) in
            want.fade_stops.iter().zip(want.fade).zip(&got.fade)
        {
            assert!(
                near(at, got_at) && near(alpha, got_alpha),
                "{} {name} fade {at}",
                case.color
            );
        }
        assert!(near(want.extra, got.extra), "{} {name} extra", case.color);
    }

    #[test]
    fn every_fixture_plate_matches_the_drive() {
        for case in &FIXTURE {
            let plates = field_load_plates(case.width, case.height);
            assert_plate(case, "tail", &case.tail, &plates.tail);
            assert_plate(case, "cap", &case.cap, &plates.cap);
            assert_plate(case, "comet", &case.comet, &plates.comet);
            let tail = front_of(case.width).tail;
            for (progress, filled) in case.clamps {
                let got = filled_at(progress, case.width, tail);
                assert!((got - filled).abs() < 1e-4, "{} at {progress}", case.color);
            }
        }
    }
}
