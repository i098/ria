// Ported from ardia apps/browser/src/components/settings/ThemeEditor.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The theme of a profile: the Settings section with its preset swatches and editor, the picker that windows and
//! onboarding show, and the editor itself.
//!
//! Changes from Ardia:
//! - The hooks `useLiveTheme` and `useThemeDraft` keep their state in this thread, by a key the caller gives (one
//!   per drawn section or picker), as Rune keeps no component state.
//! - `requestAnimationFrame` is a frame count: a draft asked for in one frame is written by the first change of a
//!   later frame, and a release writes at once (A-200).
//! - The selected stop lives in this thread by the editor's key, not in `useState`.
//! - `noteThemePreset` (telemetry) is not ported: Ria sends no telemetry.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ria_state::shared::preset_look::{is_untouched, preset_starting_theme, preset_theme_of};
use ria_state::shared::profile_look::{
    MAX_THEME_STOPS, PresetLookFields, ProfileColor, ProfileTheme, ShownLook, ThemeLookSource,
    ThemeMode, ThemeTexture, look_angle, requested_dark_for, resolve_theme, shown_look,
    stop_lightness, theme_accent, with_added_stop, with_angle, without_stop,
};
use ria_state::shared::theme_gesture::{ThemeEdit, ThemeGesture, ThemeGestureDeps, theme_gesture};
use rune::{El, SpringPair, Transition, col, el, row};

use super::placeholder::{placeholder_presets, preset, theme_source, update_theme_source};
use super::theme_controls::{
    ColorPad, LABEL, OnPress, OnTheme, Slider, direction_dial, hex_color, labelled, lightness_bar,
    preview, stop_colors, theme_swatch,
};
use crate::settings::form::{Row, SectionHeader, group, hovered, track_hover};
use crate::settings::index::SettingId;
use crate::ui::controls::button::press_scale;
use crate::ui::controls::{
    Lit, PickOption, PopUp, Push, SegmentOption, Segmented, Stepper, TextButton, TextLook,
};
use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::duration;
use crate::ui::primitives::{Swatch, Text};
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::{space, swatch};
use crate::ui::theme::use_theme;

/// A preset handler: the state and the picked preset colour.
pub type OnPreset<S> = Rc<dyn Fn(&mut S, ProfileColor)>;
/// A theme write handler: the state and the theme to store (`None` clears it).
pub type OnThemeWrite<S> = Rc<dyn Fn(&mut S, Option<ProfileTheme>)>;

/// The modes of the Appearance row (ThemeEditor.tsx:20-24).
const MODES: [(ThemeMode, &str, &str); 3] = [
    (ThemeMode::Light, "sun.max", "Light"),
    (ThemeMode::Dark, "moon", "Dark"),
    (ThemeMode::Auto, "circle.lefthalf.filled", "Match System"),
];

const TEXTURES: [(ThemeTexture, &str); 4] = [
    (ThemeTexture::Grain, "Grain"),
    (ThemeTexture::Sand, "Sand"),
    (ThemeTexture::Denim, "Denim"),
    (ThemeTexture::Tweed, "Tweed"),
];

/// `PRESSED_SCALE` (ThemeEditor.tsx:314).
const PRESSED_SCALE: f32 = 0.94;
/// `FADE_RISE` (ThemeEditor.tsx:315).
const FADE_RISE: f32 = 4.0;
/// The noise popup's least width (ThemeEditor.tsx:268).
const TEXTURE_MIN_WIDTH: f32 = 78.0;

/// The gesture hooks of one drawn section or picker.
struct Deps {
    profile: String,
    /// `draft` of `useLiveTheme`.
    draft: Option<ThemeEdit>,
    /// With a caller's `on_theme`, a write waits here for the handler that can reach the caller's state.
    applied: Vec<Option<ProfileTheme>>,
    writes: bool,
    /// The frame a write was asked in.
    asked: Option<u64>,
}

impl ThemeGestureDeps for Deps {
    type Current = Option<ProfileTheme>;

