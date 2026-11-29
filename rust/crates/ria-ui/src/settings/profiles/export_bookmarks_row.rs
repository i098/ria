// Ported from ardia apps/browser/src/components/settings/panes/ExportBookmarksRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The "Export bookmarks" row of the Profiles pane.
//!
//! Changes from Ardia: the export runs at once on the placeholder, so `busy` is set and cleared in one press. The
//! status lives in [`super::ProfilesUi`] with the profile it belongs to, as Ardia keys the row by profile.

use rune::El;

use super::ProfilesUi;
use super::placeholder::export_bookmarks;
use crate::host::Host;
use crate::settings::form::Row;
use crate::settings::index::SettingId;
use crate::ui::controls::Push;
use crate::ui::theme::use_theme;

/// The status after a save to `path` (ExportBookmarksRow.tsx:14-16): the file and its folder.
fn saved_status(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let file = parts.last().copied().unwrap_or(path);
    let folder = parts.len().checked_sub(2).map_or("", |i| parts[i]);
    format!("Saved “{file}” to “{folder}”.")
}

/// `run` (ExportBookmarksRow.tsx:9-23).
fn run<S: Host>(s: &mut S, profile_id: &str) {
    let ui = &mut s.ui_mut().profiles_pane;
    ui.export_busy = true;
    ui.export = Some((profile_id.to_owned(), String::new()));
    let status = match export_bookmarks(profile_id) {
        Ok(Some(path)) => saved_status(&path),
        Ok(None) => String::new(),
        Err(error) => format!("Couldn't export: {error}"),
    };
    ui.export = Some((profile_id.to_owned(), status));
    ui.export_busy = false;
}

/// `ExportBookmarksRow` (ExportBookmarksRow.tsx:6-29). Nothing when the search hides its anchor.
pub fn export_bookmarks_row<S: Host>(ui: &ProfilesUi, profile_id: &str) -> Option<El> {
    let id = profile_id.to_owned();
    let mut row = Row::<S>::new()
        .anchor(SettingId::ProfilesExportBookmarks)
        .child(
            Push::new("Export…")
                .disabled(ui.export_busy)
                .build(&use_theme(), move |s: &mut S| run(s, &id)),
        );
    if let Some((_, status)) = ui
        .export
        .as_ref()
        .filter(|(id, status)| id == profile_id && !status.is_empty())
    {
        row = row.description(status.clone());
    }
    row.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_names_the_file_and_its_folder() {
        assert_eq!(
            saved_status("/Users/you/Downloads/Work Bookmarks.html"),
            "Saved “Work Bookmarks.html” to “Downloads”."
        );
        assert_eq!(
            saved_status(r"C:\Exports\b.html"),
            "Saved “b.html” to “Exports”."
        );
        assert_eq!(saved_status("b.html"), "Saved “b.html” to “”.");
    }
}
