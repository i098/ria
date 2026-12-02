// Ported from ardia apps/browser/src/components/settings/SettingsWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The sidebar of the Settings window (SettingsWindow.tsx:133-147, :201-216): the drag band, the search field,
//! then the search results while there is a query, else the list of panes.

use rune::{El, ScrollSpec, SystemMaterial, Tx, col, el};

use super::nav::settings_profile_for;
use super::search::{field, results};
use crate::host::Host;
use crate::settings::form::tokens::{pane_tile, pane_tint, pane_tint_ink, settings_layout};
use crate::settings::index::{PANES, PaneLook};
use crate::ui::primitives::{ListRow, SelectedTone, Text, symbol};
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `SIDEBAR_ITEM_HEIGHT` (SettingsWindow.tsx:213).
pub const SIDEBAR_ITEM_HEIGHT: f32 = 30.0;

/// The sidebar column, `top` points of drag band first (`sidebarTop`, SettingsWindow.tsx:43).
pub fn view<S: Host>(state: &S, top: f32) -> El {
    let theme = use_theme();
    let ui = state.ui();
    let settings = &ui.settings;
    let body = if settings.field.text.trim().is_empty() {
        let place = &settings.nav.place;
        col()
            .key("settings-panes")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(space::ML)
            .pb(space::L)
            .gap(space::XS)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .children(
                PANES
                    .iter()
                    .map(|look| item::<S>(look, look.id == place.pane)),
            )
    } else {
        results::<S>(settings)
    };
    col()
        .w(settings_layout::SIDEBAR_WIDTH)
        .h_full()
        .system_material(SystemMaterial::Popover)
        .child(el().w_full().h(top).window_drag())
        .child(field::<S>(ui, &theme))
        .child(body)
}

/// `SidebarItem` (SettingsWindow.tsx:201-211): the pane's tinted tile and its title; a press goes to the pane,
/// keeping the profile that the Profiles pane shows.
fn item<S: Host>(look: &'static PaneLook, selected: bool) -> El {
    let theme = use_theme();
    let tile = el()
        .size(pane_tile::SIZE, pane_tile::SIZE)
        .radius(pane_tile::RADIUS)
        .fill(pane_tint(look.tint))
        .center()
        .child(symbol(
            look.icon,
            pane_tile::SYMBOL,
            WeightName::Semibold,
            pane_tint_ink(),
        ));
    let tone = if selected {
        theme.roles.on_accent
    } else {
        theme.roles.text_primary
    };
    let pane = look.id;
    ListRow::new()
        .height(SIDEBAR_ITEM_HEIGHT)
        .selected(selected)
        .tone(SelectedTone::Accent)
        .build(move |_| tile)
        .child(Text::new(look.title).lines(1).color(tone).build())
        .role("tab")
        .label(look.title)
        .on_press_tx(move |s: &mut S, _tx: &mut Tx| {
            let nav = &mut s.ui_mut().settings.nav;
            let profile = settings_profile_for(pane, &nav.place);
            nav.go_to(pane, profile, None);
        })
}
