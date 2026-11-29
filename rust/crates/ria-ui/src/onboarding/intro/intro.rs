// Ported from ardia apps/browser/src/components/onboarding/Intro.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Intro`: the curtain over the window at the start of the onboarding. The app icon springs in, the letters of the
//! wordmark rise one by one, the tagline follows, and the curtain fades while its contents grow; then the flow goes to
//! `source`. Mute and Skip sit in the bottom corners while the Meadow scene does not draw them itself.
//!
//! Changes from Ardia:
//! - The timeline runs on Rune's render clock: each part is a one-shot [`Sequence`] of opacity and scale with the cue
//!   as its delay, so it plays at launch too. The letter and tagline rises are Rune entrance transitions, which play
//!   only when an input mounted the intro (a launch shows them at rest); a 520 ms or 600 ms smooth spring stands for
//!   the timed `curve.enter` rise.
//! - `onDone` is [`poll`]: the host's poll hook advances the flow to `source` when the exit has played (and the live
//!   scene closed, or 600 ms passed). Opened alone by `RIA_OPEN=onboarding-intro`, the intro hands over to the
//!   onboarding overlay.
//! - The Meadow shader, the poster images, `PowerUp` and the intro music are not ported (they are not in this
//!   module). [`IntroSource`] is the placeholder: [`IntroSeed`] supplies the scene (live, poster or fallback; day or
//!   night; the demo spectrum) and records the music's play, mute and fade. Day and night draw as still gradients
//!   sampled from the dawn poster, and the spectrum as a still gradient of `DIA_SPECTRUM`.
//! - The app icon is drawn from shapes in the colours of `assets/app-icon.png`, as Ria has no image of it.
//! - The Meadow tone switches the ink of the wordmark and the tagline; the halo (a text shadow) is not drawn.
//! - Telemetry (`noteIntroShown`, `noteIntroSkipped`, `noteIntroEnded`) and `introStartDelayMs` (a test value) are
//!   not ported.
//! - Under Reduce Motion the exit does not play: the curtain leaves when the flow advances.

use std::cell::RefCell;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use ria_state::onboarding::OnboardingStep;
use rune::{
    Beat, Color, Cx, Easing, El, KeyEvent, Sequence, Spring, SpringPair, Transition, Tx, col, el,
    row, text,
};

use super::copy::{intro_copy, intro_look, intro_mute};
use super::cues::{EXIT, INTRO_CUES, IntroMusicCues, LETTER, TAGLINE, WORDMARK};
use super::keys::{
    TAB_REACHES_UNDER_OVERLAYS, intro_holds_keyboard, is_intro_tab_key, next_intro_stop,
};
use crate::host::Host;
use crate::onboarding::frame::buttons::{CircleButton, secondary_button};
use crate::onboarding::frame::parts::colors;
use crate::onboarding::frame::tokens::{OnboardingColors, onboarding_motion, onboarding_type};
use crate::onboarding::frame::with_flow;
use crate::route::Route;
use crate::ui::motion::css_motion::{SPRING_STEPS, css_spring};
use crate::ui::motion::{curve, reduce_motion, spring, springs};
use crate::ui::theme::{space, use_theme};

/// `PAGE_GONE_LIMIT_MS` (Intro.tsx:33): how long the flow waits for the live scene to close.
const PAGE_GONE_LIMIT: Duration = Duration::from_millis(600);
/// The fade of the music on Skip (Intro.tsx:104).
pub const SKIP_FADE: f32 = 0.35;
/// The keys of the two stops Tab moves between, Mute first.
const STOPS: [&str; 2] = ["intro-mute", "intro-skip"];
/// `DIA_SPECTRUM` (`packages/shaders/src/index.tsx:7`).
const DIA_SPECTRUM: [&str; 6] = [
    "#0358F7", "#5092C7", "#E1E1FE", "#FFD400", "#FA3D1D", "#FD02F5",
];
/// `MEADOW_INK` (`packages/shaders/src/meadowPage/config.ts:3-6`): the ink on a light and on a dark scene.
const MEADOW_INK: (&str, &str) = ("#16130F", "#EFE8DC");

