// Ported from ardia apps/browser/src/components/onboarding/previews/scenes/SceneParts.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The parts that the preview scenes share: the window chrome, the standard sidebar window, the key press cue, the
//! suggestion lists, the command bar frames and their grow and drop motion, the breadcrumb swap, the desktop, the
//! app window and the small Ardia window of the two-window scenes.
//!
//! Changes from Ardia:
//! - A scene samples its tracks at the progress `p` ([`tracker`]) and sets the values on the elements, instead of
//!   passing `Animated` interpolations in a `style`.
//! - Rune scales an element only uniformly. [`grow`] moves and resizes the panel frame from `from` to `to`, so the
//!   panel content lays out at the growing size instead of being stretched by `scaleX` and `scaleY`.
//! - A part that takes children in Ardia takes a `Vec<El>`, and a part with an optional child takes an `Option`.

use std::rc::Rc;

use rune::{El, col, el};

use crate::onboarding::preview_kit::content::{Article, NOTES, Suggestion, Tab, tab};
use crate::onboarding::preview_kit::floating::{keycap, panel, suggestion_row};
use crate::onboarding::preview_kit::geometry::{
    CARD, FIELD, Geo, HAIRLINE, Rect, SIDEBAR_ICONS, TOOLBAR_H, at, at_rect, fill, lights_y,
    row as row_m, row_y, side_card,
};
use crate::onboarding::preview_kit::kit::{
    RowState, backdrop, crumb, label, lights, lights_default, nav_icons, rows, selection, size_of,
    tab_row, toolbar, toolbar_default, window_frame,
};
use crate::onboarding::preview_kit::look::{Look, pick};
use crate::onboarding::preview_kit::mock_pages::page;
use crate::onboarding::preview_kit::scene::SceneOpts;
use crate::onboarding::preview_kit::timeline::{Stop, Tracker, crumb_swap, linear};
use crate::onboarding::preview_kit::tokens::{hx, mock_ink};
use crate::ui::theme::{RadiusName, TypeSize, radius, space};

/// `SUGGESTION.listX` (`omnibox/tokens.ts:77`): the inset of a suggestion list.
const SUGGESTION_LIST_X: f32 = 8.0;
/// `SUGGESTION.height` (`omnibox/tokens.ts`).
pub const SUGGESTION_H: f32 = 36.0;

/// The tracks of one scene sampled at one progress (`tracker(p, duration)`, timeline.ts:31-38).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sampler {
    t: Tracker,
    p: f32,
}

/// `tracker` (timeline.ts:31): the tracks of a scene of `duration` ms, read at progress `p`.
pub fn tracker(p: f32, duration: f32) -> Sampler {
    Sampler {
        t: Tracker::new(duration),
        p,
    }
}

impl Sampler {
    /// `t(stops)`: the eased keyframe value.
    pub fn v(&self, stops: &[Stop]) -> f32 {
        self.t.t(stops).at(self.p)
    }

    /// `t(stops, linear)`.
    pub fn linear(&self, stops: &[Stop]) -> f32 {
        self.t.t_with(stops, linear).at(self.p)
    }

    /// `t.in(ms, dur)`.
    pub fn fade_in(&self, ms: f32, dur: f32) -> f32 {
        self.t.fade_in(ms, dur).at(self.p)
    }

    /// `t.out(ms, dur)`.
    pub fn fade_out(&self, ms: f32, dur: f32) -> f32 {
        self.t.fade_out(ms, dur).at(self.p)
    }

    /// `t.deg(stops)` in radians, for [`El::rotate`].
    pub fn rad(&self, stops: &[Stop]) -> f32 {
        self.t.deg(stops).at(self.p).to_radians()
    }
}

/// `listTop` (SceneParts.tsx:15): the top of the tab list, under the sidebar field when it shows.
pub fn list_top(opts: &SceneOpts) -> f32 {
    if opts.address_in_sidebar {
        row_m::TOP_WITH_FIELD
    } else {
        row_m::TOP
    }
}

/// The sidebar navigation symbols over the sidebar field.
pub fn sidebar_nav(g: Geo, look: &Look) -> El {
    nav_icons(
        g,
        look.t.icon,
        &SIDEBAR_ICONS,
        lights_y::FIELD,
        &["sidebar.left", "chevron.left", "chevron.right"],
    )
}

/// `Chrome` (SceneParts.tsx:17-34): the backdrop and window buttons, and with the address in the sidebar the
/// navigation symbols and the sidebar field of tab `sel` holding `field`.
pub fn chrome(g: Geo, look: &Look, opts: &SceneOpts, sel: usize, field: Option<El>) -> Vec<El> {
    let y = if opts.address_in_sidebar {
        lights_y::FIELD
    } else {
        lights_y::TOOLBAR
    };
    let mut out = vec![backdrop(look), lights(g, 25.0, y)];
    if opts.address_in_sidebar {
        out.push(sidebar_nav(g, look));
        out.push(crate::onboarding::preview_kit::kit::sidebar_field(
            g,
            look,
            &tab(sel),
            field,
        ));
    }
    out
}

