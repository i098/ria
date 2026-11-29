// Ported from ardia apps/browser/src/components/profiles/ProfileDots.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile switcher of the sidebar footer (`ProfileDots.tsx:24-126`): one mark per profile, centred, that
//! switches the window's profile on a press and reorders the profiles on a horizontal drag.
//!
//! Changes from Ardia:
//! - Rune's `press_scale` scales the whole cell, hold plate included; Ardia scales only the mark.
//! - The hold plate shows under the lifted mark only; a sidebar tab held over a mark (`useProfileHold`) belongs to
//!   the sidebar drag, which is not built.

use rune::{El, Phase, el, row};

use super::dots_row::dots_row_left_inset;
use super::icons::{switcher_cell_width, switcher_icons, switcher_mark};
use super::reorder_gesture::Moved;
use super::tokens::{DOTS, ICONS, profile_switcher};
use super::{Window, open_profile_item_menu, switch_profile, with_switcher};
use crate::host::Host;
use crate::sidebar::kit::geometry::SIDEBAR_FOOTER_DOWNLOADS;
use crate::sidebar::kit::tokens::sidebar_tokens;
use crate::ui::controls::button::press_scale;
use crate::ui::floating::tooltip_above;
use crate::ui::motion::press::button_motion;
use crate::ui::theme::{layout, use_theme};

/// `PROFILE_DOTS_HEIGHT` (`ProfileDots.tsx:24`).
pub const PROFILE_DOTS_HEIGHT: f32 = profile_switcher::HEIGHT;
const BAND: f32 = profile_switcher::BAND;
const SIDE_ROOM: f32 = layout::SIDEBAR_INSET;
const SIDE_ROOM_BESIDE_DOWNLOADS: f32 =
    SIDEBAR_FOOTER_DOWNLOADS.left + SIDEBAR_FOOTER_DOWNLOADS.size + 4.0;

/// `profileSwitcherShown` (`state/profiles/switcherShown.ts:3-4`): on in settings, not private, two profiles or more.
pub fn profile_switcher_shown(
    show_profile_dots: bool,
    profile_count: usize,
    incognito: bool,
) -> bool {
    show_profile_dots && !incognito && profile_count > 1
}

/// The opacity of a mark (`ProfileDots.tsx:89-93`): `rest` away from its page, `selected` on it, and in between
/// while the pager moves.
pub fn mark_opacity(pager: Option<(f32, f32)>, rest: f32, selected: f32) -> f32 {
    match pager {
        Some((pos, slot)) => {
            let near = 1.0 - (pos - slot).abs().min(1.0);
            rest + (selected - rest) * near
        }
        None => rest,
    }
}

/// `ProfileDots` (`ProfileDots.tsx:36-64`) for the footer of a sidebar `width` points wide. Draws nothing when the
/// switcher is hidden (`useProfileDotsShown`, `ProfileDots.tsx:29-34`).
pub fn profile_dots<S: Host>(window: Window, width: f32, beside_downloads: bool) -> El {
    let switcher = with_switcher(window, |s| s.clone());
    if !profile_switcher_shown(
        switcher.show_dots,
        switcher.profiles.len(),
        switcher.incognito,
    ) {
        return el();
    }
    let side_room = if beside_downloads {
        SIDE_ROOM_BESIDE_DOWNLOADS
    } else {
        SIDE_ROOM
    };
    let saved: Vec<Option<String>> = switcher
        .profiles
        .iter()
        .map(|p| p.switcher_icon())
        .collect();
    let icons = switcher_icons(&saved, width - 2.0 * side_room);
    let cells: Vec<f32> = icons
        .iter()
        .map(|i| switcher_cell_width(i.as_deref()))
        .collect();
    let row_width: f32 = cells.iter().sum();
    let inset = if beside_downloads {
        dots_row_left_inset(width, row_width, SIDE_ROOM_BESIDE_DOWNLOADS)
    } else {
        0.0
    };
    let marks = switcher
        .profiles
        .iter()
        .zip(&icons)
        .enumerate()
        .map(|(slot, (profile, icon))| {
            mark::<S>(
                window,
                &switcher,
                &profile.id,
                &profile.name,
                icon.as_deref(),
                slot,
                &cells,
            )
        });
    rune::col()
        .w(width)
        .h(PROFILE_DOTS_HEIGHT)
        .items_center()
        .pl(inset)
        .child(
            row()
                .mt((PROFILE_DOTS_HEIGHT - 3.0 - BAND) / 2.0)
                .h(BAND)
                .children(marks),
        )
}

