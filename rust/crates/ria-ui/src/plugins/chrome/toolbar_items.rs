// Ported from ardia apps/browser/src/components/plugins/PluginToolbarItems.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginToolbarItems` (PluginToolbarItems.tsx:24-94): the toolbar items plugins contribute, with their tone,
//! label pill, badge and popover, and the `TOOLBAR_ITEM` tokens (`plugins/tokens.ts`).
//!
//! Changes from Ardia:
//! - The occupied width goes to the fixture's `toolbar_width` each frame (`onWidth`). Rune has no unmount hook, so
//!   a host that drops the items resets it with [`forget_width`].
//! - The anchor of a press is the rect Rune's layout gave the item ([`measured`]), not `measureInWindow`.
//! - The icon is drawn as the face of the button in the tone colour, because a contributed icon name is not
//!   `'static`.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::ToolbarUpdate;
use ria_state::shared::toolbar_badge::{ToolbarBadgeValue, toolbar_badge_text};
use rune::{Color, El, el, row};

use super::fixture::{ToolbarEntry, fixture, update};
use super::page_bar_buttons::icon_palette;
use crate::extensions::toolbar::anchors::{anchor, measured};
use crate::extensions::toolbar::button::lit;
use crate::ui::controls::IconLook;
use crate::ui::controls::button::IconButton;
use crate::ui::primitives::{Badge, BadgeSize, Text, dot, symbol};
use crate::ui::theme::{
    ColorRoles, ToolbarPalette, TypeSize, WeightName, use_theme, use_toolbar_row,
};

/// `TOOLBAR_ITEM` (`plugins/tokens.ts`).
pub mod item {
    pub const BUTTON: f32 = 28.0;
    pub const GAP: f32 = 2.0;
    pub const GLYPH: f32 = 14.0;
    pub const GLYPH_BOX: f32 = 18.0;
    pub const LABEL_PAD: f32 = 6.0;
    pub const LABEL_MAX: f32 = 96.0;
    pub const LABEL_CHAR: f32 = 6.5;
    pub const EDGE: f32 = 6.0;
    pub const DOT: f32 = 7.0;
}

/// `LABEL_PILL_RADIUS`.
pub const LABEL_PILL_RADIUS: f32 = 6.0;
/// `BADGE_PLACE`: the badge sits 1 point from the right and 3 from the bottom.
const BADGE_RIGHT: f32 = 1.0;
const BADGE_BOTTOM: f32 = 3.0;

/// `TONE_ROLE` (PluginToolbarItems.tsx:11): the colour of a tone; the neutral tones have none.
fn tone_role(tone: &str) -> Option<fn(&ColorRoles) -> Color> {
    match tone {
        "accent" => Some(|r: &ColorRoles| r.accent),
        "success" => Some(|r: &ColorRoles| r.success),
        "warning" => Some(|r: &ColorRoles| r.warning),
        "destructive" => Some(|r: &ColorRoles| r.destructive),
        _ => None,
    }
}

/// `labelOf`: the label of an update when it is a text that is not empty.
pub fn label_of(state: &ToolbarUpdate) -> Option<&str> {
    state.label.as_ref()?.as_deref().filter(|l| !l.is_empty())
}

/// `labelWidth`: the label pill grows with its text up to `LABEL_MAX`.
pub fn label_width(label: &str) -> f32 {
    let chars = label.encode_utf16().count() as f32;
    item::LABEL_MAX.min((chars * item::LABEL_CHAR).ceil() + item::LABEL_PAD * 2.0)
}

/// `itemsWidth` (PluginToolbarItems.tsx:16-23): the width the items take, with the trailing edge.
pub fn items_width(items: &[ToolbarEntry], button: f32) -> f32 {
    if items.is_empty() {
        return 0.0;
    }
    let total: f32 = items
        .iter()
        .map(|i| {
            let label = label_of(&i.state).map_or(0.0, |l| label_width(l) + item::GAP * 2.0);
            button + label + item::GAP
        })
        .sum();
    total - item::GAP + item::EDGE
}

/// `badgeOf` (PluginToolbarItems.tsx:82-86): nothing for an empty value, a dot for `true`, a badge for a text
/// or a number.
pub fn badge_of(value: Option<&Json>, fill: Color, ink: Color) -> Option<El> {
    let text = match value? {
        Json::Bool(true) => {
            return Some(dot(item::DOT, fill, None, None).pin(
                None,
                Some(item::LABEL_PAD),
                Some(item::LABEL_PAD),
                None,
            ));
        }
        Json::String(s) if !s.is_empty() => toolbar_badge_text(ToolbarBadgeValue::Text(s)),
        Json::Number(n) if *n != 0.0 => toolbar_badge_text(ToolbarBadgeValue::Number(*n)),
        _ => return None,
    };
    Some(
        Badge::new(text)
            .size(BadgeSize::S)
            .fill(fill)
            .color(ink)
            .build()
            .pin(None, None, Some(BADGE_RIGHT), Some(BADGE_BOTTOM)),
    )
}

/// The button size of the toolbar row (`extensionButton || TOOLBAR_ITEM.button`).
fn button_size() -> f32 {
    let row = use_toolbar_row().extension_button;
    if row > 0.0 { row } else { item::BUTTON }
}

