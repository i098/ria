// Ported from ardia apps/browser/src/state/sidebar/switcher.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The session of the tab switcher (`switcher.ts`) over a placeholder source of tabs.
//!
//! - [`SwitcherSource`] is what the switcher reads and writes: the stores `state/sidebar/sidebarUi`,
//!   `state/sidebar/switcher` and `state/browser/model` replace [`PlaceholderSwitcher`] through
//!   [`set_switcher_source`].
//! - The session (`sidebarUi().switcher` and the module state of `switcher.ts`) is thread-local, as the store of
//!   Ardia is global. Its handlers take the host state, so that the end of a session takes
//!   [`Route::TabSwitcher`] off the overlay layer.
//!
//! Changes from Ardia:
//! - The 70 ms mount and the 140 ms show are one Rune entrance: the panel mounts at once and waits
//!   [`SHOW_AFTER_MS`] before it shows (`El::enter_delay` in `overlay.rs`). A session knows the clock of its show,
//!   so a hover or a commit before it reads `visible` as `false`.
//! - Rune gives each real pointer move to the card under the pointer, so there is no 50 ms poll of
//!   `switcherPointerMoved`: a move sets [`Model::pointer_moved`], a keyboard move clears it.
//! - Telemetry (`noteTabSwitcher*`) and `rememberPicture` have no port.
//! - The picture of a tab is a decoded Rune [`Pixels`]; Ardia keeps base64 JPEG text and decodes it in `<Image>`.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use ria_state::browser::tab_title;
use ria_state::shared::custom_icon::symbol_icon;
use rune::{Pixels, Tx};

use super::scroll::{SCROLL_KEY, revealed};
use crate::favicon::{FaviconProps, PlaceholderFavicons, favicon};
use crate::host::Host;
use crate::route::Route;
use crate::sidebar::kit::placeholder::{FaviconRequest, IconImages};

/// The favicons of the cards: the placeholder favicon source (`favicon::PlaceholderFavicons`) in the mode of the
/// window, which the favicon store replaces.
pub struct SwitcherImages(pub bool);

impl IconImages for SwitcherImages {
    fn favicon(&self, request: FaviconRequest<'_>) -> rune::El {
        let props = FaviconProps {
            url: request.url.into(),
            favicon: request.favicon.map(str::to_owned),
            size: request.size,
            profile_id: request.profile_id.map(str::to_owned),
            direct: request.direct,
            opacity: request.opacity,
            fallback_color: request.fallback_color,
        };
        favicon(&*PlaceholderFavicons::themed(self.0), &props)
    }
}

/// The window of the placeholder. Ria draws one browser window per Rune layer.
pub const WINDOW: &str = "w1";
/// `MOUNT_AFTER_MS` (`switcher.ts:17`): Rune mounts at once, see the module notes.
pub const MOUNT_AFTER_MS: u64 = 70;
/// `SHOW_AFTER_MS` (`switcher.ts:18`).
pub const SHOW_AFTER_MS: u64 = 140;

/// A tab as the switcher reads it (`useTab`, `useTabLive(...).themeColor`, `lastPicture`).
#[derive(Clone, Debug, Default)]
pub struct SwitcherTab {
    pub id: String,
    pub title: String,
    /// `tab.url || tab.pinnedUrl`.
    pub url: String,
    pub favicon: Option<String>,
    pub custom_icon: Option<String>,
    pub profile_id: Option<String>,
    /// The theme colour of the page, as the page gives it.
    pub theme_color: Option<String>,
    /// The last picture of the page. An empty image is a picture that is not decoded yet.
    pub picture: Option<Pixels>,
    /// Asleep, sleeping or unloaded (`isAsleep`, `isSleeping`, `isPageUnloaded`).
    pub asleep: bool,
}

impl SwitcherTab {
    /// `tabTitle(tab)` (`model.ts:216`).
    pub fn display_title(&self) -> String {
        tab_title(&self.url, &self.title, None)
    }
}

/// What the switcher reads and writes. A store slice replaces [`PlaceholderSwitcher`].
pub trait SwitcherSource {
    /// `sessionTabIds(state, windowId, SESSION_START)`: the tabs of the window, the most recent first.
    fn session_tab_ids(&self, window: &str) -> Vec<String>;
    /// `activeTabId(state, windowId)`.
    fn active_tab(&self, window: &str) -> Option<String>;
    fn tab(&self, id: &str) -> Option<SwitcherTab>;
    /// `state.activate(id)`.
    fn activate(&mut self, id: &str);
    /// `closeTab(id)`.
    fn close(&mut self, id: &str);
    /// `useBrowser.subscribe` and `useLifecycle.subscribe`: `callback` runs after each change of the tabs.
    fn subscribe_changes(&mut self, callback: Box<dyn Fn()>);
}

