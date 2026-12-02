// Ported from ardia apps/browser/src/state/tabs/chromeTabs.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Rune tab strip layer of the browser window (issues #101, #153).
//!
//! Ardia draws its tab strip in the page layer (`apps/browser/src/state/tabs/chromeTabs.ts`) and sends an Arrange command
//! with `sendTabStripCommand` (`chromeTabs.ts:159`, `send` at `:176-179`; `packages/ardiacore/src/tabs.ts:54-56`).
//! `TabsModule.swift:43-44` hands it to `ArdiaTabStrip.command`. Ria draws the strip as a Rune layer around the native
//! page (`ria-surface`) and sends the same Arrange command to [`WindowHost::strip_command`].
//!
//! Changes from Ardia:
//! - The strip projects every tab of the browser window (issue #101). Ardia's strip is a projection of the `tabs.strip`
//!   transaction (`chromeTabs.ts:87-93`, `TabStrips.snapshot`). Ria reads the same tab list, activity and pin record from
//!   the window and [`TabStrips`](crate::tabs::ardia_tab_strip::TabStrips), polls it every [`POLL`], and redraws on a change.
//!   Ardia pushes a transaction on each change; the host has no change event for tabs opened outside the strip yet.
//! - A tab that has no strip key gets `tab:<browser id>` and its own page as its registry view, as the launch tab gets
//!   `launch`. Ardia's page layer chooses its own keys.
//! - A press on a tab sends `activate`; a press on its pin button sends `arrange` with the pinned tabs first
//!   (`chromeTabs.ts:143-159`), and the reply sets the button. A press on its close button closes the tab. Ardia closes
//!   through `tabs.close`; Ria calls `Tab::close`. The last tab has no effect, so the window keeps a page.
//! - The active tab is tracked in the layer: the first read marks the first tab, a press sets it, and it stays until a
//!   press or a close changes it. Known limit: the engine has no active-tab getter that Ria fills. `TabStrips::active`
//!   is set only by `TabStrips::activated`, which no Ria code calls, and `Window::activate_tab` keeps no record. A tab that
//!   becomes active outside the strip, such as a foreground open, does not move the active mark until it is pressed.
//! - Changes from Ardia (#110): every tab's page stays mounted in the page slot, not hidden; a page view paints only while it is visible, and it takes no clicks then, as in Ardia's sibling panes (`Surface::mount_page`).
//! - The page slot follows the active tab through `Surface::set_page`; Ardia shows each tab's page in its own page layer.
//! - A restored window layout keeps its cover and cached picture. `ria-surface` `Surface::set_page` always moves the page
//!   from the cover into the `page` slot below the strip, so the restored page rect is not kept. The cover stays behind
//!   the page as a placeholder. Keeping the page in its cover needs a `ria-surface` call that leaves the page's parent.
//! - The strip saves the window's ordered tab URLs, pins, and selection to the admitted profile. The existing poll
//!   records page navigation and tab changes outside the native controls. Shutdown saves the last complete strip,
//!   because the engine can start to close tabs before shutdown.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSApplication, NSBackingStoreType, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use ria_core::omnibox::omnibox::resolve_input;
use ria_engine::call::{ActionQueue, main_queue};
use ria_engine::types::{Number, TabStripCommand};
use ria_surface::{WindowHost as Surface, WindowSpec};
use ria_ui::commands::dispatch::{Outcome, click};
use ria_ui::commands::menu_state::menu_state;
use ria_ui::commands::source::{CommandSource, Fixture};
use ria_ui::entry;
use ria_ui::host::{
    Host, PAGE_SLOT, Router, STRIP_HEIGHT, STRIP_LEFT, StripAction, TOOLBAR_HEIGHT, TabAction, Ui,
};
use ria_ui::provider::Providers;
use ria_ui::route::Route;
use ria_ui::tabstrip::chips::tokens::{CHIP_PAD_RIGHT, GAP as CHIP_GAP, ITEM_HEIGHT, MAX_CHIP};
use ria_ui::ui::theme::icon_button;
use ria_ui::window::swipe::overlay::NativeSwipe;
use ria_ui::window::swipe::{Phase, SwipeEvent};
use ria_ui::windows::{Kind, WindowKind};
use rune::{AppSpec, Cx, El, Runtime, TextEdit, col, el};

use crate::core::bindings::{Tab, Window};
use crate::tabs::ardia_tab_strip::StripCommandResult;

use super::host_launch::after;
use super::open_shot;
use super::saved_session::{BLANK_URL, StripTab};
use super::window_host::WindowHost;

/// The tab key of the launch tab.
pub const LAUNCH_KEY: &str = "launch";

/// How often the layer reads the tab list of the window.
const POLL: Duration = Duration::from_millis(500);

const TITLE_BAR: f64 = 40.0;
// shortcut: the default search engine is fixed to Google, upgrade when the settings store (slice 2.x) is wired in.
const SEARCH: &str = "https://www.google.com/search?q=%s";

/// The parts of a tab chip in the strip that a press reaches.
#[derive(Clone, Copy)]
pub enum Button {
    Select,
    /// The close button, which shows while the pointer is on the chip.
    Close,
}

/// The window point of the center of a part of the chip at `index`, as the dev `click` action takes it. Every chip
/// is at its widest, as in a window that has room for all its tabs.
pub fn button_center(index: usize, button: Button) -> (f64, f64) {
    let left = f64::from(STRIP_LEFT) + index as f64 * f64::from(MAX_CHIP + CHIP_GAP);
    let x = match button {
        Button::Select => f64::from(MAX_CHIP) / 2.0,
        Button::Close => f64::from(MAX_CHIP - CHIP_PAD_RIGHT - icon_button::XS.box_ / 2.0),
    };
    (left + x, TITLE_BAR + f64::from(STRIP_HEIGHT) / 2.0)
}

/// The window point of the center of the strip's plus (`NewTabButton`), after `tabs` chips at their widest.
pub fn new_tab_center(tabs: usize) -> (f64, f64) {
    let left = f64::from(STRIP_LEFT) + tabs as f64 * f64::from(MAX_CHIP + CHIP_GAP);
    (
        left + f64::from(ITEM_HEIGHT) / 2.0,
        TITLE_BAR + f64::from(STRIP_HEIGHT) / 2.0,
    )
}

/// The controls of the toolbar row, left to right, then the address field.
#[derive(Clone, Copy)]
pub enum Tool {
    Back,
    Forward,
    Reload,
    Address,
}

/// The window point of the center of a toolbar control, as the dev `click` action takes it. The address point is
/// 60 points inside the field, clear of its padding. The toolbar starts at the left inset of the content card.
pub fn toolbar_center(tool: Tool) -> (f64, f64) {
    let at = ria_ui::toolbar::bar::toolbar::geometry(true);
    let x = match tool {
        Tool::Back => at.back,
        Tool::Forward => at.forward,
        Tool::Reload => at.reload,
        Tool::Address => at.url_left + 60.0,
    };
    (
        ria_ui::shell::content_card().inset + f64::from(x),
        TITLE_BAR + f64::from(STRIP_HEIGHT) + f64::from(TOOLBAR_HEIGHT) / 2.0,
    )
}

