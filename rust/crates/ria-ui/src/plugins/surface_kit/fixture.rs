// Ported from ardia apps/browser/src/components/plugins/PluginSurface.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of the plugin surfaces (captain order 2026-11-28: UI first, stores later).
//!
//! [`surface_fixture`] gives the trees by plugin, view and kind that `state/plugins/surfaces` gives in Ardia.
//! [`SurfaceKitUi`] stands in for `mountPluginSurface`, `unmountPluginSurface`, `nextSurfaceInstanceId` and
//! `dispatchPluginSurfaceEvent` of `state/plugins/actions`: it keeps the mounted instances, the local edits and a
//! log of what each action and handler would do. Nothing runs a plugin, opens a tab or reads a file.
//!
//! Changes from Ardia:
//! - The provider keeps the local state of the nodes (list query and selection, form edits, collapsed sections)
//!   by instance and node path, because a Rune view has no `useState`. Unmounting drops it with the instance.
//! - The effects that Ardia runs after a render (the selection report of a list, the shortcut registrations)
//!   write to [`Effects`], which the view reaches through a shared cell.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use rune::TextEdit;

use crate::plugins::surface_runtime::actions::{ActionResult, run_action};
use crate::plugins::surface_runtime::form_values::FormValue;
use crate::plugins::surface_runtime::shortcuts::ShortcutScope;
use crate::ui::controls::{Knob, Lit};

/// The window every gallery surface mounts in.
pub const WINDOW: &str = "window-1";
/// The lines of the action log the provider keeps.
const LOG_KEPT: usize = 40;

/// One case of the gallery: a view of a plugin and the tree it renders.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceCase {
    pub title: &'static str,
    pub plugin: &'static str,
    pub view: &'static str,
    pub kind: &'static str,
    pub context: Vec<(String, Json)>,
    /// `None` until the plugin sends a tree: the surface shows that it loads.
    pub tree: Option<PluginNode>,
}

/// What a plugin file view gets from the plugin store (PluginFileView.tsx:23-27): the files of the plugin, its
/// network grant, its folder, whether the user approved it, and the ID of its current run.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginFiles {
    pub plugin: &'static str,
    pub files: &'static [&'static str],
    pub network: bool,
    pub folder_id: &'static str,
    pub approved: bool,
    pub run: u32,
}

/// The file grants of the fixture plugins.
pub fn plugin_files(plugin: &str) -> PluginFiles {
    match plugin {
        "reader" => PluginFiles {
            plugin: "reader",
            files: &["views/chart.html", "views/summary.html"],
            network: false,
            folder_id: "folder-reader",
            approved: true,
            run: 3,
        },
        _ => PluginFiles {
            plugin: "notes",
            files: &[],
            network: true,
            folder_id: "folder-notes",
            approved: false,
            run: 1,
        },
    }
}

/// A mounted surface: its scope and its instance (PluginSurface.tsx:79-82).
#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub plugin: String,
    pub view: String,
    pub kind: String,
    pub window: String,
    pub context: Vec<(String, Json)>,
    pub instance: String,
}

/// The light or dark scheme of the gallery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    System,
    Light,
    Dark,
}

/// An open action menu: its actions and where it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub instance: String,
    pub actions: Vec<PluginNode>,
    pub top: f32,
}

/// What the view writes as it renders, as Ardia's effects and refs do.
#[derive(Default)]
pub struct Effects {
    /// The effective selection each list reported last.
    pub notified: HashMap<String, Option<String>>,
    /// The lists whose next selection change the user made.
    pub user_picked: HashSet<String>,
    /// The shortcut registrations of each instance in the last render.
    pub scopes: HashMap<String, ShortcutScope>,
    /// The switch handles and button hover handles by node key.
    pub knobs: HashMap<String, Knob>,
    pub lits: HashMap<String, Lit>,
    /// What the actions and handlers did, oldest first.
    pub log: Vec<String>,
    /// The text each text field showed in the last render, to fire `onChange` once per change.
    pub texts: HashMap<String, String>,
}

