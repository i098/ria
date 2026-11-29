// Ported from ardia apps/browser/src/components/sidebar/LiveItemRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The row of a live item (`LiveItemRow.tsx`): its icon or the back-to-pin arrow, the title, the position chip of
//! a stacked pull request, and the trailing badge that the close control takes the place of on hover. A
//! completed item shows its glyph and word, then folds away.
//!
//! Changes from Ardia:
//! - The glyph of a completion pops in as an insertion of Rune with the `liftSpring` (A-128). Rune keeps the
//!   insertion scale at 0.5 or more (`Effect::SMALL_SCALE_FLOOR`), so it starts at 0.5, not at 0.3.
//! - The completion fold is one layout and opacity change over the last `FOLD_MS` of `COMPLETION_MS` (A-127):
//!   the placeholder store flips `folding`, and the row lands at no height and no opacity.
//! - The pressed fill of the row is not drawn: the squish shows the press.
//! - `noteLiveRowHide` (telemetry) is not ported.

use rune::{Color, El, PointerPress, PopupItem, PopupMenu, Transition, Tx, el};

use super::LiveCx;
use super::provider::{
    FOLD_MS, LiveUi, WINDOW, completion_glyph, completion_label, live_tab_open, pr_badge,
    source_site, with_live,
};
use super::rows::glyph;
use crate::commands::shortcuts::with_shortcut;
use crate::host::Host;
use crate::sidebar::hover_card::card::with_state as with_card;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::placeholder::{FixtureImages, RowAnchors, anchor};
use crate::sidebar::kit::row::{
    RowSurface, row_surface_frame, row_surface_layer, sidebar_row_label,
};
use crate::sidebar::kit::tokens::tab_row;
use crate::ui::controls::IconSize;
use crate::ui::controls::button::IconButton;
use crate::ui::motion::hover_slot::{Align, HOVER_SLOT_WIDTH, Reserve, Width, slot};
use crate::ui::motion::motion::lift_spring;
use crate::ui::motion::{SquishKind, curve, squish};
use crate::ui::primitives::badge::{Badge, BadgeSize, BadgeTone};
use crate::ui::primitives::frame::dot;
use crate::ui::primitives::text::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::{hairline, space};
use crate::ui::theme::{RadiusName, layout, radius, with_alpha};
use ria_state::live::{CompletionState, LiveItem, LiveSourceId};

/// The left of the unread dot (`UNREAD_DOT_LEFT`).
const UNREAD_DOT_LEFT: f32 = 2.0;
/// The indent of a stack member (`STACK_INDENT`).
pub const STACK_INDENT: f32 = 10.0;

/// `liveRowKey`.
pub fn live_row_key(folder_id: &str, item_id: &str) -> String {
    format!("live|{folder_id}|{item_id}")
}

/// What the close control of a row does (`liveRowControl`, `LiveItemRow.tsx:133-145`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowControl {
    /// Close the open tab of the item.
    CloseTab(String),
    /// Hide a pull request that no tab shows until the next refresh.
    Hide,
}

/// `liveRowControl`: close the item's tab, else hide a pull request that no tab of the folder shows.
pub fn row_control(item: &LiveItem, tab_id: Option<&str>, tab_open: bool) -> Option<RowControl> {
    match tab_id {
        Some(tab) => Some(RowControl::CloseTab(tab.to_owned())),
        None if item.pr.is_some() && !tab_open => Some(RowControl::Hide),
        None => None,
    }
}

/// `ItemIcon` (`LiveItemRow.tsx:161-178`).
fn item_icon(cx: &LiveCx, item: &LiveItem, completion: Option<CompletionState>) -> El {
    if let Some(state) = completion {
        let (name, ink) = completion_glyph(state);
        let spring = lift_spring().rune();
        let pop = Transition {
            insertion: rune::Effect {
                scale: 0.3,
                small_scale: true,
                ..rune::Effect::IDENTITY
            },
            springs: rune::SpringPair {
                enter: spring,
                exit: spring,
            },
            ..Transition::identity()
        };
        return glyph(name, 14.0, WeightName::Semibold, ink.of(&cx.colors), 16.0)
            .key(format!("done-{}", item.id))
            .transition(pop);
    }
    if let Some(pr) = &item.pr {
        let color = if pr.draft {
            cx.colors.draft
        } else {
            cx.colors.success
        };
        return glyph(
            "arrow.triangle.pull",
            12.0,
            WeightName::Semibold,
            color,
            16.0,
        );
    }
    let direct = item
        .icon
        .as_deref()
        .is_some_and(|i| i.starts_with("http:") || i.starts_with("https:"));
    let icon = if direct {
        TabIcon {
            url: item.url.clone(),
            favicon: item.icon.clone(),
            direct: true,
            in_sidebar: true,
            ..TabIcon::default()
        }
    } else {
        let url = if item.source == LiveSourceId::Confluence && item.icon.is_none() {
            source_site(LiveSourceId::Confluence).to_owned()
        } else {
            item.url.clone()
        };
        TabIcon {
            url,
            icon: item.icon.clone(),
            in_sidebar: true,
            ..TabIcon::default()
        }
    };
    tab_icon(&cx.theme, &FixtureImages, &icon)
}