/// One tab as the strip draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    pub url: String,
    pub title: String,
    pub active: bool,
    pub pinned: bool,
}

impl Row {
    pub(super) fn session_tab(&self) -> StripTab<'_> {
        StripTab {
            key: &self.key,
            url: &self.url,
            pinned: self.pinned,
            active: self.active,
        }
    }
}

/// A press in the strip or the toolbar, as the shell of `ria-ui` sends it.
#[derive(Clone)]
enum Action {
    Strip(StripAction),
    Tab(TabAction),
    /// A context menu opened or closed: the overlay layer over the page shows it.
    Menu(bool),
}

/// What the active tab shows in the toolbar.
#[derive(Clone, Default, PartialEq)]
struct Nav {
    key: String,
    url: String,
    back: bool,
    forward: bool,
}

/// What the chrome layer draws and sends.
#[derive(Default)]
pub struct StripState {
    strip: i32,
    pub(super) rows: Vec<Row>,
    send: Option<Box<dyn Fn(Action)>>,
    /// A press changed the active mark since the last read; the next read reports it.
    touched: bool,
    /// Called with the rows each time they change.
    changed: Option<ChangedFn>,
    save: Option<ChangedFn>,
    nav: Nav,
    /// A tab that a press opened: it becomes active when the next read lists it.
    want_active: Option<String>,
    /// The `ria_state` stores of the window: the tabs and windows stores mirror `rows` before each action, and the
    /// strip reads its groups and splits from the `groups` and `splits` stores.
    app: ria_state::kernel::AppState,
    /// The recently closed tabs, the last closed first, at most [`MAX_CLOSED_TABS`] (`closedTabs`).
    closed: Vec<Row>,
}

type ChangedFn = Rc<dyn Fn(&[Row])>;
type Shared = Rc<RefCell<StripState>>;

/// The state of each Rune layer. The strip state is shared by both layers; the address text and the routes of the
/// `ria-ui` shell belong to the chrome layer (`WindowHost::edit_chrome`).
#[derive(Clone, Default)]
pub(super) struct ChromeState {
    pub(super) strip: Shared,
    pub(super) address: TextEdit,
    pub(super) ui: Ui,
    /// The overlay layer's copy holds the `ui` while a floating overlay shows (issue #533).
    pub(super) owns: bool,
    /// The chrome rects that the floating overlays place themselves by, for the overlay layer's copy.
    anchors: Vec<(&'static str, [f32; 4])>,
    /// The capsule of a native swipe over the page, for the overlay layer's copy (issue #579).
    swipe: NativeSwipe,
    /// The rect of the page slot, for the overlay layer's copy: the capsule draws over it.
    page: Option<[f32; 4]>,
}

/// The live tab list of the window as the `Tabs` provider (#490): the strip and the sidebar read the rows through
/// `Providers::tabs`, like every other screen.
struct LiveTabs(Shared);

impl ria_ui::provider::Tabs for LiveTabs {
    fn tabs(&self) -> Vec<ria_ui::provider::Tab> {
        self.0.borrow().rows.iter().map(provider_tab).collect()
    }

