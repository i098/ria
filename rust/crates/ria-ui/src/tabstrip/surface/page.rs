// Ported from ardia apps/browser/src/components/tabstrip/StripPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The strip of one profile page (`StripPage.tsx`): the fit of its tabs to the page, the overflow, the layout of the
//! dock, the groups and the tabs, the scroll view with its edge fade, the drag of each slot and the new tab button.
//!
//! Changes from Ardia:
//! - The chips are the plates of this surface: a pin cell, a group chip with its "+n" count, and a tab chip with its
//!   title. The chips of issues #318, #320 and #321 take their place in these slots when they land.
//! - The fit runs once per view from the placeholder store; there are no measure callbacks, and the hold of a close
//!   is the store's `held` fit, which a leave of the pointer releases.
//! - The scroll offset comes from `El::on_scroll_offset` into the store; the reveal of the active tab is a
//!   `Tx::scroll_into_view` on a press, and the scroll clip of the flare reads the last offset.

use rune::{El, ScrollPos, Tx, el, row};

use super::context::{floating, with_strip};
use super::drag::{StripFrame, on_drag, slot_look};
use super::edge_fade::strip_fade;
use super::layout::{
    DragGeometry, LayoutOpts, StripLayout, layout_dock, layout_strip, new_tab_pinned, overflow_in,
    strip_overflow, with_active_shown, with_overflow_counts, without_tabs,
};
use super::model::{Strip, chip_key};
use super::state::{StripEntry, StripFixture, StripGroupEntry, StripMember, StripStore, update};
use super::tokens::{
    CHIP_LABEL_GAP, CHIP_PAD, FAVICON, FLARE, GAP, GROUP_CHIP_PAD, ITEM_HEIGHT, ITEM_TOP,
    NEW_TAB_ICON, OVERFLOW_BUTTON_BOX, PINNED_CELL, PINNED_SPACING, STRIP_SCROLL_ID,
    TOP_STRIP_HEIGHT, pinned_face_radius, tab_radius,
};
use crate::host::{Host, TabAction};
use crate::menus::popup::context_area;
use crate::menus::source::MenuKind;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::{Theme, WeightName};

/// The key of the slot that holds `tab_id`, which the reveal scrolls to.
pub fn slot_key(tab_id: &str) -> String {
    format!("strip-slot|{tab_id}")
}

/// The fit and the layout of one page.
pub struct PageFit {
    pub layout: StripLayout,
    pub hidden: usize,
    pub dock: Option<super::layout::Dock>,
    pub entries: Vec<StripEntry>,
    pub active: String,
    pub pinned_new_tab: bool,
}

/// `StripPage.tsx:59-109`: the overflow of the page, the counts of the groups and the layout of what shows.
pub fn page_fit(store: &StripFixture, profile: &str, page_width: f32) -> PageFit {
    let entries = store.entries(profile);
    let active = store.active_tab(profile);
    let measured = store.tab_widths(profile, store.tight_names);
    let dock = entries.iter().find_map(|e| match e {
        StripEntry::Dock(d) => Some(d),
        _ => None,
    });
    let dock = layout_dock(dock);
    let fit = strip_overflow(
        &entries,
        &active,
        page_width,
        &measured,
        dock.as_ref(),
        &active,
    );
    let fit = with_active_shown(&fit, &active);
    let counted = with_overflow_counts(&measured, &entries, &fit.hidden);
    let kept = without_tabs(&entries, &fit.hidden);
    let opts = LayoutOpts {
        held: store.held.as_ref().map(|h| h.widths),
        selected_min: fit.selected_min,
        titled_min: fit.titled_min,
        compact_min: fit.compact_min,
        ..LayoutOpts::new(&active)
    };
    let layout = layout_strip(&kept, &active, page_width, &counted, dock.as_ref(), &opts);
    let pinned_new_tab =
        new_tab_pinned(layout.chip, layout.tabs_end, page_width, layout.tabs_shrink);
    let entries = kept
        .into_iter()
        .map(|e| match e {
            StripEntry::Group(g) => {
                let hidden = overflow_in(
                    &StripGroupEntry {
                        members: entries_group(&entries, &g.id),
                        ..g.clone()
                    },
                    &fit.hidden,
                );
                StripEntry::Group(StripGroupEntry {
                    title: if hidden > 0 {
                        format!("{} +{hidden}", g.title)
                    } else {
                        g.title.clone()
                    },
                    ..g
                })
            }
            e => e,
        })
        .collect();
    PageFit {
        layout,
        hidden: fit.hidden.len(),
        dock,
        entries,
        active,
        pinned_new_tab,
    }
}

