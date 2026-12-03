// Ported from ardia apps/browser/src/components/peek/PeekOverlay.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PeekOverlay`: the peeks of a window, each a floating card with its scrim, its frame, its Peek bar, its page and
//! its side buttons, and the placeholder data that stands in for the peek store.
//!
//! Changes from Ardia:
//! - The stage is the window under the tab strip, where the content card of Ardia is. The overlay layer is the last
//!   child of the window column, so the stage is placed from the rects of the layer and of the window.
//! - The card moves in Rune, not in the native `PeekStage`: it enters on a scale from the link (the affine
//!   entrance; Rune has no Genie mesh), or fades under Reduce Motion; the timings are [`PEEK_MOTION`]. Rune lets
//!   a transition scale no lower than 0.5, so the entrance starts there, not at `startScale`.
//! - A pinch scales the card about its centre on the rubber band of `PeekMotion`, not along the rectangles of the
//!   native stage.
//! - The page draws at its rest rectangle in the card (the whole stage in full screen): the native stage scales a
//!   tab-size page into it.
//! - The zoomed corner (A-090) is not built: Ardia passes no `zoom`, so its path is dead.
//! - `PageCoverGate` is not built: the page under a peek is a placeholder block until the page host lands.
//! - shortcut: the backdrop is the theme's window tint without the grain and the vibrancy, as Little Ardia's;
//!   upgrade when the kit ports `WindowBackdrop`.
//! - Rune gives a screen no timer, so the poll hook of the host calls [`poll`]: it begins each shown card and asks
//!   again after 16 ms while the page is not ready, at most 30 times.
//! - The store, the page view, the actions and the settings are the placeholders [`DemoPeeks`], [`PlaceholderPage`],
//!   [`RecordingHost`] and [`PeekSettings`] until `ria_state::peek`, `ria-surface` and `ria_state::settings` land.
//!   A full screen tab is known only when it is a listed peek.
//! - Closing the last peek closes the route, and the next open of the route shows the demo again.
//! - A card ends its toolbar preview when its peek is done. Ardia also ends it when the card unmounts.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ria_core::omnibox::omnibox::breadcrumb;
use ria_state::shared::window_layout::CARD_INSET;
use rune::{
    Color, Cx, El, GesturePhase, Icon, Key, KeyEvent, MagnifyEvent, Spring, SpringPair, Transition,
    Tx, Vec2, col, el, icon,
};

use super::geometry::{
    PeekLayoutInput, PeekRect, PeekStageGeometry, SideRoom, peek_geometry, peek_rest_scale,
};
use super::page_top::peeks_page_top;
use super::tokens::{PEEK_MOTION, peek_scrim, pinch_follow_scale};
use crate::commands::shortcuts::with_shortcut;
use crate::host::{Host, STRIP_HEIGHT};
use crate::little_ardia::placeholder::TabRow;
use crate::little_ardia::small_chrome::{SMALL_INSET, SmallBar, SmallBarButton, page_label};
use crate::little_ardia::tokens::{
    SMALL_BAR_BUTTON, SMALL_BAR_HEIGHT, small_bar_hit, small_window_frame, small_window_radius,
};
use crate::route::Route;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconLook, Lit};
use crate::ui::floating::Panel;
use crate::ui::motion::pinch::{PinchMotion, PinchOutcome, PinchPhase, pinch_spring, pinch_step};
use crate::ui::motion::reduce_motion;
use crate::ui::primitives::Text;
use crate::ui::theme::theme::layout::card_radius;
use crate::ui::theme::{ShadowLevel, hairline, shadow, space, use_theme};

/// The id of the browser window the placeholder peeks belong to.
pub const WINDOW: &str = "main";
/// The layout keys of the shell: the window root and the overlay layer.
const LAYOUT_WINDOW: &str = "window";
const LAYOUT_LAYER: &str = "overlays";
/// The layout key of the stage.
const STAGE: &str = "peek-stage";
const SIDE_GAP: f32 = space::M;
const BEGIN_RETRIES: u32 = 30;
const BEGIN_RETRY: Duration = Duration::from_millis(16);
const SIDE_ROOM: f32 = SMALL_BAR_BUTTON + 2.0 * SIDE_GAP;
/// `arrow.up.left.and.arrow.down.right` on the kit's 16-unit grid: the kit's symbol table has no such name.
static OPEN_AS_TAB: Icon = Icon {
    name: "ria-peek-open-as-tab",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 7V2.5H7M2.5 2.5L7 7M13.5 9V13.5H9M13.5 13.5L9 9"/></g>"#,
};

/// One peek of a window (`Peek` of `state/peek/peek.ts`), with the URL and the title of its tab.
#[derive(Clone, Debug, PartialEq)]
pub struct PeekModel {
    pub tab_id: String,
    /// The tab the link was in.
    pub source_id: String,
    pub url: String,
    pub title: String,
    /// Where the link was, in the points of the stage.
    pub from: Option<[f64; 2]>,
    /// The peek is the full screen tab of its window.
    pub fullscreen: bool,
}