    fn closed(&self) -> Vec<ria_ui::provider::Tab> {
        self.0.borrow().closed.iter().map(provider_tab).collect()
    }
}

fn provider_tab(row: &Row) -> ria_ui::provider::Tab {
    ria_ui::provider::Tab {
        row: ria_ui::provider::Row {
            id: row.key.clone(),
            title: row.title.clone(),
            detail: row.url.clone(),
        },
        window: 1,
        url: row.url.clone(),
        pinned: row.pinned,
        active: row.active,
    }
}

/// `MAX_CLOSED_TABS` (`state/pins/closedTabs.ts:10`).
const MAX_CLOSED_TABS: usize = 50;

/// Puts the rows of `previous` that `rows` no longer has at the front of `closed`, the last one first.
fn record_closed(closed: &mut Vec<Row>, previous: &[Row], rows: &[Row]) {
    for row in previous {
        if !rows.iter().any(|r| r.key == row.key) {
            closed.retain(|c| c.key != row.key);
            closed.insert(
                0,
                Row {
                    active: false,
                    ..row.clone()
                },
            );
        }
    }
    closed.truncate(MAX_CLOSED_TABS);
}

pub(super) type ScriptTarget = (Weak<Surface<ChromeState>>, Option<Retained<NSWindow>>);
/// The Rune layers and the window of one browser window.
type Browser = (Weak<Surface<ChromeState>>, objc2::rc::Weak<NSWindow>);

thread_local! {
    /// The Rune layers and the window of the first browser window, for `script_input`.
    pub(super) static SCRIPTED: RefCell<ScriptTarget> = const { RefCell::new((Weak::new(), None)) };
    /// The Rune layers and the window of each browser window, for the capsule of a native swipe.
    static BROWSERS: RefCell<Vec<Browser>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the layers of the first browser window that opens for `script_input`, and of each one for
/// [`native_swipe`].
fn register_script(surface: &Rc<Surface<ChromeState>>, window: Option<Retained<NSWindow>>) {
    if let Some(window) = &window {
        BROWSERS.with_borrow_mut(|list| {
            list.retain(|(s, _)| s.strong_count() > 0);
            list.push((
                Rc::downgrade(surface),
                objc2::rc::Weak::from_retained(window),
            ));
        });
    }
    SCRIPTED.with(|s| {
        let mut s = s.borrow_mut();
        if s.0.upgrade().is_none() {
            *s = (Rc::downgrade(surface), window);
        }
    });
}

/// How long the capsule stays after the fingers lift: the flick delay and the dismiss fade.
const CAPSULE_FADE: Duration = Duration::from_millis(600);

/// One `onSwipe` event of the native swipe area over a page of `window`, `height` points tall: the overlay layer
/// shows the capsule above the page while the gesture runs and until it faded (`SwipeOverlay.tsx`, issue #579).
pub(super) fn native_swipe(window: &NSWindow, e: &SwipeEvent, height: f32) {
    let surface = BROWSERS.with_borrow(|list| {
        list.iter()
            .find(|(_, w)| w.load().is_some_and(|w| std::ptr::eq(&*w, window)))
            .and_then(|(s, _)| s.upgrade())
    });
    let Some(surface) = surface else {
        return;
    };
    let now = surface.presentation_time().unwrap_or(0.0);
    show_capsule(&surface, |swipe| swipe.step(e, height, now));
    if matches!(e.phase, Phase::Ended | Phase::Cancelled | Phase::Swipe) {
        let surface = Rc::downgrade(&surface);
        after(CAPSULE_FADE, move || {
            if let Some(surface) = surface.upgrade() {
                show_capsule(&surface, NativeSwipe::clear_faded);
            }
        });
    }
}

/// Runs `edit` on the capsule of the overlay layer and shows the layer while the capsule or a context menu shows.
fn show_capsule(surface: &Surface<ChromeState>, edit: impl FnOnce(&mut NativeSwipe)) {
    let Some(shown) = surface.edit_overlay(|overlay| {
        edit(&mut overlay.swipe);
        overlay.swipe.shown()
    }) else {
        return;
    };
    let menu = ria_ui::menus::source::read(|m| m.open.is_some());
    surface.set_overlay_visible(shown || menu);
    surface.mark_dirty(true, true);
}

impl ChromeState {
    /// The state of the browser window's layer, with the live rows of `strip` as its tab provider.
    fn browser(strip: Shared, mut ui: Ui) -> Self {
        ui.providers.set_tabs(Rc::new(LiveTabs(strip.clone())));
        ChromeState {
            strip,
            address: TextEdit::default(),
            ui,
            owns: false,
            anchors: Vec::new(),
            swipe: NativeSwipe::default(),
            page: None,
        }
    }

    fn send(&self, action: Action) {
        if let Some(send) = &self.strip.borrow().send {
            send(action);
        }
    }
}

impl Host for ChromeState {
    fn ui(&self) -> &Ui {
        &self.ui
    }

    fn ui_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }

    fn address(&self) -> &TextEdit {
        &self.address
    }

    fn address_mut(&mut self) -> &mut TextEdit {
        &mut self.address
    }

    fn can_go_back(&self) -> bool {
        self.strip.borrow().nav.back
    }

    fn can_go_forward(&self) -> bool {
        self.strip.borrow().nav.forward
    }

    fn tabs(&self) -> Vec<ria_ui::host::StripTab> {
        let state = self.strip.borrow();
        state
            .rows
            .iter()
            .map(|row| ria_ui::host::StripTab {
                key: row.key.clone(),
                title: row.title.clone(),
                url: row.url.clone(),
                active: row.active,
                pinned: row.pinned,
                group: strip_group(&state.app, &row.key),
                split: split_id(&state.app, &row.key),
            })
            .collect()
    }

    fn strip(&mut self, action: StripAction) {
        // A selected tab shows its page; the next read shows the New Tab page again when that tab is blank.
        if matches!(action, StripAction::Select(_)) && self.ui.router.current() != Route::NewTab {
            self.ui.router.home();
        }
        if apply_store(&self.strip, &action) {
            return;
        }
        self.send(Action::Strip(action));
    }

    fn tab(&mut self, action: TabAction) {
        // A typed address loads in the tab's page, so the page shows in place of the route's screen.
        if matches!(action, TabAction::Go(_)) {
            self.ui.router.home();
        }
        self.send(Action::Tab(action));
    }

    fn context_menu(&mut self, open: bool) {
        self.send(Action::Menu(open));
    }
}

/// The window and profile that the mirror of the live rows uses in the `ria_state` stores.
const STORE_WINDOW: &str = "1";
const STORE_PROFILE: &str = "personal";

/// Writes the live rows into the `tabs` and `windows` stores, and drops the group members and split panes of
/// tabs that closed, so that the `groups` and `splits` actions run on the tabs that the window shows.
fn mirror_rows(app: &mut ria_state::kernel::AppState, rows: &[Row]) {
    use ria_state::browser::{BrowserWindow, Tab, TabPin};
    use std::collections::HashMap;
    let open = |id: &String| rows.iter().any(|r| &r.key == id);
    let tabs: HashMap<String, Tab> = rows
        .iter()
        .map(|r| {
            (
                r.key.clone(),
                Tab {
                    id: r.key.clone(),
                    window_id: STORE_WINDOW.into(),
                    profile_id: STORE_PROFILE.into(),
                    url: r.url.clone(),
                    title: r.title.clone(),
                    pin: r.pinned.then_some(TabPin::Row),
                    ..Tab::default()
                },
            )
        })
        .collect();
    if app.get::<ria_state::tabs::State>().tabs != tabs {
        app.get_mut::<ria_state::tabs::State>().tabs = tabs;
    }
    let window = BrowserWindow {
        id: STORE_WINDOW.into(),
        profile_id: STORE_PROFILE.into(),
        tab_ids: rows.iter().map(|r| r.key.clone()).collect(),
        active_tab_ids: rows
            .iter()
            .find(|r| r.active)
            .map(|r| HashMap::from([(STORE_PROFILE.to_string(), r.key.clone())]))
            .unwrap_or_default(),
        ..BrowserWindow::default()
    };
    let windows = &app.get::<ria_state::windows::State>().windows;
    if windows.get(STORE_WINDOW) != Some(&window) {
        let w = app.get_mut::<ria_state::windows::State>();
        w.windows.insert(STORE_WINDOW.into(), window);
        if !w.window_order.iter().any(|id| id == STORE_WINDOW) {
            w.window_order.push(STORE_WINDOW.into());
        }
    }
    let groups = &app.get::<ria_state::groups::State>().groups;
    if groups.values().any(|g| !g.tab_ids.iter().all(open)) {
        let g = app.get_mut::<ria_state::groups::State>();
        for group in g.groups.values_mut() {
            group.tab_ids.retain(|id| open(id));
        }
        g.groups.retain(|_, group| !group.tab_ids.is_empty());
    }
    let splits = &app.get::<ria_state::splits::State>().splits;
    let whole = |s: &ria_state::browser::SplitView| {
        ria_state::splits::splits::split_tab_ids(s).iter().all(open)
    };
    if !splits.values().all(whole) {
        app.get_mut::<ria_state::splits::State>()
            .splits
            .retain(|_, s| whole(s));
    }
}

/// Runs a group or split pick of the tab menu on the `ria_state` stores (`tabMenu.ts:244-288`), then redraws the
/// strip. Returns false for an action that the engine runs.
fn apply_store(strip: &Shared, action: &StripAction) -> bool {
    use ria_state::{groups, splits};
    let mut state = strip.borrow_mut();
    let StripState { rows, app, .. } = &mut *state;
    mirror_rows(app, rows);
    let mut fx = ria_state::kernel::Effects::default();
    match action {
        StripAction::NewGroup(key) => groups::apply(
            app,
            groups::Action::CreateGroup {
                tab_ids: vec![key.clone()],
                options: None,
            },
            &mut fx,
        ),
        StripAction::Ungroup(key) => groups::apply(
            app,
            groups::Action::RemoveTabsFromGroup {
                tab_ids: vec![key.clone()],
            },
            &mut fx,
        ),
        StripAction::ToggleGroup(id) => {
            let Some(collapsed) = app
                .get::<groups::State>()
                .groups
                .get(id)
                .map(|g| g.collapsed)
            else {
                return true;
            };
            groups::apply(
                app,
                groups::Action::UpdateGroup {
                    id: id.clone(),
                    patch: groups::UpdateGroupPatch {
                        collapsed: Some(!collapsed),
                        ..Default::default()
                    },
                },
                &mut fx,
            );
        }
        // Changes from Ardia: `openAsSplit` opens a new tab as the second pane when the tab is the shown one; the
        // host opens no tab here, so the tab splits with the shown tab, or with the next tab when it is the shown one.
        StripAction::Split(key) => {
            let at = rows.iter().position(|r| &r.key == key);
            let other = rows
                .iter()
                .find(|r| r.active && &r.key != key)
                .or_else(|| {
                    at.and_then(|i| {
                        rows.get(i + 1)
                            .or(i.checked_sub(1).and_then(|j| rows.get(j)))
                    })
                })
                .map(|r| r.key.clone());
            let Some(other) = other else {
                return true;
            };
            splits::apply(
                app,
                splits::Action::CreateSplit {
                    tab_ids: vec![key.clone(), other],
                    orientation: None,
                },
                &mut fx,
            );
        }
        StripAction::Unsplit(key) => splits::apply(
            app,
            splits::Action::RemoveTabFromSplit {
                tab_id: key.clone(),
            },
            &mut fx,
        ),
        _ => return false,
    }
    let (rows, changed) = (state.rows.clone(), state.changed.clone());
    drop(state);
    if let Some(changed) = changed {
        changed(&rows);
    }
    true
}

/// The innermost group that holds `key` (`innermostGroupOf`), as the strip draws its header.
fn strip_group(app: &ria_state::kernel::AppState, key: &str) -> Option<ria_ui::host::StripGroup> {
    use ria_ui::sidebar::kit::tokens::GroupColor;
    let groups = &app.get::<ria_state::groups::State>().groups;
    let g = groups
        .values()
        .filter(|g| g.tab_ids.iter().any(|id| id == key))
        .min_by_key(|g| g.tab_ids.len())?;
    let color = g.color.as_deref().map(|c| match c {
        "grey" => GroupColor::Grey,
        "blue" => GroupColor::Blue,
        "red" => GroupColor::Red,
        "yellow" => GroupColor::Yellow,
        "green" => GroupColor::Green,
        "pink" => GroupColor::Pink,
        "purple" => GroupColor::Purple,
        "cyan" => GroupColor::Cyan,
        "orange" => GroupColor::Orange,
        _ => GroupColor::None,
    });
    Some(ria_ui::host::StripGroup {
        id: g.id.clone(),
        name: g.name.clone(),
        color,
        collapsed: g.collapsed,
        tab_count: g.tab_ids.len(),
    })
}

/// The ID of the split view that holds `key`.
fn split_id(app: &ria_state::kernel::AppState, key: &str) -> Option<String> {
    app.get::<ria_state::splits::State>()
        .splits
        .values()
        .find(|s| {
            ria_state::splits::splits::split_tab_ids(s)
                .iter()
                .any(|id| id == key)
        })
        .map(|s| s.id.clone())
}

/// Ardia shows the New Tab page in place of a blank tab's page; a tab that loads a URL shows its page again. Another
/// route, such as the one `RIA_OPEN` names, stays until the user leaves it.
fn show_new_tab(router: &mut Router, url: &str) {
    match router.current() {
        Route::Home if url == BLANK_URL => router.replace(Route::NewTab),
        Route::NewTab if url != BLANK_URL => router.home(),
        _ => {}
    }
}

/// The overlay layer over the page: the floating overlays, such as the command bar, and the open context menu, which
/// the native page would cover in the chrome layer.
fn overlay(state: &ChromeState, cx: &mut Cx<ChromeState>) -> El {
    let [w, h] = cx.layout_size("overlay").unwrap_or([1360.0, 860.0]);
    let dark = cx.system_dark();
    let shown = state.owns.then(|| ria_ui::shell::overlay(state, dark, cx));
    // Empty copies of the chrome elements that the overlays read with `Cx::layout`.
    let anchors = state
        .anchors
        .iter()
        .map(|&(key, [x, y, w, h])| el().key(key).absolute(x, y).size(w, h));
    let capsule = state.page.and_then(|[x, y, w, h]| {
        let capsule = state.swipe.capsule([w, h])?;
        Some(
            el().key("native-swipe")
                .absolute(x, y)
                .size(w, h)
                .inert()
                .child(capsule),
        )
    });
    col()
        .key("overlay")
        .w_full()
        .h_full()
        .children(anchors)
        .children(shown)
        .children(capsule)
        .children(ria_ui::menus::popup::popup::<ChromeState>([0.0, 0.0, w, h]))
}

/// Move the `ui` to the overlay layer while a floating overlay shows, and back when the last one closes, so the
/// native page does not clip it to the toolbar (issue #533). The layer that holds the `ui` takes the input.
fn sync(chrome: &mut Runtime<ChromeState>, overlay: &mut Runtime<ChromeState>) -> Option<bool> {
    let anchors: Vec<_> = ["window", ria_ui::shell::URL_FIELD, "card"]
        .into_iter()
        .filter_map(|key| Some((key, chrome.presented(key)?.0)))
        .collect();
    overlay.state.page = chrome.presented(PAGE_SLOT).map(|p| p.0);
    let moved = move_ui(&mut chrome.state, &mut overlay.state);
    if overlay.state.owns && overlay.state.anchors != anchors {
        overlay.state.anchors = anchors;
        return moved.or(Some(true));
    }
    moved
}

fn move_ui(chrome: &mut ChromeState, overlay: &mut ChromeState) -> Option<bool> {
    // Only the browser window has a native page over its chrome.
    let floats =
        |ui: &Ui| ui.kind == WindowKind::Browser && ui.overlays.iter().any(ria_ui::shell::floats);
    if floats(&chrome.ui) {
        // A route that the chrome opened, such as Cmd+L from the menu, joins the overlay's routes.
        if overlay.owns {
            for route in chrome
                .ui
                .overlays
                .iter()
                .filter(|r| ria_ui::shell::floats(r))
            {
                overlay.ui.open(route.clone());
            }
        } else {
            overlay.ui = chrome.ui.clone();
            overlay.owns = true;
        }
        chrome.ui.overlays.retain(|r| !ria_ui::shell::floats(r));
        return Some(true);
    }
    if overlay.owns && !floats(&overlay.ui) {
        chrome.ui = overlay.ui.clone();
        overlay.owns = false;
        return Some(false);
    }
    None
}

/// The Rune layers of a window: the `ria-ui` shell over the page slot, and the overlay layer of the context menus.
fn spec() -> WindowSpec<ChromeState> {
    WindowSpec {
        chrome: AppSpec {
            poll: Some(ria_ui::shell::poll::<ChromeState>),
            ..AppSpec::new(
                "Ria strip",
                (1360.0, 860.0),
                ChromeState::default,
                ria_ui::shell::view,
            )
        },
        overlay: AppSpec::new(
            "Ria overlay",
            (1360.0, 860.0),
            ChromeState::default,
            overlay,
        ),
        page_slot: PAGE_SLOT,
        // shortcut: no IME reconversion in the address field, upgrade with the Rune UI text fields (phase 4).
        text_snapshot: |_| None,
        sync,
    }
}

/// A window of its own for a route such as Settings (`settingsWindows.ts:72-90`): the `ria-ui` root of its kind,
/// with no tab and no page. With `background`, the window shows behind the others and takes no focus.
fn utility_window(
    mtm: MainThreadMarker,
    kind: Kind,
    providers: Providers,
    background: bool,
    queue: Rc<ActionQueue>,
) -> Result<(Retained<NSWindow>, Surface<ChromeState>), String> {
    // SAFETY: a new titled window on the main thread; the caller keeps it, so it is not released when closed.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(200.0, 200.0), NSSize::new(860.0, 640.0)),
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        );
        window.setReleasedWhenClosed(false);
        window
    };
    let title = match kind {
        Kind::Settings => "Settings",
        Kind::Import => "Import from Another Browser",
        Kind::LittleArdia => "Ria",
    };
    window.setTitle(&NSString::from_str(title));
    let content = window
        .contentView()
        .ok_or("the window has no content view")?;
    let state = ChromeState {
        ui: Ui {
            kind: WindowKind::Utility(kind),
            providers,
            ..Ui::default()
        },
        ..ChromeState::default()
    };
    let surface = Surface::new(&content, state, spec(), queue)?;
    if background {
        window.orderBack(None);
    } else {
        window.makeKeyAndOrderFront(None);
    }
    Ok((window, surface))
}

