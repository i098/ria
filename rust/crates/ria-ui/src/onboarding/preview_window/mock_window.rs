// Ported from ardia apps/browser/src/components/onboarding/previews/MockWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `MockWindow` (MockWindow.tsx): the small browser window that the onboarding draws from the draft settings. It
//! moves its tabs, address and page between the layouts, fades the site colour and the light and dark looks, plays
//! the demo of the focused choice and the badge of the auto appearance.
//!
//! Changes from Ardia:
//! - Ardia lerps one `Animated.Value` per axis (`lay`, `addr`, `site`). Here the window is drawn at the target of
//!   each value: moves are `offset`s on the 400 ms move curve, fades are opacities on the same curve, and the card,
//!   breadcrumb and field plate spring their frame on a 400 ms spring that the whole window inherits. That spring
//!   also eases colour changes, so the accent backdrop crossfades as its bands change colour (A-238).
//! - `useFadeBetween(dark)` mounts the old layer only during the fade. Here both layers are always drawn: the new
//!   one paints on top and fades in, the old one drops to 0 after the fade (A-234).
//! - The demo and badge clocks (`useDemo`) need the frame clock of the owner: its poll calls [`poll`]. A clock
//!   starts at the next poll after it is asked for. Without a poll the scenes rest on their final frame.
//! - `windowCornerRadius()` is a fixed 16 points, as the style stage of the kit.
//! - `ThemeBackdrop` is a native shader in Ardia; [`theme_backdrop`] draws its gradient as a Rune linear gradient,
//!   without grain.
//! - [`sample_mock_settings`] and [`sample_mock_profile`] are the placeholder input of issue #259. Later they read the
//!   onboarding draft and `state/settings/settings`, and `state/profiles` and `state/config`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::Duration;

use rune::{Anim, AnimExt, Color, Cx, El, Spring, Transition, Tx, el};

use crate::onboarding::preview_kit::content::{NOTES, tab};
use crate::onboarding::preview_kit::floating::{pill, pill_place};
use crate::onboarding::preview_kit::geometry::{
    CARD, CRUMB_X, FIELD, Geo, HAIRLINE, Rect, SIDEBAR_ICONS, SIDEBAR_W, STRIP_H, TOOLBAR_H,
    TOOLBAR_ICONS, at, chip, fill, geo, lights_y, row as row_m,
};
use crate::onboarding::preview_kit::kit::{
    NAV_NAMES, NAV_NAMES_SHORT, RowState, card, crumb, field_plate, glyph, label, lights_default,
    nav_icons, rows, size_of, tab_row, toolbar_band, top_tab_plate, window_frame,
};
use crate::onboarding::preview_kit::look::{Look, look_for, pick};
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::{PreviewId, SceneOpts, SceneProps};
use crate::onboarding::preview_kit::timeline::{Demo, Tracker};
use crate::onboarding::preview_kit::tokens::{MockMotion, hx, mock_ink, mock_motion, scene_ms};
use crate::onboarding::preview_scenes::demos::demo_for;
use crate::ui::theme::tokens::profile_color_spec;
use crate::ui::theme::{ProfileColor, TypeSize, WeightName};
use ria_state::settings::{
    Settings, SettingsAddressBar, SettingsAppearance, SettingsCommandBarPlacement,
    SettingsTabLayout,
};
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use ria_state::shared::profile_look::{
    ProfileTheme, resolve_theme, theme_backdrop as backdrop_props,
};
use ria_state::shared::window_layout::{PageFrameSettings, page_frame_inset, page_frame_of};

/// `INSET` (MockWindow.tsx:25): the room around the window for its shadow.
const INSET: (f32, f32, f32) = (8.0, 5.0, 13.0);
/// shortcut: a fixed 16 points (macOS 26); read `windowCornerRadius` from the host when the onboarding window lands.
const WINDOW_CORNER: f32 = 16.0;
/// How long the last demo stays after the focus clears (MockWindow.tsx:96).
const RETAIN_MS: f32 = 240.0;

/// The draft settings a mock window draws: the Dia preset with the default page frame. Later the onboarding draft
/// over `state/settings/settings`.
pub fn sample_mock_settings() -> Settings {
    Settings {
        tab_layout: SettingsTabLayout::Sidebar,
        address_bar: SettingsAddressBar::Toolbar,
        command_bar_placement: SettingsCommandBarPlacement::Field,
        appearance: SettingsAppearance::Light,
        extend_website_color: true,
        ..Settings::default()
    }
}

