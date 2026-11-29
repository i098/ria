// Ported from ardia apps/browser/src/components/plugins/SurfaceActions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin surface actions (captain order 2026-11-28: UI first, stores later).
//!
//! [`surface_actions_fixture`] gives the node props, the local handler IDs, the form edits and the host shortcut
//! assignments that `state/plugins/surfaces`, `state/plugins/actions` and `state/commands/commandShortcuts` give
//! in Ardia. The URLs and texts are fixtures; nothing here opens a tab, writes the clipboard or calls a plugin.

use std::cell::RefCell;

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use ria_state::shared::plugin_shortcuts::PluginShortcutModifier as M;

use super::actions::{ActionResult, run_action};
use super::form_values::FormValue;
use super::nodes::{RowFrame, RowFrames, actions_in, fuzzy_filter};
use super::shortcuts::{HostShortcut, ShortcutScope, bindings_of};

/// A row of the surface's list, with the fields that the fuzzy search reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub keywords: Vec<String>,
}

/// What the surface shows, and what the stores give it later.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceActionsFixture {
    pub plugin: String,
    pub title: String,
    /// The action panel of the surface (depth 0, registered first).
    pub root: PluginNode,
    /// The form with its fields; its action panel registers at depth 0 after the root.
    pub form: PluginNode,
    pub form_actions: PluginNode,
    /// The action panel of the detail pane (depth 1), registered while the pane shows.
    pub detail: PluginNode,
    pub items: Vec<Item>,
    /// The handlers the plugin registered: an ID and what it does.
    pub handlers: Vec<(String, String)>,
    /// The edits the user made in the form before the surface opened.
    pub edits: Vec<(String, FormValue)>,
    /// The shortcuts the browser's commands hold.
    pub host: Vec<HostShortcut>,
    /// The assignment that "Assign ⌘E to the browser" adds, to show a recalculation.
    pub host_extra: HostShortcut,
}

fn s(v: &str) -> Json {
    Json::String(v.into())
}

fn node(kind: &str, props: Vec<(&str, Json)>, children: Vec<PluginNode>) -> PluginNode {
    PluginNode {
        r#type: kind.into(),
        key: None,
        props: props.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        children: children.into_iter().map(PluginChild::Node).collect(),
    }
}

fn handler(id: &str) -> Json {
    Json::Object(vec![("__handler".into(), s(id))])
}

/// An action with a title, an icon, a shortcut and the props in `extra`.
fn action(title: &str, icon: &str, shortcut: &str, extra: Vec<(&str, Json)>) -> PluginNode {
    let mut props = vec![("title", s(title)), ("icon", s(icon))];
    if !shortcut.is_empty() {
        props.push(("shortcut", s(shortcut)));
    }
    props.extend(extra);
    node("Action", props, Vec::new())
}

fn host(command: &str, key: &str, modifiers: &[M]) -> HostShortcut {
    HostShortcut {
        command: command.into(),
        key: key.into(),
        modifiers: modifiers.to_vec(),
    }
}

fn item(id: &str, title: &str, subtitle: &str, keywords: &[&str]) -> Item {
    Item {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        keywords: keywords.iter().map(|k| (*k).into()).collect(),
    }
}

const ARTICLE: &str = "https://example.com/articles/native-ui-in-rust";

