// Ported from ardia apps/browser/src/components/plugins/SurfaceBasics.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The basic nodes of a plugin surface: boxes, text, badges, buttons, dividers, empty states, progress, popovers,
//! actions, and the icon, button row and menu button that the other nodes share.
//!
//! Changes from Ardia:
//! - A popover with a height scrolls its content inside that height; Ardia's view lets it overflow.
//! - `WithShortcutHint` is the button's tooltip, as in [`action_buttons`].
//! - A context menu is a secondary press that opens the menu of the provider at the pointer.

use ria_core::identity::telemetry_wire::Json;
use ria_state::shared::plugin_protocol::{PluginChild, PluginNode};
use rune::{Align, El, PointerPress, ScrollSpec, Tx, col, el, row, text};

use super::surface::{Surface, children, kit, node_prop, open_menu, render};
use super::{markdown, tokens};
use crate::host::Host;
use crate::plugins::surface_runtime::actions::{action_buttons, action_menu_button, title_of};
use crate::plugins::surface_runtime::nodes::{
    actions_in, bool_, fill_tone_of, handler_ref, num, prop, size_of, space_of, str_, text_of,
    tone_of,
};
use crate::plugins::surface_runtime::shortcuts::{panel_shortcuts, shortcut_hint};
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::{
    Badge, BadgeTone, Divider, ProgressTrack, Text, empty_state, spinner, symbol,
};
use crate::ui::theme::{ColorRoles, TypeSize, WeightName, font, space, weight, with_mono};

/// Where the action menu of a header button opens, from the top of the window.
const MENU_TOP: f32 = 56.0;

/// The symbols a push button can draw; the kit `Push` takes a `&'static str` icon.
// shortcut: a plugin icon outside this list draws no glyph on a button, as in `surface_runtime::actions`;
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
    "person",
    "pin",
    "plus",
    "square.and.arrow.up",
    "star",
    "trash",
    "tray",
];

/// `push` with the icon of `node`, when the button can draw it.
fn with_icon(push: Push, node: &PluginNode) -> Push {
    let name = str_(prop(node, "icon"));
    match BUTTON_ICONS
        .iter()
        .find(|known| Some(**known) == name.as_deref())
    {
        Some(icon) => push.icon(icon),
        None => push,
    }
}

pub fn primary(r: &ColorRoles) -> rune::Color {
    r.text_primary
}
pub fn secondary(r: &ColorRoles) -> rune::Color {
    r.text_secondary
}
pub fn tertiary(r: &ColorRoles) -> rune::Color {
    r.text_tertiary
}

/// The spinner of a loading node, `SURFACE.spinner` square.
pub fn loading_spinner() -> El {
    el().size(tokens::SPINNER, tokens::SPINNER)
        .center()
        .child(spinner(tokens::SPINNER))
}
/// `BoxNode` (SurfaceBasics.tsx:23-42).
pub fn box_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let p = |k| prop(node, k);
    let b = if str_(p("direction")).as_deref() == Some("row") {
        row()
    } else {
        col()
    };
    let mut b = box_fill(cx, node, box_flex(node, box_spacing(node, b)));
    b = b.children(children::<S>(cx, node, key));
    match handler_ref(p("onPress")) {
        Some(handler) => {
            let (instance, handler) = (cx.instance.to_owned(), handler.to_owned());
            b.on_press(move |s: &mut S| {
                kit(s).fire(&instance, Some(&handler), &[], true);
            })
        }
        None => b,
    }
}

/// The gap and padding of a box.
fn box_spacing(node: &PluginNode, mut b: El) -> El {
    let p = |k| space_of(prop(node, k));
    if let Some(gap) = p("gap") {
        b = b.gap(gap);
    }
    if let Some(pad) = p("padding") {
        b = b.padding(pad);
    }
    if let Some(pad) = p("paddingX") {
        b = b.px(pad);
    }
    match p("paddingY") {
        Some(pad) => b.py(pad),
        None => b,
    }
}

/// The alignment, distribution, wrapping and growth of a box.
fn box_flex(node: &PluginNode, b: El) -> El {
    let p = |k| prop(node, k);
    let b = match str_(p("align")).as_deref() {
        Some("start") => b.items_start(),
        Some("center") => b.items_center(),
        Some("end") => b.items_end(),
        Some("stretch") => b.items_stretch(),
        _ => b,
    };
    let b = box_justify(str_(p("justify")).as_deref(), b);
    let b = if bool_(p("wrap")) { b.flex_wrap() } else { b };
    if bool_(p("grow")) { b.grow(1.0) } else { b }
}

/// The distribution of a box along its direction.
fn box_justify(justify: Option<&str>, b: El) -> El {
    match justify {
        Some("start") => b.justify_start(),
        Some("center") => b.justify_center(),
        Some("end") => b.justify_end(),
        Some("between") => b.justify_between(),
        _ => b,
    }
}

