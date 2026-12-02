// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/LinkScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The link scenes: a link clicked in a chat opening in a small floating window, or as a new tab in the main
//! window (A-257).
//!
//! Changes from Ardia:
//! - Rune takes a maximum width in points, so a bubble's 82% is of the chat column width.

use std::rc::Rc;

use rune::{El, col, el, row};

use super::scene_parts::{
    MINI_SIDE, Mini, desktop, highlight_at, layer, mini_ardia, mini_card, tracker, window,
};
use crate::onboarding::preview_kit::content::{NOTES, TRIP, Tab, tab};
use crate::onboarding::preview_kit::floating::cursor;
use crate::onboarding::preview_kit::geometry::{
    Geo, HAIRLINE, Rect, TOOLBAR_H, at, at_rect, fill, row as row_m, row_y,
};
use crate::onboarding::preview_kit::kit::{crumb, label, lights, size_of, toolbar_band};
use crate::onboarding::preview_kit::look::{Look, pick};
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::SceneProps;
use crate::onboarding::preview_kit::tokens::{MOCK_ART_BLOB_RADIUS, hx, mock_ink, scene_ms};
use crate::ui::theme::{RadiusName, TypeSize, WeightName, radius, space};

/// The inset of the chat column from the chat window's sides.
const CHAT_INSET: f32 = 14.0;

/// `Bubble` (LinkScenes.tsx:15-27) with text: a chat bubble of `text`, on the right when it is `mine`.
fn bubble(g: Geo, look: &Look, chat_w: f32, mine: bool, text: &str) -> El {
    let (bg, ink) = if mine {
        (hx(mock_ink::BUBBLE_MINE), hx(mock_ink::BUBBLE_MINE_TEXT))
    } else {
        (hx(pick(look, mock_ink::BUBBLE)), look.t.text_primary)
    };
    let e = el()
        .max_w(0.82 * (chat_w - 2.0 * CHAT_INSET) * g.s)
        .radius(radius(RadiusName::Sheet) * g.s)
        .px(space::L * g.s)
        .py(space::M * g.s)
        .fill(bg)
        .child(
            label(g, size_of(TypeSize::Small), ink, text)
                .lines(3)
                .build(),
        );
    if mine { e.self_end() } else { e.self_start() }
}

/// The link card bubble of the chat: the article hero, its title and site, flashing when it is pressed.
fn link_bubble(g: Geo, look: &Look, flash: f32) -> El {
    let d = usize::from(look.dark);
    let w = 210.0;
    let art = el().h(70.0 * g.s).fill(hx(NOTES.hero.far[d])).child(
        el().pin(
            Some(0.3 * w * g.s),
            Some(28.0 * g.s),
            Some(-0.2 * w * g.s),
            None,
        )
        .h(120.0 * g.s)
        .radius(MOCK_ART_BLOB_RADIUS * g.s)
        .fill(hx(NOTES.hero.near[d])),
    );
    let text = col()
        .padding(space::M * g.s)
        .gap(space::XXS * g.s)
        .child(
            label(
                g,
                size_of(TypeSize::Small),
                look.t.text_primary,
                "A slow morning on the coast trail",
            )
            .weight(WeightName::Semibold)
            .build(),
        )
        .child(
            label(
                g,
                size_of(TypeSize::Caption),
                look.t.text_secondary,
                "fieldnotes.blog",
            )
            .build(),
        );
    col()
        .self_start()
        .w(w * g.s)
        .radius(radius(RadiusName::Sheet) * g.s)
        .clip_rounded(radius(RadiusName::Sheet) * g.s)
        .fill(hx(pick(look, mock_ink::BUBBLE)))
        .child(art)
        .child(text)
        .child(
            fill(el())
                .fill(mock_ink::PRESS_FLASH.color())
                .opacity(flash),
        )
}

