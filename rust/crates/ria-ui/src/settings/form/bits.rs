// Ported from ardia apps/browser/src/components/settings/AnonymousAvatar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//
// Also ported from ardia apps/browser/src/components/settings/panes/PaneSubPage.tsx,
// apps/browser/src/components/settings/panes/ProfileSubPage.tsx and
// apps/browser/src/components/settings/panes/Checklist.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// These files are Rust ports of those files, with changes.

//! The small parts of the Settings form: the anonymous avatar, the pane and profile sub-pages and the checklist.
//!
//! Changes from Ardia:
//! - `ThemeSwatch` is a native shader in Ardia (`ArcGradientLayer.swift`). Here the avatar draws it as two Rune
//!   linear gradients: the first two colours at the avatar's angle over 75 % of the swatch, and the third colour
//!   fading in at that angle plus 45°.

use std::f32::consts::PI;
use std::rc::Rc;

use ria_core::identity::anonymous_identity::AnonymousAvatar;
use rune::{Color, El, col, el};

use super::form::{Row, pane_intro};
use super::placeholder::{placeholder_profiles, placeholder_settings};
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::{Checkbox, ClickModifiers};
use crate::ui::primitives::{Content, Text};
use crate::ui::theme::tokens::{capsule, space};
use crate::ui::theme::{TypeSize, line_height, use_theme};

/// `channel` (AnonymousAvatar.tsx:5): one `#RRGGBB` channel as 0 to 1.
fn channel(hex: &str, at: usize) -> f32 {
    hex.get(at..at + 2)
        .and_then(|byte| u8::from_str_radix(byte, 16).ok())
        .map_or(0.0, |byte| f32::from(byte) / 255.0)
}

/// `avatarColors` (AnonymousAvatar.tsx:7-9): each colour as red, green, blue and alpha 1.
pub fn avatar_colors(avatar: &AnonymousAvatar) -> Vec<[f32; 4]> {
    avatar
        .colors
        .iter()
        .map(|hex| [channel(hex, 1), channel(hex, 3), channel(hex, 5), 1.0])
        .collect()
}

/// `ArcGradientLayer.reach`: the base gradient ends at this fraction of the swatch.
const REACH: f32 = 0.75;

/// `AnonymousAvatar` (AnonymousAvatar.tsx:11-17): a capsule swatch of the avatar's gradient.
pub fn anonymous_avatar(avatar: &AnonymousAvatar, size: f32) -> El {
    let colors: Vec<Color> = avatar_colors(avatar)
        .into_iter()
        .map(|[r, g, b, a]| Color { r, g, b, a })
        .collect();
    let angle = avatar.angle as f32 * PI / 180.0;
    let first = colors.first().copied().unwrap_or(Color::TRANSPARENT);
    let second = colors.get(1).copied().unwrap_or(first);
    let mut swatch = el()
        .size(size, size)
        .radius(capsule(size))
        .clip_rounded(capsule(size))
        .linear_gradient(angle, [(0.0, first), (REACH, second)]);
    if let Some(&third) = colors.get(2) {
        swatch = swatch.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .linear_gradient(angle + PI / 4.0, [(0.0, third.alpha(0.0)), (1.0, third)]),
        );
    }
    swatch
}

/// `PaneSubPage` (PaneSubPage.tsx:6-15): an optional pane intro over `children`.
pub fn pane_sub_page(intro: Option<&str>, children: El) -> El {
    let mut page = col().mt(space::XL);
    if let Some(intro) = intro {
        page = page.child(pane_intro(intro));
    }
    page.child(children)
}

/// `useSelectedProfile` (ProfileSubPage.tsx:6-10): the chosen profile when it exists, else the default profile.
pub fn use_selected_profile(chosen: Option<&str>) -> String {
    match chosen {
        Some(id) if placeholder_profiles().iter().any(|p| p.id == id) => id.to_owned(),
        _ => placeholder_settings().default_profile_id,
    }
}

/// `ProfileSubPage` (ProfileSubPage.tsx:12-16).
pub fn profile_sub_page(children: El) -> El {
    col().mt(space::XL).child(children)
}

/// The change handler of a checklist item.
pub type OnCheck<S> = Rc<dyn Fn(&mut S, bool)>;

/// `ChecklistItem` (Checklist.tsx:8).
pub struct ChecklistItem<S> {
    pub key: String,
    pub label: String,
    pub value: bool,
    pub mixed: bool,
    pub disabled: bool,
    pub on_change: OnCheck<S>,
}

/// `Checklist` (Checklist.tsx:10-33): a row whose description is the detail over a list of checks (kit A-013).
/// `description` replaces the entry's description; Ardia's `null` is an empty node.
pub fn checklist<S: 'static>(
    anchor: SettingId,
    description: Option<Content>,
    items: Vec<ChecklistItem<S>>,
) -> Option<El> {
    let theme = use_theme();
    let detail = description.or_else(|| setting(anchor).description.clone().map(Content::Text));
    let mut body = col();
    match detail {
        Some(Content::Text(detail)) => {
            body = body.child(
                el().mt(space::XXS).child(
                    Text::new(detail)
                        .size(TypeSize::Caption)
                        .tone(|r| r.text_secondary)
                        .line_height(line_height(TypeSize::Caption))
                        .build(),
                ),
            );
        }
        Some(Content::Node(node)) => body = body.child(node),
        None => {}
    }
    let mut list = col().mt(space::M).gap(space::S);
    for item in items {
        let mut check = Checkbox::new(item.value).label(item.label);
        if item.mixed {
            check = check.mixed();
        }
        if item.disabled {
            check = check.disabled();
        }
        let on_change = item.on_change;
        list = list.child(
            check
                .build(
                    &theme,
                    Some(move |s: &mut S, on, _: ClickModifiers| on_change(s, on)),
                )
                .key(item.key),
        );
    }
    Row::<S>::new()
        .anchor(anchor)
        .description(body.child(list))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_colors_expand_each_hex_to_rgba() {
        let avatar = AnonymousAvatar {
            colors: ["#FF0080".into(), "#000000".into(), "#33CC99".into()],
            angle: 90,
        };
        assert_eq!(
            avatar_colors(&avatar),
            [
                [1.0, 0.0, 128.0 / 255.0, 1.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.2, 0.8, 0.6, 1.0]
            ]
        );
    }

    #[test]
    fn the_selected_profile_falls_back_to_the_default() {
        assert_eq!(use_selected_profile(Some("p-2")), "p-2");
        assert_eq!(use_selected_profile(Some("gone")), "p-1");
        assert_eq!(use_selected_profile(None), "p-1");
    }
}
