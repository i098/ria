// Ported from ardia apps/browser/src/components/toolbar/Toolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::SiteControls` (issue #304): the address field of the toolbar with its Site Controls, Reader, translate
//! and zoom buttons (`FieldButtons`, Toolbar.tsx:190-260), the Site Controls panel that the leading button opens,
//! and the zoom popover. Open it with `RIA_OPEN=site-controls`.
//!
//! Changes from Ardia:
//! - The screen shows one window of [`fixture`]: a row of chips picks the page that the toolbar shows, a chip
//!   stands in for the zoom shortcut that opens the zoom bubble, and the last lines of the fixture log show what
//!   each action would do. With the stores of `ria-app` set ([`fixture::set_store`]), the page is the open tab,
//!   with its stored site settings and the blocker state.
//! - The address field is a plain field with the host. The omnibox (issue of the toolbar) owns the real one.
//! - The zoom bubble closes when the app's poll hook calls [`poll`]. No code calls the poll of a screen yet.

pub mod connection;
pub mod fixture;
pub mod panel;
pub mod parts;
pub mod reader;
pub mod site_extensions;
pub mod tokens;
pub mod translate;
pub mod zoom;

use std::time::Instant;

use rune::{Cx, El, Tx, col, el, row};

use crate::host::Host;
use crate::ui::controls::{Pill, Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::Text;
use crate::ui::theme::{
    Theme, TypeSize, WeightName, space, toolbar_palette, use_theme, use_toolbar_row,
};
use fixture::{BUBBLE_CLOSE, Fixture, Level, fixture, update};
use panel::{cleared_title, site_controls_panel};
use parts::field_button;

/// The space around the screen.
const PAD: f32 = 24.0;
/// The height of the row of page chips, and the space under it.
const CHIPS_H: f32 = 28.0;
const CHIPS_GAP: f32 = 12.0;
/// The width of the address field and the space at its leading edge in the toolbar.
const FIELD_W: f32 = 560.0;
const FIELD_PAD: f32 = 12.0;
/// The log lines shown, newest last.
const LOG_SHOWN: usize = 6;

/// `insecureLevel`: a page whose connection is not secure shows a warning in place of the controls glyph.
fn insecure(f: &Fixture) -> Option<Level> {
    f.current()
        .security
        .as_ref()
        .map(|s| s.level)
        .filter(|l| matches!(l, Level::Insecure | Level::CertificateError))
}

/// The page chips: each shows its page in the toolbar.
fn page_chips<S: 'static>(theme: &Theme, f: &Fixture) -> El {
    row()
        .h(CHIPS_H)
        .gap(space::S)
        .items_center()
        .children(f.tabs.iter().map(|t| {
            let id = t.id.clone();
            Pill::chip(t.id.clone())
                .primary(t.id == f.shown)
                .build(theme, move |_: &mut S| update(|f| f.show_tab(&id)))
                .key(format!("site-page-{}", t.id))
        }))
        .child(
            // shortcut: stands in for the zoom shortcut, which opens the bubble; upgrade when the screen gets keys.
            Pill::chip("Zoom In \u{2318}+")
                .icon("plus.magnifyingglass")
                .build(theme, |_: &mut S| {})
                .key("site-zoom-shortcut")
                .on_press_tx(|_: &mut S, tx: &mut Tx| {
                    update(|f| {
                        let id = f.shown.clone();
                        f.zoom_step(&id, 1);
                        f.zoom_changed_by_user(Instant::now());
                    });
                    tx.wake_after(BUBBLE_CLOSE);
                }),
        )
}

