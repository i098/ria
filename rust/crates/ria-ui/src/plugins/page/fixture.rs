// Ported from ardia apps/browser/src/state/plugins/hooks.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin page (captain order 2026-11-28: UI first, stores later).
//!
//! [`plugin_page_fixture`] gives what `PluginPage` reads through the hooks of `state/plugins/hooks`,
//! `state/plugins/pages` and `state/browser`: the tab URL, the window eligibility, the listing and active manifest
//! (page spec and panel declarations), the process state and the view tree. The page, path and process of each
//! proof state come from `RIA_PLUGIN_PAGE_SCENE` ([`Scene`]).
//!
//! Changes from Ardia:
//! - The provider holds one plugin, `reader`, and one tab. A store replaces [`PluginPageFixture`] later.
//! - `wakeForFilePage` starts no program: [`PluginPageFixture::wake_for_file_page`] keeps the wake in the provider.
//! - The view and file surfaces mount as [`SurfaceCase`]s of the surface kit, so the kit renderer draws them.

use std::cell::RefCell;

use ria_core::identity::telemetry_wire::Json;
use ria_state::plugins::ProcessState;
use ria_state::shared::plugin_contributions::PanelSpec;
use ria_state::shared::plugin_manifest::{PageSource, PageSpec};
use ria_state::shared::plugin_protocol::PluginNode;

use crate::plugins::surface_kit::fixture::{SurfaceCase, surface_fixture};

/// The plugin of the fixture.
pub const PLUGIN: &str = "reader";
/// The tab that shows the plugin page.
pub const TAB: &str = "tab-plugin-page";
/// The height of the file preview. shortcut: the kit's `WebView` node takes a fixed height; fill the card when
/// Ria has a native plugin page view.
const FILE_HEIGHT: f64 = 480.0;

/// The proof state of the page (`RIA_PLUGIN_PAGE_SCENE`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    /// A view panel selected by the path: the node view.
    #[default]
    Node,
    /// A declared file page with its URL ready.
    File,
    /// A private window: plugins are not available.
    Private,
    /// The plugin is off.
    Off,
    /// The page has no URL yet and the program starts.
    Starting,
    /// The page has no URL and the program crashed.
    Stopped,
}

impl Scene {
    /// The scene of a value of `RIA_PLUGIN_PAGE_SCENE`; an absent or unknown value is [`Scene::Node`].
    pub fn parse(value: &str) -> Scene {
        match value {
            "file" => Scene::File,
            "private" => Scene::Private,
            "off" => Scene::Off,
            "starting" => Scene::Starting,
            "stopped" => Scene::Stopped,
            _ => Scene::Node,
        }
    }
}

/// The parts of a plugin manifest the page reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub title: String,
    /// `manifest.page`.
    pub page: Option<PageSpec>,
    /// `manifest.contributes.panels`.
    pub panels: Vec<PanelSpec>,
}

/// The placeholder of the plugin and browser stores for one plugin page.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginPageFixture {
    pub tab_url: String,
    /// `usePluginWindowEligible`: false in a private window.
    pub eligible: bool,
    /// The manifest of the listing; it stays when the plugin is off.
    pub listing: Manifest,
    pub active: bool,
    pub process: Option<ProcessState>,
    /// The `(name, path)` of each file page the page woke, oldest first.
    pub wakes: Vec<(String, String)>,
}

fn panel(id: &str, title: &str, view: Option<&str>, file: Option<&str>) -> PanelSpec {
    PanelSpec {
        id: id.into(),
        title: title.into(),
        icon: "doc.text".into(),
        mode: "tab",
        file: file.map(Into::into),
        view: view.map(Into::into),
        retain_context: false,
        side: None,
    }
}

fn page_spec() -> PageSpec {
    PageSpec {
        title: "Reader".into(),
        icon: "book".into(),
        source: PageSource {
            file: "views/chart.html".into(),
        },
    }
}

