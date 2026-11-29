// Ported from ardia apps/browser/src/components/ntp/PostageStamp.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PostageStamp` and `PostcardPaper`: the stamp of the release notes page and the paper the page is printed on.
//!
//! Changes from Ardia:
//! - The app icon is [`app_icon`], drawn in Rune as the intro draws it, until the bundle carries `app-icon.png`.
//! - The dashed frame is `El::border_dash`; React Native's dashed border draws dashes three strokes long.

use rune::{El, TextStyle, el, text};

use crate::ntp::page::tokens::{NtpShadow, color, postage_stamp};
use crate::ui::theme::tokens::hairline;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, font, radius, space, tracking, weight};

/// `StampInk` (`PostageStamp.tsx:9`): `#rrggbbaa` strings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampInk {
    pub frame: &'static str,
    pub ring: &'static str,
    pub label: &'static str,
    pub paper: Option<&'static str>,
}

/// Where the ring sits, from the right and top of the stamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingAt {
    pub right: f32,
    pub top: f32,
}

/// The app icon (`assets/app-icon.png`) at `size` points: a cream tile, the sun and two hills.
// shortcut: the same drawing as `onboarding::intro::intro::app_icon`, which is private to the intro; share one
// image once the bundle carries `app-icon.png`.
pub fn app_icon(size: f32) -> El {
    let k = size / 96.0;
    let r = size * 0.225;
    let disc = |d: f32, x: f32, y: f32, h: &str| {
        el().size(d * k, d * k)
            .radius(d * k / 2.0)
            .fill(color(h))
            .pin(Some(x * k), Some(y * k), None, None)
    };
    el().size(size, size)
        .radius(r)
        .clip_rounded(r)
        .fill(color("#F7F1E3"))
        .inert()
        .child(disc(36.0, 43.0, 22.0, "#F2B526"))
        .child(disc(96.0, -22.0, 38.0, "#7FA05A"))
        .child(disc(150.0, 6.0, 46.0, "#2C5A40"))
}

/// `PostageStamp` (`PostageStamp.tsx:11-62`): the app icon in a dashed frame, and a tilted postmark ring with a
/// caps label. `tilt` is in degrees.
pub fn postage_stamp(
    icon: f32,
    ring: f32,
    label: &str,
    tilt: f32,
    ink: StampInk,
    ring_at: RingAt,
) -> El {
    let scale = ring / postage_stamp::DRAWN_RING;
    let stroke = postage_stamp::FRAME_STROKE;
    let mut frame = el()
        .padding(space::XS)
        .radius(radius(RadiusName::Control))
        .border(stroke, color(ink.frame))
        .border_dash(stroke * 3.0, stroke * 3.0)
        .child(app_icon(icon));
    if let Some(paper) = ink.paper {
        frame = frame.fill(color(paper));
    }
    let badge = font(TypeSize::Badge);
    let mark = el()
        .pin(None, Some(ring_at.top), Some(ring_at.right), None)
        .size(ring, ring)
        .radius(ring / 2.0)
        .border(postage_stamp::DRAWN_STROKE * scale, color(ink.ring))
        .center()
        .rotate(tilt.to_radians())
        .child(
            text(label)
                .font(TextStyle {
                    size: badge.size * scale,
                    weight: weight(WeightName::Bold),
                    tracking: tracking::CAPS * scale,
                    ..badge
                })
                .color(color(ink.label))
                .truncate(),
        );
    el().inert().child(frame).child(mark)
}

/// `PostcardPaper` (`PostageStamp.tsx:64-84`): tile radius, paper fill and border, and an optional shadow.
pub fn postcard_paper(fill: &str, border: &str, shadow: Option<NtpShadow>) -> El {
    let mut paper = el()
        .radius(radius(RadiusName::Tile))
        .fill(color(fill))
        .border(hairline::PANEL, color(border));
    if let Some(s) = shadow {
        paper = paper.box_shadow(s.rune());
    }
    paper
}
