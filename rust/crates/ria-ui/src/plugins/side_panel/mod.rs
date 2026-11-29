// Ported from ardia apps/browser/src/components/plugins/PluginSidePanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The plugin side panel (issue #287) and the screen of `Route::PluginSidePanel`: a window whose page sits beside
//! the panel rail of [`panel`], over the placeholder provider of [`fixture`].
//!
//! Open it with `RIA_OPEN=plugin-side-panel`; `RIA_PLUGIN_SIDE_PANEL` picks the launch case
//! ([`fixture::plugin_side_panel_fixture`]).
//!
//! Changes from Ardia: the screen is a demonstration for development. Its controls stand in for what reaches the
//! panel in Ardia: the `panel.open` and `panel.close` calls of a plugin, a manifest that drops its panel, the
//! host's hidden flag and a window that is not eligible.

pub mod fixture;
pub mod panel;

use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::ui::controls::Pill;
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, ink, space, use_theme};
use fixture::{SidePanelFixture, update};

/// The toolbar's height in the demonstration window.
const TOOLBAR: f32 = 40.0;
/// The page and side panel area of the demonstration window.
const WINDOW_BODY: f32 = 520.0;
/// The log lines the screen shows, newest first.
const LOG_SHOWN: usize = 4;

fn caption(content: impl Into<String>) -> El {
    Text::new(content)
        .size(TypeSize::Caption)
        .tone(|r| r.text_secondary)
        .build()
}

fn chip<S: 'static>(title: &str, on: bool, act: impl Fn(&mut SidePanelFixture) + 'static) -> El {
    Pill::chip(title)
        .primary(on)
        .build(&use_theme(), move |_: &mut S| update(&act))
}

fn prompt<S: 'static>(title: &str, act: impl Fn(&mut SidePanelFixture) + 'static) -> El {
    Pill::prompt(title).build(&use_theme(), move |_: &mut S| update(&act))
}

/// The plugin calls and host flags that stand in for what opens, closes and hides the panel.
fn controls<S: 'static>(f: &SidePanelFixture) -> El {
    row()
        .gap(space::S)
        .items_center()
        .flex_wrap()
        .child(caption("Plugin"))
        .child(prompt::<S>("Open Reader Summary", |f| {
            f.open("reader", "summary")
        }))
        .child(prompt::<S>("Open Notes", |f| f.open("notes", "notes")))
        .child(prompt::<S>("Open Clips", |f| f.open("clipper", "clips")))
        .child(prompt::<S>("Close Panel", |f| f.close(None)))
        .child(prompt::<S>("Drop Declaration", |f| f.remove_declaration()))
        .child(el().w(space::XL))
        .child(caption("Host"))
        .child(chip::<S>("Hidden", f.host_hidden, |f| {
            f.host_hidden = !f.host_hidden
        }))
        .child(chip::<S>("Eligible", f.eligible, |f| {
            f.eligible = !f.eligible
        }))
}

/// The panel state, the width and the newest results of the provider.
fn status(f: &SidePanelFixture) -> El {
    let shown = f.shown().map_or("none".to_owned(), |p| p.key());
    let line = format!(
        "Panel: {shown} \u{b7} {} pt wide \u{b7} {} cards \u{b7} activations: {}",
        f.live_width().round(),
        f.cards().len(),
        if f.activations.is_empty() {
            "none".to_owned()
        } else {
            f.activations.join(", ")
        },
    );
    let log = f
        .log
        .iter()
        .rev()
        .take(LOG_SHOWN)
        .map(|l| caption(l.clone()));
    col().gap(2.0).child(caption(line)).children(log)
}

/// The demonstration browser window: toolbar, then the page beside the panel rail.
fn browser_window<S: Host>(state: &S, f: &SidePanelFixture) -> El {
    let theme = use_theme();
    let field = el()
        .grow(1.0)
        .h(28.0)
        .radius(14.0)
        .fill(theme.roles.url_pill)
        .pl(space::L)
        .center_y()
        .child(caption("https://example.com/article"));
    let page = col()
        .grow(1.0)
        .h_full()
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(ink::WHITE)
        .center()
        .child(
            Text::new("example.com \u{b7} article")
                .color(ink::BLACK)
                .build(),
        );
    col()
        .w_full()
        .h(TOOLBAR + WINDOW_BODY)
        .radius(12.0)
        .fill(theme.roles.panel)
        .child(
            row()
                .h(TOOLBAR)
                .w_full()
                .items_center()
                .px(space::M)
                .child(field),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(space::M)
                .pb(space::M)
                .child(page)
                .child(panel::side_panel(state, f)),
        )
}

/// The screen of `Route::PluginSidePanel`.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let f = fixture::fixture();
    col()
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(space::M)
        .child(controls::<S>(&f))
        .child(browser_window(state, &f))
        .child(status(&f))
}
