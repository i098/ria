// Ported from ardia apps/browser/src/components/window/PaneOverlays.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The overlays of one pane (`PaneOverlays.tsx`): the status bubble of the page's hover URL, the crashed page
//! ("This tab needs to reload") and the "Page Unresponsive" dialog.
//!
//! Changes from Ardia:
//! - `usePresence` has no port: the bubble keeps the last URL it showed in a keyed layer, and its opacity eases in on
//!   `STATUS_MOTION.show` and out on `STATUS_MOTION.hide`, after the 180 ms hold (A-068).
//! - `ellipsizeMode="middle"` has no Rune counterpart; the URL truncates at its end.
//! - `noteRendererResponsive` telemetry is not ported: Ria has no freeze telemetry.
//! - Symbol weight `light` has no glyph set in Ria; the warning draws at the regular weight.

use std::cell::RefCell;

use ria_core::omnibox::omnibox::url_for_display;
use ria_core::url::app_urls::to_app_url;
use rune::{Align, Anim, AnimExt, El, col, el};

use super::state::{with_page, with_panes, with_panes_mut};
use crate::ui::controls::Pill;
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::motion::reduce_motion;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{TypeSize, WeightName, space, use_theme};
use crate::window::card::tokens::{Motion, STATUS_MOTION, window_colors};
use crate::window::overlays::hud::{Shape, hud};

/// `STATUS_HEIGHT` (`PaneOverlays.tsx:27`).
const STATUS_HEIGHT: f32 = 22.0;
/// The crashed page: the glyph box and its size, and the width of the reason (`PaneOverlays.tsx:45-49`).
const GLYPH: [f32; 2] = [44.0, 40.0];
const GLYPH_SIZE: f32 = 30.0;
const REASON_WIDTH: f32 = 340.0;

thread_local! {
    /// The last status each pane showed, so the bubble keeps its text while it fades out.
    static SHOWN: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// `displayUrl` (`PaneOverlays.tsx:29-36`): a web address without its scheme, an app address as the app shows it,
/// percent escapes decoded.
pub fn display_url(url: &str) -> String {
    let web = url
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        || url
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    let out = if web {
        url_for_display(url).unwrap_or_else(|_| url.to_owned())
    } else {
        to_app_url(url)
    };
    decode_uri(&out)
}

/// `decodeURI`: decode the percent escapes of UTF-8, and keep the text when it does not decode.
fn decode_uri(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

fn tween(m: Motion) -> Anim {
    if reduce_motion() == Some(true) {
        return Anim::INSTANT;
    }
    Anim::new(m.ease.tween(m.ms)).delay(m.delay_ms / 1000.0)
}

/// `StatusBubble` (`PaneOverlays.tsx:11-25`): the hover URL of the page in a tile, at the page's bottom left, or at
/// its top left while the pointer is near the bottom edge. It takes no pointer events.
pub fn status_bubble(tab: &str, max_width: f32) -> El {
    let (status, at_top) = with_panes(|p| {
        (
            p.status(tab).filter(|s| !s.is_empty()),
            p.status_at_top(tab),
        )
    });
    let text = SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        if let Some(status) = &status {
            shown.retain(|(t, _)| t != tab);
            shown.push((tab.to_owned(), status.clone()));
        }
        shown.iter().find(|(t, _)| t == tab).map(|(_, s)| s.clone())
    });
    let layer = col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
        .items_start()
        .padding(space::S)
        .key(format!("status-{tab}"));
    let layer = if at_top {
        layer.justify_start()
    } else {
        layer.justify_end()
    };
    let Some(text) = text else {
        return layer;
    };
    let colors = window_colors(use_theme().dark);
    let label = Text::new(display_url(&text))
        .size(TypeSize::Small)
        .color(colors.status_text)
        .lines(1)
        .build();
    let (opacity, motion) = if status.is_some() {
        (1.0, STATUS_MOTION.show)
    } else {
        (0.0, STATUS_MOTION.hide)
    };
    let bubble = hud(Shape::Tile, STATUS_HEIGHT, [label])
        .key("StatusBubble")
        .max_w(max_width)
        .opacity(opacity)
        .opacity_motion(tween(motion));
    layer.child(bubble)
}

/// `SadTab` (`PaneOverlays.tsx:38-87`): the crashed page over the whole pane, or the unresponsive dialog, or nothing.
pub fn sad_tab<S: 'static>(tab: &str) -> El {
    let (crashed, unresponsive) = with_panes(|p| (p.crashed(tab), p.unresponsive(tab)));
    if crashed {
        return crashed_page::<S>(tab);
    }
    if unresponsive {
        return unresponsive_dialog::<S>(tab);
    }
    el()
}

fn crashed_page<S: 'static>(tab: &str) -> El {
    let theme = use_theme();
    let colors = window_colors(theme.dark);
    let reload_tab = tab.to_owned();
    let reload = Pill::prompt("Reload")
        .primary(true)
        .build(&theme, move |_: &mut S| {
            with_panes_mut(|p| p.clear_crashed(&reload_tab));
            with_page(|page| page.reload(&reload_tab));
        });
    col()
        .key(format!("crashed-{tab}"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(colors.crashed_background)
        .center()
        .padding(space::XXXL)
        .child(
            el().size(GLYPH[0], GLYPH[1])
                .center()
                .mb(space::XL)
                .child(symbol(
                    "exclamationmark.triangle",
                    GLYPH_SIZE,
                    WeightName::Regular,
                    theme.text_secondary,
                )),
        )
        .child(
            Text::new("This tab needs to reload")
                .size(TypeSize::Large)
                .weight(WeightName::Semibold)
                .build()
                .mb(space::S),
        )
        .child(
            Text::new("Something went wrong with this tab. Reloading often fixes it.")
                .tone(|r| r.text_secondary)
                .lines(0)
                .build()
                .align(Align::Center)
                .max_w(REASON_WIDTH)
                .mb(space::XL),
        )
        .child(reload)
}

fn unresponsive_dialog<S: 'static>(tab: &str) -> El {
    let theme = use_theme();
    let answer = |exit: bool| {
        let tab = tab.to_owned();
        move |_: &mut S| {
            with_panes_mut(|p| p.clear_unresponsive(&tab));
            with_page(|page| page.resolve_unresponsive(&tab, exit));
        }
    };
    let exit = Pill::prompt("Exit Page").build(&theme, answer(true));
    let wait = Pill::prompt("Wait")
        .primary(true)
        .build(&theme, answer(false));
    let content = col()
        .w_full()
        .child(dialog_title(
            "Page Unresponsive",
            None,
            Some(Subtitle::Text(
                "You can wait for it to become responsive or exit the page.".into(),
            )),
        ))
        .child(dialog_actions(None, None, vec![exit, wait]));
    Dialog::<S>::new(SheetSize::Xs)
        .pad(space::XL)
        .build(&format!("unresponsive-{tab}"), || content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_url_drops_the_scheme_and_decodes_escapes() {
        assert_eq!(decode_uri("a%20b%E2%9C%93"), "a b\u{2713}");
        assert_eq!(decode_uri("100%"), "100%");
        assert_eq!(decode_uri("%FF"), "%FF");
        assert!(!display_url("https://example.com/a%20b").starts_with("https://"));
        assert!(display_url("https://example.com/a%20b").contains("a b"));
    }
}
