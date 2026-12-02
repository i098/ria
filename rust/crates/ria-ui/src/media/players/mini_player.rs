// Ported from ardia apps/browser/src/components/media/MiniPlayer.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The mini player of a pinned tab's hover card (`components/media/MiniPlayer.tsx`), and the time bar it shares with
//! the sidebar player.
//!
//! Changes from Ardia:
//! - Hover and drag state lives in a thread-local [`View`] instead of `useState`, and the press states of the art,
//!   the unmute dot and the transport buttons stay there across rebuilds.
//! - The time labels and the seek fill are bound to the session's [`LiveText`](rune::LiveText) and
//!   [`Live`](rune::Live) offset, which the fixture's ticker writes; the view does not rebuild while media plays.
//! - The seek bar reads the pointer's own position in the bar (`on_pointer_move_local`) and rounds it to one of
//!   `HOVER_SEGMENTS`, where Ardia lays out 40 hover targets.
//! - An image that fails to load is [`Artwork::Broken`] in the fixture; Ardia learns it from `onError`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use rune::tok::TextStyle;
use rune::{Color, El, Phase, SurfaceFit, Transition, el, row, text};

use super::fixture::{
    self, Artwork, MediaTab, Session, SessionLive, format_time, host_of, time_room, transport_icons,
};
use super::marquee::{Line, Passes, marquee_group};
use super::tokens::{MediaTokens, art_hover_scrim, media_tokens};
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::ui::motion::press::{Press, PressScale, button_motion, press_scale};
use crate::ui::primitives::{dot, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius, text_style, weight};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::{TABULAR_NUMS, ink, space};

pub const MINI_PLAYER_WIDTH: f32 = 320.0;
pub const MINI_PLAYER_HEIGHT: f32 = 76.0;
const INSET: f32 = 10.0;
const ART: f32 = 56.0;
const TEXT_X: f32 = INSET + ART + 12.0;
const CONTROLS_WIDTH: f32 = 88.0;
const HOVER_SEGMENTS: f32 = 40.0;

/// The hover and press state of the players' views, by element key.
#[derive(Default)]
pub(super) struct View {
    hovered: HashMap<String, bool>,
    /// The hover position of each seek bar, as a fraction of the bar.
    seek_hover: HashMap<String, f32>,
    presses: HashMap<String, Press>,
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::new(View::default());
    static FAVICONS: RefCell<HashMap<bool, Rc<PlaceholderFavicons>>> = RefCell::new(HashMap::new());
}

pub(super) fn hovered(key: &str) -> bool {
    VIEW.with_borrow(|v| v.hovered.get(key).copied().unwrap_or(false))
}

pub(super) fn set_hovered(key: &str, on: bool) {
    VIEW.with_borrow_mut(|v| v.hovered.insert(key.to_owned(), on));
}

/// The press state of `key`, made once with `enabled` and `pressed_scale` and configured on each build.
pub(super) fn press(key: &str, enabled: bool, pressed_scale: f32) -> Press {
    VIEW.with_borrow_mut(|v| {
        let p = v
            .presses
            .entry(key.to_owned())
            .or_insert_with(|| PressScale::new(enabled, pressed_scale))
            .clone();
        p.borrow_mut().configure(enabled, pressed_scale);
        p
    })
}

/// `hover` and the press handlers on `e`, for the hover state `key`.
pub(super) fn hover_tracked<S: Host>(e: El, key: &str) -> El {
    let key = key.to_owned();
    e.on_hover_change(move |_: &mut S, on, _| set_hovered(&key, on))
}

/// `<Favicon>` from the placeholder favicons of the theme.
pub(super) fn tab_favicon(tab: &MediaTab, size: f32) -> El {
    let dark = use_theme().dark;
    let src = FAVICONS.with_borrow_mut(|f| {
        f.entry(dark)
            .or_insert_with(|| PlaceholderFavicons::themed(dark))
            .clone()
    });
    let mut props = FaviconProps::new(tab.url.clone());
    props.size = size;
    props.profile_id = Some(tab.profile_id.clone());
    favicon(&*src, &props)
}

