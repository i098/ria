// Ported from ardia apps/browser/src/components/ui/*.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The part of the kit gallery of the primitives: every primitive, each variant and state, in dark and light.
//! Ria opens it with `RIA_OPEN=kit-gallery`. A state that a pointer sets in Ardia (hover) is set on the primitive here, so every state shows at once.

use rune::{Color, El, Pixels, col, el, text};

use super::badge::{Badge, BadgeSize, BadgeTone};
use super::empty_state::{ProgressTrack, empty_state, gradient_fill};
use super::frame::{Divider, Frame, dot};
use super::key_cap::{IconTile, KeyCap, TileSize};
use super::rows::{ListRow, Row, SelectedTone, group};
use super::swatch::Swatch;
use super::symbol::{GLYPHS, spinner, symbol, tinted_image};
use super::text::{Role, Text, TextScope, with_text_scope};
use crate::ui::theme::look::{RadiusName, TypeSize, WeightName, font, radius};
use crate::ui::theme::scope::with_native_form;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};

const LONG: &str = "A title that is longer than the room it is given, so it has to stop";

/// A titled block of the gallery.
fn section(title: &str, body: El) -> El {
    col()
        .gap(space::M)
        .child(
            Text::new(title)
                .size(TypeSize::Caption)
                .weight(WeightName::Semibold)
                .tone(|r| r.text_tertiary)
                .build(),
        )
        .child(body)
}

/// A panel that holds an empty state, as the body of a page does.
fn empty_box(symbol_name: &str, title: &str, subtitle: Option<&str>) -> El {
    el().h(220.0)
        .grow(1.0)
        .fill(use_theme().roles.group_fill)
        .radius(radius(RadiusName::Tile))
        .child(empty_state(symbol_name, title, subtitle))
}

/// The samples of one row, wrapping.
fn wrap(items: impl IntoIterator<Item = El>) -> El {
    el().flex_wrap()
        .gaps(space::M, space::L)
        .center_y()
        .children(items)
}

/// A sample with a caption under it.
fn labelled(label: &str, sample: El) -> El {
    col().gap(space::XS).child(sample).child(
        Text::new(label)
            .size(TypeSize::Badge)
            .tone(|r| r.text_tertiary)
            .build(),
    )
}

fn texts() -> El {
    let sizes = [
        ("badge", TypeSize::Badge),
        ("tiny", TypeSize::Tiny),
        ("caption", TypeSize::Caption),
        ("small", TypeSize::Small),
        ("body", TypeSize::Body),
        ("title", TypeSize::Title),
        ("large", TypeSize::Large),
    ];
    let weights = [
        ("regular", WeightName::Regular),
        ("medium", WeightName::Medium),
        ("semibold", WeightName::Semibold),
        ("bold", WeightName::Bold),
    ];
    let tones: [(&str, Role); 4] = [
        ("primary", |r| r.text_primary),
        ("tab", |r| r.text_tab),
        ("secondary", |r| r.text_secondary),
        ("tertiary", |r| r.text_tertiary),
    ];
    let narrow = |e: El| el().w(150.0).child(e);
    col().gap(space::M).children([
        wrap(sizes.map(|(n, s)| Text::new(n).size(s).build())),
        wrap(weights.map(|(n, w)| Text::new(n).weight(w).build())),
        wrap(tones.map(|(n, t)| Text::new(n).tone(t).build())),
        wrap([
            labelled(
                "explicit color",
                Text::new("accent").color(use_theme().roles.accent).build(),
            ),
            labelled("one line", narrow(Text::new(LONG).lines(1).build())),
            labelled("two lines", narrow(Text::new(LONG).lines(2).build())),
            labelled(
                "sidebar scope",
                with_text_scope(TextScope::Sidebar, || Text::new("Sidebar text").build()),
            ),
            labelled("fade label", narrow(Text::new(LONG).build_fading())),
            labelled(
                "fade label, sidebar",
                narrow(with_text_scope(TextScope::Sidebar, || {
                    Text::new(LONG).build_fading()
                })),
            ),
            labelled(
                "fade label, semibold",
                narrow(Text::new(LONG).weight(WeightName::Semibold).build_fading()),
            ),
            labelled(
                "fade label with newlines",
                narrow(Text::new("one\ntwo\u{2028}three four five six seven").build_fading()),
            ),
        ]),
    ])
}

