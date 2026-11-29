// Ported from ardia apps/browser/src/state/site/contentBlocking.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports `hiddenElementTitle` of state/site/hiddenElements.ts and the types of packages/ardiacore/src/contentBlocker.ts.

//! What the Filter lists page reads from stores that Ria does not have yet. Each item names the Ardia code that
//! replaces it.
//!
//! - [`ContentBlockerSource`], [`with_blocker`] and [`PlaceholderBlocker`]: `contentBlocker` of
//!   state/settings/paneData and the content blocker calls of state/site/siteSettings (`addFilterList`,
//!   `removeFilterList`, `setFilterListEnabled`, `setContentBlockerEnabled`, `setContentBlockerAllowed`). The
//!   state lives in memory; a write changes it at once.
//! - [`placeholder_filter_lists`] and [`placeholder_add_result`]: the lists and the add outcomes of uBlock Origin.
//! - [`HiddenElementsSource`], [`with_hidden`] and [`PlaceholderHidden`]: `profileHiddenElements` and
//!   `restoreHiddenElements` of state/site/hiddenElements.
//! - `RIA_FILTER_LISTS_SCENE=unavailable` starts the blocker unready; it answers at the next reload (Try Again or
//!   the 3 s retry).

use std::cell::RefCell;

use ria_state::shared::url_parts::url_parts;
use ria_state::site::HiddenElement;

/// `FilterListCategory` (contentBlocker.ts:1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterListCategory {
    Ads,
    Trackers,
    Cookies,
    Regional,
    Annoyances,
    Security,
    Custom,
}

/// `FilterList` (contentBlocker.ts:3-11).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterList {
    pub id: String,
    pub title: String,
    pub category: FilterListCategory,
    pub enabled: bool,
    pub default_on: bool,
    pub filters: u64,
    pub failed: bool,
}

/// `AddedFilterList` (contentBlocker.ts:13-19).
#[derive(Clone, Debug, PartialEq)]
pub struct AddedFilterList {
    pub id: String,
    pub custom: bool,
    pub existed: bool,
    pub filters: u64,
    pub failed: bool,
}

/// The fields of `ContentBlockerStats` (contentBlocker.ts:21-32) that Settings reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContentBlockerStats {
    pub ready: bool,
    pub network_filters: Option<u64>,
    pub cosmetic_filters: Option<u64>,
}

/// `ContentBlockerState` (contentBlocker.ts:34-40).
#[derive(Clone, Debug, PartialEq)]
pub struct ContentBlockerState {
    pub enabled: bool,
    pub version: String,
    pub lists: Vec<FilterList>,
    pub allowed_hosts: Vec<String>,
    pub stats: ContentBlockerStats,
}

/// A failed content blocker call (a rejected promise in Ardia).
pub type WriteResult<T = ()> = Result<T, String>;

/// The content blocker state and its writes.
pub trait ContentBlockerSource {
    /// `contentBlocker` of paneData: `None` until it loads.
    fn state(&self) -> Option<ContentBlockerState>;
    /// Load the state again (`useResource`'s reload).
    fn reload(&mut self);
    fn set_list_enabled(&mut self, id: &str, on: bool) -> WriteResult;
    fn set_enabled(&mut self, on: bool) -> WriteResult;
    fn add_list(&mut self, url: &str) -> WriteResult<AddedFilterList>;
    fn remove_list(&mut self, id: &str) -> WriteResult;
    /// `setContentBlockerAllowed`: `allowed` turns blocking off on `host`.
    fn set_allowed(&mut self, host: &str, allowed: bool) -> WriteResult;
}

/// The hidden elements of each profile.
pub trait HiddenElementsSource {
    /// `profileHiddenElements`.
    fn elements(&self, profile: &str) -> Vec<HiddenElement>;
    /// `restoreHiddenElements`.
    fn restore(&mut self, profile: &str, elements: &[HiddenElement]);
    /// `useHiddenElements.changes`: a count that moves on each change.
    fn changes(&self) -> u64;
}

/// `blockerAvailable` (contentBlocking.ts:7).
pub fn blocker_available(s: Option<&ContentBlockerState>) -> bool {
    s.is_some_and(|s| s.stats.ready && !s.lists.is_empty())
}

/// `setLists` (contentBlocking.ts:11-15) for one list (`setFilterList`, :25): turn the list on or off, then turn the
/// blocker on when a list is on, off when none is.
pub fn set_filter_list(
    src: &mut dyn ContentBlockerSource,
    s: &ContentBlockerState,
    id: &str,
    on: bool,
) -> WriteResult {
    src.set_list_enabled(id, on)?;
    let any_on = s.lists.iter().any(|l| {
        if l.id == id {
            on
        } else {
            s.enabled && l.enabled
        }
    });
    if any_on != s.enabled {
        src.set_enabled(any_on)?;
    }
    Ok(())
}