/// `Trailing` (`LiveItemRow.tsx:191-218`): the word of a completion, or the badge of a pull request.
fn trailing(cx: &LiveCx, item: &LiveItem, completion: Option<CompletionState>) -> Option<El> {
    if let Some(state) = completion {
        let (_, ink) = completion_glyph(state);
        return Some(
            Text::new(completion_label(state))
                .size(TypeSize::Caption)
                .weight(WeightName::Medium)
                .color(ink.of(&cx.colors))
                .build()
                .mr(space::XS),
        );
    }
    let spec = pr_badge(item)?;
    let color = spec.color.of(&cx.colors);
    let mark = match spec.symbol {
        Some(name) => glyph(name, 11.0, WeightName::Semibold, color, 16.0),
        None => dot(
            7.0,
            color,
            Some((cx.tokens.live_dot_ring, hairline::RING)),
            None,
        ),
    };
    Some(
        el().size(tab_row::CLOSE_SLOT, tab_row::CLOSE_SLOT)
            .center()
            .help(spec.tip)
            .child(mark),
    )
}

/// The colour of the title: secondary for a completed row, else the tab ink of the look.
fn title_color(cx: &LiveCx, completed: bool, active: bool) -> Color {
    let (theme, tokens) = (&cx.theme, &cx.tokens);
    if completed {
        theme.text_secondary
    } else if cx.look.quiet {
        with_alpha(
            theme.text_tab,
            if active {
                tokens.quiet_active_text
            } else {
                tokens.quiet_text
            },
        )
    } else if active {
        theme.row_selected_text
    } else {
        theme.text_tab
    }
}

/// The icon slot: the item icon, or the back-to-pin arrow while the pointer is on the icon of an away tab.
#[allow(clippy::too_many_arguments)]
fn leading_icon<S: Host>(
    cx: &LiveCx,
    item: &LiveItem,
    completion: Option<CompletionState>,
    tab_id: Option<&str>,
    pin_key: &str,
    active: bool,
    resettable: bool,
    resetting: bool,
) -> El {
    let icon = if resetting {
        let color = if active {
            cx.theme.row_selected_text
        } else {
            cx.theme.text_tab
        };
        glyph(
            "arrow.uturn.backward",
            11.0,
            WeightName::Semibold,
            color,
            16.0,
        )
    } else {
        item_icon(cx, item, completion)
    };
    let icon = if resettable {
        let tab = tab_id.unwrap_or_default().to_owned();
        el().role("button")
            .label("Back to Pinned URL")
            .help(with_shortcut(
                "Back to Pinned URL",
                cx.look.back_to_pin_hint.as_deref(),
            ))
            .child(icon)
            .on_press(move |_: &mut S| with_live(|l| l.return_tab(&tab)))
    } else {
        el().child(icon)
    };
    let pin_key = pin_key.to_owned();
    icon.on_hover_change(move |_: &mut S, on, _: &mut Tx| {
        with_live(|l| l.set_hovered(&pin_key, on))
    })
}

/// The hover button of the row: close the tab of the item, else hide the item until refresh.
fn control_button<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    key: &str,
    item_id: &str,
    control: RowControl,
) -> El {
    let lit = live.lit(&format!("control:{key}"));
    let (icon, tip) = match &control {
        RowControl::CloseTab(_) => (
            "minus",
            with_shortcut("Close Tab", cx.look.close_tab_hint.as_deref()),
        ),
        RowControl::Hide => ("xmark", "Hide Until Refresh".to_owned()),
    };
    let item_id = item_id.to_owned();
    IconButton::new(icon).size(IconSize::S).tooltip(tip).build(
        &cx.theme,
        &lit,
        move |_: &mut S, _| {
            with_live(|l| match &control {
                RowControl::CloseTab(tab) => l.close_tab(tab),
                RowControl::Hide => l.hide_items(std::slice::from_ref(&item_id)),
            })
        },
        None,
    )
}

/// The selection, hover and unread facts that the surface of a row draws.
struct RowLook {
    active: bool,
    hovered: bool,
    unread: bool,
}