/// The scene the Meadow reports (`MeadowIntroEvent.kind` of the first event).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroScene {
    /// The live page draws the wordmark and the buttons itself.
    Live,
    /// The still poster draws, with the intro's own wordmark and buttons.
    Poster,
    /// The live page failed: the intro draws its own wordmark and buttons.
    Fallback,
}

/// `MeadowIntroEvent` (`packages/shaders/src/index.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroEvent {
    Live,
    Closed,
    Fallback,
    Poster,
    Skip,
    Mute(bool),
}

/// `MeadowTone`: the ink the scene asks for under its sky.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Light,
    Dark,
}

/// What the intro reads from its source: the cue track, the saved mute choice, the music and the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntroSample {
    pub cues: IntroMusicCues,
    pub muted: bool,
    /// Whether the cue track plays.
    pub playing: bool,
    /// The fade of the last stop, in seconds.
    pub fade_out: Option<f32>,
    pub scene: IntroScene,
    /// The Meadow's night variant; `None` follows the theme.
    pub night: Option<bool>,
    /// The web demo's spectrum in place of the Meadow (`isWebDemo`).
    pub demo: bool,
}

/// The intro's store and scene (`state/onboarding/onboarding.ts`: `playIntroMusic`, `stopIntroMusic`,
/// `setIntroMusicMuted`, `saveIntroMusicMuted`, `introMusicMuted`). A store slice replaces [`IntroSeed`].
pub trait IntroSource {
    fn sample(&self) -> IntroSample;
    /// Plays the cue track from its start cue.
    fn play(&mut self, cues: IntroMusicCues, muted: bool);
    /// Fades the cue track out over `fade` seconds.
    fn stop(&mut self, fade: f32);
    /// Mutes or unmutes the track and keeps the choice for the next intro.
    fn set_muted(&mut self, muted: bool);
}

/// The placeholder source: a silent cue track, unmuted, the day poster. `RIA_INTRO_SCENE` picks another sample:
/// `live`, `fallback`, `poster`, `night` (the fallback at night) or `demo`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntroSeed(IntroSample);

impl IntroSeed {
    pub fn new(scene: IntroScene, night: Option<bool>, demo: bool) -> IntroSeed {
        IntroSeed(IntroSample {
            cues: INTRO_CUES,
            muted: false,
            playing: false,
            fade_out: None,
            scene,
            night,
            demo,
        })
    }

    fn from_env() -> IntroSeed {
        match std::env::var("RIA_INTRO_SCENE").as_deref() {
            Ok("live") => IntroSeed::new(IntroScene::Live, None, false),
            Ok("fallback") => IntroSeed::new(IntroScene::Fallback, None, false),
            Ok("night") => IntroSeed::new(IntroScene::Fallback, Some(true), false),
            Ok("demo") => IntroSeed::new(IntroScene::Fallback, None, true),
            _ => IntroSeed::new(IntroScene::Poster, Some(false), false),
        }
    }
}

impl IntroSource for IntroSeed {
    fn sample(&self) -> IntroSample {
        self.0
    }
    fn play(&mut self, cues: IntroMusicCues, muted: bool) {
        self.0 = IntroSample {
            cues,
            muted,
            playing: true,
            fade_out: None,
            ..self.0
        };
    }
    fn stop(&mut self, fade: f32) {
        self.0.playing = false;
        self.0.fade_out = Some(fade);
    }
    fn set_muted(&mut self, muted: bool) {
        self.0.muted = muted;
    }
}

/// One showing of the intro: what `Intro`'s refs and state hold.
#[derive(Clone, Copy, Debug)]
struct Run {
    session: u32,
    started: Instant,
    skipped: Option<Instant>,
    done: bool,
    live: bool,
    /// Whether the live page has not closed yet (`pageGone`).
    page_open: bool,
    tone: Option<Tone>,
}

