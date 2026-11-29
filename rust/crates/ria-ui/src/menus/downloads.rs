// Ported from ardia apps/browser/src/state/downloads/downloadMenu.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The menu of a download row (`downloadMenu.ts`): its first rows follow the download's state.
//!
//! Changes from Ardia:
//! - The platform words are the macOS ones: Finder and Trash.
//! - Open When Done changes the fixture; the other rows say what they would do.

use super::source::{ContextMenuSource, DownloadState, MenuDownload, MenuItem, sections};

/// `downloadMenuItems` (`downloadMenu.ts:5-31`).
pub fn download_menu_items(d: &MenuDownload) -> Vec<MenuItem> {
    let downloading = matches!(d.state, DownloadState::Active | DownloadState::Paused);
    let exists = d.state == DownloadState::Done;
    let lead = match d.state {
        DownloadState::Held => vec![
            MenuItem::new("keep", "Keep").symbol("checkmark.circle"),
            MenuItem::new("cancel", "Discard").symbol("xmark.circle"),
        ],
        DownloadState::Active | DownloadState::Paused => vec![
            MenuItem::new("whenDone", "Open When Done").checked(d.opens_when_done),
            if d.state == DownloadState::Paused {
                MenuItem::new("resume", "Resume").symbol("play")
            } else {
                MenuItem::new("pause", "Pause").symbol("pause")
            },
            MenuItem::new("cancel", "Cancel").symbol("xmark.circle"),
        ],
        DownloadState::Done | DownloadState::Missing => vec![
            MenuItem::new("open", "Open")
                .symbol("arrow.up.forward.app")
                .enabled(exists),
            MenuItem::new("reveal", "Show in Finder")
                .symbol("folder")
                .enabled(exists),
        ],
    };
    let mut tail = vec![
        MenuItem::new("remove", "Remove from List")
            .symbol("minus.circle")
            .enabled(!downloading),
    ];
    if exists {
        tail.push(MenuItem::new("trash", "Move to Trash").symbol("trash"));
    }
    sections(vec![
        lead,
        vec![
            MenuItem::new("copy", "Copy Link").symbol("link"),
            MenuItem::new("page", "Show All Downloads").symbol("arrow.down.circle"),
        ],
        tail,
    ])
}

/// `downloadMenu` (`downloadMenu.ts:33-49`) on the fixture.
pub fn run(s: &mut ContextMenuSource, id: &str, choice: &str) -> String {
    let Some(d) = s.downloads.iter_mut().find(|d| d.id == id) else {
        return String::new();
    };
    match choice {
        "whenDone" => d.opens_when_done = !d.opens_when_done,
        "pause" => d.state = DownloadState::Paused,
        "resume" => d.state = DownloadState::Active,
        _ => {}
    }
    format!("Download menu: {choice} on “{}”", d.name)
}

#[cfg(test)]
mod tests {
    use super::super::source::context_menus_fixture;
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&str> {
        items
            .iter()
            .filter(|i| !i.separator)
            .map(|i| i.id.as_str())
            .collect()
    }

    #[test]
    fn each_state_has_its_lead_rows() {
        let s = context_menus_fixture();
        let by = |id: &str| download_menu_items(s.downloads.iter().find(|d| d.id == id).unwrap());
        assert_eq!(ids(&by("d-held"))[..2], ["keep", "cancel"]);
        assert_eq!(ids(&by("d-active"))[..3], ["whenDone", "pause", "cancel"]);
        assert_eq!(ids(&by("d-paused"))[1], "resume");
        assert!(
            by("d-active")
                .iter()
                .any(|i| i.id == "remove" && !i.enabled)
        );
        assert!(by("d-done").iter().any(|i| i.id == "trash"));
        let missing = by("d-missing");
        assert!(missing.iter().any(|i| i.id == "open" && !i.enabled));
        assert!(!missing.iter().any(|i| i.id == "trash"));
    }

    #[test]
    fn pause_and_open_when_done_change_the_row() {
        let mut s = context_menus_fixture();
        run(&mut s, "d-active", "pause");
        run(&mut s, "d-active", "whenDone");
        let d = s.downloads.iter().find(|d| d.id == "d-active").unwrap();
        assert_eq!((d.state, d.opens_when_done), (DownloadState::Paused, false));
    }
}