/// Drop the width the items of `window` took (`onWidth(0)` on unmount).
pub fn forget_width(window: &str) {
    update(|f| f.toolbar_width.remove(window));
}

/// `PluginToolbarItems` (PluginToolbarItems.tsx:24-40): the items, pinned `top` and `right` in their toolbar.
pub fn plugin_toolbar_items<S: 'static>(
    window: &str,
    palette: &ToolbarPalette,
    top: f32,
    right: f32,
) -> El {
    let f = fixture();
    let width = if f.eligible(window) {
        items_width(&f.toolbar, button_size())
    } else {
        0.0
    };
    if f.toolbar_width.get(window) != Some(&width) {
        update(|f| f.toolbar_width.insert(window.to_owned(), width));
    }
    if width == 0.0 {
        return el();
    }
    row()
        .pin(None, Some(top), Some(right), None)
        .center_y()
        .gap(item::GAP)
        .children(
            f.toolbar
                .iter()
                .map(|i| toolbar_item_button::<S>(window, i, palette)),
        )
}

/// `ToolbarItemButton` (PluginToolbarItems.tsx:42-80).
fn toolbar_item_button<S: 'static>(
    window: &str,
    entry: &ToolbarEntry,
    palette: &ToolbarPalette,
) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let f = fixture();
    let open = f.popover.get(window) == Some(&(entry.plugin.clone(), entry.id.clone()));
    let state = &entry.state;
    let tone = state
        .tone
        .as_deref()
        .and_then(tone_role)
        .map(|role| role(roles));
    let label = label_of(state);
    let icon = [state.icon.as_deref(), entry.icon.as_deref()]
        .into_iter()
        .flatten()
        .find(|i| !i.is_empty())
        .unwrap_or("puzzlepiece");
    let tooltip = state
        .tooltip
        .clone()
        .flatten()
        .or_else(|| entry.tooltip.clone())
        .unwrap_or_else(|| entry.title.clone());
    let slot = format!("plugin-item-{}", entry.key);
    let press = {
        let (window, plugin, id, slot) = (
            window.to_owned(),
            entry.plugin.clone(),
            entry.id.clone(),
            slot.clone(),
        );
        move |_: &mut S| {
            let at = anchor(&window, "", &slot);
            update(|f| f.run_toolbar_item(&window, &plugin, &id, at));
        }
    };
    let mut button = IconButton::new("puzzlepiece")
        .look(IconLook::Extension)
        .palette(icon_palette(palette))
        .active(open)
        .tooltip(tooltip)
        .toolbar()
        .child(symbol(
            icon,
            item::GLYPH,
            WeightName::Regular,
            tone.unwrap_or(palette.icon),
        ));
    button.glyph = Some(item::GLYPH);
    button.glyph_box = Some(item::GLYPH_BOX);
    if let Some(badge) = badge_of(
        state.badge.as_ref(),
        tone.unwrap_or(roles.destructive),
        roles.on_accent,
    ) {
        button = button.badge(badge);
    }
    let key = format!("plugin-toolbar-{window}-{}", entry.key);
    let on_button = press.clone();
    let button = button.build(&theme, &lit(&key), move |s: &mut S, _| on_button(s), None);
    let pill = label.map(|label| {
        el().ml(item::GAP * 2.0)
            .w(label_width(label))
            .h(item::GLYPH_BOX)
            .px(item::LABEL_PAD)
            .center()
            .radius(LABEL_PILL_RADIUS)
            .fill(palette.pill)
            .role("button")
            .label(label.to_owned())
            .no_window_drag()
            .child(
                Text::new(label)
                    .size(TypeSize::Caption)
                    .weight(WeightName::Medium)
                    .color(tone.unwrap_or(palette.text))
                    .lines(1)
                    .build(),
            )
            .on_press(press)
    });
    measured::<S>(
        row().key(key).center_y().child(button).children(pill),
        window,
        "",
        &slot,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_follow_the_value() {
        let (fill, ink) = (Color::BLACK, Color::WHITE);
        for empty in [
            Json::Null,
            Json::Bool(false),
            Json::String(String::new()),
            Json::Number(0.0),
        ] {
            assert!(badge_of(Some(&empty), fill, ink).is_none());
        }
        assert!(badge_of(None, fill, ink).is_none());
        assert!(badge_of(Some(&Json::Bool(true)), fill, ink).is_some());
        assert!(badge_of(Some(&Json::Number(3.0)), fill, ink).is_some());
    }

    #[test]
    fn the_width_counts_labels_and_the_edge() {
        let items = super::super::fixture::plugin_chrome_fixture().toolbar;
        // Three 28 point buttons, the "Inbox" label pill with its two gaps, two gaps between, and the edge.
        let label = label_width("Inbox");
        assert_eq!(label, (5.0 * item::LABEL_CHAR).ceil() + 12.0);
        assert_eq!(
            items_width(&items, 28.0),
            3.0 * 30.0 + label + 4.0 - 2.0 + 6.0
        );
        assert_eq!(items_width(&[], 28.0), 0.0);
        assert_eq!(label_width(&"x".repeat(40)), item::LABEL_MAX);
    }
}
