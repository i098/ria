// Ported from ardia apps/browser/src/components/import/steps/ChooseStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The choose step: the detected browsers, what to import from the chosen one, and its footer.
//!
//! Changes from Ardia:
//! - The step reads the placeholder flow of `window::model`; its actions are the fixture transitions of
//!   [`super`].
//! - "Bookmarks HTML File…" opens the system file dialog, as `importBookmarksHtml` does; the fixture reads no file.

use rune::{El, FileDialogOptions, col, row};

use super::rows::browser_row;
use super::{continue_import, import_bookmarks_html, imports_by_spaces, toggle_kind};
use crate::import::window::model::{self, ImportFixture, ImportKind, KINDS, dia_tabs_note};
use crate::import::window::parts::{
    error_text, note, section_header, spacer, target_picker, title,
};
use crate::import::window::tokens::import_type;
use crate::ui::controls::{Checkbox, Push, PushKind};
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::ImportStep;
use ria_state::shared::platform_terms::PLATFORM_TERMS;

/// `HIDDEN_KINDS` (ChooseStep.tsx:13).
const HIDDEN_KINDS: [ImportKind; 2] = [ImportKind::Spaces, ImportKind::PinnedTabs];

/// The kinds the step offers, with their labels (ChooseStep.tsx:20-22, :41-45). None while the source needs access
/// or an export.
pub fn shown_kinds(flow: &ImportFixture) -> Vec<(ImportKind, &'static str)> {
    let Some(source) = &flow.source else {
        return Vec::new();
    };
    if source.requires_export || source.needs_full_disk_access {
        return Vec::new();
    }
    let by_spaces = imports_by_spaces(Some(source));
    let dia_tabs = source.asks_app_for_tabs || source.profiles.iter().any(|p| p.dia_sidebar);
    KINDS
        .iter()
        .filter(|k| {
            source
                .profiles
                .iter()
                .any(|p| p.available.contains(&k.kind))
                && (!HIDDEN_KINDS.contains(&k.kind)
                    || (dia_tabs && k.kind == ImportKind::PinnedTabs))
        })
        .map(|k| {
            let label = match k.kind {
                ImportKind::Tabs if by_spaces => "Spaces and tabs",
                ImportKind::Tabs if dia_tabs => "Open tabs",
                ImportKind::Favorites if source.sidebar == Some("zen") => "Essentials",
                _ => k.title,
            };
            (k.kind, label)
        })
        .collect()
}

/// `ChooseBody` (ChooseStep.tsx:15-55).
pub fn body<S: 'static>(flow: &ImportFixture) -> El {
    let theme = use_theme();
    let error = match &flow.step {
        ImportStep::Choose { error } => error.clone(),
        _ => None,
    };
    let mut page = col().w_full().child(title(
        "Import from Another Browser",
        Some(
            "Import once and stay in your flow. Your tabs, passwords, bookmarks and history come with you, and you stay signed in.",
        ),
        false,
    ));
    page = if flow.browsers.is_empty() {
        page.child(note(&format!(
            "No other browsers with data to import were found on this {}.",
            PLATFORM_TERMS.computer
        )))
    } else {
        let chosen = flow.source.as_ref().map(|s| s.id.as_str());
        page.child(
            col()
                .w_full()
                .gap(space::S)
                .children(flow.browsers.iter().map(|b| {
                    browser_row::<S>(b, chosen == Some(b.id.as_str()), |id| {
                        model::choose_source(id);
                    })
                })),
        )
    };
    let shown = shown_kinds(flow);
    if let Some(source) = flow
        .source
        .as_ref()
        .filter(|s| !s.requires_export && !s.needs_full_disk_access)
    {
        let dia_tabs = source.asks_app_for_tabs || source.profiles.iter().any(|p| p.dia_sidebar);
        let checks = row()
            .w_full()
            .flex_wrap()
            .gap(space::XL)
            .children(shown.into_iter().map(|(kind, label)| {
                Checkbox::new(flow.kinds.contains(&kind))
                    .label(label)
                    .build(
                        &theme,
                        Some(move |_: &mut S, on: bool, _| toggle_kind(kind, on)),
                    )
                    .key(format!("import-kind-{}", kind.id()))
            }));
        page = page
            .child(section_header("What to import"))
            .child(checks)
            .children(dia_tabs.then(|| {
                Text::new(dia_tabs_note(&source.profiles))
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .line_height(import_type::small_line())
                    .build()
                    .mt(space::ML)
            }));
    }
    page.children(error.as_deref().map(error_text))
}

/// Whether Continue takes a press (ChooseStep.tsx:69): a source, and a kind unless the source needs access or an
/// export.
pub fn can_continue(flow: &ImportFixture) -> bool {
    flow.source
        .as_ref()
        .is_some_and(|s| s.requires_export || s.needs_full_disk_access || !flow.kinds.is_empty())
}

/// `ChooseFooter` (ChooseStep.tsx:59-71).
pub fn footer<S: 'static>(flow: &ImportFixture) -> El {
    let theme = use_theme();
    let html = Push::new("Bookmarks HTML File…")
        .build(&theme, |_: &mut S| {})
        .on_press_tx(|_: &mut S, tx| {
            let options = FileDialogOptions {
                title: "Import Bookmarks HTML File".into(),
                ..Default::default()
            }
            .filter("Bookmarks HTML", &["html", "htm"]);
            tx.open_file(options, |_: &mut S, answer, _| {
                if let Ok(Some(path)) = answer {
                    import_bookmarks_html(&path.to_string_lossy());
                }
            });
        });
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(html)
        .child(spacer())
        .child(target_picker::<S>(flow.target, &flow.profiles))
        .child(Push::new("Cancel").build(&theme, |_: &mut S| model::close_import()))
        .child(
            Push::new("Continue")
                .kind(PushKind::Primary)
                .disabled(!can_continue(flow))
                .build(&theme, |_: &mut S| continue_import()),
        )
}
