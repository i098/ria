// Ported from ardia apps/browser/src/components/import/Rows.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of the import steps: a detected browser, a checked row, a monogram, a space icon and a profile avatar.
//!
//! Changes from Ardia:
//! - `SelectableCard` (`settings/SelectableCard.tsx`) is [`selectable_card`] here, because the settings folder is not
//!   ported yet. Rune draws its hover and press fills as element overlays, and its keyboard focus ring.
//! - An app icon file and an avatar picture are not drawn: no provider reads them yet, so a browser shows the globe and
//!   a profile shows its monogram (the same shortcut as `window::parts::handoff`).
//! - `arcSpaceEmoji` (`state/import/arcExtras.ts:85`) needs the Arc glyph table of the import store; a space with a
//!   glyph and no emoji shows the unknown glyph of that table until the store lands.

use rune::{El, col, el, row, text};

use crate::import::window::model::{BrowserSource, SpaceSummary};
use crate::import::window::tokens::{borrowed, hx, import_colors, import_layout, import_type};
use crate::ui::controls::button::hover_fill;
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::controls::{Checkbox, RadioLook, radio};
use crate::ui::primitives::{Row, Text, dot, symbol};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, radius};
use crate::ui::theme::tokens::{capsule, ink, space};
use crate::ui::theme::{use_theme, with_alpha};
use ria_state::browser::plural;

/// `ARC_UNKNOWN_GLYPH_EMOJI` (`state/import/arcExtras.ts:77`).
const ARC_UNKNOWN_GLYPH_EMOJI: &str = "🗂️";

/// `browserDetail` (Rows.tsx:10-21): the access note, the export note, the space count or the profile count.
pub fn browser_detail(browser: &BrowserSource) -> String {
    let spaces: usize = browser
        .profiles
        .iter()
        .map(|p| p.spaces.as_ref().map_or(0, Vec::len))
        .sum();
    if browser.needs_full_disk_access {
        "Needs Full Disk Access".to_owned()
    } else if browser.requires_export {
        "Direct or from an exported .zip".to_owned()
    } else if browser.sidebar.is_some() && spaces > 0 {
        plural(spaces, "space")
    } else if browser.profiles.len() > 1 {
        plural(browser.profiles.len(), "profile")
    } else {
        String::new()
    }
}

/// `SelectableCard` (`settings/SelectableCard.tsx`): the accent border and tinted fill when selected, else the group
/// fill and border, with the row hover fill under the pointer when it takes presses.
pub fn selectable_card(selected: bool, pressable: bool, body: El) -> El {
    let theme = use_theme();
    let corner = radius(RadiusName::Panel);
    let card = if selected {
        body.border(borrowed::SELECTED_BORDER, theme.form_accent)
            .fill(with_alpha(theme.form_accent, borrowed::SELECTED_ALPHA))
    } else {
        body.border(HAIRLINE_X2, theme.group_border)
            .fill(theme.group_fill)
    };
    let card = card.radius(corner).clip_rounded(corner);
    if pressable && !selected {
        hover_fill(card, theme.row_hover, theme.row_hover)
    } else {
        card
    }
}

/// `BrowserRow` (Rows.tsx:23-47): a radio, the globe, the name, the detail and the keychain lock.
pub fn browser_row<S: 'static>(browser: &BrowserSource, selected: bool, on_press: fn(&str)) -> El {
    let theme = use_theme();
    let detail = browser_detail(browser);
    let body = row()
        .w_full()
        .h(import_layout::BROWSER_ROW)
        .items_center()
        .px(space::L)
        .gap(space::L)
        .child(radio(&theme, selected, RadioLook::Form))
        .child(el().size(32.0, 32.0).center().child(symbol(
            "globe",
            22.0,
            WeightName::Regular,
            theme.icon,
        )))
        .child(
            Text::new(browser.name.clone())
                .size(TypeSize::Title)
                .weight(WeightName::Medium)
                .lines(1)
                .build()
                .grow(1.0)
                .shrink(),
        )
        .children((!detail.is_empty()).then(|| {
            Text::new(detail)
                .size(TypeSize::Small)
                .tone(|r| r.text_secondary)
                .build()
        }))
        .children(browser.needs_keychain.then(|| {
            el().size(14.0, 14.0).center().child(symbol(
                "lock",
                11.0,
                WeightName::Regular,
                theme.text_tertiary,
            ))
        }));
    let id = browser.id.clone();
    selectable_card(selected, true, body)
        .key(format!("import-browser-{}", browser.id))
        .role("radio")
        .label(browser.name.clone())
        .checked(selected)
        .focusable(true)
        .on_press(move |_: &mut S| on_press(&id))
}

