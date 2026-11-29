// Ported from ardia apps/browser/src/components/plugins/SurfaceActions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The actions of a plugin surface: what one action does, its buttons, and the ellipsis menu of a panel.
//!
//! Changes from Ardia:
//! - `useRunAction` is [`run_action`]: it returns typed [`ActionResult`]s, and the placeholder provider of
//!   [`super::fixture`] keeps them, in place of `newTab`, `copyText` and the plugin call.
//! - `chooseFromMenu` is a Rune popover ([`action_menu`]); each row shows the action's icon, title and shortcut
//!   hint. `WithShortcutHint` is the button's tooltip.
//! - The `plugin_action_shortcuts` telemetry count has no port: the fixture sends nothing.

use std::rc::Rc;

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::PluginNode;
use ria_state::shared::plugin_shortcuts::PluginShortcut;
use rune::{El, Tx, row};

use super::nodes::{bool_, handler_ref, is_web_url, prop, str_};
use super::shortcuts::shortcut_hint;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, Push, PushKind};
use crate::ui::floating::{MenuRow, Popover, PopoverWidth};
use crate::ui::primitives::{Role, Text};
use crate::ui::theme::{ColorRoles, Theme, TypeSize, space};

/// What one action did. The fixture shows it; the stores run it later.
#[derive(Clone, Debug, PartialEq)]
pub enum ActionResult {
    /// `newTab(windowId, { url })`.
    OpenTab(String),
    /// `copyText(copy)`.
    Copy(String),
    /// `fire(onAction, args)`: the handler ID and whether the plugin had it.
    Fire { handler: String, ran: bool },
}

/// `useRunAction` (SurfaceActions.tsx:16-34): a web `url` opens a tab, else a string `copy` copies; then an
/// `onAction` handler fires. `fire` says whether the plugin has the handler. Returns whether anything ran.
pub fn run_action(
    action: Option<&PluginNode>,
    fire: impl Fn(&str) -> bool,
    out: &mut Vec<ActionResult>,
) -> bool {
    let Some(action) = action else {
        return false;
    };
    let mut ran = false;
    if let Some(url) = is_web_url(prop(action, "url")) {
        out.push(ActionResult::OpenTab(url.to_owned()));
        ran = true;
    } else if let Some(Json::String(copy)) = prop(action, "copy") {
        out.push(ActionResult::Copy(copy.clone()));
        ran = true;
    }
    if let Some(handler) = handler_ref(prop(action, "onAction")) {
        let fired = fire(handler);
        out.push(ActionResult::Fire {
            handler: handler.to_owned(),
            ran: fired,
        });
        return fired || ran;
    }
    ran
}

/// The title of an action: `str(title) ?? "Action"`.
pub fn title_of(action: &PluginNode) -> String {
    str_(prop(action, "title")).unwrap_or_else(|| "Action".to_owned())
}

/// The action symbols a push button can draw; the kit `Push` takes a `&'static str` icon.
// shortcut: a plugin icon outside this list draws no glyph on a button (the menu row draws any name);
// drop the list when `Push::icon` takes an owned name.
const BUTTON_ICONS: &[&str] = &[
    "archivebox",
    "bookmark",
    "checkmark",
    "checkmark.circle",
    "doc.on.doc",
    "folder",
    "globe",
    "link",
    "pencil",
    "plus",
    "square.and.arrow.up",
    "star",
    "trash",
];

/// The icon of an action as a push button draws it.
fn icon_of(action: &PluginNode) -> Option<&'static str> {
    let name = str_(prop(action, "icon"))?;
    BUTTON_ICONS.iter().copied().find(|known| *known == name)
}

/// Whether the action draws as destructive: `destructive` or `tone === "destructive"`.
pub fn is_destructive(action: &PluginNode) -> bool {
    bool_(prop(action, "destructive"))
        || matches!(prop(action, "tone"), Some(Json::String(t)) if t == "destructive")
}

/// `ActionButtons` (SurfaceActions.tsx:85-106): one push button per action, the first primary when
/// `primary_first`, a destructive one red; wrapped and aligned to the end. `shortcuts` holds what
/// `panelShortcuts` gave each action; a winner's hint is the tooltip. Nothing when there is no action.
pub fn action_buttons<S: 'static>(
    theme: &Theme,
    actions: &[&PluginNode],
    shortcuts: &[Option<PluginShortcut>],
    primary_first: bool,
    run: impl Fn(&mut S, usize) + 'static,
) -> Option<El> {
    if actions.is_empty() {
        return None;
    }
    let run = Rc::new(run);
    let buttons = actions.iter().enumerate().map(|(index, action)| {
        let kind = if is_destructive(action) {
            PushKind::Destructive
        } else if primary_first && index == 0 {
            PushKind::Primary
        } else {
            PushKind::Default
        };
        let mut push = Push::new(title_of(action)).kind(kind);
        if let Some(icon) = icon_of(action) {
            push = push.icon(icon);
        }
        let run = Rc::clone(&run);
        let button = push
            .build(theme, move |s: &mut S| run(s, index))
            .key(format!("{index}:{}", title_of(action)));
        match shortcut_hint(shortcuts.get(index).and_then(Option::as_ref)) {
            Some(hint) => button.help(hint),
            None => button,
        }
    });
    Some(
        row()
            .gap(space::S)
            .flex_wrap()
            .justify_end()
            .children(buttons),
    )
}

