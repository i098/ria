// Ported from ardia apps/browser/src/components/settings/panes/ProfileSwitcher.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profile bar of the Profiles pane: a tray of profile pills over a sliding thumb, and a "+" button.
//!
//! Changes from Ardia:
//! - The drag is the switcher's [`ReorderGesture`] (profiles/switcher), driven by one Rune `on_drag` per pill. It
//!   lifts a pill after 4 points of travel, where `ProfilePill`'s pan responder takes 3, and it puts the slot change
//!   where the dragged pill's centre passes a neighbour's, as `move` does.
//! - The thumb is drawn inside the selected pill and flies to the next one as a matched element, so it springs on a
//!   change and lands at once on the first frame. It follows the selected pill's drag shift as its child.
//! - `hapticTick` counts in [`BarState::haptic_ticks`]; Ria has no host haptic call yet.
//! - The tray scrolls the selected pill into view from the press that selects it (Rune `Tx::scroll_into_view`),
//!   where Ardia's effect runs on each change of the selected id.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{El, Phase, Spring, Tx, el, row};

use super::placeholder::{Profile, ProfilesSource, placeholder};
use super::{commit_name, place_profile};
use crate::host::Host;
use crate::profiles::switcher::icons::{BadgeProfile, profile_badge};
use crate::profiles::switcher::reorder_gesture::{Moved, ReorderGesture};
use crate::profiles::switcher::{Window, open_profile_item_menu};
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::motion::source::reduce_motion;
use crate::ui::motion::springs;
use crate::ui::primitives::Text;
use crate::ui::theme::{ColorRoles, ProfileLook, capsule, space, use_theme};

const PILL_HEIGHT: f32 = 28.0;
const PILL_BADGE: f32 = 18.0;
const PILL_PLUS_GLYPH: f32 = 13.0;
const PILL_GAP: f32 = space::XXS;
const PILL_NAME_MAX: f32 = 160.0;
const TRAY_PAD: f32 = space::XXS;
/// The width a pill counts before its first layout.
const PILL_GUESS: f32 = 110.0;

/// The bar's gesture state, kept across frames as Ardia's refs are.
#[derive(Default)]
pub struct BarState {
    pub reorder: ReorderGesture,
    /// The laid-out width of each pill, by profile id (`thumb.measure`).
    widths: HashMap<String, f32>,
    hovered: Option<String>,
    pub haptic_ticks: u32,
}

thread_local! {
    static BAR: RefCell<BarState> = RefCell::new(BarState::default());
    static PLUS_LIT: Lit = Lit::new(false);
}

pub fn with_bar<R>(f: impl FnOnce(&mut BarState) -> R) -> R {
    BAR.with(|b| f(&mut b.borrow_mut()))
}

/// Each pill's slot width (its width and the gap after it), in `order`.
fn slot_widths(bar: &BarState, order: &[String]) -> Vec<f32> {
    order
        .iter()
        .map(|id| bar.widths.get(id).copied().unwrap_or(PILL_GUESS) + PILL_GAP)
        .collect()
}

fn pill_key(id: &str) -> String {
    format!("profile-pill-{id}")
}

/// Lift `id` and move it `dx` points, as a mid-drag proof scene shows it.
pub fn drag_scene(id: &str, dx: f32) {
    let order = placeholder().order();
    with_bar(|bar| {
        let widths = slot_widths(bar, &order);
        bar.reorder.down();
        bar.reorder.moved(&order, &widths, id, dx, 0.0);
    });
}

/// `ProfileBar` (ProfileSwitcher.tsx:32-138).
pub fn profile_bar<S: Host>(selected_id: &str) -> El {
    let theme = use_theme();
    let src = placeholder();
    let profiles = src.profiles();
    let pills: Vec<El> = with_bar(|bar| {
        profiles
            .iter()
            .map(|p| {
                let lifted = bar.reorder.dragging.as_deref() == Some(&p.id);
                let hovered = bar.hovered.as_deref() == Some(&p.id);
                pill::<S>(p, p.id == selected_id, lifted, hovered, bar)
            })
            .collect()
    });
    let tray = el()
        .grow(1.0)
        .min_w(0.0)
        .radius(capsule(PILL_HEIGHT + TRAY_PAD * 2.0))
        .fill(theme.roles.group_fill)
        .border(HAIRLINE_X2, theme.roles.group_border)
        .clip_rounded(capsule(PILL_HEIGHT + TRAY_PAD * 2.0))
        .child(
            row()
                .key("profile-bar-tray")
                .w_full()
                .scroll_x()
                .child(row().padding(TRAY_PAD).gap(PILL_GAP).children(pills)),
        );
    let plus = PLUS_LIT.with(Lit::clone);
    let mut add = IconButton::new("plus").capsule().tooltip("Create Profile");
    add.box_ = Some(PILL_HEIGHT);
    add.glyph = Some(PILL_PLUS_GLYPH);
    let add = add.build(
        &theme,
        &plus,
        |s: &mut S, _| {
            commit_name(s);
            let id = placeholder().create();
            place_profile(s, &id);
        },
        None,
    );
    row()
        .items_center()
        .gap(space::S)
        .mt(space::XXL)
        .child(tray)
        .child(add)
}

/// The fill of a pill (ProfileSwitcher.tsx:172-176): the thumb paints the selected one, a lifted one takes the panel
/// colour, a hovered one the row hover.
fn pill_fill(
    roles: &ColorRoles,
    selected: bool,
    lifted: bool,
    hovered: bool,
) -> Option<rune::Color> {
    match (selected, lifted, hovered) {
        (true, _, _) => None,
        (_, true, _) => Some(roles.panel),
        (_, _, true) => Some(roles.row_hover),
        _ => None,
    }
}

