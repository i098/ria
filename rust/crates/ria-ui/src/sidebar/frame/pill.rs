// Ported from ardia apps/browser/src/components/sidebar/SelectedRowPill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The selected-row pill (`SelectedRowPill.tsx`): a capsule at the top or the bottom of the page that shows the
//! icon of the selected tab while its row is out of view. A press scrolls the row into view.
//!
//! Changes from Ardia:
//! - `useSelectedRowAway` is the state [`PillTracker`]: its owner calls [`PillTracker::judge`] with the selected
//!   tab and the side where its row is away, and it holds the pill back for 400 ms after a switch.
//! - The keyframes of A-124 and A-125 are a Rune transition: in over 140 ms from 18 points outward at scale 0.3,
//!   out over 60 ms 4 points outward at scale 0.8. Reduce Motion takes the identity transition, a value step.

use rune::{El, SpringPair, Transition, Tx, row};

use super::frame::{SidebarGeometrySource, update};
use super::selected_row::{Away, locate_tab};
use crate::host::Host;
use crate::sidebar::kit::icons::{TabIcon, icon_marks, tab_icon};
use crate::sidebar::kit::placeholder::{FixtureImages, PageEngine};
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::sidebar::rows::SELECTED;
use crate::sidebar::rows::placeholder::{FIXTURE_WINDOW, fixture_tabs};
use crate::ui::floating::panel::shadow_of;
use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::reduce_motion;
use crate::ui::primitives::symbol;
use crate::ui::theme::{Theme, WeightName, capsule};
use crate::window::overlays::hud::STATUS_SHADOW;

/// `SELECTED_ROW_PILL` (`tokens.ts:368-378`).
pub mod metrics {
    pub const HEIGHT: f32 = 28.0;
    pub const GAP: f32 = 6.0;
    pub const ICON: f32 = 16.0;
    pub const PAD_LEFT: f32 = 10.0;
    pub const PAD_RIGHT: f32 = 9.0;
    pub const ICON_GAP: f32 = 6.0;
    pub const ARROW: f32 = 10.0;
    pub const ENTER_SCALE: f32 = 0.3;
    pub const ENTER_RISE: f32 = 18.0;
    pub const EXIT_SCALE: f32 = 0.8;
    pub const EXIT_DROP: f32 = 4.0;
    /// `SELECTED_ROW_PILL_MOTION` (`tokens.ts:379-382`).
    pub const ENTER_MS: f32 = 140.0;
    pub const EXIT_MS: f32 = 60.0;
}

/// `SELECTED_ROW_REVEAL_SETTLE_MS` (`tokens.ts:383`): the quiet time after a switch of the selected tab.
pub const REVEAL_SETTLE_MS: f64 = 400.0;

/// The key of the scroll view of the tab list (`VIEWPORT` of `crate::sidebar::list::pages`).
// shortcut: the list keeps its key private; export it when the list reports its scroll offset to the frame.
const LIST_VIEWPORT: &str = "tab-list-viewport";

/// `PillTab` (`state/sidebar/reveal.ts:37-47`): what the pill draws of the selected tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PillTab {
    pub id: String,
    pub url: String,
    pub favicon: Option<String>,
    pub icon: Option<String>,
    pub faded: bool,
    pub engine: Option<PageEngine>,
}

/// `PillAway` (`SelectedRowPill.tsx:32`): the side of the list where the selected row is away, and its tab.
#[derive(Clone, Debug, PartialEq)]
pub struct PillAway {
    pub side: Away,
    pub tab: PillTab,
}

/// `sample_pill`: the selected tab of the placeholder rows, above the visible span.
pub fn sample_pill() -> Option<PillAway> {
    let row = fixture_tabs()
        .into_iter()
        .find(|r| r.flags & SELECTED != 0)?;
    Some(PillAway {
        side: Away::Above,
        tab: PillTab {
            id: row.id,
            url: row.data.url,
            favicon: row.data.favicon,
            icon: row.data.custom_icon,
            ..PillTab::default()
        },
    })
}

/// `useSelectedRowAway` (`SelectedRowPill.tsx:34-127`): the pill shows only while the whole selected row is away,
/// and not within 400 ms of a switch of the selected tab, so the reveal of the switch lands first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PillTracker {
    selected: Option<String>,
    quiet_until: f64,
}

