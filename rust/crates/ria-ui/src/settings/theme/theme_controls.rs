// Ported from ardia apps/browser/src/components/settings/ThemeControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The controls of the theme editor: the direction dial, the theme backdrop and its preview, the colour pad, the
//! lightness bar, and the sliders over one shared track.
//!
//! Changes from Ardia:
//! - Ardia measures each control in the window and reads page points. Rune gives a drag in the control's own points
//!   (`Drag::x`, `Drag::w`), so nothing is measured.
//! - A change handler also gets the screen state, as every kit control's does.
//! - `ThemeSwatch` is a native shader in Ardia (`ArcGradientLayer.swift`). Its gradient is drawn as in the anonymous
//!   avatar (settings form): the first two colours at the angle over 75 % of the box, the third fading in at the
//!   angle plus 45°. The colour pad and the noise textures are images this file paints once.
//! - The dial's accessibility actions are a Rune slider step (`El::on_step`).

use std::cell::RefCell;
use std::f32::consts::PI;
use std::rc::Rc;

use ria_state::shared::preset_look::{snap_point_to_start, track_press};
use ria_state::shared::profile_look::{
    PAD_LIGHTNESS, ProfileTheme, ShownLook, ThemeColor, ThemeLook, ThemeStop, ThemeTexture,
    color_hex, look_angle, pad_color, stop_lightness, theme_grain_alpha, theme_layer_alpha,
    theme_under_color, with_stop_at, with_stop_lightness,
};
use rune::{Color, Drag, El, Phase, Pixels, Tx, col, el, row, text};

use crate::settings::form::settings_ink::{knob_outline, thumb_border};
use crate::settings::form::tokens::{MiniWindowSize, theme_preview};
use crate::settings::form::{MiniLayout, MiniWindow, MiniWindowLook};
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::primitives::{ProgressTrack, Text, dot};
use crate::ui::theme::look::{RadiusName, TypeSize, font, radius};
use crate::ui::theme::tokens::{TABULAR_NUMS, capsule, ink, space};
use crate::ui::theme::use_theme;

/// The side of the colour pad.
pub const PAD: f32 = 172.0;
const KNOB: f32 = 22.0;
/// The width of an inline slider label.
pub const LABEL: f32 = 112.0;
const LIGHTNESS_STEPS: usize = 24;
const THUMB: f32 = 14.0;
const DIAL: f32 = 28.0;
const DIAL_SNAP: f64 = 4.0;
const DIAL_BORDER: f32 = HAIRLINE_X2;
const DIAL_HUB: f32 = 5.0;
/// `ArcGradientLayer.reach`: the first gradient ends at this fraction of the box.
const REACH: f32 = 0.75;
const PREVIEW_HEIGHT: f32 = 58.0;
const PREVIEW_BARS: [f32; 3] = [1.0, 0.7, 0.85];
/// The pad image is painted at twice its points.
const PAD_PIXELS: u32 = 2 * PAD as u32;
const NOISE_PIXELS: u32 = 256;

/// A change handler: the state, the new value and whether the gesture settled.
pub type OnValue<S> = Rc<dyn Fn(&mut S, f64, bool)>;
/// A theme change handler: the state, the new theme and whether the gesture settled.
pub type OnTheme<S> = Rc<dyn Fn(&mut S, ProfileTheme, bool)>;
/// A press handler.
pub type OnPress<S> = Rc<dyn Fn(&mut S)>;
/// A selection handler: the state and the picked index.
pub type OnSelect<S> = Rc<dyn Fn(&mut S, usize)>;

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// The Rune colour of `#RRGGBB` text.
pub fn hex_color(hex: &str) -> Color {
    rune::color::hex(hex).unwrap_or(Color::TRANSPARENT)
}

/// The Rune colour of a theme colour.
pub fn theme_color(color: &ThemeColor) -> Color {
    hex_color(&color_hex(color))
}

/// `ThemeSwatch colors angle`: the gradient of `colors` at `angle` degrees. The caller sizes it.
pub fn theme_swatch(colors: &[Color], angle: f64) -> El {
    let angle = angle as f32 * PI / 180.0;
    let first = colors.first().copied().unwrap_or(Color::TRANSPARENT);
    let second = colors.get(1).copied().unwrap_or(first);
    let swatch = el().linear_gradient(angle, [(0.0, first), (REACH, second)]);
    match colors.get(2) {
        Some(&third) => swatch.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .linear_gradient(angle + PI / 4.0, [(0.0, third.alpha(0.0)), (1.0, third)]),
        ),
        None => swatch,
    }
}

