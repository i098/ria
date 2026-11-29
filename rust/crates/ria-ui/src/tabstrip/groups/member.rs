// Ported from ardia apps/browser/src/components/tabstrip/GroupMember.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `GroupMember`, `FolderFace` and `FolderChip` (`GroupMember.tsx`): one member of a strip group.
//!
//! - A member sits at its frame left in the group, clipped to the shown width that the pill edge leaves it
//!   (A-048, `:76-100`); the member that holds the shown tab slides with the toggle (A-034, `:84-89`).
//! - A member that tucks away fades over `TUCK_FADE_MS` on the enter curve (A-033, `:66-76`).
//! - A member is a tab chip, a split chip ([`super::split_chip`]) or a folder chip, at its own width (`:102-176`).
//! - A press shows the member's tab; a drag inside an expanded group moves it to the slot its drop index names
//!   (`StripGroup.tsx:106-124`); a secondary press opens the group menu. A member takes presses only while it
//!   is interactive (`:150-170`).
//!
//! Changes from Ardia:
//! - The tab chip body is the plate of the strip: the favicon, the fade title and the selected plate. The
//!   `TabChip` of `crate::tabstrip::chips` sends its press, close and drag to the chip store, not to the group
//!   store, so a member does not draw it.
//! - A press on a folder chip records "Show Folder" in the placeholder store: `openFolderMenu` reads the tab
//!   store, which has no port.
//! - The drag runs inside its group only; the drag out of a group is the strip drag engine (issue #316).

use rune::{Anim, Drag, El, Phase, Tx, el, row};

use super::group::{strip_group_icon, tuck_fade};
use super::placeholder_group::with_groups;
use super::split_chip::{pane_at, split_chip};
use super::state::{GroupStore, GroupsUi, MemberDrag, MemberKind, StripMember};
use crate::host::Host;
use crate::menus::popup::context_area;
use crate::menus::source::MenuKind;
use crate::sidebar::hover_card::card::Favicons;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::tokens::{group_tint, sidebar_tokens};
use crate::tabstrip::surface::layout::{DragGeometry, DragSlot, drag_geometry, drop_index};
use crate::tabstrip::surface::reorder::room_offset;
use crate::tabstrip::surface::tokens::{
    CHIP_HAIRLINE, CHIP_LABEL_GAP, CHIP_PAD, FOLDER_HEIGHT, FOLDER_PAD, FOLDER_TITLE_GAP,
    FOLDER_TITLE_MAX, GAP, ITEM_HEIGHT, ITEM_TOP, MID, TOP_STRIP_HEIGHT, folder_radius, slide,
    tab_radius,
};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{Theme, TypeSize, WeightName, use_theme, with_alpha};

/// The travel under which a press is a click, not a drag.
const CLICK_SLOP: f32 = 4.0;

/// Where a member draws in its group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemberPlace {
    pub index: usize,
    /// The left of the member in the group box.
    pub left: f32,
    /// The full width of the member.
    pub width: f32,
    /// The width that shows inside the pill.
    pub visible: f32,
    pub opacity: f32,
    pub interactive: bool,
    pub shown: bool,
}

/// The drag geometry of the members of a group (`StripGroup.tsx:64`).
pub fn member_geometry(members: &[StripMember], widths: &[f32]) -> DragGeometry {
    let slots = members
        .iter()
        .zip(widths)
        .map(|(m, w)| DragSlot::new(m.tab_ids.clone(), *w))
        .collect();
    drag_geometry(slots, GAP)
}

/// One member of the group `group`.
pub fn group_member<S: Host>(
    store: &impl GroupStore,
    ui: &GroupsUi,
    group: &str,
    member: &StripMember,
    widths: &[f32],
    place: &MemberPlace,
) -> El {
    let theme = use_theme();
    let members = store.members(group);
    let geometry = member_geometry(&members, widths);
    let body = match member.kind {
        MemberKind::Split => split_chip(store, &member.id, place.width),
        MemberKind::Folder => folder_chip(store, &theme, member, place.width),
        _ => member_chip(store, &theme, member, place.width),
    };
    let mut slot = el()
        .key(format!("strip-group-member|{}", member.id))
        .absolute(place.left, 0.0)
        .w(place.visible)
        .h(TOP_STRIP_HEIGHT)
        .clip_rounded(0.0)
        .opacity(place.opacity)
        .opacity_motion(tuck_fade())
        .child(el().w(place.width).h(TOP_STRIP_HEIGHT).child(body));
    if let Some(drag) = ui.drag.as_ref().filter(|d| d.group == group && d.started) {
        slot = if drag.from == place.index {
            slot.offset(drag.dx, 0.0)
                .offset_motion(Anim::INSTANT)
                .raise()
        } else {
            let to = drop_index(&geometry, drag.from, drag.dx);
            let room = room_offset(&geometry, drag.from, Some(to), place.index);
            slot.offset(room, 0.0).motion(slide())
        };
    }
    if !place.interactive {
        return slot.inert();
    }
    let slot = member_gesture::<S>(slot, group, member, place, geometry, store);
    context_area::<S>(slot, MenuKind::Group(group.to_owned()))
}

