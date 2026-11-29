// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/LifecycleScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab lifecycle scenes: old tabs kept or dimmed and removed after time passes (A-250), the window quitting on
//! ⌘Q and coming back restored or fresh (A-251), and a tab picked in one of two windows updating that window or
//! both (A-252).
//!
//! Changes from Ardia:
//! - Rune scales only uniformly, so a removed row shrinks to 60% as a whole instead of only in height.

use std::rc::Rc;

use rune::{El, el};

use super::scene_parts::{
    MINI_SIDE, Mini, Std, chrome, desktop, highlight_at, key_press, layer, list_top, mini_ardia,
    mini_card, std_window, tracker,
};
use crate::onboarding::preview_kit::content::{BLANK, NOTES, TRIP, Tab, tab};
use crate::onboarding::preview_kit::floating::{cursor, pill};
use crate::onboarding::preview_kit::geometry::{Rect, TOOLBAR_H, row as row_m, row_y, side_card};
use crate::onboarding::preview_kit::kit::{
    RowState, backdrop, card, glyph, label, new_tab_button, row_rect, size_of, tab_row,
};
use crate::onboarding::preview_kit::mock_pages::{new_tab_page, page};
use crate::onboarding::preview_kit::scene::SceneProps;
use crate::onboarding::preview_kit::tokens::scene_ms;
use crate::ui::theme::{TypeSize, WeightName};

/// The rows that count as old in the tidy scenes.
const OLD: [usize; 3] = [1, 3, 4];

/// `tidy(auto)` (LifecycleScenes.tsx:14-46).
fn tidy(sp: &SceneProps, auto: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::TIDY);
    let c = side_card(g);
    let list = list_top(&sp.opts);
    let above = |i: usize| OLD.iter().filter(|&&o| o < i).count();
    let rise = |e: El, n: usize| {
        if auto && n > 0 {
            e.offset(
                0.0,
                t.v(&[(1140.0, 0.0), (1460.0, -(n as f32) * row_m::PITCH * g.s)]),
            )
        } else {
            e
        }
    };
    let mut rows: Vec<El> = (0..6)
        .map(|i| {
            let state = if i == 0 {
                RowState::Selected
            } else {
                RowState::Regular
            };
            let row = tab_row(g, look, &tab(i), row_rect(row_y(i, list)), state);
            if !OLD.contains(&i) {
                rise(row, above(i))
            } else if auto {
                row.opacity(t.v(&[(850.0, 1.0), (1000.0, 0.4), (1060.0, 0.4), (1300.0, 0.0)]))
                    .offset(t.v(&[(1060.0, 0.0), (1300.0, -10.0 * g.s)]), 0.0)
                    .scale(t.v(&[(1060.0, 1.0), (1300.0, 0.6)]))
            } else {
                row
            }
        })
        .collect();
    rows.push(rise(new_tab_button(g, look, row_y(6, list)), 3));
    let place = el().pin(
        None,
        Some((c.y + 54.0) * g.s),
        Some((g.w - c.x - c.w + 16.0) * g.s),
        None,
    );
    rows.push(
        pill(
            g,
            look,
            place,
            vec![
                glyph(
                    g,
                    "clock",
                    13.0,
                    look.t.text_primary,
                    WeightName::Medium,
                    Some(16.0),
                )
                .rotate(t.rad(&[(150.0, 0.0), (850.0, 360.0)])),
                label(
                    g,
                    size_of(TypeSize::Body),
                    look.t.text_primary,
                    "12 hours later",
                )
                .weight_value(500.0)
                .build(),
            ],
        )
        .opacity(t.fade_in(80.0, 220.0))
        .offset(0.0, t.v(&[(80.0, -6.0 * g.s), (360.0, 0.0)])),
    );
    layer(std_window(
        g,
        look,
        &sp.opts,
        Std {
            rows: Some(rows),
            ..Std::default()
        },
    ))
}

/// `tidy(false)`: old tabs stay.
pub fn tidy_keep(sp: &SceneProps) -> El {
    tidy(sp, false)
}

/// `tidy(true)`: old tabs dim and leave, and the rest close up.
pub fn tidy_auto(sp: &SceneProps) -> El {
    tidy(sp, true)
}