/// The stop colours of a look (`flatColors`).
pub fn stop_colors(look: &ThemeLook) -> Vec<Color> {
    look.stops.iter().map(|s| theme_color(&s.color)).collect()
}

/// An image of `side` by `side` pixels, each from `paint` at its 0 to 1 point, as straight sRGB bytes.
fn painted(side: u32, paint: impl Fn(f64, f64) -> [u8; 4]) -> Pixels {
    let at = |i: u32| (f64::from(i) + 0.5) / f64::from(side);
    let rgba = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .flat_map(|(x, y)| paint(at(x), at(y)))
        .collect();
    let px = Pixels::new();
    px.set(side, side, rgba);
    px
}

fn byte(v: f64) -> u8 {
    (clamp01(v) * 255.0).round() as u8
}

thread_local! {
    static PAD_IMAGE: Pixels = painted(PAD_PIXELS, |x, y| {
        let c = pad_color(x, y, PAD_LIGHTNESS);
        [byte(c.r), byte(c.g), byte(c.b), 255]
    });
    static NOISE: RefCell<Vec<(ThemeTexture, Pixels)>> = const { RefCell::new(Vec::new()) };
}

/// A hash of a pixel to 0 to 1.
fn hash(x: u32, y: u32) -> f64 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    f64::from(h & 0xFFFF) / f64::from(0xFFFF_u32)
}

/// The noise of `texture`: black and white specks whose alpha is their strength.
// shortcut: the textures are drawn from a pixel hash, not the bitmaps of Ardia's shader; upgrade when the build lane
// ships image assets.
fn noise(texture: ThemeTexture) -> Pixels {
    NOISE.with(|cache| {
        if let Some((_, px)) = cache.borrow().iter().find(|(t, _)| *t == texture) {
            return px.clone();
        }
        let side = f64::from(NOISE_PIXELS);
        let px = painted(NOISE_PIXELS, |x, y| {
            let (i, j) = ((x * side) as u32, (y * side) as u32);
            let n = hash(i, j);
            let v = match texture {
                ThemeTexture::Grain => n,
                ThemeTexture::Sand => 0.5 + if n > 0.8 { (n - 0.8) * 2.5 } else { 0.0 },
                ThemeTexture::Denim => {
                    let twill = if (i + j) % 4 < 2 { 0.25 } else { -0.25 };
                    0.5 + twill * 0.6 + (n - 0.5) * 0.6
                }
                ThemeTexture::Tweed => {
                    let check = if (i / 3 + j / 3) % 2 == 0 { 0.2 } else { -0.2 };
                    0.5 + check * 0.5 + (n - 0.5) * 0.7
                }
            };
            let shade = if v > 0.5 { 255 } else { 0 };
            [shade, shade, shade, byte((v - 0.5).abs() * 2.0)]
        });
        cache.borrow_mut().push((texture, px.clone()));
        px
    })
}

/// A layer that fills its parent.
fn fill_layer(layer: El) -> El {
    layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// `DirectionDial` (ThemeControls.tsx:23-68): a dial to turn the gradient and its degree caption.
pub fn direction_dial<S: 'static>(angle: f64, on_change: OnValue<S>) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    // `at` (ThemeControls.tsx:28-33): the degrees from the dial's centre to the pointer, snapped to 45° notches.
    let at = |d: &Drag| {
        let (dx, dy) = (f64::from(d.x - d.w / 2.0), f64::from(d.y - d.h / 2.0));
        let degrees = (dx.atan2(-dy).to_degrees() + 360.0) % 360.0;
        let notch = (degrees / 45.0).round() * 45.0;
        (if (degrees - notch).abs() <= DIAL_SNAP {
            notch
        } else {
            degrees.round()
        }) % 360.0
    };
    let pointer = el()
        .absolute(-DIAL_BORDER, -DIAL_BORDER)
        .size(DIAL, DIAL)
        .rotate(angle as f32 * PI / 180.0)
        .inert()
        .child(
            el().absolute(DIAL / 2.0 - 1.0, 4.0)
                .size(2.0, DIAL / 2.0 - 4.0)
                .radius(capsule(2.0))
                .fill(roles.form_accent),
        );
    let hub_at = DIAL / 2.0 - DIAL_BORDER - DIAL_HUB / 2.0;
    let hub = dot(DIAL_HUB, roles.form_accent, None, None)
        .absolute(hub_at, hub_at)
        .inert();
    let drag = Rc::clone(&on_change);
    let dial = el()
        .size(DIAL, DIAL)
        .radius(capsule(DIAL))
        .fill(roles.control)
        .border(DIAL_BORDER, roles.control_border)
        .label("Direction")
        .a11y_value(format!("{}°", angle.round()))
        .help("Drag to turn the gradient")
        .child(pointer)
        .child(hub)
        .on_drag(move |s: &mut S, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down | Phase::Move => drag(s, at(d), false),
            Phase::Up if d.cancelled() => drag(s, angle, true),
            Phase::Up => drag(s, at(d), true),
        })
        // `step` (ThemeControls.tsx:34): one 45° notch.
        .on_step(move |s: &mut S, by: i32, _: &mut Tx| {
            on_change(s, ((angle / 45.0).round() + f64::from(by)) * 45.0, true);
        });
    row().gap(space::ML).items_center().child(dial).child(
        text(format!("{}°", angle.round()))
            .font(font(TypeSize::Caption).features(TABULAR_NUMS))
            .color(roles.text_secondary),
    )
}

