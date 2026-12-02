// Ported from ardia apps/browser/src/components/omnibox/OmniboxFrame.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The frames of the bar: the dropdown of the sidebar address bar, the panel of the command bar and the New Tab
//! hero bar, the bottom row of the panel, and the dictate button.
//!
//! Changes from Ardia:
//! - The frame takes its parts as [`Frame`], built elements in the place of the React nodes. `rootRef` is not
//!   ported: Rune finds an element by its key.
//! - `ContextMenuArea captureDescendants` is the secondary press of the header row, so the menu covers the header
//!   only, as in Ardia.
//! - The rows hover of the list (`rowsHover`) is the list element itself: Rune tracks the hover on the element.
//! - The glass dictate button lights its glass through a hover group ([`super::go_button`]).

use ria_core::search::site_search::SearchScope;
use rune::{El, col, el, row};

use super::add_chip::add_chip;
use super::bar_field::field_look;
use super::chrome::{BarChrome, BarVariant};
use super::go_button::{GoState, glass_layers, go_button};
use super::pulse_ink::StaticScopeInk;
use super::scope_chip::scope_chip;
use super::scope_pulse::ScopePulse;
use super::tokens::{bar, go_button as go};
use crate::favicon::FaviconSource;
use crate::ui::controls::IconSize;
use crate::ui::controls::button::{ContextMenu, IconButton, IconPalette, Lit};
use crate::ui::floating::glass::{GlassState, GlassSurface, use_glass};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::{capsule, ink};
use crate::ui::theme::use_theme;

/// The parts that both frames place (`FrameProps`, `OmniboxFrame.tsx:10-19`).
pub struct Frame<'a, S> {
    pub leading_icon: El,
    pub scope: Option<&'a SearchScope>,
    pub field: El,
    pub list: El,
    pub pulse: El,
    pub on_context_menu: Option<ContextMenu<S>>,
    pub favicons: &'a dyn FaviconSource,
    pub profile_id: &'a str,
}

/// The Site Controls button of the dropdown: its handle and what a press does.
pub struct SiteControls<F> {
    pub lit: Lit,
    pub on_press: F,
}

impl<S: 'static> Frame<'_, S> {
    /// The header row: the icon slot, the scope chip, the field, with the frame's context menu.
    fn header(&mut self, header: El, large: bool) -> El {
        let mut header = header.center_y().child(
            col()
                .w(bar::ICON_SLOT)
                .items_center()
                .child(std::mem::replace(&mut self.leading_icon, el())),
        );
        if let Some(scope) = self.scope {
            header = header.child(scope_chip(scope, large, self.favicons, self.profile_id));
        }
        header = header.child(std::mem::replace(&mut self.field, el()));
        match self.on_context_menu.take() {
            Some(menu) => header.on_secondary_press(move |s: &mut S, press, tx| menu(s, press, tx)),
            None => header,
        }
    }

    /// `DropdownFrame` (`OmniboxFrame.tsx:23-51`). The Site Controls button shows when the tab has a URL.
    pub fn dropdown(
        mut self,
        site_controls: Option<SiteControls<impl Fn(&mut S) + 'static>>,
    ) -> El {
        let theme = use_theme();
        let header = row()
            .w_full()
            .h(bar::dropdown::HEIGHT)
            .pl(bar::dropdown::LEFT)
            .pr(bar::dropdown::RIGHT)
            .gap(bar::dropdown::GAP);
        let mut header = self.header(header, false);
        if let Some(controls) = site_controls {
            let on_press = controls.on_press;
            header = header.child(
                IconButton {
                    glyph: Some(bar::site_controls::GLYPH),
                    ..IconButton::new("info.circle")
                }
                .size(IconSize::L)
                .capsule()
                .color(theme.roles.text_secondary)
                .tooltip("Site Controls")
                .build(
                    &theme,
                    &controls.lit,
                    move |s: &mut S, _| on_press(s),
                    None,
                ),
            );
        }
        col()
            .w_full()
            .child(self.pulse)
            .child(header)
            .child(self.list)
    }

