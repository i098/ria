// Ported from ardia apps/browser/src/components/plugins/PluginOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginOverlays`: the toolbar popover, the command dialog, the quick pick and the input box of one window.
//!
//! Changes from Ardia:
//! - `PluginSurface` is the surface kit's [`plugin_surface`] of the fixture case with the plugin and view of the
//!   request. Opening a command view or a popover mounts that case and closing unmounts it, so the case keeps its
//!   own kind and context instead of `command` or `popover`.
//! - The command dialog forwards a key to the shortcut scope of its mounted instance, as `surfaceKeys.press` does.
//! - The overlay layer reports its width through `on_layout`; the popover waits for that report (`room`).
//! - Presence is Rune's: the popover leaves with the close motion when it is no longer built, so `closing` and
//!   `onClosed` have no port.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, el, row};

use super::fixture::{CommandView, Popover as PopoverState};
use super::{input_box, quick_pick, with};
use crate::host::Host;
use crate::plugins::surface_kit::fixture::SurfaceKitUi;
use crate::plugins::surface_kit::surface::{kit, plugin_surface};
use crate::plugins::surface_runtime::shortcuts::key_event_of;
use crate::ui::controls::{Close, CloseLook};
use crate::ui::floating::{Dialog, POPOVER_MARGIN, Popover, PopoverWidth, SheetSize};
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::{WeightName, space, use_theme};

/// `OVERLAY` (tokens.ts:7).
pub const COMMAND_HEIGHT: f32 = 520.0;
pub const COMMAND_ICON: f32 = 16.0;
pub const POPOVER_WIDTH: f32 = 320.0;
pub const POPOVER_MAX_HEIGHT: f32 = 480.0;
pub const POPOVER_GAP: f32 = 6.0;

/// The fixture case that shows `view` of `plugin`.
pub fn case_of(ui: &SurfaceKitUi, plugin: &str, view: &str) -> Option<usize> {
    ui.cases
        .iter()
        .position(|c| c.plugin == plugin && c.view == view)
}

/// `closePluginCommandView`: close the dialog and unmount its surface.
pub fn close_command<S: Host>(s: &mut S) {
    let Some(view) = with(|o| o.fixture.command_view.take()) else {
        return;
    };
    let kit = kit(s);
    if let Some(index) = case_of(kit, view.plugin, view.view_id) {
        kit.unmount(index);
    }
}

/// `closePluginPopover`: close the popover and unmount its surface.
pub fn close_popover<S: Host>(s: &mut S) {
    let Some(popover) = with(|o| o.fixture.popover.take()) else {
        return;
    };
    let kit = kit(s);
    if let Some(index) = case_of(kit, popover.plugin, popover.view_id) {
        kit.unmount(index);
    }
}

/// `right` of `ToolbarPopover` (PluginOverlays.tsx:73): the popover's right inset in a layer `room` points wide,
/// its right edge under the anchor's, kept [`POPOVER_MARGIN`] inside the layer.
pub fn popover_right(room: f32, anchor_right: f32) -> f32 {
    POPOVER_MARGIN.max(room - anchor_right)
}

/// `PluginOverlays` (PluginOverlays.tsx:14-28): nothing in a window that may not show plugin surfaces, and a
/// request only in its own window.
pub fn view<S: Host>(state: &S) -> Vec<El> {
    let f = with(|o| o.fixture.clone());
    let f = &f;
    if !f.eligible {
        return Vec::new();
    }
    let ui = &state.ui().surface_kit;
    let mut out = Vec::new();
    if let Some(popover) = &f.popover {
        out.extend(toolbar_popover::<S>(ui, popover));
    }
    if let Some(view) = &f.command_view {
        out.push(command_sheet::<S>(ui, view));
    }
    if let Some(request) = f.quick_pick.as_ref().filter(|r| r.window_id == f.window_id) {
        out.push(quick_pick::view(state, request));
    }
    if let Some(request) = f.input_box.as_ref().filter(|r| r.window_id == f.window_id) {
        out.push(input_box::view(state, request));
    }
    out
}

