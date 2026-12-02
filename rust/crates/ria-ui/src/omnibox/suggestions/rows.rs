// Ported from ardia apps/browser/src/components/omnibox/SuggestionRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of the command bar list: the icon of each kind, the title with its accessory, the hint and the remove
//! button of a history row.
//!
//! Changes from Ardia:
//! - Each row is an accessibility option that speaks its title and accessory.
//! - The hover fill is Rune's hover overlay, and the remove button shows on the hover group of the row, so the
//!   row needs no hover state of the bar. The hint fades out under the pointer where the button fades in.
//! - An extension icon goes through the favicon part with the icon as its declared favicon: the placeholder
//!   favicon source has no image loader for an extension URL.
//! - The memo compare of `SuggestionRow` is a Rune memo keyed by the selection, the trailing text and the row.

use std::rc::Rc;

use ria_core::omnibox::omnibox::host_of;
use ria_core::omnibox::suggestion::Suggestion;
use ria_core::search::extension_rows::ExtensionOpen;
use ria_core::url::idn::display_host;
use rune::{El, Tx, col, el, row};

use super::bar_items::shown_url;
use crate::favicon::{FaviconProps, FaviconSource, favicon};
use crate::omnibox::field::tokens::{SELECTED_SUGGESTION_ALPHA, suggestion, suggestion_radius};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::{Theme, use_theme, with_alpha};

/// `selectedFill` (`SuggestionRow.tsx:10-11`): the power-up colour at the selected alpha, else the theme's fill.
pub fn selected_fill(theme: &Theme) -> rune::Color {
    match theme.power_up_color {
        Some(color) => with_alpha(
            color,
            if theme.dark {
                SELECTED_SUGGESTION_ALPHA.0
            } else {
                SELECTED_SUGGESTION_ALPHA.1
            },
        ),
        None => theme.roles.command_bar_selected,
    }
}

/// A symbol in the 16-point icon box.
fn boxed_symbol(name: &str, size: f32, color: rune::Color) -> El {
    symbol(name, size, WeightName::Regular, color).size(suggestion::ICON_BOX, suggestion::ICON_BOX)
}

/// A favicon for `url`, with a declared icon when the row has one.
fn row_favicon(favicons: &dyn FaviconSource, url: &str, declared: Option<&str>) -> El {
    let mut props = FaviconProps::new(url);
    props.favicon = declared.map(str::to_owned);
    favicon(favicons, &props)
}

/// `SuggestionIcon` (`SuggestionRow.tsx:13-36`); `color` tints the symbols, the secondary text colour when none.
pub fn suggestion_icon(
    theme: &Theme,
    favicons: &dyn FaviconSource,
    s: &Suggestion,
    color: Option<rune::Color>,
) -> El {
    let tint = color.unwrap_or(theme.roles.text_secondary);
    match s {
        Suggestion::Page { url, favicon, .. } => row_favicon(favicons, url, favicon.as_deref()),
        Suggestion::Create { site, .. } => row_favicon(favicons, &format!("https://{site}"), None),
        Suggestion::Search { .. } => boxed_symbol("magnifyingglass", suggestion::ICON, tint),
        Suggestion::Calc { .. } => boxed_symbol("equal.circle", suggestion::CALC_ICON, tint),
        Suggestion::Action { icon, .. } => {
            boxed_symbol(icon.as_deref().unwrap_or("command"), suggestion::ICON, tint)
        }
        Suggestion::Extension {
            icon: Some(icon), ..
        } => row_favicon(favicons, icon, Some(icon)),
        Suggestion::Extension { icon: None, .. } => {
            boxed_symbol("puzzlepiece.extension", suggestion::ICON, tint)
        }
        Suggestion::Provider(p) => row_favicon(favicons, &p.url, p.icon.as_deref()),
    }
}

/// `labels` (`SuggestionRow.tsx:38-57`): the title and the accessory after it.
pub fn labels(s: &Suggestion) -> (String, Option<String>) {
    match s {
        Suggestion::Page {
            url, title, tab_id, ..
        } => page_labels(url, title, tab_id.is_some()),
        Suggestion::Search {
            query,
            engine,
            bang: true,
            ..
        } => (format!("Search {engine} for {query}"), None),
        Suggestion::Search { query, .. } => (query.clone(), None),
        Suggestion::Calc {
            expression, value, ..
        } => (value.clone(), Some(expression.clone())),
        Suggestion::Action { title, .. } | Suggestion::Create { title, .. } => {
            (title.clone(), None)
        }
        Suggestion::Extension {
            title,
            open: ExtensionOpen::Action,
            ..
        } => (title.clone(), Some("Open Extension".into())),
        Suggestion::Extension { title, .. } => (title.clone(), Some("Extension Options".into())),
        Suggestion::Provider(p) => (
            p.title.clone(),
            Some(provider_accessory(&p.url, p.subtitle.as_deref())),
        ),
    }
}