/// The peeks of each window (`useWindowPeeks`, `usePeekDonors`).
pub trait PeekList {
    fn peeks(&self, window_id: &str) -> Vec<PeekModel>;
    /// The tab of a peek that moved to another window while its motion still runs here.
    fn donor(&self, window_id: &str) -> Option<String>;
}

/// The placeholder store: one peek of `example.com` over the active tab.
#[derive(Clone, Debug, Default)]
pub struct DemoPeeks {
    pub peeks: Vec<PeekModel>,
}

impl DemoPeeks {
    /// One peek opened from `source_id` by a link at `from`.
    pub fn demo(source_id: &str, from: [f64; 2]) -> DemoPeeks {
        DemoPeeks {
            peeks: vec![PeekModel {
                tab_id: "peek-1".into(),
                source_id: source_id.into(),
                url: "https://example.com/".into(),
                title: "Example Domain".into(),
                from: Some(from),
                fullscreen: false,
            }],
        }
    }
}

impl PeekList for DemoPeeks {
    fn peeks(&self, _window_id: &str) -> Vec<PeekModel> {
        self.peeks.clone()
    }
    fn donor(&self, _window_id: &str) -> Option<String> {
        None
    }
}

/// The page of a peek at `rect` (the `page` prop of `PeekOverlay`).
pub trait PeekPage {
    fn page(&self, tab_id: &str, rect: PeekRect, shown: bool, fullscreen: bool) -> El;
}

/// A card-coloured block with the title of the tab, in place of the page view of `ria-surface`.
pub struct PlaceholderPage;

impl PeekPage for PlaceholderPage {
    fn page(&self, tab_id: &str, _rect: PeekRect, _shown: bool, _fullscreen: bool) -> El {
        let title = with(|f| {
            f.list
                .as_ref()
                .and_then(|l| l.peeks.first())
                .filter(|p| p.tab_id == tab_id)
                .map_or_else(String::new, |p| p.title.clone())
        });
        let theme = use_theme();
        el().w_full()
            .h_full()
            .fill(theme.card)
            .center()
            .child(Text::new(title).lines(1).build())
    }
}

/// How the card entered (`Entrance` of `PeekMotion.swift`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    Genie,
    Affine,
    Fade,
}

/// How the motion of a peek ended (`Outcome` of `PeekMotion.swift`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Closed,
    Promoted,
}

/// The actions of `state/peek/actions.ts` and the telemetry notes the overlay sends.
pub trait PeekHost {
    fn dismiss(&mut self, window: &str);
    fn open_as_tab(&mut self, window: &str);
    fn promote_now(&mut self, window: &str, tab: &str);
    fn open_split(&mut self, window: &str);
    fn finish(&mut self, tab: &str);
    /// `PeekStage.begin`: whether the page is ready and the motion began.
    fn begin(&mut self, generation: u64, animated: bool) -> bool;
    fn register_motion(&mut self, window: &str, tab: &str);
    fn preview_toolbar(&mut self, window: &str, tab: &str, source: &str);
    fn end_toolbar_preview(&mut self, window: &str, tab: &str);
    fn note_entrance(&mut self, entrance: Entrance, fallback: bool, ready_timed_out: bool);
    fn note_pinch(&mut self, outcome: PinchOutcome);
    fn note_done(&mut self, outcome: Outcome);
}

/// Records each call. `begin` answers no `not_ready` times, then yes.
#[derive(Clone, Debug, Default)]
pub struct RecordingHost {
    pub calls: Vec<String>,
    pub not_ready: u32,
}

impl PeekHost for RecordingHost {
    fn dismiss(&mut self, window: &str) {
        self.calls.push(format!("dismiss {window}"));
    }
    fn open_as_tab(&mut self, window: &str) {
        self.calls.push(format!("open as tab {window}"));
    }
    fn promote_now(&mut self, window: &str, tab: &str) {
        self.calls.push(format!("promote {window} {tab}"));
    }
    fn open_split(&mut self, window: &str) {
        self.calls.push(format!("open split {window}"));
    }
    fn finish(&mut self, tab: &str) {
        self.calls.push(format!("finish {tab}"));
    }
    fn begin(&mut self, generation: u64, animated: bool) -> bool {
        self.calls
            .push(format!("begin {generation} animated={animated}"));
        if self.not_ready > 0 {
            self.not_ready -= 1;
            return false;
        }
        true
    }
    fn register_motion(&mut self, window: &str, tab: &str) {
        self.calls.push(format!("register {window} {tab}"));
    }
    fn preview_toolbar(&mut self, window: &str, tab: &str, source: &str) {
        self.calls
            .push(format!("preview toolbar {window} {tab} {source}"));
    }
    fn end_toolbar_preview(&mut self, window: &str, tab: &str) {
        self.calls
            .push(format!("end toolbar preview {window} {tab}"));
    }
    fn note_entrance(&mut self, entrance: Entrance, fallback: bool, ready_timed_out: bool) {
        self.calls.push(format!(
            "entrance {entrance:?} fallback={fallback} timed_out={ready_timed_out}"
        ));
    }
    fn note_pinch(&mut self, outcome: PinchOutcome) {
        self.calls.push(format!("pinch {outcome:?}"));
    }
    fn note_done(&mut self, outcome: Outcome) {
        self.calls.push(format!("done {outcome:?}"));
    }
}

