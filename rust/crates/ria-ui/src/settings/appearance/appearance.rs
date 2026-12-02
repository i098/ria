// Ported from ardia apps/browser/src/components/settings/panes/Appearance.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `AppearancePane`: Look, Window buttons, Size and text, Switching tabs, Toolbar and Page frame.
//!
//! Changes from Ardia:
//! - A section is a list of parts, empty when it is hidden; a hidden row builds to `None` (as in `form.rs`).
//! - A pop-up's options are `(value, title)` pairs and the title is the menu value, so [`choice_pop_up`] serves
//!   every enum setting.
//! - `appearance.compactToolbar` uses `SettingToggle`, which is Ardia's `Row` with a `Toggle` plus a label.
//! - The app icon preview is a coloured square until the native icons land (`placeholder.rs`).
//! - `keyText("⌘L")` is the macOS text.

use ria_state::kernel::Number;
use ria_state::settings::{
    Settings, SettingsAddressBar, SettingsAddressBarButtons, SettingsAppearance,
    SettingsCommandBarPlacement, SettingsInterfaceStyle, SettingsSelectedTabGlow,
    SettingsSelectedTopApp, SettingsSidebarTextContrast, SettingsSidebarTextSize,
};
use ria_state::shared::window_layout::PAGE_FRAME;
use rune::{Align, El, col, el, row};

use super::bookmarks_bar::bookmarks_bar_row;
use super::frame_slider::{frame_slider, tab_corners_slider};
use super::interface_size::interface_size_control;
use super::placeholder::{
    AppearanceSettingsSource, choose_app_icon, has_menu_bar, placeholder_app_icons,
    placeholder_appearance_settings, update_settings, use_sidebar_high_contrast,
};
use super::switching_tabs::switching_tabs_section;
use super::window_buttons::window_buttons_picker;
use crate::host::Host;
use crate::settings::form::tokens::{mode_preview, style_preview};
use crate::settings::form::{
    Anchor, AnchorShape, MiniLayout, MiniWindow, MiniWindowLook, PictureChoice, PictureSize, Row,
    SectionHeader, address_bar_preview, command_bar_preview, form_field, group, setting_toggle,
    use_hidden_setting,
};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{Knob, PickOption, PopUp, Switch};
use crate::ui::floating::{GlassFill, GlassState};
use crate::ui::primitives::Text;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, TypeSize, radius, use_theme};

/// `ADDRESS_BAR_IN_MENU` (Appearance.tsx:28).
const ADDRESS_BAR_IN_MENU: &str = "Also in View › Show Address Bar in Sidebar.";

/// `MODES` (Appearance.tsx:30-34).
const MODES: [(SettingsAppearance, &str, &str); 3] = [
    (
        SettingsAppearance::Auto,
        "Automatic",
        "Follow the system appearance setting",
    ),
    (
        SettingsAppearance::Light,
        "Light",
        "Use the light application appearance",
    ),
    (
        SettingsAppearance::Dark,
        "Dark",
        "Use the dark application appearance",
    ),
];

/// `STYLES` (Appearance.tsx:36-39).
const STYLES: [(SettingsInterfaceStyle, &str); 2] = [
    (SettingsInterfaceStyle::Glass, "Glass"),
    (SettingsInterfaceStyle::Classic, "Classic"),
];

/// `GLOWS` (Appearance.tsx:41-45).
const GLOWS: &[(SettingsSelectedTabGlow, &str)] = &[
    (SettingsSelectedTabGlow::Full, "Full"),
    (SettingsSelectedTabGlow::Soft, "Soft"),
    (SettingsSelectedTabGlow::Off, "Off"),
];

/// `SELECTED_TOP_APP` (Appearance.tsx:47-51).
const SELECTED_TOP_APP: &[(SettingsSelectedTopApp, &str)] = &[
    (SettingsSelectedTopApp::Ring, "Ring"),
    (SettingsSelectedTopApp::Fill, "Fill only"),
    (SettingsSelectedTopApp::Outline, "Outline only"),
];