/// The placeholder data of `Route::PluginSurfaceActions`.
pub fn surface_actions_fixture() -> SurfaceActionsFixture {
    let root = node(
        "ActionPanel",
        Vec::new(),
        vec![
            action("Open Article", "globe", "cmd+o", vec![("url", s(ARTICLE))]),
            node(
                "ActionPanelSection",
                vec![("title", s("Share"))],
                vec![
                    action(
                        "Copy Link",
                        "link",
                        "cmd+shift+c",
                        vec![("copy", s(ARTICLE))],
                    ),
                    node(
                        "Fragment",
                        Vec::new(),
                        vec![action(
                            "Archive",
                            "archivebox",
                            "cmd+e",
                            vec![("onAction", handler("h-archive"))],
                        )],
                    ),
                ],
            ),
            action(
                "Bookmark",
                "bookmark",
                "cmd+d",
                vec![("onAction", handler("h-bookmark"))],
            ),
            action(
                "Delete",
                "trash",
                "cmd+shift+x",
                vec![
                    ("destructive", Json::Bool(true)),
                    ("onAction", handler("h-delete")),
                ],
            ),
        ],
    );
    let options = Json::Array(
        [("inbox", "Inbox"), ("later", "Later"), ("done", "Done")]
            .iter()
            .map(|(v, t)| Json::Object(vec![("value".into(), s(v)), ("title".into(), s(t))]))
            .collect(),
    );
    let form = node(
        "Form",
        Vec::new(),
        vec![
            node(
                "TextField",
                vec![
                    ("id", s("note")),
                    ("title", s("Note")),
                    ("defaultValue", s("Read later")),
                ],
                Vec::new(),
            ),
            node(
                "Toggle",
                vec![
                    ("id", s("notify")),
                    ("title", s("Notify me")),
                    ("defaultValue", Json::Bool(true)),
                ],
                Vec::new(),
            ),
            node(
                "Toggle",
                vec![
                    ("id", s("pinned")),
                    ("title", s("Pinned (set by the plugin)")),
                    ("value", Json::Bool(false)),
                ],
                Vec::new(),
            ),
            node(
                "Select",
                vec![
                    ("id", s("folder")),
                    ("title", s("Folder")),
                    ("value", s("archive-2019")),
                    ("options", options),
                ],
                Vec::new(),
            ),
        ],
    );
    let form_actions = node(
        "ActionPanel",
        Vec::new(),
        vec![
            action(
                "Save",
                "checkmark",
                "cmd+s",
                vec![("onAction", handler("h-save"))],
            ),
            action(
                "Open Folder",
                "folder",
                "cmd+o",
                vec![("url", s("https://example.com/folders/later"))],
            ),
        ],
    );
    let detail = node(
        "ActionPanel",
        Vec::new(),
        vec![
            action(
                "Copy Title",
                "doc.on.doc",
                "cmd+shift+c",
                vec![("copy", s("Native UI in Rust"))],
            ),
            action(
                "Mark as Read",
                "checkmark.circle",
                "cmd+r",
                vec![("onAction", handler("h-read"))],
            ),
            action(
                "Share",
                "square.and.arrow.up",
                "cmd+shift+s",
                vec![("onAction", handler("h-share"))],
            ),
        ],
    );
    SurfaceActionsFixture {
        plugin: "reading-list".into(),
        title: "Reading List".into(),
        root,
        form,
        form_actions,
        detail,
        items: vec![
            item(
                "a1",
                "Native UI in Rust",
                "example.com · 12 min",
                &["rune", "gpu"],
            ),
            item(
                "a2",
                "Keyboard shortcuts that do not fight the browser",
                "example.com · 6 min",
                &["keys"],
            ),
            item(
                "a3",
                "Fuzzy search, ranked",
                "example.org · 9 min",
                &["search", "score"],
            ),
            item(
                "a4",
                "Scroll only as far as you must",
                "example.org · 4 min",
                &["reveal", "list"],
            ),
            item(
                "a5",
                "Forms with controlled values",
                "example.net · 7 min",
                &["toggle", "select"],
            ),
            item(
                "a6",
                "Action panels and sections",
                "example.net · 5 min",
                &["menu"],
            ),
            item(
                "a7",
                "Depth and order in shortcut scopes",
                "example.com · 8 min",
                &["conflict"],
            ),
            item(
                "a8",
                "Copy, open, run: three kinds of action",
                "example.com · 3 min",
                &["url", "copy"],
            ),
            item(
                "a9",
                "Destructive buttons in plugin UI",
                "example.org · 2 min",
                &["delete"],
            ),
            item(
                "a10",
                "Icons for every action",
                "example.org · 5 min",
                &["symbol"],
            ),
        ],
        handlers: vec![
            ("h-archive".into(), "Archived the article".into()),
            ("h-bookmark".into(), "Bookmarked the article".into()),
            ("h-delete".into(), "Deleted the article".into()),
            ("h-save".into(), "Saved the form".into()),
            ("h-read".into(), "Marked the article as read".into()),
            ("h-share".into(), "Shared the article".into()),
        ],
        edits: vec![
            ("note".into(), FormValue::Text("Read on the train".into())),
            ("pinned".into(), FormValue::Bool(true)),
        ],
        host: vec![
            host("bookmark", "d", &[M::Command]),
            host("reload", "r", &[M::Command]),
        ],
        host_extra: host("findSelection", "e", &[M::Command]),
    }
}

