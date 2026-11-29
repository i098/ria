// Ported from ardia apps/browser/src/components/onboarding/Personalize.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `TabLayoutPicker`: two radio cards with a mini window ("Sidebar" and "Classic") and the "Sidebar on the"
//! segmented control, which goes faint and ignores presses while tabs sit along the top.
//!
//! Changes from Ardia:
//! - `toggleTabLayout` and `chooseSidebarSide` write the settings draft ([`with_draft`]) until `state/settings`
//!   and `state/browser` land, so the picker reads the layout of the draft, not of a window.
//! - The New Tab page's own `Personalize` panel (`components/ntp/Personalize.tsx`) imports this card; it is not
//!   ported here.

use ria_state::settings::{Settings, SettingsSidebarSide, SettingsTabLayout};
use rune::{El, Tx, col, el, row};

use super::questions::with_draft;
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::colors;
use crate::settings::form::tokens::MiniWindowSize;
use crate::settings::form::{MiniLayout, MiniWindow, MiniWindowLook};
use crate::ui::controls::{SegmentOption, Segmented};
use crate::ui::primitives::Text;
use crate::ui::theme::{RadiusName, TypeSize, radius, space, use_theme};

/// `OFF_OPACITY` (Personalize.tsx:25).
const OFF_OPACITY: f32 = 0.4;
/// `LAYOUT_PREVIEW_HEIGHT` (Personalize.tsx:54).
const LAYOUT_PREVIEW_HEIGHT: f32 = 64.0;
/// `StyleSheet.hairlineWidth * 2`.
const HAIRLINE_X2: f32 = 1.0;

fn change(patch: impl Fn(&mut Settings)) {
    with_draft(|d| d.change(&patch));
}

/// `TabLayoutPicker` (Personalize.tsx:27-52).
pub fn tab_layout_picker<S: 'static>() -> El {
    let (layout, side) = with_draft(|d| {
        let s = d.settings();
        (s.tab_layout, s.sidebar_side)
    });
    let side_on = layout == SettingsTabLayout::Sidebar;
    let theme = use_theme();
    let side_control = Segmented::new(
        "onboarding-sidebar-side",
        vec![
            SegmentOption::new("left", "Left"),
            SegmentOption::new("right", "Right"),
        ],
        if side == SettingsSidebarSide::Right {
            "right"
        } else {
            "left"
        },
    )
    .build::<S>(&theme, |_, value| {
        change(move |s| {
            s.sidebar_side = if value == "right" {
                SettingsSidebarSide::Right
            } else {
                SettingsSidebarSide::Left
            }
        })
    });
    let mut side_row = row()
        .center_y()
        .px(space::XS)
        .disabled(!side_on)
        .opacity(if side_on { 1.0 } else { OFF_OPACITY })
        .child(
            Text::new("Sidebar on the")
                .size(TypeSize::Small)
                .color(theme.text_secondary)
                .build(),
        )
        .child(el().grow(1.0))
        .child(side_control);
    if !side_on {
        side_row = side_row.inert();
    }
    let cards = row()
        .gap(space::ML)
        .role("radiogroup")
        .label("Tab layout")
        .child(layout_button::<S>(
            SettingsTabLayout::Sidebar,
            side,
            "Sidebar",
            "Tabs down the side",
            layout,
        ))
        .child(layout_button::<S>(
            SettingsTabLayout::Top,
            SettingsSidebarSide::Left,
            "Classic",
            "Tabs along the top",
            layout,
        ));
    col().gap(space::ML).child(cards).child(side_row)
}

/// `LayoutButton` (Personalize.tsx:56-70): a radio card with a mini window of `kind`.
fn layout_button<S: 'static>(
    kind: SettingsTabLayout,
    side: SettingsSidebarSide,
    title: &str,
    subtitle: &str,
    layout: SettingsTabLayout,
) -> El {
    let c = colors();
    let look = MiniWindowLook {
        window: c.preview,
        bar: c.progress_track,
        page: c.card,
        field: None,
        accent: None,
        edge: Some(c.preview_border),
    };
    let mut mini = MiniWindow::new(
        if kind == SettingsTabLayout::Sidebar {
            MiniLayout::Side
        } else {
            MiniLayout::Top
        },
        look,
    )
    .bars(&[1.0, 0.8, 0.9])
    .size(MiniWindowSize::M);
    if side == SettingsSidebarSide::Right {
        mini = mini.right();
    }
    let r = radius(RadiusName::Tile);
    let preview = el()
        .h(LAYOUT_PREVIEW_HEIGHT)
        .radius(r)
        .clip_rounded(r)
        .border(HAIRLINE_X2, c.preview_border)
        .child(mini.build());
    let mut card =
        OptionCard::<S>::new(format!("onboarding-layout-{title}"), title, Control::Radio);
    card.subtitle = Some(subtitle.to_owned());
    card.selected = layout == kind;
    card.preview = Some(preview);
    // `pick` (Personalize.tsx:30-32): only a change of layout toggles it.
    let card = card.build(move |_: &mut S, _: &mut Tx| {
        if layout != kind {
            change(move |s| s.tab_layout = kind);
        }
    });
    el().grow(1.0).child(card)
}
