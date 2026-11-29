// Ported from ardia apps/browser/src/components/plugins/SurfaceMarkdown.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SurfaceMarkdown`: the blocks of a plugin's Markdown, with formatted inline spans.
//!
//! Changes from Ardia:
//! - The spans of one block are one Rune rich text: bold, italic and code are `Span`s, and a link is a `Link`
//!   whose press goes to the placeholder provider in place of `newTab`.
//! - A code block scrolls sideways with `El::scroll_x`, as Ardia's horizontal `ScrollView` does.

use ria_state::shared::plugin_markdown::{
    MarkdownBlock, MarkdownListItem, MarkdownSpan, parse_markdown,
};
use rune::{El, Link, Span, Tx, col, el, rich, row, text};

use super::basics::secondary;
use super::surface::{Surface, kit};
use super::tokens;
use crate::host::Host;
use crate::ui::primitives::Divider;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, font, radius, space, weight, with_mono};

/// `HEADING_SIZE`.
fn heading_size(level: usize) -> TypeSize {
    match level {
        1 => TypeSize::Large,
        2 => TypeSize::Title,
        _ => TypeSize::Body,
    }
}

/// `SurfaceMarkdown`: the parsed blocks of `source`.
pub fn markdown<S: Host>(cx: Surface, source: &str, key: &str) -> El {
    blocks::<S>(cx, &parse_markdown(source, 0.0), key)
}

fn blocks<S: Host>(cx: Surface, blocks: &[MarkdownBlock], key: &str) -> El {
    col().w_full().gap(space::M).children(
        blocks
            .iter()
            .enumerate()
            .map(|(index, block)| block_view::<S>(cx, block, &format!("{key}/md{index}"))),
    )
}

fn block_view<S: Host>(cx: Surface, block: &MarkdownBlock, key: &str) -> El {
    let roles = &cx.theme.roles;
    match block {
        MarkdownBlock::Heading { level, spans } => {
            let mut style = font(heading_size(*level));
            style.weight = weight(if *level == 3 {
                WeightName::Semibold
            } else {
                WeightName::Bold
            });
            spans_text::<S>(cx, spans, style).role("heading")
        }
        MarkdownBlock::Paragraph { spans } => {
            spans_text::<S>(cx, spans, font(TypeSize::Body)).shrink()
        }
        MarkdownBlock::Code { text: code, .. } => el()
            .w_full()
            .fill(roles.chip_fill)
            .radius(radius(RadiusName::Control))
            .clip_rounded(radius(RadiusName::Control))
            .child(
                el().key(format!("{key}/code")).w_full().scroll_x().child(
                    el().padding(space::S).child(
                        text(code.clone())
                            .font(with_mono(font(TypeSize::Small)))
                            .color(roles.text_primary)
                            .selectable(true),
                    ),
                ),
            ),
        MarkdownBlock::List { items, .. } => col()
            .w_full()
            .gap(space::XS)
            .children(items.iter().map(|item| list_item::<S>(cx, item))),
        MarkdownBlock::Quote { blocks: inner } => row()
            .w_full()
            .gap(space::S)
            .items_stretch()
            .child(el().w(space::XXS).radius(space::XXS).fill(roles.divider))
            .child(el().grow(1.0).child(blocks::<S>(cx, inner, key))),
        MarkdownBlock::Rule => Divider::new().build(),
    }
}

fn list_item<S: Host>(cx: Surface, item: &MarkdownListItem) -> El {
    row()
        .w_full()
        .gap(space::XS)
        .pl(item.depth as f32 * tokens::INDENT)
        .child(
            el().min_w(tokens::INDENT).child(
                text(item.marker.clone())
                    .font(font(TypeSize::Body))
                    .color(secondary(&cx.theme.roles)),
            ),
        )
        .child(spans_text::<S>(cx, &item.spans, font(TypeSize::Body)).grow(1.0))
}

/// `Spans`: one selectable rich text; a link opens through the provider.
fn spans_text<S: Host>(cx: Surface, spans: &[MarkdownSpan], style: rune::TextStyle) -> El {
    let roles = &cx.theme.roles;
    let mut content = String::new();
    let mut styled = Vec::new();
    let mut links = Vec::new();
    for span in spans {
        let start = content.len();
        content.push_str(&span.text);
        let end = content.len();
        if !span.bold && !span.italic && !span.code && span.url.is_none() {
            continue;
        }
        let mut s = Span::new(start, end);
        if span.bold {
            s = s.weight(weight(WeightName::Bold));
        }
        if span.italic {
            s = s.italic();
        }
        if span.code {
            s = s.mono().bg(roles.chip_fill, space::XXS);
        }
        if let Some(url) = &span.url {
            s = s.color(roles.accent).underline(roles.accent);
            links.push(Link::new(start..end, url.clone()).role("link"));
        }
        styled.push(s);
    }
    let mut t = rich(content, styled)
        .font(style)
        .color(roles.text_primary)
        .selectable(true);
    if links.is_empty() {
        return t;
    }
    for link in links {
        t = t.link(link);
    }
    let instance = cx.instance.to_owned();
    t.on_link(move |s: &mut S, url: &str, _: &mut Tx| kit(s).open_tab(&instance, url))
}
