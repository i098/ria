// Ria original, no Ardia source.
//! The floating section of the kit gallery: a flat and a glass panel, a menu, a popover that opens and closes, a
//! dialog, a toast, a hover card and a tooltip above a test point. The popover, the dialog, the toast and the
//! tooltip start shown, so a screenshot of the gallery shows them all.
//!
//! The gallery's state is local demo state in thread-local cells, and its plates flip it on a press through
//! `on_drag_any`, because the gallery is built for any state type.

use std::cell::Cell;

use rune::{Drag, El, Phase, Tx, col, el, row};

use super::dialog::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use super::glass::GlassLook;
use super::menu::{MenuRow, menu_separator};
use super::overlays::{hover_card, tooltip_above};
use super::panel::Panel;
use super::popover::{
    PanelHeader, Popover, PopoverWidth, panel, panel_close_button, panel_radius, popover_surface,
};
use super::source::{glass_look, set_glass_look};
use super::toast::Toast;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{RadiusName, Theme, TypeSize, WeightName, radius, shadow, space, use_theme};

thread_local! {
    static POPOVER_OPEN: Cell<bool> = const { Cell::new(true) };
    static DIALOG_OPEN: Cell<bool> = const { Cell::new(true) };
    static TOAST_SHOWN: Cell<bool> = const { Cell::new(true) };
    static TOOLTIP_ACTIVE: Cell<bool> = const { Cell::new(true) };
    static PICKED: Cell<usize> = const { Cell::new(0) };
}

/// The floating section.
pub fn gallery() -> El {
    let theme = use_theme();
    col()
        .gap(space::XL)
        .child(glass_switch(&theme))
        .child(section("Panel: flat, then pane glass", panels(&theme)))
        .child(section(
            "Menu: rows, a separator, states",
            menu_panel(&theme),
        ))
        .child(section("Popover: opens and closes", popover_stage(&theme)))
        .child(section("Dialog", dialog_stage(&theme)))
        .child(section("Toast", toast_stage(&theme)))
        .child(section(
            "Hover card and tooltip above a test point",
            card_and_tooltip(&theme),
        ))
}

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

/// A press that flips the demo state; `on_drag_any` because the gallery has no state type.
fn on_tap(el: El, flip: impl Fn() + 'static) -> El {
    el.on_drag_any(move |drag: &mut Drag, tx: &mut Tx| {
        if drag.phase == Phase::Up && !drag.cancelled() {
            flip();
            tx.animated();
        }
    })
}

