// Ported from ardia packages/ardiacore/ios/ArdiaHost+Launch.mm at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

use std::cell::{Cell, RefCell};
use std::io;
use std::rc::{Rc, Weak};

use objc2::MainThreadMarker;
use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication, NSEvent,
};
use objc2_foundation::NSString;
use ria_engine::call::main_queue;
use ria_ui::provider::Providers;
use serde_json::Value;

use crate::core::bindings::{Engine, Profile, Tab, Window};
use crate::core::delegate::{EngineDelegate, Hooks};
use crate::core::host::State;
use crate::windows::ardia_window_full_screen::configure_acted_transition;

use super::activation::{self, Observers};
use super::app_data::{AppData, Register};
use super::early_window::BrowserWindow;
use super::early_window_layouts;
use super::launch_config::LaunchConfig;
use super::launch_sequence::{
    APP_KIT_FINISHED, APP_READY, ENGINE_STARTED, LaunchReason, LaunchSequence,
};
use super::main_menu as menu;
use super::open_urls::{self, Entry, Inbox};
use super::platform;
use super::saved_session::{self, BLANK_URL, SavedSession, StripTab};
use super::startup;
use super::strip_layer::{LAUNCH_KEY, Row, SCRIPTED, StripLayer};
use super::system_signals::{self, SystemSignals};
use super::window_host::WindowHost;

pub enum LaunchEvent {
    EngineStarted,
    WindowOpened {
        windows: usize,
        tabs: usize,
    },
    TabTitle(String),
    /// The window host exists and knows the browser window.
    WindowHostReady(Rc<WindowHost>),
    /// The Rune tab strip read a different tab list.
    StripRows(Vec<Row>),
    /// `ArdiaEvents emit:data:` from the system-signals host, such as `downloads.changed`.
    Emit {
        topic: String,
        data: Value,
    },
    EngineWillShutDown,
    Error(String),
}

pub type Observer = Rc<dyn Fn(LaunchEvent)>;

/// Start the engine from the macOS app bundle. Return its exit status after shutdown. `register` puts the app's store
/// providers in each browser window.
pub fn run(observer: Observer, register: Register) -> io::Result<i32> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| io::Error::other("launch must run on the main thread"))?;
    objc2::rc::autoreleasepool(|_| run_in_pool(mtm, observer, register))
}

/// Request an orderly shutdown from the main thread, after the engine starts.
pub fn quit() {
    if MainThreadMarker::new().is_some()
        && let Some(engine) = Engine::shared()
    {
        engine.quit();
    }
}

fn run_in_pool(mtm: MainThreadMarker, observer: Observer, register: Register) -> io::Result<i32> {
    let executable = std::env::current_exe()?;
    let distribution = platform::signed_for_distribution();
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("home directory not found"))?;
    let env: Vec<_> = std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let config = LaunchConfig::from_environment(
        env.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        &home,
        &std::env::current_dir()?,
        distribution,
    )?;
    let argv = startup::engine_arguments(&config, &executable, std::env::args().skip(1))?;
    if !config.isolated {
        config.check_profile_directory()?;
        let chromium = config.data_directory().join("Chromium");
        ria_engine::domains::browser::native_messaging::sync_hosts(&chromium);
    }
    let session = SavedSession::read(&config);
    platform::load_engine(&executable)?;
    // Ardia ran these swizzles from `+load` when the engine image loaded, before the first window:
    // ArdiaPiPController+Workspaces.mm:96 and ArdiaPiPController+Placement.mm:16 at 551d3c13c.
    crate::pip::install_all();
    configure_acted_transition(&config);
    let sequence = Rc::new(LaunchSequence::default());
    let state = State::new();
    let emit_observer = observer.clone();
    WindowHost::start_freeze_watch(
        mtm,
        config.data_directory().to_owned(),
        config.test_flag("freezeWatchActive"),
    );
    let host = WindowHost::new(mtm, state.clone(), config.background, move |topic, data| {
        emit_observer(LaunchEvent::Emit {
            topic: topic.to_owned(),
            data,
        });
    });
    HOST.set(Rc::downgrade(&host));
    let runtime = Rc::new_cyclic(|this| Runtime {
        this: this.clone(),
        sequence: sequence.clone(),
        config,
        session,
        observer,
        register,
        mtm,
        host,
        window: RefCell::default(),
        strip: RefCell::default(),
        menu: RefCell::default(),
        inbox: Inbox::default(),
        reopening: Cell::new(false),
        failed: Cell::new(false),
        private: RefCell::default(),
        private_count: Cell::new(0),
    });
    let weak = Rc::downgrade(&runtime);
    let urls_weak = weak.clone();
    open_urls::set_entry(Some(Rc::new(Entry {
        urls: Box::new(move |urls| {
            if let Some(runtime) = urls_weak.upgrade() {
                runtime.receive_urls(urls);
            }
        }),
        reopen: Box::new(move |visible| {
            if let Some(runtime) = weak.upgrade() {
                runtime.reopen(visible);
            }
        }),
    })));
    let _observers = Observers::new(&sequence, runtime.config.background);
    let weak = Rc::downgrade(&runtime);
    sequence.after(ENGINE_STARTED | APP_KIT_FINISHED, move |_| {
        // Do not call the engine from within an engine or AppKit callback.
        main_queue::post(Box::new(move || {
            if let Some(runtime) = weak.upgrade() {
                runtime.open_initial_window();
            }
        }));
    });
    let page_script = BrowserWindow::bundled_page_script();
    let delegate = EngineDelegate::new(runtime.clone(), state, page_script);
    runtime.config.check_profile_directory()?;
    // SAFETY: the engine is loaded, mtm proves the thread, and the delegate and argv live until return.
    let code = unsafe { delegate.run(&argv) };
    open_urls::set_entry(None);
    if code == 0 && runtime.failed.get() {
        Ok(1)
    } else {
        Ok(code)
    }
}

