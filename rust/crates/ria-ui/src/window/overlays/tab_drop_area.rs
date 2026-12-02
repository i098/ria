// Ported from ardia apps/browser/src/components/window/TabDropArea.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab drop area (`TabDropArea.tsx:10-118`): a drag of links, text or files over the tab list enters, moves,
//! leaves or drops, each phase with the token of its drag, so a late phase of an old drag never reaches the
//! target. A drop asks the target where the tabs go, installs the extension files, and opens the other URLs.
//!
//! Changes from Ardia:
//! - The phases run in order on the UI thread, so the promise queue of Ardia is not needed; [`DropGate`] keeps the
//!   tokens. Rune gives the drop point in window points, so no origin is measured.
//! - Rune reports file drags only: a hover in and out, and the drop with its paths (`El::on_drop_files`). The
//!   area turns them into `enter` (with a count of 1), `exit` and `drop` of file items.
//!   shortcut: link and text drags and `move` phases need a Rune drop API for them; add them when Rune has it.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use ria_core::omnibox::omnibox::fixup_url;
use ria_state::pins::TabPlacement;
use rune::{El, Tx, el};

use super::state::{OverlayStore, with_store_mut};

/// `DroppedItem` (`components/ui/native.ts`): what one dragged item carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DroppedItem {
    File { url: String },
    Url { url: String },
    Text { text: String },
}

impl DroppedItem {
    /// A dropped file path as a `file://` URL.
    pub fn file(path: &std::path::Path) -> DroppedItem {
        DroppedItem::File {
            url: format!("file://{}", path.display()),
        }
    }
}

/// `MAX_DROPPED_TABS` (`TabDropArea.tsx:19`).
pub const MAX_DROPPED_TABS: usize = 50;

fn has_prefix_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// `/^https?:\/\/[^/\s]/i`.
fn is_web_url(url: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        has_prefix_ci(url, scheme)
            && url[scheme.len()..]
                .chars()
                .next()
                .is_some_and(|c| c != '/' && !c.is_whitespace())
    })
}

/// `droppedUrls` (`TabDropArea.tsx:21-29`): file URLs of absolute paths from file items; a link as it is; a text
/// only when it has no space and fixes up to a URL. Only web URLs and files open, at most [`MAX_DROPPED_TABS`].
pub fn dropped_urls(items: &[DroppedItem]) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            DroppedItem::File { url } => {
                let path = url
                    .get(..8)
                    .filter(|p| p.eq_ignore_ascii_case("file:///"))
                    .map(|_| &url[8..]);
                path.filter(|rest| rest.chars().next().is_some_and(|c| c != '/'))
                    .map(|_| url.clone())
            }
            DroppedItem::Url { url } => Some(url.trim().to_string()).filter(|url| is_web_url(url)),
            DroppedItem::Text { text } => {
                let raw = text.trim();
                (!raw.chars().any(char::is_whitespace))
                    .then(|| fixup_url(raw))
                    .flatten()
                    .filter(|url| is_web_url(url))
            }
        })
        .take(MAX_DROPPED_TABS)
        .collect()
}

/// `DropPoint` (`TabDropArea.tsx:10`): a point in window points.
pub type DropPoint = [f32; 2];

/// `TabDropTarget` (`TabDropArea.tsx:11-17`): the tab list under the drag.
pub trait TabDropTarget {
    fn window_id(&self) -> String;
    fn enter(&self, count: usize, at: DropPoint, token: u64);
    fn move_to(&self, at: DropPoint, token: u64);
    fn leave(&self, token: u64);
    /// Where the dropped tabs go, or `None` to let the window choose.
    fn drop(&self, at: DropPoint, token: u64) -> Option<TabPlacement>;
}

/// `DropUpdate` (`components/ui/native.ts`): one phase of a drag over the area.
#[derive(Clone, Debug, PartialEq)]
pub enum DropUpdate {
    Enter {
        count: usize,
        at: DropPoint,
    },
    Move {
        at: DropPoint,
    },
    Exit,
    Drop {
        at: DropPoint,
        items: Vec<DroppedItem>,
    },
}

/// The token counter of every area (`let tokens = 0`).
static TOKENS: AtomicU64 = AtomicU64::new(0);

fn next_token() -> u64 {
    TOKENS.fetch_add(1, Ordering::Relaxed) + 1
}

/// The token state of one area (`TabDropArea.tsx:44-61`).
pub struct DropGate {
    generation: u64,
    inside: bool,
}

impl Default for DropGate {
    fn default() -> Self {
        DropGate {
            generation: next_token(),
            inside: false,
        }
    }
}

impl DropGate {
    /// `close`: retire the current token.
    fn close(&mut self) -> u64 {
        let token = self.generation;
        self.generation = next_token();
        self.inside = false;
        token
    }

    /// `onDropUpdate` (`TabDropArea.tsx:63-104`).
    pub fn update(
        &mut self,
        update: DropUpdate,
        target: &dyn TabDropTarget,
        store: &mut dyn OverlayStore,
    ) {
        match update {
            DropUpdate::Enter { count, at } => {
                if self.inside {
                    let stale = self.close();
                    target.leave(stale);
                }
                self.generation = next_token();
                self.inside = true;
                target.enter(count, at, self.generation);
            }
            DropUpdate::Move { at } => target.move_to(at, self.generation),
            DropUpdate::Exit => {
                let token = self.close();
                target.leave(token);
            }
            DropUpdate::Drop { at, items } => {
                let window = target.window_id();
                let urls = store.install_dropped_crx(&window, dropped_urls(&items));
                // A drop always matches the current token here: phases run in order, so none is stale.
                let placement = target.drop(at, self.generation);
                self.generation = next_token();
                self.inside = false;
                store.open_dropped_urls(&window, placement, urls);
            }
        }
    }

