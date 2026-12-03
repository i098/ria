// Ported from ardia packages/ardiacore/ios/ArdiaEarlyWindow.mm at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// The tab delegate also uses ArdiaLaunchTabHolder.mm.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSColor, NSImage, NSImageView, NSScreen, NSView, NSWindow,
    NSWindowDidResizeNotification, NSWindowWillCloseNotification,
};
use objc2_foundation::{
    NSData, NSNotification, NSNotificationCenter, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString,
};

use crate::core::bindings::{Profile, Tab, Window};
use crate::tabs::ardia_web_view::ArdiaWebView;

impl BrowserWindow {
    pub(super) fn bundled_page_script() -> Option<String> {
        objc2_foundation::NSBundle::mainBundle()
            .pathForResource_ofType(
                Some(&NSString::from_str("page_script")),
                Some(&NSString::from_str("js")),
            )
            .and_then(|path| std::fs::read_to_string(path.to_string()).ok())
    }
}

use super::early_window_layouts::{Layout, page_rect};
use super::host_launch::{LaunchEvent, Observer};

const RESIZE: NSAutoresizingMaskOptions =
    NSAutoresizingMaskOptions::ViewWidthSizable.union(NSAutoresizingMaskOptions::ViewHeightSizable);

pub(super) struct BrowserWindow {
    _core: Retained<Window>,
    _tab: Retained<Tab>,
    _delegate: Retained<TabDelegate>,
    closed: Rc<Cell<bool>>,
    close_observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl BrowserWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        profile: &Profile,
        url: &str,
        layout: Option<Layout>,
        show: bool,
        inactive: bool,
        observer: &Observer,
        loaded: Rc<dyn Fn(&Tab)>,
        did_close: impl Fn() + 'static,
    ) -> Self {
        let mtm = MainThreadMarker::new().expect("open launch window on the main thread");
        let rect = layout.as_ref().map_or_else(
            || frame([0.0, 0.0, 1360.0, 860.0]),
            |layout| frame(layout.frame),
        );
        // SAFETY: the engine loaded the class and all AppKit calls run on the main thread.
        let core = unsafe {
            Window::init_with_content_rect(msg_send![class!(ArdiaCoreWindow), alloc], rect)
        };
        let window = core.window();
        window.setTitle(&NSString::from_str("Ria"));
        window.setMinSize(NSSize::new(720.0, 460.0));
        if layout.is_none() {
            window.center();
        } else if let Some(screen) = window.screen().or_else(|| NSScreen::mainScreen(mtm)) {
            window.setFrame_display(
                window.constrainFrameRect_toScreen(rect, Some(&screen)),
                false,
            );
        }
        let host = core.host_view();
        core.prepare_profile(profile);
        core.set_active_profile(Some(profile));
        if layout.is_some() {
            profile.warm_spare_renderer();
        }
        let tab = core.open_tab(&NSString::from_str(url), profile, true);
        let delegate = TabDelegate::new(window.clone(), observer.clone(), loaded);
        crate::tabs::ardia_web_view_peek::set_open_window(Some(Rc::new(
            super::script_input::open_window,
        )));
        // SAFETY: the delegate implements the optional callbacks we use and stays owned by this window.
        unsafe { tab.set_delegate(Some(&delegate)) };
        core.activate_tab(&tab);
        let page = tab.view();
        if let Some(page) = &page {
            page.removeFromSuperview();
        }
        let bounds = host.bounds();
        let (parent, page_bounds) = layout
            .as_ref()
            .and_then(|layout| {
                let card = page_rect(bounds.size.width, bounds.size.height, layout.card)?;
                let rect = page_rect(bounds.size.width, bounds.size.height, layout.page)?;
                let cover = NSView::initWithFrame(NSView::alloc(mtm), frame(card));
                cover.setWantsLayer(true);
                if let Some(layer) = cover.layer() {
                    layer.setMasksToBounds(true);
                    // SAFETY: CALayer takes a CGFloat corner radius on macOS.
                    let _: () =
                        unsafe { msg_send![&*layer, setCornerRadius: layout.radius.min(64.0)] };
                    if let Some([r, g, b, a]) = layout.page_color {
                        let color = NSColor::colorWithSRGBRed_green_blue_alpha(
                            r.clamp(0.0, 1.0),
                            g.clamp(0.0, 1.0),
                            b.clamp(0.0, 1.0),
                            a.clamp(0.0, 1.0),
                        )
                        .CGColor();
                        // SAFETY: CALayer takes a borrowed CGColor and retains it as needed.
                        let _: () = unsafe { msg_send![&*layer, setBackgroundColor: &*color] };
                    }
                }
                cover.setAutoresizingMask(RESIZE);
                host.addSubview(&cover);
                Some((
                    cover,
                    frame([rect[0] - card[0], rect[1] - card[1], rect[2], rect[3]]),
                ))
            })
            .unwrap_or((host.clone(), bounds));
        if let Some(page) = &page {
            page.setFrame(page_bounds);
            page.setAutoresizingMask(RESIZE);
            page.setHidden(false);
            tab.note_in_shown_slot();
            parent.addSubview(page);
        }
        if tab.loading()
            && let Some(layout) = &layout
            && let Some([width, height]) = layout.picture_size
            && let Some(bytes) = &layout.picture
            && (window.frame().size.width - width).abs() < 0.5
            && (window.frame().size.height - height).abs() < 0.5
            && let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
        {
            let picture = NSImageView::initWithFrame(NSImageView::alloc(mtm), bounds);
            picture.setImage(Some(&image));
            host.addSubview(&picture);
            delegate.ivars().picture.replace(Some(picture));
            let weak = Weak::new(&*delegate);
            let resize = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
                if let Some(delegate) = weak.load() {
                    delegate.drop_picture();
                }
            });
            let center = NSNotificationCenter::defaultCenter();
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(NSWindowDidResizeNotification),
                    Some(&window),
                    None,
                    &resize,
                )
            };
            delegate.ivars().resize_observer.replace(Some(token));
            let release = delegate.clone();
            super::host_launch::after(std::time::Duration::from_secs(5), move || {
                release.drop_picture()
            });
        }
        if show {
            if inactive {
                core.show_inactive();
                // Behind other windows but at the normal level: a click raises it, so Rune can draw.
                window.orderBack(None);
            } else {
                window.makeKeyAndOrderFront(None);
            }
        }
        let title = tab.title();
        if title.length() != 0 {
            delegate.report_title(&title);
        }
        let closed = Rc::new(Cell::new(false));
        let flag = closed.clone();
        let on_close = RcBlock::new(move |_: NonNull<NSNotification>| {
            flag.set(true);
            did_close();
        });
        // SAFETY: AppKit posts this notification on the main thread.
        let close_observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSWindowWillCloseNotification),
                Some(&window),
                None,
                &on_close,
            )
        };
        Self {
            _core: core,
            _tab: tab,
            _delegate: delegate,
            closed,
            close_observer,
        }
    }
}