struct Runtime {
    this: Weak<Self>,
    sequence: Rc<LaunchSequence>,
    config: LaunchConfig,
    session: Option<SavedSession>,
    observer: Observer,
    register: Register,
    mtm: MainThreadMarker,
    host: Rc<WindowHost>,
    window: RefCell<Option<BrowserWindow>>,
    /// The Rune tab strip around the browser window's page. Drop it before the engine shuts down.
    strip: RefCell<Option<StripLayer>>,
    /// The target of the main menu's command rows; the menu does not retain it.
    menu: RefCell<Option<Retained<menu::MenuTarget>>>,
    inbox: Inbox,
    /// A window that a reopen asked for is not open yet.
    reopening: Cell<bool>,
    failed: Cell<bool>,
    /// The private windows with their Rune strips. Drop them before the engine shuts down.
    private: RefCell<Vec<PrivateWindow>>,
    /// The number of private windows opened, for their session ids (`incognito<n>@<profile>`).
    private_count: Cell<u32>,
}

type PrivateWindow = (BrowserWindow, StripLayer, Retained<Profile>);

impl Runtime {
    fn open_initial_window(&self) {
        if !self.sequence.engine_running() {
            return;
        }
        let Some(engine) = Engine::shared() else {
            return self.fail("engine did not become available");
        };
        if self.config.check_profile_directory().is_err() {
            return self.fail("launch profile directory changed");
        }
        if self.config.check_singleton().is_err() {
            return self.fail("launch profile directory changed");
        }
        let directory = self
            .session
            .as_ref()
            .filter(|_| !self.reopening.get())
            .and_then(|session| {
                let root = self.config.data_directory();
                session
                    .focused_profile_directory(root)
                    .or_else(|| session.launch_profile_directory(root))
            });
        let restore_hint = directory.is_some();
        let weak = self.this.clone();
        let directory_name = directory.unwrap_or_else(|| "Default".to_owned());
        let name = NSString::from_str(&directory_name);
        engine.load_profile(&name, move |profile| {
            let weak = weak.clone();
            let directory_name = directory_name.clone();
            later(move || {
                if let Some(runtime) = weak.upgrade()
                    && runtime.sequence.engine_running()
                {
                    let usable = |profile: &Retained<Profile>| {
                        !profile.off_the_record() && !profile.destroyed()
                    };
                    if let Some(profile) = profile.filter(usable) {
                        runtime.profile_ready(&profile, &directory_name, restore_hint);
                    } else if restore_hint
                        && let Some(profile) =
                            Engine::shared().map(|engine| engine.default_profile())
                        && usable(&profile)
                    {
                        runtime.profile_ready(&profile, "Default", false);
                    } else {
                        runtime.fail("could not load launch profile");
                    }
                }
            });
        });
    }

