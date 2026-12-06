// Ria original, no Ardia source.

//! The window host of the app: the one `ChromeWindowHost`, its shared `TabStrips`, and the `Popups` built on them.
//!
//! Ardia keeps these in process-wide statics (`ArdiaTabStrip.mm`, `ArdiaPopupWindow.mm`) that `ArdiaHostEngineDelegate.mm:122,204,212`
//! and `TabsModule.swift:11` reach by class method. Ria keeps one value and routes the same entries through it.
//!
//! Changes from Ardia:
//! - Ardia reaches `ArdiaTabStrip.command` from the page layer (`TabsModule.swift`). The app has no page layer yet, so
//!   [`WindowHost::strip_command`] is the entry that routes `tabs.stripCommand` into the shared `TabStrips` (issue #153).
//! - The strip scopes are the browser window of the launch and the open popups, not every `ArdiaWindowController` (issue #153).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindow};
use ria_engine::types::{Number, TabStripCommand};
use serde_json::Value;

use super::profile_swipe;
use super::strip_layer::LAUNCH_KEY;
use crate::core::bindings::{Tab, Window};
use crate::core::host::State;
use crate::diagnostics::ardia_hover_probe::{HoverHost, WindowRole, watch_hover};
use crate::diagnostics::ardia_paint_probe::PaintProbe;
use crate::diagnostics::{ardia_freeze_capture, ardia_freeze_watch};
use crate::swipe::swipe_area::SwipeArea;
use crate::tabs::ardia_page_hooks::PageHooks;
use crate::tabs::ardia_tab_strip::{StripCommandResult, StripWindow, TabStrips};
use crate::tabs::ardia_web_view::{ArdiaWebView, LiveViews};
use crate::tabs::chromium_tab_view::ChromiumTabView;
use crate::windows::ardia_chrome_window_host::ChromeWindowHost;
use crate::windows::ardia_popup_window::Popups;
use crate::windows::ardia_window_controller::Controllers;

type Emit = Rc<dyn Fn(&str, Value)>;

pub struct WindowHost {
    chrome: ChromeWindowHost,
    popups: Rc<Popups>,
    main: RefCell<Option<Retained<Window>>>,
    /// The private windows (`newIncognitoWindow`); their Rune surfaces live in their host views too.
    private: RefCell<Vec<objc2::rc::Weak<Window>>>,
    hooks: Rc<PageHooks>,
    paint_probe: Rc<PaintProbe>,
    background: bool,
    emit: Emit,
    /// The page views of the tabs; the registry and `LiveViews` hold them weakly.
    pages: RefCell<Vec<Retained<ArdiaWebView>>>,
    launch_attach_loading: Cell<Option<bool>>,
    /// The profile swipe area over the sidebar of the browser window.
    profile_area: RefCell<Option<Retained<SwipeArea>>>,
}

impl WindowHost {
    /// `ACFreezeWatch.start` (`ArdiaFreezeWatch.mm:257`), on by default on macOS (`platformFeatures.ts:59`), with the
    /// settings `ArdiaFreezeCapture.mm:415` reads from `ArdiaLaunchConfig`. The app has no `ardiaFreeze` listener
    /// (`state/telemetry/freezes.ts`) yet, so each record goes to the log.
    pub fn start_freeze_watch(
        mtm: MainThreadMarker,
        data_directory: std::path::PathBuf,
        acted_out: bool,
    ) {
        // shortcut: no consent epoch exists in the app yet, as for the paint probe.
        ardia_freeze_capture::configure(ardia_freeze_capture::Config {
            data_directory,
            acted_out,
            consent_epoch: Box::new(String::new),
        });
        ardia_freeze_watch::start(mtm, |record| eprintln!("[ria] ardiaFreeze {record}"));
    }

    /// `emit` takes the events of the paint and hover probes.
    pub fn new(
        mtm: MainThreadMarker,
        state: Rc<State>,
        background: bool,
        emit: impl Fn(&str, Value) + 'static,
    ) -> Rc<Self> {
        let emit: Emit = Rc::new(emit);
        let controllers = Controllers::new(mtm, background, false, |_| true);
        let chrome = ChromeWindowHost::new(mtm, state, controllers.clone());
        let popups = Popups::new(mtm, background, chrome.strips().clone());
        let host = Rc::new_cyclic(|this: &std::rc::Weak<Self>| {
            let removed = this.clone();
            controllers.on_tab_removed(move |window, tab| {
                if let Some(host) = removed.upgrade() {
                    host.tab_removed(window, tab);
                }
            });
            let activated = this.clone();
            controllers.on_tab_activated(move |window, tab| {
                if let Some(host) = activated.upgrade() {
                    let strip = tab
                        .profile()
                        .map_or(-1, |profile| window.chrome_window_id_for_profile(&profile));
                    host.strips().borrow_mut().activated(strip, tab);
                }
            });
            let weak = this.clone();
            let hooks = PageHooks::new(
                Rc::new(LiveViews::default()),
                move |window| weak.upgrade()?.root_view(window),
                |_| {},
            );
            // `make_page` installs the hooks: guarding `NSApplication` here would make the plain class before the engine's own.
            // shortcut: no consent epoch exists in the app yet, so the probe reports with an empty one.
            let paint_emit = emit.clone();
            let paint_probe = hooks.paint_probe(
                controllers,
                move |name, data| paint_emit(name, data),
                String::new,
            );
            paint_probe.watch();
            Self {
                chrome,
                popups,
                main: RefCell::default(),
                private: RefCell::default(),
                hooks,
                paint_probe,
                background,
                emit,
                pages: RefCell::default(),
                launch_attach_loading: Cell::default(),
                profile_area: RefCell::default(),
            }
        });
        // `ArdiaFocusState.mm:216` starts the hover watch with the focus watch.
        watch_hover(Rc::new(Hover(Rc::downgrade(&host))));
        host
    }

