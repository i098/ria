// Ported from ardia apps/browser/src/components/pages/DownloadsPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `DownloadCard` (`DownloadsPage.tsx:58-118`): the file icon, the name, the host link, the progress track, the
//! status line and the controls of one download. `downloadMenu` (`state/downloads/downloadMenu.ts:44-64`) is
//! ported here, beside its only caller on the page.
//!
//! Changes from Ardia:
//! - The download and its actions are the fixture of the downloads popover ([`crate::downloads::source`]): an
//!   action changes the fixture, and Open, Show in Finder and Move to Trash record what they would ask the system.
//! - The hover fill is Rune's hover overlay of the card, so the card keeps no hover state.
//! - Show All Downloads in the menu does nothing: the page that shows it is the Downloads page already.
//! - The platform words are the macOS ones: Finder and Trash.

use ria_state::bookmarks::OpenMode;
use rune::{DragItem, El, PopupAnchor, PopupItem, PopupMenu, Tx, col, el, row};

use super::source::with_source;
use crate::downloads::download_view::{DownloadView, file_icon, status, title};
use crate::downloads::source::{Download, DownloadAction, State, menu_download, update};
use crate::host::Host;
use crate::menus::downloads::download_menu_items;
use crate::pages::layout::host_label;
use crate::pages::layout::tokens::download_card::{
    ICON_SIZE, PROGRESS_HEIGHT, PROGRESS_MIN, PROGRESS_TOP, TEXT_GAP,
};
use crate::ui::controls::button::{IconButton, hover_swap};
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::controls::{IconSize, Lit, Push, PushKind};
use crate::ui::primitives::{ProgressTrack, Text};
use crate::ui::theme::look::{RadiusName, radius};
use crate::ui::theme::tokens::opacity;
use crate::ui::theme::{Theme, TypeSize, WeightName, space};

/// The key of the More actions button of a download: the menu opens at it.
fn more_key(id: &str) -> String {
    format!("downloads-card-{id}-more")
}

/// The download action of a menu choice that only changes the download.
fn menu_action(choice: &str) -> Option<DownloadAction> {
    Some(match choice {
        "whenDone" => DownloadAction::OpenWhenDone,
        "pause" => DownloadAction::Pause,
        "resume" => DownloadAction::Resume,
        "keep" => DownloadAction::Keep,
        "cancel" => DownloadAction::Cancel,
        "open" => DownloadAction::Open,
        "reveal" => DownloadAction::Reveal,
        "remove" => DownloadAction::Remove,
        _ => return None,
    })
}

/// The choice of `downloadMenu` (`downloadMenu.ts:49-60`) on the download `id` from `url`.
fn run_choice(id: &str, url: &str, choice: &str, tx: &mut Tx) {
    match choice {
        "copy" => tx.copy(url.to_owned()),
        // `trashDownload` (`downloadMenu.ts:62-64`): the file goes to the Trash, then the row goes.
        "trash" => update(|f| {
            f.act(id, DownloadAction::Trash);
            f.act(id, DownloadAction::Remove);
        }),
        _ => {
            if let Some(action) = menu_action(choice) {
                update(|f| f.act(id, action));
            }
        }
    }
}

/// `downloadMenu(d, windowId)` (`downloadMenu.ts:44-60`): the menu of the download's state at `anchor`.
fn open_menu<S: 'static>(d: &Download, anchor: PopupAnchor, tx: &mut Tx) {
    let mut menu = PopupMenu::new();
    for item in download_menu_items(&menu_download(d)) {
        menu = if item.separator {
            menu.separator()
        } else {
            let mut popup = PopupItem::new(item.id, item.title)
                .enabled(item.enabled)
                .checked(item.checked);
            if let Some(symbol) = item.symbol {
                popup = popup.symbol(symbol);
            }
            menu.item(popup)
        };
    }
    let (id, url) = (d.id.clone(), d.url.clone());
    tx.popup_menu(menu, anchor, move |_: &mut S, picked, tx| {
        if let Some(choice) = picked {
            run_choice(&id, &url, choice, tx);
        }
    });
}

/// A push button that runs `action` on the download `id`.
fn push<S: 'static>(
    theme: &Theme,
    title: &str,
    kind: PushKind,
    id: &str,
    action: DownloadAction,
) -> El {
    let id = id.to_owned();
    Push::new(title)
        .kind(kind)
        .build(theme, move |_: &mut S| update(|f| f.act(&id, action)))
}