/// The artwork of a session, cropped to `size`, fading in when it shows (A-171); `None` without artwork or when it
/// failed to load.
pub(super) fn artwork(session: &Session, size: f32) -> Option<El> {
    match &session.artwork {
        Some(Artwork::Image(px)) => Some(
            el().size(size, size)
                .pixels_fit(px, SurfaceFit::Fill)
                .key(format!("art:{:p}", Arc::as_ptr(&session.live)))
                .transition(Transition::opacity()),
        ),
        _ => None,
    }
}

/// The tabular time label style of `size`.
pub(super) fn time_style(size: TypeSize) -> TextStyle {
    text_style(size).features(TABULAR_NUMS)
}

/// The width of `room` set in `style`.
pub(super) fn text_width(room: &str, style: TextStyle) -> f32 {
    rune::text::measure(room, &[], style, None).0.ceil()
}

/// The title and the artist of a session with Ardia's fallbacks: the tab's title and host.
pub(super) fn title_and_artist(tab: &MediaTab, session: &Session) -> (String, String) {
    let title = if session.title.is_empty() {
        tab.title.clone()
    } else {
        session.title.clone()
    };
    let artist = if session.artist.is_empty() {
        host_of(&tab.url)
    } else {
        session.artist.clone()
    };
    (title, artist)
}

/// `MiniPlayer` (`MiniPlayer.tsx:24-84`): the 320 by 76 player of a pinned tab, or nothing without a session.
pub fn mini_player<S: Host>(
    tab: &MediaTab,
    on_back_to_tab: impl Fn(&mut S) + Clone + 'static,
) -> Option<El> {
    let session = tab.session.as_ref()?;
    let tokens = media_tokens();
    let text_width = MINI_PLAYER_WIDTH - TEXT_X - CONTROLS_WIDTH - 8.0 - INSET;
    let controls_x = MINI_PLAYER_WIDTH - INSET - CONTROLS_WIDTH;
    let icons = transport_icons(session.tracks);
    let playing = session.playing();
    let (title, artist) = title_and_artist(tab, session);
    let reset = format!("{}|{}", session.title, session.artist);
    let title_style = TextStyle {
        weight: weight(WeightName::Semibold),
        ..text_style(TypeSize::Body)
    };
    let mut lines = marquee_group(
        &format!("mini:{}", tab.id),
        &reset,
        &[
            Line {
                id: "title",
                text: &title,
                style: title_style,
                color: tokens.label,
                width: text_width,
                height: 18.0,
            },
            Line {
                id: "artist",
                text: &artist,
                style: text_style(TypeSize::Caption),
                color: tokens.secondary,
                width: text_width,
                height: 16.0,
            },
        ],
        Passes::Repeat,
    )
    .into_iter();
    let skip = if session.tracks { 14.0 } else { 15.0 };
    let id = tab.id.clone();
    let transport = |key: &str,
                     left: f32,
                     width: f32,
                     icon: &str,
                     size: f32,
                     tip: &str,
                     ahead: Option<bool>| {
        let id = id.clone();
        transport_button::<S>(
            &format!("{}:{key}", tab.id),
            left,
            width,
            icon,
            size,
            tip,
            &tokens,
            move || {
                fixture::write(|p| match ahead {
                    Some(ahead) => p.skip_or_track(&id, ahead),
                    None => p.toggle(&id),
                })
            },
        )
    };
    Some(
        el().size(MINI_PLAYER_WIDTH, MINI_PLAYER_HEIGHT)
            .child(album_art::<S>(tab, session, &tokens, on_back_to_tab))
            .child(
                el().pin(Some(TEXT_X), Some(10.0), None, None)
                    .child(lines.next()?),
            )
            .child(
                el().pin(Some(TEXT_X), Some(30.0), None, None)
                    .child(lines.next()?),
            )
            .child(transport(
                "back",
                controls_x,
                16.0,
                icons.back,
                skip,
                icons.back_tip,
                Some(false),
            ))
            .child(transport(
                "toggle",
                controls_x + 32.0,
                24.0,
                if playing { "pause.fill" } else { "play.fill" },
                24.0,
                if playing { "Pause" } else { "Play" },
                None,
            ))
            .child(transport(
                "ahead",
                controls_x + 72.0,
                16.0,
                icons.ahead,
                skip,
                icons.ahead_tip,
                Some(true),
            ))
            .child(
                el().pin(Some(TEXT_X), Some(50.0), None, None)
                    .size(MINI_PLAYER_WIDTH - TEXT_X - INSET, 18.0)
                    .child(time_bar::<S>(
                        &format!("{}:mini:seek", tab.id),
                        tab,
                        session,
                        &tokens,
                        Trailing::Remaining,
                        MINI_PLAYER_WIDTH - TEXT_X - INSET,
                    )),
            ),
    )
}

