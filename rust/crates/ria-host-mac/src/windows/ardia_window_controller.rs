// Ported from ardia packages/ardiacore/ios/ArdiaWindowController.mm at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// Companion declaration: packages/ardiacore/ios/ArdiaWindowController.h.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Retained, Weak as ObjcWeak};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSEvent, NSView, NSWindow, NSWindowWillCloseNotification};
use objc2_foundation::{
    NSComparisonResult, NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize, NSString,
    NSUUID,
};
use ria_engine::call::main_queue;

use super::ardia_reserved_keys::{KeyContext, ReservedKeys};
use super::ardia_traffic_lights::TrafficLights;
use super::ardia_window_full_screen::FullScreen;
use crate::core::bindings::{Profile, Tab, Window};
use crate::launch::system_signals;

const CHROME_CLAIM: Duration = Duration::from_secs(20);
const CLOSING_HOLD: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowKind {
    Normal,
    AwaitingApp,
    Stray,
    Standalone,
}

pub struct Controller {
    pub core: Retained<Window>,
    pub fullscreen: Rc<FullScreen>,
    pub traffic_lights: Option<Rc<TrafficLights>>,
    pub(super) root: RefCell<Option<Retained<NSView>>>,
    kind: Cell<WindowKind>,
    token: Option<Retained<NSString>>,
    profile: Option<ObjcWeak<Profile>>,
    mtm: MainThreadMarker,
    owner: Weak<Controllers>,
    _delegate: Retained<Delegate>,
    close_observer: Retained<AnyObject>,
    /// `hostChanges`: how many app moves of tabs in this window are running.
    pub host_changes: Cell<isize>,
    closing: RefCell<Vec<ObjcWeak<Tab>>>,
    show_inactive: Cell<bool>,
}

type TabHook = Box<dyn Fn(&Window, &Tab)>;

pub struct Controllers {
    mtm: MainThreadMarker,
    background: bool,
    allow_occlusion: bool,
    windows: RefCell<HashMap<*const NSWindow, Rc<Controller>>>,
    keys: ReservedKeys,
    should_close: Box<dyn Fn(&NSWindow) -> bool>,
    /// `ArdiaTabStrip removed:fromWindow:` and `[[self viewFor:tab] tabRemovedFromWindow:]`: the page host that holds
    /// the strips and the tab registry answers them.
    tab_removed: RefCell<Option<TabHook>>,
    /// `ArdiaTabStrip activated:inWindow:`: the page host that holds the strips answers it.
    tab_activated: RefCell<Option<TabHook>>,
}

impl Controllers {
    pub fn new(
        mtm: MainThreadMarker,
        background: bool,
        allow_occlusion: bool,
        should_close: impl Fn(&NSWindow) -> bool + 'static,
    ) -> Rc<Self> {
        Rc::new(Self {
            mtm,
            background,
            allow_occlusion,
            windows: RefCell::default(),
            keys: ReservedKeys::default(),
            should_close: Box::new(should_close),
            tab_removed: RefCell::default(),
            tab_activated: RefCell::default(),
        })
    }

    /// Install what runs when a tab leaves a controlled window.
    pub fn on_tab_removed(&self, removed: impl Fn(&Window, &Tab) + 'static) {
        *self.tab_removed.borrow_mut() = Some(Box::new(removed));
    }

    /// Install what runs when Chrome activates a tab in a controlled window.
    pub fn on_tab_activated(&self, activated: impl Fn(&Window, &Tab) + 'static) {
        *self.tab_activated.borrow_mut() = Some(Box::new(activated));
    }

    pub fn for_window(&self, window: &NSWindow) -> Option<Rc<Controller>> {
        self.windows
            .borrow()
            .get(&std::ptr::from_ref(window))
            .cloned()
    }

    pub fn all(&self) -> Vec<Rc<Controller>> {
        self.windows.borrow().values().cloned().collect()
    }

    pub fn holding(&self, tab: &Tab) -> Option<Rc<Controller>> {
        let profile = tab.profile()?;
        self.windows
            .borrow()
            .values()
            .find(|item| item.core.tabs_for_profile(&profile).containsObject(tab))
            .cloned()
    }

    pub fn user_sees(&self, window: &NSWindow) -> bool {
        self.for_window(window)
            .is_none_or(|controller| controller.utility() || controller.fullscreen.seen())
    }

    pub fn user_sees_only_through_window_server(&self, window: &NSWindow) -> bool {
        self.for_window(window).is_some_and(|controller| {
            !controller.utility() && controller.fullscreen.seen_only_by_window_server()
        })
    }

    pub fn reconsider_sight(&self, window: &NSWindow) {
        if let Some(controller) = self.for_window(window)
            && !controller.utility()
        {
            controller.fullscreen.reconsider_sight();
        }
    }

    pub fn make_normal(self: &Rc<Self>) -> Rc<Controller> {
        self.make(WindowKind::Normal, None)
    }
    pub fn make_chrome(self: &Rc<Self>) -> Rc<Controller> {
        self.make(WindowKind::AwaitingApp, None)
    }
    pub fn make_stray(self: &Rc<Self>) -> Rc<Controller> {
        self.make(WindowKind::Stray, None)
    }