/// The placeholder tabs: a fixed recent list in one window, which the switcher changes in memory.
pub struct PlaceholderSwitcher {
    tabs: Vec<SwitcherTab>,
    listeners: Vec<Box<dyn Fn()>>,
}

impl PlaceholderSwitcher {
    pub fn new(tabs: Vec<SwitcherTab>) -> Self {
        PlaceholderSwitcher {
            tabs,
            listeners: Vec::new(),
        }
    }

    fn changed(&self) {
        for listener in &self.listeners {
            listener();
        }
    }

    /// Put a tab to sleep or wake it, as the lifecycle store does.
    pub fn set_asleep(&mut self, id: &str, asleep: bool) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.asleep = asleep;
            self.changed();
        }
    }
}

impl SwitcherSource for PlaceholderSwitcher {
    fn session_tab_ids(&self, _window: &str) -> Vec<String> {
        self.tabs.iter().map(|t| t.id.clone()).collect()
    }

    fn active_tab(&self, _window: &str) -> Option<String> {
        self.tabs.first().map(|t| t.id.clone())
    }

    fn tab(&self, id: &str) -> Option<SwitcherTab> {
        self.tabs.iter().find(|t| t.id == id).cloned()
    }

    /// The active tab is the most recent one, so it moves to the front.
    fn activate(&mut self, id: &str) {
        if let Some(at) = self.tabs.iter().position(|t| t.id == id) {
            let tab = self.tabs.remove(at);
            self.tabs.insert(0, tab);
            self.changed();
        }
    }

    fn close(&mut self, id: &str) {
        self.tabs.retain(|t| t.id != id);
        self.changed();
    }

    fn subscribe_changes(&mut self, callback: Box<dyn Fn()>) {
        self.listeners.push(callback);
    }
}

/// A page picture: the theme colour as a header band over a white page with grey lines of text.
fn page_picture(header: [u8; 3]) -> Pixels {
    let pixels = Pixels::new();
    let (w, h) = page_size();
    pixels.set(w, h, page_rgba(header));
    pixels
}

fn page_size() -> (u32, u32) {
    (320, 200)
}

fn page_rgba(header: [u8; 3]) -> Vec<u8> {
    let (w, h) = page_size();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let line = y >= 48 && (y - 48) % 18 < 7 && x >= 24 && x < 24 + 272 - (y * 7 % 90);
            let px = if y < 30 {
                header
            } else if line {
                [0xD8, 0xDA, 0xDE]
            } else {
                [0xFF, 0xFF, 0xFF]
            };
            rgba.extend_from_slice(&[px[0], px[1], px[2], 0xFF]);
        }
    }
    rgba
}

/// The picture of a tab that the page takes after the switcher opens: empty, then set from another thread after
/// `delay`, which wakes the window that shows it.
fn late_picture(header: [u8; 3], delay: Duration) -> Pixels {
    let pixels = Pixels::new();
    let late = pixels.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let (w, h) = page_size();
        late.set(w, h, page_rgba(header));
    });
    pixels
}

/// The 8 placeholder tabs, the most recent first: real sites, one blank tab, one custom icon, three pastel theme
/// colours, two tabs with no picture and one whose picture comes late.
pub fn placeholder_switcher_tabs() -> Vec<SwitcherTab> {
    let tab = |id: &str, title: &str, url: &str| SwitcherTab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        profile_id: Some("default".into()),
        ..Default::default()
    };
    vec![
        SwitcherTab {
            theme_color: Some("#0D1117".into()),
            picture: Some(page_picture([0x0D, 0x11, 0x17])),
            ..tab(
                "t1",
                "i098/ria: Ardia in Rust and Rune",
                "https://github.com/i098/ria",
            )
        },
        SwitcherTab {
            theme_color: Some("#FDE2E4".into()),
            picture: Some(page_picture([0xFD, 0xE2, 0xE4])),
            ..tab("t2", "Hacker News", "https://news.ycombinator.com/")
        },
        SwitcherTab {
            picture: Some(late_picture(
                [0xF5, 0xF5, 0xF7],
                Duration::from_millis(1200),
            )),
            ..tab(
                "t3",
                "Apple Developer Documentation",
                "https://developer.apple.com/documentation/",
            )
        },
        tab("t4", "", ""),
        SwitcherTab {
            custom_icon: Some(symbol_icon("star.fill")),
            theme_color: Some("#E2ECE9".into()),
            picture: Some(page_picture([0xE2, 0xEC, 0xE9])),
            ..tab(
                "t5",
                "Linear: Ria milestone 1",
                "https://linear.app/i098/project/ria",
            )
        },
        SwitcherTab {
            theme_color: Some("#DFE7FD".into()),
            ..tab(
                "t6",
                "rune - Rust docs",
                "https://docs.rs/rune/latest/rune/",
            )
        },
        SwitcherTab {
            theme_color: Some("#FF0000".into()),
            picture: Some(page_picture([0xFF, 0x00, 0x00])),
            ..tab(
                "t7",
                "Rust in 100 Seconds - YouTube",
                "https://www.youtube.com/watch?v=5C_HPTJg5ek",
            )
        },
        SwitcherTab {
            picture: Some(page_picture([0xF8, 0xF9, 0xFA])),
            ..tab(
                "t8",
                "Web browser - Wikipedia",
                "https://en.wikipedia.org/wiki/Web_browser",
            )
        },
    ]
}