/// The state of the gallery and of the provider. It lives in the window's `Ui`, because the text fields bind to
/// the host state.
#[derive(Clone)]
pub struct SurfaceKitUi {
    pub cases: Vec<SurfaceCase>,
    /// The case the page area shows; the last case is the sidebar.
    pub page: usize,
    pub scheme: Scheme,
    pub mounts: Vec<Mount>,
    next_instance: u32,
    /// The text of the text fields and list searches, by node key.
    pub edits: HashMap<String, TextEdit>,
    /// The search text prop each list search last took.
    pub seen_search: HashMap<String, String>,
    /// The toggle and select edits, by field key.
    pub values: HashMap<String, FormValue>,
    /// The flipped disclosure of sections and items, by node key.
    pub flipped: HashSet<String>,
    /// The chosen row of each list, by node key.
    pub selected: HashMap<String, String>,
    /// The node key under the pointer.
    pub hover: Option<String>,
    pub menu: Option<Menu>,
    pub effects: Rc<RefCell<Effects>>,
}

impl Default for SurfaceKitUi {
    fn default() -> Self {
        let mut ui = SurfaceKitUi {
            cases: surface_fixture(),
            page: 0,
            scheme: Scheme::System,
            mounts: Vec::new(),
            next_instance: 0,
            edits: HashMap::new(),
            seen_search: HashMap::new(),
            values: HashMap::new(),
            flipped: HashSet::new(),
            selected: HashMap::new(),
            hover: None,
            menu: None,
            effects: Rc::default(),
        };
        ui.mount(0);
        ui.mount(ui.sidebar_case());
        ui
    }
}

impl SurfaceKitUi {
    /// The case the sidebar shows.
    pub fn sidebar_case(&self) -> usize {
        self.cases.len() - 1
    }

    /// `nextSurfaceInstanceId` and `mountPluginSurface`: a new instance of case `index`.
    pub fn mount(&mut self, index: usize) {
        let case = &self.cases[index];
        self.next_instance += 1;
        let mount = Mount {
            plugin: case.plugin.into(),
            view: case.view.into(),
            kind: case.kind.into(),
            window: WINDOW.into(),
            context: case.context.clone(),
            instance: format!("{}#{}", case.view, self.next_instance),
        };
        self.log(format!(
            "Mount {} of {} as {} in {}, context {}",
            mount.instance,
            mount.plugin,
            mount.kind,
            mount.window,
            Json::Object(mount.context.clone()).stringify()
        ));
        self.mounts.push(mount);
    }

    /// `unmountPluginSurface`: drop the instance of case `index`, its local state and its actions.
    pub fn unmount(&mut self, index: usize) {
        let Some(at) = self.mount_of(index) else {
            return;
        };
        let mount = self.mounts.remove(at);
        let prefix = format!("{}/", mount.instance);
        self.edits.retain(|k, _| !k.starts_with(&prefix));
        self.seen_search.retain(|k, _| !k.starts_with(&prefix));
        self.values.retain(|k, _| !k.starts_with(&prefix));
        self.flipped.retain(|k| !k.starts_with(&prefix));
        self.selected.retain(|k, _| !k.starts_with(&prefix));
        if self
            .menu
            .as_ref()
            .is_some_and(|m| m.instance == mount.instance)
        {
            self.menu = None;
        }
        {
            let mut fx = self.effects.borrow_mut();
            fx.scopes.remove(&mount.instance);
            fx.notified.retain(|k, _| !k.starts_with(&prefix));
            fx.user_picked.retain(|k| !k.starts_with(&prefix));
            fx.knobs.retain(|k, _| !k.starts_with(&prefix));
            fx.lits.retain(|k, _| !k.starts_with(&prefix));
            fx.texts.retain(|k, _| !k.starts_with(&prefix));
        }
        self.log(format!("Unmount {} of {}", mount.instance, mount.plugin));
    }