    fn apply(&mut self, theme: Option<&ProfileTheme>) {
        if self.writes {
            update_theme_source(|s| s.set_theme(&self.profile, theme.cloned()));
        } else {
            self.applied.push(theme.cloned());
        }
    }
    fn showing(&self) -> String {
        theme_source(|s| s.profile(&self.profile))
            .map(|p| target(&self.profile, p.color))
            .unwrap_or_default()
    }
    fn current(&self) -> Option<ProfileTheme> {
        theme_source(|s| s.profile(&self.profile)).and_then(|p| p.theme)
    }
    fn draft(&mut self, edit: Option<&ThemeEdit>) {
        self.draft = edit.cloned();
    }
    fn request_frame(&mut self) -> u64 {
        let frame = FRAME.get();
        self.asked = Some(frame);
        frame
    }
    fn cancel_frame(&mut self, _: u64) {
        self.asked = None;
    }
}

thread_local! {
    static LIVE: RefCell<HashMap<String, ThemeGesture<Deps>>> = RefCell::new(HashMap::new());
    static SELECTED: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
    /// The key look each section holds (ThemeEditor.tsx:74-78).
    static HELD: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    static FRAME: Cell<u64> = const { Cell::new(0) };
}

/// The draft target of a profile showing `color`: `${profileId}:${color}`.
fn target(profile_id: &str, color: ProfileColor) -> String {
    format!("{profile_id}:{}", color.name())
}

fn with_live<R>(
    key: &str,
    profile_id: &str,
    writes: bool,
    f: impl FnOnce(&mut ThemeGesture<Deps>) -> R,
) -> R {
    LIVE.with(|live| {
        let mut live = live.borrow_mut();
        let gesture = live.entry(key.to_owned()).or_insert_with(|| {
            theme_gesture(Deps {
                profile: profile_id.to_owned(),
                draft: None,
                applied: Vec::new(),
                writes,
                asked: None,
            })
        });
        f(gesture)
    })
}

/// `selectionChanged` of every gesture of `profile_id` (`onPresetSelection`).
fn preset_selection_changed(profile_id: &str) {
    LIVE.with(|live| {
        for gesture in live.borrow_mut().values_mut() {
            if gesture.deps.profile == profile_id {
                gesture.selection_changed();
            }
        }
    });
}

/// `choosePresetColor` and the selection change it signals.
fn choose_preset(profile_id: &str, color: ProfileColor) {
    update_theme_source(|s| s.choose_preset(profile_id, color));
    preset_selection_changed(profile_id);
}

/// What `useThemeDraft` gives (ThemeEditor.tsx:51-69).
#[derive(Clone)]
pub struct ThemeDraft {
    pub key: String,
    pub profile_id: String,
    pub profile: PresetLookFields,
    pub target: String,
    pub stored: Option<ProfileTheme>,
    pub editing: ProfileTheme,
    pub edits_dark: bool,
    pub shown: ShownLook,
    pub follows_app: bool,
    pub original: ProfileTheme,
}

impl ThemeDraft {
    /// `change` (ThemeEditor.tsx:63-67): an edit equal to the preset start stores nothing. It gives the writes that
    /// wait for the caller's `on_theme`.
    pub fn change(&self, next: Option<ProfileTheme>, settle: bool) -> Vec<Option<ProfileTheme>> {
        let kept = next.filter(|n| !is_untouched(n, &self.original));
        with_live(&self.key, &self.profile_id, true, |g| {
            if g.deps.asked.is_some_and(|asked| asked < FRAME.get()) {
                g.run_frame();
            }
            g.change(kept, &self.target, settle);
            std::mem::take(&mut g.deps.applied)
        })
    }
    pub fn begin(&self) {
        with_live(&self.key, &self.profile_id, true, |g| g.begin(&self.target));
    }
    pub fn cancel(&self) {
        with_live(&self.key, &self.profile_id, true, |g| g.cancel());
    }
}

