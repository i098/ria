// Ported from ardia apps/browser/src/components/settings/panes/SwitchingTabs.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SwitchingTabsSection`: what the switch-tabs key does, and a note when the user set custom keys.
//!
//! Changes from Ardia: `goToSettingsPane("shortcuts")` opens the Shortcuts route in the shell; the stores are the
//! placeholders of `placeholder.rs`.

use ria_state::commands::CtrlTabPreset;
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use rune::{El, col, row};

use super::placeholder::{
    CtrlTabChoice, choose_ctrl_tab, ctrl_tab_custom_query, placeholder_ctrl_tab_choice,
    set_shortcuts_query,
};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::{
    Anchor, AnchorShape, PictureChoice, PictureSize, SectionHeader, ctrl_tab_preview, form_field,
};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::Push;
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{TypeSize, use_theme};

/// `CTRL_TAB` (SwitchingTabs.tsx:14-17).
const CTRL_TAB: [(CtrlTabPreset, &str, &str); 2] = [
    (
        CtrlTabPreset::Step,
        "Step through tabs",
        "Goes one tab down the list, like Chrome.",
    ),
    (
        CtrlTabPreset::Switcher,
        "Recent tabs switcher",
        "Shows recent tabs; let go to switch, like Arc.",
    ),
];

/// `SwitchingTabsSection` (SwitchingTabs.tsx:19-38).
pub fn switching_tabs_section<S: Host>() -> Vec<El> {
    let choice = placeholder_ctrl_tab_choice();
    let mut cards = row().gap(space::XL).role("radiogroup");
    for (preset, title, caption) in CTRL_TAB {
        cards = cards.child(
            PictureChoice::new(
                title,
                choice == CtrlTabChoice::Preset(preset),
                PictureSize::L,
            )
            .caption(caption)
            .build::<S>(
                format!("appearance-ctrl-tab-{title}"),
                ctrl_tab_preview(preset),
                move |_| choose_ctrl_tab(preset),
            ),
        );
    }
    let mut field = col().child(cards);
    if choice == CtrlTabChoice::Custom {
        field = field.child(custom_ctrl_tab_note::<S>());
    }
    SectionHeader::new()
        .title("Switching tabs")
        .build::<S>()
        .into_iter()
        .chain(
            Anchor::new(Some(SettingId::AppearanceCtrlTab))
                .shape(AnchorShape::Card)
                .build::<S>(form_field(
                    setting(SettingId::AppearanceCtrlTab).title.clone(),
                    false,
                    field,
                )),
        )
        .collect()
}

/// `CustomCtrlTabNote` (SwitchingTabs.tsx:40-53).
fn custom_ctrl_tab_note<S: Host>() -> El {
    let show_keys = Push::new("Show in Shortcuts").build(&use_theme(), |s: &mut S| {
        set_shortcuts_query(ctrl_tab_custom_query());
        s.ui_mut().open(Route::SettingsShortcuts);
    });
    row()
        .gap(space::S)
        .items_center()
        .mt(space::L)
        .child(
            Text::new(format!(
                "Custom: you set your own keys for {} in Shortcuts. Pick one above to use it instead.",
                PLATFORM_TERMS.switch_tabs_key
            ))
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .build()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(show_keys)
}
