// Ported from ardia apps/browser/src/components/sidebar/NewTabRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The New Tab row at the end of the list (`NewTabRow.tsx`): a plus and the "New Tab" label, the count of the
//! cleaned tabs on hover, and the chevron of the overflow menu.
//!
//! Changes from Ardia:
//! - A Rust view has no component state. The hover, the measured widths, the two press states and the lit
//!   state of the chevron are in a per-thread map, keyed by the window, as the hover cells of the rows are.
//! - Rune reports the start and the end of a press as one event. The press handler first calls
//!   `noteRowPressIn`, then runs the press of `NewTabRow.tsx:76-79` in [`press_row`].
//! - The menus are not ported. A right press and the chevron write their names with `RowsUi::note`.
//! - `useShift` and `useClipped` (A-117) are not here: Ria has no `EntryMotion` yet, so the row does not slide
//!   or clip with the list.
//! - The hover fill is the hover and press track of Rune on the press area, as `controls::button::hover_fill`
//!   draws it, so the fill follows the pointer on the press area and not on the chevron.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{Color, El, Phase, Tx, col, el, row};

use super::placeholder::{NewTabInfo, RowsUi};
use super::{HOST_WINDOW, RowCx, store};
use crate::find::find_bar::with_shortcut;
use crate::host::{Host, TabAction};
use crate::sidebar::kit::row::sidebar_row_label;
use crate::sidebar::kit::tokens::{SidebarTokens, row_glyph, tab_row};
use crate::ui::controls::button::{IconButton, IconSize, Lit, hover_fill};
use crate::ui::motion::press::button_motion;
use crate::ui::motion::{
    Align, Press, PressMotion, PressScale, Reserve, SquishKind, Width, press_motion, reduce_motion,
    slot, squish,
};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::{icon_button, space};
use crate::ui::theme::{RadiusName, Theme, TypeSize, layout, radius, sidebar_points, with_alpha};

/// `NEW_TAB_LABEL_X` (`NewTabRow.tsx:23`): where the label starts in the row.
const NEW_TAB_LABEL_X: f32 = 30.0;
/// `CLEANED_HINT_RIGHT` (`NewTabRow.tsx:24`): the room right of the hint.
const CLEANED_HINT_RIGHT: f32 = 30.0;
/// `CLEANED_HINT_GAP` (`NewTabRow.tsx:25`): the least gap between the label and the hint.
const CLEANED_HINT_GAP: f32 = space::M;
/// `BUTTONS_ROOM` (`NewTabRow.tsx:26`): the room on the right of the row for the chevron.
const BUTTONS_ROOM: f32 = tab_row::TRAILING + tab_row::CLOSE_SLOT + tab_row::TRAILING;
/// The tooltip of the row (`NewTabRow.tsx:64`) after the shortcut.
const OPTION_HINT: &str = " — ⌥-click to open in Split View";

/// The widths that the row measures (`widths`, `NewTabRow.tsx:41`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    pub row: f32,
    pub label: f32,
    pub hint: f32,
}

/// `hint` (`NewTabRow.tsx:49`): the count of the cleaned tabs.
pub fn cleaned_hint(cleaned: usize) -> String {
    format!("{cleaned} cleaned")
}

/// `hintFits` (`NewTabRow.tsx:50`): the hint shows only when it fits between the label and the chevron.
pub fn hint_fits(w: Widths) -> bool {
    w.hint > 0.0
        && NEW_TAB_LABEL_X + w.label + CLEANED_HINT_GAP + w.hint <= w.row - CLEANED_HINT_RIGHT
}

/// The state of the row of one window between two runs of the view.
struct RowState {
    hovered: bool,
    widths: Widths,
    squish: Press,
    plus: Press,
    lit: Lit,
}

type Shared = Rc<RefCell<RowState>>;

thread_local! {
    static ROWS: RefCell<HashMap<String, Shared>> = RefCell::default();
}

fn row_state(window_id: &str) -> Shared {
    ROWS.with(|rows| {
        rows.borrow_mut()
            .entry(window_id.to_owned())
            .or_insert_with(|| {
                Rc::new(RefCell::new(RowState {
                    hovered: false,
                    widths: Widths::default(),
                    squish: PressScale::new(false, 1.0),
                    plus: PressScale::new(false, button_motion::ICON_PRESS_SCALE),
                    lit: Lit::new(false),
                }))
            })
            .clone()
    })
}

/// Keeps a measured width (`measure`, `NewTabRow.tsx:42-45`): Ardia rounds it up.
fn measure<S: 'static>(
    state: &Shared,
    pick: fn(&mut Widths) -> &mut f32,
) -> impl Fn(&mut S, [f32; 4], &mut Tx) + use<S> {
    let state = state.clone();
    move |_: &mut S, [_, _, w, _], tx: &mut Tx| {
        let mut s = state.borrow_mut();
        let slot = pick(&mut s.widths);
        if *slot != w.ceil() {
            *slot = w.ceil();
            tx.instant();
        }
    }
}

