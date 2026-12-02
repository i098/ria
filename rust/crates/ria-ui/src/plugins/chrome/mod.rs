// Ported from ardia apps/browser/src/components/window/TabPane.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `Route::PluginChrome` (issue #284): the plugin controls of the browser chrome over the placeholder of
//! [`fixture`]: the toolbar items and the address field developer tools, the page bar of each tab, the sidebar
//! views and the site switch rows of Site Controls, with a log of what each action would do.
//!
//! Changes from Ardia:
//! - Ardia mounts each control in its own slot (`TabPane.tsx:27`, `sidebar/PageRows.tsx:24`,
//!   `site/SiteControls.tsx:240`). This screen shows all four side by side; open it with `RIA_OPEN=plugin-chrome`.
//! - [`setting_row`] stands in for the `SettingRow` of Site Controls, which has no Rune port yet.

pub mod fixture;
pub mod page_bar;
pub mod page_bar_buttons;
pub mod page_bar_scope;
pub mod sidebar_views;
pub mod site_switch_rows;
pub mod toolbar_items;

use std::rc::Rc;

use rune::{Cx, El, ScrollSpec, Tx, col, el, row, text};

use self::fixture::{WINDOW, fixture, update};
use self::page_bar::plugin_page_bar;
use self::page_bar_scope::{page_bar_field_buttons, page_bar_scope_value};
use self::sidebar_views::plugin_sidebar_views;
use self::site_switch_rows::{SettingRowArgs, site_switch_rows};
use self::toolbar_items::plugin_toolbar_items;
use crate::host::{Host, TOOLBAR_HEIGHT};
use crate::ui::primitives::{Divider, ListRow, Text, dot, symbol};
use crate::ui::theme::{
    ColorRoles, TypeSize, WeightName, font, space, toolbar_palette, use_theme, use_toolbar_row,
};

/// The width of the sidebar column.
const SIDEBAR_WIDTH: f32 = 300.0;
/// The height of a Site Controls row and the side of its icon dot (`SITE_PANEL.settingHeight`, `settingBadge`).
const SETTING_HEIGHT: f32 = 44.0;
const SETTING_BADGE: f32 = 26.0;
/// The log lines shown, newest last.
const LOG_SHOWN: usize = 6;
/// The tab the toolbar shows.
const ACTIVE_TAB: &str = "tab-dev";

fn secondary(r: &ColorRoles) -> rune::Color {
    r.text_secondary
}

fn tertiary(r: &ColorRoles) -> rune::Color {
    r.text_tertiary
}

