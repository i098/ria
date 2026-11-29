// Ported from ardia apps/browser/src/components/import/steps/DoneStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The done step: the success mark and summary, or the failed kinds; the left-behind notes, the search engine line,
//! the found extensions, the Arc folder restore, and the footer.
//!
//! Changes from Ardia:
//! - The Arc folder holders (`allArcHolders`) and the onboarding window come from the fixture of [`super`]; the
//!   restore, engine and store buttons are its transitions.

use rune::{Align, El, col, el, row};

use super::extension_listing::{self, centered, opened_line, store_title};
use super::progress_step::success_in;
use super::{
    BackTo, arc_folder_holders, back_to, onboarding, open_found_extensions, restore_arc_folders,
    take_offered_engine,
};
use crate::import::window::model::{self, APP, ImportFixture, KINDS};
use crate::import::window::parts::{spacer, title};
use crate::import::window::tokens::{import_layout, import_type};
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::browser::plural;
use ria_state::import::{EngineNotice, ImportCounts, ImportFailure, ImportStep};

/// `summaryOf` (DoneStep.tsx:17-30): each count above zero, in Ardia's order.
pub fn summary_of(counts: &ImportCounts) -> Vec<String> {
    let n = |v: &ria_state::kernel::Number| v.0 as usize;
    [
        (n(&counts.bookmarks), "bookmark"),
        (n(&counts.history), "history item"),
        (n(&counts.passwords), "password"),
        (n(&counts.cookies), "cookie"),
        (n(&counts.addresses), ""),
        (n(&counts.cards), "card"),
        (n(&counts.tabs), "tab"),
        (n(&counts.rules), "Air Traffic Control rule"),
        (n(&counts.archived), "archived tab"),
        (n(&counts.settings), "setting"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, word)| match word {
        "" => format!(
            "{count} {}",
            if count == 1 { "address" } else { "addresses" }
        ),
        _ => plural(count, word),
    })
    .collect()
}

/// The line of one failed kind (DoneStep.tsx:118-122).
pub fn failure_line(f: &ImportFailure) -> String {
    let id = f.kind.as_str().unwrap_or_default();
    let title = KINDS
        .iter()
        .find(|k| k.kind.id() == id)
        .map_or(id, |k| k.title);
    if f.profiles.is_empty() {
        format!("{title} import failed")
    } else {
        format!(
            "{title} import failed for profiles {}",
            f.profiles.join(", ")
        )
    }
}

/// The search engine line (DoneStep.tsx:79): kept, or now in use.
pub fn engine_line(notice: &EngineNotice, from: &str) -> String {
    if notice.offered {
        format!(
            "{from} searches with {}. {APP} kept the search engine you chose.",
            notice.name
        )
    } else {
        format!(
            "Search uses {} now, as in {from}. You can change it in Settings › Profiles.",
            notice.name
        )
    }
}

/// `ExtensionList` (DoneStep.tsx:32-62): the grouped listing, or the brief list with its store button.
fn extension_list<S: 'static>(flow: &ImportFixture) -> Option<El> {
    let ImportStep::Done { extensions, .. } = &flow.step else {
        return None;
    };
    let source = flow
        .source
        .as_ref()
        .map_or("Your browser", |s| s.name.as_str());
    if let Some(listing) = &extensions.listing {
        return Some(extension_listing::view::<S>(listing, source, onboarding()));
    }
    let names: Vec<String> = extensions
        .list
        .iter()
        .filter_map(|e| e.get("name").and_then(|n| n.as_str()).map(str::to_owned))
        .collect();
    if names.is_empty() {
        return None;
    }
    let theme = use_theme();
    Some(
        col()
            .w_full()
            .mt(space::XL)
            .gap(space::M)
            .child(centered(
                format!(
                    "{source} has {} from the Chrome Web Store. Add the ones you want there:",
                    plural(names.len(), "extension")
                ),
                TypeSize::Small,
                true,
            ))
            .child(
                Text::new(names.join(", "))
                    .size(TypeSize::Small)
                    .lines(3)
                    .build()
                    .w_full()
                    .align(Align::Center),
            )
            .child(if extensions.opened {
                centered(
                    opened_line(names.len(), onboarding()),
                    TypeSize::Small,
                    true,
                )
            } else {
                row().w_full().justify_center().child(
                    Push::new(store_title(names.len()))
                        .build(&theme, |_: &mut S| open_found_extensions()),
                )
            }),
    )
}

/// `LeftBehind` (DoneStep.tsx:64-71).
fn left_behind(notes: &[String], failed: bool) -> Option<El> {
    (!notes.is_empty()).then(|| {
        let line = Text::new(notes.join(" "))
            .size(TypeSize::Caption)
            .tone(|r| r.text_secondary)
            .line_height(import_type::small_line())
            .build()
            .w_full()
            .mt(space::ML);
        if failed {
            line
        } else {
            line.align(Align::Center)
        }
    })
}

