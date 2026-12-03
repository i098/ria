// Ria original, no Ardia source.

//! The input of `RIA_SCRIPT` that runs in the Rune layers of the first browser window: typing into the field that
//! shows, a new tab, a tab close, and a picture of the window (issue #549).

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem, NSUserInterfaceItemIdentification};
use objc2_foundation::NSString;
use ria_ui::host::{Host, StripAction, TabAction};
use ria_ui::omnibox::bar::dev_driver::type_shown;

use ria_ui::host::STRIP_HEIGHT;
use ria_ui::route::Route;

use super::strip_layer::{ChromeState, SCRIPTED};
/// Runs `edit` on the layer state that holds the `ui`: the overlay layer's while a floating overlay shows
/// (`strip_layer::move_ui`), else the chrome layer's. Returns `None` when the window or its layers are not ready.
pub(super) fn edit<R>(edit: impl FnOnce(&mut ChromeState) -> R) -> Option<R> {
    let surface = SCRIPTED.with(|s| s.borrow().0.upgrade())?;
    let mut edit = Some(edit);
    let done = surface
        .edit_overlay(|overlay| overlay.owns.then(|| edit.take().map(|f| f(overlay))))
        .flatten()
        .flatten()
        .or_else(|| surface.edit_chrome(|chrome| edit.take().map(|f| f(chrome)))?);
    surface.mark_dirty(true, true);
    done
}

/// `openWindow` of a link (`ArdiaWebView+Peek.mm` `emit:`): a peek opens its card over the active tab of the
/// browser window. The other dispositions (a new window, a split, a background tab) are not ported yet.
pub(super) fn open_window(payload: serde_json::Value) {
    let Some(url) = payload["url"].as_str() else {
        return;
    };
    if payload["disposition"] != "peek" {
        return eprintln!("[ria] openWindow {payload}: not ported yet");
    }
    let point = &payload["point"];
    let from = point["x"]
        .as_f64()
        .zip(point["y"].as_f64())
        .map(|(x, y)| [x, y - f64::from(STRIP_HEIGHT)]);
    let opened = edit(|state| {
        let source = state.tabs().into_iter().find(|t| t.active).map(|t| t.key);
        ria_ui::peek::overlay::open_link(&source.unwrap_or_default(), url, from);
        state.ui_mut().open(Route::Peek);
    });
    eprintln!("[ria] peek {url}: opened={}", opened.is_some());
}

/// Writes a picture of the first browser window to `path`, rendered offscreen so nothing comes to the front.
pub fn shot(path: &std::path::Path) -> Result<(), String> {
    let window = SCRIPTED
        .with(|s| s.borrow().1.clone())
        .ok_or("no browser window")?;
    ria_surface::shot(&window, path)
}

/// Shift-clicks the middle of the first browser window's page, so a link there opens a peek. The page view gets the
/// click straight, as `ArdiaChromeWindowHost+Dev.mm` clicks a page: a window in the background drops a first click.
/// The mouse-up also goes through `NSApp`, where the peek monitor checks it (`ArdiaWebView+Peek.mm`
/// `devPostPeekMouseUp:`). Returns false when the window or its page is not ready.
pub fn shift_click() -> bool {
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
    let (Some(window), Some(mtm)) = (
        SCRIPTED.with(|s| s.borrow().1.clone()),
        objc2::MainThreadMarker::new(),
    ) else {
        return false;
    };
    let size = window.contentLayoutRect().size;
    let point = objc2_foundation::NSPoint::new(size.width / 2.0, size.height / 2.0);
    let Some(page) = window.contentView().and_then(|view| view.hitTest(point)) else {
        return false;
    };
    let time = objc2_foundation::NSProcessInfo::processInfo().systemUptime();
    let event = |kind| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind, point, NSEventModifierFlags::Shift, time, window.windowNumber(), None, 0, 1, 1.0,
    )
    };
    let (Some(down), Some(up)) = (
        event(NSEventType::LeftMouseDown),
        event(NSEventType::LeftMouseUp),
    ) else {
        return false;
    };
    page.mouseDown(&down);
    page.mouseUp(&up);
    NSApplication::sharedApplication(mtm).sendEvent(&up);
    true
}

