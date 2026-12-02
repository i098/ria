// Ported from ardia apps/browser/src/components/extensions/ToolbarExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The toolbar extension controls (issue #244) and the screen of `Route::ToolbarExtensions`, which shows them in
//! toolbars of a wide window that is casting, a narrow window, a private window, a window whose profile has no
//! extensions, and a page bar, over the placeholder provider of [`fixture`].
//!
//! Changes from Ardia: the screen is a demonstration for development; Ardia shows the controls only in the toolbar.

pub mod anchors;
pub mod button;
pub mod fixture;
pub mod overflow;
pub mod tokens;
#[allow(clippy::module_inception)] // the issue names `toolbar/toolbar.rs`
pub mod toolbar;

use rune::{Cx, El, col, el, row};

use crate::host::Host;
use crate::ui::controls::{Lit, TextButton, TextLook};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, use_theme, use_toolbar_row};
use fixture::{Fixture, fixture, icon_pixels, update};
use overflow::OverflowButton;
use tokens::extensions_fitting;

/// The address field keeps at least this width; the extension controls take the room after it.
const FIELD_MIN: f32 = 280.0;
const TOOLBAR_PAD: f32 = 12.0;
const TOOLBAR_GAP: f32 = 8.0;

fn caption(content: impl Into<String>) -> El {
    Text::new(content)
        .size(TypeSize::Caption)
        .tone(|r| r.text_secondary)
        .build()
}

/// A toolbar `width` wide for `window`: an address field, then the controls that fit beside it.
fn demo_toolbar<S: 'static>(f: &Fixture, window: &str, width: f32) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let row_metrics = use_toolbar_row();
    let tab = f.window(window).map(|w| w.tab.clone()).unwrap_or_default();
    let limit = extensions_fitting(width - 2.0 * TOOLBAR_PAD - TOOLBAR_GAP - FIELD_MIN);
    let field_width = width
        - 2.0 * TOOLBAR_PAD
        - TOOLBAR_GAP
        - toolbar::toolbar_extensions_width(f, window, limit);
    let field = row()
        .w(field_width)
        .h(row_metrics.field)
        .px(10.0)
        .center_y()
        .radius(row_metrics.field_radius)
        .fill(roles.field)
        .border(1.0, roles.field_border)
        .child(caption("example.com"));
    row()
        .w(width)
        .h(row_metrics.height)
        .px(TOOLBAR_PAD)
        .gap(TOOLBAR_GAP)
        .center_y()
        .radius(10.0)
        .fill(roles.card)
        .border(1.0, roles.card_edge)
        .child(field)
        .child(toolbar::toolbar::<S>(f, window, &tab, limit))
}

fn section(title: &str, body: El) -> El {
    col().gap(6.0).child(caption(title.to_string())).child(body)
}

/// The page bar: an overflow button with its own image and glyph size, whose picks activate only while allowed.
fn page_bar<S: 'static>(f: &Fixture) -> El {
    let mut button = OverflowButton::new("page", "page-tab", Vec::new());
    button.slot = "page-bar".into();
    button.asset = Some(icon_pixels("page-bar"));
    button.glyph = Some(12.0);
    button.may_activate = Some(|| fixture().page_bar_may_activate);
    let allowed = f.page_bar_may_activate;
    let toggle = TextButton::new(if allowed {
        "Activation allowed"
    } else {
        "Activation blocked"
    })
    .look(TextLook::Toolbar)
    .build(&use_theme(), &Lit::new(false), |_: &mut S| {
        update(|f| f.page_bar_may_activate = !f.page_bar_may_activate)
    });
    row()
        .gap(TOOLBAR_GAP)
        .center_y()
        .child(button.build::<S>())
        .child(toggle)
}

/// What the actions did, the open popup and the cast picker.
fn status(f: &Fixture) -> El {
    let popup = f.popup.as_ref().map_or("Popup: none".to_string(), |p| {
        format!(
            "Popup: {} in {} at {:.0},{:.0} {:.0}\u{00d7}{:.0}",
            p.extension, p.window, p.anchor.x, p.anchor.y, p.anchor.width, p.anchor.height
        )
    });
    let picker = format!(
        "Cast picker: {}",
        f.cast_picker.as_deref().unwrap_or("closed")
    );
    let anchor = anchors::anchor("empty", "empty-tab", anchors::ANY_SLOT);
    let fallback = format!("Fallback anchor: {:.0},{:.0}", anchor.x, anchor.y);
    let log = f.log.iter().rev().take(4).map(|line| caption(line.clone()));
    col()
        .gap(4.0)
        .child(caption(popup))
        .child(caption(picker))
        .child(caption(fallback))
        .children(log)
}

/// The screen of `Route::ToolbarExtensions`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let f = fixture();
    col()
        .w_full()
        .padding(24.0)
        .gap(18.0)
        .child(section(
            "Wide window, casting",
            demo_toolbar::<S>(&f, "wide", 760.0),
        ))
        .child(section(
            "Narrow window",
            demo_toolbar::<S>(&f, "narrow", 440.0),
        ))
        .child(section(
            "Private window",
            demo_toolbar::<S>(&f, "private", 560.0),
        ))
        .child(section(
            "No extensions",
            demo_toolbar::<S>(&f, "empty", 440.0),
        ))
        .child(section("Page bar", page_bar::<S>(&f)))
        .child(el().h(4.0))
        .child(status(&f))
}
