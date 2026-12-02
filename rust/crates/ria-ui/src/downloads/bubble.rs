// Ported from ardia apps/browser/src/components/downloads/Downloads.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The downloads panel (`DownloadsPanel`, `Downloads.tsx:84-187`): a 300 point bubble at the downloads button
//! with Recent Downloads, Clear, the rows and the View all downloads footer.
//!
//! Changes from Ardia:
//! - The bubble is the kit's popover surface ([`popover_surface`]): the popover fill, border, shadow and
//!   material, or pane glass when the look asks for it. Its arrow is a square turned 45 degrees in the popover
//!   fill, clipped to the arrow's 20 by 9 point box.
//! - The panel opens and closes on the kit's popover motion (A-021), scaled about its top corner; Rune keeps the
//!   last list on the leaving panel and takes no input from it.
//! - The outside press is Rune's modal: it closes the panel and reaches nothing under it.

use rune::{El, ScrollSpec, col, el, row, text};

use crate::host::Host;
use crate::route::Route;
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::floating::popover::panel::{INSET, ROW_HEIGHT, ROW_INSET};
use crate::ui::floating::{
    GlassSurface, menu_separator, popover_surface, popover_transition, use_glass,
};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, WeightName, surface_theme, text_style, use_theme, weight};

use super::footer_button::footer_button;
use super::placement::{ARROW_HEIGHT, ARROW_WIDTH, Arrow, Placement, list_max};
use super::row::download_row;
use super::source::{Download, State, WINDOW, update};
use super::tokens::list;

/// The key of the panel.
pub const KEY: &str = "downloads-panel";

/// The arrow of the bubble on its `arrow` edge, at `x` points from the left.
fn arrow(width: f32, x: f32, edge: Arrow) -> El {
    let side = ARROW_HEIGHT * std::f32::consts::SQRT_2;
    let fill = surface_theme(&use_theme()).roles.popover_fill;
    let top = match edge {
        Arrow::Top => ARROW_HEIGHT - side / 2.0,
        _ => -side / 2.0,
    };
    let x = x.clamp(
        ARROW_WIDTH / 2.0,
        (width - ARROW_WIDTH / 2.0).max(ARROW_WIDTH / 2.0),
    );
    el().w(width)
        .h(ARROW_HEIGHT)
        .clip_rounded(0.0)
        .inert()
        .child(
            el().pin(Some(x - side / 2.0), Some(top), None, None)
                .size(side, side)
                .rotate(std::f32::consts::FRAC_PI_4)
                .fill(fill),
        )
}

/// The header: RECENT DOWNLOADS, and Clear while a download is not active.
fn header<S: 'static>(clearable: bool) -> El {
    let theme = use_theme();
    let mut style = text_style(TypeSize::Caption).tracking(list::HEADER_TRACKING);
    style.weight = weight(WeightName::Semibold);
    let title = text("RECENT DOWNLOADS")
        .font(style)
        .color(theme.roles.text_secondary);
    let mut header = row()
        .w_full()
        .h(list::HEADER_HEIGHT)
        .pl(INSET)
        .pr(INSET - list::TEXT_BUTTON_PAD)
        .items_center()
        .child(el().grow(1.0).child(title));
    if clearable {
        header = header.child(TextButton::new("Clear").look(TextLook::Panel).build(
            &theme,
            &Lit::new(false),
            |_: &mut S| {
                update(|f| {
                    f.set_open(false);
                    f.clear(WINDOW);
                })
            },
        ));
    }
    header
}

/// The list, or the empty message.
fn rows<S: 'static>(downloads: &[Download], hovered: Option<&str>, max: f32) -> El {
    if downloads.is_empty() {
        return row().h(ROW_HEIGHT).px(INSET).items_center().child(
            Text::new("No downloads yet")
                .tone(|r| r.text_secondary)
                .build(),
        );
    }
    col()
        .w_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .max_h(max)
        .px(ROW_INSET)
        .children(
            downloads
                .iter()
                .map(|d| download_row::<S>(d, hovered == Some(d.id.as_str()))),
        )
}

/// `DownloadsPanel` at `p`.
pub fn downloads_panel<S: Host>(
    p: &Placement,
    downloads: &[Download],
    hovered: Option<&str>,
) -> El {
    let clearable = downloads.iter().any(|d| d.state != State::Downloading);
    let max = list_max(Some(p));
    let body = popover_surface(use_glass(GlassSurface::Panes), || {
        col()
            .w_full()
            .pt(list::PAD_TOP)
            .pb(list::PAD_BOTTOM)
            .child(header::<S>(clearable))
            .child(rows::<S>(downloads, hovered, max))
            .child(menu_separator())
            .child(footer_button::<S>("View all downloads", |s: &mut S| {
                update(|f| f.set_open(false));
                let ui = s.ui_mut();
                ui.dismiss();
                ui.open(Route::DownloadsPage);
            }))
    })
    .w(p.width);
    let mut bubble = col().w(p.width);
    if p.arrow == Arrow::Top {
        bubble = bubble.child(arrow(p.width, p.arrow_x, Arrow::Top));
    }
    bubble = bubble.child(body);
    if p.arrow == Arrow::Bottom {
        bubble = bubble.child(arrow(p.width, p.arrow_x, Arrow::Bottom));
    }
    bubble
        .modal_tx(true, |_: &mut S, _| update(|f| f.set_open(false)))
        .pin(Some(p.left), p.top, None, p.bottom)
        .key(KEY)
        .transition(popover_transition(false, p.upward()))
}
