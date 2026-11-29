// Ported from ardia apps/browser/src/components/split/splitDrop.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The drop zones of a tab drag over a split: where a zone sits in its pane at each stage, and which zone a drag
//! card hits.
//!
//! Changes from Ardia: `Rect` of `window/geometry` lives here, and the pane list is a slice of `(tab id, rect)`.

/// A rectangle in the points of the split area (`Rect` of `window/geometry.ts:4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether the point is inside the rectangle, edges included (`SplitChrome.tsx:191`).
    pub fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

/// The edge of a pane a zone adds a split on (`SplitSide` of `state/splits/splits.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];
}

/// The size a zone shows at (`ZoneStage`, `splitDrop.ts:4-9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Rest,
    Grown,
    Active,
}

/// The width, height and inset of a zone at a stage, as parts of its pane (`STAGES`, `splitDrop.ts:4-8`).
fn stage(stage: Stage) -> (f32, f32, f32) {
    match stage {
        Stage::Rest => (0.1324, 0.383, 0.025),
        Stage::Grown => (0.215, 0.611, 0.02),
        Stage::Active => (0.241, 0.69, 0.02),
    }
}

/// `splitDrop.ts:10`: how far the active zone leans from its centre toward the pointer.
const LEAN: f32 = 0.43;

/// `PREVIEW` (`splitDrop.ts:12`): the card that follows the pointer while a tab drags.
pub const PREVIEW: (f32, f32) = (209.0, 110.0);

/// A zone: the pane of a tab and the edge of it (`{ tabId, side }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub tab: String,
    pub side: Side,
}

/// `zoneRect` (`splitDrop.ts:14-26`).
pub fn zone_rect(pane: Rect, side: Side, at: Stage, pointer_x: f32) -> Rect {
    let (w, h, i) = stage(at);
    let width = pane.width * w;
    let height = pane.height * h;
    let inset = pane.width * i;
    let y = pane.y + (pane.height - height) / 2.0;
    if at != Stage::Active {
        let x = match side {
            Side::Left => pane.x + inset,
            Side::Right => pane.x + pane.width - inset - width,
        };
        return Rect::new(x, y, width, height);
    }
    let home = zone_rect(pane, side, Stage::Grown, 0.0);
    let centre = home.x + home.width / 2.0;
    let lean = centre + (pointer_x - centre) * LEAN;
    let x = (lean - width / 2.0)
        .min(pane.x + pane.width - inset - width)
        .max(pane.x + inset);
    Rect::new(x, y, width, height)
}

/// `zoneHit` (`splitDrop.ts:30-43`): the zone that the drag card at the pointer overlaps. The current target wins;
/// else the zone whose centre is nearest the pointer across.
pub fn zone_hit(panes: &[(String, Rect)], x: f32, y: f32, current: Option<&Zone>) -> Option<Zone> {
    let card = Rect::new(
        x - PREVIEW.0 / 2.0,
        y - PREVIEW.1 / 2.0,
        PREVIEW.0,
        PREVIEW.1,
    );
    let mut best: Option<(Zone, f32)> = None;
    for (tab, pane) in panes {
        for side in Side::BOTH {
            let keep = current.is_some_and(|zone| zone.tab == *tab && zone.side == side);
            let r = zone_rect(
                *pane,
                side,
                if keep { Stage::Active } else { Stage::Grown },
                x,
            );
            if !card.overlaps(&r) {
                continue;
            }
            let distance = if keep {
                -1.0
            } else {
                (r.x + r.width / 2.0 - x).abs()
            };
            if best.as_ref().is_none_or(|(_, d)| distance < *d) {
                best = Some((
                    Zone {
                        tab: tab.clone(),
                        side,
                    },
                    distance,
                ));
            }
        }
    }
    best.map(|(zone, _)| zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: Rect = Rect::new(100.0, 0.0, 1000.0, 600.0);

    fn near(a: Rect, b: Rect) {
        let d = [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height];
        assert!(d.iter().all(|v| v.abs() < 1e-3), "{a:?} != {b:?}");
    }

    #[test]
    fn zones_sit_at_the_edges_at_rest_and_grown() {
        // Rest: 0.1324 of the width, 0.383 of the height, inset 0.025 of the width, centred down.
        near(
            zone_rect(PANE, Side::Left, Stage::Rest, 0.0),
            Rect::new(125.0, 185.1, 132.4, 229.8),
        );
        near(
            zone_rect(PANE, Side::Right, Stage::Rest, 0.0),
            Rect::new(1100.0 - 25.0 - 132.4, 185.1, 132.4, 229.8),
        );
        near(
            zone_rect(PANE, Side::Right, Stage::Grown, 0.0),
            Rect::new(1100.0 - 20.0 - 215.0, 116.7, 215.0, 366.6),
        );
    }

    #[test]
    fn the_active_zone_leans_toward_the_pointer_inside_its_pane() {
        // The grown left zone centres at 100 + 20 + 107.5 = 227.5; the pointer at 627.5 leans it 0.43 of 400.
        let r = zone_rect(PANE, Side::Left, Stage::Active, 627.5);
        near(r, Rect::new(227.5 + 172.0 - 120.5, 93.0, 241.0, 414.0));
        // A pointer far to the left clamps the zone to the inset.
        assert_eq!(zone_rect(PANE, Side::Left, Stage::Active, -5000.0).x, 120.0);
        // And far to the right, to the inset of the right edge.
        let r = zone_rect(PANE, Side::Right, Stage::Active, 9000.0);
        assert!((r.x + r.width - (1100.0 - 20.0)).abs() < 1e-3);
    }

    #[test]
    fn a_hit_picks_the_overlapped_zone_and_keeps_the_target() {
        let panes = vec![
            ("a".to_owned(), Rect::new(0.0, 0.0, 600.0, 600.0)),
            ("b".to_owned(), Rect::new(609.0, 0.0, 600.0, 600.0)),
        ];
        // Over the middle of b's right zone.
        let hit = zone_hit(&panes, 1100.0, 300.0, None).unwrap();
        assert_eq!(
            hit,
            Zone {
                tab: "b".into(),
                side: Side::Right
            }
        );
        // Far from every zone, in the middle of a: the card overlaps nothing.
        assert_eq!(zone_hit(&panes, 300.0, 300.0, None), None);
        // Off the top: no overlap.
        assert_eq!(zone_hit(&panes, 1100.0, -200.0, None), None);
        // Between a's right zone and b's left zone, the card overlaps both; the nearer centre wins.
        let between = zone_hit(&panes, 590.0, 300.0, None).unwrap();
        assert_eq!(
            between,
            Zone {
                tab: "a".into(),
                side: Side::Right
            }
        );
        // The current target wins while the card still overlaps it.
        let kept = Zone {
            tab: "b".into(),
            side: Side::Left,
        };
        assert_eq!(zone_hit(&panes, 590.0, 300.0, Some(&kept)), Some(kept));
    }
}
