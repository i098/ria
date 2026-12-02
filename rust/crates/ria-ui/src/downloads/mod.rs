// Ported from ardia apps/browser/src/components/downloads/Downloads.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The screen of `Route::DownloadsPopover` (issue #265): the downloads button in the chrome of the fixture, the
//! downloads panel at it ([`bubble`]) and the magnet of a new download ([`magnet`]).
//!
//! Changes from Ardia:
//! - The chrome around the button is a demonstration over the placeholder data of [`source`]: a top strip, a
//!   left or right sidebar, a sidebar footer, or a closed sidebar with no button. The bar at the bottom picks
//!   the chrome and starts a new download, and its last line says what the last action asked of the system.

pub mod bubble;
pub mod button;
pub mod download_view;
pub mod footer_button;
pub mod magnet;
pub mod placement;
pub mod row;
pub mod source;
pub mod tokens;

use rune::{Cx, El, el, row};

use crate::host::{Host, STRIP_HEIGHT};
use crate::profiles::switcher::dots::PROFILE_DOTS_HEIGHT;
use crate::sidebar::kit::geometry::{LIGHTS_CENTER, SIDEBAR_FOOTER_DOWNLOADS};
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::primitives::Text;
use crate::ui::theme::{Theme, space, use_theme, with_alpha};

use magnet::SIDEBAR_WIDTH;
use placement::{Fallback, place};
use source::{DownloadAnchor, Fixture, WINDOW, fixture, update};

/// The key of the screen; the panel is placed inside its rectangle.
const ROOT: &str = "downloads-popover";

/// The fallback of the chrome of `anchor` (`Downloads.tsx:90-94`).
fn fallback(anchor: DownloadAnchor) -> Fallback {
    Fallback {
        top_strip: anchor.top_strip(),
        footer: anchor.footer(),
        footer_bottom: PROFILE_DOTS_HEIGHT + 2.0,
        sidebar_right: anchor.sidebar_right(),
    }
}

/// The chrome of the fixture with the downloads button in it.
fn chrome<S: 'static>(theme: &Theme, f: &Fixture) -> El {
    let band = with_alpha(theme.roles.text_primary, 0.04);
    let half = SIDEBAR_FOOTER_DOWNLOADS.size / 2.0;
    let lit = Lit::new(false);
    let button = || button::downloads_button::<S>(theme, &lit, f.open);
    let layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let sidebar = |right: bool| {
        let (l, r) = if right {
            (None, Some(0.0))
        } else {
            (Some(0.0), None)
        };
        el().pin(l, Some(0.0), r, Some(0.0))
            .w(SIDEBAR_WIDTH)
            .fill(band)
            .inert()
    };
    let toolbar_top = Some(LIGHTS_CENTER[1] - half);
    let side = SIDEBAR_WIDTH - tokens::flight::SIDEBAR_RIGHT - half;
    match f.anchor {
        DownloadAnchor::TopStrip => layer
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(STRIP_HEIGHT)
                    .fill(band)
                    .inert(),
            )
            .child(el().pin(None, Some(4.0), Some(8.0), None).child(button())),
        DownloadAnchor::SidebarLeft => layer.child(sidebar(false)).child(
            el().pin(Some(side), toolbar_top, None, None)
                .child(button()),
        ),
        DownloadAnchor::SidebarRight => layer.child(sidebar(true)).child(
            el().pin(
                None,
                toolbar_top,
                Some(tokens::flight::SIDEBAR_RIGHT - half),
                None,
            )
            .child(button()),
        ),
        DownloadAnchor::Footer => layer.child(sidebar(false)).child(
            el().pin(
                Some(SIDEBAR_FOOTER_DOWNLOADS.left),
                None,
                None,
                Some(SIDEBAR_FOOTER_DOWNLOADS.bottom),
            )
            .child(button()),
        ),
        DownloadAnchor::Closed => layer,
    }
}

/// The bar of the demonstration: the chrome choices, New Download, and the last note.
fn demo_bar<S: 'static>(theme: &Theme, f: &Fixture) -> El {
    let mut choices = row().gap(space::XS).items_center();
    for anchor in DownloadAnchor::ALL {
        let mut choice = TextButton::new(anchor.name()).look(TextLook::Panel);
        if anchor == f.anchor {
            choice = choice.tone(theme.roles.accent);
        }
        choices = choices.child(choice.build(theme, &Lit::new(false), move |_: &mut S| {
            update(|f| {
                f.anchor = anchor;
                f.set_open(true);
            })
        }));
    }
    choices = choices.child(TextButton::new("New download").look(TextLook::Panel).build(
        theme,
        &Lit::new(false),
        |_: &mut S| update(|f| f.arrive()),
    ));
    let note = if f.note.is_empty() {
        "Press the downloads button, or pick a chrome".to_string()
    } else {
        f.note.clone()
    };
    el().pin(Some(0.0), None, Some(0.0), Some(space::XL)).child(
        rune::col()
            .w_full()
            .items_center()
            .gap(space::XS)
            .child(choices)
            .child(Text::new(note).tone(|r| r.text_secondary).build()),
    )
}

/// The screen of `Route::DownloadsPopover`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let f = fixture();
    let theme = use_theme();
    let root = cx.window_layout(ROOT).unwrap_or([0.0, 0.0, 1200.0, 800.0]);
    let size = [root[2], root[3]];
    // A closed sidebar shows no button, so a rectangle read for it is stale.
    let button = if f.anchor == DownloadAnchor::Closed {
        None
    } else {
        cx.window_layout(button::KEY)
            .map(|b| [b[0] - root[0], b[1] - root[1], b[2], b[3]])
    };
    let open_for = if button.is_some() || f.anchor == DownloadAnchor::Closed {
        std::time::Duration::MAX
    } else {
        f.opened_at.elapsed()
    };
    let mut screen = el()
        .w_full()
        .h_full()
        .key(ROOT)
        .child(chrome::<S>(&theme, &f))
        .child(demo_bar::<S>(&theme, &f));
    if f.open
        && let Some(p) = place(size, button, fallback(f.anchor), open_for)
    {
        let hovered = f.hovered.as_deref();
        screen = screen.child(bubble::downloads_panel::<S>(&p, &f.of(WINDOW), hovered));
    }
    screen.child(magnet::magnet(size, f.anchor, f.flying(), f.slow))
}