/// `sidebarUi().switcher` (`switcher.ts:38`), with the clock of its show in place of the timers.
#[derive(Clone, Debug, PartialEq)]
pub struct Switcher {
    pub window_id: String,
    pub ids: Vec<String>,
    pub index: usize,
    /// The [`Tx::clock`] at which the panel shows; `f64::NEG_INFINITY` for a switcher that shows at once.
    pub shows_at: f64,
}

impl Switcher {
    /// `mounted`: the Rune panel mounts with the session.
    pub fn mounted(&self) -> bool {
        true
    }

    /// `visible` at the clock `now`.
    pub fn visible(&self, now: f64) -> bool {
        now >= self.shows_at
    }

    /// Whether the panel waits for its show when it mounts.
    pub fn delayed(&self) -> bool {
        self.shows_at.is_finite()
    }
}

/// `placeholder_switcher_state`: a switcher over the placeholder tabs that is mounted and visible, at `index`.
pub fn placeholder_switcher_state(index: usize) -> Switcher {
    let ids = with_source(|s| s.session_tab_ids(WINDOW));
    Switcher {
        window_id: WINDOW.into(),
        index: index.min(ids.len().saturating_sub(1)),
        ids,
        shows_at: f64::NEG_INFINITY,
    }
}

/// The session and the module state of `switcher.ts`.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub switcher: Option<Switcher>,
    /// `hoveredRow`.
    pub hovered: Option<usize>,
    /// The pointer moved since the switcher opened or since the last keyboard move (`switcherPointerMoved` and
    /// `!pointerStale`).
    pub pointer_moved: bool,
    /// The scroll offset of the row and the width of its viewport, as the overlay last drew them.
    pub offset: f32,
    pub viewport: f32,
    /// The session ended (a commit, a cancel or its last tab closed): the overlay draws nothing until the next step.
    pub ended: bool,
}

thread_local! {
    static MODEL: RefCell<Model> = RefCell::new(Model::default());
    static SOURCE: RefCell<Box<dyn SwitcherSource>> = RefCell::new(subscribed(Box::new(PlaceholderSwitcher::new(placeholder_switcher_tabs()))));
    static TABS_CHANGED: Cell<bool> = const { Cell::new(false) };
}

fn subscribed(mut source: Box<dyn SwitcherSource>) -> Box<dyn SwitcherSource> {
    source.subscribe_changes(Box::new(|| TABS_CHANGED.with(|c| c.set(true))));
    source
}

/// Replace the source of tabs of this thread.
pub fn set_switcher_source(source: Box<dyn SwitcherSource>) {
    SOURCE.with(|s| *s.borrow_mut() = subscribed(source));
    TABS_CHANGED.with(|c| c.set(true));
}

/// Read or change the source of tabs.
pub fn with_source<R>(f: impl FnOnce(&mut dyn SwitcherSource) -> R) -> R {
    SOURCE.with(|s| f(s.borrow_mut().as_mut()))
}

/// Read or change the session.
pub fn with_model<R>(f: impl FnOnce(&mut Model) -> R) -> R {
    MODEL.with(|m| f(&mut m.borrow_mut()))
}

/// The session the overlay draws: the switcher, with its tabs synced. A route that shows with no session (it opened
/// through `RIA_OPEN`) starts [`placeholder_switcher_state`] at index 1.
pub fn current() -> Option<Switcher> {
    sync_tabs();
    with_model(|m| {
        if m.switcher.is_none() && !m.ended {
            m.switcher = Some(placeholder_switcher_state(1)).filter(|s| s.ids.len() >= 2);
        }
        m.switcher.clone()
    })
}