/// The keys in the order Ardia's strip sends with `arrange` after a pin press (`chromeTabs.ts:143-159`):
/// pinned tabs first, the toggled tab at the end of that group when it becomes pinned, else at the start of the rest.
/// The count is the number of pinned tabs.
fn arrange_toggle(rows: &[Row], key: &str) -> Option<(Vec<String>, usize)> {
    let target = rows.iter().find(|row| row.key == key)?;
    let others = |pinned| {
        rows.iter()
            .filter(move |row| row.key != key && row.pinned == pinned)
    };
    let mut keys: Vec<_> = others(true).map(|row| row.key.clone()).collect();
    if !target.pinned {
        keys.push(key.to_owned());
    }
    let count = keys.len();
    if target.pinned {
        keys.push(key.to_owned());
    }
    keys.extend(others(false).map(|row| row.key.clone()));
    Some((keys, count))
}

/// The key that becomes active when `key` closes: the next tab, else the previous one.
fn successor(rows: &[Row], key: &str) -> Option<String> {
    let index = rows.iter().position(|row| row.key == key)?;
    rows.get(index + 1)
        .or_else(|| index.checked_sub(1).and_then(|i| rows.get(i)))
        .map(|row| row.key.clone())
}

/// Carry the active mark over to `next`: keep the old active tab if it still exists, else the first.
fn mark_active(previous: &[Row], next: &mut [Row]) {
    let key = previous
        .iter()
        .find(|row| row.active)
        .filter(|old| next.iter().any(|row| row.key == old.key))
        .map(|old| old.key.clone())
        .or_else(|| next.first().map(|row| row.key.clone()));
    for row in next.iter_mut() {
        row.active = Some(&row.key) == key.as_ref();
    }
}

