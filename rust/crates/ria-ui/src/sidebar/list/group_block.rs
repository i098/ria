// Ported from ardia apps/browser/src/components/sidebar/GroupBlock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! A tab group of the list (`GroupBlock.tsx`): the box, the header with its folder, name, shared mark, chevron,
//! countdown and close control, and the members that fold under it. [`sidebar_entry`] draws any entry of a list.
//!
//! Changes from Ardia:
//! - The hover of the box and the header, the folded state and the open menu are in the list placeholder
//!   ([`super::model`]); the rename text is the rename field of the rows store, which a group rename borrows.
//! - The group menu is a popover of the page, as the pinned folder menu is, in place of the native menu.
//! - The members fold in a column of their own, in place of `Fold`, so each member keeps the slide and the ghost
//!   of the motion of its list ([`super::motion`]).
//! - The header shows the close control in place of the countdown on hover, with no hover slot animation.
//! - The drop marks of a drag come in as [`ListCx::drop_into`]: the page has no drag provider yet.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{
    El, Key, KeyEvent, PointerPress, Spring, TextEdit, Tx, col, edit_access, el, row, text,
    text_input,
};

use super::model::{self, Group, ListEntry, Page, entry_height, head_gap};
use super::motion::plan;
use super::settle::ListBand;
use crate::host::Host;
use crate::live::meeting_countdown::{meeting_time_label, use_meeting_countdown, wiggling};
use crate::sidebar::kit::geometry::{
    GROUP_BORDER, GROUP_INDENT, GROUP_INNER_RADIUS, GROUP_INSET, GROUP_RADIUS,
    group_members_pad_bottom,
};
use crate::sidebar::kit::icons::folder_or_icon;
use crate::sidebar::kit::placeholder::{FixtureFolder, FixtureImages, FixtureLook};
use crate::sidebar::kit::row::in_title_frame;
use crate::sidebar::kit::tokens::{group_box_at_rest, group_surface, sidebar_motion, tab_row};
use crate::sidebar::live::LiveCx;
use crate::sidebar::live::block::live_folder_block;
use crate::sidebar::live::provider::with_live;
use crate::sidebar::rows::fold::member_fold;
use crate::sidebar::rows::placeholder::FIXTURE_WINDOW;
use crate::sidebar::rows::split_row::split_row;
use crate::sidebar::rows::store;
use crate::sidebar::rows::tab_row_view::tab_row;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::floating::menu::{MenuRow, menu_separator};
use crate::ui::floating::popover::{Popover, PopoverWidth};
use crate::ui::motion::{Press, PressScale, SquishKind, curve, squish};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, WeightName, sidebar_font, weight};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{layout, with_alpha};
use ria_state::sidebar::{Target, TargetKind};

/// The fade of the box (A-121).
const BOX_FADE_MS: f32 = 100.0;
/// The turn of the chevron (A-111).
const CHEVRON_TURN_MS: f32 = 150.0;

/// What every entry of a page reads.
pub struct ListCx<'a> {
    pub live: LiveCx<'a>,
    pub page: &'a Page<'a>,
    /// The clock of the view, in milliseconds.
    pub now: f64,
    /// The page animates: it is current and on screen.
    pub animated: bool,
    pub band: Option<ListBand>,
    /// The group that a drag would drop into (`useDropInto`).
    pub drop_into: Option<&'a str>,
}

/// `SidebarEntry` (`GroupBlock.tsx:206-216`): a live folder, a group, a split or a tab.
pub fn sidebar_entry<S: Host>(cx: &ListCx, entry: &ListEntry) -> El {
    let rows = &cx.live.rows;
    match entry {
        ListEntry::Live(id) => {
            with_live(|live| live_folder_block::<S>(&cx.live, live, id)).unwrap_or_else(el)
        }
        ListEntry::Group(id) => group_block::<S>(cx, id).unwrap_or_else(el),
        ListEntry::Split(id) => split_row::<S>(rows, id),
        ListEntry::Tab(id) => tab_row::<S>(rows, id),
    }
}

/// The scope of the motion of the members of a group.
pub fn group_scope(id: &str) -> String {
    format!("group:{id}")
}

