// Ported from ardia apps/browser/src/components/plugins/PluginSidePanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin side panel: what `state/plugins/surfaces` and `state/plugins/hooks` give
//! `PluginSidePanel` in Ardia (the window's panel, its retained cards, the manifests and the window's eligibility),
//! with the exit state, the width and the drag of the component.
//!
//! Changes from Ardia:
//! - One window. Its state lives in this thread ([`update`]), and the actions change only this provider.
//! - `ensurePluginActivated` records its request in [`SidePanelFixture::activations`]; nothing runs.
//! - The leaving card stays rendered, inert at opacity 0 in a rail of width 0, until the next change, as Rune has
//!   no end callback for the width motion.

use std::cell::RefCell;

use rune::Phase;

use crate::extensions::surfaces::fixture::{rubber_band, unstretch};

/// `SIDE_PANEL` (`plugins/tokens.ts:1`).
pub const MIN_WIDTH: f32 = 320.0;
pub const MAX_WIDTH: f32 = 600.0;
pub const INITIAL_WIDTH: f32 = 380.0;

/// A panel that a manifest declares (`contributes.panels[]`).
#[derive(Clone, Debug, PartialEq)]
pub struct PanelSpec {
    pub id: &'static str,
    pub title: Option<&'static str>,
    pub icon: Option<&'static str>,
    /// A static file of the plugin; without one the panel renders the node view.
    pub file: Option<&'static str>,
    pub view: Option<&'static str>,
    pub retain_context: bool,
}

/// The parts of a plugin manifest the panel reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub plugin: &'static str,
    pub title: &'static str,
    pub icon: Option<&'static str>,
    /// `main != null`: the plugin has a host that a file panel activates.
    pub main: bool,
    pub panels: Vec<PanelSpec>,
}

/// `SidePanel` (`surfaces.ts:13`).
#[derive(Clone, Debug, PartialEq)]
pub struct SidePanel {
    pub plugin: String,
    pub panel_id: String,
    pub generation: u32,
    pub hidden: bool,
}

impl SidePanel {
    /// `panelKeyOf` (`PluginSidePanel.tsx:16`).
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.plugin, self.panel_id, self.generation)
    }

    fn same_panel(&self, other: &SidePanel) -> bool {
        self.plugin == other.plugin && self.panel_id == other.panel_id
    }
}

/// A card the panel draws: `current` shows it, `live` takes input.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub panel: SidePanel,
    pub current: bool,
    pub live: bool,
}

/// The provider of the side panel of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct SidePanelFixture {
    pub manifests: Vec<Manifest>,
    /// `usePluginWindowEligible`: a private or utility window shows no plugin panel.
    pub eligible: bool,
    /// The host's `hidden` prop: the panel keeps its state but draws nothing.
    pub host_hidden: bool,
    /// `sidePanels[windowId]`.
    pub entry: Option<SidePanel>,
    /// `retainedSidePanels[windowId]`.
    pub retained: Vec<SidePanel>,
    /// `exit.card`: the card that fades out after its panel closed.
    pub leaving: Option<SidePanel>,
    /// `savedWidth` and `dragWidth`.
    pub width: f32,
    pub drag_width: Option<f32>,
    drag_rest: Option<f32>,
    generation: u32,
    /// The `ensurePluginActivated` requests, as `plugin onPanel:<id>`.
    pub activations: Vec<String>,
    pub log: Vec<String>,
}

