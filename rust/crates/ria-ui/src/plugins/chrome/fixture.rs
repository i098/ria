// Ported from ardia apps/browser/src/state/plugins/hooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `plugin_chrome_fixture`: the placeholder of the plugin chrome. It stands in for `state/plugins/pageBarPanes`
//! (the published page bars and their subscription), `state/plugins/toolbar` (the toolbar items and their
//! popover), `state/plugins/hooks` (the eligible window and the sidebar views) and `state/plugins/siteSwitches`.
//!
//! Changes from Ardia:
//! - Every action changes only this thread's fixture and adds a line to its log: a host action, a toolbar item
//!   and a pick of the URL menu reach no page, popover or clipboard.
//! - A sidebar view names the gallery surface it shows (`case`), as the surface kit mounts its cases by index.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use ria_core::identity::telemetry_wire::Json;
use ria_state::plugins::{PageBarButton, PageBarMatch, PageBarSpec, PageBarSpecWhen};
use ria_state::shared::plugin_contributions::SidebarView;
use ria_state::shared::plugin_page_bar::{SiteSwitchSpec, switch_origin};
use ria_state::shared::plugin_protocol::ToolbarUpdate;
use rune::Color;

use super::page_bar_buttons::name;
use crate::extensions::toolbar::anchors::Anchor;

/// The window of the gallery.
pub const WINDOW: &str = "window-1";

/// The published page bars of one window, by tab (`PageBars`).
pub type PageBars = BTreeMap<String, PageBarMatch>;

/// What the chrome reads of a window.
#[derive(Clone, Debug)]
pub struct WindowFacts {
    pub id: String,
    /// `usePluginWindowEligible`: a window that may show plugin chrome (not private, not a popup).
    pub eligible: bool,
    /// Whether the window wants page bars (`PageBarScope` `wanted`).
    pub wants_page_bars: bool,
}

/// What the chrome reads of a tab.
#[derive(Clone, Debug)]
pub struct TabFacts {
    pub id: String,
    pub window: String,
    pub title: String,
    pub url: String,
    /// `usePageEngine(tabId) === "webkit"`.
    pub webkit: bool,
    /// The theme colour of the page, which the site palette takes.
    pub site_color: Option<Color>,
    /// The popover of the tab (`usePages().popover`).
    pub popover: Option<PageBarButton>,
}

/// `PluginToolbarEntry`: a contributed toolbar item with its latest update.
#[derive(Clone, Debug)]
pub struct ToolbarEntry {
    pub key: String,
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    pub tooltip: Option<String>,
    pub state: ToolbarUpdate,
}

/// A sidebar view with its plugin (`usePluginSidebarViews`).
#[derive(Clone, Debug)]
pub struct SidebarEntry {
    pub plugin: String,
    pub view: SidebarView,
    /// The gallery case the surface shows; `None` is the sidebar case.
    pub case: Option<usize>,
}

/// A contributed site switch of a plugin.
#[derive(Clone, Debug)]
pub struct SwitchEntry {
    pub plugin: String,
    pub spec: SiteSwitchSpec,
}

/// `SiteSwitchRow` (`siteSwitches.ts`): a switch with its value for the origin of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSwitchRow {
    pub plugin: String,
    pub key: String,
    pub title: String,
    pub icon: String,
    pub on: bool,
}

/// The placeholder store of the plugin chrome.
#[derive(Clone, Debug)]
pub struct PluginChromeFixture {
    pub windows: Vec<WindowFacts>,
    pub tabs: Vec<TabFacts>,
    /// The page bars each window published, by tab.
    pub published: BTreeMap<String, PageBars>,
    /// The windows with a live page bar subscription (`watchPublishedPageBars`).
    pub watched: BTreeSet<String>,
    pub toolbar: Vec<ToolbarEntry>,
    /// The toolbar popover of each window: plugin and item (`usePluginPopover`).
    pub popover: BTreeMap<String, (String, String)>,
    /// The width the toolbar items of each window take (`onWidth`).
    pub toolbar_width: BTreeMap<String, f32>,
    pub sidebar_views: Vec<SidebarEntry>,
    /// The sidebar views a press closed, by `plugin:id`.
    pub closed_views: BTreeSet<String>,
    pub switches: Vec<SwitchEntry>,
    /// The switches on, by plugin, key and origin.
    pub switch_on: BTreeSet<(String, String, String)>,
    /// The row under the pointer.
    pub hovered: Option<String>,
    /// What each action would have done, newest last.
    pub log: Vec<String>,
}

fn update_of(
    icon: &str,
    label: Option<&str>,
    badge: Option<Json>,
    tone: Option<&str>,
) -> ToolbarUpdate {
    ToolbarUpdate {
        icon: Some(icon.to_owned()),
        label: label.map(|l| Some(l.to_owned())),
        badge,
        tooltip: None,
        tone: tone.map(str::to_owned),
    }
}

