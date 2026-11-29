// Ported from ardia apps/browser/src/components/omnibox/AddChip.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The "Open a tab or file" chip at the start of the bottom row, and the rows of the menu it opens.
//!
//! Changes from Ardia:
//! - The hover and the press are Rune tracks on the chip (`hover_fill`), and the glass states are two glass
//!   layers, as in [`super::go_button`]. The press of a glass chip adds the pressed fill overlay over the lit glass.
//! - The menu rows (`openTabOrFile`, `Omnibox.tsx:386-399`) are built here from [`open_targets`], which reads the
//!   placeholder tab provider; `ria_state::tabs` replaces it through `Providers::set_tabs`.
//! - The chip draws its arrow itself ([`ARROW_UP_RIGHT`]), because the kit glyph set has no "arrow.up.right".

use rune::{El, Icon, el, icon, row, text};

use super::go_button::glass_layers;
use super::tokens::add_chip;
use crate::provider::Tabs;
use crate::ui::controls::button::hover_fill;
use crate::ui::floating::glass::{GlassState, GlassSurface, use_glass};
use crate::ui::floating::menu::{MenuRow, menu_separator};
use crate::ui::theme::look::{TypeSize, font};
use crate::ui::theme::tokens::ink;
use crate::ui::theme::use_theme;

/// SF Symbol `arrow.up.right`.
pub static ARROW_UP_RIGHT: Icon = Icon {
    name: "ria-omnibox-arrow-up-right",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12L12 4M5.5 4H12V10.5"/></g>"#,
};

/// One row of the add chip menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddTarget {
    Tab {
        id: String,
        title: String,
        url: String,
    },
    File,
}

/// The rows of the menu: up to `ADD_CHIP.otherTabs` open tabs of `window` other than `active`, then "Open File…"
/// (`otherOpenTabs`, `Omnibox.tsx:386-392`).
pub fn open_targets(tabs: &dyn Tabs, window: usize, active: &str) -> Vec<AddTarget> {
    tabs.tabs_of(window)
        .into_iter()
        .filter(|tab| tab.row.id != active)
        .take(add_chip::OTHER_TABS)
        .map(|tab| AddTarget::Tab {
            id: tab.row.id,
            title: if tab.row.title.is_empty() {
                tab.url.clone()
            } else {
                tab.row.title
            },
            url: tab.url,
        })
        .chain([AddTarget::File])
        .collect()
}

/// The menu of `targets`: the tabs, a separator when there are tabs, then "Open File..." with the doc symbol.
pub fn add_chip_menu<S: 'static>(
    targets: &[AddTarget],
    on_tab: impl Fn(&mut S, &str) + Clone + 'static,
    on_file: impl Fn(&mut S) + 'static,
) -> Vec<El> {
    let mut rows = Vec::new();
    for target in targets {
        if let AddTarget::Tab { id, title, .. } = target {
            let (id, on_tab) = (id.clone(), on_tab.clone());
            rows.push(
                MenuRow::new(title.clone())
                    .on_press(move |s: &mut S| on_tab(s, &id))
                    .build(),
            );
        }
    }
    if targets.contains(&AddTarget::File) {
        if !rows.is_empty() {
            rows.push(menu_separator());
        }
        rows.push(
            MenuRow::new("Open File...")
                .icon("doc")
                .on_press(on_file)
                .build(),
        );
    }
    rows
}

/// `AddChip` (`AddChip.tsx:7-38`).
pub fn add_chip<S: 'static>(on_press: impl Fn(&mut S) + 'static) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let mut chip = row()
        .h(add_chip::HEIGHT)
        .radius(add_chip::RADIUS)
        .center_y()
        .pl(add_chip::LEFT)
        .pr(add_chip::RIGHT)
        .gap(add_chip::GAP);
    if use_glass(GlassSurface::Controls) {
        for layer in glass_layers(&theme, add_chip::RADIUS, GlassState::Rest, GlassState::Lit) {
            chip = chip.child(layer);
        }
        chip = chip.press(roles.toolbar_pressed);
    } else {
        chip = hover_fill(
            chip.border(add_chip::BORDER, roles.chip_border)
                .fill(ink::CLEAR),
            roles.row_hover,
            roles.toolbar_pressed,
        );
    }
    let chip = chip
        .child(
            el().size(add_chip::GLYPH_BOX, add_chip::GLYPH_BOX)
                .center()
                .child(icon(&ARROW_UP_RIGHT, add_chip::GLYPH).color(roles.chip_text)),
        )
        .child(
            text("Open a tab or file")
                .font(font(TypeSize::Body))
                .color(roles.chip_text)
                .single_line(),
        );
    el().hover_group()
        .role("button")
        .label("Open a tab or file")
        .child(chip)
        .on_press(on_press)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{Row, Tab};

    struct Two;

    impl Tabs for Two {
        fn tabs(&self) -> Vec<Tab> {
            ["a", "b", "c"]
                .iter()
                .map(|id| Tab {
                    row: Row {
                        id: (*id).into(),
                        title: if *id == "c" {
                            String::new()
                        } else {
                            id.to_uppercase()
                        },
                        detail: String::new(),
                    },
                    window: 0,
                    url: format!("https://{id}.test/"),
                    pinned: false,
                    active: *id == "a",
                })
                .collect()
        }
    }

    #[test]
    fn the_menu_lists_the_other_tabs_then_the_file_row() {
        let targets = open_targets(&Two, 0, "a");
        let titles: Vec<_> = targets
            .iter()
            .map(|t| match t {
                AddTarget::Tab { title, .. } => title.as_str(),
                AddTarget::File => "file",
            })
            .collect();
        assert_eq!(titles, ["B", "https://c.test/", "file"]);
        assert_eq!(open_targets(&Two, 1, "a"), [AddTarget::File]);
    }
}
