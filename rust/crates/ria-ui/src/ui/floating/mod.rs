// Ported from ardia apps/browser/src/components/ui/*.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The floating surfaces of the overlay layer: panels, glass, popovers, menus, dialogs, toasts, hover cards and
//! tooltips (issue #226).

pub mod dialog;
pub mod gallery;
pub mod glass;
pub mod menu;
pub mod overlays;
pub mod panel;
pub mod popover;
pub mod source;
pub mod toast;

pub use dialog::{
    Dialog, Note, Place, SHEET_MARGIN, SheetSize, Subtitle, dialog_actions, dialog_title, sheet,
};
pub use gallery::gallery;
pub use glass::{
    GlassFill, GlassLook, GlassState, GlassSurface, control_glass_tint, panel_glass_tint,
    use_glass, use_glass_look,
};
pub use menu::{MenuRow, menu_row_fill, menu_separator};
pub use overlays::{SHOW_DELAY_MS, SPAN, hover_card, tooltip_above, tooltip_transition};
pub use panel::{Panel, over_page, shadow_of};
pub use popover::{
    PANEL_CLOSE_OFFSET, POPOVER_MARGIN, PanelHeader, Popover, PopoverWidth, panel_close_button,
    panel_radius, popover_surface, popover_transition, popover_value, row_radius, timing_spring,
};
pub use source::{glass_look, set_glass_look};
pub use toast::{Toast, toast_transition};