/// `SelectRow` (Rows.tsx:49-64): a settings row whose icon is a checkbox and a picture. The whole row toggles.
pub fn select_row<S: 'static>(
    key: String,
    selected: bool,
    on_toggle: impl Fn(bool) + Clone + 'static,
    icon: El,
    title: &str,
    subtitle: Option<String>,
) -> El {
    let theme = use_theme();
    let toggle = on_toggle.clone();
    let check =
        Checkbox::new(selected).build(&theme, Some(move |_: &mut S, on: bool, _| toggle(on)));
    let mut built = Row::new()
        .title(title)
        .icon(row().items_center().gap(space::L).child(check).child(icon));
    if let Some(subtitle) = subtitle {
        built = built.description(subtitle);
    }
    built
        .build()
        .key(key)
        .role("checkbox")
        .label(title.to_owned())
        .checked(selected)
        .on_press(move |_: &mut S| on_toggle(!selected))
}

/// `Monogram` (Rows.tsx:66-74): the first letter of the name on the profile colour.
pub fn monogram(name: &str, color: Option<&str>) -> El {
    let letter = name
        .trim()
        .chars()
        .next()
        .map_or("?".to_owned(), |c| c.to_uppercase().collect());
    dot(
        import_layout::AVATAR,
        hx(color.unwrap_or(import_colors::MONOGRAM_FALLBACK)),
        None,
        Some(
            Text::new(letter)
                .weight(WeightName::Semibold)
                .color(ink::WHITE)
                .build(),
        ),
    )
}

/// `arcSpaceEmoji` (`state/import/arcExtras.ts:85`), with the shortcut of the module note.
fn space_emoji(summary: &SpaceSummary) -> Option<&str> {
    summary
        .emoji
        .as_deref()
        .filter(|e| !e.is_empty())
        .or_else(|| summary.icon.as_ref().map(|_| ARC_UNKNOWN_GLYPH_EMOJI))
}

/// `SpaceIcon` (Rows.tsx:76-98): the emoji, else the stack glyph, on the space colour.
pub fn space_icon(summary: &SpaceSummary) -> El {
    let size = import_layout::AVATAR;
    let mark = match space_emoji(summary) {
        Some(emoji) => text(emoji.to_owned()).font(rune::TextStyle {
            size: import_type::EMOJI,
            ..import_type::heading()
        }),
        None => el().size(16.0, 16.0).center().child(symbol(
            "square.stack",
            12.0,
            WeightName::Regular,
            ink::WHITE,
        )),
    };
    el().size(size, size)
        .radius(radius(RadiusName::Tile))
        .fill(hx(summary
            .color
            .as_deref()
            .unwrap_or(import_colors::MONOGRAM_FALLBACK)))
        .center()
        .child(mark)
}

/// `ProfileAvatar` (Rows.tsx:100-103): the picture, else the monogram. The picture is not drawn (module note).
pub fn profile_avatar(name: &str, color: Option<&str>) -> El {
    col()
        .size(import_layout::AVATAR, import_layout::AVATAR)
        .radius(capsule(import_layout::AVATAR))
        .child(monogram(name, color))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::window::model::{BrowserFamily, BrowserProfile};

    fn browser(profiles: Vec<BrowserProfile>, sidebar: Option<&'static str>) -> BrowserSource {
        BrowserSource {
            id: "b".to_owned(),
            name: "B".to_owned(),
            family: BrowserFamily::Chromium,
            app_path: None,
            icon_path: None,
            requires_export: false,
            needs_keychain: false,
            needs_full_disk_access: false,
            keychain_service: None,
            profiles,
            sidebar,
            asks_app_for_tabs: false,
        }
    }

    #[test]
    fn the_detail_prefers_access_then_export_then_spaces_then_profiles() {
        let spaced = BrowserProfile {
            spaces: Some(vec![SpaceSummary::default(); 3]),
            ..BrowserProfile::default()
        };
        let mut b = browser(vec![spaced.clone(), BrowserProfile::default()], Some("arc"));
        assert_eq!(browser_detail(&b), "3 spaces");
        b.sidebar = None;
        assert_eq!(browser_detail(&b), "2 profiles");
        b.requires_export = true;
        assert_eq!(browser_detail(&b), "Direct or from an exported .zip");
        b.needs_full_disk_access = true;
        assert_eq!(browser_detail(&b), "Needs Full Disk Access");
        assert_eq!(browser_detail(&browser(vec![spaced], None)), "");
    }
}
