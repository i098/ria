// Ported from ardia apps/browser/src/components/sidebar/LiveFolderBlock.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The header of a live folder (`FolderHeader`, `LiveFolderBlock.tsx:125-189`): the folder icon, the name, the
//! error mark, and the slot on the right that holds the refresh button or, folded, the unread dot and the count.
//!
//! Changes from Ardia:
//! - The folder menu holds the items whose stores exist here: the status, Refresh, Mark All as Read, the two
//!   folder options and Live Folder Settings. The repository, source, rename, icon, colour, move and delete
//!   items of `liveMenus.ts` come with the port of that file.
//! - `fixError` opens the blocked link in a new tab through the host (`TabAction::NewTab` then `Go`).

use rune::{Color, El, PointerPress, PopupItem, PopupMenu, Tx, el, row};

use super::LiveCx;
use super::provider::{
    LiveFolderStore, LiveUi, WINDOW, blocked_link, error_text, status_text, with_live,
};
use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::sidebar::hover_card::card::with_state as with_card;
use crate::sidebar::kit::geometry::GROUP_INNER_RADIUS;
use crate::sidebar::kit::hover::hover_card_fade;
use crate::sidebar::kit::icons::{SharedFolderMark, live_folder_icon, refresh_spinner};
use crate::sidebar::kit::labels::folder_header_title;
use crate::sidebar::kit::placeholder::{
    FixtureFolder, FixtureImages, FixtureLook, GroupFacts, RowAnchors, anchor,
};
use crate::sidebar::kit::row::{RowSurface, sidebar_row};
use crate::sidebar::kit::tokens::{GroupColor, tab_row};
use crate::ui::controls::IconSize;
use crate::ui::controls::button::IconButton;
use crate::ui::motion::{SquishKind, squish};
use crate::ui::primitives::badge::{Badge, BadgeSize};
use crate::ui::primitives::frame::dot;
use crate::ui::primitives::symbol::symbol;
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::{icon_button, space};

/// The id of the header row in the hover store (`livefolder|<id>`).
pub fn header_row_id(folder_id: &str) -> String {
    format!("livefolder|{folder_id}")
}

/// The facts the folder icon reads (`LiveFolderIcon.tsx`, `liveFolderIcon` in `sources.ts:235-237`).
struct FolderFacts {
    color: Option<GroupColor>,
    icon: Option<String>,
    site: String,
    service_icon: Option<String>,
}

impl GroupFacts for FolderFacts {
    fn color(&self) -> Option<GroupColor> {
        self.color
    }

    fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    fn shared_mark(&self) -> Option<SharedFolderMark> {
        None
    }

    fn live_folder_icon(&self) -> (String, Option<String>) {
        (self.site.clone(), self.service_icon.clone())
    }
}

/// `fixError` (`LiveFolderBlock.tsx:108-113`): the blocked link of the error in a new tab, else the Automations
/// settings.
pub fn fix_error<S: Host>(state: &mut S, message: Option<&str>) {
    match message.and_then(blocked_link) {
        Some(link) => {
            state.tab(TabAction::NewTab);
            state.tab(TabAction::Go(link));
        }
        None => {
            state.ui_mut().open(Route::SettingsAutomations);
        }
    }
}

/// Hides the hover card at once (`dismissHover`).
pub fn dismiss_hover() {
    with_card(|st| st.store.dismiss_hover());
}

/// The refresh button (`RefreshButton`, `LiveFolderBlock.tsx:191-201`): a still icon button, or the turning
/// arrow while the folder updates.
fn refresh_button<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    spinning: bool,
    tooltip: &str,
) -> El {
    if spinning {
        let arrow = symbol(
            "arrow.clockwise",
            10.0,
            WeightName::Semibold,
            cx.theme.text_secondary,
        )
        .size(14.0, 14.0);
        return el()
            .size(tab_row::CLOSE_SLOT, tab_row::CLOSE_SLOT)
            .center()
            .help(tooltip.to_owned())
            .child(refresh_spinner(true, arrow));
    }
    let lit = live.lit(&format!("refresh:{folder_id}"));
    IconButton::new("arrow.clockwise")
        .size(IconSize::S)
        .tooltip(tooltip)
        .build(
            &cx.theme,
            &lit,
            move |_: &mut S, _| with_live(|l| l.refresh()),
            None,
        )
}