/// The radius and fill of a box.
fn box_fill(cx: Surface, node: &PluginNode, mut b: El) -> El {
    let p = |k| prop(node, k);
    if let Some(r) = space_of(p("radius")) {
        b = b.radius(r).clip_rounded(r);
    }
    let roles = &cx.theme.roles;
    match str_(p("background")).as_deref() {
        Some("subtle") => b.fill(roles.chip_fill),
        Some("raised") => b.fill(roles.panel),
        Some("accent") => b.fill(roles.accent),
        _ => b,
    }
}

/// `TextNode`: weight, size, tone, line limit, alignment, fixed-width type and selectable text.
pub fn text_node(cx: Surface, node: &PluginNode) -> El {
    let p = |k| prop(node, k);
    let mut style = font(size_of(p("size")));
    let named = match str_(p("weight")).as_deref() {
        Some("regular") => Some(WeightName::Regular),
        Some("medium") => Some(WeightName::Medium),
        Some("semibold") => Some(WeightName::Semibold),
        Some("bold") => Some(WeightName::Bold),
        _ => None,
    };
    if let Some(w) = named {
        style.weight = weight(w);
    }
    if bool_(p("monospace")) {
        style = with_mono(style);
    }
    let tone = tone_of(p("tone"), primary);
    let mut t = text(text_of(&node.children))
        .font(style)
        .color(tone(&cx.theme.roles))
        .selectable(bool_(p("selectable")));
    t = match str_(p("align")).as_deref() {
        Some("center") => t.align(Align::Center),
        Some("end") => t.align(Align::End),
        _ => t,
    };
    match num(p("lines")).filter(|n| *n >= 1.0) {
        Some(lines) => t.max_lines(lines as usize).shrink(),
        None => t,
    }
}

/// `MarkdownNode`: the `markdown` prop, else the text of the children; nothing when both are empty.
pub fn markdown_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Option<El> {
    let source = str_(prop(node, "markdown")).unwrap_or_else(|| text_of(&node.children));
    (!source.is_empty()).then(|| markdown::markdown::<S>(cx, &source, key))
}

/// `BadgeNode`: a badge in the tone's fill, or a chip; nothing without text.
pub fn badge_node(cx: Surface, node: &PluginNode) -> Option<El> {
    let mut label = text_of(&node.children);
    if label.is_empty() {
        label = str_(prop(node, "text")).unwrap_or_default();
    }
    if label.is_empty() {
        return None;
    }
    let roles = &cx.theme.roles;
    let badge = Badge::new(label);
    Some(match fill_tone_of(prop(node, "tone")) {
        Some(role) => badge.fill(role(roles)).color(roles.on_accent).build(),
        None if str_(prop(node, "tone")).as_deref() == Some("accent") => {
            badge.tone(BadgeTone::Accent).build()
        }
        None => badge.tone(BadgeTone::Chip).build(),
    })
}

/// `ButtonNode`: title, icon and look; a loading button shows a spinner and is disabled.
pub fn button_node<S: Host>(cx: Surface, node: &PluginNode) -> El {
    let p = |k| prop(node, k);
    let loading = bool_(p("loading"));
    let kind = if str_(p("tone")).as_deref() == Some("destructive") {
        PushKind::Destructive
    } else {
        match str_(p("variant")).as_deref() {
            Some("primary") => PushKind::Primary,
            Some("plain") => PushKind::Plain,
            _ => PushKind::Default,
        }
    };
    let title = str_(p("title")).unwrap_or_else(|| text_of(&node.children));
    let mut push = Push::new(title)
        .kind(kind)
        .disabled(bool_(p("disabled")) || loading);
    push = with_icon(push, node);
    let instance = cx.instance.to_owned();
    let handler = handler_ref(p("onPress")).map(str::to_owned);
    let button = push.build(cx.theme, move |s: &mut S| {
        kit(s).fire(&instance, handler.as_deref(), &[], true);
    });
    row()
        .gap(space::XS)
        .center_y()
        .children(loading.then(loading_spinner))
        .child(button)
}

/// `DividerNode`: a plain divider, or one with a label in its middle, with spacing above and below.
pub fn divider_node(node: &PluginNode) -> El {
    let gap = space_of(prop(node, "spacing")).unwrap_or(space::S);
    let Some(label) = str_(prop(node, "label")).filter(|l| !l.is_empty()) else {
        return el().w_full().py(gap).child(Divider::new().build());
    };
    let line = || el().grow(1.0).child(Divider::new().build());
    row()
        .w_full()
        .gap(space::M)
        .center_y()
        .py(gap)
        .child(line())
        .child(
            Text::new(label)
                .size(TypeSize::Caption)
                .tone(tertiary)
                .build(),
        )
        .child(line())
}

/// `EmptyStateNode`: icon, title, description and the optional actions node.
pub fn empty_state_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let p = |k| prop(node, k);
    let icon = str_(p("icon")).unwrap_or_else(|| "archivebox".into());
    let title = str_(p("title")).unwrap_or_default();
    let description = str_(p("description"));
    let actions = node_prop(node, "actions")
        .and_then(|a| render::<S>(cx, &PluginChild::Node(a), &format!("{key}/actions")));
    col()
        .gap(space::M)
        .padding(space::L)
        .center()
        .child(empty_state(&icon, &title, description.as_deref()))
        .children(actions)
}