/// `ThemeBackdrop` (ThemeControls.tsx:69-77): the under colour, the gradient at the layer alpha, then the noise.
pub fn theme_backdrop(look: &ThemeLook, dark: bool) -> El {
    let gradient = fill_layer(theme_swatch(&stop_colors(look), look_angle(look.angle)))
        .opacity(theme_layer_alpha(look) as f32)
        .inert();
    let grain = fill_layer(el().pixels(&noise(look.texture)))
        .opacity(theme_grain_alpha(look) as f32)
        .inert();
    el().fill(hex_color(&theme_under_color(look, dark)))
        .child(gradient)
        .child(grain)
}

/// `Preview` (ThemeControls.tsx:78-86): the shown look behind a small window.
pub fn preview(shown: &ShownLook) -> El {
    let p = theme_preview(shown.dark);
    let window = MiniWindow::new(
        MiniLayout::Side,
        MiniWindowLook {
            window: ink::CLEAR,
            bar: p.line,
            page: p.card,
            field: None,
            accent: None,
            edge: None,
        },
    )
    .size(MiniWindowSize::S)
    .bars(&PREVIEW_BARS)
    .build();
    let r = radius(RadiusName::Tile);
    theme_backdrop(&shown.look.look, shown.dark)
        .h(PREVIEW_HEIGHT)
        .radius(r)
        .clip_rounded(r)
        .child(window)
}

/// `insideCircle` (ThemeControls.tsx:117-120): the point, pulled onto the pad's circle when outside it.
fn inside_circle((x, y): (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (x - 0.5, y - 0.5);
    let r = dx.hypot(dy);
    if r <= 0.5 {
        (x, y)
    } else {
        (0.5 + dx / r * 0.5, 0.5 + dy / r * 0.5)
    }
}

/// The stop under the pad point `p`, if any (ThemeControls.tsx:137).
fn knob_at(stops: &[ThemeStop], (x, y): (f64, f64)) -> Option<usize> {
    let pad = f64::from(PAD);
    stops
        .iter()
        .position(|s| ((s.x - x) * pad).hypot((s.y - y) * pad) <= f64::from(KNOB) / 2.0 + 3.0)
}

/// `ColorPad` (ThemeControls.tsx:92-171): one knob per stop on a hue and saturation circle.
pub struct ColorPad<S> {
    pub theme: ProfileTheme,
    pub selected: usize,
    pub on_select: OnSelect<S>,
    pub on_change: OnTheme<S>,
    pub on_begin: Option<OnPress<S>>,
    /// The stops a dragged knob snaps back to.
    pub start: Option<Vec<ThemeStop>>,
}

impl<S: 'static> ColorPad<S> {
    pub fn build(self) -> El {
        let pad = f64::from(PAD);
        let ColorPad {
            theme,
            selected,
            on_select,
            on_change,
            on_begin,
            start,
        } = self;
        let knobs: Vec<El> = theme
            .look
            .stops
            .iter()
            .enumerate()
            .map(|(i, s)| {
                el().absolute(s.x as f32 * PAD - KNOB / 2.0, s.y as f32 * PAD - KNOB / 2.0)
                    .size(KNOB, KNOB)
                    .radius(capsule(KNOB))
                    .border(if i == selected { 3.0 } else { 2.0 }, ink::WHITE)
                    .fill(theme_color(&s.color))
                    .inert()
                    .child(
                        el().absolute(-3.0, -3.0)
                            .size(KNOB + 6.0, KNOB + 6.0)
                            .radius(capsule(KNOB) + 3.0)
                            .border(1.0, knob_outline()),
                    )
            })
            .collect();
        let circle = el()
            .absolute(0.0, 0.0)
            .size(PAD, PAD)
            .radius(capsule(PAD))
            .clip_rounded(capsule(PAD))
            .inert()
            .child(fill_layer(PAD_IMAGE.with(|px| el().pixels(px))));
        el().size(PAD, PAD)
            .label("Colours")
            .child(circle)
            .children(knobs)
            .on_drag(move |s: &mut S, d: &mut Drag, _: &mut Tx| {
                let point = (clamp01(f64::from(d.x) / pad), clamp01(f64::from(d.y) / pad));
                // `move` (ThemeControls.tsx:121-125): the dragged stop to the point, snapped to its start.
                let moved = |dragging: usize| {
                    let p = inside_circle(point);
                    let p = match start.as_ref().and_then(|st| st.get(dragging)) {
                        Some(o) => snap_point_to_start(p, (o.x, o.y), pad),
                        None => p,
                    };
                    with_stop_at(&theme, dragging as f64, p.0, p.1)
                };
                // `Drag::data` keeps the dragged stop for the gesture.
                let dragging = d.data as usize;
                match d.phase {
                    Phase::Down => {
                        let hit = knob_at(&theme.look.stops, point);
                        let dragging = hit.unwrap_or(selected);
                        d.data = dragging as f32;
                        on_select(s, dragging);
                        if let Some(begin) = &on_begin {
                            begin(s);
                        }
                        if hit.is_none() {
                            on_change(s, moved(dragging), false);
                        }
                    }
                    Phase::Move => on_change(s, moved(dragging), false),
                    Phase::Up if d.cancelled() => on_change(s, theme.clone(), true),
                    Phase::Up => on_change(s, moved(dragging), true),
                }
            })
    }
}