/// Read the rows of the browser window. A tab without a strip key gets one. Return None when the window has no profile.
fn read_rows(host: &WindowHost, previous: &[Row]) -> Option<Vec<Row>> {
    let window = host.main()?;
    let profile = window.active_profile()?;
    let strips = host.strips().borrow();
    let mut rows = Vec::new();
    for tab in window.tabs_for_profile(&profile).iter() {
        if tab.closed() {
            continue;
        }
        let known = host
            .chrome()
            .tab_registry()
            .borrow()
            .app_tab_id(&tab)
            .map(str::to_owned);
        let key = match known {
            Some(key) => key,
            None => {
                let key = format!(
                    "tab:{}",
                    host.chrome().tab_registry().borrow_mut().browser_id(&tab)
                );
                if host.page_for(&tab, &key).is_none() {
                    continue;
                }
                key
            }
        };
        let url = tab.url().to_string();
        let title = tab.title().to_string();
        let title = if title.is_empty() { url.clone() } else { title };
        rows.push(Row {
            key,
            url,
            title,
            active: false,
            pinned: strips.is_pinned(&tab),
        });
    }
    // A window always has a tab; an empty list is a read in the middle of a change.
    if rows.is_empty() {
        return None;
    }
    mark_active(previous, &mut rows);
    Some(rows)
}

/// The strip layer and the surface it owns. Drop it before the engine shuts down.
pub struct StripLayer {
    surface: Rc<Surface<ChromeState>>,
    /// The windows of their own, such as Settings, that `RIA_OPEN` or a menu command opened.
    utility: Rc<RefCell<Vec<Utility>>>,
    state: Shared,
    /// Runs a main menu item id (`main_menu::install`).
    menu: Rc<dyn Fn(&str)>,
}

type Utility = (Kind, Retained<NSWindow>, Rc<Surface<ChromeState>>);

/// Open a window of its own for `kind`, or bring the one that is open to the front.
fn open_utility(
    windows: &RefCell<Vec<Utility>>,
    kind: Kind,
    create: bool,
    providers: &Providers,
    background: bool,
    queue: &Rc<ActionQueue>,
) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if !create {
        if let Some((_, window, _)) = windows.borrow().iter().find(|(open, ..)| *open == kind)
            && !background
        {
            window.makeKeyAndOrderFront(None);
        }
        return;
    }
    match utility_window(mtm, kind, providers.clone(), background, queue.clone()) {
        Ok((window, surface)) => windows.borrow_mut().push((kind, window, Rc::new(surface))),
        Err(error) => eprintln!("[ria] {kind:?} window: {error}"),
    }
}

/// `TabAction` of an entry that runs on the active tab.
fn tab_action(command: entry::Command) -> Option<TabAction> {
    match command {
        entry::Command::NewTab => Some(TabAction::NewTab),
        entry::Command::Back => Some(TabAction::Back),
        entry::Command::Forward => Some(TabAction::Forward),
        entry::Command::Reload => Some(TabAction::Reload),
        _ => None,
    }
}

