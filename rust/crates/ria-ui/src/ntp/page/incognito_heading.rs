// Ported from ardia apps/browser/src/components/ntp/IncognitoHeading.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The heading of an incognito New Tab page: the eye glasses, "Incognito" and the blurb, above the mark.
//!
//! Changes from Ardia: the heading reports its height through its layout key [`KEY`], which the page reads with
//! `cx.layout`, in the place of the `onHeight` callback.

use rune::{Align, El, TextStyle, col, el, row, text};

use super::layout::heading_top;
use super::tokens::ntp_type;
use crate::ui::primitives::symbol;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{TypeSize, WeightName, font, space, use_theme};

/// `INCOGNITO_ICON` (`IncognitoHeading.tsx:7`).
pub const INCOGNITO_ICON: &str = "eyeglasses";
/// The layout key of the heading.
pub const KEY: &str = "ntp-incognito-heading";

const BLURB: &str = "Pages you visit here aren't saved to your history. Cookies and site data are deleted when you close all Incognito windows.";
const BLURB_MAX_WIDTH: f32 = 460.0;
const ICON: (f32, f32) = (32.0, 28.0);

/// `IncognitoHeading` (`IncognitoHeading.tsx:12-36`): `height` is the measured height, 0 before the first layout,
/// and the heading stays transparent until then.
pub fn view(left: f32, bar_top: f32, width: f32, height: f32) -> El {
    let theme = use_theme();
    let title = row()
        .gap(space::ML)
        .items_center()
        .child(el().size(ICON.0, ICON.1).center().child(symbol(
            INCOGNITO_ICON,
            24.0,
            WeightName::Medium,
            theme.roles.text_primary,
        )))
        .child(
            text("Incognito")
                .font(ntp_type::incognito_title())
                .color(theme.roles.text_primary)
                .truncate(),
        );
    let blurb = text(BLURB)
        .font(TextStyle {
            line_height: prose_line_height::body(),
            ..font(TypeSize::Body)
        })
        .color(theme.roles.text_secondary)
        .wrap()
        .align(Align::Center)
        .max_w(BLURB_MAX_WIDTH);
    col()
        .key(KEY)
        .absolute(left, heading_top(bar_top, height))
        .w(width)
        .items_center()
        .gap(space::S)
        .inert()
        .opacity(if height > 0.0 { 1.0 } else { 0.0 })
        .child(title)
        .child(blurb)
}
