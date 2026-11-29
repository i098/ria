// Ported from ardia apps/browser/src/components/sidebar/hoverController.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The hover of the sidebar: the store that shows a card after a delay and keeps it while the pointer aims at
//! it (`state/sidebar/hover.ts`), the hover cell of a row (`hoverController.ts`), the fade of a card
//! (`hoverMotion.ts`), and the place of a card (`hoverPlacement.ts`, `state/sidebar/hoverAim.ts`,
//! `state/sidebar/cardTarget.ts`).
//!
//! Changes from Ardia:
//! - Ardia's store is one module scope with `setTimeout`. [`HoverStore`] is a value. Its timers are due times,
//!   and [`HoverStore::run_due`] runs the ones that are due. The owner of the store gives it the time.
//! - `hoverHeld` (`app/transientUi`), the sliding of the sidebar (`state/windows/dockMotion`), the anchors of
//!   the rows (`sidebarUi`) and the hover menu setting are inputs that the owner gives the store, until those
//!   stores have a port. The facts of the player come from the row ([`RowPointer::player`]).
//! - A reader of a row is a closure that the store wakes. Ardia re-renders through React state.
//! - The calls to telemetry are not here.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ria_state::browser::SidebarSide;
use ria_state::sidebar::{Anchor, Hover, HoverKind, Target, TargetKind};
use rune::{Anim, Curve, El, el};

use super::placeholder::{HoverFeed, HoverTiming, RowAnchors};
use super::tokens::sidebar_motion;
use crate::ui::motion::motion::curve;
use crate::ui::theme::tokens::space;

/// A point in a window (`state/sidebar/hoverAim.ts:1`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// A rectangle in a window (`hoverAim.ts:2`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The place of a row, as a [`Rect`].
fn anchor_rect(anchor: &Anchor) -> Rect {
    Rect {
        x: anchor.x.0 as f32,
        y: anchor.y.0 as f32,
        width: anchor.width.0 as f32,
        height: anchor.height.0 as f32,
    }
}

/// `pointInRect` (`hoverAim.ts:5`). A point on the edge of the rectangle is in it.
pub fn point_in_rect(r: Rect, p: Point) -> bool {
    p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height
}

