// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/CommandBarScenes.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The command bar and new tab scenes: ⌘L growing the field into the command bar or dropping the centred bar
//! (A-245, A-246), ⌘T opening a blank tab with the New Tab page or the fresh command bar (A-247, A-248), and the
//! new tab landing at the top, the bottom or next to the current tab (A-249).
//!
//! Changes from Ardia:
//! - `keyText` of Ardia returns the Mac text unchanged, so the keys are written as they show.

use rune::El;

use super::scene_parts::{
    PANEL_H, SUGGESTION_H, Std, centred_frame, current, divider, drop, fresh, grow, hero_panel,
    key_press, layer, list_top, selected_url, stack_panel, std_window, suggestion_list, tracker,
};
use crate::onboarding::preview_kit::content::BLANK;
use crate::onboarding::preview_kit::floating::input_row;
use crate::onboarding::preview_kit::geometry::{
    CRUMB_X, FIELD, Rect, row as row_m, row_y, side_card,
};
use crate::onboarding::preview_kit::kit::{
    RowState, caret, highlight, label, new_tab_button, row_rect, rows, size_of, tab_row,
};
use crate::onboarding::preview_kit::mock_pages::new_tab_page;
use crate::onboarding::preview_kit::scene::SceneProps;
use crate::onboarding::preview_kit::tokens::scene_ms;
use crate::ui::theme::{RadiusName, TypeSize, radius, space};

/// `CmdlField` (CommandBarScenes.tsx:15-49): ⌘L grows the address field into the command bar.
pub fn cmdl_field(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::COMMAND_BAR);
    let c = side_card(g);
    let (from, to, input_h, corner) = if sp.opts.address_in_sidebar {
        let to = Rect {
            x: FIELD.x,
            y: FIELD.y,
            w: FIELD.w + 137.0,
            h: 40.0 + 3.0 * SUGGESTION_H + 14.0,
        };
        (FIELD, to, 40.0, radius(RadiusName::Panel))
    } else {
        let from = Rect {
            x: c.x + CRUMB_X - 8.0,
            y: c.y + 6.0,
            w: 300.0,
            h: 30.0,
        };
        let to = Rect {
            x: c.x + CRUMB_X - 40.0,
            y: c.y + 0.5,
            w: 480f32.min(c.w - CRUMB_X + 28.0),
            h: PANEL_H,
        };
        (from, to, 52.0, radius(RadiusName::Hero))
    };
    let (frame, opacity) = grow(&t, from, to, 240.0, 260.0);
    let mut out = std_window(g, look, &sp.opts, Std::default());
    out.push(
        stack_panel(
            g,
            look,
            frame,
            corner,
            vec![
                input_row(g, look, input_h, vec![selected_url(g, look)]),
                divider(g, look),
                suggestion_list(g, look, &t, &current(), 400.0),
            ],
        )
        .opacity(opacity),
    );
    out.push(key_press(g, &t, "⌘L", 0.0));
    layer(out)
}

/// `CmdlCentred` (CommandBarScenes.tsx:51-66): ⌘L drops the centred command bar over the page.
pub fn cmdl_centred(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::COMMAND_BAR);
    let mut out = std_window(g, look, &sp.opts, Std::default());
    out.push(drop(
        &t,
        g,
        240.0,
        hero_panel(
            g,
            look,
            centred_frame(g),
            vec![
                input_row(g, look, 52.0, vec![selected_url(g, look)]),
                divider(g, look),
                suggestion_list(g, look, &t, &current(), 400.0),
            ],
        ),
    ));
    out.push(key_press(g, &t, "⌘L", 0.0));
    layer(out)
}

/// `NewTabOpensPage` (CommandBarScenes.tsx:68-96): ⌘T adds a selected blank tab and fades in the New Tab page.
pub fn new_tab_opens_page(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::NEW_TAB);
    let c = side_card(g);
    let top = list_top(&sp.opts);
    let mut list =
        vec![highlight(g, look, row_rect(row_y(0, top))).opacity(t.fade_out(360.0, 200.0))];
    list.extend(rows(g, look, 0, 4, None, top, false));
    list.push(
        tab_row(g, look, &BLANK, row_rect(row_y(4, top)), RowState::Selected)
            .opacity(t.fade_in(300.0, 240.0))
            .offset(t.v(&[(300.0, -12.0 * g.s), (600.0, 0.0)]), 0.0),
    );
    list.push(
        new_tab_button(g, look, row_y(4, top))
            .offset(0.0, t.v(&[(300.0, 0.0), (600.0, row_m::PITCH * g.s)])),
    );
    list.push(key_press(g, &t, "⌘T", 0.0));
    layer(std_window(
        g,
        look,
        &sp.opts,
        Std {
            rows: Some(list),
            card: vec![
                layer(vec![new_tab_page(g, look, 0.0, c.w)]).opacity(t.fade_in(420.0, 300.0)),
            ],
            ..Std::default()
        },
    ))
}

