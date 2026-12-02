// Ported from ardia apps/browser/src/components/import/steps/ExtensionListing.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The grouped extension list of the done step: the extensions of each destination profile, with their source notes,
//! selectable ids and store buttons, the bulk store button, and the left-out notes.
//!
//! Changes from Ardia:
//! - `leftOutText`, `listedCount` and `sourceNotes` (`state/import/extensionListing.ts:57-79`) are here, because
//!   that folder is not ported yet.
//! - The store buttons are the fixture transitions of [`super`]: they open no store page.

use rune::{Align, El, col, row};

use super::{open_listed_extensions, open_store_page};
use crate::import::window::model::APP;
use crate::ui::controls::{Lit, Push, TextButton, TextLook};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::browser::plural;
use ria_state::import::{ExtensionListing, ExtensionTarget, LeftOutExtension, ListedExtension};

/// `listedCount` (extensionListing.ts:57).
pub fn listed_count(listing: &ExtensionListing) -> usize {
    listing.targets.iter().map(|t| t.extensions.len()).sum()
}

/// `LEFT_OUT_WORDS` (extensionListing.ts:65-72), with `APP` for Ardia.
fn left_out_words(reason: &str) -> String {
    match reason {
        "installed" => format!("already in {APP}"),
        "manifestV2" => "uses Manifest V2, which Chrome no longer runs".to_owned(),
        "unpacked" => "loaded unpacked in developer mode".to_owned(),
        "policy" => "installed by your organization's policy".to_owned(),
        "external" => "added by another app".to_owned(),
        _ => "not from the Chrome Web Store".to_owned(),
    }
}

/// `leftOutText` (extensionListing.ts:74).
pub fn left_out_text(e: &LeftOutExtension) -> String {
    format!(
        "{} ({})",
        e.name,
        left_out_words(e.reason.as_str().unwrap_or_default())
    )
}

/// `sourceNotes` (extensionListing.ts:76-79).
pub fn source_notes(e: &ListedExtension, source_name: &str) -> String {
    let notes: Vec<&str> = [(e.off_in_source, "off"), (e.pinned_in_source, "pinned")]
        .into_iter()
        .filter_map(|(on, word)| on.then_some(word))
        .collect();
    if notes.is_empty() {
        String::new()
    } else {
        format!("{} in {source_name}", notes.join(" and "))
    }
}

/// The opened line (ExtensionListing.tsx:51-54, DoneStep.tsx:47-49): one page or several, and the setup words while
/// onboarding.
pub fn opened_line(count: usize, onboarding: bool) -> String {
    format!(
        "{} open in your sidebar{}. Click Add to {APP} on each one you want.",
        if count == 1 {
            "Its page is"
        } else {
            "Their pages are"
        },
        if onboarding {
            ", ready when you finish setting up"
        } else {
            ""
        }
    )
}

/// The bulk store button title (ExtensionListing.tsx:56, DoneStep.tsx:53).
pub fn store_title(count: usize) -> String {
    if count == 1 {
        "Open in Chrome Web Store".to_owned()
    } else {
        format!("Open {count} in Chrome Web Store")
    }
}

pub(super) fn centered(content: String, size: TypeSize, secondary: bool) -> El {
    let t = Text::new(content).size(size);
    let t = if secondary {
        t.tone(|r| r.text_secondary)
    } else {
        t
    };
    t.build().w_full().align(Align::Center)
}

/// `TargetList` (ExtensionListing.tsx:11-32).
fn target_list<S: 'static>(target: &ExtensionTarget, source_name: &str) -> El {
    let theme = use_theme();
    let name = if target.profile_name.is_empty() {
        "this profile"
    } else {
        target.profile_name.as_str()
    };
    col()
        .w_full()
        .gap(space::XS)
        .child(
            Text::new(format!("For {name}:"))
                .size(TypeSize::Small)
                .weight(WeightName::Semibold)
                .build(),
        )
        .children(target.extensions.iter().map(|e| {
            let notes = source_notes(e, source_name);
            let label = if notes.is_empty() {
                e.name.clone()
            } else {
                format!("{} ({notes})", e.name)
            };
            let (profile, url) = (target.profile_id.clone(), e.web_store_url.clone());
            row()
                .key(format!("import-ext-{}-{}", target.profile_id, e.id))
                .w_full()
                .items_center()
                .gap(space::S)
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .child(
                            Text::new(label)
                                .size(TypeSize::Small)
                                .build()
                                .selectable(true),
                        )
                        .child(
                            Text::new(e.id.clone())
                                .size(TypeSize::Caption)
                                .tone(|r| r.text_secondary)
                                .build()
                                .selectable(true),
                        ),
                )
                .child(TextButton::new("Store Page").look(TextLook::Link).build(
                    &theme,
                    &Lit::new(false),
                    move |_: &mut S| open_store_page(&profile, &url),
                ))
        }))
}

/// `ExtensionListingView` (ExtensionListing.tsx:34-73).
pub fn view<S: 'static>(listing: &ExtensionListing, source_name: &str, onboarding: bool) -> El {
    let theme = use_theme();
    let total = listed_count(listing);
    let (already, skipped): (Vec<&LeftOutExtension>, Vec<&LeftOutExtension>) = listing
        .left_out
        .iter()
        .partition(|e| e.reason.as_str() == Some("installed"));
    let mut list = col().w_full().mt(space::XL).gap(space::M);
    if total > 0 {
        let (one, pages) = if total == 1 {
            ("it", ("its", "page"))
        } else {
            ("them", ("their", "pages"))
        };
        list = list
            .child(centered(
                format!(
                    "{source_name} has {} from the Chrome Web Store, named as {source_name} lists {one}. Add the ones you want from {} store {}:",
                    plural(total, "extension"),
                    pages.0,
                    pages.1
                ),
                TypeSize::Small,
                true,
            ))
            .children(listing.targets.iter().map(|t| target_list::<S>(t, source_name)))
            .child(if listing.store_opened {
                centered(opened_line(total, onboarding), TypeSize::Small, true)
            } else {
                row().w_full().justify_center().child(
                    Push::new(store_title(total))
                        .build(&theme, |_: &mut S| open_listed_extensions()),
                )
            });
    }
    list.children((!already.is_empty()).then(|| {
        centered(
            format!(
                "Already in {APP}: {}.",
                already
                    .iter()
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            TypeSize::Caption,
            true,
        )
    }))
    .children((!skipped.is_empty()).then(|| {
        centered(
            format!(
                "Can't be added from the Chrome Web Store: {}.",
                skipped
                    .iter()
                    .copied()
                    .map(left_out_text)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            TypeSize::Caption,
            true,
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_counts_and_titles_follow_ardia() {
        let e = ListedExtension {
            off_in_source: true,
            pinned_in_source: true,
            ..ListedExtension::default()
        };
        assert_eq!(source_notes(&e, "Chrome"), "off and pinned in Chrome");
        assert_eq!(source_notes(&ListedExtension::default(), "Chrome"), "");
        assert_eq!(store_title(1), "Open in Chrome Web Store");
        assert_eq!(store_title(3), "Open 3 in Chrome Web Store");
        assert_eq!(
            opened_line(2, true),
            "Their pages are open in your sidebar, ready when you finish setting up. Click Add to Ria on each one you want."
        );
    }
}
