// Ported from ardia apps/browser/src/components/tabstrip/StripGroup.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! `StripGroup`, `GroupName`, `OverflowCount` and `GroupFill` (`StripGroup.tsx`): one tab group in the top strip.
//!
//! - The box is the group width, the strip height, with a 3.5 point left and a 4 point right margin (`:138`).
//! - The fill is a rounded plate at the item top with a hairline border; a coloured group takes its tint at 0.18,
//!   or 0.24 under the pointer, and a group of colour `None` draws the clear ink (`:231-251`).
//! - The header is the group icon, the name and the "+n" overflow count. A press folds or unfolds the group; the
//!   tooltip reads "Collapse Group" or "Expand Group"; a secondary press opens the group menu (`:166-199`).
//! - The name is measured once by an invisible label at full width, and draws as a fade label at its measured
//!   width, capped, with a 2 point inset on each side (`:190-220`).
//! - A 15 point divider separates the chip from the members, and the close row (divider and close button) sits
//!   at the clip edge of the pill (`:150-176`).
//! - The width, the members and the fill glide over `TOGGLE_MS` on the cubic-out ease (A-047, A-049), and take
//!   one step when motion is reduced.
//!
//! Changes from Ardia:
//! - Rune animates the layout itself: the box sets the timing spring of `TOGGLE_MS`, and its children (the fill,
//!   the members and their clips, the close row) inherit it, in place of the `open` and `size` values of the hook.
//! - A still frame of the glide is [`GroupsUi::frame`]: the group draws at progress `t` with [`toggle_frame`].
//! - The group menu is the context menu of `crate::menus` (`MenuKind::Group`); its colour choice is read back into
//!   the placeholder store by [`super::view`].
//! - The group drag across the strip is the drag engine of the strip surface (issue #316); this view drags the
//!   members inside their group ([`super::member`]).

use rune::{Anim, Cx, El, el, row};

use super::member::{MemberPlace, group_member};
use super::placeholder_group::with_groups;
use super::state::{Group, GroupStore, GroupsUi};
use super::toggle::{
    GROUP_NAME_INSET, TOGGLE_MS, group_chip_width, member_clip_edge, revealed_members, toggle_frame,
};
use crate::host::Host;
use crate::menus::popup::context_area;
use crate::menus::source::MenuKind;
use crate::sidebar::hover_card::card::Favicons;
use crate::sidebar::kit::icons::{TabIcon, animated_folder, has_own_group_icon, tab_icon};
use crate::sidebar::kit::placeholder::{FixtureFolder, FixtureLook, Mode};
use crate::sidebar::kit::tokens::{GroupColor, group_tint, sidebar_tokens};
use crate::tabstrip::surface::layout::{
    GROUP_MARGIN_LEFT, GROUP_MARGIN_RIGHT, MEMBERS_INSET, group_layout, holds, member_interactive,
    overflow_count_room,
};
use crate::tabstrip::surface::tokens::{
    CHIP_HAIRLINE, GAP, GROUP_CHIP_PAD, GROUP_DIVIDER_LENGTH, GROUP_OVERFLOW_GAP, GROUP_TITLE_GAP,
    GROUP_TRAY_ALPHA, ITEM_HEIGHT, ITEM_TOP, MID, STRIP_FOLDER_SIDE, TOP_STRIP_HEIGHT,
    strip_colors, tab_radius,
};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::floating::timing_spring;
use crate::ui::motion::reduce_motion;
use crate::ui::primitives::{Divider, Text, symbol};
use crate::ui::theme::{Theme, TypeSize, WeightName, use_theme, with_alpha};
use ria_state::shared::custom_icon::icon_symbol;

/// The layout key of the invisible label that measures the name of `group`.
pub fn name_key(group: &str) -> String {
    format!("strip-group-name|{group}")
}

/// The accessibility label of a "+n" count (`StripGroup.tsx:223`).
pub fn overflow_label(count: usize) -> String {
    let unit = if count == 1 { "tab" } else { "tabs" };
    format!("{count} more {unit} in the open tabs menu")
}