/// Types `text` into the field that shows, as a user does: the Search Tabs field when that panel shows, else the
/// command bar, which opens first (Cmd+L). Returns false when the window is not ready.
pub fn type_text(text: &str) -> bool {
    edit(|state| type_shown(state, text)).is_some()
}

/// Opens a new tab, as the New Tab button does. Returns false when the window is not ready.
pub fn new_tab() -> bool {
    edit(|state| state.tab(TabAction::NewTab)).is_some()
}

/// Closes the first tab of the strip, as its close button does. Returns false when there is no tab to close.
pub fn close_first_tab() -> bool {
    edit(|state| {
        let key = state.strip.borrow().rows.first().map(|r| r.key.clone());
        key.map(|key| state.strip(StripAction::Close(key)))
    })
    .flatten()
    .is_some()
}

/// Runs the main menu row of command `id`, as a click on it does (`NSMenu performActionForItemAtIndex:`). Returns
/// false when the menu has no such row.
pub fn menu_command(id: &str) -> bool {
    fn find(menu: &NSMenu, identifier: &NSString) -> Option<(Retained<NSMenu>, isize)> {
        let items = menu.itemArray();
        let own = |item: &NSMenuItem| {
            item.identifier()
                .is_some_and(|id| id.isEqualToString(identifier))
        };
        if let Some(index) = items.iter().position(|item| own(&item)) {
            return Some((menu.retain(), index as isize));
        }
        items
            .iter()
            .find_map(|item| item.submenu().and_then(|sub| find(&sub, identifier)))
    }
    let identifier = NSString::from_str(&format!("ardia.command.{id}"));
    let found = MainThreadMarker::new()
        .and_then(|mtm| NSApplication::sharedApplication(mtm).mainMenu())
        .and_then(|main| find(&main, &identifier));
    let Some((menu, index)) = found else {
        return false;
    };
    menu.performActionForItemAtIndex(index);
    true
}

/// Swipes `back` or forward over the middle of the first browser window, or over its sidebar when `sidebar`, with
/// synthetic trackpad events sent through `NSApp`, the path a real trackpad swipe takes, and logs the trace and whether the page hooks are installed.
/// Returns false when the window is not ready.
pub fn swipe(back: bool, sidebar: bool) -> bool {
    let Some(window) = SCRIPTED.with(|s| s.borrow().1.clone()) else {
        return false;
    };
    let size = window.contentLayoutRect().size;
    // The pager tracks half the finger travel, so a sidebar swipe travels past half the sidebar at that scale.
    let step = if sidebar { 70 } else { 30 };
    let dx = if back { step } else { -step };
    let steps = vec![
        serde_json::json!({"phase": "began", "dx": 0, "dispatch": "app"}),
        serde_json::json!({"phase": "changed", "dx": dx, "dispatch": "app"}),
        serde_json::json!({"phase": "changed", "dx": dx, "dispatch": "app"}),
        // The monitor emits `began` at 60 pt; this step emits `changed` past `SWIPE_UNIT` (75 pt), so it confirms.
        // The fingers then rest 5 s, past the 3 s gap after the step, so a `shot` step can take the confirmed capsule
        // (issue #579).
        serde_json::json!({"phase": "changed", "dx": dx, "dispatch": "app", "delayMs": 5000}),
        serde_json::json!({"phase": "ended", "dx": 0, "dispatch": "app"}),
    ];
    let hooks = crate::swipe::ardia_swipe::hooks().is_some();
    let x = if sidebar {
        ria_state::shared::window_layout::DEFAULT_SIDEBAR_WIDTH / 2.0
    } else {
        size.width / 2.0
    };
    let point = objc2_foundation::NSPoint::new(x, size.height / 2.0);
    crate::swipe::ardia_swipe::simulate_in_window(&window, point, steps, true, move |trace| {
        eprintln!("[ria] script swipe back={back} hooks={hooks} trace={trace}");
    });
    true
}
