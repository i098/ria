// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover card (`HoverCard`, `HoverContent` and `Card` of `HoverCard.tsx:37-80`): the frame of the card, the
//! orphan check, the choice of the content and the fade host.
//!
//! Changes from Ardia:
//! - The hover store, the fade and the placeholder stores live in one [`CardState`] of the module, because a
//!   Rune handler gets the host state only. The query of the group panel lives in `Ui::hover_card`, because a
//!   Rune field binds to the host state.
//! - Ardia's timers are `setTimeout`. Here each handler asks Rune to wake at the next due time
//!   ([`Tx::wake_after`]), and [`poll`] runs the timers that are due. A host calls [`poll`] from its poll hook.
//! - The route draws a sidebar-width panel of placeholder rows, one per [`CardKind`], with the card of the first
//!   row open. Resting on a row opens its card through the hover store.
//! - A live item, a playing tab and a calendar tab show the tab card, because their surfaces are not in this
//!   module (`HoverContent`, `HoverCard.tsx:64-71`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_state::sidebar::{Hover, HoverKind, Target, TargetKind};
use rune::{Cx, El, TextEdit, Tx, col, el};

use super::group_panel::{self, HandBack, PanelState};
use super::placeholder::{
    CardFacts, CardFixture, CardKind, CardWindow, FolderPeek, GroupRows, ROW_HEIGHT, ROW_INSET,
    ROWS_TOP, SEED_NOW, WINDOW, fixture_card, fixture_hover_at,
};
use super::tab_card;
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::sidebar::kit::hover::{
    HOVER_CARD_FADE_MS, HOVER_CARD_PAD, HoverCardBox, HoverCardFrame, HoverCardMotion, HoverStore,
    Point, Rect, RowHover, RowPointer, card_target_for, hover_card_origin, hover_card_shell,
    sidebar_edge_of,
};
use crate::sidebar::kit::labels::section_label;
use crate::sidebar::kit::placeholder::{FaviconRequest, HoverFeed, IconImages, RowAnchors, anchor};
use crate::sidebar::kit::row::{sidebar_list_row, sidebar_row_label};
use crate::ui::floating::hover_card;
use crate::ui::theme::look::WeightName;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `WIDTH` (`HoverCard.tsx:37`).
pub const WIDTH: f32 = 264.0;
/// The window of the route when the host has not laid it out yet.
const FALLBACK_WINDOW: [f32; 2] = [1200.0, 800.0];
const HOST_KEY: &str = "hover-card-host";

/// The part of the card that lives in the host state: the query of the group panel.
#[derive(Clone, Debug, Default)]
pub struct CardUi {
    pub query: TextEdit,
}

/// The stores that the card reads, the hover store and the fade of the card.
pub struct CardState {
    pub store: HoverStore,
    pub motion: HoverCardMotion,
    pub fixture: CardFixture,
    pub panel: PanelState,
    /// The group that the query of the panel belongs to.
    query_group: Option<String>,
    /// The query that the hold of the panel last saw (`onChangeText`).
    seen_query: String,
    rows: Vec<RowHover>,
    /// The fade that runs and when it ends.
    fade_end: Option<(u64, Instant)>,
    /// The last point of the pointer in the window.
    pointer: Option<Point>,
    window: [f32; 2],
    seeded: Instant,
}

impl CardState {
    /// The fixture with the card of `kind` open at once, on the row of that kind.
    pub fn seeded(kind: CardKind) -> CardState {
        let index = CardKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        let (x, y) = row_origin(index);
        let target = kind.target();
        let store = fixture_hover_at(&target, x, y);
        let mut motion = HoverCardMotion::default();
        motion.set_target(Some(target));
        motion.fade_ended(motion.fade());
        CardState {
            store,
            motion,
            fixture: fixture_card(kind),
            panel: PanelState::default(),
            query_group: None,
            seen_query: String::new(),
            rows: CardKind::ALL
                .iter()
                .map(|_| RowHover::new(WINDOW))
                .collect(),
            fade_end: None,
            pointer: None,
            window: FALLBACK_WINDOW,
            seeded: Instant::now(),
        }
    }

    /// `now` for the relative times: the seed time, stepped every [`group_panel::NOW_TICK_MS`].
    pub fn now_ms(&self) -> f64 {
        let ms = self.seeded.elapsed().as_millis() as f64;
        SEED_NOW + (ms / group_panel::NOW_TICK_MS).floor() * group_panel::NOW_TICK_MS
    }