    /// Show case `index` in the page area: the old view unmounts and the new one mounts.
    pub fn show_page(&mut self, index: usize) {
        if index == self.page {
            return;
        }
        self.unmount(self.page);
        self.page = index;
        self.mount(index);
    }

    /// The mount of case `index`, matched by its scope.
    pub fn mount_of(&self, index: usize) -> Option<usize> {
        let case = &self.cases[index];
        self.mounts.iter().position(|m| {
            m.plugin == case.plugin
                && m.view == case.view
                && m.kind == case.kind
                && m.window == WINDOW
                && m.context == case.context
        })
    }

    /// Add a line to the action log.
    pub fn log(&self, line: String) {
        let mut fx = self.effects.borrow_mut();
        fx.log.push(line);
        let over = fx.log.len().saturating_sub(LOG_KEPT);
        fx.log.drain(..over);
    }

    /// `dispatchPluginSurfaceEvent`: what the handler would get. False when `handler` is no handler reference.
    pub fn fire(
        &self,
        instance: &str,
        handler: Option<&str>,
        args: &[Json],
        gesture: bool,
    ) -> bool {
        let Some(handler) = handler else {
            return false;
        };
        let args: Vec<String> = args.iter().map(Json::stringify).collect();
        let how = if gesture { "" } else { ", no gesture" };
        self.log(format!(
            "{instance} fires {handler}({}){how}",
            args.join(", ")
        ));
        true
    }

    /// `useRunAction`: what `action` does, logged.
    pub fn run(&self, instance: &str, action: &PluginNode) -> bool {
        let mut results = Vec::new();
        let ran = run_action(Some(action), |_| true, &mut results);
        for result in results {
            self.log(match result {
                ActionResult::OpenTab(url) => format!("{instance} opens a new tab: {url}"),
                ActionResult::Copy(text) => format!("{instance} copies “{text}”"),
                ActionResult::Fire { handler, .. } => format!("{instance} fires {handler}()"),
            });
        }
        ran
    }

    /// `newTab` of a link or a metadata row.
    pub fn open_tab(&self, instance: &str, url: &str) {
        self.log(format!("{instance} opens a new tab: {url}"));
    }

    /// The text of the field keyed `key`; a new one starts with `initial`.
    pub fn edit(&mut self, key: &str, initial: &str) -> &mut TextEdit {
        self.edits
            .entry(key.to_owned())
            .or_insert_with(|| TextEdit::new(initial))
    }

    /// The search of the list keyed `key`: a new search text prop replaces what the user typed (SurfaceList.tsx:49).
    pub fn search(&mut self, key: &str, prop: Option<&str>) -> &mut TextEdit {
        if let Some(prop) = prop
            && self.seen_search.get(key).map(String::as_str) != Some(prop)
        {
            self.seen_search.insert(key.to_owned(), prop.to_owned());
            self.edits.insert(key.to_owned(), TextEdit::new(prop));
        }
        self.edit(key, prop.unwrap_or(""))
    }

    /// Flip the disclosure of the section or item keyed `key`.
    pub fn flip(&mut self, key: &str) {
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_owned());
        }
    }

    /// Change the search text prop of the page's list, as a plugin update does.
    pub fn push_search_text(&mut self, text: &str) {
        let Some(tree) = self.cases[self.page].tree.as_mut() else {
            return;
        };
        if let Some(list) = find_type(tree, "List") {
            set_prop(list, "searchText", Json::String(text.into()));
            self.log(format!("The plugin sets the search text to “{text}”"));
        }
    }
}

fn find_type<'a>(node: &'a mut PluginNode, kind: &str) -> Option<&'a mut PluginNode> {
    if node.r#type == kind {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| match c {
        PluginChild::Node(n) => find_type(n, kind),
        PluginChild::Text(_) => None,
    })
}

