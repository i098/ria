// Ria original, no Ardia source.
//! The window controls of Ardia's `components/window/` (issue #323): the drawn menu, minimize, maximize and close
//! buttons, and the two error screens. [`view`] is the screen of the route `window-controls`.

pub mod browser;
pub mod dev_error;
pub mod leading;
pub mod native_skew;
pub mod state;
pub mod window;

use rune::{Cx, El, el};

use crate::host::Host;
use crate::window::card::theme_scope::{ThemeFacts, profile_theme, theme_scope};
use state::Screen;

/// `Route::WindowControls`: the placed controls over the window, in the theme of the window (`RIA_WINDOW_CONTROLS`
/// picks the case, see [`state`]).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let facts = ThemeFacts {
        dark: cx.system_dark(),
        ..ThemeFacts::default()
    };
    match state::screen() {
        Screen::RenderError => {
            panic!("RIA_WINDOW_CONTROLS=render-error: the window controls failed to build")
        }
        Screen::Skew => native_skew::start_skewed(
            "Native API skew: the app expects a newer native API than this build has. Rebuild Ria.",
        ),
        Screen::Controls => theme_scope(false, profile_theme("profile-1", facts), facts, || {
            el().key("window-controls-area")
                .w_full()
                .h_full()
                .children(browser::browser_window_controls::<S>())
        }),
    }
}