fn item(plugin: &str, id: &str, title: &str, state: ToolbarUpdate) -> ToolbarEntry {
    ToolbarEntry {
        key: format!("{plugin}:{id}"),
        plugin: plugin.to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        icon: None,
        tooltip: None,
        state,
    }
}

fn page_bar(url: &str, buttons: Vec<PageBarButton>) -> PageBarMatch {
    PageBarMatch {
        plugin: "dev-tools".into(),
        official: true,
        spec: PageBarSpec {
            look: "stripes".into(),
            when: PageBarSpecWhen {
                site_switch: Some("bar".into()),
                local_addresses: None,
            },
            buttons,
        },
        url: url.into(),
        ..Default::default()
    }
}

/// `plugin_chrome_fixture`: one eligible window with a developer tab, a WebKit tab and a tab with no bar; three
/// toolbar items (a count badge with a label, a dot and a warning tone); two sidebar views; two site switches.
pub fn plugin_chrome_fixture() -> PluginChromeFixture {
    use PageBarButton::*;
    let tab = |id: &str, title: &str, url: &str, webkit: bool, color: Option<&str>| TabFacts {
        id: id.into(),
        window: WINDOW.into(),
        title: title.into(),
        url: url.into(),
        webkit,
        site_color: color.and_then(rune::color::hex),
        popover: None,
    };
    let dev = "http://user:secret@localhost:5173/app/settings/profile?tab=extensions#permissions";
    let docs = "https://docs.example.com/guides/getting-started/install";
    let mut bars = PageBars::new();
    bars.insert(
        "tab-dev".into(),
        page_bar(
            dev,
            vec![
                SiteControls,
                Empty,
                Empty,
                CopyLink,
                Address,
                Console,
                Network,
                Inspect,
                Empty,
                Split,
                Extensions,
                Empty,
            ],
        ),
    );
    bars.insert(
        "tab-webkit".into(),
        page_bar(
            docs,
            vec![Empty, CopyLink, Console, Inspect, Empty, Extensions],
        ),
    );
    let switch = |plugin: &str, key: &str, title: &str, icon: &str| SwitchEntry {
        plugin: plugin.into(),
        spec: SiteSwitchSpec {
            key: key.into(),
            title: title.into(),
            icon: icon.into(),
        },
    };
    let view = |plugin: &str, id: &str, title: &str, icon: &str, case| SidebarEntry {
        plugin: plugin.into(),
        view: SidebarView {
            id: id.into(),
            title: title.into(),
            icon: icon.into(),
        },
        case,
    };
    PluginChromeFixture {
        windows: vec![WindowFacts {
            id: WINDOW.into(),
            eligible: true,
            wants_page_bars: true,
        }],
        tabs: vec![
            tab("tab-dev", "Profile settings", dev, false, None),
            tab("tab-webkit", "Install", docs, true, Some("#1F2A44")),
            tab("tab-plain", "Example", "https://example.com/", false, None),
        ],
        published: BTreeMap::from([(WINDOW.to_owned(), bars)]),
        watched: BTreeSet::new(),
        toolbar: vec![
            item(
                "inbox",
                "unread",
                "Inbox",
                update_of(
                    "bell",
                    Some("Inbox"),
                    Some(Json::Number(1284.0)),
                    Some("accent"),
                ),
            ),
            item(
                "sync",
                "status",
                "Sync",
                update_of(
                    "arrow.triangle.2.circlepath",
                    None,
                    Some(Json::Bool(true)),
                    None,
                ),
            ),
            ToolbarEntry {
                tooltip: Some("Build failed on main".into()),
                ..item(
                    "ci",
                    "build",
                    "Builds",
                    update_of(
                        "exclamationmark.triangle",
                        None,
                        Some(Json::String("3".into())),
                        Some("warning"),
                    ),
                )
            },
        ],
        popover: BTreeMap::new(),
        toolbar_width: BTreeMap::new(),
        sidebar_views: vec![
            view("reader", "queue", "Reading Queue", "doc.text", None),
            view("notes", "today", "Notes", "pencil", Some(0)),
        ],
        closed_views: BTreeSet::new(),
        switches: vec![
            switch("dev-tools", "bar", "Developer bar", "hammer"),
            switch("reader", "auto", "Open in reader", "doc.text"),
        ],
        switch_on: BTreeSet::from([(
            "dev-tools".into(),
            "bar".into(),
            "http://localhost:5173".into(),
        )]),
        hovered: None,
        log: Vec::new(),
    }
}

