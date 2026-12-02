// Ported from ardia apps/browser/src/components/plugins/PluginSurface.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginSurface`: one mounted view of a plugin, its loading state and the renderer of its nodes.
//!
//! Changes from Ardia:
//! - The surface context (`SurfaceContext`, `useSurface`) is [`Surface`], passed down by value. It carries the
//!   node path that keys the local state of each node in [`SurfaceKitUi`].
//! - `SurfaceShortcutScope` collects the actions that the nodes register while they render; the surface then
//!   keeps the scope in [`super::fixture::Effects`] for its key handler and the extra keys of its fields.
//! - A render returns `None` where Ardia's component returns `null`.

use std::cell::RefCell;
use std::rc::Rc;

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_nodes::check_plugin_node;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use ria_state::shared::plugin_shortcuts::{
    PluginShortcutModifier, plugin_shortcut_key_char, plugin_shortcut_modifiers,
};
use rune::{El, Key, KeyEvent, Tx, row};

use super::fixture::{Menu, SurfaceKitUi};
use super::tokens;
use super::{basics, detail, file_view, form, list, sidebar};
use crate::host::Host;
use crate::plugins::surface_runtime::nodes::{node_key, prop};
use crate::plugins::surface_runtime::shortcuts::{ShortcutScope, bindings_of, key_event_of};
use crate::ui::controls::{ExtraKey, Knob, Lit};
use crate::ui::primitives::{Text, spinner};
use crate::ui::theme::{Theme, TypeSize, space};

/// The registrations of one render: a node key, its scope depth and its actions.
type Registrations = RefCell<Vec<(String, i64, Vec<PluginNode>)>>;

/// What an extra key of a field runs; `true` keeps the key from the elements around.
pub type KeyRun<S> = Box<dyn Fn(&mut S, &mut Tx) -> bool>;

/// What every node of one mounted surface reads (`SurfaceDispatch`, surfaceNodes.ts).
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    pub ui: &'a SurfaceKitUi,
    pub theme: &'a Theme,
    pub plugin: &'a str,
    pub instance: &'a str,
    /// The depth of the shortcut scope the node is in (`useDeeperShortcutScope`).
    pub depth: i64,
    /// The key and node of the form the node is in (`FormContext`).
    pub form: Option<(&'a str, &'a PluginNode)>,
    regs: &'a Registrations,
}

impl<'a> Surface<'a> {
    /// The same surface one shortcut scope deeper.
    pub fn deeper(self) -> Surface<'a> {
        Surface {
            depth: self.depth + 1,
            ..self
        }
    }

    /// The same surface inside the form `node`, keyed `key` (`FormContext`).
    pub fn in_form(self, key: &'a str, node: &'a PluginNode) -> Surface<'a> {
        Surface {
            form: Some((key, node)),
            ..self
        }
    }

    /// `useShortcutRegistration`: register `actions` under `key` for this render.
    pub fn register(&self, key: &str, actions: &[&PluginNode]) {
        if actions.is_empty() {
            return;
        }
        self.regs.borrow_mut().push((
            key.to_owned(),
            self.depth,
            actions.iter().map(|a| (*a).clone()).collect(),
        ));
    }

    /// The hover handle of the button keyed `key`.
    pub fn lit(&self, key: &str) -> Lit {
        let mut fx = self.ui.effects.borrow_mut();
        fx.lits
            .entry(key.to_owned())
            .or_insert_with(|| Lit::new(false))
            .clone()
    }

    /// The switch handle of the toggle keyed `key`.
    pub fn knob(&self, key: &str) -> Knob {
        let mut fx = self.ui.effects.borrow_mut();
        fx.knobs.entry(key.to_owned()).or_default().clone()
    }

    /// Whether the field keyed `key` shows other text than in the last render; the first render is no change.
    pub fn changed(&self, key: &str, text: &str) -> bool {
        let mut fx = self.ui.effects.borrow_mut();
        match fx.texts.insert(key.to_owned(), text.to_owned()) {
            Some(last) => last != text,
            None => false,
        }
    }

    /// `useSurfaceKeys`: the shortcuts of the surface as extra keys of a text field, so that a focused field
    /// passes them on. The scope is the one of the last render.
    pub fn field_keys<S: Host>(&self) -> Vec<(ExtraKey, KeyRun<S>)> {
        let fx = self.ui.effects.borrow();
        let Some(scope) = fx.scopes.get(self.instance) else {
            return Vec::new();
        };
        scope
            .bindings()
            .iter()
            .filter_map(|binding| {
                let mods = plugin_shortcut_modifiers(&binding.shortcut);
                // shortcut: only ⌘ chords reach a focused field; other plugin shortcuts work when no field has focus.
                if !mods.contains(&PluginShortcutModifier::Command) {
                    return None;
                }
                let ch = plugin_shortcut_key_char(&binding.shortcut).chars().next()?;
                let mut extra = ExtraKey::new(Key::Command(ch.to_ascii_lowercase()));
                for m in mods {
                    extra = match m {
                        PluginShortcutModifier::Command => extra.cmd(),
                        PluginShortcutModifier::Shift => extra.shift(),
                        PluginShortcutModifier::Option => extra.alt(),
                        PluginShortcutModifier::Control => extra.ctrl(),
                    };
                }
                let action = binding.action.clone();
                let instance = self.instance.to_owned();
                let run: KeyRun<S> =
                    Box::new(move |s: &mut S, _: &mut Tx| kit(s).run(&instance, &action));
                Some((extra, run))
            })
            .collect()
    }
}

/// The provider in the host state.
pub fn kit<S: Host>(s: &mut S) -> &mut SurfaceKitUi {
    &mut s.ui_mut().surface_kit
}