    /// `PanelFrame` (`OmniboxFrame.tsx:53-79`): `row_height` is the header height of the panel form, 55 unless
    /// the bar sets another.
    pub fn panel(mut self, hero: bool, row_height: f32, bottom: El) -> El {
        let header = row()
            .w_full()
            .h(if hero {
                bar::panel::HERO_HEIGHT
            } else {
                row_height
            })
            .pl(if hero {
                bar::panel::HERO_ICON_LEFT
            } else {
                bar::panel::ICON_LEFT
            })
            .pr(bar::panel::RIGHT)
            .gap(if hero {
                bar::panel::HERO_GAP
            } else {
                bar::panel::GAP
            });
        let header = self.header(header, hero);
        col()
            .w_full()
            .child(self.pulse)
            .child(header)
            .child(col().w_full().child(self.list).child(bottom))
    }
}

/// `BottomRow` (`OmniboxFrame.tsx:81-99`): the add chip, a spacer, the dictate button when there is one, and the
/// go button.
pub fn bottom_row(hero: bool, add_chip: El, dictate: Option<El>, go_button: El) -> El {
    let mut line = row()
        .w_full()
        .center_y()
        .pl(if hero {
            bar::bottom::HERO_LEFT
        } else {
            bar::bottom::LEFT
        })
        .pr(if hero {
            bar::bottom::HERO_RIGHT
        } else {
            bar::bottom::RIGHT
        })
        .h(if hero {
            bar::bottom::HERO_HEIGHT
        } else {
            bar::bottom::HEIGHT
        })
        .mb(if hero { bar::bottom::HERO_BELOW } else { 0.0 })
        .child(add_chip)
        .child(el().grow(1.0));
    if let Some(dictate) = dictate {
        line = line.child(dictate);
    }
    line.child(go_button)
}

/// `DictateButton` (`OmniboxFrame.tsx:101-122`): the mic, on a 32 point glass capsule when controls draw glass.
pub fn dictate_button<S: 'static>(lit: &Lit, on_press: impl Fn(&mut S) + 'static) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let button = IconButton {
        glyph: Some(bar::bottom::MIC),
        ..IconButton::new("mic")
    }
    .color(roles.text_tertiary)
    .tooltip("Dictate");
    let on_press = move |s: &mut S, _| on_press(s);
    if !use_glass(GlassSurface::Controls) {
        return button.build(&theme, lit, on_press, None);
    }
    let radius = capsule(go::HEIGHT);
    let [rest, lit_glass] = glass_layers(&theme, radius, GlassState::Rest, GlassState::Lit);
    let button = IconButton {
        box_: Some(go::HEIGHT),
        ..button
    }
    .capsule()
    .palette(IconPalette {
        icon: roles.text_tertiary,
        icon_disabled: roles.icon_disabled,
        hover: ink::CLEAR,
        pressed: roles.toolbar_pressed,
    });
    el().hover_group()
        .child(rest)
        .child(lit_glass)
        .child(button.build(&theme, lit, on_press, None))
}

/// The bar of `chrome` with placeholder parts and no actions, for [`super::view`].
pub(super) fn demo<S: 'static>(
    chrome: &BarChrome,
    favicons: &dyn FaviconSource,
    now_ms: f64,
) -> El {
    let theme = use_theme();
    let hero = chrome.variant == BarVariant::Hero;
    let pulse = ScopePulse::mounted::<StaticScopeInk>(chrome.scope.as_ref(), &theme);
    let leading = symbol(
        "magnifyingglass",
        bar::LEADING_ICON,
        WeightName::Regular,
        theme.roles.text_secondary,
    );
    let edit = rune::TextEdit::new("");
    let frame = Frame::<S> {
        leading_icon: leading,
        scope: chrome.scope.as_ref(),
        field: field_look(chrome, &edit),
        list: el(),
        pulse: pulse.view(chrome.variant, now_ms),
        on_context_menu: None,
        favicons,
        profile_id: "default",
    };
    if chrome.variant == BarVariant::Sidebar {
        return frame.dropdown(chrome.site_controls.then(|| SiteControls {
            lit: Lit::new(true),
            on_press: |_: &mut S| {},
        }));
    }
    let bottom = bottom_row(
        hero,
        add_chip(|_: &mut S| {}),
        Some(dictate_button(&Lit::new(false), |_: &mut S| {})),
        go_button(
            super::go_button::destination_label(None),
            GoState::new(hero, "", false),
            |_: &mut S| {},
        ),
    );
    frame.panel(hero, bar::panel::HEIGHT, bottom)
}