/// `Dot` (`ProfileDots.tsx:78-126`).
fn mark<S: Host>(
    window: Window,
    switcher: &super::Switcher,
    id: &str,
    name: &str,
    icon: Option<&str>,
    slot: usize,
    widths: &[f32],
) -> El {
    let theme = use_theme();
    let hovered = switcher.hovered.as_deref() == Some(id);
    let pressed = switcher.pressed.as_deref() == Some(id);
    let lifted = switcher.reorder.dragging.as_deref() == Some(id);
    let reordering = switcher.reorder.dragging.is_some();
    let levels = if icon.is_some() { ICONS } else { DOTS };
    let rest = if hovered || lifted {
        levels.hovered
    } else {
        levels.idle
    };
    let opacity = mark_opacity(Some((switcher.pager, slot as f32)), rest, levels.selected);
    let cell = switcher_cell_width(icon);
    let plate = lifted.then(|| {
        let tokens = sidebar_tokens(theme.dark, false);
        let (w, h, r) = match icon {
            Some(_) => (
                cell,
                profile_switcher::HOLD_PLATE_ICON,
                profile_switcher::HOLD_PLATE_RADIUS,
            ),
            None => (
                profile_switcher::HOLD_PLATE_DOT,
                profile_switcher::HOLD_PLATE_DOT,
                profile_switcher::HOLD_PLATE_DOT / 2.0,
            ),
        };
        el().size(w, h)
            .radius(r)
            .fill(tokens.multi_selected)
            .pin(Some((cell - w) / 2.0), Some((BAND - h) / 2.0), None, None)
            .inert()
    });
    let tooltip = tooltip_above(
        &format!("profile-tip-{id}"),
        name,
        hovered && !pressed && !reordering,
        cell / 2.0,
        BAND / 2.0 + profile_switcher::DOT_TOOLTIP_LIFT,
    );
    let (hover_id, drag_id, press_id, menu_id) =
        (id.to_owned(), id.to_owned(), id.to_owned(), id.to_owned());
    let widths = widths.to_vec();
    let target = el()
        .w(cell)
        .h(BAND)
        .center()
        .children(plate)
        .child(switcher_mark(icon, theme.mark, 1.0).opacity(opacity))
        .role("button")
        .label(name)
        .on_press(move |_: &mut S| press_mark(window, &press_id))
        .on_secondary_press(move |_: &mut S, at, tx| {
            open_profile_item_menu::<S>(window, &menu_id, at, tx)
        });
    let offset = switcher.reorder.offset_of(id);
    let anim = switcher.reorder.offset_anim(id);
    let dot = el()
        .key(format!("profile-dot-{id}"))
        .paint_order(if lifted { 1 } else { 0 })
        .offset(offset, 0.0)
        .offset_motion(anim)
        .children(tooltip)
        .child(press_scale(target, true, button_motion::ICON_PRESS_SCALE));
    dot.on_hover_change(move |_: &mut S, on, _| hover_mark(window, &hover_id, on))
        .on_drag(move |_: &mut S, drag, _| drag_mark(window, &drag_id, &widths, drag))
}

/// `onPress` (`ProfileDots.tsx:105-109`): a press switches the window's profile, unless it ended a reorder.
fn press_mark(window: Window, id: &str) {
    let switches = with_switcher(window, |sw| {
        let switches = sw.reorder.take_press();
        if switches {
            sw.pressed = Some(id.to_owned());
        }
        switches
    });
    if switches {
        switch_profile(window, id);
    }
}

/// `hoverProps` with the tooltip rule (`ProfileDots.tsx:88`, `:98`): the mark under the pointer, and a mark that
/// leaves the pointer drops its press.
fn hover_mark(window: Window, id: &str, on: bool) {
    with_switcher(window, |sw| {
        if on {
            sw.hovered = Some(id.to_owned());
        } else if sw.hovered.as_deref() == Some(id) {
            sw.hovered = None;
            sw.pressed = None;
        }
    });
}

/// `pan.panHandlers` (`useDotReorder.ts:72-93`) of one mark: down, move and release.
fn drag_mark(window: Window, id: &str, widths: &[f32], drag: &rune::Drag) {
    with_switcher(window, |sw| {
        let ids: Vec<String> = sw.profiles.iter().map(|p| p.id.clone()).collect();
        match drag.phase {
            Phase::Down => sw.reorder.down(),
            Phase::Move => {
                if sw.reorder.moved(&ids, widths, id, drag.dx, drag.dy) == Moved::SlotChanged {
                    sw.haptic_ticks += 1;
                }
            }
            Phase::Up => {
                let commit = !drag.cancelled();
                if commit {
                    sw.reorder.moved(&ids, widths, id, drag.dx, drag.dy);
                }
                if let Some(order) = sw.reorder.end(&ids, id, commit) {
                    sw.reorder_profiles(&order);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switcher_hides_when_private_disabled_or_alone() {
        assert!(profile_switcher_shown(true, 2, false));
        assert!(!profile_switcher_shown(true, 2, true));
        assert!(!profile_switcher_shown(false, 3, false));
        assert!(!profile_switcher_shown(true, 1, false));
    }

    #[test]
    fn opacity_follows_the_pager_between_slots() {
        assert_eq!(mark_opacity(Some((1.0, 1.0)), 0.2, 0.85), 0.85);
        assert_eq!(mark_opacity(Some((3.0, 1.0)), 0.2, 0.85), 0.2);
        assert!((mark_opacity(Some((0.5, 1.0)), 0.2, 0.8) - 0.5).abs() < 1e-6);
        assert_eq!(mark_opacity(None, 0.4, 0.85), 0.4);
    }
}
