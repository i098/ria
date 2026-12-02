// Ported from ardia apps/browser/src/components/omnibox/ at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The suggestion list and the inline completion of the command bar: the rows, how they are built and held, the
//! selected row and its preview, and the completion the field shows after the typed text. `omnibox::bar` reads
//! [`bar_items::BarItems`] and draws [`rows::suggestion_list`] in its frame.
//!
//! Changes from Ardia:
//! - The stores the hooks read are traits with placeholder values: [`suggestions::SuggestSource`] (tabs,
//!   history, bookmarks, commands, extensions, providers), [`suggestions::RemoteSuggest`] and
//!   [`provider_sections::ProviderQuery`]. `ria_state` replaces them later; the screens keep their call sites.
//! - [`view`] draws the panel bar with the list for a typed query and the open-tabs start list, in the dark and
//!   the light theme, until the bar of `omnibox::bar` composes the pieces.

pub mod bar_items;
pub mod dropdown_start;
pub mod extensions;
pub mod held_selection;
pub mod inline;
pub mod inline_completion;
pub mod key_hold_replay;
pub mod preview_selection;
pub mod provider_sections;
pub mod rows;
pub mod steady_rows;
#[expect(
    clippy::module_inception,
    reason = "the file mirrors useSuggestions.ts, as issue 255 names it"
)]
pub mod suggestions;

use std::rc::Rc;

use rune::{Cx, El, TextEdit, col, el, text};

use self::bar_items::{BarInput, BarItems};
use self::inline::Selection;
use self::rows::{RowActions, suggestion_list};
use self::suggestions::{BarSettings, DEMO_NOW_MS, DemoSource};
use crate::favicon::PlaceholderFavicons;
use crate::host::Host;
use crate::omnibox::field::bar_field::field_look;
use crate::omnibox::field::frame::{Frame, bottom_row};
use crate::omnibox::field::go_button::{GoState, destination_label, go_button};
use crate::omnibox::field::tokens::bar;
use crate::omnibox::field::{BarChrome, add_chip::add_chip};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, WeightName, font};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};

/// The demo of the list: the panel bar after a typed query, and the open-tabs list of a New Tab bar.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let mut page = col()
        .key("omnibox-suggestions")
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(space::XL);
    for dark in [true, false] {
        let theme = theme_for(if dark { "plum:dark" } else { "plum:light" }, None);
        page = page.child(with_theme_override(theme.clone(), || {
            let mut block = col()
                .gap(space::M)
                .padding(space::L)
                .radius(space::L)
                .fill(theme.roles.panel)
                .child(
                    text(if dark { "Dark" } else { "Light" })
                        .font(font(TypeSize::Small))
                        .color(theme.roles.text_secondary),
                );
            let typed = BarInput {
                typed: "git",
                edited: true,
                caret: Selection::caret(3),
                tab_id: Some("demo-tab-2"),
                now_ms: Some(DEMO_NOW_MS),
                ..BarInput::default()
            };
            let new_tab = BarInput {
                typed: "",
                opens_tab: true,
                tab_id: Some("demo-tab-2"),
                now_ms: Some(DEMO_NOW_MS),
                ..BarInput::default()
            };
            for input in [typed, new_tab] {
                block = block.child(el().w(640.0).child(demo_panel::<S>(input)));
            }
            block
        }));
    }
    page
}

/// One panel bar with the rows of `input`, built from the placeholder source.
fn demo_panel<S: 'static>(input: BarInput<'_>) -> El {
    let theme = use_theme();
    let favicons = PlaceholderFavicons::themed(theme.dark);
    let mut items = BarItems::default();
    let rows = items.rows(input, &DemoSource, &BarSettings::default());
    let chrome = BarChrome {
        floating: true,
        ..BarChrome::default()
    };
    let mut edit = TextEdit::new(rows.value.clone());
    edit.set_selection(input.typed.len(), rows.value.len());
    let actions = RowActions::<S> {
        choose: Rc::new(|_, _, _| {}),
        remove: Rc::new(|_, _| {}),
    };
    let list = suggestion_list(
        &*favicons,
        &rows.items,
        rows.selected_index,
        None,
        false,
        &actions,
    );
    let frame = Frame::<S> {
        leading_icon: symbol(
            "magnifyingglass",
            bar::LEADING_ICON,
            WeightName::Regular,
            theme.roles.text_secondary,
        ),
        scope: None,
        field: field_look(&chrome, &edit),
        list,
        pulse: el(),
        on_context_menu: None,
        favicons: &*favicons,
        profile_id: "default",
    };
    let bottom = bottom_row(
        false,
        add_chip(|_: &mut S| {}),
        None,
        go_button(
            destination_label(rows.current.as_ref()),
            GoState::new(false, input.typed, rows.previewing),
            |_: &mut S| {},
        ),
    );
    frame.panel(false, bar::panel::HEIGHT, bottom)
}