/// `PeekButtons`: where the buttons of the peek show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeekButtons {
    #[default]
    Left,
    Right,
    Top,
}

/// The settings the overlay reads: `peekButtons`, `splitViewAvailable` and `usePeekSplitFull`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeekSettings {
    pub buttons: PeekButtons,
    pub split_available: bool,
    pub split_full: bool,
}

impl Default for PeekSettings {
    fn default() -> Self {
        PeekSettings {
            buttons: PeekButtons::Left,
            split_available: true,
            split_full: false,
        }
    }
}

/// How a card shows (`donor` and `shown` of `PeekCard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sight {
    /// Its source tab is not active, or another tab fills the screen.
    Hidden,
    /// It left the store while its motion still runs here.
    Donor,
    /// It shows and takes its gestures.
    Live,
}

/// The refs and the motion values of one card (`PeekCard`'s `useRef`s and its stage).
#[derive(Clone, Copy, Debug)]
struct Card {
    generation: u64,
    /// `openedBefore`: the card mounted hidden, so it shows without an entrance.
    opened_before: bool,
    tries: u32,
    started: bool,
    entered: bool,
    magnification: f32,
    scale: f32,
}

impl Card {
    fn new(generation: u64, opened_before: bool) -> Card {
        Card {
            generation,
            opened_before,
            tries: 0,
            started: false,
            entered: false,
            magnification: 0.0,
            scale: 1.0,
        }
    }
}

/// The placeholder state of the overlay.
#[derive(Default)]
pub struct Fixture {
    /// `None` until the overlay first draws: the demo opens from the tab that is active then.
    pub list: Option<DemoPeeks>,
    pub host: RecordingHost,
    pub settings: PeekSettings,
    /// Reduce Motion as the last view read it.
    reduce: bool,
    /// The peeks listed last, for a donor that leaves the list (`known`).
    known: Vec<PeekModel>,
    cards: HashMap<String, Card>,
    generations: u64,
    /// The peeks that links opened, for their tab ids.
    opened: u64,
}

thread_local! {
    static PEEK: RefCell<Fixture> = RefCell::new(Fixture::default());
}

/// Run `f` on the placeholder state.
pub fn with<R>(f: impl FnOnce(&mut Fixture) -> R) -> R {
    PEEK.with(|x| f(&mut x.borrow_mut()))
}

/// `openPeek` of `state/peek/actions.ts` for a link: a peek of `url` over the tab `source_id`, entering from `from`
/// (stage points). It takes the place of the peek that the tab had.
pub fn open_link(source_id: &str, url: &str, from: Option<[f64; 2]>) {
    with(|f| {
        f.opened += 1;
        let list = f.list.get_or_insert_with(DemoPeeks::default);
        list.peeks.retain(|p| p.source_id != source_id);
        list.peeks.push(PeekModel {
            tab_id: format!("link-peek-{}", f.opened),
            source_id: source_id.into(),
            url: url.into(),
            title: url.into(),
            from,
            fullscreen: false,
        });
    });
}

/// The listed peeks and a donor that left the list while its motion runs (`PeekOverlay.tsx:61-68`):
/// `(peek, donor)`.
fn listed(
    peeks: Vec<PeekModel>,
    donor: Option<&str>,
    known: &[PeekModel],
) -> Vec<(PeekModel, bool)> {
    let donated = donor
        .filter(|d| !peeks.iter().any(|p| p.tab_id == *d))
        .and_then(|d| known.iter().find(|p| p.tab_id == d))
        .cloned();
    let mut out: Vec<_> = peeks.into_iter().map(|p| (p, false)).collect();
    out.extend(donated.map(|p| (p, true)));
    out
}

/// A peek shows over its active source tab unless another tab fills the screen; a donor always shows
/// (`PeekOverlay.tsx:79`).
fn sight_of(
    peek: &PeekModel,
    donor: bool,
    active: Option<&str>,
    fullscreen_tab: Option<&str>,
) -> Sight {
    if donor {
        Sight::Donor
    } else if active == Some(peek.source_id.as_str())
        && fullscreen_tab.is_none_or(|t| t == peek.tab_id)
    {
        Sight::Live
    } else {
        Sight::Hidden
    }
}

/// The peeks to draw with how each one shows (`PeekOverlay.tsx:61-83`). The full screen tab is a listed peek:
/// Ardia reads it from the window.
fn listed_now(f: &mut Fixture, active: Option<&str>) -> Vec<(PeekModel, Sight)> {
    let peeks = f
        .list
        .as_ref()
        .map(|l| listed(l.peeks(WINDOW), l.donor(WINDOW).as_deref(), &f.known))
        .unwrap_or_default();
    f.known = peeks.iter().map(|(p, _)| p.clone()).collect();
    let fullscreen = peeks
        .iter()
        .find(|(p, _)| p.fullscreen)
        .map(|(p, _)| p.tab_id.clone());
    peeks
        .into_iter()
        .map(|(peek, donor)| {
            let sight = sight_of(&peek, donor, active, fullscreen.as_deref());
            (peek, sight)
        })
        .collect()
}