fn manifests() -> Vec<Manifest> {
    vec![
        Manifest {
            plugin: "reader",
            title: "Reader",
            icon: Some("book"),
            main: true,
            panels: vec![PanelSpec {
                id: "summary",
                title: Some("Summary"),
                icon: Some("doc.text"),
                file: Some("views/summary.html"),
                view: None,
                retain_context: true,
            }],
        },
        Manifest {
            plugin: "notes",
            title: "Notes",
            icon: None,
            main: true,
            panels: vec![PanelSpec {
                id: "notes",
                title: None,
                icon: None,
                file: None,
                view: Some("notes-list"),
                retain_context: false,
            }],
        },
        Manifest {
            plugin: "clipper",
            title: "Clipper",
            icon: Some("scissors"),
            main: false,
            panels: vec![
                PanelSpec {
                    id: "clips",
                    title: Some("Clips"),
                    icon: None,
                    file: None,
                    view: None,
                    retain_context: true,
                },
                PanelSpec {
                    id: "gone",
                    title: Some("Old Clips"),
                    icon: None,
                    file: None,
                    view: None,
                    retain_context: false,
                },
            ],
        },
    ]
}

/// `plugin_side_panel_fixture`: the provider at launch. `case` picks what shows (`RIA_PLUGIN_SIDE_PANEL`):
/// `file` (default) the retained Reader file panel over a retained Clipper card, `node` the Notes node panel,
/// `missing` a panel whose declaration went, `wide` the file panel at 560 points, `hidden` the host hiding it,
/// `leaving` the Notes card fading out, `closed` no panel.
pub fn plugin_side_panel_fixture(case: Option<&str>) -> SidePanelFixture {
    let mut f = SidePanelFixture {
        manifests: manifests(),
        eligible: true,
        host_hidden: false,
        entry: None,
        retained: Vec::new(),
        leaving: None,
        width: INITIAL_WIDTH,
        drag_width: None,
        drag_rest: None,
        generation: 0,
        activations: Vec::new(),
        log: Vec::new(),
    };
    f.open("clipper", "clips");
    match case {
        Some("node") => f.open("notes", "notes"),
        Some("missing") => {
            f.open("clipper", "gone");
            f.remove_declaration();
        }
        Some("closed") => f.close(None),
        Some("leaving") => {
            f.open("notes", "notes");
            f.close(None);
        }
        other => {
            f.open("reader", "summary");
            match other {
                Some("wide") => f.width = 560.0,
                Some("hidden") => f.host_hidden = true,
                _ => {}
            }
        }
    }
    f
}

thread_local! {
    // shortcut: the panel lives here because `Ui` has no field for it; move it into the host state when the plugin
    // store (state/plugins/surfaces and hooks) gives the screens their state.
    static FIXTURE: RefCell<SidePanelFixture> =
        RefCell::new(plugin_side_panel_fixture(std::env::var("RIA_PLUGIN_SIDE_PANEL").ok().as_deref()));
}