/// `isNode` of a prop: the node a prop carries, decoded with the checks of a plugin tree.
pub fn node_prop(node: &PluginNode, key: &str) -> Option<PluginNode> {
    match prop(node, key) {
        Some(raw @ Json::Object(_)) => check_plugin_node(Some(raw)).ok(),
        _ => None,
    }
}

/// The key of child `index` of the node keyed `parent`.
pub fn child_key(parent: &str, child: &PluginChild, index: usize) -> String {
    format!("{parent}/{}", node_key(child, index))
}

/// Open the action menu of `actions` at `top`.
pub fn open_menu<S: Host>(s: &mut S, instance: &str, actions: Vec<PluginNode>, top: f32) {
    if actions.is_empty() {
        return;
    }
    kit(s).menu = Some(Menu {
        instance: instance.to_owned(),
        actions,
        top,
    });
}

/// The children of `node`, each keyed under `key`; an absent child draws nothing.
pub fn children<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Vec<El> {
    node.children
        .iter()
        .enumerate()
        .filter_map(|(index, c)| render::<S>(cx, c, &child_key(key, c, index)))
        .collect()
}

/// `renderChild`: a text child draws as text; an unknown node draws its children.
pub fn render<S: Host>(cx: Surface, child: &PluginChild, key: &str) -> Option<El> {
    let node = match child {
        PluginChild::Text(t) => return Some(Text::new(t.clone()).build()),
        PluginChild::Node(node) => node,
    };
    basic_node::<S>(cx, node, key)
        .or_else(|| view_node::<S>(cx, node, key))
        .unwrap_or_else(|| Some(rune::col().children(children::<S>(cx, node, key))))
}

/// The basic nodes; `None` for a node of another family.
fn basic_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Option<Option<El>> {
    Some(match node.r#type.as_str() {
        "Box" => Some(basics::box_node::<S>(cx, node, key)),
        "Text" => Some(basics::text_node(cx, node)),
        "Markdown" => basics::markdown_node::<S>(cx, node, key),
        "Badge" => basics::badge_node(cx, node),
        "Button" => Some(basics::button_node::<S>(cx, node)),
        "Divider" => Some(basics::divider_node(node)),
        "EmptyState" => Some(basics::empty_state_node::<S>(cx, node, key)),
        "Progress" => Some(basics::progress_node(node)),
        "Popover" => Some(basics::popover_node::<S>(cx, node, key)),
        "ActionPanel" => basics::action_panel_node::<S>(cx, node, key),
        "Action" => Some(basics::action_node::<S>(cx, node, key)),
        _ => return None,
    })
}

/// The list, detail, form, sidebar and file nodes; `None` for a node of another family.
fn view_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Option<Option<El>> {
    Some(match node.r#type.as_str() {
        "WebView" => Some(file_view::web_view_node::<S>(cx, node)),
        "List" => Some(list::list_node::<S>(cx, node, key)),
        "Detail" => Some(detail::detail_node::<S>(cx, node, key)),
        "Form" => Some(form::form_node::<S>(cx, node, key)),
        "TextField" | "PasswordField" => Some(form::text_field_node::<S>(cx, node, key)),
        "Toggle" => Some(form::toggle_node::<S>(cx, node, key)),
        "Select" => form::select_node::<S>(cx, node, key),
        "SidebarView" => Some(sidebar::sidebar_view_node::<S>(cx, node, key)),
        "SidebarSection" => Some(sidebar::sidebar_section_node::<S>(cx, node, key)),
        "SidebarItem" => Some(sidebar::sidebar_item_node::<S>(cx, node, key, 0)),
        _ => return None,
    })
}

/// `SurfaceLoading`: a spinner and "Loading…" until the tree arrives.
fn loading() -> El {
    row()
        .gap(space::S)
        .padding(space::M)
        .center_y()
        .child(spinner(tokens::SPINNER))
        .child(
            Text::new("Loading…")
                .size(TypeSize::Small)
                .tone(basics::tertiary)
                .build(),
        )
}

/// `PluginSurface`: the mounted instance of case `index`, or nothing when it is not mounted.
pub fn plugin_surface<S: Host>(ui: &SurfaceKitUi, theme: &Theme, index: usize) -> El {
    let Some(at) = ui.mount_of(index) else {
        return rune::el();
    };
    let mount = &ui.mounts[at];
    let regs = Registrations::default();
    let cx = Surface {
        ui,
        theme,
        plugin: &mount.plugin,
        instance: &mount.instance,
        depth: 0,
        form: None,
        regs: &regs,
    };
    let body = match &ui.cases[index].tree {
        Some(tree) => {
            let root = PluginChild::Node(tree.clone());
            render::<S>(cx, &root, &child_key(&mount.instance, &root, 0)).unwrap_or_else(rune::el)
        }
        None => loading(),
    };
    let mut scope = ShortcutScope::default();
    for (key, depth, actions) in regs.into_inner() {
        let refs: Vec<&PluginNode> = actions.iter().collect();
        scope.register(&key, depth, Some(bindings_of(&refs)), &[]);
    }
    ui.effects
        .borrow_mut()
        .scopes
        .insert(mount.instance.clone(), scope);
    let instance: Rc<str> = mount.instance.as_str().into();
    rune::col()
        .key(format!("surface:{}", mount.instance))
        .w_full()
        .h_full()
        .on_key(move |s: &mut S, key: &KeyEvent, _: &mut Tx| {
            let kit = kit(s);
            let action = kit
                .effects
                .borrow()
                .scopes
                .get(&*instance)
                .and_then(|scope| scope.press(&key_event_of(key), &[]).cloned());
            action.is_some_and(|action| {
                kit.run(&instance, &action);
                true
            })
        })
        .child(body)
}