/// The screen of `Route::PluginChrome`.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let f = fixture();
    let wanted = f.window(WINDOW).is_some_and(|w| w.wants_page_bars);
    let scope = page_bar_scope_value(Some(WINDOW), wanted);
    let palette = toolbar_palette(&theme, None);
    let field_row = use_toolbar_row();

    let field_url = f.tab(ACTIVE_TAB).map(|t| t.url.clone()).unwrap_or_default();
    let field = row()
        .key("plugin-chrome-field")
        .grow(1.0)
        .shrink()
        .h(field_row.field)
        .radius(field_row.field_radius)
        .fill(palette.pill)
        .px(space::M)
        .gap(space::S)
        .center_y()
        .child(
            text(field_url)
                .font(font(TypeSize::Small))
                .color(palette.text)
                .truncate_middle()
                .grow(1.0)
                .shrink(),
        )
        .children(scope.bar_of(WINDOW, ACTIVE_TAB).map(|bar| {
            let on_focus =
                Rc::new(|_: &mut S| update(|f| f.log.push(format!("focus {ACTIVE_TAB}"))));
            page_bar_field_buttons::<S>(WINDOW, ACTIVE_TAB, bar, &palette, on_focus)
        }));
    let toolbar_right = f.toolbar_width.get(WINDOW).copied().unwrap_or(0.0);
    let toolbar = el()
        .key("plugin-chrome-toolbar")
        .w_full()
        .h(TOOLBAR_HEIGHT)
        .child(
            row()
                .w_full()
                .h_full()
                .center_y()
                .pl(space::M)
                .pr(space::M + toolbar_right)
                .child(field),
        )
        .child(plugin_toolbar_items::<S>(
            WINDOW,
            &palette,
            (TOOLBAR_HEIGHT - 28.0) / 2.0,
            space::M,
        ));

    let bars = f.tabs.iter().filter_map(|t| {
        let bar = scope.bar_of(WINDOW, &t.id)?;
        Some(
            col()
                .w_full()
                .child(
                    Text::new(format!(
                        "{} · {}",
                        t.title,
                        if t.webkit { "WebKit" } else { "Chromium" }
                    ))
                    .size(TypeSize::Small)
                    .tone(tertiary)
                    .build()
                    .px(space::M)
                    .py(space::XS),
                )
                .child(plugin_page_bar::<S>(WINDOW, &t.id, bar)),
        )
    });

    let switches = f.tabs.iter().map(|t| {
        col()
            .w_full()
            .gap(space::XS)
            .child(
                Text::new(t.url.clone())
                    .size(TypeSize::Small)
                    .tone(tertiary)
                    .lines(1)
                    .build(),
            )
            .child(site_switch_rows::<S>(&t.id, setting_row::<S>))
    });
    let site_controls = col()
        .key("plugin-chrome-site-controls")
        .w(360.0)
        .padding(space::M)
        .gap(space::M)
        .radius(12.0)
        .fill(roles.card)
        .child(
            Text::new("Site Controls")
                .weight(WeightName::Semibold)
                .build(),
        )
        .children(switches);

    let sidebar = col()
        .key("plugin-chrome-sidebar")
        .w(SIDEBAR_WIDTH)
        .h_full()
        .padding(space::S)
        .fill(roles.panel)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(plugin_sidebar_views::<S>(state, WINDOW));

    let log: Vec<El> = {
        let from = f.log.len().saturating_sub(LOG_SHOWN);
        f.log[from..]
            .iter()
            .map(|line| {
                Text::new(line.clone())
                    .size(TypeSize::Small)
                    .tone(tertiary)
                    .build()
            })
            .collect()
    };
    let page = col()
        .grow(1.0)
        .h_full()
        .padding(space::L)
        .gap(space::L)
        .child(site_controls)
        .child(col().gap(space::XS).children(log));

    col()
        .w_full()
        .h_full()
        .fill(roles.panel)
        .child(toolbar)
        .child(Divider::new().build())
        .children(bars)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .child(sidebar)
                .child(Divider::new().vertical().build())
                .child(page),
        )
}

/// The Site Controls row (`SettingRow`, `SiteControlsParts.tsx`): an icon dot, the title and the value.
fn setting_row<S: 'static>(args: SettingRowArgs<S>) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let key = format!("plugin-chrome-switch-{}", args.key);
    let hovered = fixture().hovered.as_deref() == Some(key.as_str());
    let (fill, ink) = if args.on {
        (roles.accent, roles.on_accent)
    } else {
        (roles.tab_hover, roles.icon)
    };
    let press = args.on_press;
    let hover_key = key.clone();
    ListRow::new()
        .height(SETTING_HEIGHT)
        .hovered(hovered)
        .build(|_| {
            row()
                .w_full()
                .gap(space::M)
                .center_y()
                .child(dot(
                    SETTING_BADGE,
                    fill,
                    None,
                    Some(symbol(&args.icon, 12.0, WeightName::Medium, ink)),
                ))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .child(
                            Text::new(args.title.clone())
                                .weight(WeightName::Medium)
                                .lines(1)
                                .build(),
                        )
                        .child(
                            Text::new(args.value)
                                .size(TypeSize::Small)
                                .tone(secondary)
                                .lines(1)
                                .build(),
                        ),
                )
        })
        .key(key)
        .role("switch")
        .label(args.title)
        .on_press(move |s: &mut S| press(s))
        .on_hover_change(move |_: &mut S, on, _: &mut Tx| {
            update(|f| {
                if on {
                    f.hovered = Some(hover_key.clone());
                } else if f.hovered.as_deref() == Some(hover_key.as_str()) {
                    f.hovered = None;
                }
            })
        })
}