/// `SIDEBAR_TEXT_SIZES` (Appearance.tsx:53-57).
const SIDEBAR_TEXT_SIZES: &[(SettingsSidebarTextSize, &str)] = &[
    (SettingsSidebarTextSize::Default, "Default"),
    (SettingsSidebarTextSize::Large, "Large"),
    (SettingsSidebarTextSize::Larger, "Larger"),
];

/// `ADDRESS_BAR` (Appearance.tsx:59-62).
const ADDRESS_BAR: [(SettingsAddressBar, &str, &str); 2] = [
    (
        SettingsAddressBar::Toolbar,
        "In the toolbar",
        "Above the page, with its buttons.",
    ),
    (
        SettingsAddressBar::Sidebar,
        "In the sidebar",
        "Above your tabs; the page gets more room.",
    ),
];

/// `COMMAND_BAR_PLACES` (Appearance.tsx:64-69): `centred` stands for both centred placements.
const COMMAND_BAR_PLACES: [(SettingsCommandBarPlacement, &str, &str); 2] = [
    (
        SettingsCommandBarPlacement::Field,
        "At the address",
        "Opens where the address is, like Chrome.",
    ),
    (
        SettingsCommandBarPlacement::Centred,
        "In the center",
        "Floats over the page, like Arc.",
    ),
];

/// `ADDRESS_BAR_BUTTONS` (Appearance.tsx:71-74).
const ADDRESS_BAR_BUTTONS: &[(SettingsAddressBarButtons, &str)] = &[
    (SettingsAddressBarButtons::Hover, "Show on hover"),
    (SettingsAddressBarButtons::Always, "Always show"),
];

/// `FullScreenFrame` (Appearance.tsx:76).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullScreenFrame {
    Keep,
    Remove,
    TabsHidden,
}

/// `FULL_SCREEN_FRAME` (Appearance.tsx:78-82).
const FULL_SCREEN_FRAME: &[(FullScreenFrame, &str)] = &[
    (FullScreenFrame::Keep, "Keep frame"),
    (FullScreenFrame::Remove, "Remove"),
    (FullScreenFrame::TabsHidden, "Remove when tabs are hidden"),
];

/// `STYLE_TILE` height (Appearance.tsx:307).
const STYLE_TILE_HEIGHT: f32 = 30.0;
/// `APP_ICON_SIZE` (state/settings/paneData.ts:42).
const APP_ICON_SIZE: f32 = 56.0;

thread_local! {
    static CONTRAST_KNOB: Knob = Knob::new();
    static ON_CLICK_KNOB: Knob = Knob::new();
}

/// `FULL_SCREEN_PATCH` (Appearance.tsx:84-88).
pub fn apply_full_screen_frame(settings: &mut Settings, frame: FullScreenFrame) {
    let (in_full_screen, when_tabs_hidden) = match frame {
        FullScreenFrame::Keep => (false, false),
        FullScreenFrame::Remove => (true, true),
        FullScreenFrame::TabsHidden => (false, true),
    };
    settings.page_frame_zero_in_full_screen = in_full_screen;
    settings.page_frame_zero_when_tabs_hidden = when_tabs_hidden;
}

/// `fullScreenFrameOf` (Appearance.tsx:253).
pub fn full_screen_frame_of(settings: &Settings) -> FullScreenFrame {
    if settings.page_frame_zero_in_full_screen {
        FullScreenFrame::Remove
    } else if settings.page_frame_zero_when_tabs_hidden {
        FullScreenFrame::TabsHidden
    } else {
        FullScreenFrame::Keep
    }
}

/// The glass tint slider's patch (Appearance.tsx:158-161): 0 turns the tint off, else the amount to 0.01.
pub fn apply_glass_tint(settings: &mut Settings, position: f64) {
    let next = (position * 100.0).round() / 100.0;
    if next == 0.0 {
        settings.glass_tint_with_theme = false;
    } else {
        settings.glass_tint_with_theme = true;
        settings.glass_tint_amount = Number(next);
    }
}