/// `MenuTarget.dispatch` (`MenuTarget.swift:24-31`): run a main menu item id through `commands::dispatch`.
fn menu_runner(
    surface: Weak<Surface<ChromeState>>,
    windows: Weak<RefCell<Vec<Utility>>>,
    providers: Providers,
    background: bool,
    queue: Rc<ActionQueue>,
) -> Rc<dyn Fn(&str)> {
    Rc::new(move |id| {
        let (Some(surface), Some(windows)) = (surface.upgrade(), windows.upgrade()) else {
            return;
        };
        // shortcut: the menu reads the placeholder command fixture, upgrade when a store fills `CommandSource` (#490).
        let snapshot = Fixture::default().snapshot();
        let menu = menu_state(&snapshot, None);
        match click(&snapshot, &menu, id) {
            Outcome::Route(command, route) => {
                let Some(created) = surface.edit_chrome(|chrome| chrome.ui.command(command)) else {
                    return;
                };
                surface.mark_dirty(true, false);
                if let Some(kind) = Kind::of(&route) {
                    let create = created.is_some();
                    open_utility(&windows, kind, create, &providers, background, &queue);
                }
            }
            Outcome::Tab { command, .. } => {
                if let Some(action) = tab_action(command) {
                    surface.edit_chrome(|chrome| chrome.tab(action));
                }
            }
            Outcome::Standard("std:closeWindow:") => {
                if let Some(mtm) = MainThreadMarker::new()
                    && let Some(window) = NSApplication::sharedApplication(mtm).keyWindow()
                {
                    window.performClose(None);
                }
            }
            outcome => eprintln!("[ria] menu {id}: the host does not run {outcome:?} yet"),
        }
    })
}

impl StripLayer {
    /// Key the launch tab, host the Rune layers in the window, and show the page inside them. The screens read
    /// `providers`. `open` is the route of `RIA_OPEN`: it shows over the page, or in a window of its own.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn install(
        host: &Rc<WindowHost>,
        core: &Window,
        tab: &Tab,
        changed: ChangedFn,
        save: ChangedFn,
        providers: Providers,
        open: Option<Route>,
        background: bool,
    ) -> Result<Self, String> {
        let profile = core.active_profile().ok_or("the window has no profile")?;
        let page = host
            .page_for(tab, LAUNCH_KEY)
            .ok_or("the launch tab has no view")?;
        let state = Rc::new(RefCell::new(StripState {
            strip: core.chrome_window_id_for_profile(&profile),
            changed: Some(changed),
            save: Some(save),
            want_active: Some(LAUNCH_KEY.to_owned()),
            ..StripState::default()
        }));
        let queue = ActionQueue::new();
        let weak_queue = Rc::downgrade(&queue);
        queue.set_waker(move || {
            let queue = weak_queue.clone();
            main_queue::post(Box::new(move || {
                if let Some(queue) = queue.upgrade() {
                    queue.drain();
                }
            }));
        });
        let mut ui = Ui {
            providers: providers.clone(),
            ..Ui::default()
        };
        let shot_name = open.as_ref().map(Route::name);
        let kind = open.and_then(|route| ui.open(route));
        let chrome_state = ChromeState::browser(state.clone(), ui);
        let view = core.host_view();
        let surface = Rc::new(Surface::new(&view, chrome_state, spec(), queue.clone())?);
        register_script(&surface, view.window());
        let utility = Rc::default();
        if let Some(kind) = kind {
            open_utility(&utility, kind, true, &providers, background, &queue);
        }
        let menu = menu_runner(
            Rc::downgrade(&surface),
            Rc::downgrade(&utility),
            providers,
            background,
            queue,
        );
        surface.set_page(Some(&page));
        round_page(&page);
        refresh(host, &surface, &state);
        let (host, surface_weak, state_weak) = (
            Rc::downgrade(host),
            Rc::downgrade(&surface),
            Rc::downgrade(&state),
        );
        state.borrow_mut().send = Some(sender(
            host.clone(),
            surface_weak.clone(),
            state_weak.clone(),
        ));
        poll(host, surface_weak, state_weak);
        if let Some(name) = shot_name {
            let own = Rc::downgrade(&utility);
            open_shot::after_launch(name, view.window(), move || {
                Some(own.upgrade()?.borrow().first()?.1.clone())
            });
        }
        Ok(Self {
            surface,
            utility,
            state,
            menu,
        })
    }

    /// What the main menu runs for an item id. Does nothing after drop.
    pub(super) fn menu_command(&self) -> Box<dyn Fn(&str)> {
        let menu = self.menu.clone();
        Box::new(move |id| menu(id))
    }

    /// Mark every Rune layer of the window, and of its own windows, to draw again. Does nothing after drop.
    pub(super) fn redraw(&self) -> impl Fn() + 'static {
        let (surface, utility) = (Rc::downgrade(&self.surface), Rc::downgrade(&self.utility));
        move || {
            if let Some(surface) = surface.upgrade() {
                surface.mark_dirty(true, false);
            }
            for (_, _, surface) in utility.upgrade().iter().flat_map(|u| u.borrow().clone()) {
                surface.mark_dirty(true, false);
            }
        }
    }

    pub(super) fn save_session(&self, host: &WindowHost) {
        // Keep the last complete strip, but take newer URLs from tabs that are still open.
        let state = self.state.borrow();
        if let Some(save) = &state.save {
            let mut rows = state.rows.clone();
            let registry = host.chrome().tab_registry().borrow();
            for row in &mut rows {
                if let Some(tab) = registry
                    .tab_with_app_id(&row.key)
                    .filter(|tab| !tab.closed())
                {
                    let url = tab.url();
                    if url.length() != 0 {
                        row.url = url.to_string();
                    }
                }
            }
            drop(registry);
            save(&rows);
        }
    }
}

/// The app has no React Native props to tell a page that it shows: the active row is the visible, selected page and
/// every other row is neither. Known limit: Ardia sets these from the pane layout, which Ria does not have.
fn mark_selected(host: &WindowHost, rows: &[Row]) {
    for row in rows {
        let tab = host
            .chrome()
            .tab_registry()
            .borrow()
            .tab_with_app_id(&row.key);
        if let Some(tab) = tab {
            host.set_page_active(&tab, row.active);
        }
    }
}

/// Rounds the bottom corners of a page to the content card of the shell (`TabPane.tsx:135-143` `cardRadius`,
/// `overflow: "hidden"`). The page fills the bottom of the card; its top edge meets the bookmarks bar.
fn round_page(view: &NSView) {
    view.setWantsLayer(true);
    let Some(layer) = view.layer() else { return };
    layer.setMasksToBounds(true);
    // `kCALayerMinXMinYCorner | kCALayerMaxXMinYCorner`, or the `MaxY` pair when the layer's y runs down.
    let bottom: usize = if layer.isGeometryFlipped() {
        4 | 8
    } else {
        1 | 2
    };
    // SAFETY: CALayer takes a CGFloat corner radius and a CACornerMask on macOS.
    unsafe {
        let _: () = msg_send![&*layer, setCornerRadius: ria_ui::shell::content_card().radius];
        let _: () = msg_send![&*layer, setMaskedCorners: bottom];
    }
}

