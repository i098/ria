// Ported from ardia apps/browser/src/components/toolbar/Toolbar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The toolbar row of Ardia (issue #319) and the screen of `Route::Toolbar`.
//!
//! Changes from Ardia: [`view`] is a Ria screen that stacks the window's toolbar over one row for each pane of the
//! placeholder store (at rest, site band, hover, insecure, loading, a focused and a dimmed split pane, developer
//! mode) and a sidebar field, so every state shows at once. Ardia draws the row only above a page.

pub mod field_buttons;
pub mod handlers;
pub mod load_drive;
pub mod motion;
pub mod nav_buttons;
pub mod row;
pub mod site_palette;
pub mod state;
pub mod tokens;
pub mod toolbar;
pub mod window_toolbar;

use rune::{Cx, El, col, el};

use self::motion::ToolbarMode;
use self::state::with_store;
use self::toolbar::{geometry, laid_width, sidebar_url_field, toolbar};
use self::window_toolbar::{PaneChrome, publish_pane_chrome, window_toolbar};
use crate::host::Host;
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// The window of the screen.
const WINDOW: &str = "toolbar";
/// The width of the sample sidebar field.
const SIDEBAR_FIELD_WIDTH: f32 = 260.0;
/// The height of the sample sidebar field.
const SIDEBAR_FIELD_HEIGHT: f32 = 32.0;

/// A caption over a sample.
fn caption(label: &str) -> El {
    let theme = use_theme();
    Text::new(label)
        .size(TypeSize::Caption)
        .color(theme.text_secondary)
        .build()
        .px(space::M)
}

/// The screen of `Route::Toolbar`.
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let panes = with_store(|s| s.panes().to_vec());
    if let Some(first) = panes.first() {
        publish_pane_chrome(
            WINDOW,
            PaneChrome {
                tab: first.tab.clone(),
                mode: ToolbarMode::Shown,
            },
        );
    }
    let with_button = geometry(true);
    let without = geometry(false);
    let width = |tab: &str| laid_width(cx, tab);
    let mut screen = col()
        .key("toolbar-screen")
        .w_full()
        .gap(space::S)
        .py(space::M)
        .child(caption("Window toolbar"))
        .child(window_toolbar::<S>(
            WINDOW,
            &with_button,
            panes.first().and_then(|p| width(&p.tab)),
        ));
    for pane in panes.iter().skip(1) {
        let at = if pane.in_split {
            &without
        } else {
            &with_button
        };
        let label = if pane.in_split && !pane.focused {
            format!("{} (dimmed)", pane.tab)
        } else {
            pane.tab.clone()
        };
        screen = screen.child(caption(&label)).child(toolbar::<S>(
            pane,
            at,
            false,
            true,
            width(&pane.tab),
        ));
    }
    if let Some(pane) = panes.iter().find(|p| p.insecure.is_some()) {
        screen = screen.child(caption("Sidebar field")).child(
            el().w(SIDEBAR_FIELD_WIDTH)
                .ml(space::M)
                .child(sidebar_url_field::<S>(pane, SIDEBAR_FIELD_HEIGHT, None)),
        );
    }
    screen
}