/// The texts that Ardia measures off screen (`NewTabRow.tsx:54-63`): the label, and the hint when tabs were cleaned.
fn measured_texts<S: 'static>(state: &Shared, hint: &str, cleaned: usize) -> El {
    col()
        .absolute(0.0, 0.0)
        .w(1000.0)
        .h(0.0)
        .opacity(0.0)
        .inert()
        .child(
            row().child(
                Text::new("New Tab")
                    .lines(1)
                    .build()
                    .on_layout_tx(measure::<S>(state, |w| &mut w.label)),
            ),
        )
        .children((cleaned > 0).then(|| {
            row().child(
                Text::new(hint.to_owned())
                    .size(TypeSize::Caption)
                    .lines(1)
                    .build()
                    .on_layout_tx(measure::<S>(state, |w| &mut w.hint)),
            )
        }))
}

/// The plus of the row (`drawnSymbol`, `NewTabRow.tsx:99-101`) on the scale of its press (`iconScale`, `:40`).
fn plus_glyph(press: &Press, tokens: &SidebarTokens, quiet: bool, ink: Color) -> El {
    let (scale, anim) = {
        let p = press.borrow();
        (p.scale(), p.anim())
    };
    el().size(row_glyph::box_size(), row_glyph::box_size())
        .center()
        .inert()
        .scale(scale)
        .scale_motion(anim)
        .child(symbol(
            "plus",
            if quiet {
                sidebar_points(10.0)
            } else {
                row_glyph::plus()
            },
            WeightName::Medium,
            if quiet { ink } else { tokens.new_tab_icon },
        ))
}

/// The hint of the cleaned tabs (`HoverSlot`, `NewTabRow.tsx:109-114`). It shows only while the row is hovered.
fn cleaned_hint_slot(hint: &str, shown: bool) -> Option<El> {
    slot(
        &Rc::new(RefCell::new(crate::ui::motion::SlotState {
            hovered: shown,
            content_width: 0.0,
        })),
        Width::Fixed(0.0),
        Reserve::Hover,
        Align::End,
        Some(
            Text::new(hint.to_owned())
                .size(TypeSize::Caption)
                .tone(|roles| roles.text_tertiary)
                .build()
                .mr(space::XXS),
        ),
        None,
    )
}

/// The chevron that opens the menu of open and recently closed tabs (`Button`, `NewTabRow.tsx:115-122`). A quiet
/// row shows it only while it is hovered.
fn open_tabs_button<S: Host>(theme: &Theme, hovered: bool, lit: &Lit, quiet: bool) -> Option<El> {
    (!quiet || hovered).then(|| {
        let ink = if hovered {
            theme.text_secondary
        } else {
            theme.text_tertiary
        };
        let glyph = icon_button::S.glyph;
        IconButton::new("chevron.down")
            .size(IconSize::S)
            .color(ink)
            .tooltip("Open and recently closed tabs")
            .child(
                el().size(icon_button::S.box_, icon_button::S.box_)
                    .center()
                    .child(symbol("chevron.down", glyph, WeightName::Semibold, ink)),
            )
            .build(
                theme,
                lit,
                |s: &mut S, _| store(s).note("New tab menu"),
                None,
            )
    })
}

/// The face under the press (`Pressable` and `Squish`, `NewTabRow.tsx:65-106`): the hover fill, the squish of bounce
/// mode, and else the dip of the plus while the pointer is down (A-145, A-146).
fn press_face(
    face: El,
    quiet: bool,
    squish_on: bool,
    squish_press: Press,
    plus: Press,
    theme: &Theme,
    tokens: &SidebarTokens,
) -> El {
    let face = hover_fill(
        face,
        if quiet {
            tokens.quiet_hover
        } else {
            theme.tab_hover
        },
        if quiet {
            tokens.quiet_pressed
        } else {
            theme.tab_pressed
        },
    );
    let face = squish(face, squish_on.then_some(SquishKind::Row), &squish_press);
    if squish_on {
        face
    } else {
        face.on_drag_any(move |drag, tx| {
            let mut p = plus.borrow_mut();
            match drag.phase {
                Phase::Down => p.press_in(tx.clock()),
                Phase::Up => p.press_out(tx.clock()),
                Phase::Move => return,
            }
            tx.animated();
        })
    }
}