/// The surface of the row with its hover fill and unread dot under `children`.
fn row_body(
    cx: &LiveCx,
    key: &str,
    indent: f32,
    look: RowLook,
    children: impl IntoIterator<Item = El>,
) -> El {
    let (theme, tokens, quiet) = (&cx.theme, &cx.tokens, cx.look.quiet);
    let fill = match (look.active, quiet) {
        (true, true) => tokens.quiet_wash,
        (true, false) => theme.tab_selected,
        _ => Color::TRANSPARENT,
    };
    let hover_fill = if quiet {
        tokens.quiet_hover
    } else {
        theme.tab_hover
    };
    let selected = look.active && !quiet;
    let surface = RowSurface {
        fill,
        selected,
        border: if selected { 0.5 } else { 0.0 },
        ..RowSurface::default()
    };
    let glow = cx.look.selected_glow(theme);
    let hover_layer = (!look.active && look.hovered).then(|| {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(radius(RadiusName::Chrome))
            .fill(hover_fill)
            .inert()
            .transition(Transition::none())
    });
    let unread_dot = look.unread.then(|| {
        dot(5.0, theme.accent, None, None)
            .absolute(UNREAD_DOT_LEFT + indent, (layout::row_height() - 5.0) / 2.0)
    });
    row_surface_frame(tab_row::CONTENT_LEFT + indent, tab_row::TRAILING)
        .w_full()
        .children(hover_layer)
        .child(
            row_surface_layer(format!("live-surface-{key}"), theme, &glow, &surface).pin(
                Some(0.0),
                Some(0.0),
                Some(0.0),
                Some(0.0),
            ),
        )
        .children(unread_dot)
        .children(children)
}

/// The press, menu, hover and layout handlers of a row; a completed row takes no hover and no hover card.
fn row_handlers<S: Host>(row_el: El, key: &str, item: &LiveItem, live_row: bool) -> El {
    let (open_id, menu_item) = (item.id.clone(), item.clone());
    let row_el = row_el
        .key(format!("live-row-{}", item.id))
        .role("button")
        .label(item.title.clone())
        .on_press_tx(move |_: &mut S, tx: &mut Tx| {
            super::header::dismiss_hover();
            let background = tx.mods().cmd;
            with_live(|l| l.open_item(&open_id, background));
        })
        .on_secondary_press(move |_: &mut S, at: PointerPress, tx: &mut Tx| {
            super::header::dismiss_hover();
            open_item_menu::<S>(&menu_item, at, tx);
        });
    if !live_row {
        return row_el;
    }
    let (row_id, hover_key) = (key.to_owned(), key.to_owned());
    row_el
        .on_hover_change(move |_: &mut S, on, _: &mut Tx| {
            with_live(|l| l.set_hovered(&hover_key, on))
        })
        .on_layout(move |_: &mut S, [x, y, w, h]| {
            with_card(|st| {
                st.store.register_row(
                    WINDOW,
                    &row_id,
                    anchor(x as f64, y as f64, w as f64, h as f64),
                )
            });
        })
}

/// The stack position chip and the trailing hover slot of the row: the control button over the badge.
#[allow(clippy::too_many_arguments)]
fn row_tail<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    key: &str,
    item: &LiveItem,
    in_stack: bool,
    tab: (Option<&str>, bool),
    hovered: bool,
    completion: Option<CompletionState>,
) -> Vec<El> {
    let stack = item
        .pr
        .as_ref()
        .and_then(|pr| pr.stack.as_ref())
        .filter(|_| in_stack);
    let chip = stack.map(|s| {
        Badge::new(s.position.0)
            .tone(BadgeTone::Chip)
            .size(BadgeSize::M)
            .build()
            .ml(space::XS)
    });
    let button = row_control(item, tab.0, tab.1)
        .map(|control| control_button::<S>(cx, live, key, &item.id, control));
    let slot_state = live.slot(key, hovered && button.is_some() && completion.is_none());
    let reserve = if stack.is_some() {
        Reserve::Always
    } else {
        Reserve::Hover
    };
    let trailing_slot = slot(
        &slot_state,
        Width::Fixed(HOVER_SLOT_WIDTH),
        reserve,
        Align::End,
        button,
        trailing(cx, item, completion),
    );
    chip.into_iter().chain(trailing_slot).collect()
}

