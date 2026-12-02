// Ported from ardia apps/browser/src/components/window/PageOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The overlay host of one page (`PageOverlays.tsx:30-121`): the find bar, the status bubble, the loading pill, the
//! control pill, the prompts, the new tab notice, the pickers and the site panels, in Ardia's order, each one on
//! top of the one before. `besidePeekPopovers` moves the popovers beside a peek, and `PeekPage` keeps only the
//! two pills over a peek.
//!
//! Changes from Ardia:
//! - The overlays of other folders are named empty slots ([`super::placeholder_slots`]) at their anchors.
//! - The status layer holds a placeholder bubble with the page status in a tile until the bubble of the window
//!   panes lands; Ardia's `statusStyle` fade of the layer belongs to that bubble.
//! - `startPopoverEscape` belongs to the site panels; the host shows the panel slot of the current popover with
//!   the popover transition of the floating kit (`usePanelsPresence`).
//! - `TabWebView` is drawn by the page host of `ria-host-mac` under the overlay layer, so `peek_page` holds only
//!   the overlays.

use rune::{Cx, El, col, el};

use crate::host::Host;
use crate::ui::floating::popover_transition;
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

use super::anchors::{POPOVER_MARGIN, PageAnchor, PageSurface, fit_left, page_surface_left};
use super::control_pill::control_pill;
use super::frozen_page::frozen_page;
use super::hud::{Shape, hud, window_colors};
use super::loading_pill::loading_pill;
use super::new_tab_drop_area::new_tab_drop_area;
use super::new_tab_notice::new_tab_notice;
use super::placeholder_slots::{Slot, slot};
use super::state::{self, Popover, with_store};

/// The props of `PageOverlays` (`PageOverlays.tsx:30-52`).
#[derive(Clone, Debug)]
pub struct PageOverlays<'a> {
    pub tab: &'a str,
    pub window: &'a str,
    /// The width of the pane.
    pub width: f32,
    pub anchor: PageAnchor,
    pub new_tab_shown: bool,
    pub popovers: bool,
    pub cli_pill: bool,
    pub loading_pill: bool,
}

impl<'a> PageOverlays<'a> {
    /// The defaults of Ardia: popovers and the loading pill on, the control pill off.
    pub fn new(
        tab: &'a str,
        window: &'a str,
        width: f32,
        anchor: PageAnchor,
        new_tab_shown: bool,
    ) -> Self {
        PageOverlays {
            tab,
            window,
            width,
            anchor,
            new_tab_shown,
            popovers: true,
            cli_pill: false,
            loading_pill: true,
        }
    }

    /// `at(surface, width)` (`PageOverlays.tsx:58`).
    fn at(&self, surface: PageSurface, kind: Slot) -> Option<(f32, f32)> {
        Some((
            page_surface_left(self.anchor, surface, self.width, kind.width()),
            POPOVER_MARGIN,
        ))
    }

    /// The overlays, bottom first, in a layer over the whole page.
    pub fn build<S: 'static>(&self) -> El {
        let (tab, window, shown) = (self.tab, self.window, !self.new_tab_shown);
        let (status, status_at_top, loading, popover) = with_store(|store| {
            (
                store.page_status(tab),
                store.status_at_top(tab),
                store.lasting_load(tab),
                store.popover(tab),
            )
        });
        let mut layers = vec![
            slot(Slot::FindBar, None),
            status_layer(status, status_at_top, (self.width / 2.0).max(160.0)),
            slot(Slot::SadTab, None),
        ];
        if shown && self.loading_pill {
            layers.push(loading_pill(loading).key("loading-pill-row"));
        }
        if self.cli_pill {
            layers.push(control_pill::<S>().key("control-pill-layer"));
        }
        if shown {
            layers.push(slot(
                Slot::PermissionPrompt,
                self.at(PageSurface::Prompt, Slot::PermissionPrompt),
            ));
        }
        layers.extend([
            slot(Slot::PasswordPrompt, None),
            slot(Slot::AutofillPrompt, None),
            slot(Slot::VerificationCodeOffer, None),
            new_tab_notice::<S>(window, tab, POPOVER_MARGIN, POPOVER_MARGIN)
                .key("new-tab-notice-layer"),
        ]);
        if shown {
            layers.push(slot(
                Slot::ExternalAppPrompt,
                self.at(PageSurface::Prompt, Slot::ExternalAppPrompt),
            ));
            layers.push(slot(
                Slot::EngineOffer,
                self.at(PageSurface::Prompt, Slot::EngineOffer),
            ));
        }
        if self.popovers {
            layers.extend(popover_slots(popover, |kind| {
                self.at(PageSurface::SiteButton, kind)
            }));
        }
        layers.push(slot(Slot::SharePicker, None));
        if shown {
            layers.push(slot(
                Slot::DeviceChooser,
                self.at(PageSurface::Prompt, Slot::DeviceChooser),
            ));
        }
        layers.extend([
            slot(Slot::CastPicker, None),
            slot(Slot::NavigationOverlays, None),
            slot(Slot::SelectionPopover, None),
        ]);
        stack(layers)
    }
}

