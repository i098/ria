// Ported from ardia apps/browser/src/components/sidebar/geometry.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The geometry of the sidebar: the header and the first row, the groups, the field on top of the list, the
//! footer, and the shape of a split pane (`geometry.ts`, `splitPaneGeometry.ts`).
//!
//! Changes from Ardia:
//! - The place of the traffic lights that the header follows is in `state/windows/dockMotion.ts:7-17`. The three
//!   values that the sidebar reads are here: [`LIGHTS_CENTER`], [`toolbar_lights_center`] and
//!   [`ARC_LIGHTS_CENTER`].
//! - `profileSwitcher.height` (`components/profiles/tokens.ts:12`) is [`PROFILE_SWITCHER_HEIGHT`] until the
//!   profile switcher ports its tokens.
//! - The getters read the active look through `crate::ui::theme::layout`, and `groupMembersPadBottom` takes the
//!   count of the members that show.

use ria_state::browser::SidebarSide;
use ria_state::shared::sidebar_metrics::{GROUP_MEMBERS_PAD_BOTTOM, SIDEBAR_GROUP};
use ria_state::shared::toolbar_row::{compact_lift, toolbar_row_of};
use ria_state::shared::window_layout::CARD_INSET;

use super::scroll_edge::SCROLL_EDGE;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, ToolbarRow, layout, radius};

/// The pad of a live folder box (`geometry.ts:9`).
pub const LIVE_FOLDER_PAD: f32 = 2.0;
/// The indent of a group box (`lib/sidebarMetrics.ts:15`).
pub const GROUP_INDENT: f32 = SIDEBAR_GROUP.indent as f32;
/// The width of the border of a group box.
pub const GROUP_BORDER: f32 = SIDEBAR_GROUP.border as f32;
/// The radius of a group box.
pub const GROUP_RADIUS: f32 = SIDEBAR_GROUP.radius as f32;
/// The radius of the inside of a group box's border (`geometry.ts:13`).
pub const GROUP_INNER_RADIUS: f32 = GROUP_RADIUS - GROUP_BORDER;
/// The inset of a group box.
pub const GROUP_INSET: f32 = SIDEBAR_GROUP.inset as f32;
/// The pad of a live folder box with its border (`geometry.ts:15`).
pub const LIVE_FOLDER_BOX_PAD: f32 = LIVE_FOLDER_PAD + GROUP_BORDER;
/// The margin that pulls the header of a live folder out to the edge of its box (`geometry.ts:16`).
pub const LIVE_FOLDER_HEADER_MARGIN: f32 = -LIVE_FOLDER_BOX_PAD;

/// The pad under the members of a group (`geometry.ts:17`): the group inset less its border when members show.
pub fn group_members_pad_bottom(shown: usize) -> f32 {
    if shown != 0 {
        GROUP_MEMBERS_PAD_BOTTOM as f32
    } else {
        0.0
    }
}

/// The field on top of the list (`geometry.ts:19-27`). Its height is the row height and its radius the chrome
/// radius of the active look.
pub mod sidebar_field {
    use crate::ui::theme::{RadiusName, layout};

    pub const TOP: f32 = 46.0;

    /// `layout.rowHeight`.
    pub fn height() -> f32 {
        layout::row_height()
    }

    /// `radius.chrome`.
    pub fn radius() -> f32 {
        crate::ui::theme::radius(RadiusName::Chrome)
    }
}

/// The band above and below the field on top of the list (`geometry.ts:29`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldBand {
    pub above: f32,
    pub below: f32,
}

/// `SIDEBAR_FIELD_BOTTOM` (`geometry.ts:29`).
pub const SIDEBAR_FIELD_BOTTOM: FieldBand = FieldBand {
    above: 6.0,
    below: 8.0,
};

/// The height of the field on top of the list with its band (`geometry.ts:30`).
pub fn bottom_field_band() -> f32 {
    SIDEBAR_FIELD_BOTTOM.above + sidebar_field::height() + SIDEBAR_FIELD_BOTTOM.below
}

const DOWNLOADS_BUTTON_SIZE: f32 = 34.0;
const FOOTER_BAND_BOTTOM: f32 = 3.0;

/// `profileSwitcher.height` (`components/profiles/tokens.ts:12`).
pub const PROFILE_SWITCHER_HEIGHT: f32 = 41.0;

const FOOTER_DOWNLOADS_BOTTOM: f32 = FOOTER_BAND_BOTTOM
    + (PROFILE_SWITCHER_HEIGHT - FOOTER_BAND_BOTTOM - DOWNLOADS_BUTTON_SIZE) / 2.0;

/// The downloads button of the footer (`geometry.ts:34-38`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FooterDownloads {
    pub bottom: f32,
    pub left: f32,
    pub size: f32,
}

/// `SIDEBAR_FOOTER_DOWNLOADS` (`geometry.ts:34-38`): a 34-point button, centred in the band under the profile
/// switcher, 3 points above the bottom.
pub const SIDEBAR_FOOTER_DOWNLOADS: FooterDownloads = FooterDownloads {
    bottom: FOOTER_DOWNLOADS_BOTTOM,
    left: FOOTER_DOWNLOADS_BOTTOM,
    size: DOWNLOADS_BUTTON_SIZE,
};

/// The gap between the header of the sidebar and the first row (`geometry.ts:39-41`): 6 under a field on top,
/// else the distance from the header to the pinned tiles.
pub fn list_top_gap(field_on_top: bool) -> f32 {
    if field_on_top {
        6.0
    } else {
        layout::PINNED_TOP - layout::SIDEBAR_HEADER
    }
}

/// The header of the sidebar with the field on top (`geometry.ts:43`).
pub fn sidebar_header_with_field() -> f32 {
    sidebar_field::TOP + sidebar_field::height()
}

