// Ported from ardia apps/browser/src/components/settings/panes/HiddenElementsSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `HiddenElementsSection`: the elements hidden with View › Hide Element…, by host, for one profile.
//!
//! Changes from Ardia:
//! - The elements are read from the source each frame, so the reload on a profile or `changes` switch
//!   (HiddenElementsSection.tsx:17-25) is the next view.
//! - The chosen profile lives in [`super::FilterListsUi::profile`]; `currentEngineProfile` is the profile id itself,
//!   as Ria has no private windows yet.

use std::collections::BTreeMap;

use ria_state::site::HiddenElement;
use rune::El;

use super::FilterListsUi;
use super::placeholder::{hidden_element_title, with_hidden};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::settings::form::placeholder::placeholder_profiles;
use crate::settings::form::{Row, SectionHeader, group, profile_picker, use_settings_profile};
use crate::ui::controls::Push;
use crate::ui::theme::use_theme;

/// `SHOWN_TITLES` (HiddenElementsSection.tsx:9).
const SHOWN_TITLES: usize = 3;

/// The description of a host's row (HiddenElementsSection.tsx:41-48): the count, then the first titles.
fn host_description(list: &[HiddenElement]) -> String {
    let titles: Vec<String> = list
        .iter()
        .take(SHOWN_TITLES)
        .map(|e| hidden_element_title(&e.selector))
        .collect();
    let more = list.len() - titles.len();
    format!(
        "{} element{}: {}{}",
        list.len(),
        if list.len() == 1 { "" } else { "s" },
        titles.join(", "),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    )
}

/// `HiddenElementsSection` (HiddenElementsSection.tsx:11-58).
pub fn hidden_elements_section<S: Host>(ui: &FilterListsUi) -> Vec<El> {
    let selected = use_settings_profile(ui.profile.as_deref());
    let several_profiles = placeholder_profiles().len() > 1;
    let mut by_host: BTreeMap<String, Vec<HiddenElement>> = BTreeMap::new();
    for e in with_hidden(|h| h.elements(&selected)) {
        by_host.entry(e.host.clone()).or_default().push(e);
    }
    if by_host.is_empty() && !several_profiles {
        return Vec::new();
    }
    let description = if by_host.is_empty() {
        "Nothing hidden in this profile."
    } else {
        "Hidden with View › Hide Element… (⇧⌘H). They stay hidden on every visit, subdomains included."
    };
    let mut header = SectionHeader::new()
        .title("Hidden elements")
        .description(description);
    if let Some(picker) = profile_picker::<S>("filter-lists-profile", &selected, |s, id| {
        s.ui_mut().filter_lists.profile = Some(id.to_owned());
    }) {
        header = header.action(picker);
    }
    let theme = use_theme();
    let icons = PlaceholderFavicons::themed(theme.roles.dark);
    let rows = by_host.into_iter().map(|(host, list)| {
        let icon = favicon(&*icons, &FaviconProps::new(format!("https://{host}")));
        let description = host_description(&list);
        let profile = selected.clone();
        let show = Push::new("Show Again").build(&theme, move |_: &mut S| {
            with_hidden(|h| h.restore(&profile, &list));
        });
        Row::<S>::new()
            .icon(icon)
            .title(host)
            .description(description)
            .child(show)
            .build()
    });
    header
        .build::<S>()
        .into_iter()
        .chain(group(None, rows))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(selector: &str) -> HiddenElement {
        HiddenElement {
            selector: selector.to_owned(),
            ..HiddenElement::default()
        }
    }

    #[test]
    fn a_host_lists_three_titles_and_counts_the_rest() {
        assert_eq!(host_description(&[element("div.a")]), "1 element: div.a");
        let five: Vec<_> = ["a", "b", "c", "d", "e"].map(element).into();
        assert_eq!(host_description(&five), "5 elements: a, b, c and 2 more");
    }
}
