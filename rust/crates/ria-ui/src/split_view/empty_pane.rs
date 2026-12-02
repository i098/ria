// Ported from ardia apps/browser/src/components/split/SplitEmptyState.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SplitEmptyState` (`SplitEmptyState.tsx`): the panel of a pane with no page. Its row turns into a search field;
//! Enter opens the selected tab in the pane or searches for the text, and the panel suggests the window's tabs.
//!
//! Changes from Ardia:
//! - The field, the selection and the typing flag are `SplitState::empty`. The field has no change listener, so a
//!   selection holds only for the text it was made with, as the Search Tabs panel does.
//! - The field's autofocus takes the focus; Ria has no hero bar focus tags to claim.
//! - Rune has no press-in hook for a plain row, so a row shows its hover and selected fill but no pressed fill.
//!
//! The file is `empty_pane.rs`, not the `empty_state.rs` of the issue: `sentrux` joins a file of that name to the
//! kit's `theme::tokens::empty_state` module and reports a cycle.

use ria_state::browser::tab_label;
use rune::{El, Tx, col, el, row};

use super::SplitState;
use super::tokens::{
    EMPTY_STATE_WIDTH, SPLIT_ROW_HEIGHT, empty_state_radius, split_colors, split_row_radius,
};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::ui::controls::{FieldKeys, SearchField, SearchLook};
use crate::ui::floating::Panel;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{WeightName, shadow, space, use_theme};

/// The title of the panel (`SplitEmptyState.tsx:55`).
pub const TITLE: &str = "Add a tab to this Split View";
/// The placeholder of the row and of the field (`SplitEmptyState.tsx:68`, `:79`).
pub const PLACEHOLDER: &str = "Search or Ask a Question";

/// `move` (`SplitEmptyState.tsx:39-43`): the suggestion one `step` on from `selected`, round the ends through no
/// selection.
pub fn step(suggestions: &[String], selected: Option<&str>, step: i8) -> Option<String> {
    let stops = suggestions.len() as i64 + 1;
    let at = selected
        .and_then(|id| suggestions.iter().position(|s| s == id))
        .map_or(-1, |i| i as i64);
    let next = (at + 1 + i64::from(step) + stops).rem_euclid(stops) - 1;
    usize::try_from(next).ok().map(|i| suggestions[i].clone())
}

impl SplitState {
    /// The selected suggestion of the pane of `tab`, while the field still holds the text it was made with.
    pub fn selected_suggestion(&self, tab: &str) -> Option<String> {
        let selected = self.empty.selected.clone()?;
        (self.empty.selected_query == self.empty.query.text
            && self.source().suggestions(tab).contains(&selected))
        .then_some(selected)
    }

    fn select(&mut self, id: Option<String>) {
        self.empty.selected = id;
        self.empty.selected_query = self.empty.query.text.clone();
    }

    /// `go` (`SplitEmptyState.tsx:33-38`): open the selected tab in the pane, else search for the trimmed text.
    pub fn submit(&mut self, tab: &str) {
        let text = self.empty.query.text.trim().to_owned();
        if let Some(id) = self.selected_suggestion(tab) {
            self.source_mut().replace_pane(tab, &id);
        } else if !text.is_empty() {
            self.source_mut().navigate(tab, &text);
        } else {
            return;
        }
        self.empty = super::EmptyUi::default();
    }

    /// Escape: clear the text and the selection, and leave the field (`SplitEmptyState.tsx:71-75`).
    pub fn leave_field(&mut self, tab: &str) {
        self.empty = super::EmptyUi {
            left: Some(tab.to_owned()),
            ..super::EmptyUi::default()
        };
    }

    /// An arrow key in the field.
    pub fn arrow(&mut self, tab: &str, delta: i8) {
        let selected = self.selected_suggestion(tab);
        let next = step(&self.source().suggestions(tab), selected.as_deref(), delta);
        self.select(next);
    }

    /// Open the suggestion `id` in the pane of `tab`.
    pub fn pick(&mut self, tab: &str, id: &str) {
        self.source_mut().replace_pane(tab, id);
        self.empty = super::EmptyUi::default();
    }
}

/// The empty state of the pane of `tab`; `focused` when it is the active pane.
pub fn view<S: Host>(split: &SplitState, tab: &str, focused: bool) -> El {
    let theme = use_theme();
    let suggestions = split.source().suggestions(tab);
    let selected = split.selected_suggestion(tab);
    // The panel kit lays its children out in a row; the rows of this panel stack.
    let mut panel = col().w_full().py(space::ML).child(
        el().px(space::XL)
            .pt(space::XS)
            .pb(space::ML)
            .child(Text::new(TITLE).weight(WeightName::Semibold).build()),
    );
    panel = if split.typing(tab, focused) {
        panel.child(field::<S>(split, tab))
    } else {
        let owner = tab.to_owned();
        let icon = el().size(16.0, 16.0).center().child(symbol(
            "magnifyingglass",
            13.0,
            WeightName::Regular,
            theme.text_secondary,
        ));
        panel.child(
            row_el(icon, PLACEHOLDER, None, true, false).on_press(move |s: &mut S| {
                let empty = &mut s.ui_mut().split.empty;
                empty.typing = Some(owner.clone());
                empty.left = None;
            }),
        )
    };
    if !suggestions.is_empty() {
        panel = panel.child(el().h(space::S));
    }
    panel = panel.children(suggestions.iter().filter_map(|id| {
        let info = split.source().tab(id)?;
        let mut props = FaviconProps::new(info.url.clone());
        props.favicon = info.favicon.clone();
        let icon = favicon(&*PlaceholderFavicons::themed(theme.dark), &props);
        let label = tab_label(&info.url, &info.title, None);
        let (owner, hover_id, press_id) = (tab.to_owned(), id.clone(), id.clone());
        let owner2 = owner.clone();
        Some(
            row_el(
                icon,
                &label,
                Some(&info.title),
                false,
                selected.as_ref() == Some(id),
            )
            .key(format!("suggestion-{id}"))
            .on_hover_change(move |s: &mut S, on, _: &mut Tx| {
                if on {
                    let split = &mut s.ui_mut().split;
                    // Hover selects the row (`SplitEmptyState.tsx:117-119`).
                    if split.source().suggestions(&owner).contains(&hover_id) {
                        split.select(Some(hover_id.clone()));
                    }
                }
            })
            .on_press(move |s: &mut S| s.ui_mut().split.pick(&owner2, &press_id)),
        )
    }));
    let card = Panel::new(empty_state_radius())
        .fill(split_colors(theme.dark).empty_state_fill)
        .border(Some(theme.ntp_bar_border))
        .shadow(shadow::CARD)
        .build()
        .w_full()
        .max_w(EMPTY_STATE_WIDTH)
        .child(panel);
    col()
        .w_full()
        .h_full()
        .center()
        .padding(space::XL)
        .child(card)
}