/// The provider of this thread.
pub fn fixture() -> SidePanelFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the provider of this thread.
pub fn update<T>(f: impl FnOnce(&mut SidePanelFixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

impl SidePanelFixture {
    pub fn manifest(&self, plugin: &str) -> Option<&Manifest> {
        self.manifests.iter().find(|m| m.plugin == plugin)
    }

    /// The declaration of `panel`, or `None` once the manifest drops it.
    pub fn spec(&self, panel: &SidePanel) -> Option<&PanelSpec> {
        self.manifest(&panel.plugin)?
            .panels
            .iter()
            .find(|p| p.id == panel.panel_id)
    }

    /// `panel`: the entry unless it is hidden (`PluginSidePanel.tsx:22`).
    pub fn shown(&self) -> Option<&SidePanel> {
        self.entry.as_ref().filter(|p| !p.hidden)
    }

    /// The exit of `PluginSidePanel.tsx:28-33`: when the shown key changes, the last shown card leaves unless a
    /// new one shows.
    fn settle(&mut self, before: Option<SidePanel>) {
        let now = self.shown().map(SidePanel::key);
        if before.as_ref().map(SidePanel::key) == now {
            return;
        }
        self.leaving = if now.is_some() { None } else { before };
    }

    /// `openPluginSidePanel` (`surfaces.ts:119-130`): a living card of the same panel keeps its generation, and a
    /// panel that retains its context joins the retained cards.
    pub fn open(&mut self, plugin: &str, panel_id: &str) {
        if !self.eligible {
            self.note(format!(
                "{plugin} can't open {panel_id}: the window is not eligible"
            ));
            return;
        }
        let before = self.shown().cloned();
        let probe = SidePanel {
            plugin: plugin.into(),
            panel_id: panel_id.into(),
            generation: 0,
            hidden: false,
        };
        let living = before
            .as_ref()
            .filter(|p| p.same_panel(&probe))
            .or_else(|| self.retained.iter().find(|p| p.same_panel(&probe)))
            .map(|p| p.generation);
        let generation = living.unwrap_or_else(|| {
            self.generation += 1;
            self.generation
        });
        let panel = SidePanel {
            generation,
            ..probe
        };
        let spec = self.spec(&panel).cloned();
        if spec.as_ref().is_some_and(|s| s.retain_context) {
            self.retained.retain(|p| !p.same_panel(&panel));
            self.retained.push(panel.clone());
        }
        if spec.is_some_and(|s| s.file.is_none()) {
            self.note(format!(
                "Mount {} of {plugin} as panel, context {{\"panelId\":\"{panel_id}\"}}",
                panel.key()
            ));
        }
        self.note(format!("Opened {}", panel.key()));
        self.entry = Some(panel);
        self.settle(before);
    }

    /// `closePluginSidePanel` (`surfaces.ts:132-139`): a retained panel only hides; others go.
    pub fn close(&mut self, plugin: Option<&str>) {
        let Some(current) = self.shown().cloned() else {
            return;
        };
        if plugin.is_some_and(|p| p != current.plugin) {
            return;
        }
        let retained = self.retained.iter().any(|p| p.same_panel(&current));
        self.entry = retained.then(|| SidePanel {
            hidden: true,
            ..current.clone()
        });
        self.note(format!(
            "Closed {}{}",
            current.key(),
            if retained { ", kept hidden" } else { "" }
        ));
        self.settle(Some(current));
    }

    /// The plugin of the shown panel drops its declaration from the manifest.
    pub fn remove_declaration(&mut self) {
        let Some(panel) = self.shown().cloned() else {
            return;
        };
        if let Some(m) = self.manifests.iter_mut().find(|m| m.plugin == panel.plugin) {
            m.panels.retain(|p| p.id != panel.panel_id);
        }
        self.note(format!(
            "{} no longer declares {}",
            panel.plugin, panel.panel_id
        ));
    }

    /// `rendered` and `currentKey` (`PluginSidePanel.tsx:57-62`): the retained cards, then the shown and leaving ones
    /// once each.
    pub fn cards(&self) -> Vec<Card> {
        let mut rendered: Vec<SidePanel> = self.retained.clone();
        for extra in [self.shown(), self.leaving.as_ref()].into_iter().flatten() {
            if !rendered.iter().any(|c| c.key() == extra.key()) {
                rendered.push(extra.clone());
            }
        }
        let shown = self.shown().map(SidePanel::key);
        let current = shown
            .clone()
            .or_else(|| self.leaving.as_ref().map(SidePanel::key));
        rendered
            .into_iter()
            .map(|panel| {
                let key = Some(panel.key());
                Card {
                    current: key == current,
                    live: key == shown,
                    panel,
                }
            })
            .collect()
    }

    /// `ensurePluginActivated(plugin, "onPanel:<id>")`: true when this is a new request.
    pub fn ensure_activated(&mut self, plugin: &str, panel_id: &str) -> bool {
        let request = format!("{plugin} onPanel:{panel_id}");
        if self.activations.contains(&request) {
            return false;
        }
        self.note(format!("Activate {request}"));
        self.activations.push(request);
        true
    }

    /// `dragWidth ?? savedWidth`.
    pub fn live_width(&self) -> f32 {
        self.drag_width.unwrap_or(self.width)
    }

    /// `useResizeDrag` with direction −1 (`PluginSidePanel.tsx:49-56`): the drag rubber-bands past 320 and 600 points
    /// and commits the held width on release. A double click restores 380 points (`:71`).
    pub fn resize(&mut self, phase: Phase, dx: f32, clicks: u32) {
        match phase {
            Phase::Down if clicks >= 2 => {
                self.drag_rest = None;
                self.drag_width = None;
                self.width = INITIAL_WIDTH;
            }
            Phase::Down => {
                let rest = unstretch(self.live_width());
                self.drag_rest = Some(rest);
                self.drag_width = Some(rubber_band(rest));
            }
            Phase::Move => {
                if let Some(rest) = self.drag_rest {
                    self.drag_width = Some(rubber_band(rest - dx));
                }
            }
            Phase::Up => {
                if let Some(rest) = self.drag_rest.take() {
                    self.width = rubber_band(rest - dx).clamp(MIN_WIDTH, MAX_WIDTH);
                    self.drag_width = None;
                }
            }
        }
    }

    pub fn note(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(f: &SidePanelFixture) -> Vec<(String, bool, bool)> {
        f.cards()
            .into_iter()
            .map(|c| (c.panel.key(), c.current, c.live))
            .collect()
    }

    #[test]
    fn retained_cards_keep_generation_and_never_duplicate() {
        let mut f = plugin_side_panel_fixture(None);
        assert_eq!(
            keys(&f),
            [
                ("clipper:clips:1".to_string(), false, false),
                ("reader:summary:2".to_string(), true, true)
            ]
        );
        f.close(None);
        assert!(f.entry.as_ref().is_some_and(|p| p.hidden));
        assert_eq!(
            f.leaving.as_ref().map(SidePanel::key).as_deref(),
            Some("reader:summary:2")
        );
        assert_eq!(
            keys(&f),
            [
                ("clipper:clips:1".to_string(), false, false),
                ("reader:summary:2".to_string(), true, false)
            ]
        );
        f.open("reader", "summary");
        assert_eq!(
            f.shown().map(SidePanel::key).as_deref(),
            Some("reader:summary:2")
        );
        assert_eq!(f.leaving, None);
    }

    #[test]
    fn closing_a_plain_panel_drops_it_and_leaves_it_fading() {
        let mut f = plugin_side_panel_fixture(Some("node"));
        f.close(Some("reader"));
        assert!(f.shown().is_some());
        f.close(Some("notes"));
        assert_eq!(f.entry, None);
        assert_eq!(
            keys(&f),
            [
                ("clipper:clips:1".to_string(), false, false),
                ("notes:notes:2".to_string(), true, false)
            ]
        );
        f.open("notes", "notes");
        assert_eq!(
            f.shown().map(SidePanel::key).as_deref(),
            Some("notes:notes:3")
        );
    }

    #[test]
    fn ineligible_window_opens_nothing() {
        let mut f = plugin_side_panel_fixture(Some("closed"));
        f.eligible = false;
        f.open("notes", "notes");
        assert_eq!(f.shown(), None);
    }

    #[test]
    fn resize_clamps_on_release_and_double_click_restores() {
        let mut f = plugin_side_panel_fixture(None);
        f.resize(Phase::Down, 0.0, 1);
        f.resize(Phase::Move, -500.0, 1);
        assert!(f.live_width() > MAX_WIDTH);
        f.resize(Phase::Up, -500.0, 1);
        assert_eq!(f.width, MAX_WIDTH);
        f.resize(Phase::Down, 0.0, 1);
        f.resize(Phase::Up, 400.0, 1);
        assert_eq!(f.width, MIN_WIDTH);
        f.resize(Phase::Down, 0.0, 2);
        assert_eq!(f.width, INITIAL_WIDTH);
    }

    #[test]
    fn activation_is_requested_once() {
        let mut f = plugin_side_panel_fixture(None);
        assert!(f.ensure_activated("reader", "summary"));
        assert!(!f.ensure_activated("reader", "summary"));
    }
}