thread_local! {
    static SOURCE: RefCell<Box<dyn IntroSource>> = RefCell::new(Box::new(IntroSeed::from_env()));
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

/// Replaces the source: the store slice of `state/onboarding` calls it.
pub fn set_source(source: Box<dyn IntroSource>) {
    SOURCE.with_borrow_mut(|s| *s = source);
}

/// Runs `f` on the source of this thread.
pub fn with_source<R>(f: impl FnOnce(&mut dyn IntroSource) -> R) -> R {
    SOURCE.with_borrow_mut(|s| f(s.as_mut()))
}

fn with_run<R>(f: impl FnOnce(&mut Run) -> R) -> Option<R> {
    RUN.with_borrow_mut(|r| r.as_mut().map(f))
}

/// Starts a showing for the flow's `session` once (the mount effect, Intro.tsx:81-97): the music plays from its
/// start cue and the source's scene reports itself.
fn start(session: u32) -> Run {
    let fresh = RUN.with_borrow(|r| r.is_none_or(|r| r.session != session));
    if fresh {
        RUN.set(Some(Run {
            session,
            started: Instant::now(),
            skipped: None,
            done: false,
            live: false,
            page_open: false,
            tone: None,
        }));
        let sample = with_source(|s| {
            let sample = s.sample();
            s.play(sample.cues, sample.muted);
            sample
        });
        on_intro(match sample.scene {
            IntroScene::Live => IntroEvent::Live,
            IntroScene::Poster => IntroEvent::Poster,
            IntroScene::Fallback => IntroEvent::Fallback,
        });
    }
    RUN.with_borrow(|r| r.expect("started above"))
}

/// `onIntro` (Intro.tsx:114-127): an event of the Meadow scene.
pub fn on_intro(event: IntroEvent) {
    match event {
        IntroEvent::Live => {
            with_run(|r| (r.live, r.page_open) = (true, true));
        }
        IntroEvent::Closed => {
            with_run(|r| r.page_open = false);
        }
        IntroEvent::Fallback => {
            with_run(|r| (r.live, r.page_open) = (false, false));
        }
        // Ardia only counts the poster for telemetry.
        IntroEvent::Poster => {}
        IntroEvent::Skip => skip(),
        IntroEvent::Mute(muted) => mute_to(muted),
    }
}

/// `onTone` of the Meadow: the scene asks for light or dark ink.
pub fn on_tone(tone: Tone) {
    with_run(|r| r.tone = Some(tone));
}

/// `skip` (Intro.tsx:99-106): the exit plays over the skip length and the music fades out.
pub fn skip() {
    let now = Instant::now();
    let skipped = with_run(|r| {
        // shortcut: a skip once the natural exit runs is ignored, as the skip curve starts from an opaque curtain;
        // upgrade by sampling the exit's progress if the scene reports skips that late.
        let exiting = now >= r.started + Duration::from_secs_f32(INTRO_CUES.exit);
        if r.skipped.is_some() || r.done || exiting {
            return false;
        }
        r.skipped = Some(now);
        true
    });
    if skipped == Some(true) {
        with_source(|s| s.stop(SKIP_FADE));
    }
}

/// `muteTo` (Intro.tsx:108-112).
pub fn mute_to(muted: bool) {
    with_source(|s| s.set_muted(muted));
}

/// When the exit of `run` has played.
fn exit_end(run: &Run) -> Instant {
    match run.skipped {
        Some(at) => at + Duration::from_secs_f32(onboarding_motion::INTRO_SKIP / 1000.0),
        None => run.started + Duration::from_secs_f32(INTRO_CUES.end),
    }
}

/// `finish` and `onDone` (Intro.tsx:69-74): once the exit has played and the live page closed (or
/// [`PAGE_GONE_LIMIT`] passed), the flow goes to `source`. The host calls this from its poll hook.
pub fn poll<S: Host>(s: &mut S, tx: &mut Tx) -> bool {
    let now = Instant::now();
    let finished = with_run(|r| {
        if r.done {
            return false;
        }
        let end = exit_end(r);
        let due = if r.page_open {
            end + PAGE_GONE_LIMIT
        } else {
            end
        };
        if now < due {
            tx.wake_after(due - now);
            return false;
        }
        r.done = true;
        true
    });
    if finished != Some(true) {
        return false;
    }
    with_flow(|f| f.go_to(OnboardingStep::Source));
    let ui = s.ui_mut();
    if ui.overlays.last() == Some(&Route::OnboardingIntro) {
        ui.dismiss();
        ui.open(Route::Onboarding);
    }
    true
}

const SAMPLES_PER_SECOND: f32 = 60.0;

/// The poses of `pose(progress)` over `seconds`, sampled finely enough that straight lines between them draw the
/// curve.
fn sampled(seconds: f32, pose: impl Fn(f32) -> (f32, f32)) -> Vec<Beat> {
    let n = (seconds * SAMPLES_PER_SECOND).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| {
            let p = i as f32 / n as f32;
            let (opacity, scale) = pose(p);
            Beat::new(f64::from(seconds * p))
                .opacity(opacity)
                .scale(scale)
                .easing(Easing::Linear)
        })
        .collect()
}