fn toggle(cell: &'static std::thread::LocalKey<Cell<bool>>) -> impl Fn() + 'static {
    move || cell.with(|c| c.set(!c.get()))
}

fn plate(theme: &Theme, label: &str) -> El {
    el().h(28.0)
        .px(space::L)
        .radius(radius(RadiusName::Control))
        .fill(theme.card)
        .border(1.0, theme.card_edge)
        .hover(theme.row_hover)
        .center()
        .child(Text::new(label).size(TypeSize::Small).build())
}

fn glass_switch(theme: &Theme) -> El {
    let look = glass_look();
    let on = look.panes;
    let label = if on { "Glass: on" } else { "Glass: off" };
    on_tap(plate(theme, label), move || {
        set_glass_look(GlassLook {
            controls: !on,
            panes: !on,
            tint: 0.0,
        })
    })
}

fn sample_text(theme: &Theme, text: &str) -> El {
    Text::new(text).color(theme.text_primary).build()
}

fn panels(theme: &Theme) -> El {
    let flat = Panel::new(panel_radius())
        .shadow(shadow::CARD)
        .build()
        .w(200.0)
        .padding(panel::INSET)
        .child(sample_text(theme, "Flat panel"));
    let glass = Panel::new(panel_radius())
        .glass(true)
        .shadow(shadow::CARD)
        .build()
        .w(200.0)
        .padding(panel::INSET)
        .child(sample_text(theme, "Glass panel"));
    row().gap(space::XL).child(flat).child(glass)
}

fn menu_rows() -> El {
    let picked = PICKED.with(Cell::get);
    let pick = |i: usize| move || PICKED.with(|c| c.set(i));
    col()
        .py(panel::LIST_PADDING)
        .child(
            MenuRow::new("New tab")
                .icon("plus")
                .selected(picked == 0)
                .action(move |e| on_tap(e, pick(0)))
                .build(),
        )
        .child(
            MenuRow::new("Pin extension")
                .icon("pin")
                .detail("Keep it in the toolbar")
                .selected(picked == 1)
                .action(move |e| on_tap(e, pick(1)))
                .build(),
        )
        .child(MenuRow::new("Not pressable").icon("info.circle").build())
        .child(
            MenuRow::new("Disabled")
                .icon("nosign")
                .disabled(true)
                .action(|e| e)
                .build(),
        )
        .child(
            MenuRow::new("Ringed")
                .icon("star")
                .ring(true)
                .action(|e| on_tap(e, || {}))
                .build(),
        )
        .child(menu_separator())
        .child(
            MenuRow::new("Remove from Ria")
                .icon("trash")
                .destructive(true)
                .action(|e| on_tap(e, || {}))
                .build(),
        )
}

fn menu_panel(_theme: &Theme) -> El {
    popover_surface(false, menu_rows).w(PopoverWidth::S.points())
}

fn popover_stage(theme: &Theme) -> El {
    let open = POPOVER_OPEN.with(Cell::get);
    let label = if open {
        "Close popover"
    } else {
        "Open popover"
    };
    let mut stage = el()
        .w(420.0)
        .h(360.0)
        .child(on_tap(plate(theme, label), toggle(&POPOVER_OPEN)));
    if open {
        stage = stage.child(Popover::<()>::new(PopoverWidth::S, 40.0).left(0.0).build(
            "gallery-popover",
            || {
                let icon = symbol("puzzlepiece.fill", 16.0, WeightName::Regular, theme.icon);
                col()
                    .child(
                        PanelHeader::new(icon, "Extension")
                            .subtitle("Can read this site")
                            .build(),
                    )
                    .child(menu_rows())
                    // Inert: its handler is typed for `()`, not the host's state (see `on_tap`).
                    .child(panel_close_button::<()>(None, |_| {}).inert())
            },
        ));
    }
    stage
}

fn dialog_stage(theme: &Theme) -> El {
    let open = DIALOG_OPEN.with(Cell::get);
    let label = if open { "Close dialog" } else { "Open dialog" };
    let mut stage = el().w(560.0).h(280.0).radius(radius(RadiusName::Panel));
    if open {
        stage = stage.child(Dialog::<()>::new(SheetSize::Xs).animated(true).build(
            "gallery-dialog",
            || {
                col()
                    .child(dialog_title(
                        "Clear browsing data?",
                        None,
                        Some(Subtitle::Text(
                            "History, cookies and the cache of the last hour go away.".into(),
                        )),
                    ))
                    .child(dialog_actions(
                        None,
                        None,
                        vec![on_tap(plate(theme, "Cancel"), toggle(&DIALOG_OPEN))],
                    ))
            },
        ));
    }
    col()
        .gap(space::M)
        .child(on_tap(plate(theme, label), toggle(&DIALOG_OPEN)))
        .child(stage)
}

fn toast_stage(theme: &Theme) -> El {
    let shown = TOAST_SHOWN.with(Cell::get);
    let label = if shown { "Hide toast" } else { "Show toast" };
    let mut stage = el().w(560.0).h(120.0);
    if shown {
        // Inert: the chip's handler is typed for `()`, not the host's state (see `on_tap`).
        stage = stage.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(
                    Toast::new("Downloaded")
                        .message("report.pdf is in Downloads")
                        .icon("arrow.down.circle")
                        .action::<()>("Show", |_| {})
                        .build("gallery-toast"),
                ),
        );
    }
    col()
        .gap(space::M)
        .child(on_tap(plate(theme, label), toggle(&TOAST_SHOWN)))
        .child(stage)
}

fn card_and_tooltip(theme: &Theme) -> El {
    let active = TOOLTIP_ACTIVE.with(Cell::get);
    let label = if active {
        "Tooltip: active"
    } else {
        "Tooltip: off"
    };
    let point = 140.0;
    let mut stage = el().w(280.0).h(120.0).child(
        el().pin(Some(point - 3.0), None, None, Some(27.0))
            .size(6.0, 6.0)
            .radius(3.0)
            .fill(theme.destructive),
    );
    if let Some(tip) = tooltip_above("gallery-tooltip", "Reload this page", active, point, 36.0) {
        stage = stage.child(tip);
    }
    row()
        .gap(space::XL)
        .items_center()
        .child(hover_card(220.0, Some(panel::INSET)).child(sample_text(theme, "A hover card")))
        .child(stage)
        .child(on_tap(plate(theme, label), toggle(&TOOLTIP_ACTIVE)))
}
