// Ported from ardia apps/browser/src/components/downloads/Downloads.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! One row of the downloads panel (`DownloadRow`, `Downloads.tsx:189-270`): the file icon, the name, the
//! progress track, the status line and the controls of the download's state.
//!
//! Changes from Ardia:
//! - The hover of the row lives in the fixture ([`Fixture::hovered`](super::source::Fixture)), as Rune keeps no
//!   hover state for a view; it reveals the Show in Finder control of a finished file.
//! - The row's context menu is Rune's popup menu with the items of the shared download menu
//!   ([`crate::menus::downloads::download_menu_items`]).
//! - The row plate is the menu-row fill in both looks, where Ardia swaps in a glass fill under glass.
//! - Pause, Resume and Show in Finder draw the kit's `pause`, `play` and `magnifyingglass` glyphs: the kit has no
//!   `*.circle.fill` form of them yet.

use rune::{DragItem, El, PointerPress, PopupItem, PopupMenu, Tx, col, el, row};

use crate::ui::controls::button::{IconButton, hover_fill};
use crate::ui::controls::{IconSize, Lit, TextButton, TextLook};
use crate::ui::floating::menu_row_fill;
use crate::ui::floating::popover::panel::{ICON_GAP, ICON_SIZE, ROW_PADDING};
use crate::ui::floating::popover::row_radius;
use crate::ui::primitives::{ProgressTrack, Text};
use crate::ui::theme::{ColorRoles, Theme, TypeSize, use_theme};

use super::download_view::{DownloadView, danger_warning, file_icon, status, title};
use super::source::{Download, DownloadAction, State, menu_download, update};
use super::tokens::list;

/// `RowButton`: a small icon button with a tooltip.
fn row_button<S: 'static>(
    theme: &Theme,
    icon: &'static str,
    tooltip: &str,
    id: &str,
    action: DownloadAction,
) -> El {
    let id = id.to_string();
    IconButton {
        glyph: Some(ICON_SIZE),
        ..IconButton::new(icon)
    }
    .size(IconSize::S)
    .tooltip(tooltip)
    .build(
        theme,
        &Lit::new(false),
        move |_: &mut S, _| update(|f| f.act(&id, action)),
        None,
    )
}

fn text_button<S: 'static>(theme: &Theme, title: &str, id: &str, action: DownloadAction) -> El {
    let id = id.to_string();
    TextButton::new(title)
        .look(TextLook::Panel)
        .build(theme, &Lit::new(false), move |_: &mut S| {
            update(|f| f.act(&id, action))
        })
}

/// The download action of a choice of the shared download menu.
fn menu_action(choice: &str) -> Option<DownloadAction> {
    Some(match choice {
        "keep" => DownloadAction::Keep,
        "cancel" => DownloadAction::Cancel,
        "pause" => DownloadAction::Pause,
        "resume" => DownloadAction::Resume,
        "whenDone" => DownloadAction::OpenWhenDone,
        "open" => DownloadAction::Open,
        "reveal" => DownloadAction::Reveal,
        "remove" => DownloadAction::Remove,
        "trash" => DownloadAction::Trash,
        _ => return None,
    })
}

/// `downloadMenu`: the shared download menu at the press, its choice run on the fixture.
fn open_menu<S: 'static>(d: &Download, at: PointerPress, tx: &mut Tx) {
    let mut menu = PopupMenu::new();
    for item in crate::menus::downloads::download_menu_items(&menu_download(d)) {
        menu = if item.separator {
            menu.separator()
        } else {
            let mut popup = PopupItem::new(item.id.clone(), item.title.clone())
                .enabled(item.enabled)
                .checked(item.checked);
            if let Some(symbol) = item.symbol.clone() {
                popup = popup.symbol(symbol);
            }
            menu.item(popup)
        };
    }
    let id = d.id.clone();
    tx.popup_menu(menu, at, move |_: &mut S, picked, _| {
        if let Some(action) = picked.and_then(menu_action) {
            update(|f| f.act(&id, action));
        }
    });
}