/// `useThemeDraft(profileId, apply)` (ThemeEditor.tsx:51-69). `key` names the drawn section or picker; `writes` is
/// false when the caller's `on_theme` takes the writes.
pub fn use_theme_draft(key: &str, profile_id: &str, writes: bool) -> Option<ThemeDraft> {
    let (profile, app_dark, source) =
        theme_source(|s| (s.profile(profile_id), s.app_dark(), s.look_source()));
    let profile = profile?;
    let target = target(profile_id, profile.color);
    let draft = with_live(key, profile_id, writes, |g| g.deps.draft.clone());
    let stored = match draft {
        Some(edit) if edit.target == target => edit.theme,
        _ => profile.theme.clone(),
    };
    let original = preset_starting_theme(&preset(profile.color).swatch.hex());
    let look = stored.clone().unwrap_or_else(|| original.clone());
    let edits_dark = stored
        .as_ref()
        .is_some_and(|t| requested_dark_for(t, app_dark, source));
    let editing = match &stored {
        Some(t) if t.dark.is_some() => resolve_theme(t, edits_dark),
        _ => look.clone(),
    };
    Some(ThemeDraft {
        key: key.to_owned(),
        profile_id: profile_id.to_owned(),
        target,
        shown: shown_look(&look, app_dark, source),
        follows_app: source == ThemeLookSource::App,
        stored,
        editing,
        edits_dark,
        original,
        profile,
    })
}

/// `presetLabel` (ThemeEditor.tsx:138-141).
fn preset_label(color: ProfileColor, edited: bool) -> String {
    let name = preset(color).name;
    if edited {
        format!("{name}, edited")
    } else {
        name.to_owned()
    }
}

/// Count a frame of the theme views: a draft asked for before it is written by the next change.
fn next_frame() {
    FRAME.set(FRAME.get() + 1);
}

/// Hold the themed windows' key look while `editing` (ThemeEditor.tsx:74-78).
// shortcut: Rune has no unmount hook, so a section that leaves the screen keeps its hold; release it on unmount
// when Rune gives one.
fn hold_key_look(key: &str, editing: bool) {
    let changed = HELD.with(|h| h.borrow_mut().insert(key.to_owned(), editing) != Some(editing));
    if changed {
        update_theme_source(|s| s.hold_key_look(editing));
    }
}

/// `ThemeSection` (ThemeEditor.tsx:71-104): the header, the preset swatches in the anchored row and the full
/// editor. `key` names this drawn section. `None` without the profile.
pub fn theme_section<S: 'static>(key: &str, profile_id: &str, anchor: SettingId) -> Option<El> {
    next_frame();
    let draft = use_theme_draft(key, profile_id, true);
    hold_key_look(key, draft.as_ref().is_some_and(|d| d.stored.is_some()));
    let draft = Rc::new(draft?);
    let theme = use_theme();
    let id = profile_id.to_owned();
    let import = Push::new("Import from Arc…").build(&theme, move |_: &mut S| {
        update_theme_source(|s| s.import_arc_theme(&id));
    });
    let header = SectionHeader::new()
        .title("Theme")
        .description("Tints this profile's windows, New Tab page and highlights.")
        .action(import)
        .build::<S>();
    let description = match &draft.stored {
        Some(stored) if stored.dark.is_some() => format!(
            "Separate light and dark looks. Editing keeps the {} one.",
            if draft.edits_dark { "dark" } else { "light" }
        ),
        stored => preset_label(draft.profile.color, stored.is_some()),
    };
    let id = profile_id.to_owned();
    let swatches = ThemeSwatches::new(Some(draft.profile.color), move |_: &mut S, c| {
        choose_preset(&id, c)
    })
    .edits(draft.profile.clone())
    .key(key)
    .build();
    let reset: Option<OnPress<S>> = draft.stored.is_some().then(|| {
        let draft = Rc::clone(&draft);
        Rc::new(move |_: &mut S| {
            draft.cancel();
            update_theme_source(|s| s.reset_preset(&draft.profile_id));
        }) as OnPress<S>
    });
    let editor = ThemeEditor {
        key: format!("{key}:editor"),
        theme: draft.editing.clone(),
        full: Some(Full {
            shown: draft.shown.clone(),
            follows_app: draft.follows_app,
        }),
        on_change: on_draft_change(&draft),
        on_reset: reset,
        reset_label: Some(preset_label(draft.profile.color, false)),
        on_begin: Some(on_begin(&draft)),
        start: Some(draft.original.clone()),
    }
    .build();
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(anchor)
                .description(description)
                .child(swatches)
                .build(),
            Some(el().padding(space::L).child(editor)),
        ],
    );
    Some(col().children(header).children(rows))
}

fn on_draft_change<S: 'static>(draft: &Rc<ThemeDraft>) -> OnTheme<S> {
    let draft = Rc::clone(draft);
    Rc::new(move |_: &mut S, next: ProfileTheme, settle: bool| {
        draft.change(Some(next), settle);
    })
}

