// Ported from ardia apps/browser/src/components/ui/motion.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The motion section of the kit gallery: every motion helper on a plate you can press, hover
//! or switch, so the curves, springs, press scale, hover fill and hover slot can be judged by
//! eye. It has no Ardia counterpart; it shows what `motion.ts`, `Squish.tsx`, `HoverFill.tsx`
//! and `HoverSlot.tsx` do.
//! The colors and the type come from `crate::ui::theme`; the gallery draws the theme in scope.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::ui::theme::{Theme, TypeSize, font, use_theme};
use rune::{Color, El, Phase, col, el, row, text};

use super::hover::{hover_fill, hover_swap};
use super::hover_slot::{Align, HOVER_SLOT_WIDTH, Reserve, Slot, SlotState, Width, slot};
use super::press::{Press, PressScale, SquishKind, button_motion, press_scale, squish};
use super::source::{PressMotion, bounce_on, press_motion, reduce_motion, set_press_motion};

/// What the gallery keeps between view runs: a view re-runs on every commit.
struct Handles {
    icon: Press,
    control: Press,
    row: Press,
    tile: Press,
    fill_hovered: Rc<Cell<bool>>,
    swap_hovered: Rc<Cell<bool>>,
    always_row_hovered: Rc<Cell<bool>>,
    hover_row_hovered: Rc<Cell<bool>>,
    always_slot: Slot,
    hover_slot: Slot,
}

thread_local! {
    static HANDLES: Handles = Handles {
        icon: PressScale::new(true, button_motion::ICON_PRESS_SCALE),
        control: PressScale::new(true, button_motion::CONTROL_PRESS_SCALE),
        row: PressScale::new(false, 1.0),
        tile: PressScale::new(false, 1.0),
        fill_hovered: Rc::new(Cell::new(false)),
        swap_hovered: Rc::new(Cell::new(false)),
        always_row_hovered: Rc::new(Cell::new(false)),
        hover_row_hovered: Rc::new(Cell::new(false)),
        always_slot: Rc::new(RefCell::new(SlotState::default())),
        hover_slot: Rc::new(RefCell::new(SlotState::default())),
    };
}

/// The motion section: press feedback, hover fill, hover swap and hover slots.
pub fn gallery() -> El {
    HANDLES.with(|h| {
        let theme = use_theme();
        col()
            .gap(14.0)
            .child(heading("Motion", theme.text_primary))
            .child(mode_switch(&theme))
            .child(section(
                "Press: the dip and the spring back",
                theme.text_secondary,
                press_row(h, &theme),
            ))
            .child(section(
                "Hover fill: in 50 ms, out 200 ms",
                theme.text_secondary,
                fill_row(h, &theme),
            ))
            .child(section(
                "Hover slot: reserve always and on hover",
                theme.text_secondary,
                slot_rows(h, &theme),
            ))
    })
}

fn heading(label: &str, color: Color) -> El {
    text(label).font(font(TypeSize::Caption)).color(color)
}

fn section(title: &str, color: Color, body: El) -> El {
    col()
        .gap(8.0)
        .child(text(title).font(font(TypeSize::Caption)).color(color))
        .child(body)
}

/// A plate that flips Still and Bounce on release; `press_motion` and Reduce Motion read out
/// next to it.
fn mode_switch(theme: &Theme) -> El {
    let label = format!(
        "Press motion: {}   Reduce Motion: {}",
        if press_motion() == PressMotion::Bounce {
            "Bounce"
        } else {
            "Still"
        },
        match reduce_motion() {
            Some(true) => "on",
            Some(false) => "off",
            None => "unknown",
        },
    );
    let plate = plate(
        theme.url_pill,
        130.0,
        28.0,
        "Switch motion",
        theme.text_primary,
    )
    .on_drag_any(|drag, tx| {
        if drag.phase == Phase::Up && !drag.cancelled() {
            set_press_motion(if press_motion() == PressMotion::Bounce {
                PressMotion::Still
            } else {
                PressMotion::Bounce
            });
            tx.animated();
        }
    });
    row().gap(12.0).items_center().child(plate).child(
        text(label)
            .font(font(TypeSize::Caption))
            .color(theme.text_secondary),
    )
}