    fn profile_ready(&self, profile: &Profile, directory_name: &str, restore_hint: bool) {
        if let Some(signals) = system_signals::current() {
            signals.watch_downloads(directory_name);
        }
        let reason = self.sequence.reason();
        let reopened = self.reopening.replace(false);
        let show = reopened
            || reason != LaunchReason::Hidden
                && !NSApplication::sharedApplication(self.mtm).isHidden();
        let profile_id = directory_name.strip_prefix("Profile ").unwrap_or_default();
        let session = self.session.as_ref().filter(|_| restore_hint);
        let layout = session
            .filter(|_| show && reason == LaunchReason::Normal)
            .and_then(|session| {
                early_window_layouts::read(&self.config, session, activation::dark(self.mtm))
            });
        self.sequence.reach(APP_READY);
        let tabs = session.map_or_else(Vec::new, |session| session.restore_strip(profile_id));
        let active = tabs.iter().position(|tab| tab.active).unwrap_or_default();
        let url = tabs
            .get(active)
            .map(|tab| tab.url)
            .or_else(|| {
                session
                    .filter(|session| {
                        session
                            .launch_profile_directory(self.config.data_directory())
                            .as_deref()
                            == Some(directory_name)
                    })
                    .and_then(|session| session.launch_tab.as_ref())
                    .map(|tab| tab.url.as_str())
            })
            .unwrap_or(BLANK_URL);
        let window = BrowserWindow::open(
            profile,
            url,
            layout,
            show,
            self.config.background,
            &self.observer,
            {
                let host = self.host.clone();
                Rc::new(move |tab: &Tab| host.tab_loaded(tab))
            },
            || {},
        );
        self.host.set_main(Some(window.core().clone()));
        self.restore_strip(&window, profile, &tabs, active);
        (self.observer)(LaunchEvent::WindowOpened {
            windows: NSApplication::sharedApplication(self.mtm).windows().count(),
            tabs: window.core().tabs_for_profile(profile).count(),
        });
        self.strip.borrow_mut().take();
        let observer = self.observer.clone();
        let changed = Rc::new(move |rows: &[Row]| observer(LaunchEvent::StripRows(rows.to_vec())));
        let runtime = self.this.clone();
        let profile_id = profile_id.to_owned();
        let save = Rc::new(move |rows: &[Row]| {
            if let Some(runtime) = runtime.upgrade()
                && let Err(error) = saved_session::write_strip(
                    &runtime.config,
                    &profile_id,
                    rows.iter().map(Row::session_tab),
                )
            {
                eprintln!("[ria] could not save tabs: {error}");
            }
        });
        let data = system_signals::current()
            .map(|signals| AppData::new(signals.engine().clone(), directory_name, profile));
        let mut providers = Providers::default();
        if let Some(data) = &data {
            (self.register)(data, &mut providers);
        }
        match StripLayer::install(
            &self.host,
            window.core(),
            window.tab(),
            LAUNCH_KEY,
            changed,
            save,
            providers,
            self.config.open.clone(),
            self.config.background,
        ) {
            Ok(strip) => {
                if let Some(data) = &data {
                    data.on_redraw(strip.redraw());
                }
                *self.menu.borrow_mut() = Some(menu::install(self.mtm, self.menu_runner()));
                *self.strip.borrow_mut() = Some(strip);
            }
            Err(error) => eprintln!("[ria] tab strip layer: {error}"),
        }
        *self.window.borrow_mut() = Some(window);
        (self.observer)(LaunchEvent::WindowHostReady(self.host.clone()));
        self.inbox.flush(|urls| self.deliver(urls));
    }

    /// What the main menu runs: Quit and New Incognito Window here, since the strip layer does not reach back into the
    /// launch module; every other row in the strip layer of the key window (`MainMenu` sends to `NSApp.keyWindow`).
    fn menu_runner(&self) -> Box<dyn Fn(&str)> {
        let this = self.this.clone();
        Box::new(move |id: &str| {
            let Some(runtime) = this.upgrade() else {
                return;
            };
            match id {
                "std:quit:" => quit(),
                "newIncognitoWindow" => runtime.open_private_window(),
                _ => runtime.run_in_key_window(id),
            }
        })
    }

    /// Run `id` in the strip of the key window. A background run has no key window, so the window that `RIA_SCRIPT`
    /// acts on stands in for it; with neither, the browser window's.
    fn run_in_key_window(&self, id: &str) {
        let key = NSApplication::sharedApplication(self.mtm)
            .keyWindow()
            .or_else(|| SCRIPTED.with(|s| s.borrow().1.clone()));
        let is_key = |window: &BrowserWindow| {
            key.as_ref()
                .is_some_and(|key| std::ptr::eq(&**key, &*window.core().window()))
        };
        // Take the command before running it: a row can open or close a window, which borrows these lists.
        let private = self.private.borrow();
        let run = match private.iter().find(|(window, _, _)| is_key(window)) {
            Some((_, strip, _)) => strip.menu_command(),
            None => match self.strip.borrow().as_ref() {
                Some(strip) => strip.menu_command(),
                None => return,
            },
        };
        drop(private);
        run(id);
    }