/// An action panel of the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    Root,
    Form,
    Detail,
}

impl PanelId {
    /// The registration ID and depth of the panel's shortcuts.
    pub fn scope(self) -> (&'static str, i64) {
        match self {
            PanelId::Root => ("root", 0),
            PanelId::Form => ("form", 0),
            PanelId::Detail => ("detail", 1),
        }
    }
}

/// The height of a list row and of the list viewport, in points.
pub const ROW_HEIGHT: f32 = 44.0;
pub const LIST_HEIGHT: f32 = ROW_HEIGHT * 4.0;

/// The state that the placeholder provider changes: the shortcut scope, the search, the open panes, the form
/// edits and the results of the actions.
#[derive(Clone, Debug)]
pub struct SurfaceActionsState {
    pub fixture: SurfaceActionsFixture,
    pub scope: ShortcutScope,
    pub host: Vec<HostShortcut>,
    pub edits: Vec<(String, FormValue)>,
    pub query: String,
    /// The index of the active row in the filtered list.
    pub active: usize,
    pub frames: RowFrames,
    pub detail_open: bool,
    pub menu: Option<PanelId>,
    pub results: Vec<ActionResult>,
}

impl SurfaceActionsState {
    /// The surface as it mounts: the root and form panels register in that order.
    pub fn new(fixture: SurfaceActionsFixture) -> Self {
        let mut state = SurfaceActionsState {
            host: fixture.host.clone(),
            edits: fixture.edits.clone(),
            fixture,
            scope: ShortcutScope::default(),
            query: String::new(),
            active: 0,
            frames: RowFrames {
                viewport: RowFrame {
                    y: 0.0,
                    height: LIST_HEIGHT,
                },
                rows: Default::default(),
            },
            detail_open: false,
            menu: None,
            results: Vec::new(),
        };
        state.mount(PanelId::Root, true);
        state.mount(PanelId::Form, true);
        state.relayout();
        state
    }

    pub fn panel(&self, id: PanelId) -> &PluginNode {
        match id {
            PanelId::Root => &self.fixture.root,
            PanelId::Form => &self.fixture.form_actions,
            PanelId::Detail => &self.fixture.detail,
        }
    }

    /// `useShortcutRegistration`: a panel registers its bindings when it shows and unregisters when it goes.
    pub fn mount(&mut self, id: PanelId, shown: bool) {
        let (key, depth) = id.scope();
        let list = shown.then(|| bindings_of(&actions_in(Some(self.panel(id)))));
        self.scope.register(key, depth, list, &self.host);
    }

    /// The rows that match the search, best first.
    pub fn filtered(&self) -> Vec<&Item> {
        fuzzy_filter(&self.fixture.items, &self.query, |i| {
            let mut fields = vec![Some(i.title.as_str()), Some(i.subtitle.as_str())];
            fields.extend(i.keywords.iter().map(|k| Some(k.as_str())));
            fields
        })
    }

    /// The measured frames of the filtered rows, by item ID.
    pub fn relayout(&mut self) {
        let rows = self
            .filtered()
            .iter()
            .enumerate()
            .map(|(index, item)| {
                (
                    item.id.clone(),
                    RowFrame {
                        y: index as f32 * ROW_HEIGHT,
                        height: ROW_HEIGHT,
                    },
                )
            })
            .collect();
        self.frames.rows = rows;
    }

    /// Run `action` and keep its results; a handler runs when the plugin registered it.
    pub fn run(&mut self, action: &PluginNode) -> bool {
        let handlers = &self.fixture.handlers;
        run_action(
            Some(action),
            |id| handlers.iter().any(|(h, _)| h == id),
            &mut self.results,
        )
    }

    /// Give the extra shortcut to the browser, or take it back; the bindings follow.
    pub fn toggle_host_extra(&mut self) {
        let extra = self.fixture.host_extra.clone();
        match self.host.iter().position(|h| *h == extra) {
            Some(at) => {
                self.host.remove(at);
            }
            None => self.host.push(extra),
        }
        self.scope.reassign(&self.host);
    }