fn plate(fill: Color, w: f32, h: f32, label: &str, color: Color) -> El {
    el().w(w)
        .h(h)
        .radius(8.0)
        .fill(fill)
        .center()
        .child(text(label).font(font(TypeSize::Caption)).color(color))
}

fn press_row(h: &Handles, theme: &Theme) -> El {
    let squished = |press: &Press, kind: SquishKind, label: &str, w: f32, ht: f32| {
        squish(
            plate(theme.card, w, ht, label, theme.text_primary).border(1.0, theme.card_edge),
            Some(kind),
            press,
        )
    };
    row()
        .gap(12.0)
        .items_center()
        .child(press_scale(
            plate(theme.url_pill, 28.0, 28.0, "A", theme.text_primary),
            &h.icon,
        ))
        .child(press_scale(
            plate(theme.url_pill, 110.0, 28.0, "Control", theme.text_primary),
            &h.control,
        ))
        .child(squished(&h.row, SquishKind::Row, "Row", 150.0, 30.0))
        .child(squished(&h.tile, SquishKind::Tile, "Tile", 70.0, 70.0))
        .child(
            text(if bounce_on() {
                "bounce: rows and tiles squish"
            } else {
                "still: rows and tiles stay"
            })
            .font(font(TypeSize::Caption))
            .color(theme.text_secondary),
        )
}

fn hover_cell(el: El, cell: &Rc<Cell<bool>>) -> El {
    let cell = Rc::clone(cell);
    el.on_hover_change_any(move |inside, tx| {
        cell.set(inside);
        tx.animated();
    })
}

fn fill_row(h: &Handles, theme: &Theme) -> El {
    let fill = hover_cell(
        plate(
            theme.url_pill,
            130.0,
            32.0,
            "Hover fill",
            theme.text_primary,
        )
        .child(
            hover_fill()
                .shown(h.fill_hovered.get())
                .color(theme.row_hover)
                .radius(8.0)
                .build(),
        ),
        &h.fill_hovered,
    );
    let swap = hover_cell(
        plate(theme.card, 130.0, 32.0, "Hover swap", theme.text_primary).child(
            hover_swap(Some(theme.card))
                .shown(h.swap_hovered.get())
                .color(theme.tab_pressed)
                .radius(8.0)
                .build(),
        ),
        &h.swap_hovered,
    );
    row().gap(12.0).child(fill).child(swap)
}

fn slot_row(
    label: &str,
    hovered: &Rc<Cell<bool>>,
    state: &Slot,
    reserve: Reserve,
    theme: &Theme,
) -> El {
    state.borrow_mut().hovered = hovered.get();
    let close = plate(theme.tab_pressed, 18.0, 18.0, "x", theme.text_primary);
    let at_rest = (reserve == Reserve::Always).then(|| {
        text("o")
            .font(font(TypeSize::Caption))
            .color(theme.text_secondary)
    });
    let frame = slot(
        state,
        Width::Fixed(HOVER_SLOT_WIDTH),
        reserve,
        Align::End,
        Some(close),
        at_rest,
    );
    let tab = row()
        .w(180.0)
        .h(30.0)
        .px(8.0)
        .radius(6.0)
        .fill(theme.card)
        .items_center()
        .child(
            text(label)
                .font(font(TypeSize::Caption))
                .color(theme.text_primary)
                .grow(1.0),
        )
        .children(frame);
    hover_cell(tab, hovered)
}

fn slot_rows(h: &Handles, theme: &Theme) -> El {
    col()
        .gap(8.0)
        .child(slot_row(
            "Reserve always",
            &h.always_row_hovered,
            &h.always_slot,
            Reserve::Always,
            theme,
        ))
        .child(slot_row(
            "Reserve on hover",
            &h.hover_row_hovered,
            &h.hover_slot,
            Reserve::Hover,
            theme,
        ))
}