impl PluginChromeFixture {
    pub fn window(&self, id: &str) -> Option<&WindowFacts> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn tab(&self, id: &str) -> Option<&TabFacts> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: &str) -> Option<&mut TabFacts> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// `usePluginWindowEligible`.
    pub fn eligible(&self, window: &str) -> bool {
        self.window(window).is_some_and(|w| w.eligible)
    }

    /// `watchPublishedPageBars`: subscribe to the bars of `window` and read them.
    pub fn watch(&mut self, window: &str) -> PageBars {
        self.watched.insert(window.to_owned());
        self.published.get(window).cloned().unwrap_or_default()
    }

    /// The cleanup of `watchPublishedPageBars`: the window no longer wants its bars.
    pub fn unwatch(&mut self, window: &str) {
        self.watched.remove(window);
    }

    /// `targetOf` (`hostActions.ts`): the bar of the tab when it still carries `action`.
    fn target(&self, window: &str, tab: &str, action: PageBarButton) -> Option<&PageBarMatch> {
        self.published
            .get(window)?
            .get(tab)
            .filter(|m| m.spec.buttons.contains(&action))
    }

    /// `runHostAction` (`hostActions.ts:27-47`): Site Controls toggles the popover of the tab; every other action
    /// is logged.
    pub fn run_host_action(&mut self, action: PageBarButton, window: &str, tab: &str) {
        let Some(url) = self.target(window, tab, action).map(|m| m.url.clone()) else {
            return;
        };
        if action == PageBarButton::SiteControls
            && let Some(t) = self.tab_mut(tab)
        {
            t.popover = match t.popover {
                Some(PageBarButton::SiteControls) => None,
                _ => Some(PageBarButton::SiteControls),
            };
        }
        self.log.push(format!("{}: {tab} {url}", name(action)));
    }

    /// `runPluginToolbarItem`: the popover of the item opens from `anchor`, or closes when it is open.
    pub fn run_toolbar_item(&mut self, window: &str, plugin: &str, id: &str, anchor: Anchor) {
        let item = (plugin.to_owned(), id.to_owned());
        if self.popover.get(window) == Some(&item) {
            self.popover.remove(window);
        } else {
            self.popover.insert(window.to_owned(), item);
        }
        self.log.push(format!(
            "toolbar {plugin}/{id} at {:.0},{:.0} {:.0}x{:.0}",
            anchor.x, anchor.y, anchor.width, anchor.height
        ));
    }

    /// `siteSwitchRows` (`siteSwitches.ts:27-33`): every switch with its value for the origin of `url`.
    pub fn site_switch_rows(&self, url: &str) -> Vec<SiteSwitchRow> {
        let Some(origin) = switch_origin(url) else {
            return Vec::new();
        };
        self.switches
            .iter()
            .map(|s| SiteSwitchRow {
                plugin: s.plugin.clone(),
                key: s.spec.key.clone(),
                title: s.spec.title.clone(),
                icon: s.spec.icon.clone(),
                on: self.switch_on.contains(&(
                    s.plugin.clone(),
                    s.spec.key.clone(),
                    origin.clone(),
                )),
            })
            .collect()
    }

    /// `setSiteSwitch` (`siteSwitches.ts:35-49`): set a switch for the origin of `url`.
    pub fn set_site_switch(&mut self, plugin: &str, key: &str, url: &str, on: bool) -> bool {
        let Some(origin) = switch_origin(url) else {
            return false;
        };
        if !self
            .switches
            .iter()
            .any(|s| s.plugin == plugin && s.spec.key == key)
        {
            return false;
        }
        let entry = (plugin.to_owned(), key.to_owned(), origin.clone());
        if on {
            self.switch_on.insert(entry);
        } else {
            self.switch_on.remove(&entry);
        }
        self.log.push(format!(
            "switch {plugin}/{key} {} for {origin}",
            if on { "on" } else { "off" }
        ));
        true
    }
}

thread_local! {
    static FIXTURE: RefCell<PluginChromeFixture> = RefCell::new(plugin_chrome_fixture());
}

/// The fixture of this thread.
pub fn fixture() -> PluginChromeFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture of this thread.
pub fn update<T>(f: impl FnOnce(&mut PluginChromeFixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_controls_toggles_the_popover_and_a_missing_action_does_nothing() {
        let mut f = plugin_chrome_fixture();
        f.run_host_action(PageBarButton::SiteControls, WINDOW, "tab-dev");
        assert_eq!(
            f.tab("tab-dev").unwrap().popover,
            Some(PageBarButton::SiteControls)
        );
        f.run_host_action(PageBarButton::SiteControls, WINDOW, "tab-dev");
        assert_eq!(f.tab("tab-dev").unwrap().popover, None);
        f.run_host_action(PageBarButton::Network, WINDOW, "tab-webkit");
        assert_eq!(f.log.len(), 2);
    }

    #[test]
    fn a_switch_is_kept_by_origin() {
        let mut f = plugin_chrome_fixture();
        let url = "https://news.example.com/a";
        assert!(!f.site_switch_rows(url)[1].on);
        assert!(f.set_site_switch("reader", "auto", url, true));
        assert!(f.site_switch_rows("https://news.example.com/b")[1].on);
        assert!(!f.site_switch_rows("https://example.com/")[1].on);
        assert!(f.site_switch_rows("about:blank").is_empty());
    }
}
