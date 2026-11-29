// Ria original, no Ardia source.

//! The plugin surface gallery (`Route::PluginSurfaceGallery`, issue #262): the page area shows one case of
//! [`fixture::surface_fixture`] at a time, the sidebar shows the sidebar case, and a log under them shows what
//! each action and handler would do. The node renderer is the one plugin hosts mount ([`surface::plugin_surface`]).
//!
//! Open it with `RIA_OPEN=plugin-surface-gallery`. The buttons of the toolbar pick the case of the page and the
//! scheme of every surface.

pub mod basics;
pub mod detail;
pub mod file_view;
pub mod fixture;
pub mod form;
pub mod list;
pub mod markdown;
pub mod sidebar;
pub mod surface;
pub mod theme_css;
pub mod tokens;

use ria_state::shared::plugin_protocol::PluginNode;
use rune::{Cx, El, ScrollSpec, col, el, row};

use self::basics::tertiary;
use self::fixture::{Scheme, SurfaceKitUi};
use self::surface::{kit, plugin_surface};
use crate::host::Host;
use crate::plugins::surface_runtime::actions::action_menu;
use crate::plugins::surface_runtime::shortcuts::panel_shortcuts;
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::{Divider, Text, TextScope, with_text_scope};
use crate::ui::theme::{Theme, TypeSize, space, theme_for, use_theme, with_theme_override};

/// The width of the sidebar column.
const SIDEBAR_WIDTH: f32 = 300.0;
/// The log lines the gallery shows, newest last.
const LOG_SHOWN: usize = 6;
/// The menu's distance from the right of the screen.
const MENU_RIGHT: f32 = 24.0;

/// The screen of `Route::PluginSurfaceGallery`.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let ui = &state.ui().surface_kit;
    let theme = match ui.scheme {
        Scheme::System => use_theme(),
        Scheme::Light => theme_for("plum:light", None),
        Scheme::Dark => theme_for("plum:dark", None),
    };
    with_theme_override(theme.clone(), || gallery::<S>(ui, &theme))
}

fn gallery<S: Host>(ui: &SurfaceKitUi, theme: &Theme) -> El {
    let roles = &theme.roles;
    let side = ui.sidebar_case();
    let cases = (0..side).map(|index| {
        let kind = if index == ui.page {
            PushKind::Primary
        } else {
            PushKind::Default
        };
        Push::new(ui.cases[index].title)
            .kind(kind)
            .build(theme, move |s: &mut S| kit(s).show_page(index))
    });
    let schemes = [
        (Scheme::System, "System"),
        (Scheme::Light, "Light"),
        (Scheme::Dark, "Dark"),
    ]
    .map(|(scheme, title)| {
        let kind = if scheme == ui.scheme {
            PushKind::Primary
        } else {
            PushKind::Default
        };
        Push::new(title)
            .kind(kind)
            .build(theme, move |s: &mut S| kit(s).scheme = scheme)
    });
    let toolbar = row()
        .gap(space::S)
        .padding(space::M)
        .flex_wrap()
        .center_y()
        .children(cases)
        .child(el().grow(1.0))
        .children(schemes);
    let page = col()
        .key("surface-gallery-page")
        .grow(1.0)
        .h_full()
        .padding(space::L)
        .fill(roles.card)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(plugin_surface::<S>(ui, theme, ui.page));
    let sidebar = col()
        .key("surface-gallery-sidebar")
        .w(SIDEBAR_WIDTH)
        .h_full()
        .padding(space::S)
        .fill(roles.panel)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(with_text_scope(TextScope::Sidebar, || {
            plugin_surface::<S>(ui, theme, side)
        }));
    let log: Vec<El> = {
        let fx = ui.effects.borrow();
        let from = fx.log.len().saturating_sub(LOG_SHOWN);
        fx.log[from..]
            .iter()
            .map(|line| {
                Text::new(line.clone())
                    .size(TypeSize::Small)
                    .tone(tertiary)
                    .build()
            })
            .collect()
    };
    let screen = col()
        .w_full()
        .h_full()
        .child(toolbar)
        .child(Divider::new().build())
        .child(
            row()
                .w_full()
                .grow(1.0)
                .child(page)
                .child(Divider::new().vertical().build())
                .child(sidebar),
        )
        .child(Divider::new().build())
        .child(col().padding(space::M).gap(space::XS).children(log));
    let mut out = el().w_full().h_full().fill(roles.panel).child(screen);
    if let Some(menu) = &ui.menu {
        let actions: Vec<&PluginNode> = menu.actions.iter().collect();
        let hints = panel_shortcuts(&actions, &[]);
        let (instance, owned) = (menu.instance.clone(), menu.actions.clone());
        out = out.child(action_menu::<S>(
            &actions,
            &hints,
            menu.top,
            MENU_RIGHT,
            move |s: &mut S, index| {
                let kit = kit(s);
                kit.menu = None;
                if let Some(action) = owned.get(index) {
                    kit.run(&instance, action);
                }
            },
            |s: &mut S, _| kit(s).menu = None,
        ));
    }
    out
}
