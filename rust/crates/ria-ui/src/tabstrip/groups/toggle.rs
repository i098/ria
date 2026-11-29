// Ported from ardia apps/browser/src/components/tabstrip/stripToggle.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The geometry of a group that collapses and expands (`stripToggle.ts`): the width of the group chip, the clip
//! edge of the members, the members that show in the pill and the frame of the glide.
//!
//! Changes from Ardia: an unmeasured frame is `None`, not `undefined`.

use crate::tabstrip::surface::layout::TAIL_EXPANDED;
use crate::tabstrip::surface::tokens::GROUP_TITLE_GAP;

/// The inset of the group name on each side.
pub const GROUP_NAME_INSET: f32 = 2.0;
const CLIP_TAIL: f32 = TAIL_EXPANDED - 2.25;
/// The glide of the header pill, A-047.
pub const TOGGLE_MS: f32 = 180.0;

/// `toggleEase`: cubic out.
pub fn toggle_ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// `groupChipWidth`: the chip from the measured icon `frame` and the `natural` name width, capped at `cap`.
pub fn group_chip_width(frame: Option<f32>, natural: Option<f32>, cap: f32) -> Option<f32> {
    let frame = frame?;
    Some(
        frame + GROUP_TITLE_GAP - GROUP_NAME_INSET
            + natural.map_or(0.0, |n| n.min(cap) + GROUP_NAME_INSET * 2.0),
    )
}

/// `memberClipEdge`: the edge the members clip to in a pill `pill` points wide.
pub fn member_clip_edge(pill: f32) -> f32 {
    pill - CLIP_TAIL
}

/// `MemberFrame`: the left of a member, the width that shows and its full width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemberFrame {
    pub left: f32,
    pub shown: f32,
    pub content: f32,
}

/// `revealedMembers`: the frames of the members after `start`, cut at the clip edge of the pill.
pub fn revealed_members(
    start: f32,
    offsets: &[f32],
    widths: &[f32],
    pill: f32,
) -> Vec<MemberFrame> {
    let edge = member_clip_edge(pill);
    widths
        .iter()
        .zip(offsets)
        .map(|(&content, &offset)| {
            let left = start + offset;
            MemberFrame {
                left,
                content,
                shown: content.min(edge - left).max(0.0),
            }
        })
        .collect()
}

/// `toggleFrame`: the frame at progress `t` of a glide from `from` to `to`.
pub fn toggle_frame(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * toggle_ease(t.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glide_eases_out_and_clamps_its_progress() {
        assert_eq!(toggle_frame(10.0, 110.0, -1.0), 10.0);
        assert_eq!(toggle_frame(10.0, 110.0, 2.0), 110.0);
        assert_eq!(toggle_frame(0.0, 100.0, 0.5), 87.5);
    }

    #[test]
    fn members_past_the_clip_edge_show_nothing_and_the_one_across_it_is_cut() {
        let edge = member_clip_edge(200.0);
        let frames = revealed_members(40.0, &[0.0, 104.0], &[100.0, 100.0], 200.0);
        assert_eq!(frames[0].shown, 100.0);
        assert_eq!(frames[1].left, 144.0);
        assert_eq!(frames[1].shown, (edge - 144.0).max(0.0));
        let closed = revealed_members(40.0, &[0.0, 104.0], &[100.0, 100.0], 60.0);
        assert!(closed.iter().all(|f| f.shown == 0.0));
    }

    #[test]
    fn the_chip_caps_the_name_and_waits_for_its_frame() {
        assert_eq!(group_chip_width(None, Some(50.0), 120.0), None);
        let wide = group_chip_width(Some(28.5), Some(500.0), 120.0).unwrap();
        assert_eq!(
            wide,
            28.5 + GROUP_TITLE_GAP - GROUP_NAME_INSET + 120.0 + 4.0
        );
    }
}