/// The profile a mock window draws for: its accent, its custom theme and the system appearance.
#[derive(Clone, Debug, PartialEq)]
pub struct MockProfile {
    pub accent: Color,
    pub theme: Option<ProfileTheme>,
    pub system_dark: bool,
}

/// Plum, no custom theme, a light system. Later `state/profiles` and `state/config`.
pub fn sample_mock_profile() -> MockProfile {
    MockProfile {
        accent: profile_color_spec(ProfileColor::Plum).swatch,
        theme: None,
        system_dark: false,
    }
}

/// `Shape` (MockWindow.tsx:27-38): what the settings change in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    top: bool,
    address_in_sidebar: bool,
    appearance: SettingsAppearance,
    site_color: bool,
    frame: f32,
}

fn shape_of(settings: &Settings) -> Shape {
    let top = settings.tab_layout == SettingsTabLayout::Top;
    Shape {
        top,
        address_in_sidebar: !top && settings.address_bar == SettingsAddressBar::Sidebar,
        appearance: settings.appearance,
        site_color: settings.extend_website_color,
        frame: page_frame_inset(&PageFrameSettings {
            page_frame: settings.page_frame.0,
            borderless_mode: settings.borderless_mode,
        }) as f32,
    }
}

fn curve(m: MockMotion) -> Anim {
    m.easing.tween(m.duration).into()
}

/// The spring that the card, breadcrumb, field plate and colours of the window move on.
fn move_spring() -> Spring {
    Spring::smooth(mock_motion::MOVE.duration / 1000.0, 0.0)
}

/// `e` faded to `to` on the move curve.
fn faded(e: El, to: f32) -> El {
    e.opacity(to).opacity_motion(curve(mock_motion::MOVE))
}

/// `e` shifted by `x`, `y` design points on the move curve.
fn moved(g: Geo, e: El, x: f32, y: f32) -> El {
    e.offset(x * g.s, y * g.s)
        .offset_motion(curve(mock_motion::MOVE))
}

/// A scene clock: asked for in the view, started by the next [`poll`].
#[derive(Clone, Copy, Debug)]
struct Run {
    demo: Demo,
    pending: bool,
    ended: bool,
}

impl Run {
    /// A clock of `ms`. Before any poll it rests on its final frame.
    fn new(ms: f32) -> Run {
        Run {
            demo: Demo::new(ms),
            pending: CLOCK.with(Cell::get).is_some(),
            ended: false,
        }
    }

    fn progress(&self, now: f64) -> f32 {
        if self.pending {
            0.0
        } else {
            self.demo.progress(now)
        }
    }

    fn done(&self, now: f64) -> bool {
        self.progress(now) >= 1.0
    }

    /// Start a pending clock at `now`. True while the view must draw again, and once more after the end.
    fn tick(&mut self, now: f64) -> bool {
        if std::mem::replace(&mut self.pending, false) {
            self.demo.set_active(true, now);
            return true;
        }
        self.demo.ends_at(now).is_some() || !std::mem::replace(&mut self.ended, true)
    }
}

/// The clocks of one mock window.
#[derive(Default)]
struct Runs {
    /// `demo` (MockWindow.tsx:93): the demo drawn and its clock.
    demo: Option<(PreviewId, Run)>,
    /// The 240 ms the last demo stays after the focus clears.
    clearing: Option<Run>,
    /// The appearance of the auto badge and its clock.
    badge: Option<(bool, Run)>,
}

impl Runs {
    fn tick(&mut self, now: f64) -> bool {
        let mut busy = false;
        for run in [
            self.demo.as_mut().map(|d| &mut d.1),
            self.clearing.as_mut(),
            self.badge.as_mut().map(|b| &mut b.1),
        ]
        .into_iter()
        .flatten()
        {
            busy |= run.tick(now);
        }
        busy
    }
}

thread_local! {
    /// The frame clock of the last poll, in seconds; `None` until the owner polls.
    static CLOCK: Cell<Option<f64>> = const { Cell::new(None) };
    static RUNS: RefCell<HashMap<String, Runs>> = RefCell::new(HashMap::new());
}

