// Ported from ardia apps/browser/src/components/sidebar/PageRows.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The rows of a sidebar page (`PageRows.tsx`), from top to bottom: the incognito badge, the pinned tiles, the
//! pinned section, the clear divider, the list, the New Tab row and the clean-up card. `view` is the screen of
//! `Route::SidebarTabList`: the page of the placeholder in a column of the sidebar width.
//!
//! Changes from Ardia:
//! - The page reads the list placeholder ([`super::model`]) over the rows store of the window; the sidebar frame
//!   embeds the page later.
//! - The viewport is the laid-out size of the scroll view of the last frame (`cx.layout_size`); the visible band
//!   starts at the top of the list, as the page does not read its scroll offset yet.
//! - The dock and the lazy mount run in the layout handler of the content: a change of its height is the change
//!   of the free space under the list that Ardia reads from the filler.
//! - [`poll`] is for the poll of the owner: it asks for a view each 5 seconds while a meeting runs, and each
//!   60 seconds while the clean-up card can show.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Instant;

use rune::{Cx, El, ScrollSpec, col, el, row, text};

use super::clear_divider::{DividerParts, clear_divider, sidebar_menu};
use super::group_block::{ListCx, group_menu, sidebar_entry};
use super::model::{
    self, INCOGNITO_PROFILE, ListClock, ListEntry, ListFixture, ListStore, Page, SystemClock,
    entries_height, entry_height, is_kept,
};
use super::motion::plan;
use super::page_layout::{
    DOCK_SHARE, PageLayoutInput, ROWS_PER_FRAME, clearly_overflows, docked_after, page_layout,
    row_pitch,
};
use super::settle::with_overscan;
use super::upsell::clean_up_upsell;
use crate::host::Host;
use crate::live::fixture::live_fixture;
use crate::live::tokens::live_colors;
use crate::sidebar::drag::pin_zone::pin_grid_height;
use crate::sidebar::kit::placeholder::FixtureImages;
use crate::sidebar::kit::row_look::SidebarRowLook;
use crate::sidebar::kit::scroll_edge::SCROLL_EDGE;
use crate::sidebar::kit::tokens::{SidebarTokens, sidebar_tokens, tab_row};
use crate::sidebar::live::LiveCx;
use crate::sidebar::live::provider::with_live;
use crate::sidebar::pinned::pinned_grid::{pinned_grid, tile_actions};
use crate::sidebar::pinned::placeholder::{self as pinned, PinnedSettings};
use crate::sidebar::rows::fold::{FoldMember, fold};
use crate::sidebar::rows::new_tab_row::new_tab_row;
use crate::sidebar::rows::placeholder::FIXTURE_WINDOW;
use crate::sidebar::rows::{ROUTE_WIDTH, RowCx};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, WeightName, font, weight};
use crate::ui::theme::tokens::space;
use crate::ui::theme::{RadiusName, Theme, layout, radius, use_theme};

/// The key of the scroll view, whose height is the viewport.
const VIEWPORT: &str = "tab-list-viewport";
/// `INCOGNITO_ICON` (`components/tp/IncognitoHeading.tsx:7`).
const INCOGNITO_ICON: &str = "eyeglasses";
/// `DOCKED_TILES_GAP`: the scroll edge under docked tiles.
pub const DOCKED_TILES_GAP: f32 = SCROLL_EDGE.gap + SCROLL_EDGE.line + SCROLL_EDGE.inset;
/// The countdown reads the clock each 5 seconds (`MeetingCountdown.tsx:15`).
const COUNTDOWN_MS: f64 = 5_000.0;
/// The clean-up card checks its count each minute (`CleanUpUpsell.tsx:38`).
const RECHECK_MS: f64 = 60_000.0;