/// `TransportButton` (`MiniPlayer.tsx:86-119`): a glyph at 0.6 opacity that is whole on hover and 0.82 while pressed,
/// and dips while pressed (A-168).
#[allow(clippy::too_many_arguments)]
fn transport_button<S: Host>(
    key: &str,
    left: f32,
    width: f32,
    icon: &str,
    size: f32,
    tip: &str,
    tokens: &MediaTokens,
    on_press: impl Fn() + 'static,
) -> El {
    let boxed = width.max(size + 4.0);
    let p = press(key, true, button_motion::ICON_PRESS_SCALE);
    let pressed = p.borrow().scale() < 1.0;
    let opacity = match (hovered(key), pressed) {
        (true, true) => 0.82,
        (true, false) => 1.0,
        (false, _) => 0.6,
    };
    let glyph = press_scale(
        el().child(symbol(icon, size, WeightName::Regular, tokens.label)),
        &p,
    );
    hover_tracked::<S>(
        el().pin(Some(left - (boxed - width) / 2.0), Some(9.0), None, None)
            .size(boxed, 38.0)
            .center()
            .opacity(opacity)
            .role("button")
            .label(tip)
            .help(tip)
            .focusable(true)
            .on_press(move |_: &mut S| on_press())
            .child(glyph),
        key,
    )
}

/// `AlbumArt` (`MiniPlayer.tsx:121-190`): the artwork or the favicon, a scrim with the return arrow on hover, and the
/// unmute dot while the tab is muted.
fn album_art<S: Host>(
    tab: &MediaTab,
    session: &Session,
    tokens: &MediaTokens,
    on_back: impl Fn(&mut S) + 'static,
) -> El {
    let key = format!("{}:art", tab.id);
    let art_press = press(&key, true, button_motion::CONTROL_PRESS_SCALE);
    let unmute_press = press(
        &format!("{}:unmute", tab.id),
        tab.muted,
        button_motion::ICON_PRESS_SCALE,
    );
    let r = radius(RadiusName::Tile);
    let mut tile = el()
        .size(ART, ART)
        .radius(r)
        .clip_rounded(r)
        .fill(tokens.art_placeholder)
        .center()
        .child(
            artwork(session, ART)
                .unwrap_or_else(|| el().opacity(0.5).child(tab_favicon(tab, 24.0))),
        );
    if hovered(&key) {
        tile = tile.child(
            el().pin(Some(0.0), Some(0.0), None, None)
                .size(ART, ART)
                .fill(art_hover_scrim())
                .center()
                .inert()
                .child(symbol(
                    "arrow.up.left",
                    16.0,
                    WeightName::Semibold,
                    ink::WHITE,
                )),
        );
    }
    let art = hover_tracked::<S>(
        press_scale(el().size(ART, ART).child(tile), &art_press)
            .role("button")
            .label("Back to Tab")
            .help("Back to Tab")
            .focusable(true)
            .on_press(on_back),
        &key,
    );
    let mut e = el()
        .pin(Some(INSET), Some(INSET), None, None)
        .size(ART, ART)
        .child(art);
    if tab.muted {
        let id = tab.id.clone();
        e = e.child(
            press_scale(
                el().pin(None, None, Some(-5.0), Some(-5.0)).child(dot(
                    20.0,
                    tokens.background,
                    None,
                    Some(symbol(
                        "speaker.slash.fill",
                        10.0,
                        WeightName::Regular,
                        tokens.label,
                    )),
                )),
                &unmute_press,
            )
            .role("button")
            .label("Unmute Site")
            .help("Unmute Site")
            .focusable(true)
            .on_press(move |_: &mut S| fixture::write(|p| p.toggle_mute(&id))),
        );
    }
    e
}

/// What the time bar shows after the seek bar (`TimeBar`, `trailing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trailing {
    /// `-` and the remaining time (the mini player).
    Remaining,
    /// The duration (the sidebar player).
    Total,
}