/// The width of the icon frame of the header chip: the icon and the chip padding, to the half point
/// (`StripGroup.tsx:186`).
fn chip_frame() -> f32 {
    ((STRIP_FOLDER_SIDE + GROUP_CHIP_PAD[0] + GROUP_CHIP_PAD[1]) * 2.0).ceil() / 2.0
}

/// `StripGroupIcon` (`GroupMember.tsx:191-197`): the folder, open or closed, or the group's own icon.
pub fn strip_group_icon(
    theme: &Theme,
    icon: Option<&str>,
    color: Option<GroupColor>,
    open: bool,
) -> El {
    if !has_own_group_icon(icon) {
        let look = FixtureLook {
            mode: if theme.dark { Mode::Dark } else { Mode::Light },
            ..FixtureLook::default()
        };
        return animated_folder(
            &FixtureFolder,
            theme,
            &look,
            open,
            color,
            Some(STRIP_FOLDER_SIDE),
            false,
        );
    }
    if let Some(name) = icon_symbol(icon) {
        let ink = group_tint(color).unwrap_or(theme.icon);
        return el()
            .size(13.0, 13.0)
            .center()
            .child(symbol(name, 11.0, WeightName::Medium, ink));
    }
    tab_icon(
        theme,
        &Favicons::themed(theme.dark),
        &TabIcon {
            icon: icon.map(str::to_owned),
            ..TabIcon::default()
        },
    )
}

/// The glide of a group: its width and how open it is, 1 expanded and 0 collapsed. A frozen frame `t` draws
/// the glide from the other state at progress `t`.
fn glide(
    chip: f32,
    widths: &[f32],
    expanded: bool,
    shown: Option<usize>,
    frozen: Option<f32>,
) -> (f32, f32) {
    let target = group_layout(chip, widths, GAP, expanded, shown).width;
    let open = if expanded { 1.0 } else { 0.0 };
    match frozen {
        Some(t) => {
            let from = group_layout(chip, widths, GAP, !expanded, shown).width;
            (
                toggle_frame(from, target, t),
                toggle_frame(1.0 - open, open, t),
            )
        }
        None => (target, open),
    }
}

/// Where each member draws in a group `width` points wide and `open` open (`StripGroup.tsx:140-165`).
fn member_places(
    chip: f32,
    widths: &[f32],
    shown: Option<usize>,
    expanded: bool,
    (width, open): (f32, f32),
    moving: bool,
) -> Vec<MemberPlace> {
    let start = chip + MEMBERS_INSET;
    let offsets = group_layout(chip, widths, GAP, expanded, shown).offsets;
    let frames = revealed_members(start, &offsets, widths, width);
    let stays = expanded && !moving;
    frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            let is_shown = Some(i) == shown;
            let full = is_shown && !moving;
            MemberPlace {
                index: i,
                left: if is_shown {
                    start + offsets[i] * open
                } else {
                    frame.left
                },
                width: frame.content,
                visible: if full { frame.content } else { frame.shown },
                opacity: if is_shown || stays { 1.0 } else { open },
                interactive: member_interactive(is_shown, expanded, moving),
                shown: is_shown,
            }
        })
        .collect()
}

