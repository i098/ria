// Ported from ardia apps/browser/src/components/ntp/Postcard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ReleaseNotesPostcard` and `ReleaseNotesPage`: the tilted postcard that drops in at the top right of the New Tab
//! page when a release has notes, and the release notes page it opens.
//!
//! Changes from Ardia:
//! - [`ReleaseNotes`] is a small struct of `&'static str` until `ria_state::release_notes` lands; [`DEMO_NOTES`]
//!   is the one entry of Ardia's `RELEASE_NOTES` (`state/releaseNotes/releaseNotes.ts:16-31`).
//! - The drop, the dismiss and the page's open and close are Rune transitions: an insertion and a removal on
//!   springs. A dismissed postcard and a closed page leave the tree at once and fade out on the removal.
//! - The page springs from the postcard's place and size, but holds its −1° tilt: a Rune transition has no
//!   rotation, so the 2° → −1° turn of `Postcard.tsx:183` is not animated. The card reaches full opacity with
//!   the spring, not at 30 % of it.
//! - `WindowBackdrop` is a 150° linear gradient between the two artwork colours, without its 0.1 grain.
//! - The `contentBackground` and `hudWindow` vibrancy plates are the Popover system material with the colour
//!   fill on one element, as the kit `Panel` does: Rune draws the material on macOS and the fill elsewhere. The
//!   headless Linux render draws the material in the light mode, where the scrim is a frosted veil and no dim.

use rune::{
    El, ScrollSpec, Spring, SpringPair, SystemMaterial, TextStyle, Transition, col, el, row, text,
};

use super::postage_stamp::{RingAt, StampInk, postage_stamp, postcard_paper};
use super::{act, hovered, set_hovered};
use crate::ntp::page::tokens::{color, ntp_colors, ntp_type, postcard as tokens};
use crate::ui::controls::{Close, CloseLook};
use crate::ui::motion::{curve, duration, motion_allowed};
use crate::ui::primitives::Text;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::tokens::{hairline, profile_color_spec};
use crate::ui::theme::{
    ProfileColor, RadiusName, TypeSize, WeightName, font, mix, radius, space, use_theme,
};

/// One item of the release notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseItem {
    pub title: &'static str,
    pub body: &'static str,
}

/// `ReleaseNotes` (`state/releaseNotes/releaseNotes.ts:8-14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseNotes {
    pub version: &'static str,
    pub date: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub items: &'static [ReleaseItem],
}

/// `RELEASE_NOTES[0]` (`state/releaseNotes/releaseNotes.ts:17-30`).
pub const DEMO_NOTES: ReleaseNotes = ReleaseNotes {
    version: "1.0",
    date: "September 2026",
    title: "Hello, Ardia",
    summary: "The first release: a calm, fast browser that keeps your tabs, your pages and your focus in one place.",
    items: &[
        ReleaseItem {
            title: "A command bar for everything",
            body: "Search, type an address or jump to an open tab from the New Tab page, or from any page with ⌘L.",
        },
        ReleaseItem {
            title: "Split view",
            body: "Drag a tab onto the page to see two or three side by side, stacked or in columns.",
        },
        ReleaseItem {
            title: "Tab groups and pinned tabs",
            body: "Group related tabs, pin the ones you live in, and let Clean Up Tabs tidy the rest.",
        },
        ReleaseItem {
            title: "Picture in Picture that stays out of the way",
            body: "Stash a video at the edge of the screen; click its site name to jump back to the tab.",
        },
        ReleaseItem {
            title: "Bring everything with you",
            body: "Import bookmarks, history, passwords and open tabs from Chrome, Safari, Arc and more.",
        },
        ReleaseItem {
            title: "Profiles with their own colour",
            body: "Keep work and personal apart, each with its own theme on the New Tab page.",
        },
    ],
};

