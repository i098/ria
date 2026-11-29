// Ria original, no Ardia source.
// The named slots of the page overlays that other folders build (issue #314): find, panes, site, media and swipe.

//! A named, empty slot for each overlay that `PageOverlays.tsx` mounts from another folder. The slot keeps the
//! place and the order of the overlay, and the anchor of a prompt or panel, so the issue of that folder only fills
//! it. A slot draws nothing.

use rune::{El, el};

use crate::ui::theme::tokens::popover_width;

/// An overlay of another folder, in the order `PageOverlays.tsx:63-98` mounts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    FindBar,
    SadTab,
    PermissionPrompt,
    PasswordPrompt,
    AutofillPrompt,
    VerificationCodeOffer,
    ExternalAppPrompt,
    EngineOffer,
    BlockedPopups,
    SiteControls,
    Zoom,
    HiddenElements,
    SharePicker,
    DeviceChooser,
    CastPicker,
    NavigationOverlays,
    HistoryPopover,
    SelectionPopover,
}

/// The key of each slot, the Ardia component it holds, in the order of [`Slot`].
const NAMES: [&str; 18] = [
    "FindBar",
    "SadTab",
    "PermissionPrompt",
    "PasswordPrompt",
    "AutofillPrompt",
    "VerificationCodeOffer",
    "ExternalAppPrompt",
    "EngineOfferPrompt",
    "BlockedPopupsPrompt",
    "SiteControlsPanel",
    "ZoomPanel",
    "HiddenElementsPanel",
    "SharePicker",
    "DeviceChooser",
    "CastPicker",
    "NavigationOverlays",
    "HistoryPopover",
    "SelectionPopover",
];

impl Slot {
    /// The key of the slot, the Ardia component it holds.
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// The width of an anchored prompt or panel (`*_WIDTH` of `site/`, `window/HistoryPopover.tsx`).
    pub fn width(self) -> f32 {
        match self {
            Slot::PermissionPrompt | Slot::EngineOffer | Slot::HistoryPopover => popover_width::S,
            Slot::ExternalAppPrompt | Slot::DeviceChooser => popover_width::M,
            Slot::BlockedPopups | Slot::HiddenElements => popover_width::L,
            // `SITE_PANEL.width` (`SiteControlsParts.tsx:9`) and `ZOOM_POPOVER_WIDTH` (`ZoomControls.tsx:32`).
            Slot::SiteControls => 288.0,
            Slot::Zoom => 236.0,
            _ => 0.0,
        }
    }
}

/// The empty slot of `kind`, at `at` (left, top) when the overlay is anchored.
pub fn slot(kind: Slot, at: Option<(f32, f32)>) -> El {
    let e = el().key(kind.name());
    match at {
        Some((left, top)) => e.absolute(left, top).w(kind.width()),
        None => e,
    }
}
