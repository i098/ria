// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/TabScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab layout and address placement scenes: the highlight moving down the sidebar or along the top tabs while
//! the article and breadcrumb swap (A-242, A-243), and the address field moving between the toolbar and the
//! sidebar (A-244).
//!
//! Changes from Ardia:
//! - `addressMove` moves and widens the field plate by its frame, which matches Ardia's translate plus `scaleX`
//!   about the centre at both ends and keeps the plate's corners round in between.

use rune::El;

use super::scene_parts::{layer, list_top, sidebar_nav, swap_crumb, tracker};
use crate::onboarding::preview_kit::content::{NEW_TAB, TRIP, tab};
use crate::onboarding::preview_kit::geometry::{
    CRUMB_X, FIELD, Rect, TOOLBAR_H, at, at_rect, chip, lights_y, row as row_m, row_y, side_card,
    top_card,
};
use crate::onboarding::preview_kit::kit::{
    RowState, backdrop, card, crumb, field_plate, highlight, lights, lights_default, row_rect,
    rows, sidebar_field, tab_row, toolbar, top_tab_plate,
};
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::SceneProps;
use crate::onboarding::preview_kit::tokens::scene_ms;
use rune::el;

/// `TabsSidebar` (TabScenes.tsx:12-60).
pub fn tabs_sidebar(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::TABS);
    let c = side_card(g);
    let top = list_top(&sp.opts);
    let field = sp.opts.address_in_sidebar;
    let lights_at = if field {
        lights_y::FIELD
    } else {
        lights_y::TOOLBAR
    };
    let mut out = vec![backdrop(look), lights(g, 25.0, lights_at)];
    if field {
        out.push(sidebar_nav(g, look));
        out.push(sidebar_field(g, look, &tab(0), Some(el())));
        out.extend(swap_crumb(
            g,
            look,
            &t,
            &tab(0),
            &tab(2),
            660.0,
            FIELD.x + 12.0,
            FIELD.y + 8.0,
        ));
    }
    out.push(
        highlight(g, look, row_rect(row_y(0, top)))
            .opacity(t.fade_in(240.0, 200.0))
            .offset(0.0, t.v(&[(620.0, 0.0), (900.0, 2.0 * row_m::PITCH * g.s)])),
    );
    out.extend((0..5).map(|i| {
        let ms = i as f32 * 70.0;
        let tb = if i == 4 { NEW_TAB } else { tab(i) };
        tab_row(g, look, &tb, row_rect(row_y(i, top)), RowState::Regular)
            .opacity(t.fade_in(ms, 280.0))
            .offset(t.v(&[(ms, -14.0 * g.s), (ms + 320.0, 0.0)]), 0.0)
    }));
    let page_top = if field { 0.0 } else { TOOLBAR_H };
    let mut inside = Vec::new();
    if !field {
        inside.push(toolbar(
            g,
            look,
            c.w,
            &tab(0),
            false,
            false,
            &crate::onboarding::preview_kit::geometry::TOOLBAR_ICONS,
            CRUMB_X,
        ));
        inside.extend(swap_crumb(
            g,
            look,
            &t,
            &tab(0),
            &tab(2),
            660.0,
            CRUMB_X,
            12.0,
        ));
    }
    inside.push(
        layer(vec![page(
            g,
            look,
            &crate::onboarding::preview_kit::content::NOTES,
            page_top,
            c.w,
            Vec::new(),
        )])
        .opacity(t.fade_out(660.0, 200.0)),
    );
    inside.push(
        layer(vec![page(g, look, &TRIP, page_top, c.w, Vec::new())])
            .opacity(t.fade_in(700.0, 280.0)),
    );
    out.push(card(g, look, c, None, inside));
    layer(out)
}