/// The poll of the mock windows, for the poll of the owner (`AppSpec::poll`): `now` is the clock of the frame. It
/// starts the clocks that the views asked for and returns `true` while a demo or badge runs, waking the next frame.
pub fn poll(now: f64, tx: &mut Tx) -> bool {
    CLOCK.with(|c| c.set(Some(now)));
    let busy = RUNS.with(|runs| {
        runs.borrow_mut()
            .values_mut()
            .fold(false, |busy, r| r.tick(now) | busy)
    });
    if busy {
        tx.wake_after(Duration::ZERO);
    }
    busy
}

/// The demo progress and the badge progress of mock `key` for this frame (MockWindow.tsx:93-100, :131).
fn clocks(
    key: &str,
    focus: Option<PreviewId>,
    badge: Option<bool>,
) -> (Option<(PreviewId, f32)>, Option<f32>) {
    let now = CLOCK.with(Cell::get).unwrap_or(0.0);
    RUNS.with(|runs| {
        let mut runs = runs.borrow_mut();
        let r = runs.entry(key.to_owned()).or_default();
        match focus {
            Some(id) => {
                r.clearing = None;
                if r.demo.map(|d| d.0) != Some(id) {
                    r.demo = Some((id, Run::new(demo_for(id).duration)));
                }
            }
            None if r.demo.is_some()
                && r.clearing
                    .get_or_insert_with(|| Run::new(RETAIN_MS))
                    .done(now) =>
            {
                r.demo = None;
                r.clearing = None;
            }
            None => {}
        }
        match badge {
            Some(dark) if r.badge.map(|b| b.0) != Some(dark) => {
                r.badge = Some((dark, Run::new(scene_ms::AUTO_BADGE)));
            }
            Some(_) => {}
            None => r.badge = None,
        }
        (
            r.demo.map(|(id, run)| (id, run.progress(now))),
            r.badge.map(|(_, run)| run.progress(now)),
        )
    })
}

/// The props of a mock window (`MockWindowProps`, MockWindow.tsx:69). `key` names it among the mock windows of the
/// window: its size and clocks are kept under it.
pub struct MockWindow<'a> {
    pub key: &'a str,
    pub settings: &'a Settings,
    pub profile: &'a MockProfile,
    pub focus: Option<PreviewId>,
}

/// `MockWindow` (MockWindow.tsx:71-82): fills its parent, and draws the window once its size is positive.
pub fn mock_window<S: 'static>(cx: &mut Cx<S>, props: MockWindow) -> El {
    let shell = el().key(props.key).w_full().h_full();
    match cx.layout_size(props.key) {
        Some([w, h]) if w > 0.0 && h > 0.0 => shell.child(window(w, h, &props)),
        _ => shell,
    }
}

/// `Window` (MockWindow.tsx:84-122).
fn window(width: f32, height: f32, props: &MockWindow) -> El {
    let inner = (width - INSET.0 * 2.0, height - INSET.1 - INSET.2);
    let g = geo(inner.0, inner.1);
    let shape = shape_of(props.settings);
    let MockProfile {
        accent,
        theme: custom,
        system_dark,
    } = props.profile;
    let dark = shape.appearance == SettingsAppearance::Dark
        || (shape.appearance == SettingsAppearance::Auto && *system_dark);
    let auto = (shape.appearance == SettingsAppearance::Auto).then_some(dark);
    let (demo, badge) = clocks(props.key, props.focus, auto);
    let look = look_for(dark, *accent, None);
    let focused = props.focus.is_some();
    // Both looks, the shown one on top: it fades in, and the other drops out once it has.
    let layer = |is_dark: bool| {
        let shown = is_dark == dark;
        let state = window_state(g, &look_for(is_dark, *accent, None), custom.as_ref(), shape);
        fill(el())
            .paint_order(i16::from(shown))
            .opacity(if shown { 1.0 } else { 0.0 })
            .opacity_motion(if shown {
                curve(mock_motion::FADE)
            } else {
                Anim::INSTANT.delay(mock_motion::FADE.duration / 1000.0)
            })
            .child(state)
    };
    let mut main = fill(el())
        .opacity(if focused { 0.0 } else { 1.0 })
        .opacity_motion(curve(mock_motion::FOCUS))
        .child(layer(false))
        .child(layer(true));
    if let Some(p) = badge {
        // Above both look layers, which order themselves 0 and 1.
        main = main.child(auto_badge(g, &look, p, props.key).paint_order(2));
    }
    let window_key = props.key;
    let mut shown_demo = fill(el())
        .opacity(if focused { 1.0 } else { 0.0 })
        .opacity_motion(curve(mock_motion::FOCUS));
    if let Some((id, p)) = demo {
        let opts = SceneOpts {
            address_in_sidebar: shape.address_in_sidebar,
            system_dark: *system_dark,
            accent: *accent,
            palette: None,
        };
        let props = SceneProps {
            g,
            look: look.clone(),
            p,
            opts,
        };
        // `key={demo}`: a new demo mounts its scene afresh.
        shown_demo = shown_demo.child(
            fill(el())
                .key(format!("{}-demo-{}", window_key, id.as_str()))
                .transition(Transition::none())
                .instant_changes()
                .child((demo_for(id).scene)(&props)),
        );
    }
    let edge = hx(pick(&look, mock_ink::WINDOW_EDGE));
    el().size(width, height).child(window_frame(
        g,
        &look,
        el().absolute(INSET.0, INSET.1).size(inner.0, inner.1),
        edge,
        WINDOW_CORNER,
        vec![main, shown_demo],
    ))
}