/// Every layer over the same rect, later ones on top.
fn stack(layers: Vec<El>) -> El {
    el().absolute(0.0, 0.0).w_full().h_full().children(layers)
}

/// The blocked-popups prompt and the site panel of the current popover (`PageOverlays.tsx:79-80`, `:85-97`).
fn popover_slots(
    popover: Option<Popover>,
    place: impl Fn(Slot) -> Option<(f32, f32)>,
) -> Option<El> {
    let kind = match popover? {
        Popover::Popups => Slot::BlockedPopups,
        Popover::SiteControls => Slot::SiteControls,
        Popover::Zoom => Slot::Zoom,
        Popover::HiddenElements => Slot::HiddenElements,
    };
    Some(slot(kind, place(kind)).transition(popover_transition(false, false)))
}

/// The status layer (`PageOverlays.tsx:64-66`): pointer-transparent, over the page, with the bubble at the page
/// left, at the bottom or at the top.
fn status_layer(status: Option<String>, at_top: bool, max_width: f32) -> El {
    let layer = col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
        .key("status-layer");
    let layer = if at_top {
        layer.justify_start()
    } else {
        layer.justify_end()
    };
    let Some(status) = status else {
        return layer;
    };
    let colors = window_colors(use_theme().dark);
    // Placeholder bubble of the window panes: the status text in a tile.
    let text = Text::new(status)
        .size(TypeSize::Caption)
        .color(colors.status_text)
        .lines(1)
        .build();
    let bubble = hud(Shape::Tile, 22.0, [text])
        .key("StatusBubble")
        .max_w(max_width);
    layer.items_start().padding(space::XS).child(bubble)
}

/// `BesidePeekPopovers` (`PageOverlays.tsx:103-113`): the popovers of `tab` at `left` and `top`, clamped into
/// `room`, while a peek shows.
pub fn beside_peek_popovers(tab: &str, left: f32, top: f32, room: f32) -> El {
    let popover = with_store(|store| store.popover(tab));
    let fit = |kind: Slot| Some((fit_left(left, room, kind.width()), top));
    let mut layers: Vec<El> = popover_slots(popover, fit).into_iter().collect();
    layers.push(slot(Slot::HistoryPopover, fit(Slot::HistoryPopover)));
    stack(layers)
}

/// `PeekPage` (`PageOverlays.tsx:116-121`): over a shown peek, only the control pill and, in full screen, the
/// loading pill.
pub fn peek_page<S: 'static>(
    tab: &str,
    window: &str,
    width: f32,
    shown: bool,
    fullscreen: bool,
) -> El {
    if !shown {
        return stack(Vec::new());
    }
    let anchor = PageAnchor {
        toolbar: None,
        sidebar_right: false,
    };
    PageOverlays {
        cli_pill: true,
        loading_pill: fullscreen,
        ..PageOverlays::new(tab, window, width, anchor, false)
    }
    .build::<S>()
}

/// The route `PageOverlays` (`RIA_OPEN=page-overlays`): the placeholder tab with its frozen page, and every
/// overlay of the placeholder store over it.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let (window, tab) = (state::WINDOW, state::TAB);
    let width = cx.layout("page-overlays").map_or(1000.0, |rect| rect[2]);
    let (new_tab_shown, accepting) =
        with_store(|store| (store.new_tab_shown(window), store.drop_enabled(tab)));
    let page = frozen_page::<S>(window, Some(tab), 0.0).unwrap_or_else(el);
    let anchor = PageAnchor {
        toolbar: None,
        sidebar_right: false,
    };
    let overlays = PageOverlays {
        cli_pill: with_store(|store| store.cli_pill()),
        ..PageOverlays::new(tab, window, width, anchor, new_tab_shown)
    };
    el().key("page-overlays")
        .w_full()
        .h_full()
        .child(new_tab_drop_area::<S>(
            tab,
            new_tab_shown && accepting,
            page,
        ))
        .child(overlays.build::<S>())
}