/// `SearchEngineLine` (DoneStep.tsx:73-87).
fn search_engine_line<S: 'static>(flow: &ImportFixture, failed: bool) -> Option<El> {
    let ImportStep::Done {
        search_engine: Some(notice),
        ..
    } = &flow.step
    else {
        return None;
    };
    let theme = use_theme();
    let from = flow
        .source
        .as_ref()
        .map_or("Your other browser", |s| s.name.as_str());
    let line = Text::new(engine_line(notice, from))
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .build()
        .w_full();
    let block = col()
        .w_full()
        .gap(space::M)
        .child(if failed {
            line
        } else {
            line.align(Align::Center)
        })
        .children(notice.offered.then(|| {
            Push::new(format!("Use {} for Search", notice.name))
                .build(&theme, |_: &mut S| take_offered_engine())
        }));
    Some(if failed {
        block.mt(space::S)
    } else {
        block.items_center()
    })
}

/// `RestoreArcFolders` (DoneStep.tsx:89-103): shown while a profile holds imported Arc folders.
fn restore_arc_folders_button<S: 'static>() -> Option<El> {
    (!arc_folder_holders().is_empty()).then(|| {
        Push::new("Restore Arc Folders as Groups")
            .build(&use_theme(), |_: &mut S| restore_arc_folders())
    })
}

/// `SuccessMark` (DoneStep.tsx:159-170): the check springs from 0.4 to full size.
fn success_mark() -> El {
    let theme = use_theme();
    el().key("import-success-mark")
        .size(60.0, 60.0)
        .center()
        .child(symbol(
            "checkmark.circle.fill",
            46.0,
            WeightName::Regular,
            theme.success,
        ))
        .sequence(success_in())
}

/// `DoneBody` (DoneStep.tsx:105-146).
pub fn body<S: 'static>(flow: &ImportFixture) -> El {
    let ImportStep::Done {
        counts,
        failures,
        notes,
        ..
    } = &flow.step
    else {
        return col();
    };
    let summary = summary_of(counts);
    if !failures.is_empty() {
        return col()
            .w_full()
            .child(title(
                if summary.is_empty() {
                    "Import failed"
                } else {
                    "Partially imported"
                },
                Some("Only some of your data imported. Please try again!"),
                false,
            ))
            .child(
                Text::new("Some import steps failed:")
                    .weight(WeightName::Semibold)
                    .build()
                    .mb(space::S),
            )
            .children(failures.iter().map(|f| {
                Text::new(failure_line(f))
                    .tone(|r| r.text_secondary)
                    .build()
                    .mb(space::XS)
            }))
            .children((!summary.is_empty()).then(|| {
                Text::new(format!("Imported {}.", summary.join(", ")))
                    .size(TypeSize::Small)
                    .tone(|r| r.text_secondary)
                    .build()
                    .mt(space::L)
            }))
            .children(search_engine_line::<S>(flow, true))
            .children(left_behind(notes, true))
            .children(extension_list::<S>(flow))
            .child(
                Text::new("You can retry the import later from the app menu.")
                    .size(TypeSize::Small)
                    .tone(|r| r.text_tertiary)
                    .build()
                    .mt(space::L),
            );
    }
    let theme = use_theme();
    let mut done = import_type::done();
    done.weight = crate::ui::theme::look::weight(WeightName::Semibold);
    col()
        .w_full()
        .items_center()
        .mt(import_layout::DONE_TOP)
        .gap(space::L)
        .child(success_mark())
        .child(
            rune::text("You're all set")
                .font(done)
                .color(theme.text_primary),
        )
        .child(centered(
            if summary.is_empty() {
                "There was nothing new to import.".to_owned()
            } else {
                format!("Imported {}.", summary.join(", "))
            },
            TypeSize::Body,
            true,
        ))
        .children(search_engine_line::<S>(flow, false))
        .children(left_behind(notes, false))
        .children(extension_list::<S>(flow))
        .children(restore_arc_folders_button::<S>())
}

/// `DoneFooter` (DoneStep.tsx:148-157).
pub fn footer<S: 'static>(flow: &ImportFixture) -> El {
    let theme = use_theme();
    let failed = matches!(&flow.step, ImportStep::Done { failures, .. } if !failures.is_empty());
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(spacer())
        .children(
            failed
                .then(|| Push::new("Try Again").build(&theme, |_: &mut S| back_to(BackTo::Choose))),
        )
        .child(
            Push::new(if failed {
                "Continue"
            } else {
                "Finish importing"
            })
            .kind(PushKind::Primary)
            .build(&theme, |_: &mut S| model::close_import()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ria_state::kernel::Number;

    #[test]
    fn the_summary_and_failure_lines_follow_ardia() {
        let counts = ImportCounts {
            bookmarks: Number(1.0),
            addresses: Number(2.0),
            tabs: Number(12.0),
            ..ImportCounts::default()
        };
        assert_eq!(
            summary_of(&counts),
            ["1 bookmark", "2 addresses", "12 tabs"]
        );
        assert!(summary_of(&ImportCounts::default()).is_empty());
        let failure = super::super::failure("passwords", &["Work"]);
        assert_eq!(
            failure_line(&failure),
            "Passwords import failed for profiles Work"
        );
        assert_eq!(
            failure_line(&super::super::failure("history", &[])),
            "History import failed"
        );
    }
}