    /// The unmount of Ardia's area (`TabDropArea.tsx:52-59`): a drag still inside leaves.
    pub fn unmount(&mut self, target: &dyn TabDropTarget) {
        if self.inside {
            let token = self.close();
            target.leave(token);
        }
    }
}

fn point(tx: &Tx) -> DropPoint {
    tx.drop_point()
        .map_or([0.0, 0.0], |p| [p.window_x, p.window_y])
}

/// `TabDropArea`: `child` takes the file drags of `target`; `gate` lives as long as the area shows.
pub fn tab_drop_area<S: 'static>(
    gate: Rc<RefCell<DropGate>>,
    target: Rc<dyn TabDropTarget>,
    child: El,
) -> El {
    let (hover_gate, hover_target) = (gate.clone(), target.clone());
    el().w_full()
        .h_full()
        .child(child)
        .on_drop_hover(move |_: &mut S, inside, tx: &mut Tx| {
            let update = if inside {
                DropUpdate::Enter {
                    count: 1,
                    at: point(tx),
                }
            } else {
                DropUpdate::Exit
            };
            with_store_mut(|store| {
                hover_gate
                    .borrow_mut()
                    .update(update, &*hover_target, store)
            });
        })
        .on_drop_files(move |_: &mut S, paths: &[PathBuf], tx: &mut Tx| {
            let items = paths.iter().map(|path| DroppedItem::file(path)).collect();
            let update = DropUpdate::Drop {
                at: point(tx),
                items,
            };
            with_store_mut(|store| gate.borrow_mut().update(update, &*target, store));
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::overlays::state::Placeholder;

    #[test]
    fn dropped_urls_keep_web_links_files_and_bare_text() {
        let items = [
            DroppedItem::File {
                url: "file:///Users/me/a.pdf".into(),
            },
            DroppedItem::File {
                url: "file:////server/share".into(),
            },
            DroppedItem::Url {
                url: " https://example.com/x ".into(),
            },
            DroppedItem::Url {
                url: "ftp://example.com".into(),
            },
            DroppedItem::Text {
                text: "example.org".into(),
            },
            DroppedItem::Text {
                text: "two words".into(),
            },
            DroppedItem::Text {
                text: "https:///nohost".into(),
            },
        ];
        assert_eq!(
            dropped_urls(&items),
            [
                "file:///Users/me/a.pdf",
                "https://example.com/x",
                "https://example.org"
            ]
        );
    }

    #[test]
    fn at_most_fifty_tabs_open() {
        let items: Vec<_> = (0..60)
            .map(|i| DroppedItem::Url {
                url: format!("https://e.com/{i}"),
            })
            .collect();
        assert_eq!(dropped_urls(&items).len(), MAX_DROPPED_TABS);
    }

    #[derive(Default)]
    struct Log(RefCell<Vec<String>>);

    impl TabDropTarget for Log {
        fn window_id(&self) -> String {
            "w".into()
        }
        fn enter(&self, count: usize, _: DropPoint, token: u64) {
            self.0.borrow_mut().push(format!("enter {count} {token}"));
        }
        fn move_to(&self, _: DropPoint, token: u64) {
            self.0.borrow_mut().push(format!("move {token}"));
        }
        fn leave(&self, token: u64) {
            self.0.borrow_mut().push(format!("leave {token}"));
        }
        fn drop(&self, _: DropPoint, token: u64) -> Option<TabPlacement> {
            self.0.borrow_mut().push(format!("drop {token}"));
            None
        }
    }

    #[test]
    fn each_drag_has_its_own_token_and_a_second_enter_leaves_the_first() {
        let (mut gate, log, mut store) =
            (DropGate::default(), Log::default(), Placeholder::default());
        gate.update(
            DropUpdate::Enter {
                count: 2,
                at: [1.0, 1.0],
            },
            &log,
            &mut store,
        );
        gate.update(DropUpdate::Move { at: [2.0, 2.0] }, &log, &mut store);
        gate.update(
            DropUpdate::Enter {
                count: 1,
                at: [1.0, 1.0],
            },
            &log,
            &mut store,
        );
        let items = vec![
            DroppedItem::Url {
                url: "https://example.com".into(),
            },
            DroppedItem::File {
                url: "file:///tmp/ext.crx".into(),
            },
        ];
        gate.update(
            DropUpdate::Drop {
                at: [3.0, 3.0],
                items,
            },
            &log,
            &mut store,
        );
        gate.unmount(&log);
        let calls = log.0.borrow();
        let token = |i: usize| calls[i].rsplit(' ').next().unwrap().parse::<u64>().unwrap();
        assert!(
            calls[0].starts_with("enter 2") && calls[1].starts_with("move") && token(0) == token(1)
        );
        // The second enter retires the first drag before it starts its own.
        assert!(calls[2].starts_with("leave") && token(2) == token(0));
        assert!(calls[3].starts_with("enter 1") && token(3) > token(0));
        assert!(calls[4].starts_with("drop") && token(4) == token(3));
        // The drop closed the drag, so the unmount sends no leave.
        assert_eq!(calls.len(), 5);
        // The extension file installed; the link opened.
        assert_eq!(store.dropped, ["https://example.com"]);
    }
}