/// The props of [`std_window`] (`Std`, SceneParts.tsx:36-52) beyond the geometry, look and options.
pub struct Std<'a> {
    pub n: usize,
    pub sel: usize,
    /// The tab list; the `n` sample rows with `sel` selected when `None`.
    pub rows: Option<Vec<El>>,
    /// The card page; the article `a` under the toolbar when `None`.
    pub page: Option<Vec<El>>,
    /// More content over the card page.
    pub card: Vec<El>,
    pub a: &'a Article,
    pub site: bool,
}

impl Default for Std<'_> {
    fn default() -> Self {
        Std {
            n: 4,
            sel: 0,
            rows: None,
            page: None,
            card: Vec::new(),
            a: &NOTES,
            site: false,
        }
    }
}

/// `Std` (SceneParts.tsx:36-52): the sidebar window with its chrome, the tab list and the card with the toolbar
/// (unless the address shows in the sidebar) and the page.
pub fn std_window(g: Geo, look: &Look, opts: &SceneOpts, s: Std) -> Vec<El> {
    let c = side_card(g);
    let field = opts.address_in_sidebar;
    let mut out = chrome(g, look, opts, s.sel, None);
    out.extend(
        s.rows
            .unwrap_or_else(|| rows(g, look, 0, s.n, Some(s.sel), list_top(opts), true)),
    );
    let mut card = Vec::new();
    if !field {
        card.push(toolbar_default(g, look, c.w, &tab(s.sel), s.site));
    }
    card.extend(s.page.unwrap_or_else(|| {
        vec![page(
            g,
            look,
            s.a,
            if field { 0.0 } else { TOOLBAR_H },
            c.w,
            Vec::new(),
        )]
    }));
    card.extend(s.card);
    out.push(crate::onboarding::preview_kit::kit::card(
        g, look, c, None, card,
    ));
    out
}

/// `KeyPress` (SceneParts.tsx:54-64): the keycap `key` at the bottom right, fading and growing in at `ms`.
pub fn key_press(g: Geo, t: &Sampler, key: &str, ms: f32) -> El {
    keycap(g, g.w - 22.0, g.h - 50.0, key)
        .opacity(t.fade_in(ms, 160.0))
        .scale(t.v(&[(ms, 0.82), (ms + 260.0, 1.0)]))
}

const fn fav(
    i: usize,
    title: &'static str,
    detail: Option<&'static str>,
    hint: Option<&'static str>,
) -> (usize, Suggestion) {
    (
        i,
        Suggestion {
            icon: None,
            fav: None,
            title,
            detail,
            hint,
        },
    )
}

/// `CURRENT` (SceneParts.tsx:66-70): the suggestions for the current page.
pub fn current() -> Vec<Suggestion> {
    suggestions(
        [
            fav(
                0,
                "A slow morning on the coast trail",
                Some("fieldnotes.blog"),
                None,
            ),
            fav(2, "Weekend in Lisbon", None, Some("Switch to Tab")),
        ],
        "magnifyingglass",
    )
}

/// `FRESH` (SceneParts.tsx:72-76): the suggestions of a fresh command bar.
pub fn fresh() -> Vec<Suggestion> {
    suggestions(
        [
            fav(1, "Inbox", None, Some("Switch to Tab")),
            fav(3, "Q4 roadmap", Some("docs.new"), None),
        ],
        "clock",
    )
}

/// Two tab suggestions, then the search `coast trail walks` with `icon`.
fn suggestions(tabs: [(usize, Suggestion); 2], icon: &'static str) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = tabs
        .into_iter()
        .map(|(i, s)| Suggestion {
            fav: Some(tab(i)),
            ..s
        })
        .collect();
    out.push(Suggestion {
        icon: Some(icon),
        fav: None,
        title: "coast trail walks",
        detail: None,
        hint: None,
    });
    out
}

/// `SuggestionList` (SceneParts.tsx:78-86): `rows`, the first selected, each fading and dropping in 50 ms after
/// the one above from `ms`.
pub fn suggestion_list(g: Geo, look: &Look, t: &Sampler, rows: &[Suggestion], ms: f32) -> El {
    col()
        .px(SUGGESTION_LIST_X * g.s)
        .pt(space::XS * g.s)
        .children(rows.iter().enumerate().map(|(i, s)| {
            let at_ms = ms + i as f32 * 50.0;
            suggestion_row(g, look, s, i == 0)
                .opacity(t.fade_in(at_ms, 200.0))
                .offset(0.0, t.v(&[(at_ms, -3.0 * g.s), (at_ms + 220.0, 0.0)]))
        }))
}

