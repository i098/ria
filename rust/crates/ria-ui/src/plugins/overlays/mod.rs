// Ported from ardia apps/browser/src/components/plugins/PluginOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::PluginQuickPick` (issue #285): the plugin quick picks, input boxes, command dialogs and toolbar
//! popovers over the placeholder of [`fixture`].
//!
//! Changes from Ardia:
//! - The route is the proof entry: a panel of local controls asks for each of the four request types and shows
//!   the replies the plugin got. Its toolbar item stands in for the item of a plugin in the toolbar
//!   (`PluginToolbarItems.tsx:53-57`) and anchors the popover.
//! - The local state of the overlays lives in [`with`], because `Ui` has no field for it.

pub mod fixture;
pub mod input_box;
#[allow(clippy::module_inception)]
pub mod overlays;
pub mod quick_pick;

use std::cell::RefCell;

use rune::{Cx, El, col, row};

use self::fixture::{Anchor, PluginOverlayFixture, plugin_overlay_fixture};
use self::overlays::case_of;
use self::quick_pick::PickState;
use crate::host::Host;
use crate::plugins::surface_kit::surface::kit;
use crate::ui::controls::Push;
use crate::ui::floating::{POPOVER_MARGIN, popover_surface};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// The local state of the overlays of this window.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlaysState {
    pub fixture: PluginOverlayFixture,
    pub pick: PickState,
    /// The width of the overlay layer, once it reported its layout.
    pub room: Option<f32>,
    /// The rect of the toolbar item of the controls.
    pub item: Anchor,
}

impl Default for OverlaysState {
    fn default() -> Self {
        OverlaysState {
            fixture: plugin_overlay_fixture(),
            pick: PickState::default(),
            room: None,
            item: Anchor::default(),
        }
    }
}

thread_local! {
    // shortcut: the overlay state lives here because `Ui` has no field for it; move it into the host state when the
    // plugin store gives the screens their state.
    static OVERLAYS: RefCell<OverlaysState> = RefCell::new(OverlaysState::default());
}

/// Runs `f` on the overlay state of this thread.
pub fn with<R>(f: impl FnOnce(&mut OverlaysState) -> R) -> R {
    OVERLAYS.with(|o| f(&mut o.borrow_mut()))
}

/// The top of the controls: under the tab strip and the toolbar.
const CONTROLS_TOP: f32 = 96.0;
/// The replies the controls show.
const REPLIES_SHOWN: usize = 3;

/// Mount the fixture case of `view` of `plugin`, unless it is mounted.
fn mount<S: Host>(s: &mut S, plugin: &str, view: &str) {
    let kit = kit(s);
    if let Some(index) = case_of(kit, plugin, view)
        && kit.mount_of(index).is_none()
    {
        kit.mount(index);
    }
}

/// `openPluginCommandView` from a plugin command (channelUi.ts:168-181).
fn open_command<S: Host>(s: &mut S) {
    let view = with(|o| {
        o.fixture.open_command_view();
        o.fixture.command_view.clone()
    });
    if let Some(view) = view {
        mount(s, view.plugin, view.view_id);
    }
}

/// A press on the toolbar item: open its popover, or close the one that shows.
fn toggle_popover<S: Host>(s: &mut S) {
    if with(|o| o.fixture.popover.is_some()) {
        overlays::close_popover(s);
        return;
    }
    let popover = with(|o| {
        let anchor = o.item;
        o.fixture.open_popover(anchor);
        o.fixture.popover.clone()
    });
    if let Some(popover) = popover {
        mount(s, popover.plugin, popover.view_id);
    }
}

/// The panel of local controls: a button for each request type, the toolbar item and the last replies.
fn controls<S: Host>() -> El {
    let theme = use_theme();
    let replies: Vec<El> = with(|o| {
        o.fixture
            .replies
            .iter()
            .rev()
            .take(REPLIES_SHOWN)
            .map(|r| {
                Text::new(r.clone())
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_secondary)
                    .lines(1)
                    .build()
            })
            .collect()
    });
    let ask = |title: &str, f: fn(&mut PluginOverlayFixture)| {
        Push::new(title).build(&theme, move |_: &mut S| with(|o| f(&mut o.fixture)))
    };
    let item = Push::new("Reader")
        .build(&theme, |s: &mut S| toggle_popover(s))
        .on_layout(|_: &mut S, [x, y, w, h]| {
            with(|o| {
                o.item = Anchor {
                    x,
                    y,
                    width: w,
                    height: h,
                }
            })
        });
    let body = col()
        .padding(space::L)
        .gap(space::S)
        .child(
            Text::new("Plugin requests")
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build(),
        )
        .child(
            row()
                .gap(space::S)
                .child(ask("Quick pick", |f| f.show_quick_pick(false)))
                .child(ask("Many", |f| f.show_quick_pick(true))),
        )
        .child(
            row()
                .gap(space::S)
                .child(ask("Input", |f| f.show_input_box(false)))
                .child(ask("Password", |f| f.show_input_box(true))),
        )
        .child(
            row()
                .gap(space::S)
                .child(Push::new("Command").build(&theme, |s: &mut S| open_command(s)))
                .child(item),
        )
        .children(replies);
    popover_surface(false, || body).pin(None, Some(CONTROLS_TOP), Some(POPOVER_MARGIN), None)
}

/// The proof route: the controls under the overlays of this window.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    col()
        .key("plugin-overlays")
        .w_full()
        .h_full()
        .on_layout(|_: &mut S, [_, _, w, _]| {
            with(|o| {
                if o.room != Some(w) {
                    o.room = Some(w);
                }
            })
        })
        .child(controls::<S>())
        .children(overlays::view(state))
}