/// `sideRoomFor`.
fn side_room_for(buttons: PeekButtons) -> SideRoom {
    let room = f64::from(SIDE_ROOM);
    SideRoom {
        left: if buttons == PeekButtons::Left {
            room
        } else {
            0.0
        },
        right: if buttons == PeekButtons::Right {
            room
        } else {
            0.0
        },
    }
}

/// What a peek button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Split,
    Tab,
    Close,
}

struct PeekButton {
    icon: &'static str,
    tooltip: String,
    disabled: bool,
    press: Press,
}

/// `peekButtonList`.
fn peek_button_list(settings: PeekSettings) -> Vec<PeekButton> {
    let mut list = Vec::with_capacity(3);
    if settings.split_available {
        list.push(PeekButton {
            icon: "rectangle.split.2x1",
            tooltip: "Open in Split View".into(),
            disabled: settings.split_full,
            press: Press::Split,
        });
    }
    list.push(PeekButton {
        icon: "arrow.up.left.and.arrow.down.right",
        tooltip: with_shortcut("Open as Tab", Some("⌘O")),
        disabled: false,
        press: Press::Tab,
    });
    list.push(PeekButton {
        icon: "xmark",
        tooltip: "Close (Esc)".into(),
        disabled: false,
        press: Press::Close,
    });
    list
}

/// The face of a button whose symbol the kit lacks.
fn face(icon_name: &str) -> Option<El> {
    (icon_name == "arrow.up.left.and.arrow.down.right").then(|| {
        el().size(16.0, 16.0)
            .center()
            .child(icon(&OPEN_AS_TAB, 15.0).color(use_theme().icon))
    })
}

/// `PeekOverlay`. The stage is the window under the tab strip; its size is the `width` and the `height` of Ardia.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let [wx, wy, ww, wh] = cx.layout(LAYOUT_WINDOW).unwrap_or_default();
    let [lx, ly, lw, lh] = cx.layout(LAYOUT_LAYER).unwrap_or_default();
    let [width, height] = [ww, wh - STRIP_HEIGHT];
    let stage = el().key(STAGE).pin(
        Some(wx - lx),
        Some(wy + STRIP_HEIGHT - ly),
        Some((lx + lw) - (wx + ww)),
        Some((ly + lh) - (wy + wh)),
    );
    if width <= 0.0 || height <= 0.0 {
        return stage.inert();
    }
    let active = state.tabs().into_iter().find(|t| t.active).map(|t| t.key);
    let reduce = reduce_motion().unwrap_or_else(|| cx.system_reduced_motion());
    let (listed, settings, waiting) = with(|f| {
        f.reduce = reduce;
        f.list.get_or_insert_with(|| {
            DemoPeeks::demo(
                active.as_deref().unwrap_or_default(),
                [
                    f64::from(width) / 2.0 - 40.0,
                    f64::from(height) / 2.0 + 24.0,
                ],
            )
        });
        let mut listed = Vec::new();
        let mut waiting = false;
        for (peek, sight) in listed_now(f, active.as_deref()) {
            let generation = f.generations + 1;
            let card = *f
                .cards
                .entry(peek.tab_id.clone())
                .or_insert_with(|| Card::new(generation, sight == Sight::Hidden));
            f.generations = f.generations.max(card.generation);
            waiting |= sight == Sight::Live && !card.started;
            listed.push((peek, sight, card));
        }
        (listed, f.settings, waiting)
    });
    if listed.is_empty() {
        return stage.inert();
    }
    let cards = listed
        .into_iter()
        .map(|(peek, sight, card)| {
            let geometry = peek_geometry(&PeekLayoutInput {
                width: f64::from(width),
                height: f64::from(height),
                page_top: peeks_page_top(&peek.url, false),
                bar: f64::from(SMALL_BAR_HEIGHT),
                inset: CARD_INSET,
                rest_radius: f64::from(card_radius()),
                pane_radius: f64::from(card_radius()),
                from: peek.from,
                fullscreen: peek.fullscreen,
                page_at_tab_size: true,
                side_room: side_room_for(settings.buttons),
            });
            peek_card::<S>(
                &peek,
                sight,
                &geometry,
                settings,
                reduce,
                card,
                &PlaceholderPage,
            )
        })
        .collect::<Vec<_>>();
    let stage = stage
        .focusable(true)
        .autofocus()
        .on_key(|s: &mut S, key: &KeyEvent, _: &mut Tx| on_key(s, key))
        .children(cards);
    if waiting {
        // No timer in a screen: this asks for the first poll that begins the card.
        stage.child(
            el().key("peek-begin")
                .pin(Some(0.0), Some(0.0), None, None)
                .size(1.0, 1.0)
                .inert()
                .on_visible(|_: &mut S, shown: bool, tx: &mut Tx| {
                    if shown {
                        tx.wake_after(Duration::ZERO);
                    }
                }),
        )
    } else {
        stage
    }
}