/// The page frame slider's patch (Appearance.tsx:270-273): 0 is borderless, else whole points.
pub fn apply_page_frame(settings: &mut Settings, position: f64) {
    let next = (position * PAGE_FRAME.max).round();
    if next == 0.0 {
        settings.borderless_mode = true;
    } else {
        settings.borderless_mode = false;
        settings.page_frame = Number(next);
    }
}

/// A pop-up over the `(value, title)` pairs of an enum setting, with `current` chosen (kit A-012).
pub fn choice_pop_up<S: 'static, T: Copy + PartialEq + 'static>(
    id: &'static str,
    current: T,
    choices: &'static [(T, &'static str)],
    min_width: f32,
    on_change: impl Fn(T) + 'static,
) -> El {
    let value = choices
        .iter()
        .find(|(choice, _)| *choice == current)
        .map_or("", |&(_, title)| title);
    let options = choices
        .iter()
        .map(|&(_, title)| PickOption::new(title, title))
        .collect();
    PopUp::new(id, value, options).min_width(min_width).build(
        &use_theme(),
        move |_: &mut S, picked| {
            if let Some(&(choice, _)) = choices.iter().find(|(_, title)| *title == picked) {
                on_change(choice);
            }
        },
    )
}

/// `AppearancePane` (Appearance.tsx:90-101).
pub fn appearance_pane<S: Host>() -> El {
    col()
        .children(look_section::<S>())
        .children(window_buttons_picker::<S>())
        .children(size_and_text_section::<S>())
        .children(switching_tabs_section::<S>())
        .children(toolbar_section::<S>())
        .children(page_frame_section::<S>())
}

/// A section header over its body.
fn section<S: 'static>(title: &str, body: Option<El>) -> Vec<El> {
    SectionHeader::new()
        .title(title)
        .build::<S>()
        .into_iter()
        .chain(body)
        .collect()
}

/// A card choice under the title of its setting, anchored for search (`Anchor shape="card"` over `FormField`).
fn card_field<S: 'static>(id: SettingId, field: El) -> Option<El> {
    Anchor::new(Some(id))
        .shape(AnchorShape::Card)
        .build::<S>(form_field(setting(id).title.clone(), false, field))
}

/// `MENU_NOTE` text (Appearance.tsx:211-213, :227-229, :251).
fn menu_note(note: &str) -> El {
    col().mt(space::M).items_center().child(
        Text::new(note)
            .size(TypeSize::Caption)
            .tone(|r| r.text_tertiary)
            .build()
            .align(Align::Center),
    )
}

/// `LookSection` (Appearance.tsx:103-145).
fn look_section<S: 'static>() -> Vec<El> {
    let s = placeholder_appearance_settings().settings();
    let mut modes = row().gap(space::XL);
    for (mode, title, description) in MODES {
        modes = modes.child(mode_choice::<S>(
            mode,
            title,
            description,
            s.appearance == mode,
        ));
    }
    let mut styles = row().gap(space::XL);
    for (style, title) in STYLES {
        styles = styles.child(style_choice::<S>(style, title, s.interface_style == style));
    }
    let rows = group(
        None,
        [
            glass_tint_row::<S>(&s),
            setting_toggle::<S>(SettingId::AppearanceElementOutlines, None),
            setting_toggle::<S>(SettingId::AppearanceExtendWebsiteColor, None),
            Row::<S>::new()
                .anchor(SettingId::AppearanceSelectedTabGlow)
                .child(choice_pop_up::<S, _>(
                    "appearance-glow",
                    s.selected_tab_glow,
                    GLOWS,
                    120.0,
                    |v| update_settings(|s| s.selected_tab_glow = v),
                ))
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AppearanceSelectedTopApp)
                .child(choice_pop_up::<S, _>(
                    "appearance-top-app",
                    s.selected_top_app,
                    SELECTED_TOP_APP,
                    120.0,
                    |v| update_settings(|s| s.selected_top_app = v),
                ))
                .build(),
        ],
    );
    let body = col()
        .gap(space::XL)
        .children(card_field::<S>(SettingId::AppearanceTheme, modes))
        .children(card_field::<S>(SettingId::AppearanceInterfaceStyle, styles))
        .children(rows)
        .children(app_icon_picker::<S>());
    section::<S>("Look", Some(body))
}