fn on_begin<S: 'static>(draft: &Rc<ThemeDraft>) -> OnPress<S> {
    let draft = Rc::clone(draft);
    Rc::new(move |_: &mut S| draft.begin())
}

/// `ThemePicker` (ThemeEditor.tsx:106-136): the swatches over a stacked editor that fades in.
pub struct ThemePicker<S> {
    pub window_id: String,
    pub size: f32,
    pub gap: f32,
    pub on_preset: Option<OnPreset<S>>,
    /// Takes the theme writes in place of the profile.
    pub on_theme: Option<OnThemeWrite<S>>,
}

impl<S: 'static> ThemePicker<S> {
    pub fn new(window_id: impl Into<String>) -> Self {
        ThemePicker {
            window_id: window_id.into(),
            size: swatch::SIZE,
            gap: swatch::GAP,
            on_preset: None,
            on_theme: None,
        }
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    pub fn on_preset(mut self, f: impl Fn(&mut S, ProfileColor) + 'static) -> Self {
        self.on_preset = Some(Rc::new(f));
        self
    }
    pub fn on_theme(mut self, f: impl Fn(&mut S, Option<ProfileTheme>) + 'static) -> Self {
        self.on_theme = Some(Rc::new(f));
        self
    }

    /// `None` for a window without a profile and for a private window.
    pub fn build(self) -> Option<El> {
        next_frame();
        let (profile_id, private) = theme_source(|s| s.window(&self.window_id))?;
        if private {
            return None;
        }
        let key = format!("picker:{}", self.window_id);
        let draft = Rc::new(use_theme_draft(&key, &profile_id, self.on_theme.is_none())?);
        let on_theme = self.on_theme;
        let id = profile_id.clone();
        let on_preset = self.on_preset;
        let swatches =
            ThemeSwatches::new(
                Some(draft.profile.color),
                move |s: &mut S, c| match &on_preset {
                    Some(f) => f(s, c),
                    None => choose_preset(&id, c),
                },
            )
            .edits(draft.profile.clone())
            .size(self.size)
            .gap(self.gap)
            .key(&key)
            .build();
        let change: OnTheme<S> = {
            let draft = Rc::clone(&draft);
            let on_theme = on_theme.clone();
            Rc::new(move |s: &mut S, next: ProfileTheme, settle: bool| {
                for write in draft.change(Some(next), settle) {
                    if let Some(f) = &on_theme {
                        f(s, write);
                    }
                }
            })
        };
        let reset: Option<OnPress<S>> = draft.stored.is_some().then(|| {
            let draft = Rc::clone(&draft);
            Rc::new(move |s: &mut S| {
                draft.cancel();
                match &on_theme {
                    Some(f) => f(s, None),
                    None => update_theme_source(|src| src.reset_preset(&draft.profile_id)),
                }
            }) as OnPress<S>
        });
        let editor = ThemeEditor {
            key: format!("{key}:editor"),
            theme: draft.editing.clone(),
            full: None,
            on_change: change,
            on_reset: reset,
            reset_label: Some(preset_label(draft.profile.color, false)),
            on_begin: Some(on_begin(&draft)),
            start: Some(draft.original.clone()),
        }
        .build();
        Some(
            col()
                .gap(space::XXXL)
                .child(swatches)
                .child(fade_in(format!("{key}:fade"), editor)),
        )
    }
}

/// `FadeIn` (ThemeEditor.tsx:191-197), A-199: in from 4 points lower and transparent, over 150 ms.
fn fade_in(key: String, child: El) -> El {
    let rise = Transition::opacity()
        .combined(Transition::offset(0.0, FADE_RISE))
        .springs(SpringPair::new(
            timing_spring(duration::BASE),
            timing_spring(duration::BASE),
        ));
    el().key(key)
        .transition(Transition::asymmetric(rise, Transition::none()))
        .child(child)
}

/// `ThemeSwatches` (ThemeEditor.tsx:145-173): one swatch per preset colour, in a wrapping radio group.
pub struct ThemeSwatches<S> {
    pub color: Option<ProfileColor>,
    pub on_preset: OnPreset<S>,
    /// The profile whose edited presets draw as gradients.
    pub edits: Option<PresetLookFields>,
    pub size: f32,
    pub gap: f32,
    /// Names the hover of the swatches.
    pub key: String,
}

