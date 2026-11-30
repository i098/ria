// Ria original, no Ardia source.

//! `RIA_LIVE_SHOT` for the route of `RIA_OPEN` in the installed app.

use std::path::PathBuf;
use std::time::Duration;

use objc2::rc::Retained;
use objc2_app_kit::NSWindow;

use super::host_launch::after;

/// When `RIA_LIVE_SHOT` names a folder: once the screen of route `name` has drawn, write `open-<name>.png` of the
/// browser window and `open-<name>-window.png` of the route's own window, rendered offscreen so nothing comes to the
/// front.
pub(super) fn after_launch(
    name: String,
    main: Option<Retained<NSWindow>>,
    own: impl FnOnce() -> Option<Retained<NSWindow>> + 'static,
) {
    let Some(dir) = std::env::var_os("RIA_LIVE_SHOT").map(PathBuf::from) else {
        return;
    };
    after(Duration::from_millis(1500), move || {
        for (window, suffix) in [(main, ""), (own(), "-window")] {
            let Some(window) = window else { continue };
            let path = dir.join(format!("open-{name}{suffix}.png"));
            match ria_surface::shot(&window, &path) {
                Ok(()) => eprintln!("[ria] shot {}", path.display()),
                Err(error) => eprintln!("[ria] shot {}: {error}", path.display()),
            }
        }
    });
}