/// `NewTabRow` (`NewTabRow.tsx:31-126`), keyed `new-tab-row`.
pub fn new_tab_row<S: Host>(cx: &RowCx, info: &dyn NewTabInfo) -> El {
    let theme = &cx.theme;
    let tokens = &cx.tokens;
    let quiet = cx.ui.quiet();
    let cleaned = info.cleaned_count();
    let split = info.split_view_available();
    let state = row_state(cx.window_id);
    let (hovered, widths, squish_press, plus_press, lit) = {
        let s = state.borrow();
        (
            s.hovered,
            s.widths,
            s.squish.clone(),
            s.plus.clone(),
            s.lit.clone(),
        )
    };
    let quiet_ink = with_alpha(
        theme.text_tab,
        if hovered {
            tokens.quiet_text
        } else {
            tokens.quiet_faint_text
        },
    );
    let hint = cleaned_hint(cleaned);

    let measure_box = measured_texts::<S>(&state, &hint, cleaned);

    // A press squishes the row in bounce mode; else the plus dips (A-145, A-146).
    let squish_on = press_motion() == PressMotion::Bounce;
    plus_press.borrow_mut().configure(
        !squish_on && reduce_motion() == Some(false),
        button_motion::ICON_PRESS_SCALE,
    );
    let plus = plus_glyph(&plus_press, tokens, quiet, quiet_ink);
    let label = sidebar_row_label(
        "New Tab",
        if quiet {
            quiet_ink
        } else {
            tokens.new_tab_label
        },
        WeightName::Regular,
        quiet,
        false,
    );
    let chrome = radius(RadiusName::Chrome);
    let face = row()
        .h(layout::row_height())
        .radius(chrome)
        .items_center()
        .pl(tab_row::CONTENT_LEFT)
        .pr(BUTTONS_ROOM)
        .child(plus)
        .child(label);
    let face = press_face(
        face,
        quiet,
        squish_on,
        squish_press,
        plus_press,
        theme,
        tokens,
    );
    let host = cx.window_id == HOST_WINDOW;
    let press_area = face
        .grow(1.0)
        .help(format!(
            "{}{OPTION_HINT}",
            with_shortcut("New Tab", "New Tab")
        ))
        .on_secondary_press(|s: &mut S, _, _: &mut Tx| store(s).note("Sidebar menu"))
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            store(s).note_row_press_in();
            if host {
                s.tab(TabAction::NewTab);
            } else {
                press_row(store(s), tx.mods().alt, split);
            }
        });

    let chevron = open_tabs_button::<S>(theme, hovered, &lit, quiet);
    let buttons = row()
        .pin(None, Some(0.0), Some(tab_row::TRAILING), Some(0.0))
        .items_center()
        .children(cleaned_hint_slot(
            &hint,
            hovered && cleaned > 0 && hint_fits(widths),
        ))
        .children(chevron);

    let hover_state = state.clone();
    row()
        .key("new-tab-row")
        .items_center()
        .on_layout_tx(measure::<S>(&state, |w| &mut w.row))
        .on_hover_change(move |_: &mut S, inside, tx: &mut Tx| {
            hover_state.borrow_mut().hovered = inside;
            tx.instant();
        })
        .child(measure_box)
        .child(press_area)
        .child(buttons)
}

/// `onPress` (`NewTabRow.tsx:76-79`): an Option-press opens a new tab in a split when split view is
/// available. Any other press opens the New Tab bar, or a new tab when the setting of the bar is off.
pub fn press_row(rows: &mut RowsUi, alt: bool, split_view_available: bool) {
    if alt && split_view_available {
        rows.new_tab(true);
    } else if !rows.toggle_new_tab_bar() {
        rows.new_tab(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_option_press_opens_a_new_tab_in_a_split_only_when_split_view_is_available() {
        let mut rows = RowsUi::default();
        let id = format!("new-{}", rows.tabs.len());
        press_row(&mut rows, true, true);
        let added = rows.tabs.iter().find(|r| r.id == id);
        assert!(added.is_some_and(|r| r.data.pane_ids.len() == 2));

        let mut rows = RowsUi::default();
        press_row(&mut rows, true, false);
        let added = rows.tabs.iter().find(|r| r.id == id);
        assert!(added.is_some_and(|r| r.data.pane_ids.is_empty()));
    }

    #[test]
    fn a_press_opens_the_new_tab_bar_when_its_setting_is_on() {
        let mut rows = RowsUi {
            new_tab_bar_enabled: true,
            ..RowsUi::default()
        };
        let count = rows.tabs.len();
        press_row(&mut rows, false, true);
        assert!(rows.new_tab_bar);
        assert_eq!(rows.tabs.len(), count);

        let mut rows = RowsUi::default();
        press_row(&mut rows, false, true);
        assert!(!rows.new_tab_bar);
        assert_eq!(rows.tabs.len(), count + 1);
    }

    #[test]
    fn the_hint_shows_only_when_it_fits_beside_the_label() {
        assert_eq!(cleaned_hint(12), "12 cleaned");
        let w = Widths {
            row: 260.0,
            label: 52.0,
            hint: 60.0,
        };
        assert!(hint_fits(w));
        assert!(!hint_fits(Widths { row: 150.0, ..w }));
        assert!(!hint_fits(Widths { hint: 0.0, ..w }));
    }
}
