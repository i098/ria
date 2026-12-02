// Ported from ardia apps/browser/src/components/extensions/ActionPopup.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ActionPopup`: the popup of an extension action, below its toolbar button, sized by its page (A-268).
//!
//! Changes from Ardia:
//! - The page is a local preview ([`local_page`]), not a web view: its document has the size the fixture gives it,
//!   and the popup measures that document as it lays out, where Ardia runs `MEASURE_POPUP_SCRIPT`. The page focuses
//!   when it has its first size, which is when Ardia's page has loaded.
//! - The page's own controls stand in for `window.close()` and `window.open()` from extension code.

use rune::{Anim, El, Tx, col, el, row};

use super::fixture::{Page, Popup, SurfacesFixture, popup_frame, update};
use super::{PAGE_TEXT, popup_border};
use crate::extensions::toolbar::anchors;
use crate::glyph::source::interface_scale;
use crate::ui::floating::Panel;
use crate::ui::motion::{curve, duration};
use crate::ui::primitives::Text;
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, ink, radius, shadow, space, use_theme, with_alpha,
};

/// The rise of the popup as it shows (`ActionPopup.tsx:72`).
const RISE: f32 = 4.0;

/// `Animated.timing(appear, { duration: duration.base, easing: curve.enter })` (`ActionPopup.tsx:43`, A-268).
fn appear() -> Anim {
    Anim::new(curve::ENTER.tween(duration::BASE))
}

/// The key of the page element of a preview keyed `key`.
pub fn page_key(key: &str) -> String {
    format!("extension-page-{key}")
}

/// A control of a local page: the stand-in for a link or a button of extension code.
pub fn page_button<S: 'static>(title: &str, on_press: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    el().h(24.0)
        .px(space::ML)
        .radius(6.0)
        .fill(with_alpha(ink::BLACK, 0.06))
        .center()
        .role("button")
        .label(title.to_string())
        .focusable(true)
        .on_press_tx(on_press)
        .child(
            Text::new(title)
                .size(TypeSize::Small)
                .color(PAGE_TEXT)
                .build(),
        )
}

/// The document of a local page `page`, `width` x `height` points, with `controls` under its lines.
pub fn local_page(page: Option<&Page>, width: f32, height: f32, controls: Vec<El>) -> El {
    let mut doc = col().size(width, height).padding(space::L).gap(space::S);
    if let Some(page) = page.filter(|p| !p.title.is_empty()) {
        doc = doc.child(
            Text::new(page.title.clone())
                .weight(WeightName::Semibold)
                .color(PAGE_TEXT)
                .build(),
        );
        for line in &page.lines {
            doc = doc.child(
                Text::new(line.clone())
                    .size(TypeSize::Small)
                    .color(with_alpha(PAGE_TEXT, 0.7))
                    .lines(3)
                    .build(),
            );
        }
        doc = doc.child(row().gap(space::S).mt(space::S).children(controls));
    }
    doc
}

/// The popup `popup` of the fixture `f`, over a layer whose press outside it closes it.
pub fn view<S: 'static>(f: &SurfacesFixture, popup: &Popup) -> El {
    let theme = use_theme();
    let key = popup.key();
    let scale = interface_scale() as f32;
    let size = f.popup_size_of(&key);
    let a = anchors::anchor(&popup.window, &popup.tab, &popup.slot);
    let [lx, ly, lw, _] = f.layer;
    let [left, top, width, height] =
        popup_frame([a.x - lx, a.y - ly, a.width, a.height], size, scale, lw);
    let page = f.page(&popup.url);
    let (doc_w, doc_h) = page.map_or((0.0, 0.0), |p| p.size);
    let controls = vec![
        page_button::<S>("Background Tab", |_: &mut S, _| {
            update(|f| f.popup_open_window(true))
        }),
        page_button::<S>("New Tab", |_: &mut S, _| {
            update(|f| f.popup_open_window(false))
        }),
        page_button::<S>("Close", |_: &mut S, _| update(|f| f.close_popup())),
    ];
    let measured = key.clone();
    let doc = local_page(page, doc_w, doc_h, controls)
        .absolute(0.0, 0.0)
        .on_layout_tx(move |_: &mut S, [_, _, w, h], tx: &mut Tx| {
            if update(|f| f.size_popup(&measured, w, h, scale)) {
                tx.focus(page_key(&measured), false);
            }
        });
    let r = radius(RadiusName::Panel);
    let page_el = el()
        .key(page_key(&key))
        .w_full()
        .h_full()
        .radius(r)
        .clip_rounded(r)
        .fill(ink::WHITE)
        .focusable(true)
        .no_focus_ring()
        .label("Extension popup")
        .child(doc);
    let panel = Panel::new(r)
        .border(Some(popup_border(theme.dark)))
        .shadow(shadow::CARD)
        .build()
        .size(width, height)
        .child(page_el);
    let shown = size.is_some();
    let surface = el()
        .key(format!("ardia-extension-popup-{key}"))
        .absolute(left, top)
        .opacity(if shown { 1.0 } else { 0.0 })
        .offset(0.0, if shown { 0.0 } else { -RISE })
        .opacity_motion(appear())
        .offset_motion(appear())
        .child(panel);
    let dismiss = el()
        .key("ardia-extension-popup-dismiss")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_background_press(|_: &mut S| update(|f| f.close_popup()))
        .on_layout(|_: &mut S, rect| update(|f| f.layer = rect));
    el().key("extension-popup")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(dismiss)
        .child(surface)
}
