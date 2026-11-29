// Ported from ardia apps/browser/src/components/media/SidebarPlayer.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The player at the bottom of the sidebar (`components/media/SidebarPlayer.tsx`): a compact row that expands on
//! hover into the seek bar and the transport controls (A-174 to A-177).
//!
//! Changes from Ardia:
//! - Ardia drives every reveal from one `Animated.Value` progress. Rune animates each property to its target, so
//!   each reveal is its own tween over the slice of the expansion that Ardia maps it to ([`stage`]); a collapse
//!   waits `COLLAPSE_DELAY_MS` as an animation delay instead of a timer.
//! - The slot takes the expanded height as soon as the player expands, and the panel's mask carries the motion,
//!   so the list never stays under the player. Ardia keeps the row height until the expansion lands.
//! - The panel is the kit's `Panel`, or its glass fill when the look turns pane glass on (`SidebarPlayer.tsx:317-323`).
//! - The player reads the seek drag from the session (`SessionLive::drag`), where Ardia lifts `onDragging`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use rune::{Anim, AnimExt, El, col, el, row, text};

use super::fixture::{self, MediaTab, Session, format_time, mute_title, transport_icons};
use super::marquee::{Line, Passes, marquee_group};
use super::mini_player::{
    Trailing, artwork, hover_tracked, hovered, press, tab_favicon, text_width, time_bar,
    time_style, title_and_artist,
};
use super::tokens::media_tokens;
use crate::host::Host;
use crate::sidebar::kit::tokens::{SidebarTokens, sidebar_tokens};
use crate::ui::controls::button::{IconButton, Lit};
use crate::ui::controls::{ClickModifiers, IconSize};
use crate::ui::floating::{GlassFill, GlassState, GlassSurface, Panel, use_glass};
use crate::ui::motion::motion::curve;
use crate::ui::motion::press::{button_motion, press_scale};
use crate::ui::motion::reduce_motion;
use crate::ui::primitives::{dot, symbol};
use crate::ui::theme::Theme;
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius, text_style, weight};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::space;

const ROW_HEIGHT: f32 = 40.0;
const ROW_INSET: f32 = space::S;
const TRAILING_INSET: f32 = space::XS;
const ART: f32 = 28.0;
const LIVE_DOT: f32 = 6.0;
const BUTTON: f32 = 24.0;
const TITLE_HEIGHT: f32 = 16.0;
const ARTIST_HEIGHT: f32 = 14.0;
const TITLE_DROP: f32 = ARTIST_HEIGHT / 2.0;
const SEEK_ROW: f32 = 18.0;
const CONTROLS_ROW: f32 = 32.0;
const CONTROLS_GAP: f32 = space::S;
const CONTROLS_LIFT: f32 = space::S;
const EXPANDED_BOTTOM: f32 = space::XS;
const EXPANDED_HEIGHT: f32 = ROW_HEIGHT + SEEK_ROW + CONTROLS_ROW + EXPANDED_BOTTOM;
const HOVER_SLOP: f32 = space::M;
const EXPAND_MS: f32 = 220.0;
const COLLAPSE_MS: f32 = 180.0;
const COLLAPSE_DELAY_MS: f32 = 160.0;
const UNPIN_MS: f32 = 150.0;

const GROWTH: f32 = EXPANDED_HEIGHT - ROW_HEIGHT;

/// The pin of a player's trailing control (`usePinnedTrailing`).
#[derive(Default)]
struct Pin {
    pinned: bool,
    /// The pin let go while the player is expanded: the trailing control fades out over `UNPIN_MS`.
    fading: bool,
    /// When the player started to expand. Ardia's slot stays `"row"` until the expansion lands.
    opened: Option<Instant>,
}

thread_local! {
    static PINS: RefCell<HashMap<String, Pin>> = RefCell::new(HashMap::new());
    static LITS: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
}

/// The animation of a reveal that Ardia maps to progress `lo..hi` (`useReveal`), for an expansion (`expanded`) or a
/// collapse; instant with reduced motion, as `reduceMotion() !== false`.
fn stage(expanded: bool, lo: f32, hi: f32) -> Anim {
    if reduce_motion() != Some(false) {
        return Anim::INSTANT;
    }
    let span = hi - lo;
    if expanded {
        Anim::from(curve::FADE.tween(span * EXPAND_MS)).delay(lo * EXPAND_MS / 1000.0)
    } else {
        Anim::from(curve::FADE.tween(span * COLLAPSE_MS))
            .delay((COLLAPSE_DELAY_MS + (1.0 - hi) * COLLAPSE_MS) / 1000.0)
    }
}

