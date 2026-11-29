// Ported from ardia packages/ardiacore/ios/WebKitContextMenu.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The page menu: the rows `WebKitContextMenu` builds for a link, an image, a video or audio, selected text, a
//! text field and the bare page (`WebKitContextMenu.swift:212-352`).
//!
//! Changes from Ardia:
//! - The live page keeps its native menu in `ria-host-mac` (`tabs/aria_web_view_context_menu.rs`); this copy draws
//!   the same variants in Rune for the proof fixture, so the rows WebKit gives (Look Up, Translate, Save As) are
//!   plain rows here.
//! - The search engine of "Search … for" is the fixture's.
//! - Undo, Redo and Paste are on; the fixture has no undo stack or pasteboard to ask.

use super::source::{MenuItem, PageHit, sections};

/// The engine the fixture searches with.
pub const SEARCH_ENGINE: &str = "Google";

/// `selectionLabel` (`WebKitContextMenu.swift:166-181`): the selection on one line, cut at a word to 25
/// characters with an ellipsis.
pub fn selection_label(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= 25 {
        return collapsed;
    }
    let cut: String = collapsed.chars().take(25).collect();
    let whole = cut.rfind(' ').map_or(cut.as_str(), |space| &cut[..space]);
    format!("{whole}…")
}

/// The kinds of thing the menu can share, in the order the rows show (`WebKitMenuTarget.Share`).
fn shares(hit: &PageHit) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !hit.selection.is_empty() {
        out.push("Text");
    }
    if hit.link.is_some() {
        out.push("Link");
    }
    if hit.image.is_some() {
        out.push("Image");
    }
    match hit.video {
        Some(true) => out.push("Video"),
        Some(false) => out.push("Audio"),
        None => {}
    }
    if out.is_empty() {
        out.push("Page");
    }
    out
}

/// `addShare` and `shareTitle` (`WebKitContextMenu.swift:183-218`): "Share…" when the menu shares one thing.
fn share(hit: &PageHit, what: &str) -> MenuItem {
    let title = if shares(hit).len() == 1 {
        "Share…".to_owned()
    } else {
        format!("Share {what}…")
    };
    MenuItem::new(format!("share{what}"), title)
        .symbol("square.and.arrow.up")
        .share()
}

fn link_items(hit: &PageHit) -> Vec<MenuItem> {
    vec![
        MenuItem::new("openLinkTab", "Open Link in New Tab"),
        MenuItem::new("openLinkWindow", "Open Link in New Window"),
        MenuItem::new("openLinkSplit", "Open Link in Split View"),
        MenuItem::new("openLinkIncognito", "Open Link in Incognito Window"),
        MenuItem::separator(),
        MenuItem::new("saveLink", "Save Link As…"),
        MenuItem::new("copyLinkAddress", "Copy Link Address"),
        share(hit, "Link"),
    ]
}

fn image_items(hit: &PageHit) -> Vec<MenuItem> {
    vec![
        MenuItem::new("openImageTab", "Open Image in New Tab"),
        MenuItem::new("saveImage", "Save Image As…"),
        MenuItem::new("copyImage", "Copy Image"),
        MenuItem::new("copyImageAddress", "Copy Image Address"),
        share(hit, "Image"),
    ]
}

fn media_items(hit: &PageHit, video: bool) -> Vec<MenuItem> {
    let noun = if video { "Video" } else { "Audio" };
    let mut out = vec![
        MenuItem::new("loop", "Loop"),
        MenuItem::new("controls", "Show All Controls").checked(true),
        MenuItem::separator(),
        MenuItem::new("openMediaTab", format!("Open {noun} in New Tab")),
    ];
    if video {
        out.push(MenuItem::new("saveFrame", "Save Video Frame As…"));
    }
    out.push(MenuItem::new("saveMedia", format!("Save {noun} As…")));
    if video {
        out.push(MenuItem::new("copyFrame", "Copy Video Frame"));
    }
    out.push(MenuItem::new(
        "copyMediaAddress",
        format!("Copy {noun} Address"),
    ));
    if video {
        out.push(MenuItem::new("pip", "Picture in Picture"));
    }
    out.push(share(hit, noun));
    out
}

fn search_and_print(hit: &PageHit) -> Vec<MenuItem> {
    vec![
        MenuItem::new(
            "search",
            format!(
                "Search {SEARCH_ENGINE} for “{}”",
                selection_label(&hit.selection)
            ),
        ),
        MenuItem::new("print", "Print…"),
    ]
}

fn look_up(hit: &PageHit) -> Vec<MenuItem> {
    vec![
        MenuItem::new(
            "lookUp",
            format!("Look Up “{}”", selection_label(&hit.selection)),
        ),
        MenuItem::new(
            "translate",
            format!("Translate “{}”", selection_label(&hit.selection)),
        ),
    ]
}

fn selection_items(hit: &PageHit) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if hit.link.is_none() {
        out.extend(look_up(hit));
        out.push(MenuItem::separator());
    }
    out.push(MenuItem::new("copy", "Copy"));
    out.push(MenuItem::new("copyHighlight", "Copy Link to Highlight"));
    out.extend(search_and_print(hit));
    out.push(share(hit, "Text"));
    out
}