/// The buttons of the download's state (`DownloadsPage.tsx:97-109`).
fn state_buttons<S: 'static>(theme: &Theme, d: &Download, view: DownloadView) -> Option<El> {
    let pair = |a: El, b: El| row().gap(space::M).child(a).child(b);
    let id = d.id.as_str();
    if view.blocked {
        return Some(pair(
            push::<S>(theme, "Keep", PushKind::Default, id, DownloadAction::Keep),
            push::<S>(
                theme,
                "Discard",
                PushKind::Destructive,
                id,
                DownloadAction::Cancel,
            ),
        ));
    }
    if d.state == State::Downloading {
        let (title, action) = if d.paused {
            ("Resume", DownloadAction::Resume)
        } else {
            ("Pause", DownloadAction::Pause)
        };
        return Some(pair(
            push::<S>(theme, title, PushKind::Default, id, action),
            push::<S>(
                theme,
                "Cancel",
                PushKind::Default,
                id,
                DownloadAction::Cancel,
            ),
        ));
    }
    view.done.then(|| {
        push::<S>(
            theme,
            "Show in Finder",
            PushKind::Default,
            id,
            DownloadAction::Reveal,
        )
    })
}

/// The name, the host link, the progress track and the status line (`DownloadsPage.tsx:69-96`).
fn text_column<S: Host>(theme: &Theme, d: &Download, view: DownloadView, window_id: &str) -> El {
    let name = title(d).to_owned();
    let tone = if view.exists {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let mut name_el = Text::new(name.clone())
        .weight(WeightName::Medium)
        .color(tone)
        .lines(1)
        .build();
    if !view.exists {
        name_el = name_el.strike(0, name.len(), None);
    }
    if view.done {
        let id = d.id.clone();
        name_el = name_el.on_press(move |_: &mut S| update(|f| f.act(&id, DownloadAction::Open)));
    }
    let (url, window) = (d.url.clone(), window_id.to_owned());
    let host = Text::new(host_label(&d.url))
        .size(TypeSize::Small)
        .tone(|r| r.text_tertiary)
        .lines(1)
        .build()
        .on_press(move |_: &mut S| {
            with_source(|p| p.open_url(&url, &window, OpenMode::Foreground))
        });
    let mut text = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(TEXT_GAP)
        .child(name_el)
        .child(host);
    if d.state == State::Downloading && !view.blocked {
        let fill = if d.paused {
            theme.text_tertiary
        } else {
            theme.accent
        };
        let track = ProgressTrack::new(view.progress.max(PROGRESS_MIN))
            .height(PROGRESS_HEIGHT)
            .color(fill);
        text = text.child(col().w_full().pt(PROGRESS_TOP).child(track.build()));
    }
    let tone = if view.blocked {
        theme.destructive
    } else {
        theme.text_secondary
    };
    text.child(
        Text::new(status(d, view.exists))
            .size(TypeSize::Small)
            .color(tone)
            .lines(1)
            .build(),
    )
}

/// `DownloadCard` for the download `d` of the window `window_id`.
pub fn download_card<S: Host>(theme: &Theme, d: &Download, window_id: &str) -> El {
    let view = DownloadView::of(d);
    let icon_path = if d.path.is_empty() {
        &d.filename
    } else {
        &d.path
    };
    let icon = el()
        .opacity(if view.exists { 1.0 } else { opacity::DISABLED })
        .child(file_icon(icon_path, ICON_SIZE));
    let mut card = row()
        .w_full()
        .gap(space::XL)
        .padding(space::XL)
        .radius(radius(RadiusName::Panel))
        .border(HAIRLINE_X2, theme.group_border)
        .items_center()
        .child(icon)
        .child(text_column::<S>(theme, d, view, window_id));
    if let Some(buttons) = state_buttons::<S>(theme, d, view) {
        card = card.child(buttons);
    }
    let (menu_d, key) = (d.clone(), more_key(&d.id));
    let more = IconButton::new("ellipsis")
        .size(IconSize::L)
        .tooltip("More actions")
        .build(theme, &Lit::new(false), |_: &mut S, _| {}, None)
        .key(key.clone())
        .on_press_tx(move |_: &mut S, tx: &mut Tx| {
            open_menu::<S>(&menu_d, PopupAnchor::Key(key.clone()), tx)
        });
    card = card.child(more);
    if d.state != State::Downloading {
        let id = d.id.clone();
        card = card.child(
            IconButton::new("xmark")
                .size(IconSize::L)
                .tooltip("Remove from List")
                .build(
                    theme,
                    &Lit::new(false),
                    move |_: &mut S, _| update(|f| f.act(&id, DownloadAction::Remove)),
                    None,
                ),
        );
    }
    let mut card = hover_swap(card, theme.group_fill, theme.row_hover, theme.row_hover);
    // `MouseArea path={done ? d.path : null}`: only an existing finished file drags out.
    if view.done {
        let path = d.path.clone();
        card = card.drag_out(move |_: &S| Some(DragItem::new().file(path.clone())));
    }
    card.key(format!("downloads-card-{}", d.id))
}