/// Read the tab list again and redraw when it changed. Stop when the layer is gone.
fn refresh(host: &WindowHost, surface: &Surface<ChromeState>, state: &Shared) {
    let (previous, touched, want) = {
        let mut state = state.borrow_mut();
        (
            state.rows.clone(),
            std::mem::take(&mut state.touched),
            state.want_active.clone(),
        )
    };
    let Some(mut rows) = read_rows(host, &previous) else {
        return;
    };
    if let Some(key) = want.filter(|key| rows.iter().any(|row| row.key == *key)) {
        for row in &mut rows {
            row.active = row.key == key;
        }
        state.borrow_mut().want_active = None;
    }
    let active = active_tab(host, &rows);
    // The page slot shows the active tab, so a new or selected tab does not cover the strip.
    if let Some((row, tab)) = &active
        && let Some(view) = host.page_for(tab, &row.key)
    {
        surface.set_page(Some(&view));
    }
    // Every other tab's page stays mounted in the same slot (Ardia: sibling panes).
    let views: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            let tab = host
                .chrome()
                .tab_registry()
                .borrow()
                .tab_with_app_id(&row.key)?;
            host.page_for(&tab, &row.key)
        })
        .collect();
    for view in &views {
        surface.mount_page(view);
        round_page(view);
    }
    surface.retain_pages(&views.iter().map(|view| &**view).collect::<Vec<_>>());
    mark_selected(host, &rows);
    sync_nav(surface, state, active.as_ref());
    if (touched || session_changed(&previous, &rows))
        && let Some(save) = &state.borrow().save
    {
        save(&rows);
    }
    if touched || rows != previous {
        let changed = {
            let mut state = state.borrow_mut();
            let state = &mut *state;
            record_closed(&mut state.closed, &state.rows, &rows);
            state.rows.clone_from(&rows);
            state.changed.clone()
        };
        surface.mark_dirty(true, false);
        if let Some(changed) = changed {
            changed(&rows);
        }
    }
}

fn session_changed(old: &[Row], new: &[Row]) -> bool {
    old.len() != new.len()
        || old.iter().zip(new).any(|(a, b)| {
            a.key != b.key || a.url != b.url || a.pinned != b.pinned || a.active != b.active
        })
}

fn poll(
    host: Weak<WindowHost>,
    surface: Weak<Surface<ChromeState>>,
    state: Weak<RefCell<StripState>>,
) {
    after(POLL, move || {
        let (Some(host_rc), Some(surface_rc), Some(state_rc)) =
            (host.upgrade(), surface.upgrade(), state.upgrade())
        else {
            return;
        };
        refresh(&host_rc, &surface_rc, &state_rc);
        poll(host, surface, state);
    });
}

/// Run an action from the layer on a later main-queue turn, then read the tab list again.
fn sender(
    host: Weak<WindowHost>,
    surface: Weak<Surface<ChromeState>>,
    state: Weak<RefCell<StripState>>,
) -> Box<dyn Fn(Action)> {
    Box::new(move |action| {
        let (host, surface, state) = (host.clone(), surface.clone(), state.clone());
        main_queue::post(Box::new(move || {
            let (Some(host), Some(surface), Some(state)) =
                (host.upgrade(), surface.upgrade(), state.upgrade())
            else {
                return;
            };
            if let Action::Menu(open) = action {
                surface.set_overlay_visible(open);
                surface.mark_dirty(true, true);
                return;
            }
            run(&host, &state, action);
            refresh(&host, &surface, &state);
        }));
    })
}

/// The active row's key and tab.
fn active_tab<'a>(host: &WindowHost, rows: &'a [Row]) -> Option<(&'a Row, Retained<Tab>)> {
    let row = rows.iter().find(|row| row.active)?;
    let tab = host
        .chrome()
        .tab_registry()
        .borrow()
        .tab_with_app_id(&row.key)?;
    Some((row, tab))
}

/// What the address field shows for a tab's URL: a blank tab shows the empty field and its hint.
fn address_text(url: &str) -> &str {
    if url == BLANK_URL { "" } else { url }
}

/// Show the active tab's URL and history in the toolbar, and the New Tab page for a blank tab. The address text changes
/// only when the tab or its URL changed since the last read, so a read does not overwrite what the user is typing.
/// When the chrome layer is busy the change waits for the next read.
fn sync_nav(
    surface: &Surface<ChromeState>,
    state: &Shared,
    active: Option<&(&Row, Retained<Tab>)>,
) {
    let Some((row, tab)) = active else {
        return;
    };
    let nav = Nav {
        key: row.key.clone(),
        url: row.url.clone(),
        back: tab.can_go_back(),
        forward: tab.can_go_forward(),
    };
    let moved = {
        let state = state.borrow();
        if nav == state.nav {
            return;
        }
        nav.key != state.nav.key || nav.url != state.nav.url
    };
    if moved
        && surface
            .edit_chrome(|chrome| {
                chrome.address.replace_text(address_text(&nav.url));
                show_new_tab(&mut chrome.ui.router, &nav.url);
            })
            .is_none()
    {
        return;
    }
    state.borrow_mut().nav = nav;
    surface.mark_dirty(true, false);
}

fn run(host: &WindowHost, state: &Shared, action: Action) {
    let (strip, rows) = {
        let state = state.borrow();
        (Number(f64::from(state.strip)), state.rows.clone())
    };
    match action {
        Action::Strip(StripAction::Select(key)) => {
            // `state/tabs/tabReveal.ts:106` calls `revealTab` when the selection changes, before the page switch settles.
            host.hooks().reveal_tab(&key, None);
            if let StripCommandResult::Done(_) = host.strip_command(
                Number(1.0),
                TabStripCommand::Activate {
                    strip,
                    key: key.clone(),
                },
            ) {
                set_active(state, &key);
            }
        }
        Action::Strip(StripAction::TogglePin(key)) => {
            if let Some((keys, count)) = arrange_toggle(&rows, &key) {
                host.strip_command(
                    Number(1.0),
                    TabStripCommand::Arrange {
                        strip,
                        keys,
                        pinned: Number(count as f64),
                    },
                );
            }
        }
        Action::Strip(StripAction::Close(key)) => {
            // `closeTab` (`state/browser/actions.ts:73-77`): closing the last tab closes its window.
            if rows.len() < 2 {
                if let Some(window) = host.main() {
                    window.close();
                }
                return;
            }
            let Some(tab) = host.chrome().tab_registry().borrow().tab_with_app_id(&key) else {
                return;
            };
            if rows.iter().any(|row| row.active && row.key == key)
                && let Some(next) = successor(&rows, &key)
            {
                host.strip_command(
                    Number(1.0),
                    TabStripCommand::Activate {
                        strip,
                        key: next.clone(),
                    },
                );
                set_active(state, &next);
            }
            tab.close();
        }
        Action::Tab(TabAction::NewTab) => {
            let Some(window) = host.main() else {
                return;
            };
            let Some(profile) = window.active_profile() else {
                return;
            };
            let tab = window.open_tab(&NSString::from_str(BLANK_URL), &profile, true);
            window.activate_tab(&tab);
            let id = host.chrome().tab_registry().borrow_mut().browser_id(&tab);
            state.borrow_mut().want_active = Some(format!("tab:{id}"));
        }
        Action::Tab(action) => {
            if let Some((_, tab)) = active_tab(host, &rows) {
                navigate_tab(&tab, action);
            }
        }
        // The group and split picks run on the stores in `apply_store`; they never reach the engine.
        Action::Menu(_) | Action::Strip(_) => {}
    }
}