/// `LightnessBar` (ThemeControls.tsx:172-192): the lightness of one stop over a bar of its colour.
pub fn lightness_bar<S: 'static>(
    theme: &ProfileTheme,
    index: usize,
    snap_to: Option<f64>,
    on_change: OnTheme<S>,
) -> El {
    let stop = theme.look.stops[index];
    let cells = (0..LIGHTNESS_STEPS).map(|i| {
        let lightness = i as f64 / (LIGHTNESS_STEPS - 1) as f64;
        el().grow(1.0)
            .fill(theme_color(&pad_color(stop.x, stop.y, lightness)))
    });
    let bar = row()
        .h(8.0)
        .radius(capsule(8.0))
        .clip_rounded(capsule(8.0))
        .children(cells);
    let theme = theme.clone();
    let change: OnValue<S> = Rc::new(move |s, v, settle| {
        on_change(s, with_stop_lightness(&theme, index as f64, v), settle)
    });
    el().w(PAD).child(track(Track {
        value: stop_lightness(&stop),
        bar,
        thumb_color: Some(theme_color(&stop.color)),
        tooltip: Some("Brightness".into()),
        snap_to,
        on_change: change,
    }))
}

/// `Labelled` (ThemeControls.tsx:193-202): a small label over `child`.
pub fn labelled(label: &str, child: El) -> El {
    col()
        .gap(space::S)
        .child(Text::new(label).size(TypeSize::Small).lines(1).build())
        .child(child)
}

/// The accent bar of a slider over the switch-off track.
fn amount_bar(value: f64) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    el().w_full()
        .h(4.0)
        .radius(capsule(4.0))
        .fill(roles.switch_off)
        .child(
            ProgressTrack::new(value as f32)
                .height(4.0)
                .tone(|r| r.form_accent)
                .hide_track()
                .build()
                .grow(1.0),
        )
}

/// `Slider` (ThemeControls.tsx:203-249): a labelled amount from 0 to 1, with an optional control after it.
pub struct Slider<S> {
    pub label: String,
    pub value: f64,
    pub on_change: OnValue<S>,
    /// The label sits above the track, not before it.
    pub stacked: bool,
    pub child: Option<El>,
    pub snap_to: Option<f64>,
}