/// The store of `scene`.
pub fn plugin_page_fixture(scene: Scene) -> PluginPageFixture {
    let running = ProcessState::Running {
        run: Default::default(),
        since: Default::default(),
    };
    let view_page = Manifest {
        title: "Reader".into(),
        page: None,
        panels: vec![
            panel("articles", "Articles", Some("articles"), None),
            panel("sidebar", "Sidebar", Some("sidebar"), None),
        ],
    };
    let file_page = Manifest {
        title: "Reader".into(),
        page: Some(page_spec()),
        panels: vec![panel("page", "Chart", None, Some("views/chart.html"))],
    };
    // A page spec with no file panel yet: the page has no URL, so the process decides the notice.
    let waiting_page = Manifest {
        panels: Vec::new(),
        ..file_page.clone()
    };
    let (tab_url, listing, eligible, active, process) = match scene {
        Scene::Node => (
            "ardia://reader?ardiaPanel=articles",
            view_page,
            true,
            true,
            running,
        ),
        Scene::File => ("ardia://reader", file_page, true, true, running),
        Scene::Private => (
            "ardia://reader?ardiaPanel=articles",
            view_page,
            false,
            true,
            running,
        ),
        Scene::Off => (
            "ardia://reader",
            file_page,
            true,
            false,
            ProcessState::Exited,
        ),
        Scene::Starting => (
            "ardia://reader",
            waiting_page,
            true,
            true,
            ProcessState::Starting {
                run: Default::default(),
                since: Default::default(),
            },
        ),
        Scene::Stopped => (
            "ardia://reader",
            waiting_page,
            true,
            true,
            ProcessState::Crashed {
                reason: "exit code 1".into(),
            },
        ),
    };
    PluginPageFixture {
        tab_url: tab_url.into(),
        eligible,
        listing,
        active,
        process: Some(process),
        wakes: Vec::new(),
    }
}

impl PluginPageFixture {
    /// The URL of the tab (`useTab(tabId, t => t.url)`).
    pub fn tab_url(&self, _tab_id: &str) -> &str {
        &self.tab_url
    }

    /// Whether `name` has a listing with page panels or a record (`pluginPageOf`, pageNames.ts:23).
    pub fn has_page(&self, name: &str) -> bool {
        name == PLUGIN
    }

    /// `usePluginPageSpec`: the page of the listing, also when the plugin is off.
    pub fn page_spec(&self, name: &str) -> Option<&PageSpec> {
        self.listing.page.as_ref().filter(|_| name == PLUGIN)
    }

    /// `usePluginManifest` (`activeManifest`): the manifest of an active plugin.
    pub fn manifest(&self, name: &str) -> Option<&Manifest> {
        Some(&self.listing).filter(|_| self.active && name == PLUGIN)
    }

    /// `usePluginProcess`.
    pub fn process(&self, name: &str) -> Option<&ProcessState> {
        self.process.as_ref().filter(|_| name == PLUGIN)
    }

    /// The mounted view `view` of `name` in `tab_id` (`surfaceId = view@tab`, context `{ tabId, panelId }`), with
    /// the tree the surface store gives it.
    pub fn view_case(&self, name: &str, panel: &PanelSpec, tab_id: &str) -> Option<SurfaceCase> {
        let view = panel.view.as_deref()?;
        let gallery = surface_fixture()
            .into_iter()
            .find(|c| c.plugin == name && c.view == view)?;
        Some(SurfaceCase {
            title: gallery.title,
            plugin: gallery.plugin,
            view: gallery.view,
            kind: "panel",
            context: vec![
                ("tabId".into(), Json::String(tab_id.into())),
                ("panelId".into(), Json::String(panel.id.clone())),
            ],
            tree: gallery.tree,
        })
    }

    /// The file page `file` of `name` as a themed `WebView` surface (`PluginFileView`).
    pub fn file_case(&self, name: &str, file: &str, tab_id: &str) -> Option<SurfaceCase> {
        if name != PLUGIN {
            return None;
        }
        let props = vec![
            ("src".into(), Json::String(file.into())),
            ("height".into(), Json::Number(FILE_HEIGHT)),
            ("themed".into(), Json::Bool(true)),
        ];
        Some(SurfaceCase {
            title: "File page",
            plugin: PLUGIN,
            view: "page",
            kind: "panel",
            context: vec![("tabId".into(), Json::String(tab_id.into()))],
            tree: Some(PluginNode {
                r#type: "WebView".into(),
                key: None,
                props,
                children: Vec::new(),
            }),
        })
    }

    /// `wakeForFilePage` (pages.ts:81-86), as the effect of PluginPage.tsx:48-50 runs it: once for each change of
    /// `(name, path)`. The fixture starts no program.
    pub fn wake_for_file_page(&mut self, name: &str, path: &str) {
        let wake = (name.to_owned(), path.to_owned());
        if self.wakes.last() != Some(&wake) {
            self.wakes.push(wake);
        }
    }
}

thread_local! {
    // shortcut: the page state lives here because `Ui` has no field for it; move it into the host state when the
    // plugin store gives the screens their state.
    static FIXTURE: RefCell<PluginPageFixture> = RefCell::new(plugin_page_fixture(Scene::parse(
        &std::env::var("RIA_PLUGIN_PAGE_SCENE").unwrap_or_default(),
    )));
}

/// Runs `f` on the plugin page store of this thread.
pub fn with_fixture<R>(f: impl FnOnce(&mut PluginPageFixture) -> R) -> R {
    FIXTURE.with(|c| f(&mut c.borrow_mut()))
}