/// Esc and ⌘W close the peek, ⌘O opens it as a tab.
fn on_key<S: Host>(s: &mut S, key: &KeyEvent) -> bool {
    let m = &key.mods;
    let cmd = m.cmd && !m.shift && !m.alt && !m.ctrl;
    let press = match &key.key {
        Key::Escape => Press::Close,
        Key::Text(t) if cmd && t.eq_ignore_ascii_case("w") => Press::Close,
        Key::Text(t) if cmd && t.eq_ignore_ascii_case("o") => Press::Tab,
        _ => return false,
    };
    run(s, press);
    true
}

/// A press on a peek button or its key, on the top peek of the window while it shows. A hidden peek has no
/// registered stage, so the actions of Ardia do nothing for it.
fn run<S: Host>(s: &mut S, press: Press) {
    let active = s.tabs().into_iter().find(|t| t.active).map(|t| t.key);
    let tab = with(|f| {
        let tab = f.list.as_ref().and_then(|l| l.peeks.last())?.tab_id.clone();
        let shown = listed_now(f, active.as_deref())
            .iter()
            .any(|(p, sight)| p.tab_id == tab && *sight != Sight::Hidden);
        if !shown {
            return None;
        }
        match press {
            Press::Split => f.host.open_split(WINDOW),
            Press::Tab => f.host.open_as_tab(WINDOW),
            Press::Close => f.host.dismiss(WINDOW),
        }
        Some(tab)
    });
    let Some(tab) = tab else { return };
    match press {
        Press::Split => {}
        Press::Tab => done(s, &tab, Outcome::Promoted),
        Press::Close => done(s, &tab, Outcome::Closed),
    }
}

/// `onPeekDone`: `closed` finishes the peek, any other outcome promotes it; then the card unmounts and ends its
/// toolbar preview. The last peek closes the route.
fn done<S: Host>(s: &mut S, tab: &str, outcome: Outcome) {
    let last = with(|f| {
        // The card leaves with its peek, so a second outcome finds none (`seen.done`).
        if f.cards.remove(tab).is_none() {
            return false;
        }
        f.host.note_done(outcome);
        match outcome {
            Outcome::Closed => f.host.finish(tab),
            Outcome::Promoted => f.host.promote_now(WINDOW, tab),
        }
        f.host.end_toolbar_preview(WINDOW, tab);
        let Some(list) = f.list.as_mut() else {
            return false;
        };
        list.peeks.retain(|p| p.tab_id != tab);
        if !list.peeks.is_empty() {
            return false;
        }
        f.list = None;
        f.known.clear();
        true
    });
    if last {
        s.ui_mut().overlays.retain(|r| *r != Route::Peek);
    }
}

/// What one attempt to begin a card did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Begin {
    /// The card is begun already, ran out of tries, or has no card.
    Skipped,
    /// The page is not ready: ask again.
    Retry,
    /// The motion began.
    Started,
}

/// `begin` (`PeekOverlay.tsx:160-170`): one attempt for a shown card. A page that is not ready is asked again on
/// the next poll, at most `BEGIN_RETRIES` times. Once begun, the card registers its close and promote handles and
/// records its entrance once.
fn begin(f: &mut Fixture, tab: &str) -> Begin {
    let Some(card) = f.cards.get_mut(tab) else {
        return Begin::Skipped;
    };
    if card.started || card.tries > BEGIN_RETRIES {
        return Begin::Skipped;
    }
    card.tries += 1;
    if !f.host.begin(card.generation, !card.opened_before) {
        return if card.tries <= BEGIN_RETRIES {
            Begin::Retry
        } else {
            Begin::Skipped
        };
    }
    card.started = true;
    f.host.register_motion(WINDOW, tab);
    if !card.entered {
        card.entered = true;
        // The Genie mesh fell back to the affine entrance, and the page was ready in time.
        let entrance = if f.reduce {
            Entrance::Fade
        } else {
            Entrance::Affine
        };
        f.host
            .note_entrance(entrance, entrance != Entrance::Fade, false);
    }
    Begin::Started
}

/// The poll hook of the host: it begins each card that shows and is not begun yet, and asks for the next poll
/// while a page is not ready. It returns true when a card began, so the view runs again.
pub fn poll<S: Host>(s: &S, tx: &mut Tx) -> bool {
    if !with(|f| f.list.is_some() && f.cards.values().any(|c| !c.started)) {
        return false;
    }
    let active = s.tabs().into_iter().find(|t| t.active).map(|t| t.key);
    with(|f| {
        let mut changed = false;
        for (peek, sight) in listed_now(f, active.as_deref()) {
            if sight != Sight::Live {
                continue;
            }
            match begin(f, &peek.tab_id) {
                Begin::Retry => tx.wake_after(BEGIN_RETRY),
                Begin::Started => changed = true,
                Begin::Skipped => {}
            }
        }
        changed
    })
}