    /// The chrome root of `window`. The app's Rune strip has no chrome root; its surface lives in the host view.
    fn root_view(&self, window: &NSWindow) -> Option<Retained<NSView>> {
        if let Some(root) = self.chrome.root_view(window) {
            return Some(root);
        }
        self.main()
            .into_iter()
            .chain(
                self.private
                    .borrow()
                    .iter()
                    .filter_map(objc2::rc::Weak::load),
            )
            .find(|core| std::ptr::eq(&*core.window(), window))
            .map(|core| core.host_view())
    }

    pub fn hooks(&self) -> &Rc<PageHooks> {
        &self.hooks
    }

    /// Whether the launch tab was still loading when `page_for` attached it; `None` before it attached.
    pub fn launch_attach_loading(&self) -> Option<bool> {
        self.launch_attach_loading.get()
    }

    /// The `PaintProbeLine` of the focus summary.
    pub fn paint_line(&self) -> String {
        self.paint_probe.line()
    }

    /// The page view of `tab`: the one the registry holds, or a new `ArdiaWebView` that keys the tab as `key`.
    pub fn page_for(&self, tab: &Tab, key: &str) -> Option<Retained<NSView>> {
        let known = self.chrome.tab_registry().borrow().view_for_tab(tab);
        if let Some(view) = known {
            return Some(view);
        }
        let mtm = MainThreadMarker::new()?;
        let page = ChromiumTabView::make_page(mtm, &self.hooks);
        let url = tab.url().to_string();
        let created = key == LAUNCH_KEY && !url.is_empty() && !url.starts_with("about:");
        if key == LAUNCH_KEY {
            self.launch_attach_loading.set(Some(tab.loading()));
        }
        page.attach_tab(
            tab.retain(),
            key.to_owned(),
            self.chrome.tab_registry(),
            created,
        );
        super::page_swipe::add(mtm, &page, tab);
        let mut pages = self.pages.borrow_mut();
        pages.retain(|page| !page.tab_closed());
        pages.push(page.clone());
        Some(Retained::into_super(page))
    }

    /// Release the page views, before the engine shuts down.
    pub fn drop_pages(&self) {
        self.pages.borrow_mut().clear();
    }

    /// `-[ArdiaWebView tabDidChangeLoading:]` (`ArdiaWebView+Navigation.mm:138`): a tab finished loading a page, so
    /// its view shows the page held for first paint.
    pub fn tab_loaded(&self, tab: &Tab) {
        let page = self
            .pages
            .borrow()
            .iter()
            .find(|page| page.shows_tab(tab))
            .cloned();
        if let Some(page) = page {
            page.show_held_page_after_load();
            page.focus_after_load();
            super::page_swipe::refresh(&page, tab);
        }
    }

    /// `window:didRemoveTab:` (`ArdiaWindowController.mm:290-292`): the tab leaves its strip's active and pinned
    /// records (`ArdiaTabStrip removed:fromWindow:`), and the page view of a tab that closed lets the tab go.
    fn tab_removed(self: &Rc<Self>, window: &Window, tab: &Tab) {
        let strip = tab
            .profile()
            .map_or(-1, |profile| window.chrome_window_id_for_profile(&profile));
        self.strips().borrow_mut().removed(strip, tab);
        let page = self
            .pages
            .borrow()
            .iter()
            .find(|page| page.shows_tab(tab))
            .cloned();
        let Some(page) = page else { return };
        let host = Rc::downgrade(self);
        page.tab_removed_from_window(move |view| {
            if let Some(host) = host.upgrade() {
                view.detach(host.chrome.tab_registry());
            }
        });
    }

    /// Tell the page view of `tab` whether it is the visible, selected page (`setVisible:` and `setSelected:`).
    pub fn set_page_active(&self, tab: &Tab, active: bool) {
        let page = self
            .pages
            .borrow()
            .iter()
            .find(|page| page.shows_tab(tab))
            .cloned();
        if let Some(page) = page {
            page.set_visible(active);
            page.set_selected(active);
        }
    }