/// `AutoBadge` (MockWindow.tsx:130-145): the pill of the auto appearance at progress `p`; its glyph rises, fades
/// in and turns.
fn auto_badge(g: Geo, look: &Look, p: f32, key: &str) -> El {
    let t = Tracker::new(scene_ms::AUTO_BADGE);
    let opacity = t.fade_in(0.0, 220.0).at(p);
    let rise = t.t(&[(0.0, 6.0 * g.s), (300.0, 0.0)]).at(p);
    let turn = t.deg(&[(60.0, -120.0), (700.0, 0.0)]).at(p);
    let (symbol, ink, mode) = if look.dark {
        ("moon.fill", mock_ink::MOON, "Dark")
    } else {
        ("sun.max.fill", mock_ink::SUN, "Light")
    };
    pill(
        g,
        look,
        pill_place(g)
            .key(format!("{key}-auto-badge-{mode}"))
            .transition(Transition::none())
            .instant_changes()
            .opacity(opacity)
            .offset(0.0, rise),
        vec![
            glyph(g, symbol, 14.0, hx(ink), WeightName::Medium, Some(18.0))
                .rotate(turn * PI / 180.0),
            label(
                g,
                size_of(TypeSize::Body),
                look.t.text_primary,
                format!("Auto · {mode} like your {}", PLATFORM_TERMS.computer),
            )
            .weight(WeightName::Medium)
            .build(),
        ],
    )
}

/// `ThemeBackdrop` of a custom theme (`settings/ThemeControls`): its colours as a linear gradient at its angle and
/// opacity, over the accent backdrop.
fn theme_backdrop(theme: &ProfileTheme, dark: bool) -> El {
    let props = backdrop_props(&resolve_theme(theme, dark), dark);
    let colors: Vec<Color> = props
        .theme_colors
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| Color {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: a as f32,
        })
        .collect();
    let last = colors.len().saturating_sub(1).max(1) as f32;
    let stops: Vec<(f32, Color)> = colors
        .iter()
        .enumerate()
        .map(|(i, &c)| (i as f32 / last, c))
        .collect();
    fill(el().inert())
        .opacity(props.theme_opacity as f32)
        .linear_gradient(props.theme_angle as f32 * PI / 180.0, stops)
}

/// `AccentBackdrop` (MockWindow.tsx:147-166): the window tint of the accent, and the custom theme over it. The tint
/// crossfades as its colours spring; the custom theme fades in when it is set and leaves at once.
fn accent_backdrop(look: &Look, custom: Option<&ProfileTheme>) -> El {
    let mut e = fill(el().inert()).child(crate::onboarding::preview_kit::kit::backdrop(look));
    if let Some(theme) = custom {
        let spring = Spring::smooth(mock_motion::FADE.duration / 1000.0, 0.0);
        e = e.child(
            theme_backdrop(theme, look.dark).transition(
                Transition::asymmetric(Transition::opacity(), Transition::none())
                    .springs(rune::SpringPair::new(spring, spring)),
            ),
        );
    }
    e
}

/// The site colour that fills a band when the website colour is on.
fn band_site(look: &Look, on: bool) -> El {
    faded(
        fill(el().inert()).fill(look.site.background.unwrap_or(look.card)),
        f32::from(u8::from(on)),
    )
}