/// The press and the drag of a member: a click shows its tab (or the pane under the pointer of a split); a drag
/// in an expanded group moves the member to its drop index.
fn member_gesture<S: 'static>(
    slot: El,
    group: &str,
    member: &StripMember,
    place: &MemberPlace,
    geometry: DragGeometry,
    store: &impl GroupStore,
) -> El {
    let (group, index, width) = (group.to_owned(), place.index, place.width);
    let (kind, id, tabs) = (member.kind, member.id.clone(), member.tab_ids.clone());
    let panes = store.pane_widths(&id);
    let reorders = store.groups().iter().any(|g| g.id == group && !g.collapsed);
    slot.no_window_drag()
        .drag_threshold(0.0)
        .on_drag(move |_: &mut S, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down => with_groups(|g| {
                g.ui.drag = Some(MemberDrag {
                    group: group.clone(),
                    from: index,
                    dx: 0.0,
                    started: false,
                })
            }),
            Phase::Move => with_groups(|g| {
                if let Some(drag) = g.ui.drag.as_mut() {
                    drag.dx = d.dx;
                    drag.started |= reorders && d.dx.abs() > CLICK_SLOP;
                }
            }),
            Phase::Up => with_groups(|g| {
                let Some(drag) = g.ui.drag.take() else {
                    return;
                };
                if d.cancelled() {
                    return;
                }
                if drag.started {
                    let to = drop_index(&geometry, drag.from, drag.dx);
                    g.move_member(&group, drag.from, to);
                    return;
                }
                match kind {
                    MemberKind::Folder => g.log.push(format!("Show Folder {id}")),
                    MemberKind::Split => {
                        let pane = pane_at(d.x, width, &panes, tabs.len())
                            .or_else(|| (!tabs.contains(&g.active)).then_some(0));
                        if let Some(tab) = pane.and_then(|p| tabs.get(p)) {
                            g.select(tab);
                        }
                    }
                    _ => g.select(&tabs[0]),
                }
            }),
        })
}

/// The plate of a tab member: the favicon, the fade title and, when it is the shown tab, the selected plate.
fn member_chip(store: &impl GroupStore, theme: &Theme, member: &StripMember, width: f32) -> El {
    let id = &member.tab_ids[0];
    let tab = store.tab(id).unwrap_or_default();
    let selected = store.active_tab() == *id;
    let ink = if selected {
        theme.tab_selected_text
    } else {
        theme.text_tab
    };
    let mut plate = row()
        .absolute(0.0, ITEM_TOP)
        .w(width)
        .h(ITEM_HEIGHT)
        .items_center()
        .pl(CHIP_PAD[0])
        .pr(CHIP_PAD[1])
        .radius(tab_radius())
        .clip_rounded(tab_radius())
        .child(tab_icon(
            theme,
            &Favicons::themed(theme.dark),
            &TabIcon {
                tab_id: Some(tab.id.clone()),
                url: tab.url.clone(),
                ..TabIcon::default()
            },
        ))
        .child(
            el().grow(1.0).shrink().h(16.0).ml(CHIP_LABEL_GAP).child(
                Text::new(tab.title)
                    .size(TypeSize::Small)
                    .color(ink)
                    .lines(1)
                    .build_fading(),
            ),
        );
    plate = if selected {
        plate
            .fill(theme.tab_selected)
            .border(CHIP_HAIRLINE, theme.tab_selected_border[0])
    } else {
        plate.hover(theme.tab_hover)
    };
    el().w(width).h(TOP_STRIP_HEIGHT).child(plate)
}

/// `FolderChip` and `FolderFace` (`GroupMember.tsx:112-189`): a nested folder in the group, with its icon, its
/// name and the chevron of its menu.
fn folder_chip(store: &impl GroupStore, theme: &Theme, member: &StripMember, width: f32) -> El {
    let tokens = sidebar_tokens(theme.dark, false);
    let active = store.active_tab();
    let holding = member.tab_ids.contains(&active);
    let label = store.tab(&member.id).map(|t| t.title).unwrap_or_default();
    let color = store
        .groups()
        .into_iter()
        .find(|g| store.members(&g.id).iter().any(|m| m.id == member.id))
        .and_then(|g| g.color);
    let ink = if holding {
        theme.text_primary
    } else {
        theme.text_tab
    };
    let fill = match group_tint(color) {
        Some(tint) => with_alpha(tint, 0.22),
        None => tokens.group_fill,
    };
    let hover = match group_tint(color) {
        Some(tint) => with_alpha(tint, 0.3),
        None => tokens.group_header_hover,
    };
    let face = row()
        .absolute(0.0, MID - FOLDER_HEIGHT / 2.0)
        .h(FOLDER_HEIGHT)
        .items_center()
        .pl(FOLDER_PAD[0])
        .pr(FOLDER_PAD[1])
        .radius(folder_radius())
        .border(CHIP_HAIRLINE, theme.pinned_resting_stroke)
        .fill(fill)
        .hover(hover)
        .help(format!("{label}\nShow Folder"))
        .child(strip_group_icon(theme, None, color, false))
        .child(
            el().ml(FOLDER_TITLE_GAP).max_w(FOLDER_TITLE_MAX).child(
                Text::new(label)
                    .size(TypeSize::Small)
                    .weight(WeightName::Semibold)
                    .color(ink)
                    .lines(1)
                    .build(),
            ),
        )
        .child(el().size(9.0, 9.0).ml(space::XS).center().child(symbol(
            "chevron.down",
            8.0,
            WeightName::Semibold,
            with_alpha(ink, 0.6),
        )));
    el().w(width).h(TOP_STRIP_HEIGHT).child(face)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabstrip::groups::placeholder_group::placeholder_groups;

    #[test]
    fn a_member_dragged_past_its_neighbour_lands_in_its_slot() {
        let s = placeholder_groups(None);
        let members = s.members("trip");
        let widths: Vec<f32> = members.iter().map(|m| s.width(&m.id)).collect();
        let g = member_geometry(&members, &widths);
        assert_eq!(drop_index(&g, 0, 0.0), 0);
        assert_eq!(drop_index(&g, 0, 400.0), 2);
    }
}
