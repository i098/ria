// Ria original, no Ardia source.

//! The page search of the find bar (issue #597): `webviews.get(tabId).find` and `stopFinding` of Ardia's find
//! actions (`state/find/actions.ts`), on the engine tab of the strip row that the bar searches.
//!
//! The engine answers later with `tab:didFindMatches:active:final:` on the delegate of the tab. Ardia's page view is
//! that delegate and emits a `find` event; here the find delegate of `ria-host-mac` gives the answer to this provider,
//! which keeps it for `FindHost::result` and draws the window again.
//!
//! The engine has no replace in a page field, so the bar shows no replace row.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use objc2_foundation::NSString;
use ria_host_mac::core::delegate::FindDelegate;
use ria_host_mac::launch::app_data::AppData;
use ria_host_mac::launch::host_launch;
use ria_ui::find::find_bar::{FindHost, ReplaceOutcome};
use ria_ui::provider::Providers;

/// The page answers by strip row key: the number of matches and the active match, from 1.
type Results = Rc<RefCell<HashMap<String, (usize, usize)>>>;

/// Put the engine page search in the providers of a browser window.
pub fn register(data: &AppData, providers: &mut Providers) {
    providers.set_find(Rc::new(RefCell::new(PageFind {
        data: data.clone(),
        results: Rc::default(),
    })));
}

struct PageFind {
    data: AppData,
    results: Results,
}

impl FindHost for PageFind {
    fn find(&mut self, tab: &str, query: &str, forward: bool, _again: bool) {
        let Some(page) = host_launch::tab_with_app_id(tab) else {
            return;
        };
        if query.is_empty() {
            page.stop_finding();
            self.results.borrow_mut().remove(tab);
            return;
        }
        let (results, data, key) = (
            Rc::downgrade(&self.results),
            self.data.clone(),
            tab.to_owned(),
        );
        FindDelegate::install(
            &page,
            Rc::new(move |_, count, active, _| {
                if let Some(results) = results.upgrade() {
                    let answer = (
                        usize::try_from(count).unwrap_or(0),
                        usize::try_from(active).unwrap_or(0),
                    );
                    results.borrow_mut().insert(key.clone(), answer);
                    data.redraw();
                }
            }),
        );
        // Ardia's `find:forward:findNext:` also drops `findNext`: the same text again steps to the next match.
        page.find(&NSString::from_str(query), forward);
    }

    fn replace(
        &mut self,
        _tab: &str,
        _query: &str,
        _replacement: &str,
        _all: bool,
    ) -> ReplaceOutcome {
        ReplaceOutcome::NotInField
    }

    fn close(&mut self, tab: &str) {
        if let Some(page) = host_launch::tab_with_app_id(tab) {
            page.stop_finding();
        }
        self.results.borrow_mut().remove(tab);
    }

    fn replaces(&self) -> bool {
        false
    }

    fn result(&self, tab: &str) -> Option<(usize, usize)> {
        self.results.borrow().get(tab).copied()
    }
}