/// `opacity` reached by the reveal `lo..hi`.
fn reveal(e: El, expanded: bool, lo: f32, hi: f32) -> El {
    e.opacity(if expanded { 1.0 } else { 0.0 })
        .opacity_motion(stage(expanded, lo, hi))
}

fn lit(key: &str) -> Lit {
    LITS.with_borrow_mut(|l| l.entry(key.to_owned()).or_default().clone())
}

/// `Button variant="icon"` of the player.
fn icon_button<S: Host>(
    key: &str,
    icon: &'static str,
    size: IconSize,
    tip: &str,
    on_press: impl Fn() + 'static,
) -> El {
    IconButton::new(icon).size(size).tooltip(tip).build(
        &use_theme(),
        &lit(key),
        move |_: &mut S, _: ClickModifiers| on_press(),
        None,
    )
}

/// The tab of the sidebar player (`useSidebarPlayerTab`, `SidebarPlayer.tsx:83-96`).
pub fn sidebar_player_tab() -> Option<MediaTab> {
    fixture::write(|p| p.sidebar_player_tab().and_then(|id| p.tab(&id).cloned()))
}

/// `usePinnedTrailing` (`SidebarPlayer.tsx:142-160`): the trailing control pins when the pointer reaches it while
/// the player is still a row (not expanded, or expanding for less than `EXPAND_MS`), and fades out when the pointer
/// leaves it. Returns `(pinned, fading)`.
fn pinned_trailing(key: &str, over: bool, want: bool) -> (bool, bool) {
    PINS.with_borrow_mut(|pins| {
        let pin = pins.entry(key.to_owned()).or_default();
        let opened = *pin.opened.get_or_insert_with(Instant::now);
        if !want {
            pin.opened = None;
        }
        let row = !want || opened.elapsed().as_secs_f32() * 1000.0 < EXPAND_MS;
        if over && !pin.pinned && row {
            pin.pinned = true;
        } else if !over && pin.pinned {
            pin.pinned = false;
            pin.fading = want;
        } else if !want {
            pin.fading = false;
        }
        (pin.pinned, pin.fading)
    })
}

/// `SidebarPlayer` (`SidebarPlayer.tsx:291-356`): the player of `tab` in a sidebar `width` points wide. `key` names
/// the instance's hover state; `docked` drops the hover slop below a player at the bottom edge; `expanded` holds the
/// player open (the screen's picture of the expanded state).
pub fn sidebar_player<S: Host>(
    key: &str,
    tab: &MediaTab,
    width: f32,
    docked: bool,
    expanded: bool,
) -> Option<El> {
    let session = tab.session.as_ref()?;
    let theme = use_theme();
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let seeking = session.live.drag.lock().unwrap().is_some();
    let want = expanded || hovered(key) || seeking;
    let trailing_key = format!("{key}:trailing");
    let (pinned, fading) = pinned_trailing(key, hovered(&trailing_key), want);
    let below = if docked { 0.0 } else { HOVER_SLOP };
    let slot = if want { EXPANDED_HEIGHT } else { ROW_HEIGHT };
    let r = radius(RadiusName::Panel);
    let motion = stage(want, 0.0, 1.0);
    let panel = panel(want, width, &theme, &tokens).offset_motion(motion);
    let mut controls = el()
        .pin(Some(0.0), Some(ROW_HEIGHT), None, None)
        .offset(0.0, if want { 0.0 } else { -GROWTH + CONTROLS_LIFT })
        .offset_motion(motion)
        .child(player_controls::<S>(key, tab, session, want, pinned, width));
    if !want {
        controls = controls.inert();
    }
    let close_id = tab.id.clone();
    let mut close =
        reveal(el().pin(None, Some(0.0), Some(0.0), None), want, 0.5, 1.0).child(icon_button::<S>(
            &format!("{key}:close"),
            "xmark",
            IconSize::M,
            "Close Player",
            move || fixture::write(|p| p.dismiss(&close_id)),
        ));
    if !want {
        close = close.inert();
    }
    let room = trailing_room(session);
    let player_row = row()
        .h(ROW_HEIGHT)
        .w(width)
        .items_center()
        .pl(ROW_INSET)
        .pr(TRAILING_INSET)
        .child(player_row::<S>(
            key,
            tab,
            session,
            want,
            width - ROW_INSET - 2.0 * TRAILING_INSET - room,
        ))
        .child(el().w(room).h(BUTTON).child(close));
    let clip = el()
        .pin(Some(0.0), Some(0.0), None, None)
        .size(width, EXPANDED_HEIGHT)
        .clip_rounded(r)
        .offset(0.0, if want { 0.0 } else { GROWTH })
        .offset_motion(motion)
        .child(panel)
        .child(controls)
        .child(player_row);
    let trailing_control = trailing_control::<S>(key, tab, session, want, pinned, fading);
    let trailing = hover_tracked::<S>(
        el().pin(None, None, Some(0.0), Some(0.0))
            .h(ROW_HEIGHT)
            .pr(TRAILING_INSET)
            .center()
            .child(trailing_control),
        &trailing_key,
    );
    let body = el()
        .pin(Some(HOVER_SLOP), None, None, Some(below))
        .size(width, EXPANDED_HEIGHT)
        .child(clip)
        .child(trailing);
    let hover = hover_tracked::<S>(
        el().pin(Some(-HOVER_SLOP), None, None, Some(-below))
            .size(width + 2.0 * HOVER_SLOP, slot + HOVER_SLOP + below)
            .child(body),
        key,
    );
    Some(el().w(width).h(slot).child(hover))
}

