// Ria original, no Ardia source.

//! The omnibox suggestions family (issue #471): the command bar ranks the visited pages and the bookmarks of the
//! profile, which the engine keeps on disk, so what the user visits and bookmarks shows in the bar after a restart.
//!
//! Like `useSuggestionHistory` and `engineBookmarks`, the store reads `history.query` and `bookmarks.tree` once and
//! reads them again on each `history.changed` and `bookmarks.changed` event of the profile.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ria_core::omnibox::open_tabs::OpenTabRow;
use ria_core::omnibox::suggestion::{BookmarkRow, CommandAction, HistoryRow, SourceTab};
use ria_engine::api::events::{BookmarksChanged, HistoryChanged};
use ria_engine::api::history::{Query, QueryArgs};
use ria_engine::api::{self, bookmarks::Tree};
use ria_engine::types::{EngineBookmark, Number, Profile};
use ria_host_mac::launch::app_data::AppData;
use ria_state::omnibox::OmniboxProvider;
use ria_ui::omnibox::suggestions::dropdown_start::{OpenTab, PinPlace};
use ria_ui::omnibox::suggestions::extensions::BarExtension;
use ria_ui::omnibox::suggestions::suggestions::{self, DemoSource, SuggestSource};
use ria_ui::provider::{Providers, Tab, Tabs};

use super::tabs::{SessionTabs, session_tabs};

/// `queryHistory` defaults (`history.ts:19`).
const MAX_URLS: f64 = 5000.0;
const MAX_VISITS: f64 = 50.0;

#[derive(Default)]
struct Store {
    history: RefCell<Vec<HistoryRow>>,
    bookmarks: RefCell<Vec<BookmarkRow>>,
    /// The saved session that the strip restores (`tabs::session_tabs`).
    tabs: Option<Rc<SessionTabs>>,
}

impl Store {
    fn session(&self) -> Vec<Tab> {
        self.tabs.as_ref().map_or_else(Vec::new, |t| t.tabs())
    }
}

impl SuggestSource for Store {
    fn tabs(&self) -> Vec<SourceTab> {
        self.session()
            .into_iter()
            .map(|t| SourceTab {
                id: t.row.id,
                url: t.url,
                title: t.row.title,
                custom_title: None,
                favicon: None,
            })
            .collect()
    }

    fn history(&self) -> Vec<HistoryRow> {
        self.history.borrow().clone()
    }

    fn bookmarks(&self) -> Vec<BookmarkRow> {
        self.bookmarks.borrow().clone()
    }

    /// The commands of the bar are not a store; they stay the bar's own list.
    fn actions(&self) -> Vec<CommandAction> {
        DemoSource.actions()
    }

    fn extensions(&self) -> Vec<BarExtension> {
        Vec::new()
    }

    fn providers(&self) -> Vec<OmniboxProvider> {
        Vec::new()
    }

    // shortcut: the session keeps no last-use time, so the active tab ranks first and the rest keep strip order.
    fn open_tabs(&self) -> Vec<OpenTab> {
        self.session()
            .into_iter()
            .enumerate()
            .map(|(i, t)| OpenTab {
                pin: t.pinned.then_some(PinPlace::Row),
                row: OpenTabRow {
                    last_active_at: if t.active { f64::MAX } else { -(i as f64) },
                    id: t.row.id,
                    url: t.url,
                    title: t.row.title,
                    favicon: None,
                },
            })
            .collect()
    }
}

pub fn register(data: &AppData, _: &mut Providers) {
    let store = Rc::new(Store {
        tabs: session_tabs(data),
        ..Store::default()
    });
    suggestions::set_source(store.clone());
    query_history(data, &store);
    query_bookmarks(data, &store);
    // A change of another profile reads this one again too: cheap, and the event names the profile by its engine id.
    let (d, s) = (data.clone(), store.clone());
    api::subscribe::<HistoryChanged>(data.engine(), "history.changed", move |_| {
        query_history(&d, &s)
    });
    let (d, s) = (data.clone(), store);
    api::subscribe::<BookmarksChanged>(data.engine(), "bookmarks.changed", move |_| {
        query_bookmarks(&d, &s)
    });
    let profile = Profile {
        profile: data.profile().to_owned(),
    };
    // Both watch calls take the profile and reply nothing, so one call type sends both.
    for symbol in ["ac_history_watch", "ac_bookmarks_watch"] {
        api::call_symbol::<api::history::Watch>(
            data.engine(),
            symbol,
            data.profile_dir(),
            false,
            &profile,
            |_| {},
        );
    }
}

fn query_history(data: &AppData, store: &Rc<Store>) {
    let args = QueryArgs {
        profile: data.profile().to_owned(),
        max_urls: Number(MAX_URLS),
        max_visits: Number(MAX_VISITS),
    };
    let (store, redraw) = (store.clone(), data.clone());
    api::call_symbol::<Query>(
        data.engine(),
        "ac_history_query",
        data.profile_dir(),
        false,
        &args,
        move |reply| match reply {
            Ok(reply) => {
                *store.history.borrow_mut() = reply
                    .entries
                    .into_iter()
                    .map(|e| HistoryRow {
                        last_visit: e.v.last().map_or(0.0, |v| v.0),
                        url: e.u,
                        title: e.t,
                        favicon: None,
                        visits: e.n.0.max(1.0),
                    })
                    .collect();
                redraw.redraw();
            }
            Err(error) => eprintln!("[ria] history.query: {error:?}"),
        },
    );
}

fn query_bookmarks(data: &AppData, store: &Rc<Store>) {
    let args = Profile {
        profile: data.profile().to_owned(),
    };
    let (store, redraw) = (store.clone(), data.clone());
    api::call_symbol::<Tree>(
        data.engine(),
        "ac_bookmarks_tree",
        data.profile_dir(),
        false,
        &args,
        move |reply| match reply {
            Ok(tree) => {
                let (mut rows, mut seen) = (Vec::new(), HashSet::new());
                link_rows(&tree.bar, &mut rows, &mut seen);
                link_rows(&tree.other, &mut rows, &mut seen);
                *store.bookmarks.borrow_mut() = rows;
                redraw.redraw();
            }
            Err(error) => eprintln!("[ria] bookmarks.tree: {error:?}"),
        },
    );
}

/// The links of a bookmark tree, one row per URL, the first one first (`bookmarksByUrl`).
fn link_rows<'a>(
    node: &'a EngineBookmark,
    rows: &mut Vec<BookmarkRow>,
    seen: &mut HashSet<&'a str>,
) {
    if let Some(url) = &node.u
        && seen.insert(url)
    {
        rows.push(BookmarkRow {
            url: url.clone(),
            title: node.t.clone(),
            favicon: None,
        });
    }
    for child in node.c.iter().flatten() {
        link_rows(child, rows, seen);
    }
}
