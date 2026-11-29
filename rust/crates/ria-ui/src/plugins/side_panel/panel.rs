// Ported from ardia apps/browser/src/components/plugins/PluginSidePanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginSidePanel` and `PanelCard`: the rail of a window's plugin panel cards beside the page, with its resize
//! handle (A-273).
//!
//! Changes from Ardia:
//! - A file panel draws a static preview of the page model (URL and grants), as `PluginFileView` has no web view
//!   in Ria yet. Its activation request goes to the provider once the card lays out.
//! - A node panel draws the page case of the plugin surface kit (`plugin_surface`), padded; the provider records
//!   the `{panelId}` context at open.
//! - The width springs over `duration.base` ([`timing_spring`]) and the cards fade on `curve.enter`.

use rune::{Cursor, Drag, El, Phase, Tx, col, el, row, text};

use super::fixture::{Card, SidePanelFixture, update};
use crate::extensions::toolbar::tokens::GLYPH;
use crate::host::Host;
use crate::plugins::surface_kit::basics::secondary;
use crate::plugins::surface_kit::file_view::plugin_file_url;
use crate::plugins::surface_kit::fixture::plugin_files;
use crate::plugins::surface_kit::surface::plugin_surface;
use crate::plugins::surface_kit::tokens as surface;
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::{curve, duration};
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::{
    RadiusName, Theme, TypeSize, WeightName, font, hairline, radius, space, use_theme, with_mono,
};

/// `SIDE_PANEL.header` (`plugins/tokens.ts:1`).
const HEADER: f32 = 40.0;
/// `SIDE_PANEL.handle` and `handleOffset`: a 7-point hit strip, 3 points out past the rail's left edge.
const HANDLE_WIDTH: f32 = 7.0;
const HANDLE_OUT: f32 = 3.0;

/// The static preview of a file panel: its URL and the grants `PluginFileView` passes to the page.
fn file_preview(theme: &Theme, plugin: &str, url: &str) -> El {
    let roles = &theme.roles;
    let files = plugin_files(plugin);
    let yes_no = |on: bool| if on { "yes" } else { "no" };
    let rows = [
        ("Network", yes_no(files.network).to_owned()),
        ("Folder", files.folder_id.to_owned()),
        ("Approved", yes_no(files.approved).to_owned()),
        ("Run", files.run.to_string()),
    ];
    col()
        .w_full()
        .h_full()
        .gap(space::S)
        .padding(space::M)
        .radius(radius(RadiusName::Panel))
        .fill(roles.panel)
        .border(hairline::PANEL, roles.panel_border)
        .child(
            text(url.to_owned())
                .font(with_mono(font(TypeSize::Small)))
                .color(roles.text_primary)
                .max_lines(1),
        )
        .children(rows.into_iter().map(|(label, value)| {
            row()
                .gap(space::S)
                .child(
                    Text::new(label)
                        .size(TypeSize::Small)
                        .tone(secondary)
                        .build()
                        .w(surface::META_LABEL),
                )
                .child(Text::new(value).size(TypeSize::Small).build())
        }))
}

/// The body of a card: the missing-panel notice, the file preview or the padded node surface
/// (`PluginSidePanel.tsx:99-116`).
fn body<S: Host>(state: &S, f: &SidePanelFixture, card: &Card, theme: &Theme) -> El {
    let panel = &card.panel;
    let manifest = f.manifest(&panel.plugin);
    let Some(spec) = f.spec(panel) else {
        return col().padding(space::L).child(
            Text::new("This panel isn't available any more.")
                .tone(|r| r.text_secondary)
                .build(),
        );
    };
    if let Some(url) = plugin_file_url(&panel.plugin, spec.file) {
        let activates = manifest.is_some_and(|m| m.main);
        let (plugin, id) = (panel.plugin.clone(), spec.id);
        return col()
            .w_full()
            .h_full()
            .padding(space::S)
            .child(file_preview(theme, &panel.plugin, &url))
            .on_layout_tx(move |_: &mut S, _, _: &mut Tx| {
                if activates {
                    update(|f| f.ensure_activated(&plugin, id));
                }
            });
    }
    let kit = &state.ui().surface_kit;
    col()
        .w_full()
        .h_full()
        .padding(space::S)
        .child(plugin_surface::<S>(kit, theme, kit.page))
}