/// One group of the strip.
pub fn strip_group<S: Host>(
    store: &impl GroupStore,
    ui: &GroupsUi,
    group: &Group,
    cx: &Cx<S>,
) -> El {
    let theme = use_theme();
    let id = group.id.clone();
    let members = store.members(&id);
    let widths: Vec<f32> = members.iter().map(|m| store.width(&m.id)).collect();
    let active = store.active_tab();
    let shown = members.iter().position(|m| holds(m, &active));
    let expanded = !group.collapsed;
    let overflow = store.overflow(&id);
    let natural = cx
        .layout_size(&name_key(&id))
        .map(|[w, _]| (w * 2.0).ceil() / 2.0);
    let chip_width = group_chip_width(Some(chip_frame()), natural, store.cap(&id));
    let chip = chip_width.unwrap_or(0.0) + overflow_count_room(overflow);
    let frozen = ui.frame.as_ref().filter(|(g, _)| *g == id).map(|(_, t)| *t);
    let (width, open) = glide(chip, &widths, expanded, shown, frozen);
    let moving = frozen.is_some();
    let places = member_places(chip, &widths, shown, expanded, (width, open), moving);
    let hovered = ui.hover.as_deref() == Some(id.as_str());
    let divider = strip_colors(theme.dark).group_divider;

    let mut body = el()
        .key(format!("strip-group|{id}"))
        .w(width)
        .h(TOP_STRIP_HEIGHT)
        .ml(GROUP_MARGIN_LEFT)
        .mr(GROUP_MARGIN_RIGHT)
        .opacity(if chip_width.is_some() { 1.0 } else { 0.0 })
        .child(group_fill(&theme, group.color, width, hovered));
    if !members.is_empty() {
        body = body.child(
            el().absolute(chip + 0.75, MID - 7.5)
                .size(0.5, 15.0)
                .fill(divider)
                .opacity(open)
                .inert(),
        );
    }
    for (member, place) in members.iter().zip(&places) {
        body = body.child(group_member::<S>(store, ui, &id, member, &widths, place));
    }
    if !members.is_empty() {
        body = body.child(close_row::<S>(
            group,
            member_clip_edge(width),
            open,
            divider,
        ));
    }
    body = body.child(header::<S>(
        &theme,
        group,
        shown.is_some(),
        overflow,
        natural,
        store.cap(&id),
    ));
    glide_motion(body, moving)
}

/// The glide of the box over `TOGGLE_MS`, which its children inherit; one step under Reduce Motion or for a
/// frozen frame.
fn glide_motion(body: El, frozen: bool) -> El {
    if frozen || reduce_motion() != Some(false) {
        body.instant_changes()
    } else {
        body.motion(timing_spring(TOGGLE_MS))
    }
}

/// `GroupFill` (`StripGroup.tsx:231-251`).
fn group_fill(theme: &Theme, color: Option<GroupColor>, width: f32, hovered: bool) -> El {
    let tokens = sidebar_tokens(theme.dark, false);
    let bare = color == Some(GroupColor::None);
    let fill = match group_tint(color) {
        Some(tint) => with_alpha(tint, if hovered { 0.24 } else { GROUP_TRAY_ALPHA }),
        None if hovered => tokens.group_header_hover,
        None if bare => rune::Color::TRANSPARENT,
        None => tokens.group_fill,
    };
    let stroke = if bare {
        rune::Color::TRANSPARENT
    } else {
        theme.pinned_resting_stroke
    };
    el().absolute(0.0, ITEM_TOP)
        .w(width)
        .h(ITEM_HEIGHT)
        .radius(tab_radius())
        .border(CHIP_HAIRLINE, stroke)
        .fill(fill)
        .inert()
}

/// The divider and the close button at the clip edge of the pill (`StripGroup.tsx:166-176`).
fn close_row<S: Host>(group: &Group, edge: f32, open: f32, divider: rune::Color) -> El {
    let theme = use_theme();
    let mut close = row()
        .absolute(edge, ITEM_TOP)
        .h(ITEM_HEIGHT)
        .items_center()
        .no_window_drag()
        .opacity(open)
        .child(
            Divider::new()
                .vertical()
                .length(GROUP_DIVIDER_LENGTH)
                .color(divider)
                .build(),
        );
    if let Some(mode) = group.close {
        let id = group.id.clone();
        close = close.child(
            IconButton::new(mode.icon())
                .size(IconSize::M)
                .tooltip(mode.tooltip())
                .build(
                    &theme,
                    &Lit::new(false),
                    move |_: &mut S, _| with_groups(|g| g.close_group(&id)),
                    None,
                ),
        );
    }
    if open > 0.0 { close } else { close.inert() }
}