/// `ActionMenuButton` (SurfaceActions.tsx:112-116): the small ellipsis button that opens the menu; nothing when
/// the panel has no action.
pub fn action_menu_button<S: 'static>(
    theme: &Theme,
    lit: &Lit,
    actions: &[&PluginNode],
    tooltip: &str,
    open: impl Fn(&mut S) + 'static,
) -> Option<El> {
    if actions.is_empty() {
        return None;
    }
    Some(
        IconButton::new("ellipsis")
            .size(IconSize::S)
            .tooltip(tooltip)
            .build(theme, lit, move |s: &mut S, _| open(s), None),
    )
}

/// `useActionMenu` (SurfaceActions.tsx:72-83) as a popover: a row per action with its icon, title and the hint of
/// the shortcut it wins. A press on a row chooses its index; a press outside or Escape dismisses.
pub fn action_menu<S: 'static>(
    actions: &[&PluginNode],
    shortcuts: &[Option<PluginShortcut>],
    top: f32,
    right: f32,
    choose: impl Fn(&mut S, usize) + 'static,
    dismiss: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let choose = Rc::new(choose);
    let rows: Vec<El> = actions
        .iter()
        .enumerate()
        .map(|(index, action)| {
            let mut menu_row = MenuRow::new(title_of(action)).destructive(is_destructive(action));
            if let Some(icon) = str_(prop(action, "icon")) {
                menu_row = menu_row.icon(icon);
            }
            if let Some(hint) = shortcut_hint(shortcuts.get(index).and_then(Option::as_ref)) {
                menu_row = menu_row.accessory(
                    Text::new(hint)
                        .size(TypeSize::Small)
                        .tone(|r: &ColorRoles| r.text_tertiary)
                        .build(),
                );
            }
            let choose = Rc::clone(&choose);
            menu_row
                .on_press(move |s: &mut S| choose(s, index))
                .build()
                .key(format!("menu-{index}"))
        })
        .collect();
    Popover::<S>::new(PopoverWidth::M, top)
        .right(right)
        .on_dismiss(dismiss)
        .build("surface-action-menu", move || {
            rune::col().w_full().py(space::XS).children(rows)
        })
}

/// The tone of a result line.
pub fn result_tone(result: &ActionResult) -> Role {
    match result {
        ActionResult::Fire { ran: false, .. } => |r: &ColorRoles| r.warning,
        _ => |r: &ColorRoles| r.text_secondary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(props: Vec<(&str, Json)>) -> PluginNode {
        PluginNode {
            r#type: "Action".into(),
            key: None,
            props: props.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            children: Vec::new(),
        }
    }

    fn handler(id: &str) -> Json {
        Json::Object(vec![("__handler".into(), Json::String(id.into()))])
    }

    fn s(v: &str) -> Json {
        Json::String(v.into())
    }

    #[test]
    fn url_beats_copy_and_handlers_fire_after() {
        let known = |id: &str| id == "h-ok";
        let mut out = Vec::new();
        let both = action(vec![
            ("url", s("https://example.com")),
            ("copy", s("x")),
            ("onAction", handler("h-gone")),
        ]);
        assert!(run_action(Some(&both), known, &mut out));
        assert_eq!(
            out,
            [
                ActionResult::OpenTab("https://example.com".into()),
                ActionResult::Fire {
                    handler: "h-gone".into(),
                    ran: false
                },
            ]
        );
        out.clear();
        let bad_url = action(vec![("url", s("javascript:alert(1)")), ("copy", s(""))]);
        assert!(run_action(Some(&bad_url), known, &mut out));
        assert_eq!(out, [ActionResult::Copy(String::new())]);
        out.clear();
        assert!(!run_action(
            Some(&action(vec![("onAction", handler("h-gone"))])),
            known,
            &mut out
        ));
        assert!(run_action(
            Some(&action(vec![("onAction", handler("h-ok"))])),
            known,
            &mut out
        ));
        assert!(!run_action(
            Some(&action(vec![("copy", Json::Number(3.0))])),
            known,
            &mut out
        ));
        assert!(!run_action(None, known, &mut out));
    }

    #[test]
    fn destructive_by_flag_or_tone() {
        assert!(is_destructive(&action(vec![(
            "destructive",
            Json::Bool(true)
        )])));
        assert!(is_destructive(&action(vec![("tone", s("destructive"))])));
        assert!(!is_destructive(&action(vec![("destructive", s("true"))])));
        assert_eq!(title_of(&action(vec![("title", s(""))])), "Action");
    }
}
