// Ported from ardia apps/browser/src/components/import/ImportWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The import window: the backdrop, the 40 pt drag header, the scrolling body and the divided footer, with the body
//! and the footer of the current step.
//!
//! Changes from Ardia:
//! - The window controls are the platform's: [`Titlebar`] centres the macOS traffic lights in the 40 pt header, and
//!   elsewhere the native frame stays. The host creates the utility window, so it owns the maximize action.
//! - The choose, profiles, unlock, progress and done steps draw through `crate::import::steps::view`, which issue
//!   `import-steps` owns. That view draws the body and the footer of its steps.
//! - `startImport` runs once per window: the first view starts the placeholder flow, and its catalog returns when the
//!   loading spinner is first shown. A held loading state (`RIA_IMPORT_STATE=loading`) stays.
//! - Rune has no `windowBackground` material, so the backdrop is the behind-window `Popover` material over the
//!   window fill; an opaque window draws the fill only.
//! - The dev row of [`super::dev_handle::dev_bar`] sits over the footer in debug builds.

use rune::{Cx, El, ScrollSpec, SystemMaterial, Titlebar, col, el, row};

use super::dev_handle::{self, DevState};
use super::model::{self, ImportFixture};
use super::safari::{access_body, access_footer, safari_body, safari_footer};
use super::tokens::{borrowed, import_layout, window_fill};
use crate::host::Host;
use crate::ui::primitives::{Divider, spinner};
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::ImportStep;

/// `ImportWindow` (ImportWindow.tsx:40-62).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    cx.set_titlebar(Titlebar::new(import_layout::DRAG_REGION));
    start_once();
    let flow = model::flow();
    let theme = use_theme();
    let (body, footer) = slots(state, &flow, cx);
    let body = col()
        .key("import-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .px(import_layout::PAD_X)
                .pt(import_layout::PAD_TOP)
                .pb(space::XXL)
                .child(body),
        );
    let footer = col()
        .w_full()
        .child(Divider::new().build())
        .children(dev_handle::dev_bar::<S>().map(|bar| {
            el().w_full()
                .px(borrowed::FOOTER_PAD_X)
                .pt(space::M)
                .child(bar)
        }))
        .child(
            row()
                .key("import-footer")
                .w_full()
                .h(borrowed::FOOTER_HEIGHT)
                .px(borrowed::FOOTER_PAD_X)
                .gap(borrowed::FOOTER_GAP)
                .items_center()
                .children(footer),
        );
    let header = el()
        .key("import-drag")
        .absolute(0.0, 0.0)
        .w_full()
        .h(import_layout::DRAG_REGION)
        .window_drag();
    col()
        .key("import-window")
        .w_full()
        .h_full()
        .fill(window_fill(theme.dark))
        .system_material(SystemMaterial::Popover)
        .child(body)
        .child(footer)
        .child(header)
}

/// The body and the footer of the step (`STEPS`, ImportWindow.tsx:29-38). Loading has no footer.
fn slots<S: Host>(state: &S, flow: &ImportFixture, cx: &mut Cx<S>) -> (El, Option<El>) {
    match flow.step {
        ImportStep::Loading => (
            el().w_full()
                .mt(import_layout::LOADING_TOP)
                .items_center()
                .child(spinner(20.0))
                .on_visible(|_: &mut S, shown, _| {
                    if shown {
                        model::catalog_returned();
                    }
                }),
            None,
        ),
        ImportStep::Safari { .. } => (safari_body::<S>(flow), Some(safari_footer::<S>(flow))),
        ImportStep::Access => (access_body::<S>(flow), Some(access_footer::<S>(flow))),
        _ => (crate::import::steps::view(state, cx), None),
    }
}

thread_local! {
    static STARTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `useEffect(() => startImport(...), [])`: the first view starts the flow, or the state that `RIA_IMPORT_STATE`
/// names.
fn start_once() {
    if STARTED.with(|s| s.replace(true)) {
        return;
    }
    let named = std::env::var("RIA_IMPORT_STATE")
        .ok()
        .and_then(|name| DevState::parse(&name));
    match named {
        Some(state) => dev_handle::select_state(state),
        None => model::start_import(),
    }
}