/// The error mark of the header (`LiveFolderBlock.tsx:166-172`): a press fixes the error.
fn error_mark<S: Host>(
    cx: &LiveCx,
    folder_id: &str,
    error: &ria_state::live::FolderStatusError,
) -> El {
    let message = error.message.clone();
    el().size(18.0, 18.0)
        .center()
        .mr(space::XXS)
        .key(format!("live-error-{folder_id}"))
        .role("button")
        .label(error_text(error.kind, error.source))
        .help(error_text(error.kind, error.source))
        .child(symbol(
            "exclamationmark.triangle.fill",
            10.0,
            WeightName::Regular,
            cx.colors.pending,
        ))
        .on_press(move |s: &mut S| fix_error(s, Some(&message)))
}

/// The right slot of the header (`LiveFolderBlock.tsx:173-187`): the spinner while the folder updates, else the
/// unread dot and the count of a collapsed folder under the refresh button that shows on hover.
fn right_slot<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    collapsed: bool,
    updating: bool,
    refresh_shown: bool,
    tooltip: &str,
) -> El {
    let slot = row()
        .min_w(icon_button::S.box_)
        .h_full()
        .items_center()
        .justify_end();
    if updating {
        return slot.child(refresh_button::<S>(cx, live, folder_id, true, tooltip));
    }
    let rest = collapsed.then(|| {
        row()
            .items_center()
            .mr(space::XXS)
            .gap(space::XS)
            .opacity(if refresh_shown { 0.0 } else { 1.0 })
            .opacity_motion(hover_card_fade())
            .children(
                (!live.unread(folder_id).is_empty()).then(|| dot(7.0, cx.theme.accent, None, None)),
            )
            .child(
                Badge::new(live.items(folder_id).len())
                    .size(BadgeSize::M)
                    .build(),
            )
    });
    let over = row()
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .items_center()
        .opacity(if refresh_shown { 1.0 } else { 0.0 })
        .opacity_motion(hover_card_fade())
        .child(refresh_button::<S>(cx, live, folder_id, false, tooltip));
    slot.children(rest)
        .child(if refresh_shown { over } else { over.inert() })
}