fn frames() -> El {
    let framed = || {
        Frame::new()
            .pad(space::M)
            .gap(space::S)
            .fill(|r| r.chip_fill)
            .border(|r| r.text_secondary)
            .radius(RadiusName::Tile)
    };
    let swatch = |c: Color| el().size(14.0, 14.0).fill(c);
    let roles = &use_theme().roles;
    let (accent, destructive) = (roles.accent, roles.destructive);
    wrap([
        labelled(
            "pad, gap, fill, border",
            framed()
                .build()
                .child(swatch(accent))
                .child(swatch(destructive)),
        ),
        labelled(
            "row, center",
            framed()
                .row()
                .center()
                .pad(space::L)
                .build()
                .child(swatch(accent))
                .child(swatch(destructive)),
        ),
        labelled(
            "pad x, pad y",
            Frame::new()
                .pad_x(space::XL)
                .pad_y(space::XS)
                .fill(|r| r.chip_fill)
                .build()
                .child(swatch(accent)),
        ),
        labelled(
            "divider",
            col()
                .w(120.0)
                .gap(space::S)
                .child(Divider::new().build())
                .child(Divider::new().thick().build())
                .child(Divider::new().inset(space::L).color(accent).build()),
        ),
        labelled(
            "vertical divider",
            el().h(40.0)
                .gap(space::L)
                .child(Divider::new().vertical().build())
                .child(Divider::new().vertical().thick().length(24.0).build()),
        ),
        labelled(
            "dot",
            el().gap(space::M).center_y().children([
                dot(8.0, accent, None, None),
                dot(14.0, destructive, Some((roles.text_primary, 1.0)), None),
                dot(
                    20.0,
                    accent,
                    Some((roles.text_primary, 2.0)),
                    Some(text("3").color(roles.on_accent).font(font(TypeSize::Badge))),
                ),
            ]),
        ),
    ])
}

/// An 8 by 8 sample image: a white disc on a transparent ground, for the tint.
fn sample_pixels() -> Pixels {
    let rgba = (0..64).flat_map(|i| {
        let (x, y) = ((i % 8) as f32 - 3.5, (i / 8) as f32 - 3.5);
        [255, 255, 255, if x * x + y * y < 14.0 { 255 } else { 0 }]
    });
    let pixels = Pixels::new();
    pixels.set(8, 8, rgba.collect());
    pixels
}

fn symbols() -> El {
    let weights = [
        ("regular", WeightName::Regular),
        ("medium", WeightName::Medium),
        ("semibold", WeightName::Semibold),
        ("bold", WeightName::Bold),
    ];
    let image = sample_pixels();
    let icon = use_theme().roles.icon;
    col().gap(space::L).children([
        wrap(
            GLYPHS
                .iter()
                .map(|(name, _)| labelled(name, symbol(name, 16.0, WeightName::Regular, icon))),
        ),
        wrap(weights.map(|(n, w)| labelled(n, symbol("plus", 24.0, w, icon)))),
        wrap([
            labelled(
                "unknown name",
                symbol("no.such.symbol", 16.0, WeightName::Regular, icon),
            ),
            labelled("spinner 16", spinner(16.0)),
            labelled("spinner 24", spinner(24.0)),
            labelled(
                "color",
                symbol("plus", 16.0, WeightName::Regular, use_theme().roles.accent),
            ),
            labelled("image", tinted_image(&image, None).size(24.0, 24.0)),
            labelled(
                "tinted image",
                tinted_image(&image, Some(use_theme().roles.accent)).size(24.0, 24.0),
            ),
        ]),
    ])
}

fn badges() -> El {
    let tones = [
        ("neutral", BadgeTone::Neutral),
        ("accent", BadgeTone::Accent),
        ("chip", BadgeTone::Chip),
        ("now", BadgeTone::Now),
    ];
    col().gap(space::L).children([
        wrap(
            tones
                .iter()
                .map(|(n, t)| labelled(&format!("{n}, m"), Badge::new(12).tone(*t).build())),
        ),
        wrap(tones.iter().map(|(n, t)| {
            labelled(
                &format!("{n}, s"),
                Badge::new(12).tone(*t).size(BadgeSize::S).build(),
            )
        })),
        wrap([
            labelled("outline", Badge::new("new").outline().build()),
            labelled(
                "outline, accent",
                Badge::new("new").tone(BadgeTone::Accent).outline().build(),
            ),
            labelled(
                "ring",
                Badge::new("7").ring(use_theme().roles.text_primary).build(),
            ),
            labelled(
                "fill and color",
                Badge::new("7")
                    .fill(use_theme().roles.text_primary)
                    .color(use_theme().roles.destructive)
                    .build(),
            ),
            labelled("fit 40, roomy", Badge::new("9").fit(40.0).build()),
            labelled("fit 22, tight", Badge::new("99").fit(22.0).build()),
            labelled("fit 22, shrunk", Badge::new("99999").fit(22.0).build()),
        ]),
    ])
}

fn swatches() -> El {
    let (fill, ring) = (use_theme().roles.accent, use_theme().roles.text_primary);
    let plain = |selected| Swatch::new(selected, ring).fill(fill);
    wrap([
        labelled("static", plain(false).build()),
        labelled("static, selected", plain(true).build()),
        labelled("animated, rest", plain(false).animated().build()),
        labelled(
            "animated, hover",
            plain(false).animated().hovered(true).build(),
        ),
        labelled("animated, selected", plain(true).animated().build()),
        labelled("size 32", plain(true).size(32.0).build()),
    ])
}