fn set_prop(node: &mut PluginNode, key: &str, value: Json) {
    match node.props.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => node.props.push((key.into(), value)),
    }
}

fn s(v: &str) -> Json {
    Json::String(v.into())
}

fn b(v: bool) -> Json {
    Json::Bool(v)
}

fn n(v: f64) -> Json {
    Json::Number(v)
}

fn handler(id: &str) -> Json {
    Json::Object(vec![("__handler".into(), s(id))])
}

fn obj(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn node(kind: &str, props: Vec<(&str, Json)>, children: Vec<PluginChild>) -> PluginNode {
    PluginNode {
        r#type: kind.into(),
        key: None,
        props: props.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        children,
    }
}

fn child(kind: &str, props: Vec<(&str, Json)>, children: Vec<PluginChild>) -> PluginChild {
    PluginChild::Node(node(kind, props, children))
}

fn text(t: &str) -> PluginChild {
    PluginChild::Text(t.into())
}

fn tree(n: PluginChild) -> Json {
    match n {
        PluginChild::Node(n) => node_json(n),
        PluginChild::Text(t) => s(&t),
    }
}

/// A node as a prop value, the way `detail`, `actions` and `emptyView` carry one.
fn node_json(node: PluginNode) -> Json {
    obj(vec![
        ("type", s(&node.r#type)),
        ("props", Json::Object(node.props)),
        (
            "children",
            Json::Array(node.children.into_iter().map(tree).collect()),
        ),
    ])
}

fn action(title: &str, icon: &str, shortcut: &str, extra: Vec<(&str, Json)>) -> PluginChild {
    let mut props = vec![("title", s(title)), ("icon", s(icon))];
    if !shortcut.is_empty() {
        props.push(("shortcut", s(shortcut)));
    }
    props.extend(extra);
    child("Action", props, Vec::new())
}

fn panel(actions: Vec<PluginChild>) -> Json {
    node_json(node("ActionPanel", Vec::new(), actions))
}

fn item(
    id: &str,
    title: &str,
    subtitle: &str,
    icon: &str,
    extra: Vec<(&str, Json)>,
) -> PluginChild {
    let mut props = vec![
        ("id", s(id)),
        ("title", s(title)),
        ("subtitle", s(subtitle)),
        ("icon", s(icon)),
    ];
    props.extend(extra);
    child("ListItem", props, Vec::new())
}

const ARTICLE: &str = "https://example.com/articles/native-ui-in-rust";

fn detail(markdown: &str, rows: Vec<Json>) -> Json {
    node_json(node(
        "Detail",
        vec![
            ("markdown", s(markdown)),
            ("metadata", Json::Array(rows)),
            (
                "actions",
                panel(vec![action("Open", "globe", "", vec![("url", s(ARTICLE))])]),
            ),
        ],
        Vec::new(),
    ))
}

fn meta(label: &str, text: &str, extra: Vec<(&str, Json)>) -> Json {
    let mut fields = vec![("label", s(label)), ("text", s(text))];
    fields.extend(extra);
    obj(fields)
}

fn list_case() -> PluginNode {
    let row_actions = panel(vec![
        action("Open Article", "globe", "cmd+o", vec![("url", s(ARTICLE))]),
        action(
            "Copy Link",
            "link",
            "cmd+shift+c",
            vec![("copy", s(ARTICLE))],
        ),
        action(
            "Archive",
            "archivebox",
            "cmd+e",
            vec![("onAction", handler("h-archive"))],
        ),
    ]);
    let article = detail(
        "# Native UI in Rust\nA **fast** shell with *one* renderer. See [the notes](https://example.com/notes).\n\n- Rune draws every view\n  - one tree\n- `ria-ui` owns the screens",
        vec![
            meta("Author", "Mantra Patel", vec![("icon", s("person"))]),
            meta("Source", "example.com", vec![("url", s(ARTICLE))]),
            meta("Status", "Unread", vec![("tone", s("accent"))]),
        ],
    );
    let note = detail(
        "## Reading list\n> Keep the list short.\n\n1. Rune\n2. Parley",
        vec![meta("Saved", "Yesterday", Vec::new())],
    );
    node(
        "List",
        vec![
            ("searchBarPlaceholder", s("Search articles")),
            ("isShowingDetail", b(true)),
            ("onSelectionChange", handler("h-selection")),
            ("onSearchTextChange", handler("h-search")),
            (
                "actions",
                panel(vec![action(
                    "New Article",
                    "plus",
                    "cmd+n",
                    vec![("onAction", handler("h-new"))],
                )]),
            ),
        ],
        vec![
            child(
                "ListSection",
                vec![("title", s("Today")), ("subtitle", s("3 items"))],
                vec![
                    item(
                        "a1",
                        "Native UI in Rust",
                        "example.com",
                        "doc.text",
                        vec![
                            ("detail", article.clone()),
                            ("actions", row_actions.clone()),
                            ("keywords", Json::Array(vec![s("rune"), s("renderer")])),
                            (
                                "accessories",
                                Json::Array(vec![
                                    obj(vec![("tag", s("New")), ("tone", s("accent"))]),
                                    obj(vec![("text", s("5 min"))]),
                                ]),
                            ),
                        ],
                    ),
                    item(
                        "a2",
                        "Reading list",
                        "notes",
                        "bookmark",
                        vec![
                            ("detail", note.clone()),
                            ("badge", s("2")),
                            ("onSelect", handler("h-open-reading")),
                        ],
                    ),
                    item(
                        "a3",
                        "Archive policy",
                        "settings",
                        "archivebox",
                        vec![
                            ("detail", note.clone()),
                            (
                                "accessories",
                                Json::Array(vec![obj(vec![
                                    ("icon", s("star")),
                                    ("tone", s("warning")),
                                    ("tooltip", s("Starred")),
                                ])]),
                            ),
                        ],
                    ),
                ],
            ),
            child(
                "ListSection",
                Vec::new(),
                vec![
                    item(
                        "b1",
                        "Parley text layout",
                        "github.com",
                        "globe",
                        vec![("detail", article.clone()), ("actions", row_actions)],
                    ),
                    item(
                        "b2",
                        "Spring motion notes",
                        "blog",
                        "sparkles",
                        vec![("detail", note)],
                    ),
                ],
            ),
            child(
                "ListSection",
                vec![("title", s("Older"))],
                (1..=8)
                    .map(|i| {
                        item(
                            &format!("c{i}"),
                            &format!("Saved page {i}"),
                            "archive",
                            "doc",
                            vec![("detail", article.clone())],
                        )
                    })
                    .collect(),
            ),
        ],
    )
}

fn field(kind: &str, id: &str, title: &str, extra: Vec<(&str, Json)>) -> PluginChild {
    let mut props = vec![("id", s(id)), ("title", s(title))];
    props.extend(extra);
    child(kind, props, Vec::new())
}

fn options(pairs: &[(&str, &str)]) -> Json {
    Json::Array(
        pairs
            .iter()
            .map(|(v, t)| obj(vec![("value", s(v)), ("title", s(t))]))
            .collect(),
    )
}

fn form_case() -> PluginNode {
    node(
        "Form",
        vec![
            ("onSubmit", handler("h-save")),
            ("submitTitle", s("Save Note")),
            (
                "actions",
                panel(vec![action(
                    "Discard",
                    "trash",
                    "",
                    vec![("onAction", handler("h-discard")), ("destructive", b(true))],
                )]),
            ),
        ],
        vec![
            field(
                "TextField",
                "title",
                "Title",
                vec![
                    ("placeholder", s("A short title")),
                    ("autoFocus", b(true)),
                    ("defaultValue", s("Rune notes")),
                ],
            ),
            field(
                "TextField",
                "body",
                "Note",
                vec![("multiline", b(true)), ("info", s("Markdown works here."))],
            ),
            field(
                "PasswordField",
                "token",
                "Access token",
                vec![
                    ("error", s("The token has expired.")),
                    ("defaultValue", s("secret")),
                ],
            ),
            field(
                "TextField",
                "owner",
                "Owner",
                vec![("value", s("Mantra")), ("disabled", b(true))],
            ),
            field(
                "Toggle",
                "pinned",
                "Pinned",
                vec![
                    ("label", s("Pin to the sidebar")),
                    ("info", s("Pinned notes stay on top.")),
                ],
            ),
            field(
                "Toggle",
                "shared",
                "Shared",
                vec![("label", s("Share with the team")), ("disabled", b(true))],
            ),
            field(
                "Select",
                "folder",
                "Folder",
                vec![(
                    "options",
                    options(&[
                        ("inbox", "Inbox"),
                        ("work", "Work"),
                        ("later", "Read Later"),
                    ]),
                )],
            ),
            field(
                "Select",
                "empty",
                "Hidden select",
                vec![("options", Json::Array(Vec::new()))],
            ),
        ],
    )
}

const MARKDOWN: &str = "# Surface parts\n## Markdown\nText with **bold**, *italic*, `code` and [a link](https://example.com/docs).\n\n> A quote with a **strong** word.\n\n1. First\n2. Second\n   - nested\n\n---\n\n```rust\nfn main() { println!(\"a long line of code that scrolls sideways in its block, as Ardia's horizontal scroll view does\"); }\n```";

fn basics_case() -> PluginNode {
    let row = |children: Vec<PluginChild>| {
        child(
            "Box",
            vec![
                ("direction", s("row")),
                ("gap", s("s")),
                ("align", s("center")),
                ("wrap", b(true)),
            ],
            children,
        )
    };
    node(
        "Box",
        vec![("gap", s("l")), ("padding", s("m"))],
        vec![
            child("Markdown", vec![("markdown", s(MARKDOWN))], Vec::new()),
            child(
                "Divider",
                vec![("label", s("Text")), ("spacing", s("s"))],
                Vec::new(),
            ),
            child(
                "Text",
                vec![("weight", s("semibold")), ("size", s("title"))],
                vec![text("A semibold title")],
            ),
            child(
                "Text",
                vec![("tone", s("secondary")), ("lines", n(1.0))],
                vec![text(
                    "A secondary line that stops after one line because the plugin asks for a line limit of one, so the rest fades.",
                )],
            ),
            child(
                "Text",
                vec![
                    ("monospace", b(true)),
                    ("selectable", b(true)),
                    ("align", s("center")),
                ],
                vec![text("selectable fixed-width text")],
            ),
            child("Divider", Vec::new(), Vec::new()),
            row(vec![
                child("Badge", vec![("tone", s("accent"))], vec![text("Accent")]),
                child("Badge", vec![("tone", s("success"))], vec![text("Done")]),
                child(
                    "Badge",
                    vec![("tone", s("destructive"))],
                    vec![text("Failed")],
                ),
                child("Badge", Vec::new(), vec![text("Chip")]),
                child("Badge", Vec::new(), Vec::new()),
            ]),
            row(vec![
                child(
                    "Button",
                    vec![
                        ("title", s("Default")),
                        ("icon", s("star")),
                        ("onPress", handler("h-default")),
                    ],
                    Vec::new(),
                ),
                child(
                    "Button",
                    vec![
                        ("title", s("Primary")),
                        ("variant", s("primary")),
                        ("onPress", handler("h-primary")),
                    ],
                    Vec::new(),
                ),
                child(
                    "Button",
                    vec![
                        ("title", s("Plain")),
                        ("variant", s("plain")),
                        ("onPress", handler("h-plain")),
                    ],
                    Vec::new(),
                ),
                child(
                    "Button",
                    vec![
                        ("title", s("Delete")),
                        ("tone", s("destructive")),
                        ("onPress", handler("h-delete")),
                    ],
                    Vec::new(),
                ),
                child(
                    "Button",
                    vec![
                        ("title", s("Syncing")),
                        ("loading", b(true)),
                        ("onPress", handler("h-sync")),
                    ],
                    Vec::new(),
                ),
            ]),
            child(
                "Progress",
                vec![
                    ("value", n(3.0)),
                    ("total", n(8.0)),
                    ("label", s("Imported")),
                ],
                Vec::new(),
            ),
            child(
                "Progress",
                vec![
                    ("value", n(2.0)),
                    ("total", n(0.0)),
                    ("label", s("Nothing to import")),
                    ("tone", s("warning")),
                ],
                Vec::new(),
            ),
            child(
                "Box",
                vec![
                    ("background", s("subtle")),
                    ("radius", s("m")),
                    ("padding", s("m")),
                    ("onPress", handler("h-card")),
                ],
                vec![child(
                    "Text",
                    Vec::new(),
                    vec![text("A pressable box with a subtle fill")],
                )],
            ),
            child(
                "Popover",
                vec![("title", s("Popover")), ("height", n(120.0))],
                vec![child(
                    "Text",
                    vec![("tone", s("secondary"))],
                    vec![text("Popover content keeps to its height.")],
                )],
            ),
            child(
                "ActionPanel",
                Vec::new(),
                vec![
                    action(
                        "Share",
                        "square.and.arrow.up",
                        "cmd+s",
                        vec![("copy", s(ARTICLE))],
                    ),
                    action(
                        "Remove",
                        "trash",
                        "",
                        vec![("onAction", handler("h-remove")), ("destructive", b(true))],
                    ),
                ],
            ),
            child(
                "Action",
                vec![
                    ("title", s("Star")),
                    ("icon", s("star")),
                    ("shortcut", s("cmd+j")),
                    ("onAction", handler("h-star")),
                ],
                Vec::new(),
            ),
            child(
                "EmptyState",
                vec![
                    ("icon", s("tray")),
                    ("title", s("No highlights")),
                    ("description", s("Select text on a page to keep it here.")),
                    (
                        "actions",
                        node_json(node(
                            "Button",
                            vec![("title", s("Learn More")), ("onPress", handler("h-learn"))],
                            Vec::new(),
                        )),
                    ),
                ],
                Vec::new(),
            ),
            child(
                "Unknown",
                Vec::new(),
                vec![child(
                    "Text",
                    Vec::new(),
                    vec![text("An unknown node shows its children.")],
                )],
            ),
        ],
    )
}

fn files_case() -> PluginNode {
    node(
        "Box",
        vec![("gap", s("m")), ("padding", s("m"))],
        vec![
            child(
                "WebView",
                vec![
                    ("src", s("views/chart.html")),
                    ("height", n(220.0)),
                    ("onMessage", handler("h-message")),
                ],
                Vec::new(),
            ),
            child(
                "WebView",
                vec![("src", s("views/summary.html")), ("themed", b(false))],
                Vec::new(),
            ),
            child(
                "WebView",
                vec![("src", s("views/missing.html"))],
                Vec::new(),
            ),
        ],
    )
}

fn sidebar_item(
    title: &str,
    icon: &str,
    extra: Vec<(&str, Json)>,
    nested: Vec<PluginChild>,
) -> PluginChild {
    let mut props = vec![("title", s(title)), ("icon", s(icon))];
    props.extend(extra);
    child("SidebarItem", props, nested)
}

fn sidebar_case() -> PluginNode {
    node(
        "SidebarView",
        vec![
            ("title", s("Notes")),
            ("isLoading", b(true)),
            (
                "actions",
                panel(vec![action(
                    "New Note",
                    "plus",
                    "cmd+shift+n",
                    vec![("onAction", handler("h-new-note"))],
                )]),
            ),
        ],
        vec![
            child(
                "SidebarSection",
                vec![
                    ("title", s("Pinned")),
                    (
                        "actions",
                        panel(vec![action(
                            "Unpin All",
                            "pin",
                            "",
                            vec![("onAction", handler("h-unpin"))],
                        )]),
                    ),
                ],
                vec![
                    sidebar_item(
                        "Rune notes",
                        "doc.text",
                        vec![
                            ("selected", b(true)),
                            ("badge", s("3")),
                            ("onPress", handler("h-rune")),
                        ],
                        Vec::new(),
                    ),
                    sidebar_item(
                        "Projects",
                        "folder",
                        vec![("subtitle", s("2 notes"))],
                        vec![
                            sidebar_item(
                                "Ria",
                                "globe",
                                vec![("onPress", handler("h-ria"))],
                                Vec::new(),
                            ),
                            sidebar_item(
                                "Ardia",
                                "star",
                                vec![
                                    ("tone", s("warning")),
                                    ("badge", s("!")),
                                    (
                                        "actions",
                                        panel(vec![action(
                                            "Open",
                                            "globe",
                                            "",
                                            vec![("url", s(ARTICLE))],
                                        )]),
                                    ),
                                ],
                                Vec::new(),
                            ),
                        ],
                    ),
                ],
            ),
            child(
                "SidebarSection",
                vec![("title", s("Archive")), ("defaultCollapsed", b(true))],
                vec![sidebar_item(
                    "Old note",
                    "archivebox",
                    Vec::new(),
                    Vec::new(),
                )],
            ),
            child(
                "SidebarSection",
                vec![("title", s("Fixed")), ("collapsible", b(false))],
                vec![sidebar_item(
                    "Settings",
                    "gearshape",
                    Vec::new(),
                    Vec::new(),
                )],
            ),
        ],
    )
}

/// The trees of the gallery by plugin, view and kind. The last case is the sidebar view.
pub fn surface_fixture() -> Vec<SurfaceCase> {
    let case = |title, plugin, view, kind, tree| SurfaceCase {
        title,
        plugin,
        view,
        kind,
        context: vec![("url".into(), s(ARTICLE))],
        tree,
    };
    vec![
        case(
            "List and detail",
            "reader",
            "articles",
            "panel",
            Some(list_case()),
        ),
        case("Form", "notes", "compose", "panel", Some(form_case())),
        case(
            "Basics and Markdown",
            "reader",
            "parts",
            "panel",
            Some(basics_case()),
        ),
        case(
            "File previews",
            "reader",
            "files",
            "panel",
            Some(files_case()),
        ),
        case("Loading", "reader", "slow", "popover", None),
        case(
            "Sidebar",
            "notes",
            "sidebar",
            "sidebar",
            Some(sidebar_case()),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounts_are_scoped_and_unmount_drops_local_state() {
        let mut ui = SurfaceKitUi::default();
        assert_eq!(ui.mounts.len(), 2, "the page and the sidebar mount");
        let first = ui.mounts[0].instance.clone();
        ui.edit(&format!("{first}/0"), "typed");
        ui.show_page(1);
        assert!(ui.mount_of(0).is_none());
        assert!(ui.mount_of(1).is_some());
        assert!(
            ui.edits
                .keys()
                .all(|k| !k.starts_with(&format!("{first}/")))
        );
        ui.show_page(0);
        let again = &ui.mounts[ui.mount_of(0).unwrap()].instance;
        assert_ne!(*again, first, "a new mount is a new instance");
    }

    #[test]
    fn a_new_search_prop_replaces_the_typed_text() {
        let mut ui = SurfaceKitUi::default();
        ui.search("l", None).replace_text("typed");
        assert_eq!(ui.search("l", None).text, "typed");
        assert_eq!(ui.search("l", Some("rune")).text, "rune");
        ui.search("l", Some("rune")).replace_text("rune x");
        assert_eq!(
            ui.search("l", Some("rune")).text,
            "rune x",
            "the same prop keeps the edit"
        );
    }
}