    /// Runs the timers of the hover store and the end of the fade that are due.
    fn advance(&mut self) {
        let now = Instant::now();
        self.store.at(now);
        if self.store.due().is_some_and(|due| due <= now) {
            self.store.run_due(now);
        }
        if let Some((fade, end)) = self.fade_end
            && end <= now
        {
            self.motion.fade_ended(fade);
            self.fade_end = None;
        }
        self.settle();
    }

    /// The target of the card after the orphan check, given to the fade (`HoverCard.tsx:40-48`). An orphaned or
    /// switched-off hover is dismissed at once.
    fn settle(&mut self) {
        let hover = self.store.hover().filter(|h| h.window_id == WINDOW);
        if let Some(h) = &hover
            && (hover_orphaned(&self.fixture, h) || switched_off(&self.fixture, h))
        {
            self.store.dismiss_hover();
        }
        let target = self
            .store
            .hover()
            .filter(|h| h.window_id == WINDOW)
            .map(|h| target_of(&h));
        let before = self.motion.fade();
        self.motion.set_target(target);
        if self.motion.fade() != before {
            let end = Instant::now() + Duration::from_millis(HOVER_CARD_FADE_MS as u64);
            self.fade_end = Some((self.motion.fade(), end));
        }
    }

    /// When the module next needs [`poll`]: a timer of the store, the end of a fade, or the next tick of the
    /// relative times while a group panel shows.
    fn next_wake(&self) -> Option<Instant> {
        let tick = self
            .motion
            .drawn()
            .filter(|t| t.kind == TargetKind::Group)
            .map(|_| {
                let ms = self.seeded.elapsed().as_millis() as f64;
                let next =
                    ((ms / group_panel::NOW_TICK_MS).floor() + 1.0) * group_panel::NOW_TICK_MS;
                self.seeded + Duration::from_millis(next as u64)
            });
        [self.store.due(), self.fade_end.map(|(_, end)| end), tick]
            .into_iter()
            .flatten()
            .min()
    }
}

thread_local! {
    static STATE: RefCell<CardState> = RefCell::new(CardState::seeded(CardKind::Tab));
}

/// Runs `f` on the state of the module.
pub fn with_state<R>(f: impl FnOnce(&mut CardState) -> R) -> R {
    STATE.with(|cell| f(&mut cell.borrow_mut()))
}

/// Opens the card of `kind` at once, on fresh placeholder data.
pub fn show_scene(kind: CardKind) {
    with_state(|st| *st = CardState::seeded(kind));
}

/// The poll hook of the module: runs the due timers, then brings the host state in line. True when the card
/// changed.
pub fn poll<S: Host>(s: &mut S, tx: &mut Tx) -> bool {
    let before = with_state(|st| (st.store.hover(), st.motion.fade(), st.now_ms()));
    with_state(CardState::advance);
    sync(s);
    schedule(tx);
    with_state(|st| (st.store.hover(), st.motion.fade(), st.now_ms())) != before
}

/// Asks Rune to wake the poll hook at the next due time.
fn schedule(tx: &mut Tx) {
    if let Some(at) = with_state(|st| st.next_wake()) {
        tx.wake_after(at.saturating_duration_since(Instant::now()));
    }
}

/// Brings the host state in line with the card: the panel lets the focus go when its group is no longer the
/// hover (`GroupPanel.tsx:94-97`), and a new group panel starts with an empty query.
pub fn sync<S: Host>(s: &mut S) {
    let (group, released) = with_state(|st| {
        st.settle();
        let group = st
            .motion
            .drawn()
            .filter(|t| t.kind == TargetKind::Group)
            .map(|t| t.id.clone());
        let live = group
            .as_deref()
            .is_some_and(|g| group_panel::live_in(&st.store, g));
        let released = st.panel.focused && !live;
        if released {
            group_panel::hand_back(st, HandBack::Origin);
        }
        if st.query_group != group {
            st.query_group = group.clone();
            st.panel = PanelState::default();
            st.seen_query.clear();
            return (group, true);
        }
        (group, released)
    });
    let query = &mut s.ui_mut().hover_card.query;
    if released {
        query.focused = false;
    }
    if group.is_none() && !query.text.is_empty() {
        query.replace_text("");
    }
}

/// Runs a handler on the state, then the due timers, the host sync and the next wake.
pub(super) fn act<S: Host>(s: &mut S, tx: &mut Tx, f: impl FnOnce(&mut CardState)) {
    with_state(|st| {
        st.store.at(Instant::now());
        f(st);
    });
    with_state(CardState::advance);
    sync(s);
    schedule(tx);
}