impl PillTracker {
    /// The pill at `now` (milliseconds) for the `selected` tab whose row is `away`.
    pub fn judge(
        &mut self,
        now: f64,
        selected: Option<&PillTab>,
        away: Option<Away>,
    ) -> Option<PillAway> {
        let id = selected.map(|t| t.id.clone());
        if self.selected.is_some() && id != self.selected {
            self.quiet_until = now + REVEAL_SETTLE_MS;
        }
        self.selected = id;
        if now < self.quiet_until {
            return None;
        }
        Some(PillAway {
            side: away?,
            tab: selected?.clone(),
        })
    }
}

/// The motion of the pill (A-124, A-125); `outward` is 1 below the list and -1 above it.
fn pill_transition(outward: f32) -> Transition {
    if reduce_motion() == Some(true) {
        return Transition::identity();
    }
    use metrics::*;
    let spring = |ms| SpringPair::new(timing_spring(ms), timing_spring(ms));
    Transition::asymmetric(
        Transition::opacity()
            .combined(Transition::scale(ENTER_SCALE))
            .combined(Transition::offset(0.0, ENTER_RISE * outward))
            .allow_small_scale()
            .springs(spring(ENTER_MS)),
        Transition::opacity()
            .combined(Transition::scale(EXIT_SCALE))
            .combined(Transition::offset(0.0, EXIT_DROP * outward))
            .springs(spring(EXIT_MS)),
    )
}

/// The press of the pill (`SelectedRowPill.tsx:206-210`): one animated scroll to the selected row.
fn reveal_selected(tab: &str, viewport: f32, tx: &mut Tx) {
    let still = reduce_motion() == Some(true);
    let scroll = update(|f| {
        let mut reveal = std::mem::take(&mut f.reveal);
        reveal.target(Some(tab), None, true);
        let source: &dyn SidebarGeometrySource = f;
        let scroll = reveal.reveal(
            viewport,
            f.scroll_y,
            0.0,
            |t| locate_tab(source, FIXTURE_WINDOW, t),
            still,
        );
        f.reveal = reveal;
        f.pill = None;
        scroll
    });
    match scroll {
        Some(s) if s.animated => tx.scroll_to(LIST_VIEWPORT, 0.0, s.y),
        Some(s) => tx.scroll_to_y(LIST_VIEWPORT, s.y),
        None => {}
    }
}

/// `SelectedRowPill` (`SelectedRowPill.tsx:129-250`): the pill over a page area `viewport` points high.
pub fn pill<S: Host>(theme: &Theme, away: &PillAway, viewport: f32) -> El {
    use metrics::*;
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let below = away.side == Away::Below;
    let tab = &away.tab;
    let icon = TabIcon {
        tab_id: Some(tab.id.clone()),
        url: tab.url.clone(),
        favicon: tab.favicon.clone(),
        icon: tab.icon.clone(),
        size: Some(ICON),
        marks: icon_marks(tab.faded, tab.engine),
        in_sidebar: true,
        ..TabIcon::default()
    };
    let id = tab.id.clone();
    let face = row()
        .key("selected-row-pill")
        .h(HEIGHT)
        .items_center()
        .gap(ICON_GAP)
        .pl(PAD_LEFT)
        .pr(PAD_RIGHT)
        .fill(tokens.selected_row_pill_fill)
        .border(1.0, tokens.selected_row_pill_stroke)
        .radius(capsule(HEIGHT))
        .box_shadow(shadow_of(&STATUS_SHADOW, theme))
        .child(tab_icon(theme, &FixtureImages, &icon))
        .child(symbol(
            if below { "arrow.down" } else { "arrow.up" },
            ARROW,
            WeightName::Medium,
            theme.roles.text_secondary,
        ))
        .role("button")
        .label(if below {
            "Scroll down to the selected tab"
        } else {
            "Scroll up to the selected tab"
        })
        .on_press_tx(move |_: &mut S, tx: &mut Tx| reveal_selected(&id, viewport, tx))
        .transition(pill_transition(if below { 1.0 } else { -1.0 }));
    let (top, bottom) = if below {
        (None, Some(GAP))
    } else {
        (Some(GAP), None)
    };
    row()
        .key("selected-row-pill-place")
        .pin(Some(0.0), top, Some(0.0), bottom)
        .justify_center()
        .child(face)
}