/// The labels of a page row: an open tab offers to switch to it, a titled page shows its URL after the title.
fn page_labels(url: &str, title: &str, open: bool) -> (String, Option<String>) {
    let name = if title.is_empty() {
        shown_url(url)
    } else {
        title.to_owned()
    };
    let accessory = match (open, title.is_empty()) {
        (true, _) => Some("Switch to Tab".into()),
        (false, true) => None,
        (false, false) => Some(shown_url(url)),
    };
    (name, accessory)
}

/// The accessory of a provider row: its host, then its subtitle.
fn provider_accessory(url: &str, subtitle: Option<&str>) -> String {
    let host = Some(display_host(&host_of(url)))
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| shown_url(url));
    match subtitle {
        Some(sub) if !sub.is_empty() => format!("{host} · {sub}"),
        _ => host,
    }
}

/// `isRemovable` (`SuggestionRow.tsx:99`): a visited page that is not an open tab.
pub fn is_removable(s: Option<&Suggestion>) -> bool {
    matches!(
        s,
        Some(Suggestion::Page {
            visited: true,
            tab_id: None,
            ..
        })
    )
}

/// The hint at the end of a row (`SuggestionRow.tsx:116`): the trailing text, an action's hint or a provider's name.
fn hint(s: &Suggestion, trailing: Option<&str>) -> Option<String> {
    trailing.map(str::to_owned).or_else(|| match s {
        Suggestion::Action { hint, .. } => hint.clone(),
        Suggestion::Provider(p) => Some(p.provider.clone()),
        _ => None,
    })
}

/// `RowActions` (`SuggestionRow.tsx:59-62`): choose a row, or remove a history page by its URL.
pub struct RowActions<S> {
    pub choose: Choose<S>,
    pub remove: Remove<S>,
}

/// What choosing a row does.
pub type Choose<S> = Rc<dyn Fn(&mut S, &Suggestion, &mut Tx)>;
/// What removing a history page by its URL does.
pub type Remove<S> = Rc<dyn Fn(&mut S, &str)>;

impl<S> Clone for RowActions<S> {
    fn clone(&self) -> Self {
        RowActions {
            choose: self.choose.clone(),
            remove: self.remove.clone(),
        }
    }
}

/// `SuggestionList` (`SuggestionRow.tsx:64-91`): the rows, the first with the trailing text; nothing when empty.
pub fn suggestion_list<S: 'static>(
    favicons: &dyn FaviconSource,
    items: &[Suggestion],
    selected_index: usize,
    trailing: Option<&str>,
    dropdown: bool,
    actions: &RowActions<S>,
) -> El {
    if items.is_empty() {
        return el();
    }
    let theme = use_theme();
    let mut list = col()
        .w_full()
        .role("listbox")
        .label(match items.len() {
            1 => "1 suggestion".to_owned(),
            n => format!("{n} suggestions"),
        })
        .px(if dropdown {
            suggestion::DROPDOWN_LIST_X
        } else {
            suggestion::LIST_X
        })
        .pb(if dropdown {
            suggestion::DROPDOWN_LIST_BELOW
        } else {
            suggestion::LIST_BELOW
        });
    for (i, s) in items.iter().enumerate() {
        let selected = i == selected_index;
        let trailing = if i == 0 { trailing } else { None };
        let version = (
            selected,
            trailing.map(str::to_owned),
            format!("{s:?}"),
            theme.dark,
        );
        list = list.child(rune::memo(format!("suggestion-row-{i}"), version, || {
            suggestion_row(&theme, favicons, s, selected, trailing, actions)
        }));
    }
    list
}

/// `SuggestionRow` (`SuggestionRow.tsx:101-155`).
fn suggestion_row<S: 'static>(
    theme: &Theme,
    favicons: &dyn FaviconSource,
    s: &Suggestion,
    selected: bool,
    trailing: Option<&str>,
    actions: &RowActions<S>,
) -> El {
    let (title, accessory) = labels(s);
    let spoken = match &accessory {
        Some(a) => format!("{title}, {a}"),
        None => title.clone(),
    };
    let line = row()
        .key(format!(
            "suggestion-{}",
            ria_core::omnibox::suggestion_rows::suggestion_key(s)
        ))
        .w_full()
        .h(suggestion::HEIGHT)
        .my(suggestion::GAP_Y)
        .radius(suggestion_radius())
        .items_center()
        .px(suggestion::PAD_X)
        .gap(suggestion::GAP)
        .hover_group()
        .role("option")
        .label(spoken)
        .child(suggestion_icon(theme, favicons, s, None))
        .child(row_labels(theme, &title, accessory));
    let line = if selected {
        line.fill(selected_fill(theme)).a11y_value("selected")
    } else {
        line.hover(theme.roles.command_bar_hover)
    };
    let choose = actions.choose.clone();
    let chosen = s.clone();
    row_end(theme, line, s, selected, trailing, actions)
        .on_press_tx(move |state: &mut S, tx: &mut Tx| choose(state, &chosen, tx))
}

