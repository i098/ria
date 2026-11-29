// Ported from ardia apps/browser/src/components/sidebar/LiveFolderRows.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of a live folder that are not items (`LiveFolderRows.tsx`): the section label, the note, "Show N
//! More", and the stack row with the fold of its members.
//!
//! Changes from Ardia:
//! - `noteLiveStackHide` (telemetry) is not ported; hiding a stack only hides it.
//! - The stack row draws `square.stack`: the symbol table of Ria has no `square.stack.3d.up` yet.
//! - The chevron turns on `curve.enter` over `SIDEBAR_MOTION.fold` (A-113) with Rune's rotate motion, and at once
//!   when reduced motion is on.

use rune::{Color, El, col, el};

use super::LiveCx;
use super::item::live_item_row;
use super::provider::{LiveTab, LiveUi, live_tab_open, show_all_key, stack_members, with_live};
use crate::host::Host;
use crate::sidebar::kit::icons::refresh_spinner;
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::row::sidebar_list_row;
use crate::sidebar::kit::tokens::{sidebar_motion, tab_row};
use crate::sidebar::rows::fold::{FoldMember, fold};
use crate::ui::controls::IconSize;
use crate::ui::controls::button::IconButton;
use crate::ui::motion::hover_slot::{Align, HOVER_SLOT_WIDTH, Reserve, Width, slot};
use crate::ui::motion::{curve, reduce_motion};
use crate::ui::primitives::badge::{Badge, BadgeSize};
use crate::ui::primitives::symbol::symbol;
use crate::ui::primitives::text::Text;
use crate::ui::theme::layout;
use crate::ui::theme::look::{TypeSize, WeightName, sidebar_line_height};
use crate::ui::theme::tokens::space;

/// The height of a section label (`SECTION_HEIGHT`, `LiveFolderRows.tsx:19`).
pub const SECTION_HEIGHT: f32 = 22.0;
/// The height of a note row.
pub const NOTE_HEIGHT: f32 = 28.0;
/// The height of the "Show N More" and stack rows.
pub const LIST_ROW_HEIGHT: f32 = 26.0;

/// The press of a note row.
pub type NotePress<S> = Box<dyn Fn(&mut S)>;

/// A symbol centred in a square box, as Ardia sizes a `Symbol` with a style.
pub fn glyph(name: &str, size: f32, weight: WeightName, color: Color, side: f32) -> El {
    el().size(side, side)
        .center()
        .child(symbol(name, size, weight, color))
}

/// `SectionTitle` (`LiveFolderRows.tsx:21-23`).
pub fn section_title(cx: &LiveCx, title: &str) -> El {
    section_label(
        &cx.theme,
        title,
        tab_row::CONTENT_LEFT,
        SECTION_HEIGHT - space::XXS - sidebar_line_height(TypeSize::Caption),
        space::XXS,
        None,
    )
}

/// `NoteRow` (`LiveFolderRows.tsx:25-42`): a spinner or a warning, and two lines of small text. A note with a
/// press fills on hover.
pub fn note_row<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    text: &str,
    icon: Option<&str>,
    spinner: bool,
    on_press: Option<NotePress<S>>,
) -> El {
    let theme = &cx.theme;
    let key = format!("note:{folder_id}");
    let hovered = live.hovered(&key);
    let lead = if spinner {
        Some(el().size(16.0, 16.0).center().child(refresh_spinner(
            true,
            glyph(
                "arrow.triangle.2.circlepath",
                10.0,
                WeightName::Regular,
                theme.text_secondary,
                14.0,
            ),
        )))
    } else {
        icon.map(|icon| glyph(icon, 10.0, WeightName::Regular, cx.colors.pending, 16.0))
    };
    let label = Text::new(text)
        .size(TypeSize::Small)
        .color(theme.text_secondary)
        .lines(2)
        .build()
        .grow(1.0);
    let fill = (on_press.is_some() && hovered).then_some(theme.row_hover);
    let body = sidebar_list_row(
        NOTE_HEIGHT,
        fill,
        tab_row::TRAILING,
        lead.into_iter().chain([label]),
    )
    .gap(space::S)
    .key(format!("live-note-{folder_id}"))
    .on_hover_change(move |_: &mut S, on, _: &mut rune::Tx| with_live(|l| l.set_hovered(&key, on)));
    match on_press {
        Some(press) => body
            .role("button")
            .label(text.to_owned())
            .on_press(move |s: &mut S| press(s)),
        None => body,
    }
}