    pub fn chrome(&self) -> &ChromeWindowHost {
        &self.chrome
    }

    pub fn popups(&self) -> &Rc<Popups> {
        &self.popups
    }

    pub fn strips(&self) -> &Rc<RefCell<TabStrips>> {
        self.chrome.strips()
    }

    pub(super) fn prune_closed_pages(&self) {
        self.pages.borrow_mut().retain(|page| !page.tab_closed());
    }

    /// Record the browser window: it opens popups and is the scope of strip commands. Its sidebar gets the profile
    /// swipe area with its pager.
    pub fn set_main(&self, window: Option<Retained<Window>>) {
        if let (Some(window), Some(mtm)) = (&window, MainThreadMarker::new()) {
            *self.profile_area.borrow_mut() = Some(profile_swipe::add(mtm, window));
        }
        *self.main.borrow_mut() = window;
    }

    /// Configures the profile pager of the browser window again; call when a data profile loads, as that changes
    /// the profile order.
    pub fn profiles_changed(&self) {
        if let (Some(area), Some(window)) = (&*self.profile_area.borrow(), self.main()) {
            profile_swipe::configure(area, &window);
        }
    }

    /// The browser window, once the launch recorded it.
    pub fn main(&self) -> Option<Retained<Window>> {
        self.main.borrow().clone()
    }

    /// Record a private window, so its pages find the host view of its Rune surface.
    pub fn add_private(&self, window: &Window) {
        let mut private = self.private.borrow_mut();
        private.retain(|core| core.load().is_some());
        private.push(objc2::rc::Weak::from(window));
    }

    /// `ardia_host::PopupWindowForChromeBrowser`.
    pub fn popup_for_chrome(&self) -> Retained<Window> {
        let main = self.main.borrow();
        let opener = main.as_ref().map(|window| window.window());
        self.popups.for_chrome(opener.as_deref(), false)
    }

    /// `ardia_host::AskPermissionInPopupWindow`.
    pub fn ask_permission(&self, tab: &Tab, request: &Value) -> bool {
        self.popups.ask_permission(tab, request)
    }

    /// `ardia_host::DropPopupWindowPermission`.
    pub fn drop_permission(&self, id: &str) {
        self.popups.drop_permission(id);
    }

    /// `tabs.stripCommand`: run `command` on the strip that matches its ID, in the browser window or a popup.
    /// A window without an active profile has no strip.
    pub fn strip_command(&self, number: Number, command: TabStripCommand) -> StripCommandResult {
        let windows: Vec<_> = self
            .main
            .borrow()
            .iter()
            .cloned()
            .chain(
                self.private
                    .borrow()
                    .iter()
                    .filter_map(objc2::rc::Weak::load),
            )
            .chain(self.popups.windows())
            .filter_map(|window| {
                let profile = window.active_profile()?;
                let name = profile.name().to_string();
                Some((window, profile, name))
            })
            .collect();
        let scopes: Vec<_> = windows
            .iter()
            .map(|(window, profile, name)| StripWindow {
                window,
                profile,
                profile_name: name,
                app_window: None,
                host_changes: false,
                standalone: false,
            })
            .collect();
        let mut registry = self.chrome.tab_registry().borrow_mut();
        self.strips()
            .borrow_mut()
            .command(number, command, &scopes, &mut registry)
    }
}

/// The `HoverHost` of the app: the browser window host's windows, focus state and events.
struct Hover(std::rc::Weak<WindowHost>);

impl HoverHost for Hover {
    fn background(&self) -> bool {
        self.0.upgrade().is_some_and(|host| host.background)
    }

    /// Ria's hidden content-blocker pages are engine tabs without a window.
    fn is_hidden_page_window(&self, _: &NSWindow) -> bool {
        false
    }

    fn window_role(&self, window: &NSWindow) -> Option<WindowRole> {
        let host = self.0.upgrade()?;
        if host.root_view(window).is_some() {
            return Some(WindowRole::Browser);
        }
        let controller = host.chrome.controllers().for_window(window)?;
        Some(if controller.utility() || controller.core.internal() {
            WindowRole::Internal
        } else {
            WindowRole::Panel
        })
    }

    fn root(&self, window: &NSWindow) -> Option<Retained<NSView>> {
        self.0.upgrade()?.root_view(window)
    }

    fn note_focus_change(&self, change: &str, window: Option<&NSWindow>) {
        if let Some(host) = self.0.upgrade() {
            host.chrome.focus().record(change, window);
        }
    }

    fn describe_focus_window(&self, window: Option<&NSWindow>) -> String {
        self.0.upgrade().map_or_else(
            || "none".into(),
            |host| host.chrome.focus().describe(window),
        )
    }

    /// shortcut: no consent epoch exists in the app yet, as for the paint probe.
    fn consent_epoch(&self) -> String {
        String::new()
    }

    fn emit(&self, name: &str, data: Value) {
        if let Some(host) = self.0.upgrade() {
            (host.emit)(name, data);
        }
    }
}