/// The typing row: a bare search field on the row hover fill (`SplitEmptyState.tsx:58-77`).
fn field<S: Host>(split: &SplitState, tab: &str) -> El {
    let theme = use_theme();
    let (submit, escape, arrow) = (tab.to_owned(), tab.to_owned(), tab.to_owned());
    let keys = FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _, _: &mut Tx| {
            s.ui_mut().split.submit(&submit)
        })),
        escape: Some(Box::new(move |s: &mut S, _: &mut Tx| {
            s.ui_mut().split.leave_field(&escape)
        })),
        arrow: Some(Box::new(move |s: &mut S, delta, _: &mut Tx| {
            s.ui_mut().split.arrow(&arrow, delta)
        })),
        extra: Vec::new(),
    };
    let input = SearchField::new(
        &split.empty.query,
        |s: &mut S| &mut s.ui_mut().split.empty.query,
        PLACEHOLDER,
    )
    .look(SearchLook::Bare)
    .autofocus()
    .keys(keys)
    .build(&theme)
    .grow(1.0);
    el().key(format!("split-field-{tab}"))
        .h(SPLIT_ROW_HEIGHT)
        .mx(space::S)
        .px(space::ML)
        .radius(split_row_radius())
        .center_y()
        .fill(theme.row_hover)
        .child(input)
}

/// `Row` (`SplitEmptyState.tsx:96-145`): an icon, a label in one line and an optional detail.
fn row_el(icon: El, label: &str, detail: Option<&str>, secondary: bool, highlighted: bool) -> El {
    let theme = use_theme();
    let mut line = row()
        .h(SPLIT_ROW_HEIGHT)
        .mx(space::S)
        .px(space::ML)
        .radius(split_row_radius())
        .items_center()
        .gap(space::M)
        .child(icon)
        .child(
            Text::new(label)
                .lines(1)
                .tone(if secondary {
                    |r| r.text_secondary
                } else {
                    |r| r.text_primary
                })
                .build()
                .shrink(),
        )
        .children(detail.filter(|d| !d.is_empty()).map(|d| {
            Text::new(d)
                .lines(1)
                .tone(|r| r.text_tertiary)
                .build()
                .shrink()
                .grow(1.0)
        }));
    if highlighted {
        line = line.fill(theme.row_hover);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::TextEdit;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("t{i}")).collect()
    }

    #[test]
    fn arrows_wrap_through_no_selection() {
        let s = ids(3);
        assert_eq!(step(&s, None, 1).as_deref(), Some("t0"));
        assert_eq!(step(&s, None, -1).as_deref(), Some("t2"));
        assert_eq!(step(&s, Some("t2"), 1), None);
        assert_eq!(step(&s, Some("t0"), -1), None);
        assert_eq!(step(&s, Some("t1"), 1).as_deref(), Some("t2"));
        assert_eq!(step(&[], None, 1), None);
    }

    #[test]
    fn enter_picks_the_selection_else_searches() {
        let mut s = SplitState::default();
        s.empty.query = TextEdit::new("rust docs");
        s.arrow("tab-empty", 1);
        let first = s.source().suggestions("tab-empty")[0].clone();
        assert_eq!(s.selected_suggestion("tab-empty"), Some(first.clone()));
        s.submit("tab-empty");
        assert!(s.source().split(1).unwrap().tabs().contains(&first));

        let mut s = SplitState::default();
        s.empty.query = TextEdit::new("  rust docs ");
        s.submit("tab-empty");
        assert_eq!(
            s.data.log.last().map(String::as_str),
            Some("navigate tab-empty \"rust docs\"")
        );
    }

    #[test]
    fn new_text_drops_the_selection() {
        let mut s = SplitState::default();
        s.arrow("tab-empty", 1);
        assert!(s.selected_suggestion("tab-empty").is_some());
        s.empty.query = TextEdit::new("x");
        assert_eq!(s.selected_suggestion("tab-empty"), None);
    }

    #[test]
    fn escape_clears_and_leaves() {
        let mut s = SplitState::default();
        s.empty.query = TextEdit::new("abc");
        s.empty.typing = Some("tab-empty".into());
        s.leave_field("tab-empty");
        assert_eq!(s.empty.query.text, "");
        assert!(!s.typing("tab-empty", true));
    }
}