impl<S: 'static> ThemeSwatches<S> {
    pub fn new(
        color: Option<ProfileColor>,
        on_preset: impl Fn(&mut S, ProfileColor) + 'static,
    ) -> Self {
        ThemeSwatches {
            color,
            on_preset: Rc::new(on_preset),
            edits: None,
            size: swatch::SIZE,
            gap: swatch::GAP,
            key: "theme-swatches".into(),
        }
    }
    pub fn edits(mut self, edits: PresetLookFields) -> Self {
        self.edits = Some(edits);
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.to_owned();
        self
    }

    pub fn build(self) -> El {
        let buttons = placeholder_presets().into_iter().map(|p| {
            let edited = self
                .edits
                .as_ref()
                .and_then(|e| preset_theme_of(e, p.color));
            let name = preset_label(p.color, edited.is_some());
            let hover_key = format!("{}:{}", self.key, p.color.name());
            // ColorButton (ThemeEditor.tsx:175-189): an edited preset draws its gradient in its accent ring.
            let ring = edited
                .as_ref()
                .map_or(p.swatch, |t| hex_color(&theme_accent(&t.look)));
            let swatch = Swatch::new(self.color == Some(p.color), ring)
                .size(self.size)
                .animated()
                .hovered(hovered(&hover_key));
            let swatch = match &edited {
                Some(theme) => swatch.child(
                    theme_swatch(&stop_colors(&theme.look), look_angle(theme.look.angle))
                        .size(self.size, self.size),
                ),
                None => swatch.fill(p.swatch),
            };
            let on_preset = Rc::clone(&self.on_preset);
            let color = p.color;
            let button = press_scale(swatch.build(), true, PRESSED_SCALE)
                .role("radio")
                .checked(self.color == Some(p.color))
                .label(name.clone())
                .help(name)
                .on_press(move |s: &mut S| on_preset(s, color));
            track_hover::<S>(button, hover_key)
        });
        row()
            .flex_wrap()
            .gap(self.gap)
            .role("radiogroup")
            .label("Theme color")
            .children(buttons)
    }
}

/// The `full` editor's extras: the preview and the Appearance row.
#[derive(Clone, Debug)]
pub struct Full {
    pub shown: ShownLook,
    pub follows_app: bool,
}

/// `ThemeEditor` (ThemeEditor.tsx:241-294): the stops on the left, the sliders and rows on the right. Without
/// `full`, the labels stack over their controls.
pub struct ThemeEditor<S> {
    /// Names this editor's selected stop.
    pub key: String,
    pub theme: ProfileTheme,
    pub full: Option<Full>,
    pub on_change: OnTheme<S>,
    pub on_reset: Option<OnPress<S>>,
    pub reset_label: Option<String>,
    pub on_begin: Option<OnPress<S>>,
    pub start: Option<ProfileTheme>,
}