/// `useHoverOrphaned` (`state/sidebar/hooks.ts:93-97`): the tab, the group or the folder of the hover is gone.
pub fn hover_orphaned(facts: &(impl CardFacts + GroupRows + FolderPeek), hover: &Hover) -> bool {
    match hover.kind {
        HoverKind::Tab => facts.tab(&hover.id).is_none(),
        HoverKind::Group => !facts.group_exists(&hover.id),
        HoverKind::Folder => !facts.folder_exists(&hover.window_id, &hover.id),
        HoverKind::Live => false,
    }
}

/// `switchedOff` (`HoverCard.tsx:41`): the hover cards are off and the target opens no card
/// (`useCardTarget`, `hoverController.ts:33-42`).
pub fn switched_off(window: &impl CardWindow, hover: &Hover) -> bool {
    let target = target_of(hover);
    let player = target.kind == TargetKind::Tab && window.media_controls(&target.id);
    card_target_for(Some(target), window.hover_cards(), player).is_none()
}

/// The target of a hover.
pub fn target_of(hover: &Hover) -> Target {
    Target {
        kind: match hover.kind {
            HoverKind::Tab => TargetKind::Tab,
            HoverKind::Folder => TargetKind::Folder,
            HoverKind::Live => TargetKind::Live,
            HoverKind::Group => TargetKind::Group,
        },
        id: hover.id.clone(),
    }
}

/// What the card shows (`HoverContent`, `HoverCard.tsx:64-71`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Tab(String),
    Folder(String),
    Group(String),
}

/// `HoverContent` (`HoverCard.tsx:64-71`) without the live item, the player and the calendar: those show the
/// tab card.
pub fn content_for(target: &Target) -> Content {
    match target.kind {
        TargetKind::Folder => Content::Folder(target.id.clone()),
        TargetKind::Group => Content::Group(target.id.clone()),
        TargetKind::Tab | TargetKind::Live => Content::Tab(target.id.clone()),
    }
}

/// The frame of the card in the window (`HoverCard.tsx:51-53`).
pub fn card_frame(window: &impl CardWindow, window_width: f32) -> HoverCardFrame {
    let side = window.sidebar_side();
    HoverCardFrame {
        side,
        window_width,
        sidebar_edge: sidebar_edge_of(
            side,
            window_width,
            window.sidebar_width(),
            window.peek_span(),
        ),
    }
}

/// The favicons of the card, from the placeholder favicon source.
pub struct Favicons(Rc<PlaceholderFavicons>);

impl Favicons {
    pub fn themed(dark: bool) -> Favicons {
        Favicons(PlaceholderFavicons::themed(dark))
    }
}

impl IconImages for Favicons {
    fn favicon(&self, request: FaviconRequest<'_>) -> El {
        favicon(
            &*self.0,
            &FaviconProps {
                url: request.url.to_owned(),
                favicon: request.favicon.map(str::to_owned),
                size: request.size,
                profile_id: request.profile_id.map(str::to_owned),
                direct: request.direct,
                opacity: request.opacity,
                fallback_color: request.fallback_color,
            },
        )
    }
}

/// `cardHoverProps` (`hoverController.ts:27-31`) on `body`: the store learns when the pointer is on the card and
/// where the card is. `entered` runs after the store learned an enter.
pub fn card_pointer<S: Host>(body: El, entered: impl Fn(&mut S) + 'static) -> El {
    body.on_hover_change(move |s: &mut S, inside, tx: &mut Tx| {
        act(s, tx, |st| {
            if inside {
                st.store.card_entered();
            } else {
                st.store.card_left();
            }
        });
        if inside {
            entered(s);
        }
    })
    .on_layout(|_: &mut S, [x, y, width, height]: [f32; 4]| {
        with_state(|st| {
            st.store.card_laid_out(Rect {
                x,
                y,
                width,
                height,
            })
        });
    })
}

/// `Card` (`HoverCard.tsx:73-80`): the floating kit's hover card, 264 wide at the 10-point pad, at its origin.
pub fn card<S: Host>(at: HoverCardBox, children: impl IntoIterator<Item = El>) -> El {
    let (left, top, right) = pin_of(at);
    card_pointer::<S>(
        hover_card(WIDTH, Some(HOVER_CARD_PAD)).child(col().children(children)),
        |_| {},
    )
    .pin(left, Some(top), right, None)
}

/// The insets of a card box.
pub fn pin_of(at: HoverCardBox) -> (Option<f32>, f32, Option<f32>) {
    match at {
        HoverCardBox::Left { left, top } => (Some(left), top, None),
        HoverCardBox::Right { right, top } => (None, top, Some(right)),
    }
}

/// The top left of placeholder row `index` in the window.
fn row_origin(index: usize) -> (f32, f32) {
    (ROW_INSET, ROWS_TOP + ROW_HEIGHT * index as f32)
}