/// `SelectedUrl` (SceneParts.tsx:88-96): the selected address of the current page.
pub fn selected_url(g: Geo, look: &Look) -> El {
    selection(
        g,
        look,
        label(
            g,
            size_of(TypeSize::Title),
            look.t.text_primary,
            "fieldnotes.blog/coast-trail",
        )
        .build(),
    )
}

/// `Divider` (SceneParts.tsx:98-100).
pub fn divider(g: Geo, look: &Look) -> El {
    el().h(HAIRLINE).mx(space::XL * g.s).fill(look.t.divider)
}

/// `PANEL_H` (SceneParts.tsx:102): the input row, three suggestions and the bottom inset.
pub const PANEL_H: f32 = 52.0 + 3.0 * SUGGESTION_H + 14.0;

/// `centredFrame` (SceneParts.tsx:104-109): the centred command bar over the card.
pub fn centred_frame(g: Geo) -> Rect {
    let c = side_card(g);
    let content = if c.w < 708.0 {
        if c.w <= 636.0 { c.w - 20.0 } else { 616.0 }
    } else {
        652.0
    };
    let w = content.min(c.w - 28.0).min(560.0);
    Rect {
        x: c.x + (c.w - w) / 2.0,
        y: c.y + 12f32.max((c.h * 0.22).round()),
        w,
        h: PANEL_H,
    }
}

/// `grow` (SceneParts.tsx:111-124): a panel at `to` that grows out of `from` over `dur` ms from `ms`, fading from
/// 40% in its first 90 ms. Returns the frame and the opacity to draw it with.
pub fn grow(t: &Sampler, from: Rect, to: Rect, ms: f32, dur: f32) -> (Rect, f32) {
    let k = t.v(&[(ms, 0.0), (ms + dur, 1.0)]);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    (
        Rect {
            x: mix(from.x, to.x),
            y: mix(from.y, to.y),
            w: mix(from.w, to.w),
            h: mix(from.h, to.h),
        },
        t.v(&[(ms, 0.4), (ms + 90.0, 1.0)]),
    )
}

/// `drop` (SceneParts.tsx:126): fade in, drop 10 points and grow from 97% over 300 ms from `ms`.
pub fn drop(t: &Sampler, g: Geo, ms: f32, e: El) -> El {
    e.opacity(t.fade_in(ms, 200.0))
        .offset(0.0, t.v(&[(ms, -10.0 * g.s), (ms + 300.0, 0.0)]))
        .scale(t.v(&[(ms, 0.97), (ms + 300.0, 1.0)]))
}

/// `Panel` (Floating.tsx:14-21) with its children stacked top to bottom, as in an RN `View`. The kit's
/// [`panel`] holds them in a Rune `el()`, which is a row.
pub fn stack_panel(g: Geo, look: &Look, rect: Rect, radius_: f32, children: Vec<El>) -> El {
    panel(
        g,
        look,
        rect,
        radius_,
        vec![col().w_full().children(children)],
    )
}

/// A floating [`stack_panel`] at `rect` with Ardia's default hero radius.
pub fn hero_panel(g: Geo, look: &Look, rect: Rect, children: Vec<El>) -> El {
    stack_panel(g, look, rect, radius(RadiusName::Hero), children)
}

/// `SwapCrumb` (SceneParts.tsx:128-138): the breadcrumb of `a` leaves and the one of `b` arrives at `ms`, at
/// `x`, `y`.
#[allow(clippy::too_many_arguments)] // one argument per prop of Ardia's `SwapCrumb`
pub fn swap_crumb(
    g: Geo,
    look: &Look,
    t: &Sampler,
    a: &Tab,
    b: &Tab,
    ms: f32,
    x: f32,
    y: f32,
) -> [El; 2] {
    let swap = crumb_swap(ms);
    let place = |tb: &Tab, m: crate::onboarding::preview_kit::timeline::CrumbMove| {
        let shift = m.x.map(|(when, dx)| (when, dx * g.s));
        at(g, crumb(g, look, tb, None), x, y, 420.0, 18.0)
            .opacity(t.v(&m.opacity))
            .offset(t.v(&shift), 0.0)
    };
    [place(a, swap.leaving), place(b, swap.arriving)]
}

/// `Desktop` (SceneParts.tsx:140-143): the desktop gradient behind the windows.
pub fn desktop(look: &Look) -> El {
    let [a, b] = pick(look, mock_ink::DESKTOP);
    backdrop(&Look {
        tint: [hx(a), hx(b)],
        ..look.clone()
    })
}