impl<S: 'static> ThemeEditor<S> {
    pub fn build(self) -> El {
        let stacked = self.full.is_none();
        let theme = &self.theme;
        let look = &theme.look;
        let start = self.start.as_ref().map(|s| &s.look);
        let slider =
            |label: &str, value: f64, snap: Option<f64>, set: fn(&mut ProfileTheme, f64)| {
                let on_change = Rc::clone(&self.on_change);
                let theme = theme.clone();
                Slider::new(label, value, move |s: &mut S, v, settle| {
                    let mut next = theme.clone();
                    set(&mut next, v);
                    on_change(s, next, settle);
                })
                .stacked(stacked)
                .snap_to(snap)
            };
        let intensity = slider(
            "Intensity",
            look.intensity,
            start.map(|s| s.intensity),
            |t, v| t.look.intensity = v,
        );
        let blur = slider(
            "Pass-through blur",
            look.translucency,
            start.map(|s| s.translucency),
            |t, v| t.look.translucency = v,
        );
        let noise = slider("Noise", look.grain, start.map(|s| s.grain), |t, v| {
            t.look.grain = v
        })
        .child(self.texture_popup());
        let on_change = Rc::clone(&self.on_change);
        let turned = theme.clone();
        let dial = direction_dial::<S>(
            look_angle(look.angle),
            Rc::new(move |s: &mut S, angle: f64, settle: bool| {
                on_change(s, with_angle(&turned, angle), settle)
            }),
        );
        let mut controls = col()
            .gap(if stacked { space::XL } else { space::L })
            .grow(1.0)
            .min_w(0.0);
        if let Some(full) = &self.full {
            controls = controls.child(preview(&full.shown));
        }
        controls = controls
            .child(intensity.build())
            .child(blur.build())
            .child(noise.build())
            .child(editor_row("Direction", stacked, vec![dial]));
        if let Some(full) = &self.full {
            controls = controls.child(self.appearance_row(full));
        }
        row()
            .w_full()
            .gap(space::XL)
            .child(self.stops())
            .child(controls)
    }

    /// The noise texture popup (ThemeEditor.tsx:266-271): choosing one lifts no noise to 0.5.
    fn texture_popup(&self) -> El {
        let on_change = Rc::clone(&self.on_change);
        let theme = self.theme.clone();
        let options = TEXTURES
            .iter()
            .map(|&(t, title)| PickOption::new(t.name(), title))
            .collect();
        PopUp::new("theme-texture", self.theme.look.texture.name(), options)
            .min_width(TEXTURE_MIN_WIDTH)
            .build(&use_theme(), move |s: &mut S, name| {
                let Some(texture) = ThemeTexture::from_name(name) else {
                    return;
                };
                let mut next = theme.clone();
                next.look.texture = texture;
                if next.look.grain == 0.0 {
                    next.look.grain = 0.5;
                }
                on_change(s, next, true);
            })
    }

    /// The Appearance row (ThemeEditor.tsx:276-291): the mode, or the caption when profiles follow the app, and
    /// the note when the shown mode was kept readable.
    fn appearance_row(&self, full: &Full) -> El {
        let caption = |line: &str| {
            Text::new(line)
                .size(TypeSize::Caption)
                .tone(|r| r.text_secondary)
                .lines(2)
                .build()
        };
        let mode = if full.follows_app {
            caption("Follows Settings › Appearance").grow(1.0)
        } else {
            let options = MODES
                .iter()
                .map(|&(m, symbol, title)| SegmentOption::new(m.name(), title).image(symbol))
                .collect();
            let on_change = Rc::clone(&self.on_change);
            let theme = self.theme.clone();
            Segmented::new("theme-mode", options, self.theme.mode.name()).build(
                &use_theme(),
                move |s: &mut S, name| {
                    if let Some(mode) = ThemeMode::from_name(name) {
                        on_change(
                            s,
                            ProfileTheme {
                                mode,
                                ..theme.clone()
                            },
                            true,
                        );
                    }
                },
            )
        };
        let mut children = vec![mode];
        if full.shown.dark != full.shown.requested_dark {
            let kept = if full.shown.dark { "dark" } else { "light" };
            children.push(
                caption(&format!("Kept {kept} so text stays readable"))
                    .grow(1.0)
                    .ml(space::M),
            );
        }
        editor_row("Appearance", false, children)
    }

    /// `ThemeStops` (ThemeEditor.tsx:202-239): the pad, the lightness bar and the stop count with its buttons.
    fn stops(&self) -> El {
        let theme = &self.theme;
        let stops = &theme.look.stops;
        let key = self.key.clone();
        let index = SELECTED
            .with(|s| s.borrow().get(&key).copied())
            .unwrap_or(0)
            .min(stops.len().saturating_sub(1));
        let select =
            move |key: &str, i: usize| SELECTED.with(|s| s.borrow_mut().insert(key.to_owned(), i));
        // The start stops snap only while the count matches (ThemeEditor.tsx:206-207).
        let start = self
            .start
            .as_ref()
            .map(|s| &s.look.stops)
            .filter(|s| s.len() == stops.len());
        let select_key = key.clone();
        let pad = ColorPad {
            theme: theme.clone(),
            selected: index,
            on_select: Rc::new(move |_: &mut S, i: usize| {
                select(&select_key, i);
            }),
            on_change: Rc::clone(&self.on_change),
            on_begin: self.on_begin.clone(),
            start: start.cloned(),
        }
        .build();
        let bar = lightness_bar(
            theme,
            index,
            start.and_then(|s| s.get(index)).map(stop_lightness),
            Rc::clone(&self.on_change),
        );
        let ui = use_theme();
        let mut buttons = row().gap(space::XS).items_center();
        if let Some(on_reset) = &self.on_reset {
            let mut reset =
                TextButton::new("Reset")
                    .look(TextLook::Link)
                    .label(match &self.reset_label {
                        Some(label) => format!("Reset to {label}"),
                        None => "Reset".into(),
                    });
            reset.size = Some(TypeSize::Caption);
            let on_reset = Rc::clone(on_reset);
            buttons =
                buttons.child(reset.build(&ui, &Lit::new(false), move |s: &mut S| on_reset(s)));
        }
        let (on_change, removed, remove_key) =
            (Rc::clone(&self.on_change), theme.clone(), key.clone());
        let remove = Stepper::new("minus", "Remove Colour")
            .disabled(stops.len() <= 1)
            .build(&ui, move |s: &mut S| {
                on_change(s, without_stop(&removed, index as f64), true);
                select(&remove_key, index.saturating_sub(1));
            });
        let (on_change, added, count) = (Rc::clone(&self.on_change), theme.clone(), stops.len());
        let add = Stepper::new("plus", "Add Colour")
            .disabled(stops.len() >= MAX_THEME_STOPS)
            .build(&ui, move |s: &mut S| {
                on_change(s, with_added_stop(&added), true);
                select(&key, count);
            });
        let footer = row()
            .items_center()
            .justify_between()
            .child(
                Text::new(format!("{} of {MAX_THEME_STOPS} colours", stops.len()))
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .build(),
            )
            .child(buttons.child(remove).child(add));
        col().gap(space::M).child(pad).child(bar).child(footer)
    }
}