/// Run the registered action of `instance` that `key` presses; whether one ran.
fn press<S: Host>(s: &mut S, instance: &str, key: &KeyEvent) -> bool {
    let kit = kit(s);
    let action = kit
        .effects
        .borrow()
        .scopes
        .get(instance)
        .and_then(|scope| scope.press(&key_event_of(key), &[]).cloned());
    action.is_some_and(|action| kit.run(instance, &action))
}

/// `CommandSheet` (PluginOverlays.tsx:32-64): the icon, title and close button, a divider, and the surface in a
/// body that scrolls past [`COMMAND_HEIGHT`].
fn command_sheet<S: Host>(ui: &SurfaceKitUi, view: &CommandView) -> El {
    let theme = use_theme();
    let index = case_of(ui, view.plugin, view.view_id);
    let instance: Option<Rc<str>> = index
        .and_then(|i| ui.mount_of(i))
        .map(|at| ui.mounts[at].instance.as_str().into());
    let icon = if view.icon.is_empty() {
        "puzzlepiece"
    } else {
        view.icon
    };
    let header = row()
        .gap(space::M)
        .px(space::L)
        .py(space::M)
        .center_y()
        .child(
            el().size(
                COMMAND_ICON + POPOVER_MARGIN / 2.0,
                COMMAND_ICON + POPOVER_MARGIN / 2.0,
            )
            .center()
            .child(symbol(
                icon,
                COMMAND_ICON,
                WeightName::Regular,
                theme.roles.icon,
            )),
        )
        .child(
            Text::new(view.title.clone())
                .weight(WeightName::Semibold)
                .lines(1)
                .build()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            Close::new(CloseLook::Panel)
                .tooltip("Close")
                .build(&theme, |s: &mut S| close_command(s)),
        );
    let surface = index.map_or_else(el, |i| plugin_surface::<S>(ui, &theme, i));
    let body = col()
        .w_full()
        .max_h(COMMAND_HEIGHT)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(col().w_full().padding(POPOVER_MARGIN).child(surface));
    let keys = col()
        .key("plugin-command-keys")
        .w_full()
        .focusable(true)
        .autofocus()
        .on_key(move |s: &mut S, key: &KeyEvent, _: &mut Tx| {
            if key.key == Key::Escape {
                close_command(s);
                return true;
            }
            instance.as_ref().is_some_and(|i| press(s, i, key))
        })
        .child(header)
        .child(Divider::new().build())
        .child(body);
    Dialog::<S>::new(SheetSize::L)
        .pad(0.0)
        .animated(true)
        .on_dismiss(|s: &mut S, _: &mut Tx| close_command(s))
        .build(
            &format!("plugin-command:{}:{}", view.plugin, view.view_id),
            || keys,
        )
}

/// `ToolbarPopover` (PluginOverlays.tsx:67-85): below its anchor once the layer reported its width.
fn toolbar_popover<S: Host>(ui: &SurfaceKitUi, popover: &PopoverState) -> Option<El> {
    let room = with(|o| o.room)?;
    let theme = use_theme();
    let anchor = popover.anchor;
    let surface = case_of(ui, popover.plugin, popover.view_id)
        .map_or_else(el, |i| plugin_surface::<S>(ui, &theme, i));
    let key = format!(
        "plugin-popover:{}:{}:{}",
        popover.plugin, popover.item_id, popover.view_id
    );
    Some(
        Popover::<S>::new(
            PopoverWidth::Points(POPOVER_WIDTH),
            anchor.y + anchor.height + POPOVER_GAP,
        )
        .right(popover_right(room, anchor.x + anchor.width))
        .fit_height(true)
        .on_dismiss(|s: &mut S, _: &mut Tx| close_popover(s))
        .build(&key, || {
            col()
                .w(POPOVER_WIDTH)
                .max_h(POPOVER_MAX_HEIGHT)
                .child(surface)
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popover_sits_under_its_anchor_inside_the_layer() {
        assert_eq!(popover_right(1000.0, 900.0), 100.0);
        assert_eq!(popover_right(1000.0, 998.0), POPOVER_MARGIN);
    }

    #[test]
    fn the_fixture_has_the_cases_of_the_command_and_the_popover() {
        let ui = SurfaceKitUi::default();
        assert!(case_of(&ui, "notes", "compose").is_some());
        assert!(case_of(&ui, "reader", "parts").is_some());
    }
}
