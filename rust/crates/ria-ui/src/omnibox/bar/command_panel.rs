// Ported from ardia apps/browser/src/components/omnibox/CommandPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The floating command panel: where it shows in the window, its surface, and the centred New Tab bar.
//!
//! Changes from Ardia:
//! - The anchors that the original reads from stores (`useUrlAnchors`, `useCardAnchors`) are the laid-out rects
//!   of the shell: the toolbar field plate ([`crate::shell::URL_FIELD`], else the `"address"` field of Little
//!   Ardia) and the window (`"window"`), read with [`Cx::layout`]. Ria has
//!   no sidebar address bar and no centred placement setting yet, so [`Placement`] gets `sidebar: false` and
//!   `centred: false` from the shell; [`place`] still ports every branch.
//! - The panel opens the bar when it is first laid out, in the place of the mount of `Omnibox`; the bar closes
//!   through [`super::omnibox::with_bar`].
//! - `OutsidePressArea` is a clear backdrop under the panel: a press outside the panel cancels it. The press does
//!   not go on to what is under it.
//! - The hover store calls (`dismissHover`, `holdRowsCovered`) are not made: the sidebar rows of Ria have no
//!   anchored panel to cover yet.

use ria_state::browser::NewTabTarget;
use ria_state::shared::window_chrome::trailing_clearance;
use rune::{Color, Cx, El, el};

use super::omnibox::{self, BarCall, BarHost, with_bar};
use super::panel_box::panel_box;
use crate::host::Host;
use crate::omnibox::field::BarVariant;
use crate::omnibox::field::tokens::bar;
use crate::ui::floating::Panel;
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::{shadow, space};
use crate::ui::theme::use_theme;

/// `RIGHT_OF_URL` (`CommandPanel.tsx:26`).
const RIGHT_OF_URL: f32 = 40.0;
/// `ABOVE_PANE` (`CommandPanel.tsx:27`).
const ABOVE_PANE: f32 = 5.5;
/// `MIN_WIDTH` (`CommandPanel.tsx:28`).
const MIN_WIDTH: f32 = 420.0;
/// `WINDOW_MARGIN` (`CommandPanel.tsx:29`).
const WINDOW_MARGIN: f32 = space::L;
/// `DROPDOWN_MIN_WIDTH` (`CommandPanel.tsx:30`).
const DROPDOWN_MIN_WIDTH: f32 = 350.0;
/// `DROPDOWN_PAST_FIELD` (`CommandPanel.tsx:31`).
const DROPDOWN_PAST_FIELD: f32 = 137.0;
/// `CENTRED_TOP_SHARE` (`CommandPanel.tsx:32`).
const CENTRED_TOP_SHARE: f32 = 0.22;
/// `PANEL_TEXT_LEFT` (`omnibox/tokens.ts:5`).
const PANEL_TEXT_LEFT: f32 = crate::omnibox::field::tokens::PANEL_TEXT_LEFT;

/// Where the panel shows in the window, in window points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub left: f32,
    pub top: f32,
    pub width: f32,
}

/// A laid-out rect, `[x, y, width, height]` in window points.
pub type Rect = [f32; 4];

/// The address field the panel opens at (`UrlAnchor`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub rect: Rect,
    /// The field is the sidebar's address bar.
    pub sidebar: bool,
}

/// What the placement reads (the stores of `CommandPanel.tsx:37-50`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub window_width: f32,
    pub anchor: Option<Anchor>,
    /// The card of the page (`useCardAnchors`).
    pub card: Option<Rect>,
    /// The panel shows centred: the placement setting, or the field is away in the sidebar.
    pub centred: bool,
    /// The bar is the New Tab bar of this kind (`panel.newTab`).
    pub new_tab: Option<NewTabTarget>,
    /// The page is not secure, so the field shows a lock first (`insecureLevel`).
    pub insecure: bool,
    pub sidebar_right: bool,
    /// The bottom of the window controls (`useWindowControlsBottom`).
    pub controls_bottom: f32,
    /// `compactLift` of the toolbar row.
    pub lift: f32,
}

/// The panel that [`place`] chose.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub frame: Frame,
    pub variant: BarVariant,
    /// The radius of the surface.
    pub radius: f32,
    /// The radius that clips the content; `None` for none.
    pub clip: Option<f32>,
    /// The height of the header row of the bar.
    pub row_height: f32,
    /// The New Tab kind the bar opens.
    pub opens_tab: Option<NewTabTarget>,
}

/// `urlTextLeft` (`Toolbar.tsx:64`): where the text of the toolbar field starts.
fn url_text_left(insecure: bool) -> f32 {
    // `LOCK` (`Toolbar.tsx:61`): left 7, width 18, gap `space.xs`.
    if insecure {
        7.0 + 18.0 + space::XS
    } else {
        8.0
    }
}