/// `NewTabOpensBar` (CommandBarScenes.tsx:98-117): ⌘T drops the command bar with its fresh suggestions.
pub fn new_tab_opens_bar(sp: &SceneProps) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::NEW_TAB);
    let mut out = std_window(g, look, &sp.opts, Std::default());
    out.push(drop(
        &t,
        g,
        240.0,
        hero_panel(
            g,
            look,
            centred_frame(g),
            vec![
                input_row(
                    g,
                    look,
                    52.0,
                    vec![
                        caret(g, look).mr(space::XXS * g.s),
                        // `BAR_TYPE.floatingField` is `font.title` (`omnibox/tokens.ts:14`).
                        label(
                            g,
                            size_of(TypeSize::Title),
                            look.t.placeholder,
                            "Search or enter address",
                        )
                        .build(),
                    ],
                ),
                divider(g, look),
                suggestion_list(g, look, &t, &fresh(), 400.0),
            ],
        ),
    ));
    out.push(key_press(g, &t, "⌘T", 0.0));
    layer(out)
}

/// Where `newTabAt` puts the new tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    Top,
    Bottom,
    Next,
}

/// `newTabAt(at)` (CommandBarScenes.tsx:119-152).
fn new_tab_at(sp: &SceneProps, at: At) -> El {
    let (g, look) = (sp.g, &*sp.look);
    let t = tracker(sp.p, scene_ms::NEW_TAB_POSITION);
    let list = list_top(&sp.opts);
    let shift_y = t.v(&[(200.0, 0.0), (520.0, row_m::PITCH * g.s)]);
    let shift = |e: El, on: bool| if on { e.offset(0.0, shift_y) } else { e };
    let slot = match at {
        At::Top => 0,
        At::Next => 1,
        At::Bottom => 4,
    };
    let pushed = usize::from(at == At::Next);
    let mut out = vec![
        shift(highlight(g, look, row_rect(row_y(0, list))), at == At::Top)
            .opacity(t.fade_out(280.0, 220.0)),
    ];
    if pushed > 0 {
        out.extend(rows(g, look, 0, 1, None, list, false));
    }
    out.push(shift(
        layer(rows(
            g,
            look,
            pushed,
            4 - pushed,
            None,
            row_y(pushed, list),
            false,
        )),
        at != At::Bottom,
    ));
    let blank = tab_row(
        g,
        look,
        &BLANK,
        row_rect(row_y(slot, list)),
        RowState::Selected,
    );
    out.push(if at == At::Bottom {
        blank
            .opacity(t.fade_in(220.0, 240.0))
            .offset(0.0, t.v(&[(220.0, -8.0 * g.s), (520.0, 0.0)]))
            .scale(t.v(&[(220.0, 0.96), (520.0, 1.0)]))
    } else {
        blank
            .opacity(t.fade_in(320.0, 240.0))
            .offset(t.v(&[(320.0, -12.0 * g.s), (620.0, 0.0)]), 0.0)
    });
    out.push(shift(
        new_tab_button(g, look, row_y(4, list)),
        at != At::Bottom,
    ));
    layer(std_window(
        g,
        look,
        &sp.opts,
        Std {
            rows: Some(out),
            ..Std::default()
        },
    ))
}

/// `newTabAt("bottom")`.
pub fn new_tab_at_bottom(sp: &SceneProps) -> El {
    new_tab_at(sp, At::Bottom)
}

/// `newTabAt("top")`.
pub fn new_tab_at_top(sp: &SceneProps) -> El {
    new_tab_at(sp, At::Top)
}

/// `newTabAt("next")`.
pub fn new_tab_at_next(sp: &SceneProps) -> El {
    new_tab_at(sp, At::Next)
}
