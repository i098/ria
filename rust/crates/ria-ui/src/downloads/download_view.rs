// Ported from ardia apps/browser/src/components/downloads/useDownloadView.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! What a row shows of a download: [`DownloadView`], its status line (`state/downloads/status.ts`) and its file
//! icon (`FileIcon`, `Downloads.tsx:55-76`). The full Downloads page draws its rows with the same parts.
//!
//! Changes from Ardia:
//! - The file presence comes from the fixture (`Download::exists`); Rune runs the view again when it changes, so
//!   there is no recheck on `onDownloadsChanged`.
//! - The system file icon is not wired: [`file_icon`] draws the document glyph that Ardia draws until the icon
//!   loads.

use rune::{El, el};

use crate::ui::primitives::symbol;
use crate::ui::theme::{WeightName, use_theme};

use super::source::{Download, State};
use super::tokens::FILE_ICON_GLYPH_SHARE;

/// `useDownloadView`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadView {
    pub exists: bool,
    /// Finished and still on disk: the row opens the file.
    pub done: bool,
    pub progress: f32,
    /// Waiting for Keep or Discard.
    pub blocked: bool,
}

impl DownloadView {
    pub fn of(d: &Download) -> DownloadView {
        let exists = d.state != State::Finished || d.exists;
        DownloadView {
            exists,
            done: d.state == State::Finished && exists,
            progress: if d.total > 0.0 {
                (d.received / d.total) as f32
            } else {
                0.0
            },
            blocked: awaits_keep(d),
        }
    }
}

/// `awaitsKeep`.
pub fn awaits_keep(d: &Download) -> bool {
    d.state == State::Downloading && d.dangerous
}

fn format_bytes(n: f64) -> String {
    if n < 0.0 {
        return String::new();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut n, mut i) = (n, 0);
    while n >= 1000.0 && i < UNITS.len() - 1 {
        n /= 1000.0;
        i += 1;
    }
    if n < 10.0 && i > 0 {
        format!("{n:.1} {}", UNITS[i])
    } else {
        format!("{} {}", n.round(), UNITS[i])
    }
}

fn format_duration(seconds: f64) -> String {
    if seconds < 60.0 {
        format!("{} sec left", seconds.round().max(1.0))
    } else if seconds < 3600.0 {
        format!("{} min left", (seconds / 60.0).round())
    } else {
        format!("{} hr left", (seconds / 3600.0).round())
    }
}

/// `dangerWarning`: why a download waits for Keep, short for a row.
pub fn danger_warning(d: &Download, short: bool) -> &'static str {
    match (d.url.starts_with("http:"), short) {
        (true, true) => "Blocked: not secure",
        (true, false) => "Insecure download blocked",
        (false, true) => "Blocked: unsafe file type",
        (false, false) => "This type of file can harm your computer",
    }
}

/// `downloadStatus`: the status line of a download.
pub fn status(d: &Download, exists: bool) -> String {
    match d.state {
        State::Finished if exists => {
            return format_bytes(if d.total > 0.0 { d.total } else { d.received });
        }
        State::Finished => return "Deleted".into(),
        State::Failed => return "Failed to Download".into(),
        State::Cancelled => return "Cancelled".into(),
        State::Downloading => {}
    }
    if awaits_keep(d) {
        return danger_warning(d, false).into();
    }
    let progress = if d.total > 0.0 {
        format!("{} of {}", format_bytes(d.received), format_bytes(d.total))
    } else {
        format_bytes(d.received)
    };
    if d.paused {
        return format!("{progress} \u{2014} Paused");
    }
    if d.speed <= 0.0 {
        return progress;
    }
    let with_speed = format!("{progress}, {}/s", format_bytes(d.speed));
    if d.total > 0.0 {
        format!(
            "{with_speed} \u{2014} {}",
            format_duration((d.total - d.received) / d.speed)
        )
    } else {
        with_speed
    }
}

/// The title of a row: the file name, or Preparing… before the engine names it.
pub fn title(d: &Download) -> &str {
    if d.filename.is_empty() {
        "Preparing\u{2026}"
    } else {
        &d.filename
    }
}

/// `FileIcon`: the icon of `path`, `size` points square.
pub fn file_icon(_path: &str, size: f32) -> El {
    let theme = use_theme();
    el().size(size, size).center().child(symbol(
        "doc",
        size * FILE_ICON_GLYPH_SHARE,
        WeightName::Regular,
        theme.roles.icon,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::source::seed;
    use super::*;

    fn by(id: &str) -> Download {
        seed().into_iter().find(|d| d.id == id).unwrap()
    }

    #[test]
    fn status_of_each_state() {
        let line = |id: &str| {
            let d = by(id);
            status(&d, DownloadView::of(&d).exists)
        };
        assert_eq!(
            line("d-active"),
            "42 MB of 118 MB, 6.4 MB/s \u{2014} 12 sec left"
        );
        assert_eq!(line("d-paused"), "3.1 MB of 12 MB \u{2014} Paused");
        assert_eq!(line("d-blocked"), "Insecure download blocked");
        assert_eq!(line("d-preparing"), "0 B");
        assert_eq!(line("d-done"), "2.4 MB");
        assert_eq!(line("d-missing"), "Deleted");
        assert_eq!(line("d-failed"), "Failed to Download");
        assert_eq!(line("d-cancelled"), "Cancelled");
    }

    #[test]
    fn view_flags() {
        let missing = DownloadView::of(&by("d-missing"));
        assert!(!missing.exists && !missing.done);
        assert!(DownloadView::of(&by("d-done")).done);
        assert!(DownloadView::of(&by("d-blocked")).blocked);
        assert_eq!(title(&by("d-preparing")), "Preparing\u{2026}");
        assert_eq!(
            danger_warning(&by("d-blocked"), true),
            "Blocked: not secure"
        );
    }
}