/// `quit(fresh)` (LifecycleScenes.tsx:48-78).
fn quit(sp: &SceneProps, fresh: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::QUIT);
    let c = side_card(g);
    let opts = &sp.opts;
    let window = layer(std_window(
        g,
        look,
        opts,
        Std {
            n: 5,
            ..Std::default()
        },
    ));
    let mut out = vec![backdrop(look)];
    out.push(if fresh {
        window
            .opacity(t.v(&[(180.0, 1.0), (420.0, 0.0)]))
            .scale(t.v(&[(180.0, 1.0), (420.0, 0.97)]))
    } else {
        window
            .opacity(t.v(&[(180.0, 1.0), (420.0, 0.0), (760.0, 0.0), (1080.0, 1.0)]))
            .scale(t.v(&[(180.0, 1.0), (420.0, 0.97), (760.0, 0.97), (1080.0, 1.0)]))
    });
    if fresh {
        let mut back = chrome(g, look, opts, 0, None);
        back.push(tab_row(
            g,
            look,
            &BLANK,
            row_rect(row_y(0, list_top(opts))),
            RowState::Selected,
        ));
        back.push(new_tab_button(g, look, row_y(1, list_top(opts))));
        back.push(card(
            g,
            look,
            c,
            None,
            vec![new_tab_page(g, look, 0.0, c.w)],
        ));
        out.push(
            layer(back)
                .opacity(t.v(&[(760.0, 0.0), (1080.0, 1.0)]))
                .scale(t.v(&[(760.0, 0.97), (1080.0, 1.0)])),
        );
    }
    out.push(key_press(g, &t, "⌘Q", 0.0));
    layer(out)
}

/// `quit(false)`: the window comes back as it was.
pub fn quit_restore(sp: &SceneProps) -> El {
    quit(sp, false)
}

/// `quit(true)`: a fresh window comes back.
pub fn quit_fresh(sp: &SceneProps) -> El {
    quit(sp, true)
}

/// `windows(shared)` (LifecycleScenes.tsx:80-132).
fn windows(sp: &SceneProps, shared: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::WINDOWS);
    let w = (g.w - 50.0) / 2.0;
    let h = g.h - 56.0;
    let a = Rect {
        x: 18.0,
        y: 26.0,
        w,
        h,
    };
    let b = Rect {
        x: 32.0 + w,
        y: 30.0,
        w,
        h,
    };
    let list: Vec<Tab> = (0..4).map(tab).collect();
    let other: Vec<Tab> = if shared {
        list.clone()
    } else {
        (4..7).map(tab).collect()
    };
    let from = (a.x + w * 0.62, a.y + h * 0.78);
    let to = (a.x + 70.0, a.y + row_y(2, row_m::TOP) + 14.0);
    // Ardia's `Page` fills the card, so the column is sized by the card, not the window.
    let card_w = mini_card(a).w;
    let first = mini_ardia(
        g,
        look,
        Mini {
            rect: a,
            tabs: &list,
            sel: None,
            row_fx: Rc::new(move |i, e: El| if shared && i == 1 { e.opacity(0.4) } else { e }),
            extra: vec![
                highlight_at(g, look, row_y(0, row_m::TOP), MINI_SIDE - 12.0)
                    .offset(0.0, t.v(&[(520.0, 0.0), (820.0, 2.0 * row_m::PITCH * g.s)])),
            ],
            card_content: Some(vec![
                layer(vec![page(g, look, &NOTES, TOOLBAR_H, card_w, Vec::new())])
                    .opacity(t.fade_out(560.0, 200.0)),
                layer(vec![page(g, look, &TRIP, TOOLBAR_H, card_w, Vec::new())])
                    .opacity(t.fade_in(600.0, 260.0)),
            ]),
        },
    );
    let second = mini_ardia(
        g,
        look,
        Mini {
            rect: b,
            tabs: &other,
            sel: Some(usize::from(shared)),
            row_fx: Rc::new(move |i, e: El| match (shared, i) {
                (true, 0) => e.opacity(t.v(&[(560.0, 0.4), (820.0, 1.0)])),
                (true, 2) => e.opacity(t.v(&[(560.0, 1.0), (820.0, 0.4)])),
                _ => e,
            }),
            extra: Vec::new(),
            card_content: None,
        },
    );
    layer(vec![
        desktop(look),
        first,
        second,
        cursor(g)
            .opacity(t.v(&[(100.0, 0.0), (260.0, 1.0), (1150.0, 1.0), (1380.0, 0.0)]))
            .offset(
                t.v(&[(100.0, from.0 * g.s), (460.0, to.0 * g.s)]),
                t.v(&[(100.0, from.1 * g.s), (460.0, to.1 * g.s)]),
            )
            .scale(t.linear(&[(480.0, 1.0), (520.0, 0.85), (640.0, 1.0)])),
    ])
}

/// `windows(false)`: each window keeps its own tabs.
pub fn windows_separate(sp: &SceneProps) -> El {
    windows(sp, false)
}

/// `windows(true)`: both windows share the tabs and follow the pick.
pub fn windows_shared(sp: &SceneProps) -> El {
    windows(sp, true)
}