/// The panel under the player (`SidebarPlayer.tsx:317-323`): the kit's `Panel`, or its glass fill, raised out of
/// sight above the row until the player expands.
fn panel(want: bool, width: f32, theme: &Theme, tokens: &SidebarTokens) -> El {
    let r = radius(RadiusName::Panel);
    let panel = if use_glass(GlassSurface::Panes) {
        let state = if want {
            GlassState::Lit
        } else {
            GlassState::Rest
        };
        GlassFill::new(r).state(state).build(theme)
    } else {
        let fill = if want {
            tokens.group_fill_emphasized
        } else {
            tokens.group_fill
        };
        Panel::new(r)
            .fill(fill)
            .border(Some(tokens.group_stroke))
            .build()
    };
    panel
        .pin(Some(0.0), Some(0.0), None, None)
        .size(width, EXPANDED_HEIGHT)
        .offset(0.0, if want { 0.0 } else { -GROWTH })
        .inert()
}

/// The trailing control with its fade: hidden while expanded unless the pointer pinned it, and a fade out when the
/// pin is released.
fn trailing_control<S: Host>(
    key: &str,
    tab: &MediaTab,
    session: &Session,
    want: bool,
    pinned: bool,
    fading: bool,
) -> El {
    let anim = if !fading {
        stage(want, 0.0, 0.5)
    } else if reduce_motion() != Some(false) {
        Anim::INSTANT
    } else {
        curve::FADE.tween(UNPIN_MS).into()
    };
    let control = el()
        .opacity(if pinned || !want { 1.0 } else { 0.0 })
        .opacity_motion(anim)
        .child(trailing::<S>(key, tab, session));
    if want && !pinned {
        control.inert()
    } else {
        control
    }
}

/// The width the trailing control takes in the row (`TimeLeftRoom`).
fn trailing_room(session: &Session) -> f32 {
    match session.duration() {
        Some(d) if session.playing() => (text_width(
            &format!("-{}", format_time(d)),
            time_style(TypeSize::Caption),
        ) + 2.0 * space::XS)
            .max(BUTTON),
        _ => BUTTON,
    }
}

/// `TimeLeft` or `PlayButton` (`SidebarPlayer.tsx:172-192`): the time left while playing, which pauses on press, or
/// the play control.
fn trailing<S: Host>(key: &str, tab: &MediaTab, session: &Session) -> El {
    let id = tab.id.clone();
    let toggle = move || fixture::write(|p| p.toggle(&id));
    let playing = session.playing();
    match session.duration() {
        Some(d) if playing => el()
            .h(BUTTON)
            .px(space::XS)
            .center()
            .role("button")
            // shortcut: a fixed name, because the view does not rebuild as the time runs; Ardia names it `{left} left`.
            .label("Time left")
            .help("Pause")
            .focusable(true)
            .on_press(move |_: &mut S| toggle())
            .child(
                text(format!("-{}", format_time(d)))
                    .font(time_style(TypeSize::Caption))
                    .color(media_tokens().secondary)
                    .single_line()
                    .live_text(&session.live.left),
            ),
        _ => play_button::<S>(&format!("{key}:play"), playing, IconSize::M, toggle),
    }
}