fn editable_items(hit: &PageHit) -> Vec<MenuItem> {
    let selected = !hit.selection.is_empty();
    let mut first = if selected { look_up(hit) } else { Vec::new() };
    if selected {
        first.push(MenuItem::separator());
    }
    first.push(MenuItem::new("emoji", "Emoji & Symbols"));
    sections(vec![
        first,
        vec![MenuItem::new("undo", "Undo"), MenuItem::new("redo", "Redo")],
        vec![
            MenuItem::new("cut", "Cut").enabled(selected),
            MenuItem::new("copy", "Copy").enabled(selected),
            MenuItem::new("paste", "Paste"),
            MenuItem::new("pasteMatch", "Paste and Match Style"),
            MenuItem::new("selectAll", "Select All"),
        ],
        vec![MenuItem::new("print", "Print…")],
        vec![
            MenuItem::new("direction", "Writing Direction").children(vec![
                MenuItem::new("direction:natural", "Default"),
                MenuItem::new("direction:ltr", "Left to Right"),
                MenuItem::new("direction:rtl", "Right to Left"),
            ]),
        ],
    ])
}

fn page_items(hit: &PageHit, back: bool, forward: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::new("back", "Back").enabled(back),
        MenuItem::new("forward", "Forward").enabled(forward),
        MenuItem::new("reload", "Reload"),
        MenuItem::separator(),
        MenuItem::new("saveAs", "Save As…"),
        MenuItem::new("print", "Print…"),
        share(hit, "Page"),
    ]
}

/// `build` (`WebKitContextMenu.swift:322-352`): the rows of each thing under the pointer, then View Page Source on
/// the bare page and Inspect.
pub fn page_menu_items(hit: &PageHit, back: bool, forward: bool) -> Vec<MenuItem> {
    let plain = hit.link.is_none()
        && hit.image.is_none()
        && hit.video.is_none()
        && hit.selection.is_empty();
    let mut parts = Vec::new();
    if hit.editable {
        parts.push(editable_items(hit));
    } else {
        if hit.link.is_some() {
            parts.push(link_items(hit));
        }
        if hit.image.is_some() {
            parts.push(image_items(hit));
        }
        if let Some(video) = hit.video {
            parts.push(media_items(hit, video));
        }
        if !hit.selection.is_empty() {
            parts.push(selection_items(hit));
        }
        if plain {
            parts.push(page_items(hit, back, forward));
        }
    }
    let mut last = Vec::new();
    if !hit.editable && plain {
        last.push(MenuItem::new("viewSource", "View Page Source"));
    }
    last.push(MenuItem::new("inspect", "Inspect"));
    parts.push(last);
    sections(parts)
}

/// Run a choice of the page menu on the fixture: it says what the live menu would do.
pub fn run(hit: &PageHit, id: &str) -> String {
    let target = hit
        .link
        .as_deref()
        .or(hit.image.as_deref())
        .unwrap_or("the page");
    match id.split_once(":via:") {
        Some((_, to)) => format!("Shared {target} via {to}"),
        None => format!("Page menu: {id} on {target}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(items: &[MenuItem]) -> Vec<&str> {
        items
            .iter()
            .filter(|i| !i.separator)
            .map(|i| i.id.as_str())
            .collect()
    }

    #[test]
    fn the_bare_page_has_navigation_view_source_and_one_share() {
        let items = page_menu_items(&PageHit::default(), true, false);
        assert_eq!(
            ids(&items),
            [
                "back",
                "forward",
                "reload",
                "saveAs",
                "print",
                "sharePage",
                "viewSource",
                "inspect"
            ]
        );
        assert!(!items[1].enabled, "Forward is off with no forward history");
        assert!(items.iter().any(|i| i.title == "Share…"));
    }

    #[test]
    fn a_link_with_an_image_has_both_parts_and_named_shares() {
        let hit = PageHit {
            link: Some("https://a.example/".into()),
            image: Some("https://a.example/i.png".into()),
            ..PageHit::default()
        };
        let items = page_menu_items(&hit, true, true);
        assert!(items.iter().any(|i| i.title == "Share Link…"));
        assert!(items.iter().any(|i| i.title == "Share Image…"));
        assert!(!items.iter().any(|i| i.id == "viewSource" || i.id == "back"));
    }

    #[test]
    fn a_selection_cuts_its_label_at_a_word() {
        assert_eq!(selection_label("  short\n text "), "short text");
        // Ardia looks for the last space before the 25th character, so the word that ends there goes too.
        assert_eq!(
            selection_label("the quick brown fox jumps over the dog"),
            "the quick brown fox…"
        );
        let hit = PageHit {
            selection: "Lisbon trams".into(),
            ..PageHit::default()
        };
        let items = page_menu_items(&hit, true, true);
        assert!(
            items
                .iter()
                .any(|i| i.title == "Search Google for “Lisbon trams”")
        );
        assert!(items.iter().any(|i| i.id == "lookUp"));
    }

    #[test]
    fn a_field_has_the_edit_rows_and_cut_needs_a_selection() {
        let hit = PageHit {
            editable: true,
            ..PageHit::default()
        };
        let items = page_menu_items(&hit, true, true);
        assert!(!items.iter().find(|i| i.id == "cut").unwrap().enabled);
        assert!(
            items
                .iter()
                .any(|i| i.id == "direction" && i.children.is_some())
        );
        assert!(!items.iter().any(|i| i.id == "viewSource"));
    }

    #[test]
    fn a_video_has_frame_rows_and_audio_does_not() {
        let video = page_menu_items(
            &PageHit {
                video: Some(true),
                ..PageHit::default()
            },
            true,
            true,
        );
        let audio = page_menu_items(
            &PageHit {
                video: Some(false),
                ..PageHit::default()
            },
            true,
            true,
        );
        assert!(video.iter().any(|i| i.id == "pip"));
        assert!(!audio.iter().any(|i| i.id == "saveFrame" || i.id == "pip"));
        assert!(audio.iter().any(|i| i.title == "Copy Audio Address"));
    }
}
