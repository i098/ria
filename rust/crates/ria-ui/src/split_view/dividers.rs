// Ported from ardia apps/browser/src/components/split/SplitChrome.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SplitDividers` and `DividerHandle` (`SplitChrome.tsx:21-29`, `:84-168`): one handle for each divider.
//!
//! Changes from Ardia: the hover and drag state of a handle is `SplitState::divider`, and a double click is the
//! second click of Rune's drag (`Drag::clicks`), so the drag and the double click share one gesture.

use rune::{Cursor, Drag, El, Tx, el};

use super::SplitState;
use super::placeholder::{Divider, DividerKind};
use crate::host::Host;
use crate::ui::theme::{capsule, use_theme};

/// `HANDLE_THICKNESS`, `HANDLE_LENGTH` (`SplitChrome.tsx:167-168`).
pub const HANDLE_THICKNESS: f32 = 4.0;
pub const HANDLE_LENGTH: f32 = 36.0;

/// The opacity of a handle: 0 at rest, 0.32 on hover, 0.55 while it drags (`SplitChrome.tsx:162`).
pub fn handle_opacity(hovered: bool, dragging: bool) -> f32 {
    if dragging {
        0.55
    } else if hovered {
        0.32
    } else {
        0.0
    }
}

/// The hit area of a divider: its gap, grown 2 points on the leading edge and 4 points across
/// (`SplitChrome.tsx:140-148`), as `[left, top, width, height]`.
pub fn hit_area(divider: &Divider) -> [f32; 4] {
    let r = divider.rect;
    if divider.vertical {
        [r.x - 2.0, r.y, r.width + 4.0, r.height]
    } else {
        [r.x, r.y - 2.0, r.width, r.height + 4.0]
    }
}

/// `SplitDividers`: the handles of `dividers` in a split area `area` wide and high.
pub fn view<S: Host>(split: &SplitState, dividers: &[Divider], area: [f32; 2]) -> Vec<El> {
    dividers
        .iter()
        .map(|d| handle::<S>(split, *d, area))
        .collect()
}

fn handle<S: Host>(split: &SplitState, divider: Divider, area: [f32; 2]) -> El {
    let theme = use_theme();
    let kind = divider.kind;
    let vertical = divider.vertical;
    let hovered = split.divider.hovered == Some(kind);
    let dragging = split.divider.dragging == Some(kind);
    let [left, top, width, height] = hit_area(&divider);
    let (w, h) = if vertical {
        (HANDLE_THICKNESS, HANDLE_LENGTH)
    } else {
        (HANDLE_LENGTH, HANDLE_THICKNESS)
    };
    let key = match kind {
        DividerKind::Root(i) => format!("divider-r{i}"),
        DividerKind::Stack => "divider-s".to_owned(),
    };
    let extent = if vertical { area[0] } else { area[1] };
    let (cursor, label) = if vertical {
        (Cursor::ResizeColumn, "Split divider, vertical")
    } else {
        (Cursor::ResizeRow, "Split divider, horizontal")
    };
    el().key(key)
        .absolute(left, top)
        .size(width, height)
        .center()
        .cursor(if vertical { Cursor::ResizeColumn } else { Cursor::ResizeRow })
        .label(if vertical {
            "Split divider, vertical"
        } else {
            "Split divider, horizontal"
        })
        .on_hover_change(move |s: &mut S, on, _: &mut Tx| {
            let ui = &mut s.ui_mut().split.divider;
            if on {
                ui.hovered = Some(kind);
            } else if ui.hovered == Some(kind) {
                ui.hovered = None;
            }
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            let delta = if vertical { d.dx } else { d.dy };
            let phase = if d.cancelled() { rune::Phase::Up } else { d.phase };
            s.ui_mut().split.drag_divider(divider, extent, phase, delta, d.clicks);
            tx.instant();
        })
        .child(
            el().size(w, h)
                .radius(capsule(HANDLE_THICKNESS))
                .fill(theme.mark)
                .opacity(handle_opacity(hovered, dragging))
                .inert(),
        )
}

#[cfg(test)]
mod tests {
    use super::super::geometry::Rect;
    use super::*;

    #[test]
    fn the_hit_area_grows_on_the_leading_edge() {
        let v = Divider { kind: DividerKind::Root(0), rect: Rect::new(500.0, 0.0, 9.0, 600.0), vertical: true };
        assert_eq!(hit_area(&v), [498.0, 0.0, 13.0, 600.0]);
        let h = Divider { kind: DividerKind::Stack, rect: Rect::new(509.0, 300.0, 500.0, 9.0), vertical: false };
        assert_eq!(hit_area(&h), [509.0, 298.0, 500.0, 13.0]);
    }

    #[test]
    fn the_handle_shows_on_hover_and_more_while_it_drags() {
        assert_eq!(handle_opacity(false, false), 0.0);
        assert_eq!(handle_opacity(true, false), 0.32);
        assert_eq!(handle_opacity(true, true), 0.55);
    }
}