    pub fn standalone(self: &Rc<Self>, profile: &Profile) -> Rc<Controller> {
        if let Some(existing) = self
            .windows
            .borrow()
            .values()
            .find(|item| {
                item.kind() == WindowKind::Standalone
                    && item
                        .profile
                        .as_ref()
                        .and_then(ObjcWeak::load)
                        .is_some_and(|p| std::ptr::eq(&*p, profile))
            })
            .cloned()
        {
            return existing;
        }
        self.make(WindowKind::Standalone, Some(profile))
    }

    pub fn claim_chrome(&self, token: &NSString) -> Option<Rc<Controller>> {
        let controller = self
            .windows
            .borrow()
            .values()
            .find(|item| {
                item.kind() == WindowKind::AwaitingApp
                    && item
                        .token
                        .as_deref()
                        .is_some_and(|id| id.compare(token) == NSComparisonResult::Same)
            })
            .cloned()?;
        controller.kind.set(WindowKind::Normal);
        Some(controller)
    }

    fn make(self: &Rc<Self>, kind: WindowKind, profile: Option<&Profile>) -> Rc<Controller> {
        let decorated = matches!(kind, WindowKind::Normal | WindowKind::AwaitingApp);
        let size = if decorated {
            NSSize::new(1360., 860.)
        } else {
            NSSize::new(800., 600.)
        };
        // SAFETY: The engine has started and this is the AppKit main thread.
        let core = unsafe {
            Window::init_with_content_rect(self.mtm.alloc(), NSRect::new(NSPoint::ZERO, size))
        };
        if kind == WindowKind::Standalone {
            core.set_internal(true);
        }
        let window = core.window();
        let token = (kind == WindowKind::AwaitingApp).then(|| NSUUID::UUID().UUIDString());
        let traffic_lights = decorated.then(|| TrafficLights::configure(&window));
        let fullscreen = FullScreen::new(&core, self.mtm, self.background, self.allow_occlusion);
        let key = std::ptr::from_ref(&*window);
        let controller = Rc::new_cyclic(|weak: &Weak<Controller>| {
            let delegate = Delegate::new(weak.clone());
            let owner = Rc::downgrade(self);
            let on_close = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
                if let Some(owner) = owner.upgrade() {
                    let closed = owner.windows.borrow_mut().remove(&key);
                    drop(closed);
                }
            });
            // SAFETY: The controller retains the delegate required by the engine's weak reference.
            let close_observer = unsafe {
                core.set_delegate(Some(&delegate));
                NSNotificationCenter::defaultCenter()
                    .addObserverForName_object_queue_usingBlock(
                        Some(NSWindowWillCloseNotification),
                        Some(&window),
                        None,
                        &on_close,
                    )
                    .into()
            };
            Controller {
                core,
                fullscreen,
                traffic_lights,
                root: RefCell::default(),
                kind: Cell::new(kind),
                token,
                profile: profile.map(ObjcWeak::from),
                mtm: self.mtm,
                owner: Rc::downgrade(self),
                _delegate: delegate,
                close_observer,
                host_changes: Cell::new(0),
                closing: RefCell::default(),
                show_inactive: Cell::new(false),
            }
        });
        self.windows.borrow_mut().insert(key, controller.clone());
        if kind == WindowKind::AwaitingApp {
            let weak = Rc::downgrade(&controller);
            main_queue::after(
                CHROME_CLAIM,
                Box::new(move || {
                    let Some(controller) = weak.upgrade() else {
                        return;
                    };
                    controller.stop_awaiting_app();
                }),
            );
        }
        controller
    }
}

impl Controller {
    pub fn kind(&self) -> WindowKind {
        self.kind.get()
    }
    pub fn chrome_token(&self) -> Option<&NSString> {
        self.token.as_deref()
    }

    pub fn utility(&self) -> bool {
        matches!(self.kind(), WindowKind::Stray | WindowKind::Standalone)
    }

    pub(super) fn key_context(&self) -> KeyContext {
        if self.fullscreen.is_full_screen() {
            KeyContext::FullScreenBrowser
        } else {
            KeyContext::Windowed
        }
    }

    /// `showRequestedActive:` answer: Chrome asked to show the window without focus.
    pub fn shows_inactive(&self) -> bool {
        self.show_inactive.get()
    }

    /// `-noteClosing:`: the app closes `tab`; for 3 s the window counts as changing.
    pub fn note_closing(self: &Rc<Self>, tab: &Tab) {
        self.closing.borrow_mut().push(ObjcWeak::from(tab));
        let (weak, tab) = (Rc::downgrade(self), ObjcWeak::from(tab));
        main_queue::after(
            CLOSING_HOLD,
            Box::new(move || {
                if let (Some(controller), Some(tab)) = (weak.upgrade(), tab.load()) {
                    controller
                        .closing
                        .borrow_mut()
                        .retain(|item| item.load().is_some_and(|item| item != tab));
                }
            }),
        );
    }