/// The row of `item` in the folder `folder_id`; `in_stack` indents a stack member and shows its position.
pub fn live_item_row<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    item: &LiveItem,
    in_stack: bool,
) -> El {
    let indent = if in_stack { STACK_INDENT } else { 0.0 };
    let key = live_row_key(folder_id, &item.id);
    let tab = live.item_tab(&item.id).cloned();
    let tab_id = tab.as_ref().map(|t| t.tab_id.clone());
    let active = tab_id.is_some() && live.active_tab == tab_id;
    let away = tab.as_ref().is_some_and(|t| t.away);
    let tab_open = live_tab_open(&live.tabs, folder_id, &[item.id.as_str()]);
    let unread = live.unread.contains(&item.id);
    let completion = live
        .completing
        .as_ref()
        .filter(|c| c.0 == item.id)
        .map(|c| c.1);
    let hovered = completion.is_none() && live.hovered(&key);
    let pin_key = format!("pin:{key}");
    let resettable = away && completion.is_none();
    let resetting = resettable && live.hovered(&pin_key);

    let icon = leading_icon::<S>(
        cx,
        item,
        completion,
        tab_id.as_deref(),
        &pin_key,
        active,
        resettable,
        resetting,
    );
    let label = sidebar_row_label(
        if resetting {
            "Back to Pinned URL"
        } else {
            &item.title
        },
        title_color(cx, completion.is_some(), active),
        if unread {
            WeightName::Medium
        } else {
            WeightName::Regular
        },
        false,
        false,
    );
    let tail = row_tail::<S>(
        cx,
        live,
        &key,
        item,
        in_stack,
        (tab_id.as_deref(), tab_open),
        hovered,
        completion,
    );

    let body = row_body(
        cx,
        &key,
        indent,
        RowLook {
            active,
            hovered,
            unread,
        },
        [icon, label].into_iter().chain(tail),
    );

    let row_el = row_handlers::<S>(
        squish(body, Some(SquishKind::Row), &live.press(&key)),
        &key,
        item,
        completion.is_none(),
    );
    let wrap = el().w_full().child(row_el);
    if completion.is_some() && live.folding {
        fold_away(wrap)
    } else {
        wrap
    }
}

/// A completed row folds to no height and no opacity over the last `FOLD_MS` (A-127).
fn fold_away(wrap: El) -> El {
    let ms = FOLD_MS as f32;
    wrap.h(0.0)
        .opacity(0.0)
        .opacity_motion(curve::ENTER.tween(ms))
        .motion(rune::Spring::new(ms / 1000.0, 0.0))
        .clip_rounded(0.0)
}

/// `openLiveItemMenu` (`liveMenus.ts:204-217`) for the items that this port runs.
fn open_item_menu<S: Host>(item: &LiveItem, at: PointerPress, tx: &mut Tx) {
    let menu = with_live(|live| item_menu(live, item));
    let item_id = item.id.clone();
    tx.popup_menu(menu, at, move |_: &mut S, picked, _| {
        with_live(|live| run_item_choice(live, &item_id, picked))
    });
}

/// The menu of `item`: open, open in background, back to pin, unread and close.
fn item_menu(live: &LiveUi, item: &LiveItem) -> PopupMenu {
    let tab = live.item_tab(&item.id);
    let unread = live.unread.contains(&item.id);
    let mut menu = PopupMenu::new()
        .item(
            PopupItem::new("open", if tab.is_some() { "Show Tab" } else { "Open" })
                .symbol("arrow.up.forward.square"),
        )
        .item(PopupItem::new("background", "Open in Background").enabled(tab.is_none()));
    if let Some(tab) = tab {
        menu = menu.item(
            PopupItem::new("backToPin", "Back to Pinned URL")
                .symbol("arrow.uturn.backward")
                .enabled(tab.away),
        );
    }
    let (unread_title, unread_symbol) = if unread {
        ("Mark as Read", "circle")
    } else {
        ("Mark as Unread", "circle.fill")
    };
    menu = menu
        .separator()
        .item(PopupItem::new("unread", unread_title).symbol(unread_symbol));
    if tab.is_some() {
        menu = menu
            .separator()
            .item(PopupItem::new("close", "Close").symbol("xmark"));
    }
    menu
}

/// `runLiveItemMenu`: run the `picked` choice of the menu of `item_id`.
fn run_item_choice(live: &mut LiveUi, item_id: &str, picked: Option<&str>) {
    let tab = live.item_tab(item_id).map(|t| t.tab_id.clone());
    match picked {
        Some("open") => live.open_item(item_id, false),
        Some("background") => live.open_item(item_id, true),
        Some("backToPin") => tab.iter().for_each(|t| live.return_tab(t)),
        Some("close") => tab.iter().for_each(|t| live.close_tab(t)),
        Some("unread") if live.unread.iter().any(|id| id == item_id) => {
            live.unread.retain(|id| id != item_id)
        }
        Some("unread") => live.unread.push(item_id.to_owned()),
        _ => {}
    }
}