/// A-201: the sliding thumb under the selected pill; Reduce Motion lands it at once.
fn thumb(color: rune::Color) -> El {
    let spring = if reduce_motion() == Some(true) {
        Spring::NONE
    } else {
        springs::SNAPPY.rune()
    };
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(capsule(PILL_HEIGHT))
        .fill(color)
        .a11y_hidden()
        .inert()
        .matched("profile-bar-thumb")
        .motion(spring)
}

/// The face of a pill: the fill or thumb, the badge and the name.
fn pill_face(profile: &Profile, selected: bool, lifted: bool, hovered: bool) -> El {
    let theme = use_theme();
    let roles = &theme.roles;
    let badge = BadgeProfile {
        name: profile.name.clone(),
        look: ProfileLook {
            color: profile.color,
            custom: None,
        },
        icon: profile.icon.clone(),
    };
    let mut face = row()
        .h(PILL_HEIGHT)
        .radius(capsule(PILL_HEIGHT))
        .items_center()
        .gap(space::S)
        .pl(space::XS)
        .pr(space::M);
    if let Some(fill) = pill_fill(roles, selected, lifted, hovered) {
        face = face.fill(fill);
    }
    if selected {
        face = face.child(thumb(roles.form_accent));
    }
    let ink = if selected {
        roles.on_accent
    } else {
        roles.text_primary
    };
    face.child(profile_badge(&badge, PILL_BADGE))
        .child(
            el().max_w(PILL_NAME_MAX)
                .child(Text::new(profile.name.clone()).lines(1).color(ink).build()),
        )
        .role("tab")
        .focus_selected(selected)
        .label(profile.name.clone())
}

/// The hover of the pill `id` enters or leaves.
fn hover_pill(id: &str, on: bool) {
    with_bar(|bar| {
        if on {
            bar.hovered = Some(id.to_owned());
        } else if bar.hovered.as_deref() == Some(id) {
            bar.hovered = None;
        }
    })
}

/// `ProfilePill` (ProfileSwitcher.tsx:142-198).
fn pill<S: Host>(
    profile: &Profile,
    selected: bool,
    lifted: bool,
    hovered: bool,
    bar: &BarState,
) -> El {
    let id = profile.id.clone();
    let (press_id, menu_id, hover_id, drag_id, layout_id) =
        (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let face = pill_face(profile, selected, lifted, hovered)
        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
            // A press that ends a drag does not select (the pan responder took that touch in Ardia).
            if with_bar(|bar| bar.reorder.take_press()) && !selected {
                commit_name(s);
                place_profile(s, &press_id);
                tx.scroll_into_view(pill_key(&press_id));
            }
        })
        .on_secondary_press(move |_: &mut S, at, tx| {
            open_profile_item_menu::<S>(Window::Main, &menu_id, at, tx)
        })
        .on_hover_change(move |_: &mut S, on, _| hover_pill(&hover_id, on));
    el().key(pill_key(&id))
        .paint_order(if lifted { 1 } else { 0 })
        .offset(bar.reorder.offset_of(&id), 0.0)
        .offset_motion(bar.reorder.offset_anim(&id))
        .child(face)
        .on_layout(move |_: &mut S, rect: [f32; 4]| {
            with_bar(|bar| bar.widths.insert(layout_id.clone(), rect[2]));
        })
        .on_drag(move |_: &mut S, drag: &mut rune::Drag, _: &mut Tx| drag_pill(&drag_id, drag))
}

/// The pan handlers of one pill (ProfileSwitcher.tsx:63-105, :161-170): lift, move, and commit or cancel.
fn drag_pill(id: &str, drag: &rune::Drag) {
    let src = placeholder();
    let order = src.order();
    let committed = with_bar(|bar| {
        let widths = slot_widths(bar, &order);
        match drag.phase {
            Phase::Down => {
                bar.reorder.down();
                None
            }
            Phase::Move => {
                if bar.reorder.moved(&order, &widths, id, drag.dx, drag.dy) == Moved::SlotChanged {
                    bar.haptic_ticks += 1;
                }
                None
            }
            Phase::Up => {
                let commit = !drag.cancelled();
                if commit {
                    bar.reorder.moved(&order, &widths, id, drag.dx, drag.dy);
                }
                bar.reorder.end(&order, id, commit)
            }
        }
    });
    if let Some(order) = committed {
        src.reorder(&order);
    }
}

/// `listOf` (ProfileSwitcher.tsx:18): "a", "a and b", "a, b, and c".
pub fn list_of(names: &[String], joiner: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} {joiner} {b}"),
        [rest @ .., last] => format!("{}, {joiner} {last}", rest.join(", ")),
    }
}

/// `useSharedWith` (ProfileSwitcher.tsx:20-27): `profile_id` and the profiles that share its data, in order; just
/// `profile_id` when none do.
pub fn shared_with(src: &impl ProfilesSource, profile_id: &str) -> Vec<String> {
    let others = src.sharing_with(profile_id);
    if others.is_empty() {
        return vec![profile_id.to_owned()];
    }
    src.order()
        .into_iter()
        .filter(|id| id == profile_id || others.contains(id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_of_joins_like_english() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(list_of(&names(&["A"]), "and"), "A");
        assert_eq!(list_of(&names(&["A", "B"]), "or"), "A or B");
        assert_eq!(list_of(&names(&["A", "B", "C"]), "and"), "A, B, and C");
    }

    #[test]
    fn shared_with_keeps_the_order_and_the_profile() {
        let src = placeholder();
        assert_eq!(shared_with(&src, "p-3"), ["p-1", "p-3"]);
        assert_eq!(shared_with(&src, "p-2"), ["p-2"]);
    }
}