fn play_button<S: Host>(
    key: &str,
    playing: bool,
    size: IconSize,
    toggle: impl Fn() + 'static,
) -> El {
    let (icon, tip) = if playing {
        ("pause.fill", "Pause")
    } else {
        ("play.fill", "Play")
    };
    icon_button::<S>(key, icon, size, tip, toggle)
}

/// `PlayerRow` (`SidebarPlayer.tsx:230-271`): the artwork, the live dot, the mute mark and the title, which return
/// to the tab on press (A-176).
fn player_row<S: Host>(key: &str, tab: &MediaTab, session: &Session, want: bool, width: f32) -> El {
    let theme = use_theme();
    let media = media_tokens();
    let art_press = press(
        &format!("{key}:art"),
        true,
        button_motion::CONTROL_PRESS_SCALE,
    );
    let r = radius(RadiusName::Control);
    let art = press_scale(
        el().size(ART, ART)
            .radius(r)
            .clip_rounded(r)
            .fill(media.art_placeholder)
            .center()
            .help("Back to Tab")
            .child(artwork(session, ART).unwrap_or_else(|| tab_favicon(tab, 16.0))),
        &art_press,
    );
    let live = session.duration().is_none();
    let mut text_w = width - ART - space::S;
    let mut e = row().h(ROW_HEIGHT).w(width).items_center().child(art);
    if live {
        e = e.child(el().ml(space::M).label("Live").child(dot(
            LIVE_DOT,
            theme.destructive,
            None,
            None,
        )));
        text_w -= space::M + LIVE_DOT;
    }
    if tab.muted {
        e = e.child(el().ml(space::S).size(13.0, 12.0).center().child(symbol(
            "speaker.slash.fill",
            9.0,
            WeightName::Regular,
            theme.text_secondary,
        )));
        text_w -= space::S + 13.0;
    }
    let (title, artist) = title_and_artist(tab, session);
    let title_style = rune::tok::TextStyle {
        weight: weight(WeightName::Semibold),
        ..text_style(TypeSize::Small)
    };
    let mut line_specs = vec![Line {
        id: "title",
        text: &title,
        style: title_style,
        color: theme.text_primary,
        width: text_w,
        height: TITLE_HEIGHT,
    }];
    if !artist.is_empty() {
        line_specs.push(Line {
            id: "artist",
            text: &artist,
            style: text_style(TypeSize::Caption),
            color: theme.text_secondary,
            width: text_w,
            height: ARTIST_HEIGHT,
        });
    }
    let reset = format!("{title}|{artist}");
    let mut lines = marquee_group(
        &format!("sidebar:{key}"),
        &reset,
        &line_specs,
        if want { Passes::Repeat } else { Passes::Once },
    )
    .into_iter();
    let mut texts = col().ml(space::S).w(text_w).h(TITLE_HEIGHT + ARTIST_HEIGHT);
    if let Some(t) = lines.next() {
        texts = texts.child(el().h(TITLE_HEIGHT).child(t));
    }
    if let Some(a) = lines.next() {
        texts = texts
            .offset(0.0, if want { 0.0 } else { TITLE_DROP })
            .offset_motion(stage(want, 0.0, 1.0))
            .child(reveal(el().h(ARTIST_HEIGHT), want, 0.3, 1.0).child(a));
    }
    let id = tab.id.clone();
    e.child(texts)
        .role("button")
        .label(format!("Back to Tab: {title}"))
        .focusable(true)
        .on_press(move |_: &mut S| fixture::write(|p| p.back_to_tab(&id)))
}

