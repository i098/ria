// Ported from ardia apps/browser/src/components/extensions/SidePanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ExtensionSidePanel`: the rail of a window's side panel cards beside the page, with its resize handle (A-269).
//!
//! Changes from Ardia:
//! - The page of a card is a local preview ([`local_page`]), not a web view. It loads when it first lays out, and
//!   its own controls stand in for `window.close()` and `window.open()` from extension code. A hidden card stays
//!   drawn (inert, at opacity 0), which keeps it warm.
//! - The width and opacity spring over `duration.base` ([`timing_spring`]); a tab switch changes them at once.
//! - The More menu runs the fixture's choices ([`SurfacesFixture::run_menu_choice`]).

use rune::{Cursor, Drag, El, Phase, Tx, el, row};

use super::action_popup::{local_page, page_button, page_key};
use super::fixture::{SidePanel, SurfacesFixture, update};
use super::{EXTENSION_PAGE_BACKGROUND, SIDE_PANEL_HEADER_PAD_RIGHT};
use crate::extensions::toolbar::button::extension_menu;
use crate::extensions::toolbar::fixture::icon_pixels;
use crate::extensions::toolbar::tokens::GLYPH;
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::duration;
use crate::ui::primitives::{Divider, Text};
use crate::ui::theme::{WeightName, space, use_theme};

/// `HEADER` (`SidePanel.tsx:20`).
const HEADER: f32 = 40.0;
/// The hit strip of the resize handle, 3 points out past the rail's left edge (`SidePanel.tsx:88`).
const HANDLE_OUT: f32 = 3.0;
const HANDLE_WIDTH: f32 = 7.0;

/// An icon button with the toolbar glyph size (`glyph={GLYPH}`).
fn glyph_button(icon: &'static str) -> IconButton {
    IconButton {
        glyph: Some(GLYPH),
        ..IconButton::new(icon)
    }
}

/// The More button of the card `panel`: the extension menu, anchored at the button.
fn more_button<S: 'static>(f: &SurfacesFixture, panel: &SidePanel) -> El {
    let theme = use_theme();
    let key = format!("extension-side-panel-more-{}", panel.key());
    let ext = f.extension(&panel.extension).cloned();
    let id = panel.extension.clone();
    let anchor = key.clone();
    let button = glyph_button("ellipsis")
        .tooltip("More")
        .build(&theme, &Lit::new(false), |_: &mut S, _| {}, None)
        .on_press_tx(move |_: &mut S, tx: &mut Tx| {
            let Some(ext) = ext.as_ref() else {
                return;
            };
            let id = id.clone();
            tx.popup_menu(
                extension_menu(ext, true),
                anchor.as_str(),
                move |_: &mut S, picked, _| {
                    if let Some(choice) = picked {
                        update(|f| f.run_menu_choice(&id, choice));
                    }
                },
            );
        });
    el().key(key).child(button)
}

/// `PanelCard` (`SidePanel.tsx:100-153`): `current` is the one card that shows and takes input.
fn card<S: 'static>(f: &SurfacesFixture, panel: &SidePanel, current: bool, fading: bool) -> El {
    let theme = use_theme();
    let frame = crate::split_view::frame();
    let key = panel.key();
    let ext = f.extension(&panel.extension);
    let title = ext
        .map(|x| {
            if x.action_title.is_empty() {
                x.name.clone()
            } else {
                x.action_title.clone()
            }
        })
        .unwrap_or_else(|| "Extension".into());
    let icon = ext.and_then(|x| x.action_icon.clone().or(x.icon.clone()));
    let mut header = row()
        .h(HEADER)
        .w_full()
        .items_center()
        .gap(space::M)
        .pl(space::L)
        .pr(SIDE_PANEL_HEADER_PAD_RIGHT);
    if let Some(icon) = icon {
        header = header.child(el().size(16.0, 16.0).pixels(&icon_pixels(&icon)));
    }
    let close = glyph_button("xmark").tooltip("Close Side Panel").build(
        &theme,
        &Lit::new(false),
        |_: &mut S, _| update(|f| f.close_side_panel()),
        None,
    );
    header = header
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .child(Text::new(title).weight(WeightName::Medium).lines(1).build()),
        )
        .child(more_button::<S>(f, panel))
        .child(close);
    let (doc_w, doc_h) = f.page(&panel.url).map_or((0.0, 0.0), |p| p.size);
    let closing = key.clone();
    let controls = vec![
        page_button::<S>("Open Link", |_: &mut S, _| {
            update(|f| f.panel_open_window())
        }),
        page_button::<S>("Close", move |_: &mut S, _| {
            if !fading {
                update(|f| f.close_panel_card(&closing));
            }
        }),
    ];
    let loading = key.clone();
    let page = el()
        .key(page_key(&key))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(EXTENSION_PAGE_BACKGROUND)
        .clip_rounded(0.0)
        .focusable(current)
        .no_focus_ring()
        .label("Extension side panel")
        .child(
            local_page(f.page(&panel.url), doc_w, doc_h, controls).on_layout_tx(
                move |_: &mut S, _, tx: &mut Tx| {
                    if update(|f| f.panel_loaded(&loading)) {
                        tx.focus(page_key(&loading), false);
                    }
                },
            ),
        );
    let radius = frame.radius as f32;
    let card = rune::col()
        .key(format!("extension-side-panel-card-{key}"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(if current { 1.0 } else { 0.0 })
        .radius(radius)
        .clip_rounded(radius)
        .fill(theme.roles.card)
        .child(header)
        .child(Divider::new().build())
        .child(page);
    if current { card } else { card.inert() }
}

/// The resize handle on the rail's left edge: a drag resizes, a double click puts back the default width.
fn handle<S: 'static>() -> El {
    el().key("extension-side-panel-resize")
        .pin(Some(-HANDLE_OUT), Some(0.0), None, Some(0.0))
        .w(HANDLE_WIDTH)
        .cursor(Cursor::ResizeColumn)
        .label("Resize side panel")
        .on_drag(|_: &mut S, d: &mut Drag, tx: &mut Tx| {
            let phase = if d.cancelled() { Phase::Up } else { d.phase };
            update(|f| f.resize(phase, d.dx, d.clicks));
            tx.instant();
        })
}

/// `ExtensionSidePanel` (`SidePanel.tsx:24-98`) of the fixture's window; nothing without a card.
pub fn view<S: 'static>(f: &SurfacesFixture) -> El {
    let window = f.window.as_str();
    let rendered = f.rendered_cards(window);
    if rendered.is_empty() {
        return el();
    }
    let panel = f.shown_panel(window).map(SidePanel::key);
    let width = f.rail_width();
    let room = width + crate::split_view::frame().split_gap as f32;
    let cards = rendered.iter().map(|(p, fading)| {
        let current = match &panel {
            Some(k) => p.key() == *k,
            None => *fading,
        };
        card::<S>(f, p, current, *fading)
    });
    let spring = timing_spring(duration::BASE);
    let inner = el()
        .key("extension-side-panel-cards")
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(width)
        .opacity(if panel.is_some() { 1.0 } else { 0.0 })
        .children(cards)
        .child(handle::<S>());
    let inner = if f.instant {
        inner.instant_changes()
    } else {
        inner.motion(spring)
    };
    let rail = el()
        .key("extension-side-panel")
        .h_full()
        .w(if panel.is_some() { room } else { 0.0 })
        .clip_rounded(0.0)
        .child(inner);
    if f.instant {
        rail.instant_changes()
    } else {
        rail.motion(spring)
    }
}
