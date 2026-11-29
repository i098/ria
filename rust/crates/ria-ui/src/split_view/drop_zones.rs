// Ported from ardia apps/browser/src/components/split/SplitChrome.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DropTargets` and `DropZone` (`SplitChrome.tsx:170-316`): the zones a tab drag over the split can drop on.
//!
//! Changes from Ardia:
//! - Ria has no tab drag across native views yet, so the drag is the placeholder source's. A layer over the area
//!   follows the pointer while a drag shows, and a press on it ends the drag, in place of the strip's drop.
//! - Ria has no native drag resolver: the hit test goes to `SplitSource::set_drop_target` on each pointer move.
//! - Rune keeps a removed zone until its exit slide ends, so the `mounted` list has no port.
//! - The zone's place and size move as Rune layout motion on `springs.snappy`; the glow is an accent layer whose
//!   opacity moves on `curve.enter`.

use rune::{El, Transition, col, el};

use super::SplitState;
use super::geometry::{Rect, Side, Stage, Zone, zone_hit, zone_rect};
use super::placeholder::{WINDOW, split_geometry};
use super::tokens::{
    ZONE_DASH_INSET, split_colors, zone_accent_alpha, zone_dash_radius, zone_glow, zone_radius,
    zone_slide, zone_spring,
};
use crate::host::Host;
use crate::ui::floating::over_page;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{WeightName, space, use_theme, with_alpha};

/// What the drop targets of a drag show (`SplitChrome.tsx:172-205`).
#[derive(Clone, Debug, PartialEq)]
pub struct Targets {
    /// The panes a drop can split, each with its rect.
    pub candidates: Vec<(String, Rect)>,
    /// The zones show: the drag is of this window's profile, inside it, and the split has room.
    pub shown: bool,
    /// The pointer is over a pane.
    pub over_page: bool,
    /// The zone under the drag card, once the zones grew.
    pub hit: Option<Zone>,
    /// The pointer across the split area.
    pub pointer_x: f32,
}

/// The drop targets of the drag that shows, in a split area `area` wide and high; `None` without a drag.
pub fn targets(split: &SplitState, area: [f32; 2]) -> Option<Targets> {
    let source = split.source();
    let drag = source.drag_state()?;
    let view = source.split(WINDOW)?;
    let panes = split_geometry(&view, area[0], area[1], super::frame().split_gap as f32).panes;
    let full = panes.len() >= 3;
    let candidates: Vec<(String, Rect)> = match source.fallback_pane(WINDOW) {
        Some(fallback) => panes
            .iter()
            .find(|(tab, _)| *tab == drag.tab)
            .map(|(_, rect)| vec![(fallback, *rect)])
            .unwrap_or_default(),
        None => panes
            .iter()
            .filter(|(tab, _)| *tab != drag.tab)
            .cloned()
            .collect(),
    };
    let over_page = drag.x >= 0.0 && panes.iter().any(|(_, r)| r.holds(drag.x, drag.y));
    let shown = !drag.foreign
        && !full
        && !drag.outside
        && !candidates.is_empty()
        && drag.lifted.unwrap_or(over_page);
    let hit = if shown && split.zones_grown() && over_page {
        zone_hit(&candidates, drag.x, drag.y, drag.target.as_ref())
    } else {
        None
    };
    Some(Targets {
        candidates,
        shown,
        over_page,
        hit,
        pointer_x: drag.x,
    })
}

/// The zones of the drag and the layer that follows its pointer, in a split area `area` wide and high.
pub fn view<S: Host>(split: &SplitState, area: [f32; 2]) -> Vec<El> {
    let Some(t) = targets(split, area) else {
        return Vec::new();
    };
    let target = split.source().drag_state().and_then(|d| d.target);
    let grown = split.zones_grown();
    let mut out = Vec::new();
    if t.shown {
        for (tab, pane) in &t.candidates {
            for side in Side::BOTH {
                let active = target
                    .as_ref()
                    .is_some_and(|z| z.tab == *tab && z.side == side);
                let stage = if active {
                    Stage::Active
                } else if grown {
                    Stage::Grown
                } else {
                    Stage::Rest
                };
                out.push(zone(tab, *pane, side, stage, t.pointer_x));
            }
        }
    }
    out.push(
        el().key("split-drag-layer")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .on_pointer_move_local(move |s: &mut S, p, tx| {
                s.ui_mut().split.drag_moved(p.x, p.y, area, tx)
            })
            .on_press(|s: &mut S| s.ui_mut().split.drag_ended()),
    );
    out
}

/// The label of a zone (`SplitChrome.tsx:313`).
pub fn zone_label(side: Side) -> &'static str {
    match side {
        Side::Left => "Add left split",
        Side::Right => "Add right split",
    }
}