/// `switcherStep` (`switcher.ts:28-49`): open the switcher of the window, or move it when it is open. A window
/// with fewer than 2 session tabs opens nothing.
pub fn switcher_step<S: Host>(state: &mut S, backward: bool, tx: &mut Tx) {
    if with_model(|m| m.switcher.is_some()) {
        return move_switcher(if backward { -1 } else { 1 }, tx);
    }
    let ids = with_source(|s| s.session_tab_ids(WINDOW));
    if ids.len() < 2 {
        return;
    }
    let index = if backward { ids.len() - 1 } else { 1 };
    with_model(|m| {
        *m = Model {
            switcher: Some(Switcher {
                window_id: WINDOW.into(),
                ids,
                index,
                shows_at: tx.clock() + SHOW_AFTER_MS as f64 / 1000.0,
            }),
            ..Model::default()
        }
    });
    tx.wake_after(Duration::from_millis(SHOW_AFTER_MS));
    state.ui_mut().open(Route::TabSwitcher);
}

/// `syncSwitcherTabs` (`switcher.ts:57-74`): drop the tabs that closed, left the window or fell asleep; keep the
/// selected tab selected, else clamp the index. It runs after a change of the source.
pub fn sync_tabs() {
    if !TABS_CHANGED.with(|c| c.replace(false)) {
        return;
    }
    let window = with_source(|s| s.session_tab_ids(WINDOW));
    let alive =
        |id: &String| with_source(|s| s.tab(id)).is_some_and(|t| !t.asleep) && window.contains(id);
    with_model(|m| {
        let Some(s) = m.switcher.as_mut() else {
            return;
        };
        let ids: Vec<String> = s.ids.iter().filter(|id| alive(id)).cloned().collect();
        if ids.len() == s.ids.len() {
            return;
        }
        if ids.is_empty() {
            *m = Model {
                ended: true,
                ..Model::default()
            };
            return;
        }
        let selected = ids.iter().position(|id| *id == s.ids[s.index]);
        s.index = selected.unwrap_or(s.index.min(ids.len() - 1));
        s.ids = ids;
        m.hovered = None;
        m.pointer_moved = false;
    });
}

/// `moveSwitcher` (`switcher.ts:90-103`): step the selection, wrapping; the pointer must move again before it
/// selects.
pub fn move_switcher(step: isize, tx: &mut Tx) {
    let Some(index) = with_model(|m| {
        let s = m.switcher.as_ref()?;
        m.pointer_moved = false;
        Some(s.index as isize + step)
    }) else {
        return;
    };
    focus_row(index, true, tx);
}

/// `focusSwitcherRow` (`switcher.ts:105-110`): select the row at `index`, wrapping at the ends.
pub fn focus_row(index: isize, keyboard: bool, tx: &mut Tx) {
    with_model(|m| {
        if let Some(s) = m.switcher.as_mut() {
            s.index = index.rem_euclid(s.ids.len() as isize) as usize;
        }
    });
    reveal(tx, keyboard);
}

/// Bring the selected card into full view by the smallest scroll: on an index change, at the
/// first offset of the row and after a resize (`TabSwitcher.tsx:66`, `:86-92`, `:110-114`).
/// A card in full view, or a row that does not overflow, does not scroll. A keyboard move glides;
/// a hover, the first layout and a resize jump.
pub fn reveal(tx: &mut Tx, keyboard: bool) {
    let Some(x) = with_model(|m| {
        let s = m.switcher.as_ref()?;
        let next = revealed(s.index, m.offset, m.viewport);
        ((next - m.offset).abs() >= 0.5 && m.viewport > 0.0).then(|| {
            m.offset = next;
            next
        })
    }) else {
        return;
    };
    if keyboard {
        tx.scroll_to(SCROLL_KEY, x, 0.0);
    } else {
        tx.scroll_to_instant(SCROLL_KEY, x, 0.0);
    }
}

/// `hoverSwitcherRow` (`switcher.ts:112-120`) on enter, `leaveSwitcherRow` (`:132-134`) on leave.
pub fn hover_row(index: usize, inside: bool) {
    with_model(|m| {
        if inside {
            m.hovered = Some(index);
        } else if m.hovered == Some(index) {
            m.hovered = None;
        }
    });
}