/// `Window` (SceneParts.tsx:145-151): an app window at `rect` holding `children`.
pub fn window(g: Geo, look: &Look, rect: Rect, children: Vec<El>) -> El {
    window_frame(
        g,
        look,
        at_rect(g, el(), rect),
        hx(pick(look, mock_ink::APP_WINDOW_EDGE)),
        radius(RadiusName::Panel),
        children,
    )
}

/// `MINI_SIDE` (SceneParts.tsx:153): the sidebar width of the small Ardia window.
pub const MINI_SIDE: f32 = 150.0;

/// The props of [`mini_ardia`] (`MiniArdia`, SceneParts.tsx:155-171) beyond the geometry and look.
pub struct Mini<'a> {
    pub rect: Rect,
    pub tabs: &'a [Tab],
    pub sel: Option<usize>,
    /// Moves or fades row `i` (Ardia's `dim` and `rowStyle`).
    pub row_fx: Rc<dyn Fn(usize, El) -> El + 'a>,
    pub extra: Vec<El>,
    /// The card page; the article under the toolbar when `None`.
    pub card_content: Option<Vec<El>>,
}

/// The card of a [`mini_ardia`] window at `rect`, in window points (SceneParts.tsx:156).
pub fn mini_card(rect: Rect) -> Rect {
    Rect {
        x: MINI_SIDE + CARD - row_m::X,
        y: CARD,
        w: rect.w - MINI_SIDE - 2.0 * CARD + row_m::X,
        h: rect.h - 2.0 * CARD,
    }
}

/// `MiniArdia` (SceneParts.tsx:155-171): a small Ardia window with a 150-point sidebar of `tabs`.
pub fn mini_ardia(g: Geo, look: &Look, m: Mini) -> El {
    let card = mini_card(m.rect);
    let mut children = vec![backdrop(look), lights_default(g)];
    children.extend(m.extra);
    children.extend(m.tabs.iter().enumerate().map(|(i, tb)| {
        let state = if Some(i) == m.sel {
            RowState::Selected
        } else {
            RowState::Regular
        };
        let rect = Rect {
            x: row_m::X,
            y: row_y(i, row_m::TOP),
            w: MINI_SIDE - 12.0,
            h: row_m::H,
        };
        (m.row_fx)(i, tab_row(g, look, tb, rect, state))
    }));
    let shown = m
        .tabs
        .get(m.sel.unwrap_or(0))
        .copied()
        .unwrap_or_else(|| tab(0));
    let mut inside = vec![toolbar(
        g,
        look,
        card.w,
        &shown,
        false,
        true,
        &[21.0, 56.0],
        84.0,
    )];
    inside.extend(
        m.card_content
            .unwrap_or_else(|| vec![page(g, look, &NOTES, TOOLBAR_H, card.w, Vec::new())]),
    );
    children.push(crate::onboarding::preview_kit::kit::card(
        g, look, card, None, inside,
    ));
    window(g, look, m.rect, children)
}

/// The highlight plate of a row at `y`, `w` wide, in the row column.
pub fn highlight_at(g: Geo, look: &Look, y: f32, w: f32) -> El {
    crate::onboarding::preview_kit::kit::highlight(
        g,
        look,
        Rect {
            x: row_m::X,
            y,
            w,
            h: row_m::H,
        },
    )
}

/// A layer over its whole parent holding `children`, for a fade or move of a group (`Animated.View` with
/// `fill`).
pub fn layer(children: Vec<El>) -> El {
    fill(el()).children(children)
}

/// The sidebar field frame (`FIELD`), for the scenes that grow from it.
pub const FIELD_RECT: Rect = FIELD;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::onboarding::preview_kit::geometry::geo;

    #[test]
    fn the_centred_frame_sits_in_the_card_by_its_width_steps() {
        let wide = centred_frame(geo(860.0, 600.0));
        assert_eq!((wide.w, wide.h), (560.0, PANEL_H));
        assert_eq!(wide.x, 193.0 + (658.0 - 560.0) / 2.0);
        assert_eq!(wide.y, 9.0 + (582f32 * 0.22).round());
        // A narrow card takes the card width less 28 points.
        let narrow = centred_frame(geo(186.0 * 2.0, 130.0 * 2.0));
        let c = side_card(geo(186.0 * 2.0, 130.0 * 2.0));
        assert_eq!(narrow.w, (c.w - 28.0).min(560.0));
    }

    #[test]
    fn grow_runs_from_the_source_frame_to_the_target() {
        let t = tracker(0.0, 1000.0);
        let from = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let to = Rect {
            x: 100.0,
            y: 50.0,
            w: 200.0,
            h: 80.0,
        };
        assert_eq!(grow(&t, from, to, 200.0, 260.0), (from, 0.4));
        let t = tracker(1.0, 1000.0);
        assert_eq!(grow(&t, from, to, 200.0, 260.0), (to, 1.0));
    }
}