/// `GroupBlock` (`GroupBlock.tsx:80-140`), or `None` when the group has no member left.
pub fn group_block<S: Host>(cx: &ListCx, id: &str) -> Option<El> {
    let group = cx.page.group(id)?;
    if group.members.is_empty() {
        return None;
    }
    let fixture = cx.page.fixture;
    let drop_into = cx.drop_into == Some(id);
    let surface = group_surface(group.color, &cx.live.tokens);
    let lit =
        fixture.hovered_group.as_deref() == Some(id) || drop_into || group_box_at_rest(group.color);
    let backdrop = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(GROUP_RADIUS)
        .fill(surface.fill)
        .border(GROUP_BORDER, surface.stroke)
        .opacity(if lit { 1.0 } else { 0.0 })
        .opacity_motion(curve::FADE.tween(BOX_FADE_MS))
        .inert();
    let hover_id = id.to_owned();
    Some(
        col()
            .key(format!("group-{id}"))
            .w_full()
            .py(GROUP_BORDER)
            .child(backdrop)
            .child(group_header::<S>(cx, &group, drop_into))
            .child(members::<S>(cx, &group))
            .on_hover_change(move |_: &mut S, inside, _: &mut Tx| {
                model::update(|f| set_hover(&mut f.hovered_group, &hover_id, inside))
            }),
    )
}

fn set_hover(slot: &mut Option<String>, id: &str, inside: bool) {
    if inside {
        *slot = Some(id.to_owned());
    } else if slot.as_deref() == Some(id) {
        *slot = None;
    }
}

/// The members of a group (`GroupBlock.tsx:111-130`): indented, with the head and tail gaps; a folded group keeps
/// its active, selected and shown tabs, and the others fold away (A-108, A-109).
fn members<S: Host>(cx: &ListCx, group: &Group) -> El {
    let flags = cx.live.rows.flags;
    let kept: Vec<bool> = group
        .members
        .iter()
        .map(|m| model::is_kept(m, &group.shown_tab_ids, flags))
        .collect();
    let shown: Vec<&ListEntry> = group
        .members
        .iter()
        .zip(&kept)
        .filter(|(_, k)| !group.collapsed || **k)
        .map(|(m, _)| m)
        .collect();
    let keys: Vec<String> = group.members.iter().map(ListEntry::key).collect();
    let by_key: HashMap<String, &ListEntry> = keys.iter().cloned().zip(&group.members).collect();
    let motion = plan(
        &group_scope(&group.id),
        &keys,
        |k| by_key.get(k).map_or(0.0, |e| entry_height(cx.page, e)),
        cx.now,
        cx.band,
        cx.animated,
    );
    let fold = Spring::new(sidebar_motion::FOLD / 1000.0, 0.0);
    let fade = curve::ENTER.tween(sidebar_motion::FOLD);
    let height = layout::row_height();
    let slots = group
        .members
        .iter()
        .zip(keys)
        .zip(kept)
        .map(|((member, key), kept)| {
            let node = sidebar_entry::<S>(cx, member);
            if kept || !matches!(member, ListEntry::Tab(_) | ListEntry::Split(_)) {
                return motion.slot(&key, node);
            }
            let (h, mb, opacity) = member_fold(group.collapsed, height, layout::row_gap());
            let slot = motion
                .slot(&key, node.h(height))
                .h(h)
                .mb(mb)
                .motion(fold)
                .opacity(opacity)
                .opacity_motion(fade)
                .clip_rounded(0.0);
            if group.collapsed { slot.inert() } else { slot }
        });
    col()
        .w_full()
        .gap(layout::row_gap())
        .pl(GROUP_INDENT)
        .pr(GROUP_INSET)
        .pt(head_gap(shown.first().copied()))
        .pb(group_members_pad_bottom(shown.len()))
        .children(slots)
}

thread_local! {
    /// The squish of each group header (`useSquish`).
    static PRESSES: RefCell<HashMap<String, (Press, Lit)>> = RefCell::new(HashMap::new());
}

fn header_press(id: &str) -> (Press, Lit) {
    PRESSES.with_borrow_mut(|m| {
        m.entry(id.to_owned())
            .or_insert_with(|| (PressScale::new(false, 1.0), Lit::new(false)))
            .clone()
    })
}

/// The rename target of a group.
pub fn group_target(id: &str) -> Target {
    Target {
        kind: TargetKind::Group,
        id: id.to_owned(),
    }
}