/// A placeholder row of the sidebar panel: resting on it opens the card of its kind, and a press dismisses the
/// card (`hover.ts:181-187`).
fn placeholder_row<S: Host>(st: &mut CardState, index: usize, kind: CardKind) -> El {
    let theme = use_theme();
    let (x, y) = row_origin(index);
    let width = st.fixture.sidebar_width - ROW_INSET * 2.0;
    let target = kind.target();
    st.store.register_row(
        WINDOW,
        &target.id,
        anchor(x as f64, y as f64, width as f64, ROW_HEIGHT as f64),
    );
    let label = sidebar_row_label(
        kind.title(),
        theme.text_tab,
        WeightName::Regular,
        false,
        false,
    );
    sidebar_list_row(ROW_HEIGHT, None, space::XS, [label])
        .w(width)
        .hover(theme.row_hover)
        .key(format!("hover-card-row-{index}"))
        .on_hover_change(move |s: &mut S, inside, tx: &mut Tx| {
            let target = target.clone();
            act(s, tx, |st| {
                let height = st.window[1];
                let row = st.rows[index].clone();
                if inside {
                    let player = st.fixture.media_controls(&target.id);
                    let pointer = RowPointer {
                        window_id: WINDOW.into(),
                        target: Some(target),
                        on_current_page: true,
                        away: false,
                        player,
                        // The store measures from the bottom of the hover space, as a screen point does.
                        at: st.pointer.map(|p| Point {
                            x: p.x,
                            y: height - p.y,
                        }),
                    };
                    row.enter(&mut st.store, &pointer);
                } else {
                    row.leave(&mut st.store);
                }
            });
        })
        .on_press_tx(move |s: &mut S, tx: &mut Tx| act(s, tx, |st| st.store.dismiss_hover()))
}

/// The screen of `Route::SidebarHoverCard`: a sidebar-width panel of placeholder rows, and the card in a
/// full-window host over it (`HoverCard.tsx:55-61`).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let window = cx
        .layout(HOST_KEY)
        .map_or(FALLBACK_WINDOW, |[_, _, w, h]| [w, h]);
    with_state(|st| {
        st.window = window;
        st.store.set_hover_space(WINDOW, window[1]);
        note_field(st, &state.ui().hover_card.query);
        st.advance();
        let mut panel = col()
            .w(st.fixture.sidebar_width)
            .h_full()
            .pt(ROWS_TOP - 30.0)
            .px(ROW_INSET)
            .fill(theme.panel)
            .child(section_label(
                &theme,
                "Hover cards",
                space::XS,
                0.0,
                space::M,
                None,
            ));
        for (index, kind) in CardKind::ALL.into_iter().enumerate() {
            panel = panel.child(placeholder_row::<S>(st, index, kind));
        }
        let mut host = el()
            .key(HOST_KEY)
            .w_full()
            .h_full()
            .on_pointer_move(|_: &mut S, p| {
                with_state(|st| st.pointer = Some(Point { x: p.x, y: p.y }));
            })
            .child(panel);
        if let Some(body) = content(state, st, window) {
            host = host.child(
                el().key("hover-card-overlay")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .child(hover_card_shell(&st.motion, body)),
            );
        }
        host
    })
}

/// Notes the field of the panel: a change of its query holds or frees the card, and a lost focus is a blur.
fn note_field(st: &mut CardState, query: &TextEdit) {
    if query.focused {
        st.panel.saw_focus = true;
    } else if st.panel.saw_focus {
        group_panel::field_blurred(st);
    }
    let text = query.text.trim();
    if text != st.seen_query {
        st.seen_query = text.to_owned();
        group_panel::query_changed(st, text);
    }
}

/// The content of the card that the fade draws (`HoverContent`, `HoverCard.tsx:64-71`).
fn content<S: Host>(state: &S, st: &CardState, window: [f32; 2]) -> Option<El> {
    let target = st.motion.drawn()?.clone();
    let hover = st.store.hover().filter(|h| h.id == target.id);
    // A card that fades out keeps the anchor that it opened at.
    let anchor = hover
        .map(|h| h.anchor)
        .or_else(|| st.store.measure_row(WINDOW, &target.id))?;
    let at = hover_card_origin(&anchor, card_frame(&st.fixture, window[0]));
    match content_for(&target) {
        Content::Tab(id) => tab_card::tab_card::<S>(&st.fixture, &id, at),
        Content::Folder(id) => tab_card::folder_peek::<S>(&st.fixture, &id, at),
        Content::Group(id) => group_panel::group_panel(state, st, &id, at, window[1], st.now_ms()),
    }
}
