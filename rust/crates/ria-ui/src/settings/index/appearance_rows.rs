// Ported from ardia apps/browser/src/components/settings/rows/appearanceRows.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use super::SettingId;
use super::placeholder::Platform;
use super::types::{SettingSection, SettingsEnv, row};
use ria_state::settings::{
    Settings, SettingsAddressBar, SettingsCommandBarPlacement, SettingsInterfaceStyle,
};

fn in_sidebar(_: &Settings, env: &SettingsEnv) -> bool {
    !env.top
}

pub(super) fn appearance_rows(p: &Platform) -> Vec<SettingSection> {
    let f = p.features;
    let t = p.terms;
    let scale_adjustable = p.interface_scale_adjustable;
    let window_buttons_choosable = p.window_buttons_choosable;
    vec![
        SettingSection::new(
            "Look",
            vec![
                row(SettingId::AppearanceTheme, "Theme")
                .description("Incognito windows are always dark.")
                .keywords(
                    &[
                        "appearance",
                        "dark mode",
                        "light mode",
                        "dark",
                        "light",
                        "automatic",
                        "night",
                        "system",
                    ],
                ),
                row(SettingId::AppearanceInterfaceStyle, "Interface style")
                .description("Glass uses Liquid Glass. Classic is flat, like Dia.")
                .keywords(
                    &[
                        "liquid glass",
                        "glass",
                        "classic",
                        "flat",
                        "translucent",
                        "transparency",
                        "glow",
                        "frosted",
                    ],
                )
                .shown(|_, env| env.glass),
                row(SettingId::AppearanceGlassTint, "Glass tint")
                .description("How much the profile color tints the glass.")
                .keywords(
                    &[
                        "liquid glass",
                        "tint",
                        "strength",
                        "intensity",
                        "colour",
                        "color",
                        "glossy",
                        "tint amount",
                        "profile colour",
                        "theme",
                        "tint glass with the profile colour",
                    ],
                )
                .shown(|s, env| env.glass && s.interface_style == SettingsInterfaceStyle::Glass)
                .needs("Choose the Glass style to use this"),
                row(SettingId::AppearanceElementOutlines, "Outlines around tiles and fields")
                .explained()
                .description("Off is flatter, like Arc.")
                .keywords(
                    &[
                        "outline",
                        "outlines",
                        "border",
                        "borders",
                        "edge",
                        "stroke",
                        "ring",
                        "flat",
                        "arc",
                        "pinned tiles",
                        "top apps",
                        "address field",
                        "clean",
                    ],
                ),
                row(SettingId::AppearanceExtendWebsiteColor, "Extend website color into tab bar")
                .keywords(&["theme color", "tint", "colour"]),
                row(SettingId::AppearanceSelectedTabGlow, "Glow around the selected tab")
                .description("Full is Dia's.")
                .keywords(&["glow", "shadow", "halo", "highlight", "selected tab", "active tab"]),
                row(SettingId::AppearanceSelectedTopApp, "Selected Top App")
                .description("How the selected pinned tile looks.")
                .keywords(
                    &[
                        "ring",
                        "outline",
                        "outlined",
                        "border",
                        "fill",
                        "filled",
                        "top apps",
                        "pinned tile",
                        "pinned tab",
                        "selected tile",
                        "active tile",
                        "white ring",
                        "classic",
                    ],
                )
                .shown(|s, _| s.element_outlines),
                row(SettingId::AppearanceAppIcon, "App Icon")
                .description("Shown in the Dock and the app switcher.")
                .keywords(&["dock icon", "logo"])
                .shown(move |_, _| f.app_icon),
            ],
        ),
        SettingSection::new(
            "Window buttons",
            vec![
                row(SettingId::AppearanceWindowButtons, "Window buttons")
                .description(
                    "Native follows your desktop's button layout, and on tiling desktops such as Hyprland or sway draws no window buttons. Traffic lights put close, minimize and maximize at the top left, as on a Mac. Full screen hides both. Hidden draws none on any desktop and keeps no room for them; the menu button stays in the header.",
                )
                .keywords(
                    &[
                        "window controls",
                        "title bar",
                        "titlebar",
                        "close button",
                        "minimize",
                        "maximize",
                        "traffic lights",
                        "gnome",
                        "kde",
                        "native",
                        "decorations",
                        "linux",
                        "hidden",
                        "none",
                        "tiling",
                        "i3",
                        "sway",
                        "hyprland",
                    ],
                )
                .shown(move |_, _| window_buttons_choosable),
            ],
        ),
        SettingSection::new(
            "Size and text",
            vec![
                row(SettingId::AppearanceInterfaceScale, "Interface size")
                .explained()
                .description("Resizes Ardia, not web pages.")
                .keywords(
                    &[
                        "scale",
                        "scaling",
                        "ui scale",
                        "ui size",
                        "interface scale",
                        "zoom",
                        "zoom interface",
                        "fractional scaling",
                        "1440p",
                        "4k",
                        "high resolution",
                        "retina",
                        "bigger",
                        "smaller",
                        "larger",
                        "display",
                        "monitor",
                        "density",
                        "accessibility",
                        "low vision",
                    ],
                )
                .shown(move |_, _| f.interface_size && scale_adjustable),
                row(SettingId::AppearanceSidebarTextSize, "Sidebar text size")
                .description("Titles and icons in the sidebar.")
                .keywords(
                    &[
                        "bigger text",
                        "larger text",
                        "large text",
                        "text size",
                        "small text",
                        "readability",
                        "readable",
                        "low vision",
                        "accessibility",
                        "a11y",
                        "tab titles",
                        "arc",
                    ],
                )
                .shown(in_sidebar)
                .needs("Use vertical tabs to change this"),
                row(SettingId::AppearanceSidebarTextContrast, "Higher contrast text")
                .description("Stronger text and icons in the sidebar.")
                .keywords(
                    &[
                        "contrast",
                        "high contrast",
                        "increase contrast",
                        "grey text",
                        "gray text",
                        "light text",
                        "faint",
                        "readability",
                        "readable",
                        "low vision",
                        "accessibility",
                        "a11y",
                        "wcag",
                        "bold",
                    ],
                )
                .shown(in_sidebar)
                .needs("Use vertical tabs to change this"),
            ],
        ),
        SettingSection::new(
            "Switching tabs",
            vec![
                row(SettingId::AppearanceCtrlTab, format!("What {} does", t.switch_tabs_key))
                .description("Step through your tabs in order, or open the recent tabs switcher.")
                .keywords(
                    &[
                        "ctrl tab",
                        "control tab",
                        "alt tab",
                        "tab switcher",
                        "switch tabs",
                        "switching tabs",
                        "recent tabs",
                        "recently used",
                        "last tab",
                        "previous tab",
                        "next tab",
                        "cycle tabs",
                        "mru",
                        "tabbing",
                        "arc",
                        "dia",
                        "chrome",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Toolbar",
            vec![
                row(SettingId::AppearanceAddressBar, "Address bar")
                .description("In the toolbar or in the sidebar.")
                .keywords(
                    &[
                        "url bar",
                        "location bar",
                        "toolbar",
                        "address bar",
                        "address field",
                        "omnibox",
                        "url field",
                        "address bar in sidebar",
                        "arc",
                        "dia",
                    ],
                )
                .shown(in_sidebar)
                .needs("Use vertical tabs to change this"),
                row(SettingId::AppearanceCompactToolbar, "Compact toolbar")
                .explained()
                .description("A shorter toolbar, so pages get more room.")
                .keywords(
                    &[
                        "toolbar height",
                        "smaller toolbar",
                        "thin toolbar",
                        "slim",
                        "dense",
                        "helium",
                        "video",
                        "16:9",
                        "black bars",
                        "url bar",
                    ],
                )
                .shown(|s, env| env.top || s.address_bar == SettingsAddressBar::Toolbar)
                .needs("Put the address bar in the toolbar to use this"),
                row(SettingId::AppearanceCommandBarPlacement, "⌘L opens the command bar")
                .explained()
                .description("Shows the address over the middle of the page, like Arc.")
                .keywords(
                    &[
                        "cmd l",
                        "command l",
                        "ctrl l",
                        "command bar",
                        "command palette",
                        "centred",
                        "centered",
                        "middle",
                        "floating",
                        "arc",
                        "url bar",
                        "location bar",
                        "click",
                        "click address",
                        "click url",
                    ],
                ),
                row(
                    SettingId::AppearanceCommandBarOnClick,
                    "Clicking the address opens it in the center too",
                )
                .keywords(
                    &["click address", "click url", "centred on click", "command bar on click"],
                )
                .shown(|s, _| s.command_bar_placement != SettingsCommandBarPlacement::Field)
                .needs("Choose In the center for ⌘L to use this"),
                row(SettingId::AppearanceAddressBarButtons, "Address bar buttons")
                .explained()
                .description("Show on hover hides them until you point at the address bar.")
                .keywords(
                    &[
                        "hover",
                        "always show",
                        "always visible",
                        "site controls",
                        "split view",
                        "bookmark",
                        "copy url",
                        "buttons",
                        "icons",
                        "extensions",
                        "pinned extensions",
                        "clean",
                        "arc",
                        "url bar",
                        "location bar",
                    ],
                ),
                row(SettingId::AppearanceMinimalismMode, "Minimalism mode")
                .explained()
                .description("Just tabs and the page, no toolbar. ⌃⌘M toggles it.")
                .keywords(
                    &[
                        "minimal",
                        "minimalism",
                        "minimalist",
                        "clean",
                        "compact",
                        "zen",
                        "simple",
                        "distraction free",
                        "no toolbar",
                        "hide toolbar",
                        "search browser",
                        "quiet",
                        "focus",
                    ],
                ),
                row(SettingId::AppearanceBookmarksBar, "Bookmarks bar")
                .description("Below the toolbar. ⇧⌘B toggles it.")
                .keywords(
                    &[
                        "bookmarks bar",
                        "favorites bar",
                        "favourites bar",
                        "toolbar",
                        "hide bookmarks",
                        "show bookmarks",
                        "show bookmarks bar",
                        "bookmark button",
                        "star",
                        "bookmarks menu",
                        "copy url",
                        "arc",
                        "no bookmarks",
                    ],
                ),
            ],
        ),
        SettingSection::new(
            "Page frame",
            vec![
                row(SettingId::AppearancePageFrame, "Frame around the page")
                .description("0 is borderless.")
                .keywords(
                    &[
                        "border",
                        "borderless",
                        "edge to edge",
                        "margin",
                        "inset",
                        "padding",
                        "rounded corners",
                        "corner radius",
                        "frame",
                        "gap",
                        "full bleed",
                        "arc",
                        "compact",
                        "no borders",
                        "frameless",
                        "borderless mode",
                    ],
                ),
                row(SettingId::AppearanceFullScreenFrame, "In full screen")
                .description("Keep the frame, or remove it.")
                .keywords(
                    &[
                        "fullscreen",
                        "full screen",
                        "borderless",
                        "edge to edge",
                        "zero",
                        "none",
                        "frame",
                        "inset",
                        "margin",
                        "zero in full screen",
                        "auto hide",
                        "autohide",
                        "sidebar",
                        "tabs hidden",
                        "zero in full screen when tabs are hidden",
                    ],
                )
                .shown(|s, _| !s.borderless_mode)
                .needs("Set Frame around the page above 0"),
                row(SettingId::AppearanceTabCornerRadius, "Tab corners")
                .description("How round tab corners are. 10 pt is Dia's.")
                .keywords(
                    &[
                        "corner",
                        "corners",
                        "radius",
                        "rounded",
                        "round",
                        "square",
                        "tab shape",
                        "tab corners",
                        "rounded tabs",
                        "pill",
                    ],
                ),
            ],
        ),
    ]
}