/// `links(little)` (LinkScenes.tsx:29-118).
fn links(sp: &SceneProps, little: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::LINKS);
    let chat = Rect {
        x: 18.0,
        y: 40.0,
        w: 300.0,
        h: g.h - 80.0,
    };
    let ardia = Rect {
        x: 300.0,
        y: 22.0,
        w: g.w - 318.0,
        h: g.h - 44.0,
    };
    let cursor_from = (chat.x + 250.0, chat.y + chat.h - 40.0);
    let cursor_to = (chat.x + 120.0, chat.y + 228.0);
    let float = Rect {
        x: ardia.x + 70.0,
        y: 70.0,
        w: 430.0,
        h: g.h - 120.0,
    };
    let tabs: Vec<Tab> = if little {
        vec![tab(1), tab(3), tab(4)]
    } else {
        vec![tab(1), tab(3), tab(4), tab(0)]
    };
    // Ardia's `Page` fills the card, so the column is sized by the card, not the window.
    let card_w = mini_card(ardia).w;
    let trip = page(g, look, &TRIP, TOOLBAR_H, card_w, Vec::new());
    let main = mini_ardia(
        g,
        look,
        Mini {
            rect: ardia,
            tabs: &tabs,
            sel: Some(if little { 0 } else { 3 }),
            row_fx: Rc::new(move |i, e: El| {
                if !little && i == 3 {
                    e.opacity(t.fade_in(560.0, 240.0))
                        .offset(t.v(&[(560.0, -12.0 * g.s), (860.0, 0.0)]), 0.0)
                } else {
                    e
                }
            }),
            extra: if little {
                Vec::new()
            } else {
                vec![
                    highlight_at(g, look, row_y(0, row_m::TOP), MINI_SIDE - 12.0)
                        .opacity(t.fade_out(560.0, 200.0)),
                ]
            },
            card_content: Some(if little {
                vec![trip]
            } else {
                vec![
                    trip,
                    layer(vec![page(g, look, &NOTES, TOOLBAR_H, card_w, Vec::new())])
                        .opacity(t.fade_in(640.0, 300.0)),
                ]
            }),
        },
    );
    let title = el()
        .pin(Some(0.0), Some(13.0 * g.s), Some(0.0), None)
        .child(
            row().w_full().justify_center().child(
                label(g, size_of(TypeSize::Body), look.t.text_primary, "Sam")
                    .weight(WeightName::Semibold)
                    .build(),
            ),
        );
    let thread = col()
        .pin(
            Some(CHAT_INSET * g.s),
            Some(54.0 * g.s),
            Some(CHAT_INSET * g.s),
            None,
        )
        .gap(space::M * g.s)
        .child(bubble(
            g,
            look,
            chat.w,
            false,
            "Found the trail we talked about",
        ))
        .child(bubble(g, look, chat.w, true, "Send it!"))
        .child(link_bubble(
            g,
            look,
            t.linear(&[(470.0, 0.0), (510.0, 1.0), (700.0, 0.0)]),
        ));
    let chat_window = window(
        g,
        look,
        chat,
        vec![
            fill(el()).fill(hx(pick(look, mock_ink::CHAT))),
            lights(g, 20.0, 20.0),
            at(g, el(), 0.0, 38.0, chat.w, 1.0)
                .h(HAIRLINE)
                .fill(look.t.divider),
            title,
            thread,
        ],
    );
    let mut out = vec![desktop(look), main, chat_window];
    if little {
        let inner = window(
            g,
            look,
            Rect {
                x: 0.0,
                y: 0.0,
                w: float.w,
                h: float.h,
            },
            vec![
                fill(el()).fill(look.page),
                toolbar_band(
                    g,
                    38.0,
                    Some(look.card),
                    Some(look.t.divider),
                    vec![
                        lights(g, 19.0, 19.0),
                        at(
                            g,
                            crumb(g, look, &tab(0), None),
                            84.0,
                            10.0,
                            float.w - 100.0,
                            18.0,
                        ),
                    ],
                ),
                page(g, look, &NOTES, 38.0, float.w, Vec::new()),
            ],
        );
        out.push(
            at_rect(g, el(), float)
                .child(inner)
                .opacity(t.fade_in(560.0, 220.0))
                .offset(0.0, t.v(&[(560.0, 14.0 * g.s), (900.0, 0.0)]))
                .scale(t.v(&[(560.0, 0.9), (900.0, 1.0)])),
        );
    }
    out.push(
        cursor(g)
            .opacity(t.v(&[(60.0, 0.0), (200.0, 1.0), (1150.0, 1.0), (1400.0, 0.0)]))
            .offset(
                t.v(&[(60.0, cursor_from.0 * g.s), (440.0, cursor_to.0 * g.s)]),
                t.v(&[(60.0, cursor_from.1 * g.s), (440.0, cursor_to.1 * g.s)]),
            )
            .scale(t.linear(&[(460.0, 1.0), (500.0, 0.85), (620.0, 1.0)])),
    );
    layer(out)
}

/// `links(true)`: the link opens in a small floating window.
pub fn links_little(sp: &SceneProps) -> El {
    links(sp, true)
}

/// `links(false)`: the link opens as a new tab in the main window.
pub fn links_tab(sp: &SceneProps) -> El {
    links(sp, false)
}