/// The members of the group `id` before the overflow.
fn entries_group(entries: &[StripEntry], id: &str) -> Vec<StripMember> {
    entries
        .iter()
        .find_map(|e| match e {
            StripEntry::Group(g) if g.id == id => Some(g.members.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// A title in the small semibold type, one line.
fn label(title: &str, color: rune::Color) -> El {
    Text::new(title)
        .size(TypeSize::Small)
        .weight(WeightName::Semibold)
        .color(color)
        .lines(1)
        .build_fading()
}

/// The plate of a tab: the favicon and, when the chip is wide enough, the title.
fn tab_chip(theme: &Theme, title: &str, width: f32, selected: bool) -> El {
    let ink = if selected {
        theme.tab_selected_text
    } else {
        theme.text_secondary
    };
    let mut chip = row()
        .w(width)
        .h(ITEM_HEIGHT)
        .items_center()
        .gap(CHIP_LABEL_GAP)
        .pl(CHIP_PAD[0])
        .pr(CHIP_PAD[1])
        .radius(tab_radius())
        .clip_rounded(tab_radius())
        .no_window_drag()
        .child(
            symbol("globe", FAVICON, WeightName::Regular, ink)
                .w(FAVICON)
                .h(FAVICON),
        );
    if width > FAVICON + CHIP_PAD[0] + CHIP_PAD[1] + CHIP_LABEL_GAP {
        chip = chip.child(el().grow(1.0).shrink().child(label(title, ink)));
    }
    if selected {
        chip.fill(theme.tab_selected)
            .border(0.5, theme.tab_selected_border[0])
            .shadow(
                1.0,
                theme.tab_selected_shadow_radius,
                theme.tab_selected_shadow,
            )
    } else {
        chip.hover(theme.tab_hover)
    }
}

/// One top slot of the strip: a tab or the members of a group after its chip.
fn slot_body<S: Host>(
    theme: &Theme,
    store: &StripFixture,
    profile: &str,
    fit: &PageFit,
    entry: &StripEntry,
) -> El {
    let chip = |m: &StripMember| {
        let id = &m.tab_ids[0];
        tab_chip(
            theme,
            &store.title(profile, id),
            fit.layout.member_width(&m.id),
            *id == fit.active,
        )
        .key(slot_key(id))
    };
    match entry {
        StripEntry::Group(g) => {
            let head = row()
                .key(chip_key(&g.id))
                .h(ITEM_HEIGHT)
                .items_center()
                .pl(GROUP_CHIP_PAD[0])
                .pr(GROUP_CHIP_PAD[1])
                .radius(tab_radius())
                .fill(theme.control_hover)
                .child(label(&g.title, theme.text_primary));
            let shown = g
                .members
                .iter()
                .filter(|m| !g.collapsed || m.tab_ids.contains(&fit.active));
            row()
                .gap(GAP)
                .items_center()
                .child(head)
                .children(shown.map(chip))
        }
        StripEntry::Member(m) => chip(m),
        StripEntry::Dock(_) => el(),
    }
}

/// The pinned cells of the dock; a press shows the pinned tab.
fn dock_cells<S: 'static>(theme: &Theme, dock: &super::layout::Dock) -> El {
    row()
        .gap(PINNED_SPACING)
        .items_center()
        .children(dock.ids.iter().map(|id| {
            let tab = id.clone();
            el().key(slot_key(id))
                .w(PINNED_CELL)
                .h(ITEM_HEIGHT)
                .center()
                .radius(pinned_face_radius())
                .hover(theme.tab_hover)
                .no_window_drag()
                .child(symbol(
                    "pin",
                    FAVICON,
                    WeightName::Regular,
                    theme.text_secondary,
                ))
                .on_press(move |_: &mut S| update(|f| f.select(&tab)))
        }))
}

/// `NewTabButton`: the plus and the overflow chevron.
fn new_tab<S: Host>(theme: &Theme, hidden: usize) -> El {
    let plus = el()
        .key("strip-new-tab")
        .w(ITEM_HEIGHT)
        .h(ITEM_HEIGHT)
        .center()
        .radius(tab_radius())
        .hover(theme.tab_hover)
        .no_window_drag()
        .child(symbol(
            "plus",
            NEW_TAB_ICON,
            WeightName::Semibold,
            theme.text_secondary,
        ))
        .on_press(|s: &mut S| s.tab(TabAction::NewTab));
    let more = context_area::<S>(
        el().key("strip-overflow")
            .w(OVERFLOW_BUTTON_BOX)
            .h(OVERFLOW_BUTTON_BOX)
            .center()
            .radius(tab_radius())
            .hover(theme.tab_hover)
            .no_window_drag()
            .child(symbol(
                "chevron.down",
                NEW_TAB_ICON,
                WeightName::Semibold,
                if hidden > 0 {
                    theme.text_primary
                } else {
                    theme.text_secondary
                },
            )),
        MenuKind::Sidebar,
    );
    row().gap(GAP).items_center().child(plus).child(more)
}

/// `StripPage`: the page of `profile` at its pager `slot`; only the `current` page takes input.
pub fn strip_page<S: Host>(
    theme: &Theme,
    store: &StripFixture,
    profile: &str,
    page_width: f32,
    current: bool,
    frame: StripFrame,
) -> El {
    let flare = if floating() { 0.0 } else { FLARE };
    let fit = page_fit(store, profile, page_width);
    let g: DragGeometry = fit.layout.top.clone();
    let drag = store.drag.as_ref().filter(|_| current);
    let mut slots = Vec::new();
    let mut index = 0;
    for entry in &fit.entries {
        if matches!(entry, StripEntry::Dock(_)) {
            continue;
        }
        let width = g.slots.get(index).map_or(0.0, |s| s.width);
        let mut slot = slot_look(
            slot_body::<S>(theme, store, profile, &fit, entry),
            &g,
            drag,
            index,
            width,
        );
        if current && let StripEntry::Member(m) = entry {
            slot = on_drag::<S>(slot, &m.tab_ids[0], index, g.clone(), frame);
        }
        slots.push(slot);
        index += 1;
    }
    let mut strip_row = row()
        .gap(GAP)
        .items_center()
        .h(TOP_STRIP_HEIGHT)
        .pl(flare)
        .pr(flare);
    if let Some(dock) = &fit.dock {
        strip_row = strip_row.child(dock_cells::<S>(theme, dock).mr(GAP));
    }
    strip_row = strip_row.children(slots);
    if !fit.pinned_new_tab {
        // The new tab button shifts with the last slot while a drag makes room.
        strip_row = strip_row.child(new_tab::<S>(theme, fit.hidden));
    }
    let scrolled = store.scroll.offset >= 0.5;
    let scroller = with_strip(
        Strip {
            dock: fit.dock.clone(),
            top: g.clone(),
            chip: fit.layout.chip,
            animate_widths: true,
        },
        || {
            // Only the current page's scroller is the one the drag and the reveal scroll.
            el().key(if current {
                STRIP_SCROLL_ID.to_owned()
            } else {
                format!("{STRIP_SCROLL_ID}|{profile}")
            })
            .w(page_width + flare * 2.0)
            .h(TOP_STRIP_HEIGHT)
            .scroll_x()
            .scroll_fade(strip_fade())
            .on_scroll_offset(|p: ScrollPos| {
                update(|f| {
                    f.scroll.offset = p.offset[0];
                    f.scroll.max = p.max[0];
                    f.scroll.viewport = p.viewport[0];
                })
            })
            .child(strip_row)
        },
    )
    // `StripPage.tsx:185-190`: the flare on the left clips as soon as the strip scrolls.
    .clip_fade(if scrolled { flare } else { 0.0 }, 0.0, 0.0, 0.0);
    let mut page = el()
        .key(format!("strip-page|{profile}"))
        .h(TOP_STRIP_HEIGHT)
        .child(scroller)
        .on_hover_change(|_: &mut S, inside: bool, _: &mut Tx| {
            if !inside {
                update(|f| f.held = None);
            }
        });
    if fit.pinned_new_tab {
        page = page.child(
            el().pin(None, Some(ITEM_TOP), Some(flare), None)
                .child(new_tab::<S>(theme, fit.hidden)),
        );
    }
    if !current {
        page = page.inert();
    }
    page
}