impl<S: 'static> Slider<S> {
    pub fn new(
        label: impl Into<String>,
        value: f64,
        on_change: impl Fn(&mut S, f64, bool) + 'static,
    ) -> Self {
        Slider {
            label: label.into(),
            value,
            on_change: Rc::new(on_change),
            stacked: false,
            child: None,
            snap_to: None,
        }
    }
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }
    pub fn child(mut self, child: El) -> Self {
        self.child = Some(child);
        self
    }
    pub fn snap_to(mut self, value: Option<f64>) -> Self {
        self.snap_to = value;
        self
    }

    pub fn build(self) -> El {
        let track = el().grow(1.0).min_w(0.0).child(track(Track {
            value: self.value,
            bar: amount_bar(self.value),
            thumb_color: None,
            tooltip: None,
            snap_to: self.snap_to,
            on_change: self.on_change,
        }));
        if self.stacked {
            let body = match self.child {
                Some(child) => row()
                    .w_full()
                    .gap(space::M)
                    .items_center()
                    .child(track)
                    .child(child),
                None => track,
            };
            return labelled(&self.label, body);
        }
        row()
            .w_full()
            .gap(space::ML)
            .items_center()
            .child(
                el().w(LABEL)
                    .child(Text::new(self.label).size(TypeSize::Small).lines(1).build()),
            )
            .child(track)
            .children(self.child)
    }
}

/// `AmountSlider` (ThemeControls.tsx:250-260): a bare amount track.
pub fn amount_slider<S: 'static>(
    value: f64,
    tooltip: Option<String>,
    on_change: impl Fn(&mut S, f64, bool) + 'static,
) -> El {
    track(Track {
        value,
        bar: amount_bar(value),
        thumb_color: None,
        tooltip,
        snap_to: None,
        on_change: Rc::new(on_change),
    })
}

/// The parts of a [`track`].
struct Track<S> {
    value: f64,
    bar: El,
    thumb_color: Option<Color>,
    tooltip: Option<String>,
    snap_to: Option<f64>,
    on_change: OnValue<S>,
}

/// `Track` (ThemeControls.tsx:262-324): a press, drag and release report the value under the pointer; a lost
/// gesture settles at the value it started from.
fn track<S: 'static>(t: Track<S>) -> El {
    let Track {
        value,
        bar,
        thumb_color,
        tooltip,
        snap_to,
        on_change,
    } = t;
    let thumb = el()
        .size(THUMB, THUMB)
        .radius(capsule(THUMB))
        .ml(-THUMB / 2.0);
    let thumb = match thumb_color {
        Some(color) => thumb.fill(color).border(2.0, ink::WHITE).child(
            el().absolute(-3.0, -3.0)
                .size(THUMB + 6.0, THUMB + 6.0)
                .radius(capsule(THUMB) + 3.0)
                .border(1.0, knob_outline()),
        ),
        None => thumb.fill(ink::WHITE).border(HAIRLINE_X2, thumb_border()),
    };
    let thumbs = fill_layer(row())
        .items_center()
        .inert()
        .child(el().w_frac(clamp01(value) as f32))
        .child(thumb);
    let inner = col()
        .w_full()
        .h(20.0)
        .justify_center()
        .child(bar)
        .child(thumbs);
    let mut track = el().w_full().px(THUMB / 2.0).child(inner).on_drag(
        move |s: &mut S, d: &mut Drag, _: &mut Tx| {
            // The bar starts after the half-thumb padding (ThemeControls.tsx:279, 290).
            let width = f64::from(d.w - THUMB);
            let mut press = track_press();
            press.grant(width);
            let at = press.at(f64::from(d.x), f64::from(THUMB / 2.0), width, snap_to);
            match d.phase {
                Phase::Up if d.cancelled() => {
                    if press.armed() {
                        on_change(s, value, true);
                    }
                }
                phase => {
                    if let Some(v) = at {
                        on_change(s, v, phase == Phase::Up);
                    }
                }
            }
        },
    );
    if let Some(tooltip) = tooltip {
        track = track.help(tooltip);
    }
    track
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_outside_the_pad_circle_lands_on_its_edge() {
        assert_eq!(inside_circle((0.5, 0.2)), (0.5, 0.2));
        let (x, y) = inside_circle((1.0, 0.5));
        assert!((x - 1.0).abs() < 1e-12 && (y - 0.5).abs() < 1e-12);
        let (x, y) = inside_circle((1.0, 1.0));
        assert!(((x - 0.5).hypot(y - 0.5) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn a_press_hits_a_knob_within_its_radius_and_three_points() {
        let stops = crate::settings::theme::placeholder::placeholder_theme()
            .look
            .stops;
        let (x, y) = (stops[1].x, stops[1].y);
        assert_eq!(knob_at(&stops, (x, y)), Some(1));
        let reach = f64::from(KNOB / 2.0 + 3.0) / f64::from(PAD);
        assert_eq!(knob_at(&stops, (x + reach * 0.99, y)), Some(1));
        assert_eq!(knob_at(&stops, (x + reach * 1.01, y)), None);
    }
}
