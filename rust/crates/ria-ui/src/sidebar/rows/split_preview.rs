// Ported from ardia apps/browser/src/components/sidebar/SplitPreview.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The split preview of a row (`SplitPreview.tsx`): while a drag would add a pane to a row, the content of the
//! row fades out and the row shows its panes with one empty slot on the side of the drop. The shape of the panes
//! comes from the kit (`splitPaneGeometry.ts`, [`crate::sidebar::kit::geometry`]).
//!
//! Changes from Ardia:
//! - `useSplitPreview` keeps its state in hooks. Here [`use_split_preview`] keeps one entry per row key in a
//!   thread local: whether the row armed once, and the measured width of the row.
//! - Ardia springs the shown value to 0 and then clears the drawn side. Here the preview leaves the tree when it
//!   disarms, and its exit transition on the same spring fades it out.
//! - The side value is the x offset of each pane. A pane that mounts lands at its offset at once, and a change of
//!   side springs the offset (A-136).
//! - [`preview_fade`] sets the opacity on the content frame of the row. Ardia swaps a `View` for an
//!   `Animated.View`; a Rune element does not remount, so the frame is the wrapper.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::drag::SplitDropSide;
use rune::{Anim, Color, El, SpringPair, Transition, Tx, el, row};

use super::{ICON_MARKS, RowCx, SLEEPING};
use crate::sidebar::kit::geometry::{
    PreviewSlots, SPLIT_MAX_PANES, SPLIT_PANE, preview_slots, split_pane_shape,
};
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::row::{fade_label, sidebar_style};
use crate::sidebar::kit::tokens::{SPLIT_PREVIEW, row_glyph};
use crate::sidebar::rows::surfaces::profile_surfaces;
use crate::ui::motion::motion::SpringSpec;
use crate::ui::theme::{RadiusName, TypeSize, radius, sidebar_line_height, space};

/// The spring of the preview (A-135, `SPLIT_PREVIEW`): k 3947.84, c 125.66.
fn preview_spring() -> SpringSpec {
    SpringSpec {
        response: SPLIT_PREVIEW[0],
        damping: SPLIT_PREVIEW[1],
    }
}

/// `previews` (`SplitPreview.tsx:18`): a row arms its preview only with a drag side and fewer panes than the
/// limit.
pub fn split_preview_armed(side: Option<SplitDropSide>, panes: usize) -> bool {
    side.is_some() && panes < SPLIT_MAX_PANES
}

/// `fades` (`SplitPreview.tsx:22, 47`): a row that armed once keeps its fading content frame, so the content never
/// remounts mid-drag.
pub fn keeps_fade_wrapper(was_armed: bool, armed: bool) -> bool {
    was_armed || armed
}

/// `SplitPreviewMotion` (`SplitPreview.tsx:15`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitPreviewMotion {
    /// The side of the drop while the preview is armed.
    pub side: Option<SplitDropSide>,
    /// The content frame fades with the preview.
    pub fades: bool,
}

#[derive(Default)]
struct PreviewState {
    armed_once: bool,
    width: f32,
}

thread_local! {
    // shortcut: an entry stays after its row closes (a flag and a width), upgrade to a store slot per row when one lands.
    static PREVIEWS: RefCell<HashMap<String, PreviewState>> = RefCell::default();
}

/// `useSplitPreview` (`SplitPreview.tsx:17-48`) for the row of `key`.
pub fn use_split_preview(
    key: &str,
    side: Option<SplitDropSide>,
    panes: usize,
) -> SplitPreviewMotion {
    let armed = split_preview_armed(side, panes);
    let was_armed = PREVIEWS.with(|all| {
        let mut all = all.borrow_mut();
        let was = all.get(key).is_some_and(|p| p.armed_once);
        if armed && !was {
            all.entry(key.to_owned()).or_default().armed_once = true;
        }
        was
    });
    SplitPreviewMotion {
        side: side.filter(|_| armed),
        fades: keeps_fade_wrapper(was_armed, armed),
    }
}

/// `previewFade` (`SplitPreview.tsx:54-57`): the content frame of the row at the inverse of the preview value. A row
/// that never armed keeps its plain frame.
pub fn preview_fade(preview: &SplitPreviewMotion, content: El) -> El {
    if !preview.fades {
        return content;
    }
    content
        .opacity(if preview.side.is_some() { 0.0 } else { 1.0 })
        .opacity_motion(preview_spring().anim())
}

/// The x of each preview pane and of the empty slot (`SplitPreview.tsx:67-71`): the panes slide one pitch right
/// when the drop is on the left, and the empty slot takes the place they leave.
pub fn preview_offsets(panes: usize, pitch: f32, side: SplitDropSide) -> (Vec<f32>, f32) {
    let to_left = if side == SplitDropSide::Left {
        1.0
    } else {
        0.0
    };
    let placed = (0..panes)
        .map(|i| i as f32 * pitch + to_left * pitch)
        .collect();
    (placed, (1.0 - to_left) * panes as f32 * pitch)
}