/// `GlassTintRow` (Appearance.tsx:147-165).
fn glass_tint_row<S: 'static>(s: &Settings) -> Option<El> {
    let shown = if s.glass_tint_with_theme {
        s.glass_tint_amount.0
    } else {
        0.0
    };
    let percent = (shown * 100.0).round();
    let label = if percent == 0.0 {
        "Off".to_owned()
    } else {
        format!("{percent} %")
    };
    Row::<S>::new()
        .anchor(SettingId::AppearanceGlassTint)
        .child(frame_slider::<S>(
            shown,
            format!("{percent} %"),
            label,
            None,
            |_, v| update_settings(|s| apply_glass_tint(s, v)),
        ))
        .build()
}

/// `SizeAndTextSection` (Appearance.tsx:167-186).
fn size_and_text_section<S: 'static>() -> Vec<El> {
    let s = placeholder_appearance_settings().settings();
    let contrast = Switch::new(use_sidebar_high_contrast(&s))
        .label("Higher contrast sidebar text")
        .build(
            &use_theme(),
            &CONTRAST_KNOB.with(Knob::clone),
            |_: &mut S, on| {
                update_settings(|s| {
                    s.sidebar_text_contrast = if on {
                        SettingsSidebarTextContrast::High
                    } else {
                        SettingsSidebarTextContrast::Standard
                    }
                })
            },
        );
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(SettingId::AppearanceInterfaceScale)
                .child(interface_size_control::<S>())
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AppearanceSidebarTextSize)
                .child(choice_pop_up::<S, _>(
                    "appearance-sidebar-text-size",
                    s.sidebar_text_size,
                    SIDEBAR_TEXT_SIZES,
                    120.0,
                    |v| update_settings(|s| s.sidebar_text_size = v),
                ))
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AppearanceSidebarTextContrast)
                .child(contrast)
                .build(),
        ],
    );
    section::<S>("Size and text", rows)
}