/// A fade from 0 to 1 over `seconds` on `curve.enter`.
fn fade_in(seconds: f32) -> Vec<Beat> {
    vec![
        Beat::new(0.0).opacity(0.0),
        Beat::new(f64::from(seconds)).easing(curve::ENTER.easing()),
    ]
}

/// The curtain's opacity at exit progress `e`: opaque until `exitHold`, then fading (Intro.tsx:138).
fn curtain_opacity(e: f32) -> f32 {
    if e <= intro_look::EXIT_HOLD {
        1.0
    } else {
        ((1.0 - e) / (1.0 - intro_look::EXIT_HOLD)).max(0.0)
    }
}

/// The growth of the contents to `exitScale` over `seconds` (Intro.tsx:153).
fn grow(seconds: f32, ease: crate::ui::motion::motion::Ease) -> Vec<Beat> {
    vec![
        Beat::new(0.0),
        Beat::new(f64::from(seconds))
            .scale(intro_look::EXIT_SCALE)
            .easing(ease.easing()),
    ]
}

const SKIP_SECONDS: f32 = onboarding_motion::INTRO_SKIP / 1000.0;

/// The icon on `springs.smooth`: from `iconFrom`, opaque by `iconOpaque` of the way (Intro.tsx:156-160).
static ICON: LazyLock<Vec<Beat>> = LazyLock::new(|| {
    let s = css_spring(spring(springs::SMOOTH), SPRING_STEPS);
    sampled(s.ms as f32 / 1000.0, |p| {
        let v = s.curve.eval(p);
        (
            (v / intro_look::ICON_OPAQUE).clamp(0.0, 1.0),
            intro_look::ICON_FROM + (1.0 - intro_look::ICON_FROM) * v,
        )
    })
});
static LETTER_FADE: LazyLock<Vec<Beat>> = LazyLock::new(|| fade_in(LETTER));
static TAGLINE_FADE: LazyLock<Vec<Beat>> = LazyLock::new(|| fade_in(TAGLINE));
static EXIT_FADE: LazyLock<Vec<Beat>> =
    LazyLock::new(|| sampled(EXIT, |p| (curtain_opacity(curve::MOVE.eval(p)), 1.0)));
static SKIP_FADE_OUT: LazyLock<Vec<Beat>> = LazyLock::new(|| {
    sampled(SKIP_SECONDS, |p| {
        (curtain_opacity(curve::ENTER.eval(p)), 1.0)
    })
});
static EXIT_GROW: LazyLock<Vec<Beat>> = LazyLock::new(|| grow(EXIT, curve::MOVE));
static SKIP_GROW: LazyLock<Vec<Beat>> = LazyLock::new(|| grow(SKIP_SECONDS, curve::ENTER));