/// `GroupHeader` (`GroupBlock.tsx:139-204`).
fn group_header<S: Host>(cx: &ListCx, group: &Group, drop_into: bool) -> El {
    let theme = &cx.live.theme;
    let tokens = &cx.live.tokens;
    let id = group.id.clone();
    let fixture = cx.page.fixture;
    let renaming = cx
        .live
        .rows
        .ui
        .renaming()
        .is_some_and(|r| r.target == group_target(&id));
    let hovered = fixture.hovered_header.as_deref() == Some(id.as_str()) && !renaming;
    let countdown = use_meeting_countdown(&id);
    let folder = folder_or_icon(
        &FixtureFolder,
        theme,
        &FixtureImages,
        &FixtureLook::default(),
        group.icon.as_deref(),
        !group.collapsed || drop_into,
        group.color,
        true,
    );
    let title = if renaming {
        rename_field::<S>(cx, &id, &group.name)
    } else {
        let mut style = sidebar_font(TypeSize::Body);
        style.weight = weight(WeightName::Medium);
        let label = text(group.name.clone())
            .font(style)
            .color(tokens.group_title)
            .single_line();
        let mark = group.shared.then(|| {
            el().mr(space::XS)
                .child(symbol(
                    "person.2.fill",
                    10.0,
                    WeightName::Semibold,
                    with_alpha(tokens.group_title, 0.5),
                ))
                .label("Shared folder")
        });
        let chevron = el()
            .size(10.0, 10.0)
            .center()
            .rotate(if group.collapsed {
                -90f32.to_radians()
            } else {
                0.0
            })
            .rotate_motion(curve::ENTER.tween(CHEVRON_TURN_MS))
            .child(symbol(
                "chevron.down",
                9.0,
                WeightName::Semibold,
                with_alpha(tokens.group_title, 0.5),
            ));
        let line = row()
            .items_center()
            .child(label.shrink().pr(space::M))
            .children(mark)
            .child(chevron);
        in_title_frame(wiggling(line, &countdown), false)
    };
    let (press, lit) = header_press(&id);
    let trailing = if hovered {
        let members: Vec<String> = group.members.iter().map(|m| m.id().to_owned()).collect();
        let close = IconButton::new("xmark")
            .size(IconSize::S)
            .tooltip("Close Group")
            .build(
                theme,
                &lit,
                move |s: &mut S, _| {
                    for tab in &members {
                        store(s).close(tab);
                    }
                },
                None,
            );
        Some(close)
    } else {
        countdown
            .label
            .as_deref()
            .filter(|_| !renaming)
            .map(|label| meeting_time_label(label, countdown.urgent))
    };
    let face = row()
        .h(layout::row_height())
        .items_center()
        .pl(tab_row::CONTENT_LEFT)
        .pr(tab_row::TRAILING)
        .radius(GROUP_INNER_RADIUS)
        .fill(if drop_into {
            theme.tab_pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .child(folder)
        .child(title)
        .children(trailing);
    let face = squish(face, (!renaming).then_some(SquishKind::Row), &press);
    let (toggle, menu_id, hover_id) = (id.clone(), id.clone(), id.clone());
    let collapsed = group.collapsed;
    face.key(format!("group-header-{id}"))
        .label(group.name.clone())
        .role("button")
        .expanded(!collapsed)
        .on_hover_change(move |_: &mut S, inside, _: &mut Tx| {
            model::update(|f| set_hover(&mut f.hovered_header, &hover_id, inside))
        })
        .on_press(move |s: &mut S| {
            if renaming {
                return;
            }
            model::update(|f| press_header(f, &toggle));
            // The host folds a group of its `groups` store (`updateGroup(id, { collapsed })`).
            s.strip(crate::host::StripAction::ToggleGroup(toggle.clone()));
        })
        .on_secondary_press(move |_: &mut S, at: PointerPress, _: &mut Tx| {
            model::update(|f| f.menu = Some((group_scope(&menu_id), [at.x, at.y])))
        })
}

/// The press of a header (`GroupBlock.tsx:155-166`): a folded group that shows extra tabs hides them; any other
/// group folds or opens.
pub fn press_header(f: &mut model::ListFixture, id: &str) {
    let Some(group) = f.groups.iter_mut().find(|g| g.id == id) else {
        return;
    };
    if group.collapsed && !group.shown_tab_ids.is_empty() {
        group.shown_tab_ids.clear();
    } else {
        group.collapsed = !group.collapsed;
    }
}

/// `startRename` of a group (`state/sidebar/actions.ts:54`): the field opens with the name of the group.
pub fn start_group_rename<S: Host>(s: &mut S, id: &str) {
    let name = model::fixture()
        .groups
        .iter()
        .find(|g| g.id == id)
        .map(|g| g.name.clone())
        .unwrap_or_default();
    let rows = store(s);
    rows.start_rename(FIXTURE_WINDOW, group_target(id));
    rows.rename = TextEdit::new(&name);
}

/// `commitRename` of a group (`state/sidebar/actions.ts:80-100`): a blank name ends the rename with no change.
fn commit_group_rename<S: Host>(s: &mut S, id: &str) {
    let rows = store(s);
    let name = rows.rename.text.trim().to_owned();
    rows.end_rename(&group_target(id));
    if !name.is_empty() {
        model::update(|f| {
            if let Some(g) = f.groups.iter_mut().find(|g| g.id == id) {
                g.name = name;
            }
        });
    }
}

/// `RenameField` of a group (`GroupBlock.tsx:168-174`): Enter and a press outside commit, Escape ends.
fn rename_field<S: Host>(cx: &ListCx, id: &str, name: &str) -> El {
    let color = cx.live.tokens.group_title;
    let mut style = sidebar_font(TypeSize::Body);
    style.weight = weight(WeightName::Medium);
    let (submit, outside, escape) = (id.to_owned(), id.to_owned(), id.to_owned());
    let field = text_input(cx.live.rows.ui.rename_text(), style)
        .single_line()
        .key("group-rename")
        .label("Group name")
        .grow(1.0)
        .min_w(0.0)
        .color(color)
        .placeholder(name, cx.live.theme.placeholder)
        .caret(color, cx.live.theme.selection)
        .no_focus_ring()
        .autofocus()
        .on_edit(edit_access(|s: &mut S| &mut store(s).rename))
        .on_submit(move |s: &mut S, _: &mut Tx| commit_group_rename(s, &submit))
        .on_input_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
            ev.key == Key::Escape && {
                store(s).end_rename(&group_target(&escape));
                true
            }
        });
    let frame = row()
        .items_center()
        .child(field)
        .modal(true, move |s: &mut S| commit_group_rename(s, &outside));
    in_title_frame(frame, false)
}