/// `ToolbarSection` (Appearance.tsx:188-249).
fn toolbar_section<S: 'static>() -> Vec<El> {
    let s = placeholder_appearance_settings().settings();
    let place = if s.command_bar_placement == SettingsCommandBarPlacement::Field {
        SettingsCommandBarPlacement::Field
    } else {
        SettingsCommandBarPlacement::Centred
    };
    // A hidden address bar setting keeps the toolbar card chosen (Appearance.tsx:195-196).
    let address_bar_fixed = use_hidden_setting()(Some(setting(SettingId::AppearanceAddressBar)));
    let field_in = if s.address_bar == SettingsAddressBar::Sidebar && !address_bar_fixed {
        SettingsAddressBar::Sidebar
    } else {
        SettingsAddressBar::Toolbar
    };

    let mut address_cards = row().gap(space::XL).role("radiogroup");
    for (value, title, caption) in ADDRESS_BAR {
        address_cards = address_cards.child(
            PictureChoice::new(title, field_in == value, PictureSize::L)
                .caption(caption)
                .build::<S>(
                    format!("appearance-address-bar-{title}"),
                    address_bar_preview(value),
                    move |_| update_settings(|s| s.address_bar = value),
                ),
        );
    }
    let address_field = col()
        .child(address_cards)
        .children(has_menu_bar().then(|| menu_note(ADDRESS_BAR_IN_MENU)));

    let mut command_cards = row().gap(space::XL).role("radiogroup");
    for (value, title, caption) in COMMAND_BAR_PLACES {
        command_cards = command_cards.child(
            PictureChoice::new(title, place == value, PictureSize::L)
                .caption(caption)
                .build::<S>(
                    format!("appearance-command-bar-{title}"),
                    command_bar_preview(value, field_in),
                    // Pressing the chosen card keeps `centredOnClick` (Appearance.tsx:221).
                    move |_| {
                        if place != value {
                            update_settings(|s| s.command_bar_placement = value);
                        }
                    },
                ),
        );
    }
    let command_field = col()
        .child(command_cards)
        .children(s.minimalism_mode.then(|| {
            menu_note("Minimalism mode hides the address, so ⌘L opens in the center while it’s on.")
        }));

    let on_click =
        Switch::new(s.command_bar_placement == SettingsCommandBarPlacement::CentredOnClick)
            .label(
                setting(SettingId::AppearanceCommandBarOnClick)
                    .title
                    .clone(),
            )
            .build(
                &use_theme(),
                &ON_CLICK_KNOB.with(Knob::clone),
                |_: &mut S, on| {
                    update_settings(|s| {
                        s.command_bar_placement = if on {
                            SettingsCommandBarPlacement::CentredOnClick
                        } else {
                            SettingsCommandBarPlacement::Centred
                        }
                    })
                },
            );
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(SettingId::AppearanceCommandBarOnClick)
                .child(on_click)
                .build(),
            setting_toggle::<S>(SettingId::AppearanceCompactToolbar, None),
            Row::<S>::new()
                .anchor(SettingId::AppearanceAddressBarButtons)
                .child(choice_pop_up::<S, _>(
                    "appearance-address-bar-buttons",
                    s.address_bar_buttons,
                    ADDRESS_BAR_BUTTONS,
                    160.0,
                    |v| update_settings(|s| s.address_bar_buttons = v),
                ))
                .build(),
            setting_toggle::<S>(SettingId::AppearanceMinimalismMode, None),
            bookmarks_bar_row::<S>(),
        ],
    );
    let body = col()
        .gap(space::XL)
        .children(card_field::<S>(
            SettingId::AppearanceAddressBar,
            address_field,
        ))
        .children(card_field::<S>(
            SettingId::AppearanceCommandBarPlacement,
            command_field,
        ))
        .children(rows);
    section::<S>("Toolbar", Some(body))
}

/// `PageFrameSection` (Appearance.tsx:255-285).
fn page_frame_section<S: 'static>() -> Vec<El> {
    let s = placeholder_appearance_settings().settings();
    let shown = if s.borderless_mode {
        0.0
    } else {
        s.page_frame.0
    };
    let label = if shown == 0.0 {
        "None".to_owned()
    } else {
        format!("{shown} pt")
    };
    let rows = group(
        None,
        [
            Row::<S>::new()
                .anchor(SettingId::AppearancePageFrame)
                .child(frame_slider::<S>(
                    shown / PAGE_FRAME.max,
                    format!("{shown} pt"),
                    label,
                    None,
                    |_, v| update_settings(|s| apply_page_frame(s, v)),
                ))
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AppearanceFullScreenFrame)
                .child(choice_pop_up::<S, _>(
                    "appearance-full-screen-frame",
                    full_screen_frame_of(&s),
                    FULL_SCREEN_FRAME,
                    220.0,
                    |v| update_settings(|s| apply_full_screen_frame(s, v)),
                ))
                .build(),
            Row::<S>::new()
                .anchor(SettingId::AppearanceTabCornerRadius)
                .child(tab_corners_slider::<S>())
                .build(),
        ],
    );
    section::<S>("Page frame", rows)
}

/// `StyleChoice` (Appearance.tsx:287-304): three tiles; glass tiles with the first lit, classic tiles flat.
fn style_choice<S: 'static>(style: SettingsInterfaceStyle, title: &str, selected: bool) -> El {
    let theme = use_theme();
    let look = style_preview(theme.roles.dark);
    let glass = style == SettingsInterfaceStyle::Glass;
    let corner = radius(RadiusName::Tile);
    let mut tiles = row().grow(1.0).gap(space::M).padding(space::XS);
    for i in 0..3 {
        let tile = el()
            .grow(1.0)
            .self_start()
            .h(STYLE_TILE_HEIGHT)
            .radius(corner);
        tiles = tiles.child(if glass {
            let state = if i == 0 {
                GlassState::Active
            } else {
                GlassState::Rest
            };
            tile.child(GlassFill::new(corner).state(state).build(&theme))
        } else {
            tile.fill(look.tile).border(1.0, look.tile_stroke)
        });
    }
    let window = MiniWindow::new(
        MiniLayout::None,
        MiniWindowLook {
            window: look.backdrop,
            bar: look.tile,
            page: look.tile,
            field: None,
            accent: None,
            edge: None,
        },
    )
    .children(tiles)
    .build();
    let value = style;
    PictureChoice::new(title, selected, PictureSize::M).build::<S>(
        format!("appearance-style-{title}"),
        window,
        move |_| update_settings(|s| s.interface_style = value),
    )
}