/// The header chip: the icon, the name and the overflow count (`StripGroup.tsx:177-199`).
fn header<S: Host>(
    theme: &Theme,
    group: &Group,
    holding: bool,
    overflow: usize,
    natural: Option<f32>,
    cap: f32,
) -> El {
    let id = group.id.clone();
    let label = group.label();
    let ink = if holding {
        theme.text_primary
    } else {
        theme.text_tab
    };
    let name_width = natural.map_or(0.0, |n| n.min(cap) + GROUP_NAME_INSET * 2.0);
    let measure = row()
        .absolute(0.0, 0.0)
        .w(10_000.0)
        .opacity(0.0)
        .inert()
        .child(
            Text::new(label.clone())
                .size(TypeSize::Small)
                .weight(WeightName::Semibold)
                .lines(1)
                .build()
                .key(name_key(&id)),
        );
    let name = el()
        .ml(GROUP_TITLE_GAP - GROUP_NAME_INSET)
        .w(name_width)
        .h(ITEM_HEIGHT)
        .justify_center()
        .child(measure)
        .child(
            el().w(name_width).h(16.0).pl(GROUP_NAME_INSET).child(
                Text::new(label)
                    .size(TypeSize::Small)
                    .weight(WeightName::Semibold)
                    .color(ink)
                    .lines(1)
                    .build_fading(),
            ),
        );
    let mut chip = row()
        .h(ITEM_HEIGHT)
        .items_center()
        .pl(GROUP_CHIP_PAD[0])
        .pr(GROUP_CHIP_PAD[1])
        .child(strip_group_icon(
            theme,
            group.icon.as_deref(),
            group.color,
            !group.collapsed,
        ))
        .child(name);
    if overflow > 0 {
        chip = chip.child(
            el().w(overflow_count_room(overflow))
                .pl(GROUP_OVERFLOW_GAP)
                .label(overflow_label(overflow))
                .child(
                    Text::new(format!("+{overflow}"))
                        .size(TypeSize::Small)
                        .weight(WeightName::Medium)
                        .color(theme.text_tab)
                        .lines(1)
                        .build(),
                ),
        );
    }
    let tip = if group.collapsed {
        "Expand Group"
    } else {
        "Collapse Group"
    };
    let (toggle, hover) = (id.clone(), id.clone());
    let chip = chip
        .absolute(0.0, ITEM_TOP)
        .no_window_drag()
        .help(tip)
        .on_press(move |_: &mut S| with_groups(|g| g.toggle(&toggle)))
        .on_hover_change(move |_: &mut S, inside: bool, _| {
            with_groups(|g| {
                if inside {
                    g.ui.hover = Some(hover.clone());
                } else if g.ui.hover.as_deref() == Some(hover.as_str()) {
                    g.ui.hover = None;
                }
            })
        });
    context_area::<S>(chip, MenuKind::Group(id))
}

/// The animation of a member's fade: `TUCK_FADE_MS` on the enter curve, or a step under Reduce Motion.
pub fn tuck_fade() -> Anim {
    if reduce_motion() != Some(false) {
        Anim::INSTANT
    } else {
        Anim::new(
            crate::ui::motion::curve::ENTER.tween(crate::tabstrip::surface::tokens::TUCK_FADE_MS),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overflow_label_counts_its_tabs() {
        assert_eq!(overflow_label(1), "1 more tab in the open tabs menu");
        assert_eq!(overflow_label(3), "3 more tabs in the open tabs menu");
    }

    #[test]
    fn the_chip_frame_is_the_icon_and_its_padding_to_the_half_point() {
        assert_eq!(chip_frame(), 28.5);
    }

    #[test]
    fn a_group_frozen_in_its_collapse_cuts_and_fades_its_members() {
        let widths = [100.0, 100.0];
        let (width, open) = glide(60.0, &widths, false, None, Some(0.2));
        assert!(width > 60.0 && width < 300.75);
        assert!(open > 0.0 && open < 1.0);
        let places = member_places(60.0, &widths, None, false, (width, open), true);
        assert!(places[0].visible > 0.0 && places[0].visible < 100.0);
        assert_eq!(places[1].visible, 0.0);
        assert!(places.iter().all(|p| p.opacity == open && !p.interactive));
        let (width, open) = glide(60.0, &widths, false, None, None);
        assert_eq!((width, open), (60.0, 0.0));
    }
}