/// `LIST_ADDRESS_LIMIT` (contentBlocking.ts:27).
const LIST_ADDRESS_LIMIT: usize = 2048;

/// `filterListAddress` (contentBlocking.ts:29-41): the http or https address that `typed` names, or `None`.
/// `url_parts` stands for `new URL`; it refuses a user name in the address, which `URL` takes.
pub fn filter_list_address(typed: &str) -> Option<String> {
    let text = typed.trim();
    if text.is_empty() || text.len() > LIST_ADDRESS_LIMIT || text.contains(char::is_whitespace) {
        return None;
    }
    let has_scheme = text.split_once(':').is_some_and(|(scheme, _)| {
        let mut chars = scheme.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    let with_scheme = if has_scheme {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let url = url_parts(&with_scheme)?;
    if url.scheme != "https" && url.scheme != "http" {
        return None;
    }
    if !url.host.contains('.') && url.host != "localhost" {
        return None;
    }
    Some(ria_state::shared::url_parts::format_url(&url))
}

/// `filterListLabel` (contentBlocking.ts:43-51): the title, else the host and path of the list's address.
pub fn filter_list_label(id: &str, title: &str) -> String {
    if !title.is_empty() && title != id {
        return title.to_owned();
    }
    match url_parts(id).filter(|u| u.authority) {
        Some(u) if u.path == "/" => u.host,
        Some(u) => format!("{}{}", u.host, u.path),
        None => id.to_owned(),
    }
}

/// `hiddenElementTitle` (hiddenElements.ts:74-77): the last part of a selector, `:nth-of-type(n)` as ` #n`.
pub fn hidden_element_title(selector: &str) -> String {
    let last = selector
        .split(|c: char| c == '>' || c.is_whitespace())
        .next_back()
        .unwrap_or(selector);
    const NTH: &str = ":nth-of-type(";
    let mut out = last.to_owned();
    if let Some(at) = out.find(NTH) {
        let rest = &out[at + NTH.len()..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with(')') {
            let n = rest[..digits].to_owned();
            out.replace_range(at..at + NTH.len() + digits + 1, &format!(" #{n}"));
        }
    }
    let out = out.replace('\\', "");
    if out.is_empty() {
        selector.to_owned()
    } else {
        out
    }
}

fn list(
    id: &str,
    title: &str,
    category: FilterListCategory,
    on: bool,
    default_on: bool,
    filters: u64,
) -> FilterList {
    FilterList {
        id: id.to_owned(),
        title: title.to_owned(),
        category,
        enabled: on,
        default_on,
        filters,
        failed: false,
    }
}

/// The lists of the placeholder blocker: a few in each category, and one custom list in each state (loaded,
/// downloading, failed).
pub fn placeholder_filter_lists() -> Vec<FilterList> {
    use FilterListCategory::*;
    let mut failed = list(
        "https://broken.example.net/list.txt",
        "",
        Custom,
        true,
        false,
        0,
    );
    failed.failed = true;
    vec![
        list(
            "https://example.com/filters.txt",
            "My filters",
            Custom,
            true,
            false,
            1204,
        ),
        list(
            "https://lists.example.org/social.txt",
            "",
            Custom,
            true,
            false,
            0,
        ),
        failed,
        list("easylist", "EasyList", Ads, true, true, 52318),
        list("adguard-generic", "AdGuard Base", Ads, false, false, 98120),
        list("easyprivacy", "EasyPrivacy", Trackers, true, true, 31442),
        list(
            "adguard-spyware-url",
            "AdGuard URL Tracking Protection",
            Trackers,
            false,
            false,
            1207,
        ),
        list(
            "fanboy-cookiemonster",
            "EasyList Cookie",
            Cookies,
            false,
            false,
            18934,
        ),
        list(
            "adguard-cookies",
            "AdGuard Cookie Notices",
            Cookies,
            false,
            false,
            9861,
        ),
        list(
            "easylist-annoyances",
            "EasyList Annoyances",
            Annoyances,
            false,
            false,
            6012,
        ),
        list(
            "ublock-annoyances",
            "uBlock filters – Annoyances",
            Annoyances,
            false,
            false,
            4433,
        ),
        list(
            "urlhaus-1",
            "Online Malicious URL Blocklist",
            Security,
            true,
            true,
            12850,
        ),
        list(
            "curben-phishing",
            "Phishing URL Blocklist",
            Security,
            true,
            true,
            21337,
        ),
        list(
            "DEU-0",
            "DEU: EasyList Germany",
            Regional,
            false,
            false,
            8211,
        ),
        list(
            "FRA-0",
            "FRA: AdGuard Français",
            Regional,
            false,
            false,
            15902,
        ),
    ]
}

/// The addresses of the built-in lists, for the "one of the lists below" outcome.
const BUILT_IN_ADDRESSES: [(&str, &str); 3] = [
    ("easylist", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
    (
        "easylist-annoyances",
        "https://easylist.to/easylist/fanboy-annoyance.txt",
    ),
];

/// What uBlock Origin answers to an added address: a built-in list's address names that list; a custom list's
/// address names it again; an address with `reject` fails the call; one with `fail` does not download; any other is
/// a new custom list that downloads.
pub fn placeholder_add_result(lists: &[FilterList], address: &str) -> WriteResult<AddedFilterList> {
    if address.contains("reject") {
        return Err("rejected".into());
    }
    let built_in = BUILT_IN_ADDRESSES
        .iter()
        .find(|(_, url)| *url == address)
        .map(|(id, _)| *id);
    let id = built_in.unwrap_or(address);
    let known = lists.iter().find(|l| l.id == id);
    let failed = known.is_none() && address.contains("fail");
    Ok(AddedFilterList {
        id: id.to_owned(),
        custom: built_in.is_none(),
        existed: known.is_some_and(|l| l.enabled),
        filters: known.map_or(0, |l| l.filters),
        failed,
    })
}

/// The content blocker in memory.
pub struct PlaceholderBlocker {
    pub state: ContentBlockerState,
}

impl PlaceholderBlocker {
    /// The blocker of the scene: unready for `unavailable`.
    pub fn new(ready: bool) -> Self {
        PlaceholderBlocker {
            state: ContentBlockerState {
                enabled: true,
                version: "1.62.0".into(),
                lists: placeholder_filter_lists(),
                allowed_hosts: vec!["news.example.net".into(), "shop.example.org".into()],
                stats: ContentBlockerStats {
                    ready,
                    network_filters: Some(148_212),
                    cosmetic_filters: Some(63_901),
                },
            },
        }
    }

    fn find(&mut self, id: &str) -> WriteResult<&mut FilterList> {
        self.state
            .lists
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| format!("no list {id}"))
    }
}

impl ContentBlockerSource for PlaceholderBlocker {
    fn state(&self) -> Option<ContentBlockerState> {
        Some(self.state.clone())
    }

    /// An unready blocker answers at the next load.
    fn reload(&mut self) {
        self.state.stats.ready = true;
    }

    fn set_list_enabled(&mut self, id: &str, on: bool) -> WriteResult {
        self.find(id)?.enabled = on;
        Ok(())
    }

    fn set_enabled(&mut self, on: bool) -> WriteResult {
        self.state.enabled = on;
        Ok(())
    }

    fn add_list(&mut self, url: &str) -> WriteResult<AddedFilterList> {
        let added = placeholder_add_result(&self.state.lists, url)?;
        match self.find(&added.id) {
            Ok(known) => known.enabled = true,
            Err(_) => {
                let mut new = list(&added.id, "", FilterListCategory::Custom, true, false, 0);
                new.failed = added.failed;
                self.state.lists.insert(0, new);
            }
        }
        Ok(added)
    }

    fn remove_list(&mut self, id: &str) -> WriteResult {
        self.state.lists.retain(|l| l.id != id);
        Ok(())
    }

    fn set_allowed(&mut self, host: &str, allowed: bool) -> WriteResult {
        self.state.allowed_hosts.retain(|h| h != host);
        if allowed {
            self.state.allowed_hosts.push(host.to_owned());
        }
        Ok(())
    }
}

/// The hidden elements in memory, by profile id.
pub struct PlaceholderHidden {
    pub by_profile: Vec<(String, Vec<HiddenElement>)>,
    changes: u64,
}

fn hidden(host: &str, selector: &str) -> HiddenElement {
    HiddenElement {
        filter: format!("{host}##{selector}"),
        host: host.to_owned(),
        selector: selector.to_owned(),
        session: false,
    }
}

impl Default for PlaceholderHidden {
    /// Elements on three hosts in the first profile, none in the second.
    fn default() -> Self {
        PlaceholderHidden {
            by_profile: vec![(
                "p-1".into(),
                vec![
                    hidden("news.example.net", "div.cookie-wall"),
                    hidden("news.example.net", "aside > div.newsletter"),
                    hidden("news.example.net", "main > section:nth-of-type(3)"),
                    hidden("news.example.net", "#promo-banner"),
                    hidden("news.example.net", "footer .sticky-ad"),
                    hidden("forum.example.org", "div.signup-nag"),
                    hidden("blog.example.com", "body > div:nth-of-type(2)"),
                ],
            )],
            changes: 0,
        }
    }
}

impl HiddenElementsSource for PlaceholderHidden {
    fn elements(&self, profile: &str) -> Vec<HiddenElement> {
        self.by_profile
            .iter()
            .find(|(p, _)| p == profile)
            .map(|(_, e)| e.clone())
            .unwrap_or_default()
    }

    fn restore(&mut self, profile: &str, elements: &[HiddenElement]) {
        if let Some((_, kept)) = self.by_profile.iter_mut().find(|(p, _)| p == profile) {
            kept.retain(|e| !elements.contains(e));
        }
        self.changes += 1;
    }

    fn changes(&self) -> u64 {
        self.changes
    }
}

/// `RIA_FILTER_LISTS_SCENE`: the state the page starts in.
pub fn scene() -> String {
    std::env::var("RIA_FILTER_LISTS_SCENE").unwrap_or_default()
}

thread_local! {
    static BLOCKER: RefCell<Box<dyn ContentBlockerSource>> =
        RefCell::new(Box::new(PlaceholderBlocker::new(scene() != "unavailable")));
    static HIDDEN: RefCell<Box<dyn HiddenElementsSource>> = RefCell::new(Box::new(PlaceholderHidden::default()));
}

/// Run `f` on the content blocker source.
pub fn with_blocker<R>(f: impl FnOnce(&mut dyn ContentBlockerSource) -> R) -> R {
    BLOCKER.with(|b| f(&mut **b.borrow_mut()))
}

/// Run `f` on the hidden elements source.
pub fn with_hidden<R>(f: impl FnOnce(&mut dyn HiddenElementsSource) -> R) -> R {
    HIDDEN.with(|h| f(&mut **h.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_address_must_be_a_web_address_with_a_dotted_host() {
        assert_eq!(
            filter_list_address(" example.com/filters.txt ").as_deref(),
            Some("https://example.com/filters.txt")
        );
        assert_eq!(
            filter_list_address("http://localhost/a.txt").as_deref(),
            Some("http://localhost/a.txt")
        );
        assert_eq!(filter_list_address("ftp://example.com/a.txt"), None);
        assert_eq!(filter_list_address("not an address"), None);
        assert_eq!(filter_list_address("intranet/list.txt"), None);
        assert_eq!(filter_list_address(""), None);
    }

    #[test]
    fn a_list_label_falls_back_to_the_host_and_path() {
        assert_eq!(filter_list_label("easylist", "EasyList"), "EasyList");
        assert_eq!(
            filter_list_label("https://lists.example.org/social.txt", ""),
            "lists.example.org/social.txt"
        );
        assert_eq!(filter_list_label("https://example.org/", ""), "example.org");
        assert_eq!(filter_list_label("plain", ""), "plain");
    }

    #[test]
    fn a_hidden_element_title_is_the_last_selector_part() {
        assert_eq!(
            hidden_element_title("main > section:nth-of-type(3)"),
            "section #3"
        );
        assert_eq!(
            hidden_element_title("aside > div.newsletter"),
            "div.newsletter"
        );
        assert_eq!(hidden_element_title("#a\\:b"), "#a:b");
        assert_eq!(hidden_element_title("div "), "div ");
    }

    #[test]
    fn turning_off_the_last_list_turns_the_blocker_off() {
        let mut b = PlaceholderBlocker::new(true);
        for l in &mut b.state.lists {
            l.enabled = l.id == "easylist";
        }
        let before = b.state.clone();
        set_filter_list(&mut b, &before, "easylist", false).unwrap();
        assert!(!b.state.enabled);
        let before = b.state.clone();
        set_filter_list(&mut b, &before, "easyprivacy", true).unwrap();
        assert!(b.state.enabled);
    }

    #[test]
    fn an_added_address_names_a_built_in_list_an_existing_list_or_a_new_one() {
        let lists = placeholder_filter_lists();
        let built_in = placeholder_add_result(&lists, BUILT_IN_ADDRESSES[2].1).unwrap();
        assert!(!built_in.custom && !built_in.existed);
        let again = placeholder_add_result(&lists, "https://example.com/filters.txt").unwrap();
        assert!(again.custom && again.existed);
        assert!(
            placeholder_add_result(&lists, "https://x.example/fail.txt")
                .unwrap()
                .failed
        );
        assert!(placeholder_add_result(&lists, "https://x.example/reject.txt").is_err());
    }
}