    /// The text of a result line.
    pub fn describe(&self, result: &ActionResult) -> String {
        match result {
            ActionResult::OpenTab(url) => format!("Open a new tab: {url}"),
            ActionResult::Copy(text) => format!("Copy to the clipboard: “{text}”"),
            ActionResult::Fire { handler, ran: true } => self
                .fixture
                .handlers
                .iter()
                .find(|(h, _)| h == handler)
                .map_or_else(|| handler.clone(), |(_, what)| what.clone()),
            ActionResult::Fire {
                handler,
                ran: false,
            } => format!("The plugin has no handler {handler}"),
        }
    }
}

thread_local! {
    // shortcut: one in-memory surface per UI thread; replace with state/plugins/surfaces when it lands.
    static STATE: RefCell<SurfaceActionsState> = RefCell::new(SurfaceActionsState::new(surface_actions_fixture()));
}

/// Read or change the placeholder provider.
pub fn with<R>(f: impl FnOnce(&mut SurfaceActionsState) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::surface_runtime::nodes::{prop, str_};
    use ria_state::shared::plugin_shortcuts::{ShortcutKeyEvent, plugin_shortcut_of};

    fn cmd(key: &str, shift: bool) -> ShortcutKeyEvent {
        ShortcutKeyEvent {
            key: Some(key.into()),
            meta_key: true,
            shift_key: shift,
            ..Default::default()
        }
    }

    fn pressed(state: &SurfaceActionsState, key: &str, shift: bool) -> Option<String> {
        str_(prop(
            state.scope.press(&cmd(key, shift), &state.host)?,
            "title",
        ))
    }

    #[test]
    fn every_fixture_shortcut_parses() {
        let f = surface_actions_fixture();
        for panel in [&f.root, &f.form_actions, &f.detail] {
            for a in actions_in(Some(panel)) {
                assert!(plugin_shortcut_of(prop(a, "shortcut")).is_some(), "{a:?}");
            }
        }
    }

    #[test]
    fn conflicts_resolve_by_host_depth_and_order() {
        let mut state = SurfaceActionsState::new(surface_actions_fixture());
        // ⌘O: the root registered before the form. ⌘D: the browser holds it.
        assert_eq!(pressed(&state, "o", false).as_deref(), Some("Open Article"));
        assert_eq!(pressed(&state, "d", false), None);
        assert_eq!(pressed(&state, "c", true).as_deref(), Some("Copy Link"));
        state.detail_open = true;
        state.mount(PanelId::Detail, true);
        // The detail pane is deeper: its ⇧⌘C loses to the root's; ⌘R is the browser's.
        assert_eq!(pressed(&state, "c", true).as_deref(), Some("Copy Link"));
        assert_eq!(pressed(&state, "r", false), None);
        assert_eq!(pressed(&state, "s", true).as_deref(), Some("Share"));
        state.mount(PanelId::Detail, false);
        assert_eq!(pressed(&state, "s", true), None);
        assert_eq!(pressed(&state, "e", false).as_deref(), Some("Archive"));
        state.toggle_host_extra();
        assert_eq!(pressed(&state, "e", false), None);
        state.toggle_host_extra();
        assert_eq!(pressed(&state, "e", false).as_deref(), Some("Archive"));
    }

    #[test]
    fn search_keeps_score_order_and_frames_follow() {
        let mut state = SurfaceActionsState::new(surface_actions_fixture());
        state.query = "scroll".into();
        state.relayout();
        let ids: Vec<&str> = state.filtered().iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["a4", "a5"], "prefix first, then letters in order");
        state.query.clear();
        state.relayout();
        assert_eq!(state.frames.rows["a2"].y, ROW_HEIGHT);
        assert_eq!(state.frames.rows["a1"].y, 0.0);
        // Row 6 (y 264) is below the 176-point viewport: scroll so its bottom meets the viewport's.
        assert_eq!(
            state.frames.reveal("a7"),
            Some(7.0 * ROW_HEIGHT - LIST_HEIGHT)
        );
        assert_eq!(state.frames.reveal("a6"), None);
        assert_eq!(state.frames.reveal("a1"), Some(0.0));
    }
}
