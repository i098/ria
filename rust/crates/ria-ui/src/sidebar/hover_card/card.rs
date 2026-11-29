// Ported from ardia apps/browser/src/components/sidebar/HoverCard.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The state of the card and its frame (`HoverCard.tsx:37-80`): the orphan check, the choice of the
//! content, the fade host and [`super::view`], which draws the route.
//!
//! Changes from Ardia:
//! - The hover store, the fade, the state of the group panel and the placeholder stores live in one
//!   [`CardState`] of the module, because a Rune handler gets the host state only. The query of the group panel
//!   lives in `Ui::hover_card`, because a Rune field binds to the host state.
//! - This file reads no other file of the module: [`super::group_panel`] reads [`PanelState`] and [`hand_back`]
//!   here.
//! - Ardia's timers are `setTimeout`. Here each handler asks Rune to wake at the next due time
//!   ([`Tx::wake_after`]), and [`poll`] runs the timers that are due. A host calls [`poll`] from its poll hook.
//! - A live item, a playing tab and a calendar tab show the tab card, because their surfaces are not in this
//!   module (`HoverContent`, `HoverCard.tsx:64-71`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_state::sidebar::{Hover, HoverKind, Target, TargetKind};
use rune::{El, TextEdit, Tx, col};

use super::placeholder::{
    CardFacts, CardFixture, CardKind, CardWindow, FolderPeek, GroupPanelKeys, GroupRows,
    ROW_HEIGHT, ROW_INSET, ROWS_TOP, SEED_NOW, SavedResponder, WINDOW, fixture_card,
    fixture_hover_at,
};
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::favicon::source::PlaceholderFavicons;
use crate::host::Host;
use crate::sidebar::kit::hover::{
    HOVER_CARD_FADE_MS, HOVER_CARD_PAD, HoverCardBox, HoverCardFrame, HoverCardMotion, HoverStore,
    Point, Rect, RowHover, card_target_for, sidebar_edge_of,
};
use crate::sidebar::kit::placeholder::{FaviconRequest, HoverFeed, IconImages};
use crate::ui::floating::hover_card;

/// `WIDTH` (`HoverCard.tsx:37`).
pub const WIDTH: f32 = 264.0;
/// The window of the route when the host has not laid it out yet.
pub(super) const FALLBACK_WINDOW: [f32; 2] = [1200.0, 800.0];
pub(super) const HOST_KEY: &str = "hover-card-host";
/// `NOW_TICK_MS` (`GroupPanel.tsx:26`): the step of the relative times of the group rows while a panel shows.
pub const NOW_TICK_MS: f64 = 30_000.0;

/// The part of the card that lives in the host state: the query of the group panel.
#[derive(Clone, Debug, Default)]
pub struct CardUi {
    pub query: TextEdit,
}

/// The state of the group panel that Ardia keeps in refs and in React state (`GroupPanel.tsx:48-55`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelState {
    pub selected: usize,
    /// The query that `selected` belongs to: a new query selects row 0 again.
    pub selected_query: String,
    /// `offset`: the scroll offset of the list.
    pub offset: f32,
    /// `focused`: the panel took the keyboard focus.
    pub focused: bool,
    /// `origin`: the key responder saved when it took the focus.
    pub origin: Option<SavedResponder>,
    /// The field had the focus in the last change, so losing it is a blur.
    pub saw_focus: bool,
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
    pub(super) seen_query: String,
    pub(super) rows: Vec<RowHover>,
    /// The fade that runs and when it ends.
    fade_end: Option<(u64, Instant)>,
    /// The last point of the pointer in the window.
    pub(super) pointer: Option<Point>,
    pub(super) window: [f32; 2],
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

    /// `now` for the relative times: the seed time, stepped every [`NOW_TICK_MS`].
    pub fn now_ms(&self) -> f64 {
        let ms = self.seeded.elapsed().as_millis() as f64;
        SEED_NOW + (ms / NOW_TICK_MS).floor() * NOW_TICK_MS
    }

    /// Runs the timers of the hover store and the end of the fade that are due.
    pub(super) fn advance(&mut self) {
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
                let next = ((ms / NOW_TICK_MS).floor() + 1.0) * NOW_TICK_MS;
                self.seeded + Duration::from_millis(next as u64)
            });
        [self.store.due(), self.fade_end.map(|(_, end)| end), tick]
            .into_iter()
            .flatten()
            .min()
    }

    /// `live` (`GroupPanel.tsx:47`): the hover is on this group of the window.
    pub fn store_live(&self, group: &str) -> bool {
        live_in(&self.store, group)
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
        let live = group.as_deref().is_some_and(|g| live_in(&st.store, g));
        let released = st.panel.focused && !live;
        if released {
            hand_back(st, HandBack::Origin);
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

/// Where the focus goes when the panel lets it go (`handBack`, `GroupPanel.tsx:73-86`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandBack {
    Origin,
    Page,
}

/// `handBack` (`GroupPanel.tsx:73-86`): release the hold, then restore the saved responder, or hand the focus to
/// the page after a choice or when nothing was saved or the restore failed.
pub fn hand_back(st: &mut CardState, to: HandBack) {
    if !st.panel.focused {
        return;
    }
    st.panel.focused = false;
    st.panel.saw_focus = false;
    st.store.hold_hover(false);
    let from = st.panel.origin.take();
    match (to, from) {
        (HandBack::Origin, Some(from)) => {
            if !st.fixture.restore_key_responder(from) {
                st.fixture.return_focus_to_page(WINDOW);
            }
        }
        (_, from) => {
            if let Some(from) = from {
                st.fixture.discard_key_responder(from);
            }
            st.fixture.return_focus_to_page(WINDOW);
        }
    }
}

/// The hover of `store` is on `group` in the window of the route.
fn live_in(store: &HoverStore, group: &str) -> bool {
    store
        .hover()
        .is_some_and(|h| h.kind == HoverKind::Group && h.id == group && h.window_id == WINDOW)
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
pub(super) fn row_origin(index: usize) -> (f32, f32) {
    (ROW_INSET, ROWS_TOP + ROW_HEIGHT * index as f32)
}
