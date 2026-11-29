// Ported from ardia apps/browser/src/components/media/ShareBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ShareBar` (`ShareBar.tsx`): the bar over the visible page while a share involves it.
//!
//! Changes from Ardia:
//! - The "last bar" ref (ShareBar.tsx:25-27) is [`super::Share`]'s `bar_last`.
//! - The height springs between 0 and 38 points on a timing spring of 150 ms (A-173), in place of
//!   `Animated.timing` with `curve.enter`: Rune springs a layout change, and has no eased timing for one.
//! - `rectangle.inset.filled` has no kit glyph: the dot holds a white rounded rectangle of its size.
//! - The host falls back to the origin only: the placeholder store gives every share its origin, so the page and
//!   tab fallbacks (`pageOf`, `currentTab`) have nothing to read.

use rune::{El, Span, col, el, rich, row};

use super::{act, share_tokens, with_share};
use crate::ui::controls::Pill;
use crate::ui::floating::timing_spring;
use crate::ui::motion::duration;
use crate::ui::primitives::dot;
use crate::ui::theme::{TypeSize, WeightName, font, ink, space, use_theme, weight};

/// `SHARE_BAR_HEIGHT` (ShareBar.tsx:12).
pub const SHARE_BAR_HEIGHT: f32 = 38.0;

/// `hostOrOrigin` (`lib/url.ts:33`): the host of `origin`, else `origin` itself.
fn host_or_origin(origin: &str) -> String {
    origin
        .split_once("://")
        .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or_default())
        .filter(|host| !host.is_empty())
        .unwrap_or(origin)
        .to_owned()
}

/// "Sharing this tab with host" or "Sharing another tab with host", with the tab words semibold (ShareBar.tsx:48-52).
fn sharing_line(is_shared: bool, host: &str) -> (String, std::ops::Range<usize>) {
    let words = if is_shared { "this tab" } else { "another tab" };
    let start = "Sharing ".len();
    (
        format!("Sharing {words} with {host}"),
        start..start + words.len(),
    )
}

/// The bar of the visible tab: its content while a share involves the tab, and its last content, closing, after.
/// Nothing before the first share.
pub fn view<S: 'static>() -> El {
    let Some((tab_id, visible, (capturer, share))) = with_share(|s| {
        let tab_id = s.fixture.tab_id.clone();
        let visible = s.fixture.share_for(&tab_id).is_some();
        s.bar_last.clone().map(|last| (tab_id, visible, last))
    }) else {
        return el();
    };
    let theme = use_theme();
    let tokens = share_tokens();
    let is_shared = share.captured_tab_id == tab_id;
    let (line, bold) = sharing_line(is_shared, &host_or_origin(&share.origin));
    let label = rich(
        line,
        vec![Span {
            start: bold.start as u32,
            end: bold.end as u32,
            weight: Some(weight(WeightName::Semibold)),
            ..Span::default()
        }],
    )
    .font(font(TypeSize::Body))
    .color(theme.text_secondary)
    .truncate();
    let mark = el().size(9.0, 7.0).radius(1.5).fill(ink::WHITE);
    let action = if is_shared {
        let capturer = capturer.clone();
        Pill::chip("Stop Sharing").build(&theme, move |_: &mut S| {
            let capturer = capturer.clone();
            act(move |s| s.fixture.stop_sharing(&capturer));
        })
    } else {
        let (capturer, tab_id) = (capturer.clone(), tab_id.clone());
        Pill::chip("Share This Tab Instead")
            .primary(true)
            .build(&theme, move |_: &mut S| {
                let (capturer, tab_id) = (capturer.clone(), tab_id.clone());
                act(move |s| s.fixture.share_instead(&capturer, &tab_id));
            })
    };
    let dismiss = Pill::chip("Dismiss").build(&theme, move |_: &mut S| {
        let (capturer, tab_id) = (capturer.clone(), tab_id.clone());
        act(move |s| s.fixture.dismiss_share_bar(&capturer, &tab_id));
    });
    let bar = row()
        .h(SHARE_BAR_HEIGHT)
        .items_center()
        .gap(space::ML)
        .pl(space::L)
        .pr(space::M)
        .border_sides([0.0, 0.0, 0.5, 0.0], tokens.share_bar_border)
        .child(dot(
            20.0,
            theme.destructive,
            None,
            Some(el().size(14.0, 14.0).center().child(mark)),
        ))
        .child(el().grow(1.0).shrink().min_w(0.0).child(label))
        .child(action)
        .child(dismiss);
    col()
        .key("share-bar")
        .w_full()
        .h(if visible { SHARE_BAR_HEIGHT } else { 0.0 })
        .clip_rounded(0.0)
        .motion(timing_spring(duration::BASE))
        .child(bar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_names_the_tab_and_the_receiver_host() {
        let host = host_or_origin("https://meet.example.com");
        assert_eq!(host, "meet.example.com");
        assert_eq!(host_or_origin("about:blank"), "about:blank");
        let (line, bold) = sharing_line(false, &host);
        assert_eq!(line, "Sharing another tab with meet.example.com");
        assert_eq!(&line[bold], "another tab");
    }
}