/// `MoreRow` (`LiveFolderRows.tsx:57-73`): "Show N More"; a press shows every row of the section.
pub fn more_row<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    section: &str,
    count: usize,
) -> El {
    let theme = &cx.theme;
    let key = show_all_key(folder_id, section);
    let hover_key = format!("more:{key}");
    let hovered = live.hovered(&hover_key);
    let label = Text::new(format!("Show {count} More"))
        .size(TypeSize::Small)
        .color(theme.text_secondary)
        .build()
        .ml(tab_row::TITLE_GAP);
    sidebar_list_row(
        LIST_ROW_HEIGHT,
        hovered.then_some(theme.row_hover),
        0.0,
        [
            glyph(
                "ellipsis",
                11.0,
                WeightName::Regular,
                theme.text_secondary,
                16.0,
            ),
            label,
        ],
    )
    .key(format!("live-more-{key}"))
    .role("button")
    .label(format!("Show {count} More"))
    .on_hover_change(move |_: &mut S, on, _: &mut rune::Tx| {
        with_live(|l| l.set_hovered(&hover_key, on))
    })
    .on_press(move |_: &mut S| {
        with_live(|l| {
            l.show_all.insert(key.clone());
        })
    })
}

/// `useStackTabOpen`: a tab shows a member of the stack, in any section of the folder.
fn stack_tab_open(
    tabs: &[LiveTab],
    items: &[ria_state::live::LiveItem],
    folder_id: &str,
    stack_id: &str,
) -> bool {
    let ids: Vec<&str> = stack_members(items, stack_id)
        .into_iter()
        .map(|it| it.id.as_str())
        .collect();
    live_tab_open(tabs, folder_id, &ids)
}

/// `StackRow` (`LiveFolderRows.tsx:78-124`): the stack mark, "`repo` stack", the count that a hide button
/// takes the place of on hover, and the chevron; below, the fold of its members.
pub fn stack_row<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    stack_id: &str,
    repo: &str,
    items: &[ria_state::live::LiveItem],
) -> El {
    let theme = &cx.theme;
    let collapsed = live.collapsed_stacks.contains(stack_id);
    let hover_key = format!("stack:{stack_id}");
    let hovered = live.hovered(&hover_key);
    let tab_open = stack_tab_open(&live.tabs, &live.items, folder_id, stack_id);
    let repo_name = repo.split('/').nth(1).unwrap_or(repo);

    let title = Text::new(format!("{repo_name} stack"))
        .size(TypeSize::Small)
        .weight(WeightName::Medium)
        .color(theme.text_secondary)
        .lines(1)
        .build()
        .grow(1.0)
        .ml(tab_row::TITLE_GAP);
    let lit = live.lit(&format!("hide-stack:{stack_id}"));
    let hide_id = stack_id.to_owned();
    let hide = IconButton::new("xmark")
        .size(IconSize::S)
        .tooltip("Hide Stack Until Refresh")
        .build(
            &cx.theme,
            &lit,
            move |_: &mut S, _| with_live(|l| l.hide_stack(&hide_id)),
            None,
        );
    let count = Badge::new(items.len()).size(BadgeSize::M).build();
    let slot_state = live.slot(&hover_key, hovered && !tab_open);
    let count_slot = slot(
        &slot_state,
        Width::Fixed(HOVER_SLOT_WIDTH),
        Reserve::Hover,
        Align::End,
        Some(hide),
        Some(count),
    )
    .map(|s| s.mr(space::XS));
    let turn = if reduce_motion() == Some(false) {
        rune::Anim::from(curve::ENTER.tween(sidebar_motion::FOLD))
    } else {
        rune::Anim::INSTANT
    };
    let chevron = glyph(
        "chevron.down",
        9.0,
        WeightName::Semibold,
        theme.text_secondary,
        12.0,
    )
    .rotate(if collapsed {
        -std::f32::consts::FRAC_PI_2
    } else {
        0.0
    })
    .rotate_motion(turn);
    let toggle_id = stack_id.to_owned();
    let head = sidebar_list_row(
        LIST_ROW_HEIGHT,
        hovered.then_some(theme.row_hover),
        space::M,
        [
            glyph(
                "square.stack",
                11.0,
                WeightName::Regular,
                theme.text_secondary,
                16.0,
            ),
            title,
        ]
        .into_iter()
        .chain(count_slot)
        .chain([chevron]),
    )
    .key(format!("live-stack-{stack_id}"))
    .role("button")
    .label(if collapsed {
        "Expand pull request stack"
    } else {
        "Collapse pull request stack"
    })
    .on_hover_change(move |_: &mut S, on, _: &mut rune::Tx| {
        with_live(|l| l.set_hovered(&hover_key, on))
    })
    .on_press(move |_: &mut S| with_live(|l| l.toggle_stack(&toggle_id)));

    let members = items
        .iter()
        .map(|item| FoldMember {
            key: item.id.clone(),
            node: live_item_row::<S>(cx, live, folder_id, item, true),
            ghost: false,
            kept: false,
        })
        .collect();
    let body = fold(
        &format!("live-stack-fold-{stack_id}"),
        collapsed,
        members,
        layout::row_height(),
        None,
    );
    col().w_full().child(head).child(
        el().w_full()
            .pt(if collapsed { 0.0 } else { layout::row_gap() })
            .child(body),
    )
}