/// The screen of `Route::SidebarTabList`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let rows = &state.ui().rows;
    let fixture = model::fixture();
    let page = Page {
        fixture: &fixture,
        rows,
    };
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let look = SidebarRowLook {
        quiet: rows.quiet,
        ..SidebarRowLook::default()
    };
    with_live(|live| live.advance(Instant::now()));
    let viewport = cx.layout_size(VIEWPORT).map(|[_, h]| h);
    let lcx = ListCx {
        live: LiveCx {
            theme: theme.clone(),
            tokens,
            colors: live_colors(),
            look: look.clone(),
            rows: RowCx {
                window_id: FIXTURE_WINDOW,
                theme: theme.clone(),
                tokens,
                look,
                source: rows,
                flags: rows,
                ui: rows,
                images: &FixtureImages,
                width: ROUTE_WIDTH,
            },
        },
        page: &page,
        now: SystemClock.now_ms(),
        // A page that has not been laid out yet is off screen: nothing moves on its first frame.
        animated: viewport.is_some(),
        band: viewport.map(|h| with_overscan(0.0, h)),
        // shortcut: the page has no drag provider until the sidebar frame owns one; then it passes `useDropInto`.
        drop_into: None,
    };
    let settings = page.settings();
    let incognito = fixture.profile == INCOGNITO_PROFILE;
    let inset = layout::SIDEBAR_INSET;
    let (docked_grid, scrolled_grid) = tiles::<S>(&theme, ROUTE_WIDTH - inset * 2.0, viewport);
    let under_docked_tiles = docked_grid.is_some();

    let pinned_section = pinned_section::<S>(&lcx, fixture.pinned_collapsed);
    let lifted = under_docked_tiles && pinned_section.is_none() && !incognito;
    let divider = clear_divider::<S>(
        &fixture,
        DividerParts {
            lift: if lifted { DOCKED_TILES_GAP } else { 0.0 },
            clear: settings.show_clear_button && !page.tabs().is_empty(),
            tidy: settings.tidy_tabs,
            pinned: pinned_section.as_ref().map(|_| fixture.pinned_collapsed),
        },
    );

    let entries = page.entries(&fixture.profile);
    let total = entries.len();
    let first_paint = viewport.map_or(ROWS_PER_FRAME, |h| (h / row_pitch()).ceil() as usize + 1);
    let mounted = fixture.mounted.max(first_paint).min(total);
    let keys: Vec<String> = entries[..mounted].iter().map(ListEntry::key).collect();
    let by_key: HashMap<&str, &ListEntry> = keys.iter().map(String::as_str).zip(&entries).collect();
    let motion = plan(
        "list",
        &keys,
        |k| by_key.get(k).map_or(0.0, |e| entry_height(&page, e)),
        lcx.now,
        lcx.band,
        lcx.animated,
    );
    let pending = entries_height(&page, &entries[mounted..]);
    let list = col()
        .key("tab-list")
        .w_full()
        .gap(layout::row_gap())
        .pb(pending)
        .children(
            entries[..mounted]
                .iter()
                .zip(&keys)
                .map(|(e, k)| motion.slot(k, sidebar_entry::<S>(&lcx, e))),
        );

    let new_tab = new_tab_row::<S>(&lcx.live.rows, rows);
    let top = settings.new_tab_at_top;
    let (top_tab, bottom_tab, docked_tab) = match (top, fixture.docked) {
        (true, _) => (Some(new_tab), None, None),
        (false, false) => (None, Some(motion.tail("new-tab", new_tab)), None),
        (false, true) => (None, None, Some(new_tab.mt(page_layout_pad()))),
    };
    let card = clean_up_upsell::<S>(&theme, &tokens, &fixture).map(|c| motion.tail("clean-up", c));

    let content_rows = total + usize::from(bottom_tab.is_some());
    let height = viewport;
    let content = col()
        .key("tab-list-content")
        .w_full()
        .children(scrolled_grid)
        .children(pinned_section)
        .child(divider)
        .children(top_tab)
        .child(list)
        .children(bottom_tab)
        .children(card)
        .on_layout(move |_: &mut S, [_, _, _, h]| {
            if let Some(viewport) = height {
                model::update(|f| apply_layout(f, viewport, h, mounted, total, content_rows));
            }
        });
    let scroller = el()
        .key(VIEWPORT)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content);

    el().key("sidebar-tab-list").w_full().h_full().child(
        col()
            .w(ROUTE_WIDTH)
            .h_full()
            .px(inset)
            .pt(space::M)
            .children(incognito_badge(
                &theme,
                &tokens,
                settings.address_bar_in_sidebar && incognito,
            ))
            .children(docked_grid)
            .child(scroller)
            .children(docked_tab)
            .children(sidebar_menu::<S>(&fixture))
            .children(group_menu::<S>(&fixture)),
    )
}

