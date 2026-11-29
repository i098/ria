// Ported from ardia apps/browser/src/components/window/TabWebView.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The page slot of a tab pane (`TabWebView`, `TabWebView.tsx:70-382`): the page of the tab with its visible,
//! selected, warm and peek-source props, and [`PageHandle`], the engine calls a pane makes (`webviews.get(tabId)`).
//!
//! Changes from Ardia:
//! - Ria has no page engine in the UI crate yet. [`PageHandle`] stands in for it, and the placeholder page draws a
//!   flat surface with the tab's title and address, and the load progress while the page loads. The engine swap
//!   (`useRetiringEngine`) and the engine's own events (load error, downloads, zoom, find, media, badges,
//!   picture in picture, display media, notifications, selection and scroll) belong to the engine that reports them.
//! - The placeholder page reports the events it can make: a press focuses the pane (`onPagePress`), the pointer over
//!   the address reports a hover status (`onStatus`), and the first draw marks the tab ready (`markTabReady`).
//! - An arriving page draws at zero opacity until it is ready (`ARRIVING`, `TabWebView.tsx:68`); Rune fades it in
//!   on a step under Reduce Motion, as Ardia swaps it.

use rune::{Anim, El, Tx, col, el};

use super::state::{with_panes, with_panes_mut};
use crate::ui::motion::{curve, duration, reduce_motion};
use crate::ui::primitives::{ProgressTrack, Text};
use crate::ui::theme::{TypeSize, space};

/// `webviews.get(tabId)` (`state/tabs/webviewHandles.ts`): what the pane asks of the page's engine.
pub trait PageHandle {
    fn reload(&mut self, tab: &str);
    fn stop_loading(&mut self, tab: &str);
    fn set_muted(&mut self, tab: &str, muted: bool);
    /// Answer the unresponsive page: `exit` ends the page, else the engine waits for it.
    fn resolve_unresponsive(&mut self, tab: &str, exit: bool);
}

/// The props of `TabWebView` (`TabWebView.tsx:66`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageProps<'a> {
    pub tab: &'a str,
    pub visible: bool,
    pub selected: bool,
    pub warm: bool,
    /// The tab whose peek this page shows (`peekOf`); `None` for a tab's own page.
    pub peek_of: Option<&'a str>,
}

/// The opacity an arriving page draws at: zero until the engine reports the page ready, on a step under Reduce
/// Motion.
fn arriving(ready: bool) -> (f32, Anim) {
    let anim = if reduce_motion() == Some(true) {
        Anim::INSTANT
    } else {
        curve::ENTER.tween(duration::BASE).into()
    };
    (if ready { 1.0 } else { 0.0 }, anim)
}

/// The page of `props.tab`. A page that is neither visible nor warm keeps its place and draws nothing; a warm page
/// keeps its layout under the card.
pub fn web_view<S: 'static>(props: PageProps) -> El {
    let tab = props.tab.to_owned();
    let (title, url, loading, progress, ready) = with_panes(|p| {
        (
            p.title(&tab),
            p.url(&tab),
            p.is_loading(&tab),
            p.progress(&tab),
            p.ready(&tab),
        )
    });
    let slot = el().key(format!("page-{tab}")).w_full().h_full();
    if !props.visible && !props.warm {
        return slot.inert();
    }
    let (opacity, anim) = arriving(ready);
    let hover_tab = tab.clone();
    let hover_url = url.clone();
    let address = el()
        .child(
            Text::new(url)
                .size(TypeSize::Small)
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build(),
        )
        .on_hover_change(move |_: &mut S, over: bool, _: &mut Tx| {
            let status = over.then(|| hover_url.clone());
            with_panes_mut(|p| p.set_status(&hover_tab, status));
        });
    let mut page = col()
        .w_full()
        .h_full()
        .center()
        .gap(space::XS)
        .px(space::XL)
        .child(Text::new(title).size(TypeSize::Title).lines(1).build())
        .child(address);
    if loading {
        page = page.child(
            el().absolute(0.0, 0.0)
                .w_full()
                .child(ProgressTrack::new(progress).hide_track().build()),
        );
    }
    let ready_tab = tab.clone();
    let press_tab = tab;
    let selectable = props.visible && !props.selected && props.peek_of.is_none();
    slot.opacity(opacity)
        .opacity_motion(anim)
        .on_visible(move |_: &mut S, shown, _| {
            if shown {
                with_panes_mut(|p| p.mark_ready(&ready_tab));
            }
        })
        .on_press(move |_: &mut S| {
            if selectable {
                with_panes_mut(|p| p.activate(&press_tab));
            }
        })
        .child(page)
}