/// `TimeBar` (`MiniPlayer.tsx:192-239`): the elapsed time, and the seek bar and the trailing time for a known duration,
/// in a row `width` points wide. `key` names the seek bar's hover state.
pub fn time_bar<S: Host>(
    key: &str,
    tab: &MediaTab,
    session: &Session,
    tokens: &MediaTokens,
    trailing: Trailing,
    width: f32,
) -> El {
    let style = time_style(TypeSize::Tiny);
    let live = &session.live;
    let label = |room: String, color: Color| text(room).font(style).color(color).single_line();
    let Some(duration) = session.duration() else {
        return row()
            .w(width)
            .h(18.0)
            .items_center()
            .child(label(time_room(3600.0), tokens.secondary).live_text(&live.elapsed));
    };
    let lead_room = time_room(duration);
    let trail_room = match trailing {
        Trailing::Remaining => format!("-{lead_room}"),
        Trailing::Total => format_time(duration),
    };
    let mut trail = label(trail_room.clone(), tokens.secondary);
    if trailing == Trailing::Remaining {
        trail = trail.live_text(&live.left);
    }
    let bar =
        width - text_width(&lead_room, style) - text_width(&trail_room, style) - 2.0 * space::S;
    row()
        .w(width)
        .h(18.0)
        .items_center()
        .gap(space::S)
        .child(label(lead_room, tokens.secondary).live_text(&live.elapsed))
        .child(seek_bar::<S>(
            key,
            &tab.id,
            live,
            duration,
            tokens,
            bar.max(1.0),
        ))
        .child(trail)
}

/// `SeekBar` (`MiniPlayer.tsx:244-303`): a track with the played fill, a hover fill that leaves with the pointer, and a
/// drag that previews the position and seeks on release (A-172).
fn seek_bar<S: Host>(
    key: &str,
    tab_id: &str,
    live: &Arc<SessionLive>,
    duration: f64,
    tokens: &MediaTokens,
    width: f32,
) -> El {
    const HEIGHT: f32 = 18.0;
    const BAR: f32 = 6.0;
    let key = key.to_owned();
    let r = BAR / 2.0;
    let dragging = live.drag.lock().unwrap().is_some();
    let hover = VIEW.with_borrow(|v| v.seek_hover.get(&key).copied());
    let mut track = el()
        .pin(Some(0.0), Some((HEIGHT - BAR) / 2.0), None, None)
        .size(width, BAR)
        .radius(r)
        .clip_rounded(r)
        .fill(tokens.track)
        .inert()
        .child(
            el().pin(Some(0.0), Some(0.0), None, None)
                .size(width, BAR)
                .radius(r)
                .fill(tokens.fill)
                .live_offset(&live.fill(width)),
        );
    if let (Some(h), false) = (hover, dragging) {
        track = track.child(
            el().pin(Some(0.0), Some(0.0), None, None)
                .size(h * width, BAR)
                .radius(r)
                .fill(tokens.hover_fill),
        );
    }
    let (drag_live, drag_id) = (Arc::clone(live), tab_id.to_owned());
    let (move_key, leave_key) = (key.clone(), key);
    el().size(width, HEIGHT)
        .role("slider")
        .label("Seek")
        .child(track)
        .on_pointer_move_local(move |_: &mut S, e, tx| {
            let at = ((e.x / width * HOVER_SEGMENTS)
                .floor()
                .clamp(0.0, HOVER_SEGMENTS - 1.0)
                + 0.5)
                / HOVER_SEGMENTS;
            // An unchanged segment repaints nothing, so the view need not run again.
            if VIEW.with_borrow_mut(|v| v.seek_hover.insert(move_key.clone(), at)) == Some(at) {
                tx.live_only();
            }
        })
        .on_hover_change(move |_: &mut S, on, _| {
            if !on {
                VIEW.with_borrow_mut(|v| v.seek_hover.remove(&leave_key));
            }
        })
        .on_drag_any(move |d, _| {
            let at = f64::from((d.x / d.w.max(1.0)).clamp(0.0, 1.0));
            match d.phase {
                Phase::Down | Phase::Move => *drag_live.drag.lock().unwrap() = Some(at),
                Phase::Up => {
                    *drag_live.drag.lock().unwrap() = None;
                    if !d.cancelled() {
                        fixture::write(|p| p.seek_to(&drag_id, at * duration));
                    }
                }
            }
            drag_live.publish();
        })
}