/// `TabsTop` (TabScenes.tsx:62-100).
pub fn tabs_top(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::TABS);
    let c = top_card(g);
    let step = chip::W + chip::GAP;
    let mut inside = vec![toolbar(
        g,
        look,
        c.w,
        &tab(0),
        false,
        false,
        &[21.0, 56.0, 92.0],
        CRUMB_X,
    )];
    inside.extend(swap_crumb(
        g,
        look,
        &t,
        &tab(0),
        &tab(2),
        660.0,
        118.0,
        12.0,
    ));
    inside.push(
        layer(vec![page(
            g,
            look,
            &crate::onboarding::preview_kit::content::NOTES,
            TOOLBAR_H,
            c.w,
            Vec::new(),
        )])
        .opacity(t.fade_out(660.0, 200.0)),
    );
    inside.push(
        layer(vec![page(g, look, &TRIP, TOOLBAR_H, c.w, Vec::new())])
            .opacity(t.fade_in(700.0, 280.0)),
    );
    let mut out = vec![
        backdrop(look),
        lights(g, 20.75, lights_y::STRIP),
        card(g, look, c, None, inside),
        top_tab_plate(g, look, chip::X, Vec::new())
            .opacity(t.fade_in(240.0, 200.0))
            .offset(t.v(&[(620.0, 0.0), (900.0, 2.0 * step * g.s)]), 0.0),
    ];
    out.extend((0..4).map(|i| {
        let ms = i as f32 * 70.0;
        let rect = Rect {
            x: chip::X + i as f32 * step,
            y: chip::TOP - 1.0,
            w: chip::W,
            h: row_m::H,
        };
        tab_row(g, look, &tab(i), rect, RowState::Regular)
            .opacity(t.fade_in(ms, 280.0))
            .offset(0.0, t.v(&[(ms, -8.0 * g.s), (ms + 320.0, 0.0)]))
    }));
    layer(out)
}

/// `addressMove(toSidebar)` (TabScenes.tsx:102-142): the field moves from the toolbar to the sidebar, or back.
fn address_move(sp: &SceneProps, to_sidebar: bool) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::ADDRESS);
    let c = side_card(g);
    let m = if to_sidebar {
        t.v(&[(220.0, 0.0), (620.0, 1.0)])
    } else {
        t.v(&[(220.0, 1.0), (620.0, 0.0)])
    };
    let lerp = |a: f32, b: f32| a + (b - a) * m;
    let bar = Rect {
        x: c.x + CRUMB_X - 12.0,
        y: c.y + 3.5,
        w: 320.0,
        h: FIELD.h,
    };
    let plate = Rect {
        x: lerp(bar.x, FIELD.x),
        y: lerp(bar.y, FIELD.y),
        w: lerp(bar.w, FIELD.w),
        h: FIELD.h,
    };
    // The toolbar crumb shows until the move is 45% done, then the field crumb from 55%.
    let crumb_fade = |field_crumb: bool| {
        let k = ((m - 0.45) / 0.1).clamp(0.0, 1.0);
        if field_crumb { k } else { 1.0 - k }
    };
    let mut out = vec![
        backdrop(look),
        lights_default(g).offset(0.0, lerp(0.0, (lights_y::FIELD - lights_y::TOOLBAR) * g.s)),
        sidebar_nav(g, look).opacity(lerp(0.0, 1.0)),
        layer(rows(g, look, 0, 4, Some(0), row_m::TOP, true))
            .offset(0.0, lerp(0.0, (row_m::TOP_WITH_FIELD - row_m::TOP) * g.s)),
        card(
            g,
            look,
            c,
            None,
            vec![
                toolbar(
                    g,
                    look,
                    c.w,
                    &tab(0),
                    false,
                    false,
                    &crate::onboarding::preview_kit::geometry::TOOLBAR_ICONS,
                    CRUMB_X,
                )
                .opacity(lerp(1.0, 0.0)),
                layer(vec![page(
                    g,
                    look,
                    &crate::onboarding::preview_kit::content::NOTES,
                    TOOLBAR_H,
                    c.w,
                    Vec::new(),
                )])
                .offset(0.0, lerp(0.0, -TOOLBAR_H * g.s)),
            ],
        ),
        field_plate(g, look, at_rect(g, el(), plate)).opacity(lerp(0.0, 1.0)),
    ];
    out.extend(
        [300.0, FIELD.w - 24.0]
            .into_iter()
            .enumerate()
            .map(|(i, w)| {
                at(
                    g,
                    crumb(g, look, &tab(0), None),
                    FIELD.x + 12.0,
                    FIELD.y + 8.0,
                    w,
                    18.0,
                )
                .opacity(crumb_fade(i == 1))
                .offset(
                    lerp((c.x + CRUMB_X - FIELD.x - 12.0) * g.s, 0.0),
                    lerp((c.y + 12.0 - FIELD.y - 8.0) * g.s, 0.0),
                )
            }),
    );
    layer(out)
}

/// `addressMove(false)`: the field moves into the toolbar.
pub fn address_toolbar(sp: &SceneProps) -> El {
    address_move(sp, false)
}

/// `addressMove(true)`: the field moves into the sidebar.
pub fn address_sidebar(sp: &SceneProps) -> El {
    address_move(sp, true)
}