    /// `commands.ts` `newIncognitoWindow`: `openWindow({ kind: "private" })` over the profile of the browser window.
    /// The engine gives the off-the-record profile of that profile.
    fn open_private_window(&self) {
        let (Some(engine), Some(profile)) = (
            Engine::shared(),
            self.host.main().and_then(|window| window.active_profile()),
        ) else {
            return eprintln!("[ria] private window: no browser window");
        };
        let directory = profile.name().to_string();
        let original = directory.strip_prefix("Profile ").unwrap_or_default();
        self.private_count.set(self.private_count.get() + 1);
        let name = format!("incognito{}@{original}", self.private_count.get());
        let weak = self.this.clone();
        engine.off_the_record_profile_for(&profile, move |private, error| {
            let (weak, name) = (weak.clone(), name.clone());
            later(move || {
                let Some(runtime) = weak.upgrade().filter(|r| r.sequence.engine_running()) else {
                    return;
                };
                match private.filter(|profile| !profile.destroyed()) {
                    Some(profile) => runtime.private_ready(&profile, &name),
                    None => eprintln!("[ria] private window: {}", error.unwrap_or_default()),
                }
            });
        });
    }

    /// `WindowManager.open` with `incognito`: a dark window whose tabs keep nothing (no session save).
    fn private_ready(&self, profile: &Profile, name: &str) {
        let weak = self.this.clone();
        let window = BrowserWindow::open(
            profile,
            BLANK_URL,
            None,
            true,
            self.config.background,
            &self.observer,
            {
                let host = self.host.clone();
                Rc::new(move |tab: &Tab| host.tab_loaded(tab))
            },
            move || {
                let weak = weak.clone();
                later(move || {
                    if let Some(runtime) = weak.upgrade() {
                        runtime.release_closed_private_windows();
                    }
                });
            },
        );
        // SAFETY: an AppKit constant string.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua });
        window.core().window().setAppearance(dark.as_deref());
        self.host.add_private(window.core());
        let keep_nothing = Rc::new(|_: &[Row]| {});
        match StripLayer::install(
            &self.host,
            window.core(),
            window.tab(),
            &format!("{LAUNCH_KEY}-{name}"),
            keep_nothing.clone(),
            keep_nothing,
            Providers::default(),
            None,
            self.config.background,
        ) {
            Ok(strip) => {
                if std::env::var_os("RIA_SCRIPT").is_some() {
                    strip.set_script_target(window.core().window());
                }
                eprintln!("[ria] private window {name} opened");
                self.private
                    .borrow_mut()
                    .push((window, strip, profile.retain()));
            }
            Err(error) => {
                window.core().close();
                eprintln!("[ria] private window strip layer: {error}");
            }
        }
    }

    fn release_closed_private_windows(&self) {
        let mut private = self.private.borrow_mut();
        while let Some(index) = private.iter().position(|(window, _, _)| window.closed()) {
            let (window, strip, profile) = private.swap_remove(index);
            if strip.clear_script_target()
                && let Some((window, strip)) = self
                    .window
                    .borrow()
                    .as_ref()
                    .zip(self.strip.borrow().as_ref())
                && !window.closed()
            {
                strip.set_script_target(window.core().window());
            }
            self.host.prune_closed_pages();
            drop((window, strip));
            if !private
                .iter()
                .any(|(_, _, other)| std::ptr::eq(&**other, &*profile))
                && let Some(engine) = Engine::shared()
            {
                engine.release_profile(&profile);
            }
            eprintln!("[ria] released closed private window");
        }
    }