/// The pinned grid, docked above the scroll view or scrolled with the list (`pageLayout`).
fn tiles<S: Host>(theme: &Theme, inner: f32, viewport: Option<f32>) -> (Option<El>, Option<El>) {
    let tiles = pinned::fixture();
    let balanced = tiles.balanced_top_apps();
    let grid_height = |n: usize| pin_grid_height(n, inner, layout::pinned_height(), balanced);
    let tile_count = model::sample_pinned().len();
    let dock = page_layout(PageLayoutInput {
        tiles: tile_count,
        previewed: tile_count,
        dock_room: viewport.map_or(f32::INFINITY, |h| h * DOCK_SHARE),
        grid_height: &grid_height,
        dragging: false,
        fixed_before_drag: true,
    });
    let grid = pinned_grid::<S>(
        theme,
        &FixtureImages,
        &tiles,
        tile_actions::<S>(),
        inner,
        false,
        false,
    );
    if dock.dock_fixed {
        (grid, None)
    } else {
        (None, grid)
    }
}

/// A layout of the content of `h` points in a viewport: mount the next rows, then guess the dock once and follow
/// the free space under the list after that.
fn apply_layout(
    f: &mut ListFixture,
    viewport: f32,
    h: f32,
    mounted: usize,
    total: usize,
    content_rows: usize,
) {
    f.viewport = viewport;
    f.mounted = if mounted < total {
        mounted + ROWS_PER_FRAME
    } else {
        mounted
    };
    if !f.dock_guessed {
        f.dock_guessed = true;
        f.docked = clearly_overflows(content_rows, viewport);
    } else {
        f.docked = docked_after(f.docked, viewport - h, 0.0);
    }
}

/// The pad above a docked New Tab row (`DOCKED_ROW_PAD`).
fn page_layout_pad() -> f32 {
    super::page_layout::DOCKED_ROW_PAD
}

/// The pinned section (`PageRows.tsx:70-105`): its rows fold, a selected row stays while it is folded, and its gap
/// closes when it folds with no row kept.
fn pinned_section<S: Host>(cx: &ListCx, collapsed: bool) -> Option<El> {
    let entries = cx.page.pinned_rows();
    if entries.is_empty() {
        return None;
    }
    let flags = cx.live.rows.flags;
    let members: Vec<FoldMember> = entries
        .iter()
        .map(|e| FoldMember {
            key: format!("pinned-{}", e.key()),
            node: sidebar_entry::<S>(cx, e),
            ghost: false,
            kept: is_kept(e, &[], flags),
        })
        .collect();
    let kept = members.iter().any(|m| m.kept);
    let gap = if collapsed && !kept {
        0.0
    } else {
        layout::row_gap()
    };
    Some(
        fold(
            "pinned-section",
            collapsed,
            members,
            layout::row_height(),
            None,
        )
        .key("pinned-section")
        .mb(gap),
    )
}

/// `IncognitoBadge` (`PageRows.tsx:153-164`): shown only while the address bar sits in the sidebar.
fn incognito_badge(theme: &Theme, tokens: &SidebarTokens, shown: bool) -> Option<El> {
    if !shown {
        return None;
    }
    let mut style = font(TypeSize::Small);
    style.weight = weight(WeightName::Semibold);
    Some(
        row()
            .key("incognito-badge")
            .h(30.0)
            .mb(space::S)
            .px(tab_row::CONTENT_LEFT)
            .gap(space::M)
            .items_center()
            .radius(radius(RadiusName::Tile))
            .fill(tokens.incognito_badge)
            .child(el().size(18.0, 16.0).center().child(symbol(
                INCOGNITO_ICON,
                13.0,
                WeightName::Semibold,
                theme.text_primary,
            )))
            .child(text("Incognito").font(style).color(theme.text_primary)),
    )
}

thread_local! {
    static POLLED: Cell<(i64, i64)> = const { Cell::new((0, 0)) };
}

/// The poll of the page, for the poll of the owner with its clock in milliseconds: true when the page wants a
/// view, each 5 seconds while a meeting runs (`MeetingCountdown.tsx:15`) and each minute while the clean-up card
/// can show (`CleanUpUpsell.tsx:38`).
pub fn poll(now_ms: f64) -> bool {
    let meeting = live_fixture()
        .meeting_groups
        .iter()
        .any(|m| m.ended_at.is_none() && m.end.is_some());
    let fixture = model::fixture();
    let offer =
        !fixture.declined && fixture.settings.suggest_clean_up && !fixture.settings.daily_clean_up;
    let at = (
        if meeting {
            (now_ms / COUNTDOWN_MS).floor() as i64
        } else {
            0
        },
        if offer {
            (now_ms / RECHECK_MS).floor() as i64
        } else {
            0
        },
    );
    POLLED.with(|p| p.replace(at)) != at
}