/// The header of the folder `folder_id`.
pub fn folder_header<S: Host>(
    cx: &LiveCx,
    live: &mut LiveUi,
    folder_id: &str,
    collapsed: bool,
) -> Option<El> {
    let folder = live.folders.iter().find(|f| f.id == folder_id)?.clone();
    let status = live.status(folder_id).cloned();
    let hover_key = format!("header:{folder_id}");
    let hovered = live.hovered(&hover_key);
    let updating = status.as_ref().is_some_and(|s| {
        matches!(
            s.state,
            ria_state::live::FolderStatusState::Updating
                | ria_state::live::FolderStatusState::Initializing
        )
    });
    let tooltip = status_text(
        status.as_ref(),
        live.hidden(folder_id).len(),
        super::provider::now_ms(),
    );
    let theme = &cx.theme;

    let source = folder.sources.first().copied().unwrap_or_default();
    let facts = FolderFacts {
        color: live.color(folder_id),
        icon: folder.icon.clone(),
        site: super::provider::source_site(source).to_owned(),
        service_icon: folder.icon.clone().or_else(|| {
            (folder.sources.len() > 1 && folder.kind == ria_state::live::LiveFolderKind::Documents)
                .then(|| "doc.text".to_owned())
        }),
    };
    let icon = live_folder_icon(
        &FixtureFolder,
        theme,
        &FixtureImages,
        &FixtureLook::default(),
        &facts,
        !collapsed,
        true,
    );
    let title = folder_header_title(&folder.name, cx.tokens.group_title, []);

    let error_mark = status
        .as_ref()
        .and_then(|s| s.error.clone())
        .map(|error| error_mark::<S>(cx, folder_id, &error));
    let slot = right_slot::<S>(
        cx,
        live,
        folder_id,
        collapsed,
        updating,
        hovered && !updating,
        &tooltip,
    );

    let surface = RowSurface {
        fill: Color::TRANSPARENT,
        corner_radius: GROUP_INNER_RADIUS,
        ..RowSurface::default()
    };
    let glow = cx.look.selected_glow(theme);
    let body = sidebar_row(
        theme,
        &glow,
        &surface,
        [icon, title].into_iter().chain(error_mark).chain([slot]),
    );
    let press = live.press(&hover_key);
    let row_id = header_row_id(folder_id);
    let (id_press, id_menu) = (folder_id.to_owned(), folder_id.to_owned());
    let header = squish(body, Some(SquishKind::Row), &press)
        .key(format!("live-header-{folder_id}"))
        .role("button")
        .label(if collapsed {
            format!("Expand {}", folder.name)
        } else {
            format!("Collapse {}", folder.name)
        })
        .on_hover_change(move |_: &mut S, on, _: &mut rune::Tx| {
            with_live(|l| l.set_hovered(&hover_key, on))
        })
        .on_press(move |_: &mut S| {
            dismiss_hover();
            with_live(|l| l.set_collapsed(&id_press, !collapsed));
        })
        .on_secondary_press(move |_: &mut S, at: PointerPress, tx: &mut Tx| {
            dismiss_hover();
            open_folder_menu::<S>(&id_menu, at, tx);
        })
        .on_layout(move |_: &mut S, [x, y, w, h]| {
            with_card(|st| {
                st.store.register_row(
                    WINDOW,
                    &row_id,
                    anchor(x as f64, y as f64, w as f64, h as f64),
                )
            });
        });
    Some(header)
}

/// `openLiveFolderMenu` (`liveMenus.ts:84-141`) for the items that this port runs.
fn open_folder_menu<S: Host>(folder_id: &str, at: PointerPress, tx: &mut Tx) {
    let Some(menu) = with_live(|live| {
        let folder = live.folders.iter().find(|f| f.id == folder_id)?.clone();
        let status = live.status(folder_id).cloned();
        let hidden = live.hidden(folder_id).len();
        let updating = status
            .as_ref()
            .is_some_and(|s| s.state == ria_state::live::FolderStatusState::Updating);
        Some(
            PopupMenu::new()
                .item(
                    PopupItem::new(
                        "status",
                        status_text(status.as_ref(), hidden, super::provider::now_ms()),
                    )
                    .enabled(false),
                )
                .item(
                    PopupItem::new("refresh", "Refresh")
                        .symbol("arrow.clockwise")
                        .enabled(!updating),
                )
                .item(
                    PopupItem::new("read", "Mark All as Read")
                        .enabled(!live.unread(folder_id).is_empty()),
                )
                .separator()
                .item(
                    PopupItem::new("option:groupStacks", "Group Stacked Pull Requests")
                        .checked(folder.group_stacks),
                )
                .item(
                    PopupItem::new("option:showCompleted", "Show Completed")
                        .checked(folder.show_completed),
                )
                .separator()
                .item(PopupItem::new("settings", "Live Folder Settings…").symbol("gearshape")),
        )
    }) else {
        return;
    };
    let id = folder_id.to_owned();
    tx.popup_menu(menu, at, move |s: &mut S, picked, tx| {
        let Some(picked) = picked else { return };
        if picked == "settings" {
            s.ui_mut().open(Route::SettingsAutomations);
            return;
        }
        with_live(|live| {
            match picked {
                "refresh" => live.refresh(),
                "read" => live.unread.clear(),
                "option:groupStacks" | "option:showCompleted" => {
                    if let Some(f) = live.folders.iter_mut().find(|f| f.id == id) {
                        if picked == "option:groupStacks" {
                            f.group_stacks = !f.group_stacks;
                        } else {
                            f.show_completed = !f.show_completed;
                        }
                    }
                }
                _ => {}
            }
            super::schedule(live, tx);
        });
    });
}