/// The pinch of one card over the placeholder state.
struct CardPinch<'a> {
    tab: &'a str,
    source: &'a str,
    grow: f32,
    reduce: bool,
    tx: &'a mut Tx,
    outcome: Option<Outcome>,
}

impl CardPinch<'_> {
    fn set_scale(&self, scale: f32) {
        with(|f| {
            if let Some(card) = f.cards.get_mut(self.tab) {
                card.scale = scale;
            }
        });
    }
}

impl PinchMotion for CardPinch<'_> {
    fn reduce(&self) -> bool {
        self.reduce
    }
    fn idle(&self) -> bool {
        with(|f| f.cards.get(self.tab).is_none_or(|c| !c.started))
    }
    fn begin(&mut self) {
        self.tx.instant();
    }
    fn follow(&mut self, magnification: f32) {
        self.tx.instant();
        self.set_scale(pinch_follow_scale(magnification, self.grow));
    }
    fn settle(&mut self) {
        self.set_scale(1.0);
    }
    fn open(&mut self) {
        with(|f| {
            f.host.preview_toolbar(WINDOW, self.tab, self.source);
            f.host.note_pinch(PinchOutcome::Open);
        });
        self.outcome = Some(Outcome::Promoted);
    }
    fn close(&mut self) {
        with(|f| f.host.note_pinch(PinchOutcome::Close));
        self.outcome = Some(Outcome::Closed);
    }
}

/// `onPeekPinch`: the magnification of one gesture follows the fingers; past the thresholds it opens or closes.
fn on_magnify<S: Host>(
    s: &mut S,
    peek: &PeekModel,
    grow: f32,
    reduce: bool,
    ev: MagnifyEvent,
    tx: &mut Tx,
) -> bool {
    let phase = match ev.phase {
        GesturePhase::Began => PinchPhase::Began,
        GesturePhase::Moved => PinchPhase::Changed,
        GesturePhase::Ended => PinchPhase::Ended,
    };
    let Some(magnification) = with(|f| {
        let card = f.cards.get_mut(&peek.tab_id)?;
        let before = if phase == PinchPhase::Began {
            0.0
        } else {
            card.magnification
        };
        card.magnification = before + ev.delta;
        Some(card.magnification)
    }) else {
        return false;
    };
    let mut motion = CardPinch {
        tab: &peek.tab_id,
        source: &peek.source_id,
        grow,
        reduce,
        tx,
        outcome: None,
    };
    pinch_step(&mut motion, phase, magnification);
    if let Some(outcome) = motion.outcome {
        done(s, &peek.tab_id, outcome);
    }
    true
}

/// `PeekCard`: the scrim and the side buttons, then the card with its frame, its bar and its page. A hidden card
/// draws at no opacity and takes no input.
fn peek_card<S: Host>(
    peek: &PeekModel,
    sight: Sight,
    g: &PeekStageGeometry,
    settings: PeekSettings,
    reduce: bool,
    card: Card,
    page: &dyn PeekPage,
) -> El {
    let layer = el()
        .key(format!("peek:{}", peek.tab_id))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(scrim::<S>(peek, settings, g.card))
        .child(peek_stage::<S>(
            peek, sight, g, settings, reduce, card, page,
        ));
    if sight == Sight::Hidden {
        layer.opacity(0.0).inert()
    } else {
        layer
    }
}