/// `ProgressNode`: the share of `value` in `total`, its tone and an optional label with the percentage. A total
/// of zero or less shows an empty track.
pub fn progress_node(node: &PluginNode) -> El {
    let p = |k| prop(node, k);
    let total = num(p("total")).unwrap_or(1.0);
    let value = num(p("value")).unwrap_or(0.0);
    let share = if total > 0.0 { value / total } else { 0.0 };
    let role = fill_tone_of(p("tone")).unwrap_or(|r: &ColorRoles| r.accent);
    let label = str_(p("label")).filter(|l| !l.is_empty()).map(|label| {
        row()
            .w_full()
            .justify_between()
            .child(
                Text::new(label)
                    .size(TypeSize::Small)
                    .tone(secondary)
                    .build(),
            )
            .child(
                Text::new(format!("{}%", (share * 100.0).round()))
                    .size(TypeSize::Small)
                    .tone(tertiary)
                    .build(),
            )
    });
    col()
        .w_full()
        .gap(space::XS)
        .children(label)
        .child(ProgressTrack::new(share as f32).tone(role).build())
}

/// `PopoverNode`: an optional heading over the children, within an optional height.
pub fn popover_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    let title = str_(prop(node, "title")).filter(|t| !t.is_empty());
    let mut b = col()
        .gap(space::S)
        .padding(space::M)
        .children(title.map(|t| Text::new(t).weight(WeightName::Semibold).build()))
        .children(children::<S>(cx, node, key));
    if let Some(height) = num(prop(node, "height")).filter(|h| *h > 0.0) {
        b = b.max_h(height as f32).scroll(ScrollSpec {
            stick_bottom: false,
        });
    }
    b
}

/// `ActionButtons` of `panel`, registered with the shortcut scope; nothing without an action.
pub fn panel_buttons<S: Host>(
    cx: Surface,
    panel: Option<&PluginNode>,
    key: &str,
    primary_first: bool,
) -> Option<El> {
    let actions = actions_in(panel);
    cx.register(key, &actions);
    let hints = panel_shortcuts(&actions, &[]);
    let owned: Vec<PluginNode> = actions.iter().map(|a| (*a).clone()).collect();
    let instance = cx.instance.to_owned();
    action_buttons::<S>(
        cx.theme,
        &actions,
        &hints,
        primary_first,
        move |s: &mut S, index| {
            kit(s).run(&instance, &owned[index]);
        },
    )
}

/// `ActionPanelNode`.
pub fn action_panel_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> Option<El> {
    panel_buttons::<S>(cx, Some(node), key, true)
}

/// `ActionNode`: one action as a button, its shortcut registered and shown as its tooltip.
pub fn action_node<S: Host>(cx: Surface, node: &PluginNode, key: &str) -> El {
    cx.register(key, &[node]);
    let kind = if bool_(prop(node, "destructive")) {
        PushKind::Destructive
    } else {
        PushKind::Default
    };
    let mut push = Push::new(title_of(node)).kind(kind);
    push = with_icon(push, node);
    let (instance, action) = (cx.instance.to_owned(), node.clone());
    let button = push.build(cx.theme, move |s: &mut S| {
        kit(s).run(&instance, &action);
    });
    match shortcut_hint(panel_shortcuts(&[node], &[])[0].as_ref()) {
        Some(hint) => button.help(hint),
        None => button,
    }
}

/// `SurfaceIcon`: a symbol in the tone of `tone` (the icon colour by default); nothing without a name.
pub fn surface_icon(
    cx: Surface,
    name: Option<String>,
    tone: Option<&Json>,
    size: f32,
) -> Option<El> {
    let name = name.filter(|n| !n.is_empty())?;
    let color = tone_of(tone, |r: &ColorRoles| r.icon)(&cx.theme.roles);
    Some(
        el().size(tokens::ICON_BOX, tokens::ICON_BOX)
            .center()
            .child(symbol(&name, size, WeightName::Regular, color)),
    )
}

/// `ActionMenuButton`: the ellipsis button that opens the menu of `panel`; nothing without an action.
pub fn menu_button<S: Host>(cx: Surface, panel: Option<&PluginNode>, key: &str) -> Option<El> {
    let actions = actions_in(panel);
    let owned: Vec<PluginNode> = actions.iter().map(|a| (*a).clone()).collect();
    let instance = cx.instance.to_owned();
    action_menu_button::<S>(
        cx.theme,
        &cx.lit(key),
        &actions,
        "Actions",
        move |s: &mut S| {
            open_menu(s, &instance, owned.clone(), MENU_TOP);
        },
    )
}

/// `ContextMenuArea`: a secondary press opens the menu of `panel` at the pointer.
pub fn context_menu<S: Host>(cx: Surface, body: El, panel: Option<&PluginNode>) -> El {
    let owned: Vec<PluginNode> = actions_in(panel).into_iter().cloned().collect();
    if owned.is_empty() {
        return body;
    }
    let instance = cx.instance.to_owned();
    body.on_secondary_press(move |s: &mut S, press: PointerPress, _: &mut Tx| {
        open_menu(s, &instance, owned.clone(), press.y);
    })
}