fn keys() -> El {
    let cap = |label: &str, e: KeyCap| labelled(label, e.build());
    let tiles = [("s", TileSize::S), ("m", TileSize::M), ("l", TileSize::L)];
    let (accent, on_accent, destructive) = (
        use_theme().roles.accent,
        use_theme().roles.on_accent,
        use_theme().roles.destructive,
    );
    col().gap(space::L).children([
        wrap([
            cap("rest", KeyCap::new(&["⌘", "K"])),
            cap("hovered", KeyCap::new(&["⌘", "K"]).hovered(true)),
            cap("editing", KeyCap::new(&["⌘"]).editing(true)),
            cap("empty", KeyCap::new(&["None"]).empty(true)),
            cap("scale 1.5", KeyCap::new(&["⌥", "⇧", "T"]).scale(1.5)),
        ]),
        wrap(tiles.map(|(n, s)| labelled(n, IconTile::new(s).symbol("globe").build()))),
        wrap([
            labelled(
                "fill and glyph",
                IconTile::new(TileSize::L)
                    .symbol("lock")
                    .fill(accent)
                    .glyph(on_accent)
                    .build(),
            ),
            labelled(
                "child",
                IconTile::new(TileSize::M)
                    .child(dot(10.0, destructive, None, None))
                    .build(),
            ),
        ]),
    ])
}

fn rows() -> El {
    let toggle = || {
        Text::new("On")
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .build()
    };
    let icon = || IconTile::new(TileSize::S).symbol("globe").build();
    let settings = group([
        Row::new().title("Title only").build(),
        Row::new()
            .title("Description and icon")
            .description("A line that explains what the row does")
            .icon(icon())
            .build(),
        Row::new()
            .title("Trailing control")
            .trailing(toggle())
            .build(),
        Row::new()
            .title("Pressable")
            .description("Shows a hover fill and a chevron when hovered")
            .icon(icon())
            .pressable()
            .build(),
        Row::new()
            .title("Pressable, hovered")
            .icon(icon())
            .pressable()
            .hovered(true)
            .build(),
        with_native_form(|| {
            Row::new()
                .title("Native form row")
                .trailing(toggle())
                .build()
        }),
    ]);
    let list = |label: &str, row: ListRow| {
        row.height(28.0).build(|state| {
            Text::new(format!(
                "{label} (hovered {}, pressed {})",
                state.hovered, state.pressed
            ))
            .size(TypeSize::Small)
            .build()
        })
    };
    col().gap(space::L).children([
        settings,
        col().gap(space::XXS).children([
            list("List row", ListRow::new()),
            list("hovered", ListRow::new().hovered(true)),
            list("pressed", ListRow::new().pressed(true)),
            list("selected", ListRow::new().selected(true)),
            list(
                "selected, accent",
                ListRow::new().selected(true).tone(SelectedTone::Accent),
            ),
        ]),
    ])
}

fn progress() -> El {
    let bar = |label: &str, e: ProgressTrack| labelled(label, el().w(160.0).child(e.build()));
    let roles = &use_theme().roles;
    let faded = el().size(160.0, 40.0).fill(roles.group_fill).child(
        gradient_fill(
            roles.accent,
            &[(0.0, 1.0), (1.0, 0.0)],
            Some(&[(0.0, 0.0), (0.3, 1.0), (1.0, 1.0)]),
        )
        .w_full()
        .h_full(),
    );
    wrap([
        bar("0", ProgressTrack::new(0.0)),
        bar("0.4", ProgressTrack::new(0.4)),
        bar("1, height 6", ProgressTrack::new(1.0).height(6.0)),
        bar("color", ProgressTrack::new(0.6).color(roles.destructive)),
        bar("no track", ProgressTrack::new(0.6).hide_track()),
        labelled("gradient fill with a fade mask", faded),
        labelled(
            "gradient fill",
            el().size(160.0, 40.0).child(
                gradient_fill(roles.destructive, &[(0.0, 0.0), (1.0, 1.0)], None)
                    .w_full()
                    .h_full(),
            ),
        ),
    ])
}

/// Every section once, in the theme of the scope it runs in.
fn sections() -> El {
    col().gap(space::XXL).children([
        section("Text and FadeLabel", texts()),
        section("Frame, Divider, Dot", frames()),
        section("Symbol, Spinner, TintedImage", symbols()),
        section("Badge", badges()),
        section("Swatch", swatches()),
        section("KeyCap, IconTile", keys()),
        section("Row, Group, ListRow", rows()),
        section(
            "EmptyState",
            el().gap(space::M).children([
                empty_box(
                    "magnifyingglass",
                    "Nothing here yet",
                    Some("Things you add show up in this list. Add the first one to see it."),
                ),
                empty_box("folder", "No folders yet", None),
            ]),
        ),
        section("ProgressTrack, GradientFill", progress()),
    ])
}

/// The sections in the theme `key` names, on the window ground of that theme, so the gallery reads on a page of the other mode.
fn half(key: &str) -> El {
    let theme = theme_for(key, None);
    let [top, bottom] = theme.window_tint;
    with_theme_override(theme, sections)
        .padding(space::XL)
        .linear_gradient(std::f32::consts::PI, [(0.0, top), (1.0, bottom)])
}

/// The part of the kit gallery of the primitives: the sections in dark, then in light.
pub fn gallery() -> El {
    col().child(half("plum:dark")).child(half("plum:light"))
}