/// `SplitPreview` (`SplitPreview.tsx:61-90`): over the row, the selected fill when the row is not active, one
/// empty slot and one pane per tab, placed by slot pitch. It draws its children once it knows the width of the row.
/// `None` while the preview is not armed.
pub fn split_preview<S: 'static>(
    cx: &RowCx,
    key: &str,
    preview: &SplitPreviewMotion,
    panes: &[String],
    row_active: bool,
) -> Option<El> {
    let side = preview.side?;
    let spring = preview_spring().rune();
    let owner = key.to_owned();
    let width = PREVIEWS.with(|all| all.borrow().get(key).map_or(0.0, |p| p.width));
    let layer = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(Transition::opacity().springs(SpringPair::new(spring, spring)))
        .on_layout_tx(move |_: &mut S, [_, _, w, _], tx: &mut Tx| {
            let changed = PREVIEWS.with(|all| {
                let mut all = all.borrow_mut();
                let entry = all.entry(owner.clone()).or_default();
                std::mem::replace(&mut entry.width, w) != w
            });
            if changed {
                tx.instant();
            }
        });
    if width <= 0.0 {
        return Some(layer);
    }
    let surfaces = profile_surfaces(&cx.theme);
    let shape = split_pane_shape();
    let PreviewSlots { slot, pitch } = preview_slots(width, panes.len());
    let (placed, empty) = preview_offsets(panes.len(), pitch, side);
    let pane = |x: f32, fill: Color| {
        el().absolute(SPLIT_PANE.inset, SPLIT_PANE.inset)
            .size(slot.max(0.0), shape.height)
            .radius(shape.corner)
            .fill(fill)
            .offset(x, 0.0)
            .offset_motion(Anim::from(spring))
    };
    let selected = (!row_active).then(|| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(radius(RadiusName::Chrome))
            .fill(cx.theme.roles.tab_selected)
    });
    let tabs = panes.iter().zip(placed).map(|(id, x)| {
        pane(x, surfaces.active_panes.rest).key(id.clone()).child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .pl(space::S)
                .pr(SPLIT_PANE.close_inset)
                .children(pane_preview(cx, id, None)),
        )
    });
    Some(
        layer
            .children(selected)
            .child(pane(empty, surfaces.empty_slot).key("empty-slot"))
            .children(tabs),
    )
}

/// `PanePreview` (`SplitPreview.tsx:92-102`): the compact icon of the tab and its title at the small size. Nothing
/// when the tab record is missing.
pub fn pane_preview(cx: &RowCx, tab_id: &str, color: Option<Color>) -> Vec<El> {
    let Some(tab) = cx.source.row(tab_id) else {
        return Vec::new();
    };
    let flags = cx.flags.flags(tab_id);
    let icon = TabIcon {
        tab_id: Some(tab_id.to_owned()),
        url: tab.url,
        favicon: tab.favicon,
        icon: tab.custom_icon,
        compact: true,
        profile_id: Some(tab.profile_id),
        marks: flags & ICON_MARKS,
        sleeping: flags & SLEEPING != 0,
        in_sidebar: true,
        ..TabIcon::default()
    };
    let title = tab.custom_title.unwrap_or(tab.title);
    let height = row_glyph::box_size().max(sidebar_line_height(TypeSize::Small) + 1.0);
    vec![
        tab_icon(&cx.theme, cx.images, &icon),
        fade_label(
            &title,
            sidebar_style(TypeSize::Small, None),
            color.unwrap_or(cx.theme.roles.text_tab),
        )
        .grow(1.0)
        .h(height)
        .ml(space::XS),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // splitPreviewFade.test.mjs:10-16
    #[test]
    fn a_row_that_never_arms_keeps_its_plain_frame() {
        let row = use_split_preview("test-never", None, 1);
        assert!(!row.fades);
        assert_eq!(row.side, None);
    }

    // splitPreviewFade.test.mjs:18-28
    #[test]
    fn an_armed_row_keeps_its_fading_frame_after_it_disarms() {
        assert!(!use_split_preview("test-armed", None, 1).fades);
        let armed = use_split_preview("test-armed", Some(SplitDropSide::Left), 1);
        assert!(armed.fades);
        assert_eq!(armed.side, Some(SplitDropSide::Left));
        let disarmed = use_split_preview("test-armed", None, 1);
        assert!(
            disarmed.fades,
            "disarming keeps the frame instead of remounting the content"
        );
        assert_eq!(disarmed.side, None);
        assert!(keeps_fade_wrapper(true, false));
        assert!(!keeps_fade_wrapper(false, false));
    }

    // splitPreviewFade.test.mjs:30-36
    #[test]
    fn a_split_at_the_pane_limit_never_previews() {
        let row = use_split_preview("test-limit", Some(SplitDropSide::Right), 99);
        assert!(!row.fades);
        assert!(!split_preview_armed(
            Some(SplitDropSide::Right),
            SPLIT_MAX_PANES
        ));
        assert!(split_preview_armed(
            Some(SplitDropSide::Right),
            SPLIT_MAX_PANES - 1
        ));
        assert!(!split_preview_armed(None, 1));
    }

    #[test]
    fn the_spring_is_split_preview() {
        let physics = crate::ui::motion::spring(preview_spring());
        assert!((physics.stiffness - 3947.84).abs() < 0.01);
        assert!((physics.damping - 125.66).abs() < 0.01);
    }

    #[test]
    fn panes_slide_one_pitch_right_for_a_drop_on_the_left() {
        assert_eq!(
            preview_offsets(2, 10.0, SplitDropSide::Left),
            (vec![10.0, 20.0], 0.0)
        );
        assert_eq!(
            preview_offsets(2, 10.0, SplitDropSide::Right),
            (vec![0.0, 10.0], 20.0)
        );
    }
}