/// A real pointer move over the card at `index`: once the switcher shows, the card takes the selection.
pub fn pointer_moved(index: usize, tx: &mut Tx) {
    let focus = with_model(|m| {
        let s = m.switcher.as_ref()?;
        if !s.visible(tx.clock()) {
            return None;
        }
        m.hovered = Some(index);
        m.pointer_moved = true;
        (s.index != index).then_some(index)
    });
    if let Some(index) = focus {
        focus_row(index as isize, false, tx);
    }
}

/// `pointedRow` (`switcher.ts:141-143`).
fn pointed_row(m: &Model, now: f64) -> Option<usize> {
    let s = m.switcher.as_ref()?;
    m.hovered
        .filter(|&row| s.visible(now) && m.pointer_moved && row < s.ids.len())
}

/// `closeSwitcherRow` (`switcher.ts:145-154`): close the pointed tab, else the selected one, and keep the switcher
/// open on the tabs left.
pub fn close_row(tx: &mut Tx) {
    let Some(id) = with_model(|m| {
        let row = pointed_row(m, tx.clock()).or(m.switcher.as_ref().map(|s| s.index))?;
        m.switcher.as_ref()?.ids.get(row).cloned()
    }) else {
        return;
    };
    with_source(|s| s.close(&id));
    sync_tabs();
}

/// `commitSwitcher` (`switcher.ts:156-166`): end the switcher and activate the tab at `index`, else the pointed
/// tab, else the selected one. An asleep tab or a tab that left the window stays as it is.
pub fn commit<S: Host>(state: &mut S, index: Option<usize>, tx: &mut Tx) {
    let Some((window, id)) = with_model(|m| {
        let pointed = pointed_row(m, tx.clock());
        let s = m.switcher.as_ref()?;
        Some((
            s.window_id.clone(),
            s.ids.get(index.or(pointed).unwrap_or(s.index)).cloned(),
        ))
    }) else {
        return;
    };
    end(state);
    let Some(id) = id else { return };
    with_source(|s| {
        let open = s.session_tab_ids(&window).contains(&id);
        let awake = s.tab(&id).is_some_and(|t| !t.asleep);
        if open && awake && s.active_tab(&window).as_deref() != Some(id.as_str()) {
            s.activate(&id);
        }
    });
}

/// `cancelSwitcher` (`switcher.ts:168-170`): end the switcher with no change.
pub fn cancel<S: Host>(state: &mut S) {
    end(state);
}

/// `endSwitcher` (`switcher.ts:172-181`): clear the session and take the overlay off.
fn end<S: Host>(state: &mut S) {
    with_model(|m| {
        *m = Model {
            ended: true,
            ..Model::default()
        }
    });
    state.ui_mut().overlays.retain(|r| *r != Route::TabSwitcher);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(index: usize) {
        set_switcher_source(Box::new(PlaceholderSwitcher::new(
            placeholder_switcher_tabs(),
        )));
        with_model(|m| {
            *m = Model {
                switcher: Some(placeholder_switcher_state(index)),
                ..Model::default()
            }
        });
    }

    fn ids() -> Vec<String> {
        with_model(|m| m.switcher.clone().unwrap().ids)
    }

    fn index() -> usize {
        with_model(|m| m.switcher.as_ref().unwrap().index)
    }

    #[test]
    fn the_placeholder_has_eight_tabs_with_the_cases_a_card_draws() {
        let tabs = placeholder_switcher_tabs();
        assert_eq!(tabs.len(), 8);
        assert_eq!(tabs.iter().filter(|t| t.url.is_empty()).count(), 1);
        assert_eq!(tabs.iter().filter(|t| t.custom_icon.is_some()).count(), 1);
        assert_eq!(tabs.iter().filter(|t| t.picture.is_none()).count(), 2);
        assert_eq!(tabs[3].display_title(), "New Tab");
    }

    #[test]
    fn a_closed_or_sleeping_tab_leaves_and_the_selection_stays_on_its_tab() {
        fresh(4);
        with_source(|s| s.close("t2"));
        sync_tabs();
        assert_eq!(ids().len(), 7);
        assert_eq!(ids()[index()], "t5");
        // The selected tab itself goes: the index clamps.
        fresh(7);
        with_source(|s| s.close("t8"));
        sync_tabs();
        assert_eq!(index(), 6);
    }

    #[test]
    fn the_placeholder_state_shows_at_once_at_index_one() {
        fresh(1);
        let s = with_model(|m| m.switcher.clone().unwrap());
        assert!(s.mounted() && s.visible(0.0) && !s.delayed());
        assert_eq!(s.index, 1);
    }
}