/// `CARD` (`Postcard.tsx:13`).
mod card {
    pub const WIDTH: f32 = 320.0;
    pub const HEIGHT: f32 = 200.0;
    pub const OVERHANG_RIGHT: f32 = 40.0;
    pub const OVERHANG_TOP: f32 = 30.0;
    /// Degrees.
    pub const TILT: f32 = 2.0;
}
const HOVER_SLOP: f32 = 24.0;
const TOOLTIP_HEIGHT: f32 = 28.0;
const TOOLTIP_GAP: f32 = space::XS;
const PAGE_CLOSE: f32 = 23.0;
const PAGE_GUTTER: f32 = 116.0;
const PAGE_GAP: f32 = space::XXXL;
const ARTWORK_TITLE: f32 = 44.0;
/// The drop starts this far above its place (`Postcard.tsx:82`).
const DROP: f32 = -280.0;
const HOVER_SCALE: f32 = 1.05;
const DISMISS_SCALE: f32 = 0.96;
/// The page tilt at rest, in degrees (`Postcard.tsx:183`).
const PAGE_TILT: f32 = -1.0;
const KEY: &str = "ntp-postcard";
pub const TOOLTIP_TEXT: &str = "Latest Release Notes";
pub const OPEN_LABEL: &str = "What's new in Ardia";

/// `cardFrame` (`Postcard.tsx:21-26`): `[x, y, width, height]` in the page.
pub fn card_frame(size: [f32; 2]) -> [f32; 4] {
    [
        size[0] + card::OVERHANG_RIGHT - card::WIDTH,
        -card::OVERHANG_TOP,
        card::WIDTH,
        card::HEIGHT,
    ]
}

/// The postcard hides on a page under 420 points high or 560 points wide (`Postcard.tsx:69`).
pub fn fits(size: [f32; 2]) -> bool {
    size[1] >= 420.0 && size[0] >= 560.0
}

/// `useArtworkColors` (`Postcard.tsx:28-32`): the profile accent mixed toward white and toward night.
fn artwork_colors() -> [rune::Color; 2] {
    let profile = use_theme().profile_color.unwrap_or(ProfileColor::Plum);
    let swatch = profile_color_spec(profile).swatch;
    [
        mix(swatch, color(tokens::ARTWORK_LIGHT), 0.45),
        mix(swatch, color(tokens::ARTWORK_DARK), 0.5),
    ]
}

fn timed(ms: f32) -> Spring {
    Spring::smooth(ms / 1000.0, 0.0)
}

/// `ReleaseNotesPostcard` (`Postcard.tsx:34-110`).
pub fn postcard<S: 'static>(notes: ReleaseNotes, size: [f32; 2], window: &str) -> Option<El> {
    if !fits(size) {
        return None;
    }
    let theme = use_theme();
    let hover = hovered(KEY);
    let frame = card_frame(size);
    let open_window = window.to_owned();
    let open = move |_: &mut S| act(|h| h.open_release_notes(&open_window));
    let face = el()
        .absolute(HOVER_SLOP, HOVER_SLOP)
        .size(card::WIDTH, card::HEIGHT)
        .rotate(card::TILT.to_radians())
        .scale(if hover { HOVER_SCALE } else { 1.0 })
        .scale_motion(curve::ENTER.tween(duration::BASE))
        .radius(radius(RadiusName::Panel))
        .box_shadow(tokens::CARD_SHADOW.rune())
        .role("button")
        .label(OPEN_LABEL)
        .focusable(true)
        .child(artwork(
            notes,
            radius(RadiusName::Panel),
            40.0,
            Some((card::OVERHANG_TOP, card::OVERHANG_RIGHT)),
        ))
        .on_press(open.clone());
    let tip = el()
        .pin(
            Some(0.0),
            Some(HOVER_SLOP + card::HEIGHT + TOOLTIP_GAP),
            Some(0.0),
            None,
        )
        .items_center()
        .opacity(if hover { 1.0 } else { 0.0 })
        .opacity_motion(curve::ENTER.tween(if hover {
            tokens::TOOLTIP_IN
        } else {
            duration::FAST
        }))
        .child(tooltip::<S>(&theme, open));
    let tip = if hover { tip } else { tip.inert() };
    let box_ = el()
        .key(KEY)
        .absolute(frame[0] - HOVER_SLOP, frame[1] - HOVER_SLOP)
        .size(
            card::WIDTH + HOVER_SLOP * 2.0,
            card::HEIGHT + HOVER_SLOP + TOOLTIP_GAP + TOOLTIP_HEIGHT,
        )
        .child(face)
        .child(tip)
        .on_hover_change(|_: &mut S, on, _| set_hovered(KEY, on))
        .no_window_drag();
    Some(box_.transition(drop_in()))
}