/// `EditorRow` (ThemeEditor.tsx:296-307): the label before its controls, or over them when stacked.
fn editor_row(label: &str, stacked: bool, children: Vec<El>) -> El {
    if stacked {
        return labelled(label, row().items_center().children(children));
    }
    row()
        .items_center()
        .child(
            el().w(LABEL + space::ML)
                .child(Text::new(label).size(TypeSize::Small).lines(1).build()),
        )
        .children(children)
}

#[cfg(test)]
mod tests {
    use super::super::placeholder::reset_placeholder;
    use super::*;

    fn draft(key: &str, profile: &str) -> ThemeDraft {
        use_theme_draft(key, profile, true).expect("a placeholder profile")
    }

    #[test]
    fn a_drag_drafts_at_once_writes_a_frame_later_and_the_release_writes_at_once() {
        reset_placeholder();
        let d = draft("t-drag", "p-1");
        let stored = d.stored.clone().unwrap();
        let mut next = stored.clone();
        next.look.intensity = 0.2;
        d.change(Some(next.clone()), false);
        // Drafted, not written.
        assert_eq!(draft("t-drag", "p-1").stored, Some(next.clone()));
        assert_eq!(
            theme_source(|s| s.profile("p-1")).unwrap().theme,
            Some(stored)
        );
        next_frame();
        next.look.intensity = 0.3;
        d.change(Some(next.clone()), true);
        assert_eq!(
            theme_source(|s| s.profile("p-1")).unwrap().theme,
            Some(next)
        );
    }

    #[test]
    fn an_edit_back_to_the_preset_start_stores_nothing() {
        reset_placeholder();
        let d = draft("t-untouched", "p-1");
        d.change(Some(d.original.clone()), true);
        assert_eq!(theme_source(|s| s.profile("p-1")).unwrap().theme, None);
    }

    #[test]
    fn a_cancel_restores_the_stored_theme() {
        reset_placeholder();
        let d = draft("t-cancel", "p-1");
        let mut next = d.stored.clone().unwrap();
        next.look.grain = 0.9;
        d.change(Some(next), false);
        d.cancel();
        assert_eq!(draft("t-cancel", "p-1").stored, d.stored);
    }

    #[test]
    fn a_private_window_has_no_picker() {
        reset_placeholder();
        assert!(ThemePicker::<()>::new("w-private").build().is_none());
        assert!(ThemePicker::<()>::new("no-window").build().is_none());
    }
}