/// `DropZone` (`SplitChrome.tsx:254-316`).
fn zone(tab: &str, pane: Rect, side: Side, stage: Stage, pointer_x: f32) -> El {
    let theme = use_theme();
    let dark = theme.dark;
    let colors = split_colors(dark);
    let rect = zone_rect(pane, side, stage, pointer_x);
    let active = stage == Stage::Active;
    let away = match side {
        Side::Left => -(rect.x - pane.x + rect.width),
        Side::Right => pane.x + pane.width - rect.x,
    };
    let tint = if active {
        theme.accent
    } else {
        colors.zone_rest
    };
    let label = zone_label(side);
    col()
        .key(format!("zone-{tab}-{side:?}"))
        .absolute(rect.x, rect.y)
        .size(rect.width, rect.height)
        .animate_layout()
        .motion(zone_spring())
        .transition(zone_slide(away))
        .radius(zone_radius())
        .border(0.5, colors.zone_border)
        .fill(colors.zone_fill)
        .center()
        .label(label)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(zone_radius())
                .fill(with_alpha(theme.accent, zone_accent_alpha(dark)))
                .opacity(if active { 1.0 } else { 0.0 })
                .opacity_motion(zone_glow())
                .transition(Transition::none()),
        )
        .child(over_page(zone_radius()))
        .child(
            el().pin(
                Some(ZONE_DASH_INSET),
                Some(ZONE_DASH_INSET),
                Some(ZONE_DASH_INSET),
                Some(ZONE_DASH_INSET),
            )
            .radius(zone_dash_radius())
            .border(
                if active { 2.33 } else { 2.0 },
                if active {
                    theme.accent
                } else {
                    colors.zone_dash
                },
            )
            .border_dash(6.0, 4.0),
        )
        // The symbol table has only the right-half glyph; the left zone turns it half a turn.
        .child({
            let glyph = symbol(
                "rectangle.righthalf.inset.filled",
                18.0,
                WeightName::Regular,
                tint,
            );
            match side {
                Side::Left => glyph.rotate(std::f32::consts::PI),
                Side::Right => glyph,
            }
        })
        .child(el().h(space::L))
        .child(
            Text::new(label)
                .weight(WeightName::Semibold)
                .color(tint)
                .build(),
        )
        .inert()
}

#[cfg(test)]
mod tests {
    use super::super::placeholder::{PlaceholderSplits, SplitCase, TabDrag, placeholder_drag};
    use super::*;

    const AREA: [f32; 2] = [1009.0, 600.0];

    fn with_drag(case: SplitCase, drag: TabDrag) -> SplitState {
        let mut s = SplitState {
            data: PlaceholderSplits::new(case),
            ..SplitState::default()
        };
        s.data.drag = Some(drag);
        s
    }

    #[test]
    fn zones_show_for_every_pane_but_the_dragged_one() {
        let t = targets(
            &with_drag(SplitCase::Two, placeholder_drag(AREA[0], AREA[1])),
            AREA,
        )
        .unwrap();
        assert!(t.shown && t.over_page);
        assert_eq!(
            t.candidates
                .iter()
                .map(|(tab, _)| tab.as_str())
                .collect::<Vec<_>>(),
            ["tab-1", "tab-empty"]
        );
        // Before the zones grow, nothing is hit.
        assert_eq!(t.hit, None);
    }

    #[test]
    fn a_full_split_a_foreign_tab_or_an_outside_drag_shows_no_zones() {
        let drag = placeholder_drag(AREA[0], AREA[1]);
        assert!(
            !targets(&with_drag(SplitCase::Full, drag.clone()), AREA)
                .unwrap()
                .shown
        );
        let foreign = TabDrag {
            foreign: true,
            ..drag.clone()
        };
        assert!(
            !targets(&with_drag(SplitCase::Two, foreign), AREA)
                .unwrap()
                .shown
        );
        let outside = TabDrag {
            outside: true,
            ..drag
        };
        assert!(
            !targets(&with_drag(SplitCase::Two, outside), AREA)
                .unwrap()
                .shown
        );
    }

    #[test]
    fn grown_zones_hit_under_the_pointer() {
        let mut s = with_drag(SplitCase::Two, placeholder_drag(AREA[0], AREA[1]));
        s.zones_since = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let t = targets(&s, AREA).unwrap();
        assert_eq!(
            t.hit,
            Some(Zone {
                tab: "tab-empty".into(),
                side: Side::Right
            })
        );
    }

    #[test]
    fn a_lone_pane_offers_the_fallback_tab() {
        let mut s = with_drag(
            SplitCase::Two,
            TabDrag {
                tab: "tab-1".into(),
                ..placeholder_drag(AREA[0], AREA[1])
            },
        );
        if let Some(split) = s.data.split.as_mut() {
            split.slots.truncate(1);
            split.slots[0] = super::super::placeholder::Slot::Pane {
                size: 1.0,
                tab: "tab-1".into(),
            };
        }
        let t = targets(&s, AREA).unwrap();
        assert_eq!(t.candidates.len(), 1);
        assert_ne!(t.candidates[0].0, "tab-1");
    }
}