/// `WindowState` (MockWindow.tsx:170-243): the window of `look` in `shape`.
fn window_state(g: Geo, look: &Look, custom: Option<&ProfileTheme>, shape: Shape) -> El {
    let on = |b: bool| f32::from(u8::from(b));
    let (lay, addr, site) = (
        on(shape.top),
        on(shape.address_in_sidebar),
        on(shape.site_color),
    );
    let lerp = |v: f32, a: f32, b: f32| a + (b - a) * v;
    let frame = shape.frame;
    let side_card_x = SIDEBAR_W + (frame - row_m::X).max(0.0);
    let lights_top = lights_y::TOOLBAR - CARD + frame;
    let card_radius =
        page_frame_of(f64::from(frame), f64::from(WINDOW_CORNER), None).radius as f32 * g.s;
    let side_card_w = g.w - side_card_x - frame;
    let step = chip::W + chip::GAP;
    let chips = ((g.w - chip::X - 40.0) / step).floor().clamp(1.0, 4.0) as usize;
    let row_count = ((g.h - row_m::TOP_WITH_FIELD - row_m::PITCH - 20.0) / row_m::PITCH)
        .floor()
        .clamp(1.0, 6.0) as usize;
    let crumb_left = lerp(lay, side_card_x + CRUMB_X, frame + 118.0)
        + lerp(addr, 0.0, FIELD.x + 12.0 - (side_card_x + CRUMB_X));
    let crumb_top =
        lerp(lay, frame + 12.0, STRIP_H + 12.0) + lerp(addr, 0.0, FIELD.y + 8.0 - (frame + 12.0));

    let lights = moved(
        g,
        at(g, el().inert(), 0.0, 0.0, 80.0, 50.0),
        lerp(lay, 0.0, lights_y::STRIP - 25.0),
        lerp(
            lay,
            lights_top - lights_y::TOOLBAR,
            lights_y::STRIP - lights_y::TOOLBAR,
        ) + lerp(addr, 0.0, lights_y::FIELD - lights_top),
    )
    .child(lights_default(g));

    let sidebar = moved(g, faded(fill(el()), 1.0 - lay), lerp(lay, 0.0, -60.0), 0.0)
        .child(faded(
            nav_icons(
                g,
                look.t.icon,
                &SIDEBAR_ICONS,
                lights_y::FIELD,
                &["sidebar.left", "chevron.left", "chevron.right"],
            ),
            addr,
        ))
        .child(
            moved(
                g,
                fill(el()),
                0.0,
                lerp(addr, 0.0, row_m::TOP_WITH_FIELD - row_m::TOP),
            )
            .children(rows(g, look, 0, row_count, Some(0), row_m::TOP, true)),
        )
        .child(faded(
            field_plate(
                g,
                look,
                at(
                    g,
                    el(),
                    crumb_left - 12.0,
                    crumb_top - 8.0,
                    lerp(addr, 320.0, FIELD.w),
                    FIELD.h,
                ),
            ),
            addr,
        ));

    let top_tabs = moved(g, faded(fill(el()), lay), 0.0, lerp(lay, -8.0, 0.0))
        .child(top_tab_plate(
            g,
            look,
            chip::X,
            vec![band_site(look, shape.site_color)],
        ))
        .children((0..chips).map(|i| {
            tab_row(
                g,
                look,
                &tab(i),
                Rect {
                    x: chip::X + i as f32 * step,
                    y: chip::TOP - 1.0,
                    w: chip::W,
                    h: row_m::H,
                },
                RowState::Regular,
            )
        }));

    let card_rect = Rect {
        x: lerp(lay, side_card_x, frame),
        y: lerp(lay, frame, STRIP_H),
        w: lerp(lay, side_card_w, g.w - 2.0 * frame),
        h: lerp(lay, g.h - 2.0 * frame, g.h - STRIP_H - frame),
    };
    let divider = faded(
        el().pin(Some(0.0), None, Some(0.0), Some(0.0))
            .h(HAIRLINE)
            .fill(look.plain.divider),
        1.0 - site,
    );
    let toolbar = faded(
        toolbar_band(
            g,
            TOOLBAR_H,
            Some(look.card),
            None,
            vec![
                band_site(look, shape.site_color),
                faded(
                    nav_icons(g, look.plain.icon, &TOOLBAR_ICONS, 21.2, &NAV_NAMES),
                    1.0 - lay,
                ),
                faded(
                    nav_icons(
                        g,
                        look.plain.icon,
                        &[21.0, 56.0, 92.0],
                        21.2,
                        &NAV_NAMES_SHORT,
                    ),
                    lay,
                ),
                divider,
            ],
        ),
        1.0 - addr,
    );
    let page_card = card(
        g,
        look,
        card_rect,
        None,
        vec![
            moved(g, fill(el()), 0.0, lerp(addr, 0.0, -TOOLBAR_H)).child(page(
                g,
                look,
                &NOTES,
                TOOLBAR_H,
                card_rect.w,
                Vec::new(),
            )),
            toolbar,
        ],
    )
    .radius(card_radius)
    .clip_rounded(card_radius);

    let crumb_el = at(
        g,
        el(),
        crumb_left,
        crumb_top,
        lerp(addr, 300.0, FIELD.w - 24.0),
        18.0,
    )
    .child(crumb(g, look, &tab(0), None));

    fill(el())
        .motion(move_spring())
        .child(accent_backdrop(look, custom))
        .child(lights)
        .child(sidebar)
        .child(top_tabs)
        .child(page_card)
        .child(crumb_el)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_reads_the_layout_and_drops_the_sidebar_address_under_top_tabs() {
        let mut settings = sample_mock_settings();
        let shape = shape_of(&settings);
        assert!(!shape.top && !shape.address_in_sidebar && shape.site_color);
        assert_eq!(shape.frame, CARD);
        settings.address_bar = SettingsAddressBar::Sidebar;
        assert!(shape_of(&settings).address_in_sidebar);
        settings.tab_layout = SettingsTabLayout::Top;
        let top = shape_of(&settings);
        assert!(top.top && !top.address_in_sidebar);
        settings.borderless_mode = true;
        assert_eq!(shape_of(&settings).frame, 0.0);
    }

    #[test]
    fn a_demo_clock_starts_at_the_next_poll_and_the_last_demo_stays_240_ms() {
        let key = "test-mock-clock";
        CLOCK.with(|c| c.set(Some(10.0)));
        let id = PreviewId::CmdlField;
        // Asked for: frame 0 until a poll starts it.
        assert_eq!(clocks(key, Some(id), None).0, Some((id, 0.0)));
        RUNS.with(|r| r.borrow_mut().get_mut(key).unwrap().tick(10.0));
        let half = 10.0 + f64::from(demo_for(id).duration) / 2000.0;
        CLOCK.with(|c| c.set(Some(half)));
        let (_, p) = clocks(key, Some(id), None).0.unwrap();
        assert!((p - 0.5).abs() < 1e-3);
        // The focus clears: the demo stays until 240 ms after the next poll.
        assert!(clocks(key, None, None).0.is_some());
        RUNS.with(|r| r.borrow_mut().get_mut(key).unwrap().tick(half));
        CLOCK.with(|c| c.set(Some(half + 0.1)));
        assert!(clocks(key, None, None).0.is_some());
        CLOCK.with(|c| c.set(Some(half + 0.25)));
        assert!(clocks(key, None, None).0.is_none());
    }

    #[test]
    fn without_a_poll_the_badge_rests_on_its_final_frame() {
        CLOCK.with(|c| c.set(None));
        assert_eq!(clocks("test-mock-still", None, Some(true)).1, Some(1.0));
    }

    #[test]
    fn every_shape_draws_in_both_looks() {
        let profile = MockProfile {
            theme: Some(ria_state::shared::profile_look::starting_theme("#7A3150")),
            ..sample_mock_profile()
        };
        for top in [false, true] {
            for sidebar in [false, true] {
                let mut settings = sample_mock_settings();
                settings.tab_layout = if top {
                    SettingsTabLayout::Top
                } else {
                    SettingsTabLayout::Sidebar
                };
                settings.address_bar = if sidebar {
                    SettingsAddressBar::Sidebar
                } else {
                    SettingsAddressBar::Toolbar
                };
                settings.appearance = SettingsAppearance::Auto;
                window(
                    380.0,
                    272.0,
                    &MockWindow {
                        key: "test-mock-draw",
                        settings: &settings,
                        profile: &profile,
                        focus: Some(PreviewId::SitecolorOn),
                    },
                );
            }
        }
    }
}