fn navigate_tab(tab: &Tab, action: TabAction) {
    match action {
        TabAction::Back if tab.can_go_back() => tab.go_back(),
        TabAction::Forward if tab.can_go_forward() => tab.go_forward(),
        TabAction::Reload => tab.reload(),
        TabAction::Go(text) => {
            let url = resolve_input(&text, SEARCH);
            if !url.is_empty() {
                tab.load_url(&NSString::from_str(&url), true);
            }
        }
        _ => {}
    }
}

fn set_active(state: &Shared, key: &str) {
    let mut state = state.borrow_mut();
    state.touched = true;
    for row in &mut state.rows {
        row.active = row.key == key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, active: bool, pinned: bool) -> Row {
        Row {
            key: key.into(),
            url: BLANK_URL.into(),
            title: key.into(),
            active,
            pinned,
        }
    }

    #[test]
    fn a_tab_that_leaves_the_strip_is_the_first_closed_one() {
        let mut closed = vec![row("x", false, false), row("b", false, false)];
        let previous = [
            row("a", false, false),
            row("b", true, false),
            row("c", false, false),
        ];
        record_closed(&mut closed, &previous, &[row("a", true, false)]);
        let keys: Vec<_> = closed.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["c", "b", "x"]);
        assert!(closed.iter().all(|r| !r.active));
        record_closed(&mut closed, &[], &[]);
        assert_eq!(closed.len(), 3);
        for i in 0..60 {
            record_closed(&mut closed, &[row(&i.to_string(), false, false)], &[]);
        }
        assert_eq!(closed.len(), MAX_CLOSED_TABS);
        assert_eq!(closed[0].key, "59");
    }

    #[test]
    fn pinning_puts_the_tab_after_the_pinned_ones() {
        let rows = [
            row("a", false, true),
            row("b", true, false),
            row("c", false, false),
        ];
        assert_eq!(
            arrange_toggle(&rows, "c"),
            Some((vec!["a".into(), "c".into(), "b".into()], 2))
        );
        assert_eq!(
            arrange_toggle(&rows, "a"),
            Some((vec!["a".into(), "b".into(), "c".into()], 0))
        );
        assert_eq!(arrange_toggle(&rows, "z"), None);
    }

    #[test]
    fn closing_the_active_tab_picks_the_next_then_the_previous() {
        let rows = [
            row("a", false, false),
            row("b", false, false),
            row("c", false, false),
        ];
        assert_eq!(successor(&rows, "a").as_deref(), Some("b"));
        assert_eq!(successor(&rows, "c").as_deref(), Some("b"));
    }

    #[test]
    fn a_new_tab_stays_inactive_and_a_closed_active_tab_falls_back() {
        let first = [row("launch", true, false)];
        let mut next = vec![row("launch", false, false), row("tab:2", false, false)];
        mark_active(&first, &mut next);
        assert!(next[0].active && !next[1].active);
        let mut pressed = vec![row("launch", false, false), row("tab:2", true, false)];
        let mut same = vec![
            row("launch", false, false),
            row("tab:2", false, false),
            row("tab:3", false, false),
        ];
        mark_active(&pressed, &mut same);
        assert!(same[1].active && !same[2].active);
        let mut gone = vec![row("launch", false, false)];
        mark_active(&pressed, &mut gone);
        assert!(gone[0].active);
        pressed.clear();
        let mut start = vec![row("launch", false, false)];
        mark_active(&pressed, &mut start);
        assert!(start[0].active);
    }

    #[test]
    fn button_centers_follow_the_layout() {
        assert_eq!(button_center(0, Button::Select), (8.0 + 86.5, 61.0));
        assert_eq!(button_center(1, Button::Select).0, 8.0 + 177.0 + 86.5);
        assert_eq!(
            button_center(2, Button::Close),
            (8.0 + 2.0 * 177.0 + 173.0 - 6.0 - 10.0, 61.0)
        );
    }

    #[test]
    fn a_blank_tab_shows_an_empty_address_field() {
        assert_eq!(address_text(BLANK_URL), "");
        assert_eq!(address_text("https://example.com/"), "https://example.com/");
    }

    #[test]
    fn a_blank_tab_shows_the_new_tab_page_until_it_loads() {
        let mut router = Router::default();
        show_new_tab(&mut router, BLANK_URL);
        assert_eq!(router.current(), Route::NewTab);
        show_new_tab(&mut router, "https://example.com/");
        assert_eq!(router.current(), Route::home());
        // A route that `RIA_OPEN` opened stays over a blank tab.
        router.push(Route::HistoryPage);
        show_new_tab(&mut router, BLANK_URL);
        assert_eq!(router.current(), Route::HistoryPage);
    }

    /// The background route of issue #206: an assistive client sets the address value and presses Go; no key event or
    /// key window is involved.
    #[test]
    fn a_value_set_and_a_go_press_load_the_typed_address() {
        use rune::accesskit::{Action as Ak, ActionData};
        use rune::{Env, Runtime};

        let sent: Rc<RefCell<Vec<String>>> = Rc::default();
        let strip = Rc::new(RefCell::new(StripState {
            rows: vec![row("a", false, false), row("b", true, false)],
            ..StripState::default()
        }));
        let log = sent.clone();
        strip.borrow_mut().send = Some(Box::new(move |action| {
            if let Action::Tab(TabAction::Go(text)) = action {
                log.borrow_mut().push(text);
            }
        }));
        let mut ui = Ui::default();
        ui.router.replace(Route::NewTab);
        let state = ChromeState::browser(strip, ui);
        let mut rt = Runtime::new(
            state,
            ria_ui::shell::view,
            (900.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.accessibility_action(
            "address",
            Ak::SetValue,
            Some(ActionData::Value("example.com".into()))
        ));
        rt.frame(0.0);
        assert!(sent.borrow().is_empty(), "setting the value does not load");
        assert!(rt.accessibility_action("go", Ak::Click, None));
        rt.frame(0.0);
        assert_eq!(*sent.borrow(), ["example.com"]);
        assert_eq!(
            rt.state.ui.router.current(),
            Route::home(),
            "the page shows"
        );
    }
}
