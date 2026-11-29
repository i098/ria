// Ported from ardia apps/browser/src/components/omnibox/extensions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The extensions of a window as rows of the bar: an extension with a toolbar action or an options page.
//!
//! Changes from Ardia:
//! - Ria has no extension store yet, so [`BarExtension`] holds the fields of `InstalledExtension` that the bar
//!   reads, and a [`super::suggestions::SuggestSource`] gives them. `ria_state::extensions` gives them later.

use ria_core::search::extension_rows::ExtensionCandidate;

/// The fields of an installed extension that the bar reads (`state/extensions/store.ts` `InstalledExtension`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarExtension {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub action_icon: Option<String>,
    /// `hasAction`; `None` counts as an action, as `hasAction !== false` does.
    pub has_action: Option<bool>,
    pub options_url: Option<String>,
}

/// `candidateOf` (`extensions.ts:5-11`).
fn candidate_of(x: &BarExtension) -> ExtensionCandidate {
    let some = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
    ExtensionCandidate {
        id: x.id.clone(),
        title: x.name.clone(),
        icon: some(&x.action_icon).or_else(|| some(&x.icon)),
        action: x.has_action != Some(false),
        options: some(&x.options_url).is_some(),
    }
}

/// `useBarExtensions` (`extensions.ts:13-16`): the extensions that open from the bar.
pub fn bar_extensions(list: &[BarExtension]) -> Vec<ExtensionCandidate> {
    list.iter()
        .map(candidate_of)
        .filter(|x| x.action || x.options)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_without_action_or_options_is_left_out() {
        let list = [
            BarExtension {
                id: "a".into(),
                name: "A".into(),
                icon: Some("a.png".into()),
                action_icon: Some(String::new()),
                ..BarExtension::default()
            },
            BarExtension {
                id: "b".into(),
                has_action: Some(false),
                ..BarExtension::default()
            },
            BarExtension {
                id: "c".into(),
                has_action: Some(false),
                options_url: Some("chrome-extension://c/o.html".into()),
                ..BarExtension::default()
            },
        ];
        let rows = bar_extensions(&list);
        assert_eq!(
            rows.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(rows[0].icon.as_deref(), Some("a.png"));
        assert!(rows[1].options && !rows[1].action);
    }
}