/// `openGroupMenu` (`state/sidebar/menus.ts`) at the point of the press: rename, fold and close.
pub fn group_menu<S: Host>(fixture: &model::ListFixture) -> Option<El> {
    let (key, [x, y]) = fixture.menu.clone()?;
    let id = key.strip_prefix("group:")?.to_owned();
    let group = fixture.groups.iter().find(|g| g.id == id)?;
    let members: Vec<String> = group.members.iter().map(|m| m.id().to_owned()).collect();
    let (rename, fold) = (id.clone(), id.clone());
    let rows = vec![
        MenuRow::new("Rename Group…")
            .icon("pencil")
            .on_press(move |s: &mut S| {
                model::update(|f| f.menu = None);
                start_group_rename(s, &rename);
            })
            .build(),
        MenuRow::new(if group.collapsed {
            "Expand Group"
        } else {
            "Collapse Group"
        })
        .icon("chevron.down")
        .on_press(move |_: &mut S| {
            model::update(|f| {
                if let Some(g) = f.groups.iter_mut().find(|g| g.id == fold) {
                    g.collapsed = !g.collapsed;
                }
                f.menu = None;
            })
        })
        .build(),
        menu_separator(),
        MenuRow::new("Close Group")
            .icon("xmark")
            .destructive(true)
            .on_press(move |s: &mut S| {
                for tab in &members {
                    store(s).close(tab);
                }
                model::update(|f| f.menu = None);
            })
            .build(),
    ];
    Some(
        Popover::<S>::new(PopoverWidth::S, y)
            .left(x)
            .on_dismiss(|_: &mut S, _| model::update(|f| f.menu = None))
            .build("group-menu", || col().children(rows)),
    )
}