    fn restore_strip(
        &self,
        window: &BrowserWindow,
        profile: &Profile,
        tabs: &[StripTab<'_>],
        active: usize,
    ) {
        if tabs.is_empty() {
            return;
        }
        let core = window.core();
        let opened: Vec<_> = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                if index == active {
                    window.tab().clone()
                } else {
                    core.open_tab(&NSString::from_str(tab.url), profile, false)
                }
            })
            .collect();
        for (index, (tab, saved)) in opened.iter().zip(tabs).enumerate() {
            core.place_tab(tab, index as i32, saved.pinned);
            self.host
                .strips()
                .borrow_mut()
                .set_pinned(tab, saved.pinned);
        }
        core.activate_tab(window.tab());
    }

    /// `OpenURLInbox.receive`. Queue the URLs until the window is ready. If every window is closed, open one.
    fn receive_urls(&self, urls: Vec<String>) {
        self.inbox.receive(urls, |urls| self.deliver(urls));
        if !self.inbox.is_empty() && self.sequence.reached(APP_READY) {
            self.reopen(false);
        }
    }

    /// Open the URLs in the browser window. Return false when there is none.
    fn deliver(&self, urls: &[String]) -> bool {
        let window = self.window.borrow();
        let Some(window) = window.as_ref().filter(|window| !window.closed()) else {
            return false;
        };
        urls.iter().for_each(|url| window.open_url(url));
        eprintln!("[ria] opened {} URL(s) from other apps", urls.len());
        true
    }

    /// `ShellApp.reopen`. With no visible window, show the browser window again.
    fn reopen(&self, has_visible_windows: bool) {
        eprintln!("[ria] reopen event, visible windows: {has_visible_windows}");
        if has_visible_windows
            || !self.sequence.reached(APP_READY)
            || !self.sequence.engine_running()
        {
            return;
        }
        if let Some(window) = self
            .window
            .borrow()
            .as_ref()
            .filter(|window| !window.closed())
        {
            window.reveal();
            return;
        }
        self.window.take();
        self.host.set_main(None);
        if !self.reopening.replace(true) {
            self.open_initial_window();
        }
    }

    fn fail(&self, message: &str) {
        self.reopening.set(false);
        self.failed.set(true);
        (self.observer)(LaunchEvent::Error(message.to_owned()));
        quit();
    }
}

impl Hooks for Runtime {
    fn engine_started(&self) {
        let observer = self.observer.clone();
        let host = Rc::downgrade(&self.host);
        SystemSignals::start(Rc::new(move |topic, data| {
            // `profiles.loaded` changes the profile order of the profile pager (`usePagerNativeConfig`).
            if topic == "profiles.loaded"
                && let Some(host) = host.upgrade()
            {
                host.profiles_changed();
            }
            observer(LaunchEvent::Emit {
                topic: topic.to_owned(),
                data,
            });
        }));
        self.sequence.reach(ENGINE_STARTED);
        (self.observer)(LaunchEvent::EngineStarted);
    }

    fn engine_shut_down(&self) {
        SystemSignals::stop();
        self.sequence.engine_shutdown();
        if let Some(strip) = self.strip.borrow().as_ref() {
            strip.save_session(&self.host);
        }
        self.strip.borrow_mut().take();
        self.private.borrow_mut().clear();
        self.host.drop_pages();
        (self.observer)(LaunchEvent::EngineWillShutDown);
    }

    fn emit(&self, _topic: &str, _data: Value) {}
    fn listens(&self, _topic: &str) -> bool {
        false
    }
    fn app_tab_id_value(&self, _tab: Option<&Tab>) -> Value {
        Value::Null
    }
    fn profile_name(&self, _profile: &Profile) -> String {
        String::new()
    }
    fn names_of_loaded_profile(&self, _profile: &Profile) -> Vec<String> {
        Vec::new()
    }
    fn ask_permission_in_popup_window(&self, tab: &Tab, request: &Value) -> bool {
        self.host.ask_permission(tab, request)
    }
    fn hold_until_hosted(&self, _tab: &Tab, _topic: &str, _payload: Value) {}
    fn drop_popup_window_permission(&self, request_id: &str) {
        self.host.drop_permission(request_id);
    }
    fn drop_held_event(&self, _topic: &str, _request_id: &str) {}
    fn is_reserved_binding(&self, _key: &str, _unshifted_key: &str, _modifiers: usize) -> bool {
        false
    }
    fn is_reserved_key_event(&self, _event: &NSEvent) -> bool {
        false
    }
    fn window_for_new_browser(&self, _profile: &Profile, kind: &str) -> Option<Retained<Window>> {
        (kind == "popup").then(|| self.host.popup_for_chrome())
    }
}

/// Schedule a main-thread action after the current engine callback returns.
pub fn later(action: impl FnOnce() + 'static) {
    main_queue::post(Box::new(action));
}

/// Schedule a deadline on the main thread.
pub fn after(delay: std::time::Duration, action: impl FnOnce() + 'static) {
    main_queue::after(delay, Box::new(action));
}

thread_local! {
    /// The window host of the running launch, for [`tab_with_app_id`].
    static HOST: RefCell<Weak<WindowHost>> = const { RefCell::new(Weak::new()) };
}

/// The live engine tab whose app tab id (the key of its strip row) is `id`, for a store provider that acts on a page,
/// such as the page search of the find bar. `None` before the launch or after the tab closed.
pub fn tab_with_app_id(id: &str) -> Option<Retained<Tab>> {
    HOST.with_borrow(|host| {
        host.upgrade()?
            .chrome()
            .tab_registry()
            .borrow()
            .tab_with_app_id(id)
    })
}