/// How far the toolbar lifts so that the line of the sidebar does not sit above the toolbar row
/// (`geometry.ts:45-49`).
pub fn toolbar_edge_lift(header: f32, frame: f32, row: ToolbarRow) -> f32 {
    let sidebar_line = header + list_top_gap(false) - SCROLL_EDGE.inset - SCROLL_EDGE.line;
    let toolbar_line = frame + row.height - SCROLL_EDGE.line;
    (sidebar_line - toolbar_line).max(0.0)
}

/// The header of the sidebar (`geometry.ts:51-54`): the header with its field when the field is on top, the
/// header of the layout when the address bar is in the sidebar, else the header lifted by the distance that the
/// lights sit above their default place.
pub fn sidebar_header_of(address_bar: bool, lights_y: f32, field_on_top: bool) -> f32 {
    if field_on_top {
        return sidebar_header_with_field();
    }
    if address_bar {
        layout::SIDEBAR_HEADER
    } else {
        layout::SIDEBAR_HEADER - (LIGHTS_CENTER[1] - lights_y)
    }
}

/// The top of the first row of the list (`geometry.ts:56-58`).
pub fn first_row_top_of(address_bar: bool, lights_y: f32, field_on_top: bool) -> f32 {
    sidebar_header_of(address_bar, lights_y, field_on_top) + list_top_gap(field_on_top)
}

/// The x of the traffic lights (`state/windows/dockMotion.ts:7`).
const LIGHTS_X: f32 = 25.0;
/// How far below the top of the card the lights sit (`state/windows/dockMotion.ts:8`).
const LIGHTS_BELOW_CARD_TOP: f32 = 21.0;

/// The centre of the traffic lights by default (`state/windows/dockMotion.ts:9`): (25, 30).
pub const LIGHTS_CENTER: [f32; 2] = [LIGHTS_X, CARD_INSET as f32 + LIGHTS_BELOW_CARD_TOP];

/// The centre of the traffic lights over a toolbar row (`state/windows/dockMotion.ts:11-16`). A compact row
/// lifts them by the lift of the compact row; `frame` is the inset of the page frame.
pub fn toolbar_lights_center(compact: bool, frame: f32) -> [f32; 2] {
    let lift = if compact {
        compact_lift(&toolbar_row_of(true)) as f32
    } else {
        0.0
    };
    [LIGHTS_X, frame + LIGHTS_BELOW_CARD_TOP - lift]
}

/// The centre of the traffic lights with the address bar in the sidebar (`state/windows/dockMotion.ts:17`):
/// (25, 24).
pub const ARC_LIGHTS_CENTER: [f32; 2] = [25.0, 24.0];

/// The insets of a split pane (`splitPaneGeometry.ts:4`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitPane {
    pub inset: f32,
    pub gap: f32,
    pub close_inset: f32,
}

/// `SPLIT_PANE` (`splitPaneGeometry.ts:4`).
pub const SPLIT_PANE: SplitPane = SplitPane {
    inset: space::XS,
    gap: space::XS,
    close_inset: space::XXS,
};

/// The largest number of panes that a row can split into (`splitPaneGeometry.ts:5`). A fourth pane is refused.
pub const SPLIT_MAX_PANES: usize = 3;

/// The shape of a pane preview in a row (`splitPaneGeometry.ts:7-11`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitPaneShape {
    pub height: f32,
    pub corner: f32,
    pub close_box: f32,
    pub close_corner: f32,
}

/// `splitPaneShape` (`splitPaneGeometry.ts:7-11`): a row less the inset on both sides, with concentric corners.
pub fn split_pane_shape() -> SplitPaneShape {
    let height = layout::row_height() - SPLIT_PANE.inset * 2.0;
    let corner = (radius(RadiusName::Chrome) - SPLIT_PANE.inset).max(0.0);
    SplitPaneShape {
        height,
        corner,
        close_box: height - SPLIT_PANE.close_inset * 2.0,
        close_corner: (corner - SPLIT_PANE.close_inset).max(0.0),
    }
}

/// The width of a preview slot and the distance from one slot to the next (`splitPaneGeometry.ts:16`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewSlots {
    pub slot: f32,
    pub pitch: f32,
}

/// `previewSlots` (`splitPaneGeometry.ts:13-17`): the width of a row shared by the panes and one more slot.
pub fn preview_slots(width: f32, panes: usize) -> PreviewSlots {
    let slots = panes + 1;
    let slot =
        (width - SPLIT_PANE.inset * 2.0 - SPLIT_PANE.gap * (slots - 1) as f32) / slots as f32;
    PreviewSlots {
        slot,
        pitch: slot + SPLIT_PANE.gap,
    }
}

/// The row that a pane preview drops into: its origin and its width (`splitPaneGeometry.ts:19`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneRow {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// The place of a pane preview in a row (`splitPaneGeometry.ts:23`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSlot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub corner: f32,
}

/// `previewPaneSlot` (`splitPaneGeometry.ts:19-24`): the slot of a pane preview on a side of the row, or `None`
/// when the row already has its largest number of panes.
pub fn preview_pane_slot(row: PaneRow, panes: usize, side: SidebarSide) -> Option<PaneSlot> {
    if panes >= SPLIT_MAX_PANES {
        return None;
    }
    let PreviewSlots { slot, pitch } = preview_slots(row.w, panes);
    let SplitPaneShape { height, corner, .. } = split_pane_shape();
    let leading = if side == SidebarSide::Left {
        0.0
    } else {
        panes as f32 * pitch
    };
    Some(PaneSlot {
        x: row.x + SPLIT_PANE.inset + leading,
        y: row.y + SPLIT_PANE.inset,
        w: slot.max(0.0),
        h: height,
        corner,
    })
}
