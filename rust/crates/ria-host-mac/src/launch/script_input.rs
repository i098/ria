// Ria original, no Ardia source.

//! The input of `RIA_SCRIPT` that runs in the Rune layers of the first browser window: typing into the field that
//! shows, a new tab, a tab close, and a picture of the window (issue #549).

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use ria_surface::WindowHost as Surface;
use ria_ui::host::{Host, StripAction, TabAction};
use ria_ui::omnibox::bar::dev_driver::OmniboxDriver;
use ria_ui::omnibox::bar::omnibox::with_bar;
use ria_ui::route::Route;

use super::strip_layer::ChromeState;

type ScriptTarget = (Weak<Surface<ChromeState>>, Option<Retained<NSWindow>>);

thread_local! {
    /// The Rune layers and the window of the first browser window.
    static SCRIPTED: RefCell<ScriptTarget> = const { RefCell::new((Weak::new(), None)) };
}

/// Keeps the layers of the first browser window that opens.
pub(super) fn register(surface: &Rc<Surface<ChromeState>>, window: Option<Retained<NSWindow>>) {
    SCRIPTED.with(|s| {
        let mut s = s.borrow_mut();
        if s.0.upgrade().is_none() {
            *s = (Rc::downgrade(surface), window);
        }
    });
}

/// Writes a picture of the first browser window to `path`, rendered offscreen so nothing comes to the front.
pub fn shot(path: &std::path::Path) -> Result<(), String> {
    let window = SCRIPTED
        .with(|s| s.borrow().1.clone())
        .ok_or("no browser window")?;
    ria_surface::shot(&window, path)
}

/// Runs `edit` on the layer state that holds the `ui`: the overlay layer's while a floating overlay shows
/// (`strip_layer::move_ui`), else the chrome layer's. Returns `None` when the window or its layers are not ready.
fn edit<R>(edit: impl FnOnce(&mut ChromeState) -> R) -> Option<R> {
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

/// Types `text` into the field that shows, as a user does: the Search Tabs field when that panel shows, else the
/// command bar, which opens first (Cmd+L). Returns false when the window is not ready.
pub fn type_text(text: &str) -> bool {
    edit(|state| type_into(state, text)).is_some()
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

fn type_into(state: &mut ChromeState, text: &str) {
    if state.ui.overlays.contains(&Route::SearchTabs) {
        let query = &mut state.ui.search_tabs.query;
        query.replace_text(text.to_owned());
        query.set_caret(text.len());
        return;
    }
    if !state.ui.overlays.contains(&Route::CommandBar) {
        state.ui.open(Route::CommandBar);
    }
    if !state.ui.bar.mounted {
        let tab = state.tabs().into_iter().find(|t| t.active).map(|t| t.key);
        let initial = state.address.text.clone();
        state
            .ui
            .bar
            .open(false, &tab.unwrap_or_default(), &initial, 0);
    }
    with_bar(state, None, |bar, host| {
        OmniboxDriver { bar, host }.type_text(text)
    });
}