    /// `-appChanging`: the app moves tabs in this window (`hostChanges`) or closes one.
    pub fn app_changing(&self) -> bool {
        self.host_changes.get() > 0 || self.closing.borrow().iter().any(|tab| tab.load().is_some())
    }

    /// `stopAwaitingApp` (`ArdiaWindowController.mm:120`): a Chrome-made window that no app claimed becomes stray,
    /// and closes when it holds no tab of a loaded profile. Its other tabs stay in the window: Ria has no JS app to
    /// hand them to (`HandOffTab`), so they are not offered.
    fn stop_awaiting_app(&self) {
        if self.kind() != WindowKind::AwaitingApp {
            return;
        }
        self.kind.set(WindowKind::Stray);
        let profiles = system_signals::current().map_or_else(Vec::new, |s| s.loaded_profiles());
        if !profiles
            .iter()
            .any(|p| self.core.tabs_for_profile(p).count() > 0)
        {
            self.core.close();
        }
    }

    /// `window:didRemoveTab:`: a stray, standalone or awaiting window with no tab of a loaded profile left closes.
    /// The tab also stops counting as closing.
    fn tab_removed(self: &Rc<Self>, tab: &Tab) {
        let (weak, removed) = (Rc::downgrade(self), tab.profile());
        if self.utility() || self.kind() == WindowKind::AwaitingApp {
            let weak = weak.clone();
            main_queue::post(Box::new(move || {
                let Some(controller) = weak.upgrade() else {
                    return;
                };
                let mut profiles =
                    system_signals::current().map_or_else(Vec::new, |s| s.loaded_profiles());
                profiles.extend(removed);
                if profiles
                    .iter()
                    .any(|p| controller.core.tabs_for_profile(p).count() > 0)
                {
                    return;
                }
                if controller.kind() == WindowKind::Normal {
                    return;
                }
                controller.core.close();
            }));
        }
        let tab = ObjcWeak::from(tab);
        main_queue::post(Box::new(move || {
            if let (Some(controller), Some(tab)) = (weak.upgrade(), tab.load()) {
                controller
                    .closing
                    .borrow_mut()
                    .retain(|item| item.load().is_some_and(|item| item != tab));
            }
        }));
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        // SAFETY: Detach the engine delegate and remove this controller's observer.
        unsafe {
            self.core.set_delegate(None);
            NSNotificationCenter::defaultCenter().removeObserver(&self.close_observer);
        }
    }
}

struct DelegateState(Weak<Controller>);

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "RiaWindowController"]
    #[ivars = DelegateState]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, window: &Window) -> bool {
            self.ivars().0.upgrade().and_then(|controller| controller.owner.upgrade())
                .is_none_or(|owner| (owner.should_close)(&window.window()))
        }

        #[unsafe(method(window:tab:didChangeFullscreen:))]
        fn tab_fullscreen(&self, _window: &Window, tab: &Tab, entered: bool) {
            if let Some(controller) = self.ivars().0.upgrade()
                && !controller.utility()
            {
                controller.fullscreen.page_changed(tab, entered);
            }
        }

        #[unsafe(method(window:preHandleKeyEvent:))]
        fn pre_handle_key(&self, _window: &Window, event: &NSEvent) -> bool {
            self.ivars().0.upgrade().is_some_and(|controller| controller.owner.upgrade().is_some_and(|owner| {
                owner.keys.perform(&NSApplication::sharedApplication(controller.mtm), event, controller.key_context())
            }))
        }

        #[unsafe(method(window:showRequestedActive:))]
        fn show_requested_active(&self, _window: &Window, active: bool) {
            if let Some(controller) = self.ivars().0.upgrade()
                && controller.kind() == WindowKind::AwaitingApp
            {
                controller.show_inactive.set(!active);
            }
        }

        #[unsafe(method(window:didRemoveTab:))]
        fn removed_tab(&self, window: &Window, tab: &Tab) {
            if let Some(controller) = self.ivars().0.upgrade() {
                if let Some(owner) = controller.owner.upgrade()
                    && let Some(removed) = owner.tab_removed.borrow().as_ref()
                {
                    removed(window, tab);
                }
                controller.tab_removed(tab);
            }
        }

        #[unsafe(method(window:didActivateTab:))]
        fn activated_tab(&self, window: &Window, tab: &Tab) {
            if let Some(owner) = self.ivars().0.upgrade().and_then(|controller| controller.owner.upgrade())
                && let Some(activated) = owner.tab_activated.borrow().as_ref()
            {
                activated(window, tab);
            }
        }

        #[unsafe(method(window:handleKeyEvent:))]
        fn handle_key(&self, window: &Window, event: &NSEvent) -> bool {
            self.ivars().0.upgrade().is_some_and(|controller| controller.owner.upgrade().is_some_and(|owner| {
                let app = NSApplication::sharedApplication(controller.mtm);
                let window = window.window();
                owner.keys.keeps_sidebar_key_in_page(&app, &window, event)
            }))
        }
    }
);

impl Delegate {
    fn new(controller: Weak<Controller>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(DelegateState(controller));
        // SAFETY: The allocation has its Rust ivars before NSObject initialization.
        unsafe { msg_send![super(this), init] }
    }
}