/// The drop in (`Postcard.tsx:42-55`) and the dismiss (`Postcard.tsx:62-68`). Reduce Motion places the card at
/// once.
fn drop_in() -> Transition {
    if !motion_allowed() {
        return Transition::none();
    }
    let drop = tokens::DROP_SPRING.rune();
    let fast = timed(duration::BASE);
    Transition::asymmetric(
        Transition::offset(0.0, DROP)
            .combined(Transition::opacity())
            .springs(SpringPair::new(drop, drop)),
        Transition::opacity()
            .combined(Transition::scale(DISMISS_SCALE))
            .springs(SpringPair::new(fast, fast)),
    )
}

/// `Tooltip` (`Postcard.tsx:112-126`): the plate under the card, which opens the page; its close button retires
/// the postcard.
fn tooltip<S: 'static>(theme: &crate::ui::theme::Theme, open: impl Fn(&mut S) + 'static) -> El {
    let colors = ntp_colors(theme.roles.dark);
    row()
        .h(TOOLTIP_HEIGHT)
        .radius(radius(RadiusName::Control))
        .clip_rounded(radius(RadiusName::Control))
        .items_center()
        .pl(space::M)
        .pr(space::XS)
        .system_material(SystemMaterial::Popover)
        .fill(color(colors.postcard_tooltip))
        .role("button")
        .label(TOOLTIP_TEXT)
        .child(
            Text::new(TOOLTIP_TEXT)
                .lines(1)
                .size(TypeSize::Small)
                .weight(WeightName::Medium)
                .color(color(tokens::TOOLTIP_TEXT))
                .build()
                .mr(space::M),
        )
        .child(
            Close::new(CloseLook::Art)
                .tooltip("Dismiss release notes")
                .label("Dismiss release notes")
                .build::<S>(theme, |_| act(|h| h.retire_postcard())),
        )
        .on_press(open)
}

/// `Artwork` (`Postcard.tsx:132-145`): the gradient with the version and "What's new". `hidden` is the top and
/// right of the art that the page edge cuts off.
fn artwork(notes: ReleaseNotes, corner: f32, title_size: f32, hidden: Option<(f32, f32)>) -> El {
    let [light, dark] = artwork_colors();
    let k = title_size / ARTWORK_TITLE;
    let pad = space::XXXL * k;
    let (top, right) = hidden.unwrap_or((0.0, 0.0));
    let version = ntp_type::artwork_version();
    let version = text(format!("ARDIA {}", notes.version))
        .font(TextStyle {
            size: version.size * k,
            tracking: version.tracking * k,
            ..version
        })
        .color(color(tokens::ARTWORK_VERSION))
        .truncate();
    let title = ntp_type::artwork_title(TextStyle {
        size: title_size,
        line_height: title_size * 1.2,
        ..font(TypeSize::Body)
    });
    let title = text("What's new")
        .font(TextStyle {
            tracking: title.tracking * k,
            ..title
        })
        .color(color(tokens::ARTWORK_TITLE))
        .truncate();
    col()
        .w_full()
        .h_full()
        .radius(corner)
        .clip_rounded(corner)
        .fill(mix(light, dark, 0.5))
        .linear_gradient(150f32.to_radians(), [(0.0, light), (1.0, dark)])
        .padding(pad)
        .pt(pad + top)
        .pr(pad + right)
        .justify_between()
        .inert()
        .child(version)
        .child(title)
}

