// Ported from ardia apps/browser/src/components/toolbar/developerIcons.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `DEVELOPER_ICONS`: the images of the developer bar, and the row button that draws one.
//!
//! Changes from Ardia: the `assets/developer-bar/*@2x.png` images are the masks that the page bar of plugins
//! already keeps ([`icon_pixels`]), so this file names each icon and draws it in the ink of the palette, as
//! `tintedImage` does. The button takes a handler with the `Tx`, because Copy URL writes the clipboard.

use ria_state::plugins::PageBarButton;
use rune::{El, Tx, el};

use crate::extensions::toolbar::button::lit;
use crate::plugins::chrome::page_bar_buttons::{
    ROW_BUTTON, ROW_BUTTON_RADIUS, icon_palette, icon_pixels,
};
use crate::ui::controls::IconLook;
use crate::ui::controls::button::IconButton;
use crate::ui::theme::{ToolbarPalette, use_theme};

/// A key of `DEVELOPER_ICONS` (developerIcons.ts:1-9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeveloperIcon {
    Info,
    Link,
    Console,
    Inspect,
    Network,
    Extensions,
    Split,
}

/// The page bar button whose mask is the image of `icon`.
fn button_of(icon: DeveloperIcon) -> PageBarButton {
    match icon {
        DeveloperIcon::Info => PageBarButton::SiteControls,
        DeveloperIcon::Link => PageBarButton::CopyLink,
        DeveloperIcon::Console => PageBarButton::Console,
        DeveloperIcon::Inspect => PageBarButton::Inspect,
        DeveloperIcon::Network => PageBarButton::Network,
        DeveloperIcon::Extensions => PageBarButton::Extensions,
        DeveloperIcon::Split => PageBarButton::Split,
    }
}

/// `<Button variant="icon" toolbar look="row" asset={DEVELOPER_ICONS[icon]} glyph={glyph}>` in the 24 point box of
/// `DEVELOPER_ROW`.
pub fn row_button<S: 'static>(
    key: String,
    icon: DeveloperIcon,
    palette: &ToolbarPalette,
    glyph: f32,
    active: bool,
    tooltip: String,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let theme = use_theme();
    let mut button = IconButton::new("info.circle")
        .look(IconLook::Row)
        .palette(icon_palette(palette))
        .active(active)
        .tooltip(tooltip)
        .toolbar();
    button.box_ = Some(ROW_BUTTON);
    button.radius = Some(ROW_BUTTON_RADIUS);
    button.glyph = Some(glyph);
    button
        .child(
            el().pixels(&icon_pixels(button_of(icon), palette.icon))
                .size(glyph, glyph)
                .inert(),
        )
        .build(&theme, &lit(&key), |_: &mut S, _| {}, None)
        // The press needs the `Tx` (Copy URL writes the clipboard); the built button keeps one press handler.
        .on_press_tx(on_press)
        .key(key)
}