/// `PanelCard` (`PluginSidePanel.tsx:78-118`): `current` shows, `live` takes input.
fn card<S: Host>(state: &S, f: &SidePanelFixture, card: &Card) -> El {
    let theme = use_theme();
    let frame = crate::split_view::frame();
    let panel = &card.panel;
    let manifest = f.manifest(&panel.plugin);
    let spec = f.spec(panel);
    let title = spec
        .and_then(|s| s.title)
        .or_else(|| manifest.map(|m| m.title))
        .unwrap_or(panel.plugin.as_str())
        .to_owned();
    let icon = spec
        .and_then(|s| s.icon)
        .or_else(|| manifest.and_then(|m| m.icon))
        .unwrap_or("puzzlepiece");
    let plugin = panel.plugin.clone();
    let close = IconButton {
        glyph: Some(GLYPH),
        ..IconButton::new("xmark")
    }
    .tooltip("Close Side Panel")
    .build(
        &theme,
        &Lit::new(false),
        move |_: &mut S, _| update(|f| f.close(Some(&plugin))),
        None,
    );
    let header = row()
        .h(HEADER)
        .w_full()
        .items_center()
        .gap(space::M)
        .pl(space::L)
        .pr(space::S)
        .child(
            el().size(surface::ICON_BOX, surface::ICON_BOX)
                .center()
                .child(symbol(
                    icon,
                    surface::ICON,
                    WeightName::Regular,
                    theme.roles.icon,
                )),
        )
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .child(Text::new(title).weight(WeightName::Medium).lines(1).build()),
        )
        .child(close);
    let radius = frame.radius as f32;
    let out = col()
        .key(format!("plugin-side-panel-card-{}", panel.key()))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(if card.current { 1.0 } else { 0.0 })
        .opacity_motion(curve::ENTER.tween(duration::BASE))
        .radius(radius)
        .clip_rounded(radius)
        .fill(theme.roles.card)
        .child(header)
        .child(Divider::new().build())
        .child(
            el().w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(body(state, f, card, &theme)),
        );
    if card.live { out } else { out.inert() }
}

/// The resize handle on the rail's left edge: a drag resizes, a double click restores 380 points.
fn handle<S: 'static>() -> El {
    el().key("plugin-side-panel-resize")
        .pin(Some(-HANDLE_OUT), Some(0.0), None, Some(0.0))
        .w(HANDLE_WIDTH)
        .cursor(Cursor::ResizeColumn)
        .label("Resize side panel")
        .on_drag(|_: &mut S, d: &mut Drag, tx: &mut Tx| {
            let phase = if d.cancelled() { Phase::Up } else { d.phase };
            update(|f| f.resize(phase, d.dx, d.clicks));
            tx.instant();
        })
}

/// `PluginSidePanel` (`PluginSidePanel.tsx:18-76`) of the provider's window: nothing in an ineligible window or
/// without a card. The host's hidden flag (`display: "none"`) draws nothing but keeps the panel's state, which
/// lives in the provider.
pub fn side_panel<S: Host>(state: &S, f: &SidePanelFixture) -> El {
    if !f.eligible || f.host_hidden {
        return el();
    }
    let cards = f.cards();
    if cards.is_empty() {
        return el();
    }
    let shown = f.shown().is_some();
    let width = f.live_width();
    let room = width + crate::split_view::frame().split_gap as f32;
    let spring = timing_spring(duration::BASE);
    let inner = el()
        .key("plugin-side-panel-cards")
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(width)
        .opacity(if shown { 1.0 } else { 0.0 })
        .opacity_motion(curve::ENTER.tween(duration::BASE))
        .children(cards.iter().map(|c| card(state, f, c)))
        .child(handle::<S>());
    el().key("plugin-side-panel")
        .h_full()
        .w(if shown { room } else { 0.0 })
        .clip_rounded(0.0)
        .motion(spring)
        .child(inner)
}