/// `ReleaseNotesPage` (`Postcard.tsx:147-220`): the scrim, and the page that springs from the postcard.
pub fn release_page<S: 'static>(notes: ReleaseNotes, size: [f32; 2]) -> El {
    let theme = use_theme();
    let colors = ntp_colors(theme.roles.dark);
    let close = |_: &mut S| act(|h| h.close_release_notes());
    let width = 860f32.min(size[0] - 64.0);
    let height = 520f32.min(size[1] - 64.0).min(width * 0.62);
    let split = width >= 640.0;
    let frame = card_frame(size);
    let from = [
        frame[0] + frame[2] / 2.0 - size[0] / 2.0,
        frame[1] + frame[3] / 2.0 - size[1] / 2.0,
    ];
    let leave = timed(tokens::PAGE_CLOSE);
    let fade = |enter: Spring| {
        if motion_allowed() {
            Transition::opacity().springs(SpringPair::new(enter, leave))
        } else {
            Transition::none()
        }
    };
    let spring = tokens::PAGE_SPRING.rune();
    let scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .system_material(SystemMaterial::Popover)
        .fill(color(colors.release_notes_scrim))
        .label("Close release notes")
        .on_press(close)
        .transition(fade(spring));
    let art = el().child(artwork(notes, radius(RadiusName::Control), 46.0, None));
    let art = if split {
        art.w_frac(0.46).h_full()
    } else {
        art.w_full().h(150.0)
    };
    let content = if split { row() } else { col() };
    let content = content
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(PAGE_GAP)
        .child(art)
        .child(notes_column(notes));
    let close_button = el()
        .pin(None, Some(-PAGE_CLOSE / 2.0), Some(-PAGE_CLOSE / 2.0), None)
        .child(
            Close::new(CloseLook::Hud)
                .tooltip("Close release notes")
                .label("Close release notes")
                .build::<S>(&theme, close),
        );
    let entrance = if motion_allowed() {
        Transition::asymmetric(
            Transition::offset(from[0], from[1])
                .combined(Transition::scale(card::WIDTH / width))
                .combined(Transition::opacity())
                .springs(SpringPair::new(spring, spring)),
            Transition::opacity().springs(SpringPair::new(leave, leave)),
        )
    } else {
        Transition::none()
    };
    let page = postcard_paper(
        tokens::PAPER,
        tokens::PAPER_BORDER,
        Some(tokens::PAGE_SHADOW),
    )
    .size(width, height)
    .rotate(PAGE_TILT.to_radians())
    .child(content)
    .child(close_button)
    .transition(entrance);
    el().key("ntp-release-page")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(scrim)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(page),
        )
        .no_window_drag()
}

/// The notes column (`Postcard.tsx:192-211`): the stamp, the date, the title, the summary and the items.
fn notes_column(notes: ReleaseNotes) -> El {
    let stamp = postage_stamp(
        54.0,
        58.0,
        "WHAT'S NEW",
        -14.0,
        StampInk {
            frame: tokens::INK_STAMP_BORDER,
            ring: tokens::INK_STAMP_RING,
            label: tokens::INK_TERTIARY,
            paper: Some(tokens::STAMP_FILL),
        },
        RingAt {
            right: 52.0,
            top: 18.0,
        },
    );
    let date = text(notes.date.to_uppercase())
        .font(ntp_type::release_date())
        .color(color(tokens::INK_TERTIARY))
        .mr(PAGE_GUTTER);
    let title = text(notes.title)
        .font(ntp_type::release_title())
        .color(color(tokens::INK))
        .wrap()
        .mt(space::S)
        .mr(PAGE_GUTTER);
    let summary = text(notes.summary)
        .font(TextStyle {
            line_height: prose_line_height::body(),
            ..font(TypeSize::Body)
        })
        .color(color(tokens::INK_SECONDARY))
        .wrap()
        .mt(space::M)
        .mr(PAGE_GUTTER);
    let items = notes.items.iter().map(|item| {
        col()
            .key(item.title)
            .gap(space::XXS)
            .child(
                Text::new(item.title)
                    .size(TypeSize::Body)
                    .weight(WeightName::Semibold)
                    .color(color(tokens::INK))
                    .build(),
            )
            .child(
                text(item.body)
                    .font(ntp_type::release_item_body())
                    .color(color(tokens::INK_BODY))
                    .wrap(),
            )
            .child(
                el().w_full()
                    .h(hairline::PANEL * 2.0)
                    .mt(space::ML)
                    .fill(color(tokens::INK_RULE)),
            )
    });
    let list = el()
        .key("ntp-release-items")
        .grow(1.0)
        .min_h(0.0)
        .mt(space::XL)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().w_full().gap(space::L).pb(space::M).children(items));
    col()
        .grow(1.0)
        .min_h(0.0)
        .pt(space::ML)
        .pr(space::M)
        .child(date)
        .child(title)
        .child(summary)
        .child(list)
        .child(el().pin(None, Some(0.0), Some(0.0), None).child(stamp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_overhangs_the_top_right_corner() {
        assert_eq!(card_frame([1000.0, 700.0]), [720.0, -30.0, 320.0, 200.0]);
    }

    #[test]
    fn a_small_page_hides_the_postcard() {
        assert!(fits([560.0, 420.0]));
        assert!(!fits([559.0, 800.0]));
        assert!(!fits([1000.0, 419.0]));
    }
}