fn play(beats: &'static LazyLock<Vec<Beat>>, delay: f32) -> Sequence {
    Sequence::new(beats.as_slice()).delay(f64::from(delay))
}

/// A rise of `by` points that settles in about `seconds`, after `delay` (the `translateY` of Intro.tsx:173, :180).
fn rise(e: El, by: f32, seconds: f32, delay: f32) -> El {
    e.transition(
        Transition::offset(0.0, by)
            .springs(SpringPair::new(Spring::smooth(seconds, 0.0), Spring::NONE)),
    )
    .enter_delay(delay)
}

fn hex(s: &str) -> Color {
    rune::color::hex(s).unwrap_or_else(|| panic!("bad intro colour {s}"))
}

fn everywhere(e: El) -> El {
    e.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// `Intro` (Intro.tsx:35-217).
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let run = start(with_flow(|f| f.session()));
    if run.done {
        return el();
    }
    let c = colors();
    let sample = with_source(|s| s.sample());
    let night = sample.night.unwrap_or(use_theme().dark);
    let tone = run
        .tone
        .unwrap_or(if night { Tone::Dark } else { Tone::Light });
    let ink = (!sample.demo).then(|| {
        hex(match tone {
            Tone::Light => MEADOW_INK.0,
            Tone::Dark => MEADOW_INK.1,
        })
    });
    let leaving = run.skipped.is_some();
    let exits = reduce_motion() != Some(true);
    let mut curtain = everywhere(el())
        .key("onboarding-intro")
        .fill(c.background)
        .center()
        .child(scene(&sample, night))
        .child(contents(&c, ink, run.live, leaving, exits))
        // A new key on Skip mounts it again, so the poll hears of the earlier end at once.
        .child(
            el().key(if leaving {
                "intro-wake-skip"
            } else {
                "intro-wake"
            })
            .pin(Some(0.0), Some(0.0), None, None)
            .size(1.0, 1.0)
            .inert()
            .on_visible(|_: &mut S, shown: bool, tx: &mut Tx| {
                if shown {
                    tx.wake_after(Duration::ZERO);
                }
            }),
        );
    if exits {
        curtain = curtain.sequence(if leaving {
            play(&SKIP_FADE_OUT, 0.0)
        } else {
            play(&EXIT_FADE, INTRO_CUES.exit)
        });
    }
    if !run.live {
        let holds = intro_holds_keyboard(run.live, leaving, TAB_REACHES_UNDER_OVERLAYS);
        curtain = curtain.child(controls::<S>(sample.muted, holds));
    }
    curtain
}

/// The Meadow (day or night) or the demo spectrum behind the contents (Intro.tsx:142-146).
fn scene(sample: &IntroSample, night: bool) -> El {
    let layer = everywhere(el()).inert().a11y_hidden();
    if sample.demo {
        let n = DIA_SPECTRUM.len() as f32 - 1.0;
        let stops: Vec<(f32, Color)> = DIA_SPECTRUM
            .iter()
            .enumerate()
            .map(|(i, h)| (i as f32 / n, hex(h)))
            .collect();
        return layer
            .linear_gradient(std::f32::consts::FRAC_PI_2, stops)
            .opacity(if night { 0.9 } else { 0.6 });
    }
    let stops: [(f32, &str); 4] = if night {
        [
            (0.0, "#12101A"),
            (0.55, "#262A44"),
            (0.65, "#1A2420"),
            (1.0, "#0E1510"),
        ]
    } else {
        [
            (0.0, "#8C93C8"),
            (0.5, "#D99AB4"),
            (0.65, "#E6B49A"),
            (1.0, "#3B5229"),
        ]
    };
    layer.linear_gradient(std::f32::consts::PI, stops.map(|(at, h)| (at, hex(h))))
}