/// The first block of the stage of `PeekCard`: the scrim that closes the peek, and under the card the side
/// buttons, unless the peek is full screen or its buttons show at the top (`PeekOverlay.tsx:218-236`).
fn scrim<S: Host>(peek: &PeekModel, settings: PeekSettings, card: PeekRect) -> El {
    let theme = use_theme();
    let spring = Spring::new(PEEK_MOTION.scrim_response, 0.0);
    let close = peek.tab_id.clone();
    let mut block = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(
        el().key("peek-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(card_radius())
            .fill(peek_scrim(theme.dark))
            .role("button")
            .label("Close Peek")
            .transition(Transition::opacity().springs(SpringPair::new(spring, spring)))
            .on_press(move |s: &mut S| {
                with(|f| f.host.dismiss(WINDOW));
                done(s, &close, Outcome::Closed);
            }),
    );
    if !peek.fullscreen && settings.buttons != PeekButtons::Top {
        let [x, y, w, _] = [card.x, card.y, card.width, card.height].map(|v| v as f32);
        let left = if settings.buttons == PeekButtons::Left {
            x - SIDE_GAP - SMALL_BAR_BUTTON
        } else {
            x + w + SIDE_GAP
        };
        let mut buttons = peek_button_list(settings);
        buttons.reverse();
        block = block.child(
            col()
                .absolute(left, y + (SMALL_BAR_HEIGHT - SMALL_BAR_BUTTON) / 2.0)
                .gap(SIDE_GAP)
                .children(
                    buttons
                        .into_iter()
                        .map(side_button::<S>)
                        .collect::<Vec<_>>(),
                ),
        );
    }
    block
}

/// `PeekStage` with what it holds: the card frame with its bar, and the page. The scale of the card follows the
/// pinch, and a live peek that is not full screen takes the gesture (`PeekOverlay.tsx:197-241`).
fn peek_stage<S: Host>(
    peek: &PeekModel,
    sight: Sight,
    g: &PeekStageGeometry,
    settings: PeekSettings,
    reduce: bool,
    card: Card,
    page: &dyn PeekPage,
) -> El {
    let theme = use_theme();
    let c = g.card;
    let page_rect = if peek.fullscreen { g.page } else { g.rest };
    let background = if sight == Sight::Donor {
        Color::TRANSPARENT
    } else {
        theme.card
    };
    let buttons = if settings.buttons == PeekButtons::Top {
        peek_button_list(settings)
    } else {
        Vec::new()
    };
    let content = page.page(
        &peek.tab_id,
        page_rect,
        sight != Sight::Hidden,
        peek.fullscreen,
    );
    let mut stage = el()
        .key("peek-card")
        .absolute(c.x as f32, c.y as f32)
        .size(c.width as f32, c.height as f32)
        .scale(card.scale)
        .scale_motion(pinch_spring())
        .child(card_chrome::<S>(peek, buttons))
        .child(page_layer(page_rect, c, background, content));
    if !card.opened_before {
        stage = stage.transition(entrance(g, reduce));
    }
    if sight == Sight::Live && !peek.fullscreen {
        let peek = peek.clone();
        let grow = (1.0 / peek_rest_scale(g)) as f32;
        stage = stage.on_magnify(move |s: &mut S, ev: MagnifyEvent, tx: &mut Tx| {
            on_magnify(s, &peek, grow, reduce, ev, tx)
        });
    }
    stage
}

/// `PeekPageLayer`: the page at `rect` of the stage, inside the card at `card`, over `background`.
fn page_layer(rect: PeekRect, card: PeekRect, background: Color, page: El) -> El {
    el().absolute((rect.x - card.x) as f32, (rect.y - card.y) as f32)
        .size(rect.width as f32, rect.height as f32)
        .fill(background)
        .child(page)
}

/// The entrance of the card: a scale from the link, or a fade under Reduce Motion (C-014 to C-023).
fn entrance(g: &PeekStageGeometry, reduce: bool) -> Transition {
    if reduce {
        let fade = Spring::new(PEEK_MOTION.fade_seconds, 0.0);
        return Transition::opacity().springs(SpringPair::new(fade, fade));
    }
    let (c, s) = (g.card, g.source);
    let anchor = Vec2::new(
        ((s.x + s.width / 2.0 - c.x) / c.width) as f32,
        ((s.y + s.height / 2.0 - c.y) / c.height) as f32,
    );
    Transition::scale_anchor(PEEK_MOTION.start_scale, anchor)
        .allow_small_scale()
        .springs(SpringPair::new(
            Spring::new(PEEK_MOTION.genie_response, 0.0),
            Spring::new(PEEK_MOTION.genie_close_response, 0.0),
        ))
}

/// `PeekCardChrome`: the shadow, the backdrop with the Peek bar, the inner rim and the outer rim one hairline
/// outside the card.
fn card_chrome<S: Host>(peek: &PeekModel, buttons: Vec<PeekButton>) -> El {
    let theme = use_theme();
    let frame = small_window_frame(theme.dark);
    let radius = small_window_radius();
    let shadow = ShadowLevel {
        color: Color::BLACK,
        opacity: Some((frame.shadow_opacity, frame.shadow_opacity)),
        panel_share: None,
        radius: frame.shadow_radius,
        offset: frame.shadow_offset,
    };
    let [top, bottom] = theme.window_tint;
    let full = |e: El| e.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let line = hairline::PANEL;
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(full(Panel::new(radius).border(None).shadow(shadow).build()))
        .child(
            full(el())
                .clip_rounded(radius)
                .child(
                    full(el()).linear_gradient(std::f32::consts::PI, [(0.0, top), (1.0, bottom)]),
                )
                .child(peek_bar::<S>(peek, buttons)),
        )
        .child(
            full(el())
                .radius(radius)
                .border(line, frame.inner_rim)
                .inert(),
        )
        .child(
            el().pin(Some(-line), Some(-line), Some(-line), Some(-line))
                .radius(radius + line)
                .border(line, frame.outer_rim)
                .inert(),
        )
}

/// `PeekSideButtons`: one 28 point capsule on a tooltip shadow.
fn side_button<S: Host>(b: PeekButton) -> El {
    let theme = use_theme();
    let mut button = IconButton::new(b.icon)
        .look(IconLook::Row)
        .hit(small_bar_hit())
        .capsule()
        .disabled(b.disabled)
        .tooltip(b.tooltip);
    if let Some(face) = face(b.icon) {
        button = button.child(face);
    }
    let mut button = button.build(&theme, &Lit::new(true), |_: &mut S, _| {}, None);
    if !b.disabled {
        let press = b.press;
        button = button.on_press(move |s: &mut S| run(s, press));
    }
    el().size(SMALL_BAR_BUTTON, SMALL_BAR_BUTTON)
        .child(
            Panel::new(SMALL_BAR_BUTTON / 2.0)
                .shadow(shadow::TOOLTIP)
                .build()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        )
        .child(button)
}

/// `PeekBar`: the small bar with "Peek: <host>", and the buttons when they show at the top.
fn peek_bar<S: Host>(peek: &PeekModel, buttons: Vec<PeekButton>) -> El {
    let host = if peek.url.is_empty() {
        String::new()
    } else {
        breadcrumb(&peek.url, None)
            .map(|b| b.host)
            .unwrap_or_default()
    };
    let label = if host.is_empty() {
        "Peek".to_owned()
    } else {
        format!("Peek: {host}")
    };
    let tab = TabRow {
        id: peek.tab_id.clone(),
        url: peek.url.clone(),
        title: peek.title.clone(),
        custom_title: None,
        favicon: None,
        profile: "default".into(),
        loading: None,
        insecure: false,
    };
    let mut bar = SmallBar::new(SMALL_INSET);
    bar.field = Some(page_label(&tab, false, Some(&label), None));
    bar.buttons = buttons
        .into_iter()
        .map(|b| {
            let press = b.press;
            SmallBarButton {
                icon: b.icon,
                face: face(b.icon),
                tooltip: b.tooltip,
                disabled: b.disabled,
                on_press: Rc::new(move |s: &mut S, _: &mut Tx| run(s, press)),
            }
        })
        .collect();
    bar.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peek(tab: &str, source: &str) -> PeekModel {
        PeekModel {
            tab_id: tab.into(),
            source_id: source.into(),
            url: String::new(),
            title: String::new(),
            from: None,
            fullscreen: false,
        }
    }

    #[test]
    fn a_donor_stays_listed_while_it_left_the_store() {
        let known = [peek("a", "s"), peek("b", "s")];
        let l = listed(vec![peek("a", "s")], Some("b"), &known);
        assert_eq!(l, vec![(peek("a", "s"), false), (peek("b", "s"), true)]);
        let l = listed(vec![peek("a", "s")], Some("a"), &known);
        assert_eq!(
            l,
            vec![(peek("a", "s"), false)],
            "a listed donor is listed once"
        );
    }

    #[test]
    fn a_peek_shows_over_its_active_source_unless_another_tab_fills_the_screen() {
        let p = peek("p", "s");
        assert_eq!(sight_of(&p, false, Some("s"), None), Sight::Live);
        assert_eq!(sight_of(&p, false, Some("t"), None), Sight::Hidden);
        assert_eq!(sight_of(&p, false, Some("s"), Some("other")), Sight::Hidden);
        assert_eq!(sight_of(&p, false, Some("s"), Some("p")), Sight::Live);
        assert_eq!(
            sight_of(&p, true, None, Some("other")),
            Sight::Donor,
            "a donor always shows"
        );
    }

    #[test]
    fn a_page_that_is_not_ready_is_asked_again_up_to_30_times() {
        let tries = |not_ready: u32| {
            with(|f| {
                *f = Fixture::default();
                f.list = Some(DemoPeeks::demo("tab", [400.0, 300.0]));
                f.host.not_ready = not_ready;
                f.cards.insert("peek-1".into(), Card::new(0, false));
                let mut again = 0;
                let last = loop {
                    let last = begin(f, "peek-1");
                    if last != Begin::Retry {
                        break last;
                    }
                    again += 1;
                    assert!(again <= BEGIN_RETRIES, "the tries never end");
                };
                (again, last, f.cards["peek-1"].started, f.host.calls.len())
            })
        };
        assert_eq!(tries(3), (3, Begin::Started, true, 6));
        assert_eq!(tries(u32::MAX), (30, Begin::Skipped, false, 31));
    }

    #[test]
    fn the_buttons_list_split_tab_and_close_and_the_side_room_follows_the_setting() {
        let icons = |s| {
            peek_button_list(s)
                .into_iter()
                .map(|b| (b.press, b.disabled))
                .collect::<Vec<_>>()
        };
        let full = PeekSettings {
            split_full: true,
            ..PeekSettings::default()
        };
        assert_eq!(
            icons(full),
            vec![
                (Press::Split, true),
                (Press::Tab, false),
                (Press::Close, false)
            ]
        );
        let no_split = PeekSettings {
            split_available: false,
            ..PeekSettings::default()
        };
        assert_eq!(
            icons(no_split),
            vec![(Press::Tab, false), (Press::Close, false)]
        );
        assert_eq!(peek_button_list(full)[1].tooltip, "Open as Tab (⌘O)");
        assert_eq!(side_room_for(PeekButtons::Left).left, 44.0);
        assert_eq!(side_room_for(PeekButtons::Top), SideRoom::default());
    }
}