impl BrowserWindow {
    pub fn core(&self) -> &Retained<Window> {
        &self._core
    }

    pub fn tab(&self) -> &Retained<Tab> {
        &self._tab
    }

    /// Open `url` in a new foreground tab of this window.
    pub fn open_url(&self, url: &str) {
        if let Some(profile) = self._core.active_profile() {
            let tab = self
                ._core
                .open_tab(&NSString::from_str(url), &profile, true);
            self._core.activate_tab(&tab);
        }
    }

    /// True after the user closed the window.
    pub fn closed(&self) -> bool {
        self.closed.get()
    }

    /// Bring a minimized or hidden window to the front.
    pub fn reveal(&self) {
        let window = self._core.window();
        if window.isMiniaturized() {
            window.deminiaturize(None);
        }
        window.makeKeyAndOrderFront(None);
    }
}

impl Drop for BrowserWindow {
    fn drop(&mut self) {
        // SAFETY: the token came from the default notification center.
        unsafe {
            NSNotificationCenter::defaultCenter().removeObserver((*self.close_observer).as_ref())
        };
    }
}

fn frame([x, y, width, height]: [f64; 4]) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

struct TabIvars {
    window: Retained<NSWindow>,
    observer: Observer,
    picture: RefCell<Option<Retained<NSImageView>>>,
    resize_observer: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
    loaded: Rc<dyn Fn(&Tab)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "RiaLaunchTabDelegate"]
    #[ivars = TabIvars]
    struct TabDelegate;

    impl TabDelegate {
        #[unsafe(method(tabDidChangeTitle:))]
        fn title_changed(&self, tab: &Tab) {
            self.report_title(&tab.title());
        }

        #[unsafe(method(tabDidChangeLoading:))]
        fn loading_changed(&self, tab: &Tab) {
            if !tab.loading() {
                let url = tab.url().to_string();
                if !url.is_empty() && !url.starts_with("about:") {
                    (self.ivars().loaded)(tab);
                }
                self.drop_picture();
            }
        }

        #[unsafe(method(tabWillClose:))]
        fn tab_will_close(&self, _tab: &Tab) {
            self.drop_picture();
        }

        /// Ardia's page view is the delegate of its tab; here the launch tab's delegate hands the message to it.
        #[unsafe(method(tab:didReceivePageMessage:json:frame:main:origin:))]
        fn page_message(
            &self,
            tab: &Tab,
            kind: &NSString,
            json: &NSString,
            frame: Option<&NSString>,
            main: bool,
            origin: Option<&NSString>,
        ) {
            if let Some(page) = ArdiaWebView::for_tab(tab) {
                let text = |s: Option<&NSString>| s.map(NSString::to_string).unwrap_or_default();
                page.page_message(
                    tab,
                    &kind.to_string(),
                    &json.to_string(),
                    &text(frame),
                    main,
                    &text(origin),
                );
            }
        }
    }
);

impl TabDelegate {
    fn new(
        window: Retained<NSWindow>,
        observer: Observer,
        loaded: Rc<dyn Fn(&Tab)>,
    ) -> Retained<Self> {
        let this = Self::alloc().set_ivars(TabIvars {
            window,
            observer,
            picture: RefCell::default(),
            resize_observer: RefCell::default(),
            loaded,
        });
        // SAFETY: ivars are set and NSObject's initializer takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    fn drop_picture(&self) {
        if let Some(token) = self.ivars().resize_observer.take() {
            unsafe { NSNotificationCenter::defaultCenter().removeObserver((*token).as_ref()) };
        }
        if let Some(picture) = self.ivars().picture.take() {
            picture.removeFromSuperview();
        }
    }

    fn report_title(&self, title: &NSString) {
        let ivars = self.ivars();
        ivars.window.setTitle(title);
        (ivars.observer)(LaunchEvent::TabTitle(title.to_string()));
    }
}