/// `barWidth` (`NewTabPage.tsx:47-50`).
fn bar_width(view_width: f32) -> f32 {
    let content = if view_width < 708.0 {
        if view_width < 636.0 {
            view_width - 20.0
        } else {
            616.0
        }
    } else if view_width < 1700.0 {
        652.0
    } else {
        774.0
    };
    content.min(view_width - 28.0)
}

/// `centredBarLeft` (`barPlacement.ts`): centred in the window, kept inside the card.
fn centred_bar_left(card: Rect, width: f32, window_width: f32) -> f32 {
    let centre = if window_width > 0.0 {
        window_width / 2.0
    } else {
        card[0] + card[2] / 2.0
    };
    (centre - width / 2.0)
        .max(card[0])
        .min(card[0] + card[2] - width)
}

/// `centredFrame` (`CommandPanel.tsx:118-123`).
fn centred_frame(card: Rect, window_width: f32) -> Frame {
    let width = bar_width(card[2]);
    Frame {
        left: centred_bar_left(card, width, window_width),
        top: card[1] + WINDOW_MARGIN.max((card[3] * CENTRED_TOP_SHARE).round()),
        width,
    }
}

/// `CommandPanel` (`CommandPanel.tsx:36-102`): the panel for `p`, or `None` when nothing shows.
pub fn place(p: &Placement, radii: (f32, f32)) -> Option<Placed> {
    let (hero, panel) = radii;
    let placed = |frame, variant, radius, clip| Placed {
        frame,
        variant,
        radius,
        clip,
        row_height: bar::panel::HEIGHT,
        opens_tab: None,
    };
    if let Some(target) = &p.new_tab {
        let mut centred = placed(
            centred_frame(p.card?, p.window_width),
            BarVariant::Panel,
            hero,
            None,
        );
        centred.opens_tab = Some(target.clone());
        return Some(centred);
    }
    if p.centred
        && let Some(card) = p.card
    {
        return Some(placed(
            centred_frame(card, p.window_width),
            BarVariant::Panel,
            hero,
            None,
        ));
    }
    let anchor = p.anchor?;
    if anchor.sidebar {
        let frame = sidebar_frame(p, anchor.rect);
        return Some(placed(frame, BarVariant::Sidebar, panel, Some(panel)));
    }
    let mut toolbar = placed(
        toolbar_frame(p, anchor.rect),
        BarVariant::Panel,
        hero,
        Some(hero),
    );
    toolbar.row_height = bar::panel::HEIGHT - 2.0 * p.lift;
    Some(toolbar)
}

/// `room` (`CommandPanel.tsx:58`): the width left right of `left`, before the window controls; `fallback` when
/// the window width is not known.
fn room(p: &Placement, left: f32, top: f32, fallback: f32) -> f32 {
    if p.window_width <= 0.0 {
        return fallback;
    }
    let clearance = trailing_clearance(
        f64::from(top),
        f64::from(WINDOW_MARGIN),
        f64::from(p.controls_bottom),
        None,
    );
    p.window_width - left - clearance as f32
}

/// The dropdown under the sidebar address field (`CommandPanel.tsx:66-84`).
fn sidebar_frame(p: &Placement, rect: Rect) -> Frame {
    let [a_left, a_top, a_width, _] = rect;
    let shown =
        a_left >= 0.0 && (!p.sidebar_right || p.window_width <= 0.0 || a_left < p.window_width);
    let wanted = DROPDOWN_MIN_WIDTH.max(a_width + DROPDOWN_PAST_FIELD);
    let end = if shown {
        a_left + a_width
    } else {
        p.window_width - WINDOW_MARGIN
    };
    if p.sidebar_right {
        let left = WINDOW_MARGIN.max(end - wanted);
        return Frame {
            left,
            top: a_top,
            width: end - left,
        };
    }
    let left = if shown { a_left } else { WINDOW_MARGIN };
    Frame {
        left,
        top: a_top,
        width: wanted.min(room(p, left, a_top, DROPDOWN_MIN_WIDTH)),
    }
}

/// The panel over the toolbar address field (`CommandPanel.tsx:85-101`).
fn toolbar_frame(p: &Placement, rect: Rect) -> Frame {
    let [a_left, a_top, a_width, _] = rect;
    let left = WINDOW_MARGIN.max(a_left + url_text_left(p.insecure) - PANEL_TEXT_LEFT);
    let top = 0.5_f32.max(a_top - ABOVE_PANE);
    let covering = a_left + a_width + RIGHT_OF_URL - left;
    let width = covering.max(MIN_WIDTH).min(room(p, left, top, covering));
    Frame { left, top, width }
}

/// `panelSurface` (`CommandPanel.tsx:104-116`): the solid New Tab bar fill, its border and the dialog shadow.
pub fn panel_surface(radius: f32) -> El {
    let theme = use_theme();
    Panel::new(radius)
        .fill(theme.roles.ntp_bar_solid)
        .border(Some(theme.roles.ntp_bar_border))
        .shadow(shadow::DIALOG)
        .build()
}