/// `AppIconPicker` (Appearance.tsx:309-325): nothing with fewer than two icons.
fn app_icon_picker<S: 'static>() -> Option<El> {
    let choices = placeholder_app_icons();
    if choices.icons.len() < 2 {
        return None;
    }
    let mut grid = row().flex_wrap().gaps(space::ML, space::S);
    for icon in choices.icons {
        let preview = el().children(icon.preview.map(|color| {
            el().size(APP_ICON_SIZE, APP_ICON_SIZE)
                .radius(radius(RadiusName::Panel))
                .fill(color)
        }));
        let id = icon.id;
        grid = grid.child(
            PictureChoice::new(icon.name, choices.current == Some(id), PictureSize::Icon)
                .tooltip(icon.name)
                .build::<S>(format!("appearance-icon-{id}"), preview, move |_| {
                    choose_app_icon(id)
                }),
        );
    }
    card_field::<S>(SettingId::AppearanceAppIcon, grid)
}

/// `ModeChoice` (Appearance.tsx:338-355): Automatic shows a light and a dark window side by side.
fn mode_choice<S: 'static>(
    mode: SettingsAppearance,
    title: &str,
    description: &str,
    selected: bool,
) -> El {
    let window = |dark: bool| {
        let look = mode_preview(dark);
        MiniWindow::new(
            MiniLayout::Side,
            MiniWindowLook {
                window: look.window,
                bar: look.line,
                page: look.page,
                field: None,
                accent: None,
                edge: None,
            },
        )
        .build()
    };
    let picture = match mode {
        SettingsAppearance::Auto => row()
            .items_stretch()
            .child(window(false))
            .child(window(true)),
        SettingsAppearance::Light => window(false),
        SettingsAppearance::Dark => window(true),
    };
    PictureChoice::new(title, selected, PictureSize::M)
        .tooltip(description)
        .build::<S>(format!("appearance-mode-{title}"), picture, move |_| {
            update_settings(|s| s.appearance = mode)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_screen_frame_maps_to_two_flags_and_back() {
        let mut s = Settings::default();
        for (frame, _) in FULL_SCREEN_FRAME {
            apply_full_screen_frame(&mut s, *frame);
            assert_eq!(full_screen_frame_of(&s), *frame);
        }
        apply_full_screen_frame(&mut s, FullScreenFrame::TabsHidden);
        assert!(!s.page_frame_zero_in_full_screen && s.page_frame_zero_when_tabs_hidden);
    }

    #[test]
    fn the_glass_tint_slider_rounds_to_a_hundredth_and_zero_turns_it_off() {
        let mut s = Settings::default();
        apply_glass_tint(&mut s, 0.456);
        assert!(s.glass_tint_with_theme);
        assert_eq!(s.glass_tint_amount.0, 0.46);
        apply_glass_tint(&mut s, 0.004);
        assert!(!s.glass_tint_with_theme);
        assert_eq!(s.glass_tint_amount.0, 0.46);
    }

    #[test]
    fn the_page_frame_slider_takes_whole_points_and_zero_is_borderless() {
        let mut s = Settings::default();
        apply_page_frame(&mut s, 0.5);
        assert!(!s.borderless_mode);
        assert_eq!(s.page_frame.0, (0.5 * PAGE_FRAME.max).round());
        apply_page_frame(&mut s, 0.02);
        assert!(s.borderless_mode);
    }
}