/// The title, and the accessory after it in the secondary colour (`SuggestionRow.tsx:135-143`).
fn row_labels(theme: &Theme, title: &str, accessory: Option<String>) -> El {
    let labels = row().grow(1.0).shrink().min_w(0.0).items_center().child(
        Text::new(title)
            .size(TypeSize::Title)
            .color(theme.roles.text_primary)
            .build_fading()
            .min_w(0.0),
    );
    match accessory {
        Some(accessory) => labels.child(
            Text::new(format!(" — {accessory}"))
                .size(TypeSize::Title)
                .color(theme.roles.text_secondary)
                .build_fading()
                .shrink()
                .min_w(0.0),
        ),
        None => labels,
    }
}

/// The end of a row (`SuggestionRow.tsx:145-148`): the hint, and the remove button of a history page, shown on
/// the selected row and under the pointer, where it replaces the hint.
fn row_end<S: 'static>(
    theme: &Theme,
    mut line: El,
    s: &Suggestion,
    selected: bool,
    trailing: Option<&str>,
    actions: &RowActions<S>,
) -> El {
    let removable = is_removable(Some(s));
    if let Some(hint) = hint(s, trailing).filter(|_| !(removable && selected)) {
        let text = Text::new(hint)
            .size(TypeSize::Small)
            .tone(|roles| roles.text_tertiary)
            .build();
        line = line.child(if removable {
            text.group_opacity(1.0, 0.0)
        } else {
            text
        });
    }
    let Suggestion::Page { url, .. } = s else {
        return line;
    };
    if !removable {
        return line;
    }
    let url = url.clone();
    let remove = actions.remove.clone();
    let button = IconButton::new("xmark")
        .size(IconSize::S)
        .color(theme.roles.text_secondary)
        .tooltip("Remove from History")
        .build(
            theme,
            &Lit::new(false),
            move |state: &mut S, _| remove(state, &url),
            None,
        )
        .hover_alone();
    line.child(if selected {
        button
    } else {
        button.group_opacity(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_core::search::provider_rows::ProviderSuggestion;

    fn page(title: &str, tab: Option<&str>, visited: bool) -> Suggestion {
        Suggestion::Page {
            url: "https://github.com/i098/ria".into(),
            title: title.into(),
            favicon: None,
            tab_id: tab.map(str::to_owned),
            bookmarked: false,
            visited,
        }
    }

    #[test]
    fn labels_follow_the_kind() {
        assert_eq!(
            labels(&page("Ria", None, true)),
            ("Ria".into(), Some("github.com/i098/ria".into()))
        );
        assert_eq!(
            labels(&page("", None, true)),
            ("github.com/i098/ria".into(), None)
        );
        assert_eq!(
            labels(&page("", Some("t1"), true)),
            ("github.com/i098/ria".into(), Some("Switch to Tab".into()))
        );
        let bang = Suggestion::Search {
            query: "rust".into(),
            url: String::new(),
            engine: "DuckDuckGo".into(),
            suggested: false,
            bang: true,
        };
        assert_eq!(labels(&bang).0, "Search DuckDuckGo for rust");
        let calc = Suggestion::Calc {
            expression: "2+2".into(),
            value: "4".into(),
            url: String::new(),
        };
        assert_eq!(labels(&calc), ("4".into(), Some("2+2".into())));
        let ext = Suggestion::Extension {
            id: "x".into(),
            title: "Dark Reader".into(),
            icon: None,
            open: ExtensionOpen::Options,
        };
        assert_eq!(labels(&ext).1.as_deref(), Some("Extension Options"));
        let provider = Suggestion::Provider(ProviderSuggestion {
            provider_id: "p".into(),
            provider: "Linear".into(),
            title: "Bug 12".into(),
            url: "https://www.linear.app/issue/12".into(),
            icon: None,
            subtitle: Some("Open".into()),
        });
        assert_eq!(labels(&provider).1.as_deref(), Some("linear.app · Open"));
        assert_eq!(hint(&provider, None).as_deref(), Some("Linear"));
        assert_eq!(hint(&provider, Some("Tab")).as_deref(), Some("Tab"));
    }

    #[test]
    fn only_a_visited_page_without_a_tab_is_removable() {
        assert!(is_removable(Some(&page("Ria", None, true))));
        assert!(!is_removable(Some(&page("Ria", Some("t1"), true))));
        assert!(!is_removable(Some(&page("Ria", None, false))));
        assert!(!is_removable(None));
    }
}
