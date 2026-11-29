// Ria original, no Ardia source.

//! The read-only proof view of the main menu (`Route::AppMenu`, `RIA_OPEN=app-menu`): the menu bar titles and the
//! View and History menus expanded, drawn from the same rows the host installs as `NSMenu` items.
//!
//! The rows run nothing: the real menu is the host's. A press outside the panels closes the view.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use rune::{El, col, el, row};

use super::key_notation::format_keys;
use super::main_menu::{Kind, Menu, MenuItem, main_menu, shown};
use super::menu_state::menu_state;
use super::source::{CommandSource, Fixture};
use crate::host::Host;
use crate::ui::floating::popover::{panel, panel_radius};
use crate::ui::floating::{MenuRow, Panel, menu_separator};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{TypeSize, WeightName, shadow, space, use_theme};

/// The height of a macOS menu row.
const ROW: f32 = 22.0;
/// The width of an expanded menu.
const MENU_W: f32 = 300.0;
/// The menus the proof expands.
const EXPANDED: [&str; 2] = ["View", "History"];

fn close<S: Host>(state: &mut S) {
    state.ui_mut().dismiss();
}

/// One row as AppKit draws it: a check slot, the title, and the key or a submenu chevron.
fn item(item: &MenuItem) -> El {
    let theme = use_theme();
    match &item.kind {
        Kind::Separator => return menu_separator(),
        Kind::Header => {
            return row().h(ROW).px(panel::INSET).items_center().child(
                Text::new(item.title.clone())
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_tertiary)
                    .build(),
            );
        }
        _ => {}
    }
    let check = if item.checked {
        symbol(
            "checkmark",
            panel::ICON_SIZE,
            WeightName::Semibold,
            theme.icon,
        )
    } else {
        el()
    };
    let trailing = match (&item.kind, &item.key) {
        (Kind::Submenu(_), _) => Some("›".to_owned()),
        (_, Some(key)) => Some(format_keys(key)),
        _ => None,
    };
    let mut row = MenuRow::new(item.title.clone())
        .leading(check)
        .min_height(ROW)
        .disabled(!item.enabled);
    if let Some(trailing) = trailing {
        row = row.accessory(Text::new(trailing).tone(|r| r.text_secondary).build());
    }
    if let Some(id) = item.id() {
        row = row.tooltip(id);
    }
    row.build()
}

fn expanded(menu: &Menu) -> El {
    let rows = shown(&menu.items, &BTreeSet::new());
    Panel::new(panel_radius())
        .shadow(shadow::POPOVER)
        .build()
        .w(MENU_W)
        .child(
            col()
                .w_full()
                .py(space::S)
                .children(rows.into_iter().map(item)),
        )
}

/// The menu bar: every top menu title, the expanded ones lit.
fn bar(menus: &[Menu]) -> El {
    let theme = use_theme();
    row()
        .h(28.0)
        .px(space::M)
        .gap(space::L)
        .items_center()
        .fill(theme.card)
        .children(menus.iter().filter(|m| !m.hidden).map(|m| {
            let lit = EXPANDED.contains(&m.title.as_str());
            let label = Text::new(m.title.clone()).weight(if lit {
                WeightName::Semibold
            } else {
                WeightName::Regular
            });
            el().px(space::S)
                .radius(4.0)
                .child(label.build())
                .fill(if lit { theme.row_selected } else { theme.card })
        }))
}

/// The menus of the fixture, built once: each pass of the view reads them.
static MENUS: LazyLock<Vec<Menu>> =
    LazyLock::new(|| main_menu(&menu_state(&Fixture::default().snapshot(), None), "Ria"));

/// `Route::AppMenu`: the bar and the expanded menus over the fixture.
pub fn view<S: Host>(_state: &S) -> El {
    let panels = row().gap(space::XL).items_start().children(
        MENUS
            .iter()
            .filter(|m| EXPANDED.contains(&m.title.as_str()))
            .map(expanded),
    );
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(close::<S>),
        )
        .child(
            col()
                .gap(space::S)
                .px(space::XL)
                .py(space::XL)
                .child(bar(&MENUS))
                .child(panels),
        )
}