/// The command panel of the window, over the overlay layer.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let window = cx.layout("window");
    let layer = cx.layout("overlays").unwrap_or_default();
    let placement = Placement {
        window_width: window.map_or(0.0, |w| w[2]),
        anchor: cx
            .layout(crate::shell::URL_FIELD)
            .or_else(|| cx.layout("address"))
            .map(|rect| Anchor {
                rect,
                sidebar: false,
            }),
        card: cx.layout("card").or(window),
        new_tab: state.ui().bar.opens_tab.clone(),
        ..Placement::default()
    };
    let Some(tab_id) = state.tabs().into_iter().find(|t| t.active).map(|t| t.key) else {
        return el();
    };
    let radii = (radius(RadiusName::Hero), radius(RadiusName::Panel));
    let Some(placed) = place(&placement, radii) else {
        return el();
    };
    // The panel box is absolute in the overlay layer, so the window frame moves by the layer's origin.
    let frame = Frame {
        left: placed.frame.left - layer[0],
        top: placed.frame.top - layer[1],
        ..placed.frame
    };
    let content = omnibox::view(state, placed.variant, placed.row_height, 0.0);
    let opens_tab = placed.opens_tab.clone();
    let panel = panel_box(frame, panel_surface(placed.radius), placed.clip, content).on_layout_tx(
        move |s: &mut S, rect, tx| {
            let now_ms = tx.clock() * 1000.0;
            let initial = s.address().text.clone();
            let bar = &mut s.ui_mut().bar;
            if !bar.mounted {
                bar.opens_tab = opens_tab.clone();
                bar.open(false, &tab_id, &initial, now_ms as u64);
            }
            bar.laid_out(rect, now_ms);
        },
    );
    let backdrop = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::TRANSPARENT)
        .on_press_tx(|s: &mut S, tx| {
            with_bar(s, Some(tx), |_, host: &mut dyn BarHost| {
                host.call(BarCall::Close(None))
            });
        });
    el().key("command-panel")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(backdrop)
        .child(panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADII: (f32, f32) = (16.0, 12.0);

    fn toolbar_field() -> Placement {
        Placement {
            window_width: 1200.0,
            anchor: Some(Anchor {
                rect: [200.0, 50.0, 500.0, 30.0],
                sidebar: false,
            }),
            ..Placement::default()
        }
    }

    #[test]
    fn the_panel_opens_over_the_toolbar_field() {
        let placed = place(&toolbar_field(), RADII).unwrap();
        assert_eq!(placed.variant, BarVariant::Panel);
        assert_eq!(
            placed.frame.left,
            (200.0 + 8.0 - PANEL_TEXT_LEFT).max(WINDOW_MARGIN)
        );
        assert_eq!(placed.frame.top, 50.0 - ABOVE_PANE);
        assert_eq!(
            placed.frame.width,
            200.0 + 500.0 + RIGHT_OF_URL - placed.frame.left
        );
        assert_eq!(placed.clip, Some(16.0));
    }

    #[test]
    fn a_narrow_field_gets_the_minimum_width_and_the_window_bounds_it() {
        let mut p = toolbar_field();
        p.anchor.as_mut().unwrap().rect[2] = 100.0;
        assert_eq!(place(&p, RADII).unwrap().frame.width, MIN_WIDTH);
        p.window_width = 500.0;
        let placed = place(&p, RADII).unwrap();
        assert_eq!(
            placed.frame.width,
            500.0 - placed.frame.left - WINDOW_MARGIN
        );
    }

    #[test]
    fn no_anchor_shows_nothing_and_a_new_tab_bar_is_centred() {
        let mut p = Placement {
            window_width: 1000.0,
            ..Placement::default()
        };
        assert_eq!(place(&p, RADII), None);
        p.card = Some([0.0, 100.0, 1000.0, 600.0]);
        p.new_tab = Some(NewTabTarget::List);
        let placed = place(&p, RADII).unwrap();
        assert_eq!(placed.frame.width, 652.0);
        assert_eq!(placed.frame.left, 500.0 - 326.0);
        assert_eq!(placed.frame.top, 100.0 + 132.0);
        assert_eq!(placed.opens_tab, Some(NewTabTarget::List));
        assert_eq!(placed.clip, None);
    }

    #[test]
    fn a_sidebar_field_drops_down_past_its_end() {
        let mut p = toolbar_field();
        p.anchor = Some(Anchor {
            rect: [10.0, 60.0, 200.0, 30.0],
            sidebar: true,
        });
        let placed = place(&p, RADII).unwrap();
        assert_eq!(placed.variant, BarVariant::Sidebar);
        assert_eq!(placed.frame.left, 10.0);
        assert_eq!(
            placed.frame.width,
            DROPDOWN_MIN_WIDTH.max(200.0 + DROPDOWN_PAST_FIELD)
        );
    }

    #[test]
    fn the_bar_widths_of_the_new_tab_page() {
        assert_eq!(bar_width(600.0), 572.0);
        assert_eq!(bar_width(650.0), 616.0);
        assert_eq!(bar_width(1000.0), 652.0);
        assert_eq!(bar_width(2000.0), 774.0);
    }
}