/// The controls at the trailing edge of a row.
fn controls<S: 'static>(theme: &Theme, d: &Download, view: DownloadView, hovered: bool) -> El {
    if view.blocked {
        return row()
            .mr(-list::TEXT_BUTTON_PAD)
            .child(text_button::<S>(theme, "Keep", &d.id, DownloadAction::Keep))
            .child(text_button::<S>(
                theme,
                "Discard",
                &d.id,
                DownloadAction::Cancel,
            ));
    }
    if d.state == State::Downloading {
        let (icon, tip, action) = if d.paused {
            ("play", "Resume", DownloadAction::Resume)
        } else {
            ("pause", "Pause", DownloadAction::Pause)
        };
        return row()
            .mr(-list::ROW_BUTTON_BEARING)
            .child(row_button::<S>(theme, icon, tip, &d.id, action))
            .child(row_button::<S>(
                theme,
                "xmark.circle.fill",
                "Cancel",
                &d.id,
                DownloadAction::Cancel,
            ));
    }
    // `HoverSlot`: the reveal control of a finished file shows under the pointer only.
    let slot = el().w(list::ROW_BUTTON_BOX).mr(-list::ROW_BUTTON_BEARING);
    if view.done && hovered {
        slot.child(row_button::<S>(
            theme,
            "magnifyingglass",
            "Show in Finder",
            &d.id,
            DownloadAction::Reveal,
        ))
    } else {
        slot
    }
}

/// The name, the progress track of an active download and the status line.
fn text_column(d: &Download, view: DownloadView, roles: &ColorRoles) -> El {
    let name = title(d).to_string();
    let tone = if view.exists {
        roles.text_primary
    } else {
        roles.text_secondary
    };
    let mut name_el = Text::new(name.clone()).color(tone).lines(1).build();
    if !view.exists {
        name_el = name_el.strike(0, name.len(), None);
    }
    let mut text = col().grow(1.0).min_w(0.0).child(name_el);
    if d.state == State::Downloading && !view.blocked {
        let fill = if d.paused {
            roles.text_tertiary
        } else {
            roles.accent
        };
        let track = ProgressTrack::new(view.progress.max(list::PROGRESS_MIN))
            .height(list::PROGRESS_HEIGHT)
            .color(fill);
        text = text.child(
            col()
                .w_full()
                .pt(list::PROGRESS_ABOVE)
                .pb(list::PROGRESS_BELOW)
                .child(track.build()),
        );
    }
    let (line, tone) = if view.blocked {
        (danger_warning(d, true).to_string(), roles.destructive)
    } else {
        (status(d, view.exists), roles.text_secondary)
    };
    text.child(
        Text::new(line)
            .size(TypeSize::Caption)
            .color(tone)
            .lines(1)
            .build(),
    )
}

/// `DownloadRow`.
pub fn download_row<S: 'static>(d: &Download, hovered: bool) -> El {
    let theme = use_theme();
    let view = DownloadView::of(d);
    let text = text_column(d, view, &theme.roles);
    let icon = el()
        .opacity(if view.exists {
            1.0
        } else {
            list::MISSING_OPACITY
        })
        .child(file_icon(
            if d.path.is_empty() {
                &d.filename
            } else {
                &d.path
            },
            list::FILE_ICON,
        ));
    let plate = row()
        .w_full()
        .min_h(list::ROW)
        .gap(ICON_GAP)
        .px(ROW_PADDING)
        .radius(row_radius())
        .items_center()
        .child(icon)
        .child(text)
        .child(controls::<S>(&theme, d, view, hovered));
    let mut plate = hover_fill(
        plate,
        menu_row_fill(&theme, false),
        menu_row_fill(&theme, view.done),
    );
    if view.done {
        let (id, path) = (d.id.clone(), d.path.clone());
        plate = plate
            .on_press(move |_: &mut S| update(|f| f.act(&id, DownloadAction::Open)))
            .drag_out(move |_: &S| Some(DragItem::new().file(path.clone())));
    }
    let (menu_d, hover_id) = (d.clone(), d.id.clone());
    plate
        .key(format!("download-row-{}", d.id))
        .on_secondary_press(move |_: &mut S, at, tx| open_menu::<S>(&menu_d, at, tx))
        .on_hover_change(move |_: &mut S, inside, _| {
            update(|f| {
                if inside {
                    f.hovered = Some(hover_id.clone());
                } else if f.hovered.as_deref() == Some(hover_id.as_str()) {
                    f.hovered = None;
                }
            })
        })
}