/// The toolbar row: the address field with the Site Controls button, the host, and the Reader, translate and zoom
/// buttons (`FieldButtons`, Toolbar.tsx:255-260).
fn toolbar<S: 'static>(f: &Fixture) -> El {
    let theme = use_theme();
    let palette = toolbar_palette(&theme, None);
    let metrics = use_toolbar_row();
    let tab = f.current();
    let warning = insecure(f);
    let (icon, tooltip) = match warning {
        Some(_) => (
            "lock.open.trianglebadge.exclamationmark.fill",
            "Connection is not secure",
        ),
        None => ("slider.horizontal.3", "Site Controls"),
    };
    let site_button = field_button(
        &theme,
        "site-controls",
        icon,
        &palette,
        f.panel_open,
        (warning == Some(Level::CertificateError)).then_some(theme.roles.destructive),
        tooltip.into(),
        |_: &mut S| update(|f| f.open_panel()),
        None,
    );
    let shown = if f.show_full_url {
        tab.url.clone()
    } else if tab.host().is_empty() {
        tab.title.clone()
    } else {
        ria_core::url::idn::display_host(&tab.host())
    };
    let open = f.zoom.open;
    let field = row()
        .w(FIELD_W)
        .h(metrics.field)
        .px(space::XS)
        .gap(space::XS)
        .items_center()
        .radius(metrics.field_radius)
        .fill(theme.roles.field)
        .border(1.0, theme.roles.field_border)
        .child(site_button)
        .child(
            Text::new(shown)
                .weight(WeightName::Medium)
                .lines(1)
                .build()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(reader::reader_button::<S>(&theme, &palette, tab, false))
        .children(translate::translate_button::<S>(
            &theme, &palette, f, tab, false,
        ))
        .children(zoom::zoom_indicator::<S>(
            &theme, &palette, tab, open, false,
        ));
    row()
        .h(metrics.height)
        .px(FIELD_PAD)
        .items_center()
        .child(field)
}

/// `clearSiteDataAfterConfirm` (`reloadMenu.ts:35-50`): Clear removes the site's data and shows the result under
/// the row; Cancel leaves the row as it was.
fn confirm_clear<S: 'static>(f: &Fixture) -> El {
    let theme = use_theme();
    let host = f.current().host();
    let origin = f.current().origin.clone().unwrap_or_default();
    let answer = move |yes: bool| {
        let origin = origin.clone();
        move |_: &mut S| {
            update(|f| {
                f.confirm_clear = false;
                if yes {
                    let n = f.clear_site_data(&origin);
                    f.cleared = Some(cleared_title(n));
                }
            })
        }
    };
    Dialog::<S>::new(SheetSize::Xs)
        .on_dismiss(|_: &mut S, _| update(|f| f.confirm_clear = false))
        .build("site-clear-confirm", || {
            col()
                .w_full()
                .child(dialog_title(
                    &format!("Clear cookies and site data for {host}?"),
                    None,
                    Some(Subtitle::Text(
                        "You'll be signed out of this site, and its offline data will be deleted."
                            .into(),
                    )),
                ))
                .child(dialog_actions(
                    None,
                    None,
                    vec![
                        Push::new("Cancel").build(&theme, answer(false)),
                        Push::new("Clear")
                            .kind(PushKind::Destructive)
                            .build(&theme, answer(true)),
                    ],
                ))
        })
}

/// The poll of the screen, for the app's poll hook: close the zoom bubble when its clock ran out, else ask for a
/// wake at that time. True when the view must run again.
pub fn poll(tx: &mut Tx) -> bool {
    let now = Instant::now();
    match update(|f| f.zoom.closes_at) {
        Some(at) if at > now => {
            tx.wake_after(at - now);
            false
        }
        _ => update(|f| f.expire_bubble(now)),
    }
}

/// The screen of `Route::SiteControls`.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    if let Some(open) = state.tabs().into_iter().find(|t| t.active) {
        fixture::load_open_tab(&open.title, &open.url);
    }
    let theme = use_theme();
    let f = fixture();
    let metrics = use_toolbar_row();
    let toolbar_top = PAD + CHIPS_H + CHIPS_GAP;
    let panel_top = toolbar_top + metrics.height;
    let field_left = PAD + FIELD_PAD;
    let log = f.log.iter().rev().take(LOG_SHOWN).rev().map(|line| {
        Text::new(line.clone())
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build()
    });
    let content = col()
        .w_full()
        .h_full()
        .padding(PAD)
        .gap(CHIPS_GAP)
        .child(page_chips::<S>(&theme, &f))
        .child(toolbar::<S>(&f))
        .child(el().h(space::XXXL))
        .child(col().gap(space::XS).pl(FIELD_PAD).children(log));
    let mut screen = el()
        .key("site-controls-screen")
        .w_full()
        .h_full()
        .child(content);
    if f.panel_open {
        screen = screen.child(site_controls_panel::<S>(&theme, &f, panel_top, field_left));
    }
    if f.zoom.open {
        let left = field_left + FIELD_W - zoom::ZOOM_POPOVER_WIDTH;
        screen = screen.child(zoom::zoom_panel::<S>(
            &theme,
            f.current(),
            f.zoom.bubble,
            panel_top,
            left,
        ));
    }
    if f.confirm_clear {
        screen = screen.child(confirm_clear::<S>(&f));
    }
    screen
}