/// The icon, the wordmark and the tagline (Intro.tsx:147-185).
fn contents(
    c: &OnboardingColors,
    ink: Option<Color>,
    live: bool,
    leaving: bool,
    exits: bool,
) -> El {
    let cues = &INTRO_CUES;
    let letters = WORDMARK.chars().enumerate().map(|(i, ch)| {
        let delay = cues.letters + i as f32 * cues.letter_step;
        let letter = text(ch.to_string())
            .font(onboarding_type::wordmark())
            .color(ink.unwrap_or(c.title))
            .sequence(play(&LETTER_FADE, delay));
        rise(letter, intro_look::LETTER_RISE, LETTER, delay)
    });
    let tagline = text(intro_copy::TAGLINE)
        .font(onboarding_type::tagline())
        .color(ink.unwrap_or(c.subtitle))
        .sequence(play(&TAGLINE_FADE, cues.tagline));
    let mut column = col()
        .items_center()
        .gap(space::XL)
        .opacity(if live { 0.0 } else { 1.0 })
        .child(
            el().size(intro_look::ICON, intro_look::ICON)
                .sequence(play(&ICON, cues.icon))
                .child(app_icon()),
        )
        .child(row().label(WORDMARK).children(letters.map(El::a11y_hidden)))
        .child(rise(
            tagline,
            intro_look::TAGLINE_RISE,
            TAGLINE,
            cues.tagline,
        ));
    if live {
        column = column.a11y_hidden();
    }
    if exits {
        column = column.sequence(if leaving {
            play(&SKIP_GROW, 0.0)
        } else {
            play(&EXIT_GROW, cues.exit)
        });
    }
    column
}

/// The app icon (`assets/app-icon.png`): a cream tile, the sun and two hills.
fn app_icon() -> El {
    let size = intro_look::ICON;
    let r = size * 0.225;
    let disc = |d: f32, x: f32, y: f32, h: &str| {
        el().size(d, d)
            .radius(d / 2.0)
            .fill(hex(h))
            .pin(Some(x), Some(y), None, None)
    };
    el().size(size, size)
        .radius(r)
        .clip_rounded(r)
        .fill(hex("#F7F1E3"))
        .inert()
        .child(disc(36.0, 43.0, 22.0, "#F2B526"))
        .child(disc(96.0, -22.0, 38.0, "#7FA05A"))
        .child(disc(150.0, 6.0, 46.0, "#2C5A40"))
}

/// Mute and Skip in the bottom corners, and the Tab loop between them (Intro.tsx:186-214).
fn controls<S: Host>(muted: bool, holds: bool) -> El {
    let label = if muted {
        intro_copy::UNMUTE
    } else {
        intro_copy::MUTE
    };
    let mute = CircleButton {
        key: STOPS[0],
        title: label,
        icon: if muted {
            intro_mute::MUTED_ICON
        } else {
            intro_mute::PLAYING_ICON
        },
        size: intro_mute::ICON_SIZE,
        weight: intro_mute::ICON_WEIGHT,
        glyph_box: intro_mute::ICON_BOX,
        tooltip: Some(label),
    }
    .build(move |_: &mut S| mute_to(!muted));
    let inset = Some(intro_look::INSET);
    let mut layer = everywhere(el())
        .child(el().pin(inset, None, None, inset).child(mute))
        .child(
            el().pin(None, None, inset, inset)
                .description(intro_copy::SKIP_HINT)
                .child(secondary_button(
                    STOPS[1],
                    intro_copy::SKIP,
                    false,
                    |_: &mut S| skip(),
                )),
        );
    if holds {
        layer = layer.on_key(|_: &mut S, key: &KeyEvent, tx: &mut Tx| {
            if !is_intro_tab_key(key) {
                return false;
            }
            let focused = tx
                .focused()
                .and_then(|k| STOPS.iter().position(|s| *s == k));
            tx.focus(
                STOPS[next_intro_stop(focused, key.mods.shift, STOPS.len())],
                true,
            );
            true
        });
    }
    layer
}