/// `PlayerControls` (`SidebarPlayer.tsx:194-226`): the time bar, and mute, back, play or pause, ahead and Picture in
/// Picture, with the room of Picture in Picture kept when the media has no video.
fn player_controls<S: Host>(
    key: &str,
    tab: &MediaTab,
    session: &Session,
    want: bool,
    pinned: bool,
    width: f32,
) -> El {
    let inset = ROW_INSET + 2.0;
    let inner = width - 2.0 * inset;
    let icons = transport_icons(session.tracks);
    let id = tab.id.clone();
    let key = |k: &str| format!("{key}:{k}");
    let act = |f: fn(&mut fixture::Players, &str)| {
        let id = id.clone();
        move || fixture::write(|p| f(p, &id))
    };
    let mute_icon = if tab.muted {
        "speaker.slash.fill"
    } else {
        "speaker.wave.2.fill"
    };
    let pip = if session.has_video || tab.pip {
        let (icon, tip) = if tab.pip {
            ("pip.exit", "Exit Picture in Picture")
        } else {
            ("pip.enter", "Picture in Picture")
        };
        let mut b = el()
            .opacity(if pinned { 0.0 } else { 1.0 })
            .child(icon_button::<S>(
                &key("pip"),
                icon,
                IconSize::M,
                tip,
                act(|p, id| p.toggle_pip(id)),
            ));
        if pinned {
            b = b.inert();
        }
        b
    } else {
        el().w(BUTTON)
    };
    col()
        .px(inset)
        .child(
            reveal(el().h(SEEK_ROW), want, 0.7, 1.0).child(time_bar::<S>(
                &key("seek"),
                tab,
                session,
                &media_tokens(),
                Trailing::Total,
                inner,
            )),
        )
        .child(
            reveal(
                row()
                    .w(inner)
                    .h(CONTROLS_ROW)
                    .items_center()
                    .justify_between(),
                want,
                0.45,
                1.0,
            )
            .child(icon_button::<S>(
                &key("mute"),
                mute_icon,
                IconSize::M,
                mute_title(tab.muted),
                act(|p, id| p.toggle_mute(id)),
            ))
            .child(
                row()
                    .items_center()
                    .gap(CONTROLS_GAP)
                    .child(icon_button::<S>(
                        &key("back"),
                        icons.back,
                        IconSize::M,
                        icons.back_tip,
                        act(|p, id| p.skip_or_track(id, false)),
                    ))
                    .child(play_button::<S>(
                        &key("toggle"),
                        session.playing(),
                        IconSize::L,
                        act(|p, id| p.toggle(id)),
                    ))
                    .child(icon_button::<S>(
                        &key("ahead"),
                        icons.ahead,
                        IconSize::M,
                        icons.ahead_tip,
                        act(|p, id| p.skip_or_track(id, true)),
                    )),
            )
            .child(pip),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveals_run_in_their_slice_of_the_motion() {
        crate::ui::motion::set_reduce_motion(Some(false));
        let open = stage(true, 0.3, 1.0);
        assert_eq!(
            open,
            Anim::from(curve::FADE.tween(0.7 * EXPAND_MS)).delay(0.3 * EXPAND_MS / 1000.0)
        );
        let close = stage(false, 0.5, 1.0);
        assert_eq!(
            close,
            Anim::from(curve::FADE.tween(0.5 * COLLAPSE_MS)).delay(COLLAPSE_DELAY_MS / 1000.0),
            "a collapse waits"
        );
        crate::ui::motion::set_reduce_motion(None);
        assert_eq!(
            stage(true, 0.0, 1.0),
            Anim::INSTANT,
            "unknown or reduced motion is instant"
        );
    }

    #[test]
    fn the_trailing_control_pins_while_the_player_is_still_a_row() {
        assert_eq!(pinned_trailing("t", false, false), (false, false));
        // The pointer reaches the control just as the player starts to expand (the control is inside its hover).
        assert_eq!(
            pinned_trailing("t", true, true),
            (true, false),
            "pins in the row window"
        );
        assert_eq!(
            pinned_trailing("t", false, true),
            (false, true),
            "leaving fades the pin out"
        );
        assert_eq!(pinned_trailing("t", false, false), (false, false));
        PINS.with_borrow_mut(|p| {
            p.get_mut("t").unwrap().opened =
                Some(Instant::now() - std::time::Duration::from_secs(1))
        });
        assert_eq!(
            pinned_trailing("t", true, true),
            (false, false),
            "no pin once expanded"
        );
    }
}