/// `side` (`hoverAim.ts:6`): on which side of the line from `a` to `b` the point `p` is.
fn side(a: Point, b: Point, p: Point) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Where the pointer is on its way from a row to the card (`CardReach`, `hoverAim.ts:3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardReach {
    /// The pointer is on the card.
    Covered,
    /// The pointer left the card toward the row, and moves toward it.
    Aiming,
    /// The pointer goes somewhere else.
    Away,
}

/// `cardReach` (`hoverAim.ts:8-20`): `card` is the card, `from` the point where the pointer left it, and `p`
/// the pointer now. Without a point that it left from, the pointer is away.
pub fn card_reach(card: Rect, from: Option<Point>, p: Point) -> CardReach {
    if point_in_rect(card, p) {
        return CardReach::Covered;
    }
    let Some(from) = from else {
        return CardReach::Away;
    };
    if point_in_rect(card, from) {
        return CardReach::Away;
    }
    let rightward = from.x <= card.x;
    let near = if rightward {
        card.x
    } else {
        card.x + card.width
    };
    if if rightward {
        p.x < from.x
    } else {
        p.x > from.x
    } {
        return CardReach::Away;
    }
    let top = Point { x: near, y: card.y };
    let bottom = Point {
        x: near,
        y: card.y + card.height,
    };
    let (a, b, c) = (
        side(from, top, p),
        side(top, bottom, p),
        side(bottom, from, p),
    );
    if (a < 0.0 || b < 0.0 || c < 0.0) && (a > 0.0 || b > 0.0 || c > 0.0) {
        CardReach::Away
    } else {
        CardReach::Aiming
    }
}

/// `cardTargetFor` (`state/sidebar/cardTarget.ts:5-8`): with hover cards on, every target opens a card. With
/// them off, a tab or a folder opens a card only for a player, and a group or a live item always does.
pub fn card_target_for(target: Option<Target>, cards: bool, player: bool) -> Option<Target> {
    if cards || player {
        return target;
    }
    match target.as_ref().map(|target| target.kind) {
        Some(TargetKind::Tab) | Some(TargetKind::Folder) => None,
        _ => target,
    }
}

/// `HOVER_CARD_GAP` (`hoverPlacement.ts:5`): the gap between the card and the edge of the sidebar.
pub const HOVER_CARD_GAP: f32 = 8.0;
/// `HOVER_CARD_PAD` (`hoverPlacement.ts:6`).
pub const HOVER_CARD_PAD: f32 = space::ML;
/// `HOVER_CARD_HEADER` (`hoverPlacement.ts:7`): the height of the header of the card, with its icon and title.
pub const HOVER_CARD_HEADER: f32 = 18.0;
/// `WINDOW_MARGIN` (`hoverPlacement.ts:8`).
const WINDOW_MARGIN: f32 = 8.0;

/// The frame in which a card opens (`HoverCardFrame`, `hoverPlacement.ts:10`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverCardFrame {
    pub side: SidebarSide,
    pub window_width: f32,
    /// `x` of the edge of the page that the sidebar is on. It is the edge of the floating panel when the
    /// sidebar shows in that form.
    pub sidebar_edge: f32,
}

/// Where the top left of a card is (`HoverCardAt`, `hoverPlacement.ts:11`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverCardAt {
    pub x: f32,
    pub top: f32,
}

/// The place of a card as an inset from the edge of the window that the sidebar is on (`hoverCardBox`,
/// `hoverPlacement.ts:31-33`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverCardBox {
    Left { left: f32, top: f32 },
    Right { right: f32, top: f32 },
}

/// `sidebarEdgeOf` (`hoverPlacement.ts:13-16`). `peek` is the `[left, right]` of the floating panel that shows
/// in place of the sidebar.
pub fn sidebar_edge_of(
    side: SidebarSide,
    window_width: f32,
    sidebar_width: f32,
    peek: Option<[f32; 2]>,
) -> f32 {
    if let Some([left, right]) = peek {
        return if side == SidebarSide::Right {
            left
        } else {
            right
        };
    }
    if side == SidebarSide::Right {
        window_width - sidebar_width
    } else {
        sidebar_width
    }
}

/// The edge of the page that the card opens against: the nearer one, also for a row that is past the edge
/// (`facingEdge`, `hoverPlacement.ts:18-20`).
fn facing_edge(anchor: &Anchor, frame: HoverCardFrame) -> f32 {
    if frame.side == SidebarSide::Right {
        (anchor.x.0 as f32).min(frame.sidebar_edge)
    } else {
        ((anchor.x.0 + anchor.width.0) as f32).max(frame.sidebar_edge)
    }
}

/// `hoverCardAt` (`hoverPlacement.ts:22-29`): 8 points from the edge of the sidebar, with the icon and the
/// title of the card on the line of the row. The top is 8 points inside the window at the least.
pub fn hover_card_at(anchor: &Anchor, frame: HoverCardFrame) -> HoverCardAt {
    let edge = facing_edge(anchor, frame);
    let header_center = (anchor.y.0 + anchor.height.0 / 2.0) as f32;
    HoverCardAt {
        x: if frame.side == SidebarSide::Right {
            edge - HOVER_CARD_GAP
        } else {
            edge + HOVER_CARD_GAP
        },
        top: (header_center - HOVER_CARD_PAD - HOVER_CARD_HEADER / 2.0)
            .round()
            .max(WINDOW_MARGIN),
    }
}

/// `hoverCardBox` (`hoverPlacement.ts:31-33`).
pub fn hover_card_box(at: HoverCardAt, frame: HoverCardFrame) -> HoverCardBox {
    if frame.side == SidebarSide::Right {
        HoverCardBox::Right {
            right: frame.window_width - at.x,
            top: at.top,
        }
    } else {
        HoverCardBox::Left {
            left: at.x,
            top: at.top,
        }
    }
}

/// `useHoverCardOrigin` (`hoverMotion.ts:16-19`): the place of the card of an anchor.
pub fn hover_card_origin(anchor: &Anchor, frame: HoverCardFrame) -> HoverCardBox {
    hover_card_box(hover_card_at(anchor, frame), frame)
}

/// `HOVER_CARD_FADE_MS` (`hoverMotion.ts:8`).
pub const HOVER_CARD_FADE_MS: f32 = sidebar_motion::HOVER_CARD_FADE;

/// The fade of a hover card and of a hover surface (`hoverMotion.ts:57`, `:84`): 100 ms on `curve.fade`.
pub fn hover_card_fade() -> Anim {
    Anim::from(Curve::tween(
        HOVER_CARD_FADE_MS / 1000.0,
        curve::FADE.easing(),
    ))
}

/// The fade of a hover card (`useHoverCardMotion`, `hoverMotion.ts:28-79`). The view draws the card while
/// [`HoverCardMotion::drawn`] is `Some`, and gives the motion the target of each frame.
#[derive(Debug, Default, PartialEq)]
pub struct HoverCardMotion {
    drawn: Option<Target>,
    leaving: bool,
    entering: bool,
    fade: u64,
}

impl HoverCardMotion {
    /// The target that the card shows. `None` when no card is in the tree.
    pub fn drawn(&self) -> Option<&Target> {
        self.drawn.as_ref()
    }

    /// A fade in runs after the card mounted (A-119).
    pub fn entering(&self) -> bool {
        self.entering
    }

    /// A fade out runs, and the card leaves the tree when it ends (A-119).
    pub fn leaving(&self) -> bool {
        self.leaving
    }

    /// The fade that runs. The owner wakes when it ends, and gives its number to [`HoverCardMotion::fade_ended`].
    pub fn fade(&self) -> u64 {
        self.fade
    }

    /// Gives the motion the target of this frame (`hoverMotion.ts:41-74`). A card that mounts fades in from 0.
    /// A card that returns while it fades out keeps its value. A card without a target fades out, and leaves
    /// the tree when the fade ends.
    pub fn set_target(&mut self, target: Option<Target>) {
        match target {
            Some(target) => {
                let fresh = self.drawn.is_none();
                let returning = self.leaving;
                self.drawn = Some(target);
                self.leaving = false;
                if fresh {
                    self.entering = true;
                }
                if fresh || returning {
                    self.fade += 1;
                }
            }
            None => {
                if self.drawn.is_some() && !self.leaving {
                    self.leaving = true;
                    self.fade += 1;
                }
            }
        }
    }

    /// The fade `fade` ended (`hoverMotion.ts:57-58`, `:66-72`). A fade that a newer one replaced does nothing.
    /// After a fade out the card leaves the tree.
    pub fn fade_ended(&mut self, fade: u64) {
        if self.fade != fade {
            return;
        }
        if self.leaving {
            self.drawn = None;
            self.leaving = false;
        }
        self.entering = false;
    }
}

/// The shell of a hover card: it fades with the hover fade, and takes no pointer while it enters or leaves
/// (A-120).
pub fn hover_card_shell(motion: &HoverCardMotion, body: El) -> El {
    let shown = if motion.leaving() { 0.0 } else { 1.0 };
    let shell = el()
        .opacity(shown)
        .opacity_motion(hover_card_fade())
        .child(body);
    if motion.entering() || motion.leaving() {
        shell.inert()
    } else {
        shell
    }
}

/// `useHoverFade` (`hoverMotion.ts:81-88`): a hover surface that fades with the hover fade while `shown` is
/// set (A-121).
pub fn hover_fade(shown: bool, body: El) -> El {
    el().opacity(shown as u8 as f32)
        .opacity_motion(hover_card_fade())
        .child(body)
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct CellState {
    id: u64,
    hovered: Cell<bool>,
    /// A plain row draws a fill when it is hovered or pressed (`RowHoverParts.tsx:10`). The row sets it
    /// (`TabRow.tsx:101`).
    plain: Cell<bool>,
    window_id: RefCell<String>,
    readers: RefCell<Vec<Rc<dyn Fn()>>>,
}

/// The hover cell of a row (`RowHoverCell`, `hoverController.ts:45-70`): whether the pointer is over the row,
/// and the readers that it wakes when that changes. A clone is the same cell.
#[derive(Clone)]
pub struct RowHoverCell(Rc<CellState>);

/// `rowHoverCell` (`hoverController.ts:54-70`).
pub fn row_hover_cell(window_id: &str) -> RowHoverCell {
    RowHoverCell(Rc::new(CellState {
        id: next_id(),
        hovered: Cell::new(false),
        plain: Cell::new(true),
        window_id: RefCell::new(window_id.to_owned()),
        readers: RefCell::new(Vec::new()),
    }))
}

impl RowHoverCell {
    /// What tells the cell from the cell of another row (`row`, the object of a row in Ardia).
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Whether the pointer is over the row.
    pub fn hovered(&self) -> bool {
        self.0.hovered.get()
    }

    /// Whether the row draws a fill when it is hovered or pressed.
    pub fn plain(&self) -> bool {
        self.0.plain.get()
    }

    /// `cell.plain = plain` (`TabRow.tsx:101`).
    pub fn set_plain(&self, plain: bool) {
        self.0.plain.set(plain);
    }

    /// The window of the row (`cell.windowId = windowId`, `hoverController.ts:93`).
    pub fn set_window_id(&self, window_id: &str) {
        *self.0.window_id.borrow_mut() = window_id.to_owned();
    }

    /// Adds a reader that the cell wakes when its hover changes, and on [`RowHoverCell::refresh`].
    pub fn add_reader(&self, reader: Rc<dyn Fn()>) {
        self.0.readers.borrow_mut().push(reader);
    }

    /// `set` (`hoverController.ts:60-64`): wakes the readers only when the hover changes.
    pub fn set(&self, hovered: bool) {
        if self.0.hovered.replace(hovered) == hovered {
            return;
        }
        self.refresh();
    }

    /// Wakes the readers.
    pub fn refresh(&self) {
        for reader in self.0.readers.borrow().iter() {
            reader();
        }
    }
}

/// The row that a cell is in (`owner` of the hover, `hover.ts:10`): the window and the id of its target.
type Row = (String, String);

/// `PanelDraw` (`hover.ts:116`): what a panel that opens over the sidebar draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelDraw {
    pub open: bool,
    pub new_tab: bool,
    pub centred: bool,
    pub has_active_tab: bool,
    pub sidebar_anchor: bool,
}

/// `panelCoversRows` (`hover.ts:118`): a panel that is open over an active tab, and is not a new tab page
/// that is centred, hides the rows behind it when it is on the sidebar.
pub fn panel_covers_rows(p: PanelDraw) -> bool {
    p.open && p.has_active_tab && !p.new_tab && !p.centred && p.sidebar_anchor
}

/// What a row knows when the pointer enters it, leaves it, or it folds away (`latest`, `hoverController.ts:98`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowPointer {
    pub window_id: String,
    pub target: Option<Target>,
    /// The row is on the page of the profile that shows (`onCurrentPage`, `hoverController.ts:103-106`).
    pub on_current_page: bool,
    /// The row is inside a group that is folded away (`FoldedAway`).
    pub away: bool,
    /// The tab is pinned with media controls, and its session shows (`cardTarget.ts:18-19`). It opens a card
    /// with the hover cards off.
    pub player: bool,
    /// The point of the pointer in the window, when the event gives one.
    pub at: Option<Point>,
}

#[derive(Clone)]
struct RowState {
    cell: RowHoverCell,
    entered: RefCell<Option<Target>>,
    /// The pointer is over the row.
    inside: Cell<bool>,
    latest: RefCell<RowPointer>,
    /// The folded state for which the row last ran its change (`shownAway`, `hoverController.ts:137`).
    shown_away: Cell<Option<bool>>,
}

/// The hover of one row (`useRowHoverCell`, `hoverController.ts:91-159`): its cell, the target that the
/// pointer entered, and whether the pointer is inside the row. A clone is the same row.
#[derive(Clone)]
pub struct RowHover(Rc<RowState>);

impl RowHover {
    /// `useRowHoverCell(windowId, rowTarget)`.
    pub fn new(window_id: &str) -> RowHover {
        RowHover(Rc::new(RowState {
            cell: row_hover_cell(window_id),
            entered: RefCell::new(None),
            inside: Cell::new(false),
            latest: RefCell::new(RowPointer {
                window_id: window_id.to_owned(),
                ..Default::default()
            }),
            shown_away: Cell::new(None),
        }))
    }

    pub fn cell(&self) -> &RowHoverCell {
        &self.0.cell
    }

    /// `useRowHover` (`hoverController.ts:86-89`): the pointer is over the row, and no panel covers the rows
    /// of its window.
    pub fn hovered(&self, store: &HoverStore) -> bool {
        cell_hovered(
            &self.0.cell,
            store.rows_covered(&self.0.latest.borrow().window_id),
        )
    }

    /// `latest.current = { windowId, rowTarget, page, away }` and `cell.windowId = windowId`
    /// (`hoverController.ts:93`, `:99`).
    fn note(&self, pointer: &RowPointer) {
        self.0.cell.set_window_id(&pointer.window_id);
        *self.0.latest.borrow_mut() = pointer.clone();
    }

    /// `enterRow` (`hoverController.ts:107-120`): the row enters only on the page of its profile, and not
    /// while it is folded away. After a scroll, the store holds the enter until the rows are still.
    fn enter_row(&self, store: &mut HoverStore, at: Option<Point>) {
        let latest = self.0.latest.borrow().clone();
        if !latest.on_current_page || latest.away {
            return;
        }
        let target = store.card_target_now(latest.target.clone(), latest.player);
        *self.0.entered.borrow_mut() = target.clone();
        let this = Rc::clone(&self.0);
        let held = store.hold_enter_while_scrolling(
            &latest.window_id,
            self.0.cell.id(),
            Box::new(move |store| {
                if this.inside.get() {
                    RowHover(Rc::clone(&this)).enter_row(store, this.latest.borrow().at);
                }
            }),
        );
        if held {
            return;
        }
        store.watch_covered(&latest.window_id, &self.0.cell, true);
        let (entered, pointed) = (Rc::clone(&self.0), Rc::clone(&self.0));
        let window = latest.window_id.clone();
        let (shown_window, shown_target) = (window.clone(), target.clone());
        store.row_entered(
            &window,
            target.as_ref(),
            at,
            Box::new(move |store| {
                if entered.latest.borrow().away {
                    return;
                }
                entered.cell.set(true);
                store.row_shown(&shown_window, shown_target.as_ref());
            }),
            Box::new(move |_| pointed.cell.set(true)),
        );
    }

    /// `onMouseEnter` (`hoverController.ts:123-126`).
    pub fn enter(&self, store: &mut HoverStore, pointer: &RowPointer) {
        self.note(pointer);
        self.0.inside.set(true);
        self.enter_row(store, pointer.at);
    }

    /// `onMouseLeave` (`hoverController.ts:127-134`): drops a held enter. Else it clears the cell, and the
    /// store records where the pointer left the card.
    pub fn leave(&self, store: &mut HoverStore) {
        self.0.inside.set(false);
        let latest = self.0.latest.borrow().clone();
        if store.drop_held_enter(&latest.window_id, self.0.cell.id()) {
            return;
        }
        self.0.cell.set(false);
        store.watch_covered(&latest.window_id, &self.0.cell, false);
        store.row_left(
            &latest.window_id,
            self.0.entered.borrow().as_ref(),
            latest.at,
            latest.on_current_page,
        );
    }

    /// Gives the row what it knows now, and runs the change of its folded state (`hoverController.ts:137-149`).
    /// A row that unfolds while the pointer is over it enters again.
    pub fn set_away(&self, store: &mut HoverStore, pointer: &RowPointer) {
        self.note(pointer);
        if self.0.shown_away.replace(Some(pointer.away)) == Some(pointer.away) {
            return;
        }
        if !pointer.away {
            if self.0.inside.get() {
                self.enter_row(store, pointer.at);
            }
            return;
        }
        self.0.cell.set(false);
        store.watch_covered(&pointer.window_id, &self.0.cell, false);
        if let Some(target) = &pointer.target {
            store.release_anchor(&pointer.window_id, &target.id);
        }
    }

    /// The row leaves the tree (`hoverController.ts:150-157`).
    pub fn unmount(&self, store: &mut HoverStore) {
        let latest = self.0.latest.borrow().clone();
        store.watch_covered(&latest.window_id, &self.0.cell, false);
        if let Some(target) = &latest.target {
            store.release_anchor(&latest.window_id, &target.id);
        }
    }
}

/// The hover of the row of a group (`useGroupHover`, `hoverController.ts:161-190`). A clone is the same row.
#[derive(Clone)]
pub struct GroupHover {
    inside: Rc<Cell<bool>>,
    row: u64,
    cell: RowHoverCell,
}

impl GroupHover {
    /// `useGroupHover(windowId, groupId)`. The cell of the group reads the covered state of its window.
    pub fn new(store: &mut HoverStore, window_id: &str) -> GroupHover {
        let hover = GroupHover {
            inside: Rc::new(Cell::new(false)),
            row: next_id(),
            cell: row_hover_cell(window_id),
        };
        store.watch_covered(window_id, &hover.cell, true);
        hover
    }

    /// The row leaves the tree (`hoverController.ts:180-183`).
    pub fn unmount(&self, store: &mut HoverStore, window_id: &str) {
        store.watch_covered(window_id, &self.cell, false);
    }

    /// `onMouseEnter` (`hoverController.ts:172-174`). After a scroll, the store sets the group as inside
    /// when the rows are still.
    pub fn enter(&self, store: &mut HoverStore, window_id: &str) {
        let inside = Rc::clone(&self.inside);
        if !store.hold_enter_while_scrolling(
            window_id,
            self.row,
            Box::new(move |_| inside.set(true)),
        ) {
            self.inside.set(true);
        }
    }

    /// `onMouseLeave` (`hoverController.ts:175-177`).
    pub fn leave(&self, store: &mut HoverStore, window_id: &str) {
        if !store.drop_held_enter(window_id, self.row) {
            self.inside.set(false);
        }
    }

    /// `hovered` (`hoverController.ts:184`): the pointer is over the group, on the page of its profile, in no
    /// folded group, and no panel covers the rows. The row marks the group as pointed while this holds
    /// (`setGroupPointed`).
    pub fn hovered(&self, store: &HoverStore, window_id: &str, on_page: bool, away: bool) -> bool {
        self.inside.get() && on_page && !away && !store.rows_covered(window_id)
    }
}

/// The target that a card waits for while the pointer aims at it (`Waiting`, `hover.ts:11`).
struct Waiting {
    window_id: String,
    target: Option<Target>,
    arrive: Box<dyn FnOnce(&mut HoverStore)>,
}

/// The card that shows: where it is, whether the pointer is on it, and from where it left (`Card`, `hover.ts:12`).
#[derive(Default)]
struct Card {
    frame: Option<Rect>,
    pointer_on: bool,
    exit: Option<Point>,
    waiting: Option<Waiting>,
    held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Timer {
    Show,
    Hide,
    Aim,
}

const TIMERS: [Timer; 3] = [Timer::Show, Timer::Hide, Timer::Aim];

/// What [`HoverStore::run_due`] runs next.
enum Step {
    Timer(Timer),
    Settle(String),
}

/// A row enter that waits for the list to stop scrolling.
type HeldEnter = Box<dyn FnOnce(&mut HoverStore)>;

/// The hover store of the sidebar (`state/sidebar/hover.ts`). One store serves every window.
pub struct HoverStore {
    timing: HoverTiming,
    /// The time that the owner last gave the store ([`HoverStore::at`]).
    now: Instant,
    hover: Option<Hover>,
    card: Card,
    owner: Option<Row>,
    under_pointer: Option<String>,
    suppressed: bool,
    ticket: u64,
    timers: [Option<Instant>; 3],
    /// The target of the show timer (`show(windowId, target, mine)`).
    pending_show: Option<(String, Target, u64)>,
    covered: HashSet<String>,
    /// The cells that read the covered state of each window (`pointedRows`, `hover.ts:115`).
    pointed_rows: HashMap<String, Vec<RowHoverCell>>,
    hover_held: HashSet<String>,
    sliding: HashSet<String>,
    peek_arrived: HashMap<String, Instant>,
    cards: bool,
    content_heights: HashMap<String, f32>,
    anchors: HashMap<Row, Anchor>,
    scrolled_at: HashMap<String, Instant>,
    settle_due: HashMap<String, Instant>,
    held_enters: HashMap<String, HashMap<u64, HeldEnter>>,
    pointed_groups: HashSet<String>,
    readers: Vec<Rc<dyn Fn()>>,
}

impl HoverStore {
    pub fn new(timing: HoverTiming) -> HoverStore {
        HoverStore {
            timing,
            now: Instant::now(),
            hover: None,
            card: Card::default(),
            owner: None,
            under_pointer: None,
            suppressed: false,
            ticket: 0,
            timers: [None; 3],
            pending_show: None,
            covered: HashSet::new(),
            pointed_rows: HashMap::new(),
            hover_held: HashSet::new(),
            sliding: HashSet::new(),
            peek_arrived: HashMap::new(),
            cards: true,
            content_heights: HashMap::new(),
            anchors: HashMap::new(),
            scrolled_at: HashMap::new(),
            settle_due: HashMap::new(),
            held_enters: HashMap::new(),
            pointed_groups: HashSet::new(),
            readers: Vec::new(),
        }
    }

    /// Gives the store the time. Every method that starts a timer or compares times uses the last time that it
    /// got.
    pub fn at(&mut self, now: Instant) {
        self.now = now;
    }

    /// Adds a reader that the store wakes when the hover changes (`setSidebarUi({ hover })`).
    pub fn subscribe(&mut self, reader: Rc<dyn Fn()>) {
        self.readers.push(reader);
    }

    fn changed(&self) {
        for reader in &self.readers {
            reader();
        }
    }

    /// `hoverHeld` (`app/transientUi`): the hover of a window is held by something else.
    pub fn set_hover_held(&mut self, window_id: &str, on: bool) {
        if on {
            self.hover_held.insert(window_id.to_owned());
        } else {
            self.hover_held.remove(window_id);
        }
    }

    /// `sidebarSliding` (`state/windows/dockMotion`): the sidebar of a window slides.
    pub fn set_sliding(&mut self, window_id: &str, on: bool) {
        if on {
            self.sliding.insert(window_id.to_owned());
        } else {
            self.sliding.remove(window_id);
        }
    }

    /// The floating panels that show in place of sidebars changed (`useDockMotion.subscribe`, `hover.ts:18-22`):
    /// a sidebar that began to show as a panel counts as sliding for [`HoverTiming::peek_arrival_ms`].
    pub fn peeks_changed(&mut self, shown: impl IntoIterator<Item = String>) {
        let shown: HashSet<String> = shown.into_iter().collect();
        let now = self.now;
        for id in &shown {
            self.peek_arrived.entry(id.clone()).or_insert(now);
        }
        self.peek_arrived.retain(|id, _| shown.contains(id));
    }

    /// `settings.showTabHoverMenu`, which `cardTargetNow` reads.
    pub fn set_hover_cards(&mut self, cards: bool) {
        self.cards = cards;
    }

    /// `sliding` (`hover.ts:23`).
    fn sliding(&self, window_id: &str) -> bool {
        if self.sliding.contains(window_id) {
            return true;
        }
        self.peek_arrived.get(window_id).is_some_and(|at| {
            self.now.duration_since(*at) < Duration::from_millis(self.timing.peek_arrival_ms)
        })
    }

    fn stop(&mut self, timers: &[Timer]) {
        for timer in timers {
            self.timers[*timer as usize] = None;
        }
    }

    fn start(&mut self, timer: Timer) {
        let ms = match timer {
            Timer::Show => self.timing.show_ms,
            Timer::Hide => self.timing.hide_ms,
            Timer::Aim => self.timing.aim_ms,
        };
        self.timers[timer as usize] = Some(self.now + Duration::from_millis(ms));
    }

    fn set_hover(&mut self, hover: Option<Hover>) {
        self.hover = hover;
        self.changed();
    }

    fn hover_in(&self, window_id: &str) -> bool {
        self.hover
            .as_ref()
            .is_some_and(|hover| hover.window_id == window_id)
    }

    fn is_shown(&self, window_id: &str, id: &str) -> bool {
        self.hover
            .as_ref()
            .is_some_and(|hover| hover.window_id == window_id && hover.id == id)
    }

    /// `pointerIn` (`hover.ts:41-47`): the point of the pointer from the bottom of the hover space of the
    /// window. `None` when the event gives no point or the space has no height.
    fn pointer_in(&self, window_id: &str, at: Option<Point>) -> Option<Point> {
        let height = *self.content_heights.get(window_id)?;
        let at = at?;
        Some(Point {
            x: at.x,
            y: height - at.y,
        })
    }

    fn hide_card(&mut self) {
        self.card.held = false;
        self.card.pointer_on = false;
        self.card.exit = None;
        self.card.waiting = None;
        self.stop(&[Timer::Aim]);
        self.set_hover(None);
    }

    /// `cardHeldFor` (`hover.ts:55-62`): whether the card stays for the row that the pointer entered, because
    /// the pointer is on the card or aims at it from the row.
    fn card_held_for(
        &self,
        window_id: &str,
        target: Option<&Target>,
        at: Option<Point>,
    ) -> Option<CardReach> {
        if !self.hover_in(window_id)
            || self.card.frame.is_none()
            || target.is_some_and(|target| self.is_shown(window_id, &target.id))
        {
            return None;
        }
        let at = self.pointer_in(window_id, at)?;
        match card_reach(self.card.frame?, self.card.exit, at) {
            CardReach::Away => None,
            reach => Some(reach),
        }
    }

    fn arrive(&mut self, next: Option<Waiting>) {
        match next {
            None => self.hover_leave(None, false),
            Some(next) => (next.arrive)(self),
        }
    }

    fn take_waiting(&mut self) -> Option<Waiting> {
        self.card.waiting.take()
    }

    /// `holdFor` (`hover.ts:75-81`): the card waits for the row while the pointer is off the card.
    fn hold_for(&mut self, next: Waiting) {
        self.card.waiting = Some(next);
        self.stop(&[Timer::Hide, Timer::Aim]);
        self.start(Timer::Aim);
    }

    /// `forgetWaiting` (`hover.ts:83-85`).
    fn forget_waiting(&mut self, window_id: &str, id: Option<&str>) {
        let mine = self.card.waiting.as_ref().is_some_and(|waiting| {
            waiting.window_id == window_id
                && waiting.target.as_ref().map(|target| target.id.as_str()) == id
        });
        if mine {
            self.card.waiting = None;
        }
    }

    /// `cardEntered` (`hover.ts:87-92`).
    pub fn card_entered(&mut self) {
        if self.hover.is_none() {
            return;
        }
        self.card.pointer_on = true;
        self.stop(&[Timer::Aim]);
        self.keep_hover();
    }

    /// `cardLeft` (`hover.ts:94-97`).
    pub fn card_left(&mut self) {
        self.card.pointer_on = false;
        let next = self.take_waiting();
        self.arrive(next);
    }

    /// `cardLaidOut` (`hover.ts:99`): the place of the card in the hover space.
    pub fn card_laid_out(&mut self, frame: Rect) {
        self.card.frame = Some(frame);
    }

    /// `pointerOnRow` (`hover.ts:101`).
    pub fn pointer_on_row(&self, id: &str) -> bool {
        self.under_pointer.as_deref() == Some(id)
    }

    /// `pointerOnCard` (`hover.ts:102`).
    pub fn pointer_on_card(&self) -> bool {
        self.card.pointer_on
    }

    /// `setRowsCovered` (`hover.ts:107-112`): a panel covers the rows of a window, or stops covering them.
    /// It refreshes the cells that read that.
    pub fn set_rows_covered(&mut self, window_id: &str, on: bool) {
        if on == self.covered.contains(window_id) {
            return;
        }
        if on {
            self.covered.insert(window_id.to_owned());
        } else {
            self.covered.remove(window_id);
        }
        for cell in self.pointed_rows.get(window_id).into_iter().flatten() {
            cell.refresh();
        }
    }

    /// `holdRowsCovered` (`hover.ts:120-123`). Ardia returns a function that sets the rows as not covered:
    /// the caller calls [`HoverStore::set_rows_covered`] with `false` when the panel closes.
    pub fn hold_rows_covered(&mut self, window_id: &str, on: bool) {
        self.set_rows_covered(window_id, on);
    }

    /// `rowsCovered` (`hover.ts:114`).
    pub fn rows_covered(&self, window_id: &str) -> bool {
        self.covered.contains(window_id)
    }

    /// `watchCovered` (`hover.ts:125-131`): `cell` reads the covered state of the window, so the store
    /// refreshes it when that changes.
    pub fn watch_covered(&mut self, window_id: &str, cell: &RowHoverCell, on: bool) {
        let rows = self.pointed_rows.entry(window_id.to_owned()).or_default();
        if on {
            rows.push(cell.clone());
        } else {
            rows.retain(|pointed| pointed.id() != cell.id());
        }
        if rows.is_empty() {
            self.pointed_rows.remove(window_id);
        }
    }

    /// `suppressHover` (`hover.ts:133-136`).
    pub fn suppress_hover(&mut self, value: bool) {
        self.suppressed = value;
        if value {
            self.dismiss_hover();
        }
    }

    /// `show` (`hover.ts:138-146`): puts the card on the target when its row has an anchor, when no newer
    /// enter came, and when nothing holds, suppresses or slides the hover.
    fn show(&mut self, window_id: &str, target: Target, mine: u64) {
        let Some(anchor) = self
            .anchors
            .get(&(window_id.to_owned(), target.id.clone()))
            .cloned()
        else {
            return;
        };
        if mine != self.ticket
            || self.suppressed
            || self.hover_held.contains(window_id)
            || self.sliding(window_id)
        {
            return;
        }
        if self.card.pointer_on && self.hover.is_some() {
            return;
        }
        self.card.exit = None;
        self.set_hover(Some(Hover {
            kind: hover_kind(target.kind),
            id: target.id,
            window_id: window_id.to_owned(),
            anchor,
        }));
    }

    /// `cardTargetNow` (`state/sidebar/cardTarget.ts:15-21`). `player` says that the tab is pinned with media
    /// controls, and that its session shows. With the hover cards on, every target opens a card.
    pub fn card_target_now(&self, target: Option<Target>, player: bool) -> Option<Target> {
        let player = !self.cards
            && target
                .as_ref()
                .is_some_and(|target| target.kind == TargetKind::Tab)
            && player;
        card_target_for(target, self.cards, player)
    }

    /// `hoverEnter` (`hover.ts:148-158`): the card shows after [`HoverTiming::show_ms`] in which no other row
    /// is entered. A card that shows for another row hides at once, unless the pointer holds it.
    pub fn hover_enter(&mut self, window_id: &str, target: Target) {
        if self.suppressed || self.hover_held.contains(window_id) || self.sliding(window_id) {
            return;
        }
        self.stop(&[Timer::Show, Timer::Hide, Timer::Aim]);
        self.card.waiting = None;
        self.owner = Some((window_id.to_owned(), target.id.clone()));
        if self
            .hover
            .as_ref()
            .is_some_and(|hover| hover.id == target.id)
        {
            return;
        }
        if self.hover.is_some() && !self.card.held {
            self.hide_card();
        }
        self.ticket += 1;
        self.pending_show = Some((window_id.to_owned(), target, self.ticket));
        self.start(Timer::Show);
    }

    /// `hoverLeave` (`hover.ts:160-167`): the card hides after [`HoverTiming::hide_ms`], or at once with
    /// `now`. `from` is the id of the row that the pointer left: a leave of another row does nothing, and a
    /// held card stays.
    pub fn hover_leave(&mut self, from: Option<&str>, now: bool) {
        if self.card.held
            || from.is_some_and(|from| self.owner.as_ref().is_none_or(|owner| owner.1 != from))
        {
            return;
        }
        self.owner = None;
        self.ticket += 1;
        self.stop(&[Timer::Show, Timer::Hide]);
        self.pending_show = None;
        if now {
            self.hide_card();
        } else {
            self.start(Timer::Hide);
        }
    }

    /// `keepHover` (`hover.ts:169`): stops the hide and the aim timers.
    pub fn keep_hover(&mut self) {
        self.stop(&[Timer::Hide, Timer::Aim]);
    }

    /// `holdHover` (`hover.ts:171-179`): a menu holds the hover, and lets it go. When it lets it go, the card
    /// hides unless the pointer is on the card or on the row that it shows.
    pub fn hold_hover(&mut self, on: bool) {
        if on == self.card.held {
            return;
        }
        self.card.held = on;
        if on {
            return self.keep_hover();
        }
        let Some(hover) = &self.hover else { return };
        if self.card.pointer_on {
            return;
        }
        if self.under_pointer.as_deref() != Some(hover.id.as_str()) {
            return self.hover_leave(None, false);
        }
        self.owner = Some((hover.window_id.clone(), hover.id.clone()));
    }

    /// `dismissHover` (`hover.ts:181-187`): stops the show and the hide timers and hides the card at once.
    pub fn dismiss_hover(&mut self) {
        self.card.held = false;
        self.owner = None;
        self.ticket += 1;
        self.stop(&[Timer::Show, Timer::Hide]);
        self.pending_show = None;
        if self.hover.is_some() {
            self.hide_card();
        }
    }

    /// `dismissHoverIn` (`hover.ts:189-191`).
    pub fn dismiss_hover_in(&mut self, window_id: &str) {
        let owned = self
            .owner
            .as_ref()
            .is_some_and(|owner| owner.0 == window_id);
        if owned || self.hover_in(window_id) {
            self.dismiss_hover();
        }
    }

    /// `releaseAnchor` (`hover.ts:193-198`): the row goes away. Its card hides, and its owner dismisses the
    /// hover.
    pub fn release_anchor(&mut self, window_id: &str, id: &str) {
        if self.under_pointer.as_deref() == Some(id) {
            self.under_pointer = None;
        }
        self.forget_waiting(window_id, Some(id));
        if self
            .owner
            .as_ref()
            .is_some_and(|owner| owner.0 == window_id && owner.1 == id)
        {
            return self.dismiss_hover();
        }
        if self.is_shown(window_id, id) {
            self.hide_card();
        }
    }

    /// `rowEntered` (`hover.ts:200-207`): the pointer entered a row. The card stays for the row when the
    /// pointer is on it or aims at it: `aiming` runs at once, and `enter` runs after the aim delay if the
    /// pointer is then off the card. Else `enter` runs at once.
    pub fn row_entered(
        &mut self,
        window_id: &str,
        target: Option<&Target>,
        at: Option<Point>,
        enter: Box<dyn FnOnce(&mut HoverStore)>,
        aiming: Box<dyn FnOnce(&mut HoverStore)>,
    ) {
        let point = self.pointer_in(window_id, at);
        if self.card.pointer_on
            && point.is_some()
            && self
                .card
                .frame
                .is_some_and(|frame| !point_in_rect(frame, point.unwrap()))
        {
            self.card.pointer_on = false;
        }
        let Some(reach) = self.card_held_for(window_id, target, at) else {
            return enter(self);
        };
        if reach == CardReach::Aiming {
            aiming(self);
        }
        self.hold_for(Waiting {
            window_id: window_id.to_owned(),
            target: target.cloned(),
            arrive: enter,
        });
    }

    /// `rowShown` (`hover.ts:209-213`): the row is the one under the pointer. With a target it starts the show
    /// of its card; without one it hides the card at once.
    pub fn row_shown(&mut self, window_id: &str, target: Option<&Target>) {
        self.under_pointer = target.map(|target| target.id.clone());
        match target {
            Some(target) => self.hover_enter(window_id, target.clone()),
            None => self.hover_leave(None, true),
        }
    }

    /// `leftAwayFromCard` (`hover.ts:215-222`): the pointer left the row on the side away from the card, or
    /// above it.
    fn left_away_from_card(&self) -> bool {
        let (Some(exit), Some(frame)) = (self.card.exit, self.card.frame) else {
            return false;
        };
        let Some(hover) = &self.hover else {
            return false;
        };
        let slop = self.timing.exit_slop;
        let Rect { x, y, width, .. } = anchor_rect(&hover.anchor);
        let card_on_right = frame.x >= x + width;
        let behind = if card_on_right {
            exit.x <= x + slop
        } else {
            exit.x >= x + width - slop
        };
        behind || exit.y <= y + slop
    }

    /// `rowLeft` (`hover.ts:224-230`): the pointer left a row. The store records where it left when the card
    /// shows for that row, and hides the card unless the pointer went toward it.
    pub fn row_left(
        &mut self,
        window_id: &str,
        target: Option<&Target>,
        at: Option<Point>,
        on_page: bool,
    ) {
        let id = target.map(|target| target.id.as_str());
        self.forget_waiting(window_id, id);
        if self.under_pointer.as_deref() == id {
            self.under_pointer = None;
        }
        let shown_here = id.is_some_and(|id| self.is_shown(window_id, id));
        if shown_here {
            self.card.exit = self.pointer_in(window_id, at);
        }
        if let Some(target) = target.filter(|_| on_page) {
            self.hover_leave(Some(&target.id), shown_here && self.left_away_from_card());
        }
    }

    fn still_for(&self, window_id: &str) -> Duration {
        self.scrolled_at
            .get(window_id)
            .map_or(Duration::MAX, |at| self.now.duration_since(*at))
    }

    /// `settleWhenStill` (`hover.ts:239-247`): looks again until the rows are still for the settle delay, then
    /// runs the enters that it held.
    fn settle_when_still(&mut self, window_id: &str) {
        let left = Duration::from_millis(self.timing.scroll_settle_ms)
            .saturating_sub(self.still_for(window_id));
        if !left.is_zero() {
            self.settle_due
                .insert(window_id.to_owned(), self.now + left);
            return;
        }
        self.settle_due.remove(window_id);
        self.scrolled_at.remove(window_id);
        if let Some(held) = self.held_enters.remove(window_id) {
            for (_, enter) in held {
                enter(self);
            }
        }
    }

    /// `noteRowsScrolled` (`hover.ts:249-253`): the rows of the window scrolled at `now`.
    pub fn note_rows_scrolled(&mut self, window_id: &str, now: Instant) {
        self.now = now;
        self.scrolled_at.insert(window_id.to_owned(), now);
    }

    /// `forgetRowsScrolled` (`hover.ts:255`).
    pub fn forget_rows_scrolled(&mut self, window_id: &str) {
        self.scrolled_at.remove(window_id);
    }

    /// `holdEnterWhileScrolling` (`hover.ts:257-265`): holds `enter` while the rows of the window are not
    /// still for [`HoverTiming::scroll_settle_ms`]. Returns `true` when it holds it. `row` tells the enters of
    /// a row from those of another.
    pub fn hold_enter_while_scrolling(
        &mut self,
        window_id: &str,
        row: u64,
        enter: Box<dyn FnOnce(&mut HoverStore)>,
    ) -> bool {
        if self.still_for(window_id) >= Duration::from_millis(self.timing.scroll_settle_ms) {
            return false;
        }
        self.held_enters
            .entry(window_id.to_owned())
            .or_default()
            .insert(row, enter);
        if !self.settle_due.contains_key(window_id) {
            self.settle_when_still(window_id);
        }
        true
    }

    /// `dropHeldEnter` (`hover.ts:267`): returns `true` when the row had a held enter.
    pub fn drop_held_enter(&mut self, window_id: &str, row: u64) -> bool {
        self.held_enters
            .get_mut(window_id)
            .is_some_and(|held| held.remove(&row).is_some())
    }

    /// `pointerOnGroup` (`hover.ts:271`).
    pub fn pointer_on_group(&self, group_id: &str) -> bool {
        self.pointed_groups.contains(group_id)
    }

    /// `setGroupPointed` (`hover.ts:273-276`).
    pub fn set_group_pointed(&mut self, group_id: &str, on: bool) {
        if on {
            self.pointed_groups.insert(group_id.to_owned());
        } else {
            self.pointed_groups.remove(group_id);
        }
    }

    /// The earliest time at which a timer of the store runs, if one is set. The owner wakes at that time and
    /// calls [`HoverStore::run_due`].
    pub fn due(&self) -> Option<Instant> {
        self.timers
            .iter()
            .flatten()
            .chain(self.settle_due.values())
            .min()
            .copied()
    }

    /// Runs the timers that are due at `now`, in the order in which they fell due, and gives the store the
    /// time. Ardia's store starts these with `setTimeout`.
    pub fn run_due(&mut self, now: Instant) {
        self.now = now;
        while let Some(step) = self.next_due(now) {
            match step {
                Step::Timer(timer) => {
                    self.timers[timer as usize] = None;
                    match timer {
                        Timer::Show => {
                            if let Some((window_id, target, mine)) = self.pending_show.take() {
                                self.show(&window_id, target, mine);
                            }
                        }
                        Timer::Hide => self.hide_card(),
                        // `holdFor`: the card gives up on the row when the pointer is still off it.
                        Timer::Aim => {
                            if !self.card.pointer_on {
                                let next = self.take_waiting();
                                self.arrive(next);
                            }
                        }
                    }
                }
                Step::Settle(window_id) => self.settle_when_still(&window_id),
            }
        }
    }

    fn next_due(&self, now: Instant) -> Option<Step> {
        let timer = self.timers.iter().enumerate().filter_map(|(i, due)| {
            (*due)
                .filter(|due| *due <= now)
                .map(|due| (due, Step::Timer(TIMERS[i])))
        });
        let settle = self.settle_due.iter().filter_map(|(window_id, due)| {
            (*due <= now).then_some((*due, Step::Settle(window_id.clone())))
        });
        timer
            .chain(settle)
            .min_by_key(|(due, _)| *due)
            .map(|(_, step)| step)
    }
}

/// `cellHovered` (`hoverController.ts:72`): the pointer is over the cell, and no panel covers the rows of its
/// window.
pub fn cell_hovered(cell: &RowHoverCell, rows_covered: bool) -> bool {
    cell.hovered() && !rows_covered
}

fn hover_kind(kind: TargetKind) -> HoverKind {
    match kind {
        TargetKind::Tab => HoverKind::Tab,
        TargetKind::Folder => HoverKind::Folder,
        TargetKind::Live => HoverKind::Live,
        TargetKind::Group => HoverKind::Group,
    }
}

impl RowAnchors for HoverStore {
    fn register_row(&mut self, window: &str, id: &str, anchor: Anchor) {
        self.anchors
            .insert((window.to_owned(), id.to_owned()), anchor);
    }

    fn measure_row(&self, window: &str, id: &str) -> Option<Anchor> {
        self.anchors
            .get(&(window.to_owned(), id.to_owned()))
            .cloned()
    }
}

impl HoverFeed for HoverStore {
    fn hover(&self) -> Option<Hover> {
        self.hover.clone()
    }

    fn rows_covered(&self, window: &str) -> bool {
        self.covered.contains(window)
    }

    fn hover_held(&self, window: &str) -> bool {
        self.hover_held.contains(window)
    }

    fn sliding(&self, window: &str) -> bool {
        self.sliding(window)
    }

    fn set_hover_space(&mut self, window: &str, height: f32) {
        self.content_heights.insert(window.to_owned(), height);
    }
}
