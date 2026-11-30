// Ria original, no Ardia source.

//! What a store provider of the app reaches in the host (issue #466): the engine call layer with its events, the
//! loaded profile, and a redraw of the Rune layers after the provider's data changed.
//!
//! Ardia's stores call the engine and listen to its events through `packages/ardiacore/src/engine`. A provider of
//! Ria makes the same calls with `ria_engine::api::call_symbol` and listens with `ria_engine::api::subscribe` (or
//! `Engine::on_event`), on [`AppData::engine`] and [`AppData::profile_dir`]. The window, tab and navigation events reach
//! the app through the launch `Observer` (`LaunchEvent::WindowOpened`, `StripRows`, `TabTitle`, `Emit`).

use std::cell::RefCell;
use std::rc::Rc;

use ria_engine::call::Engine;
use ria_ui::provider::Providers;

/// The registration of the app: it puts its store providers in place of the seed providers of a browser window. The
/// launch calls it once for each browser window that it opens, after the profile loads and before the window draws.
pub type Register = Rc<dyn Fn(&AppData, &mut Providers)>;

type Redraw = Box<dyn Fn()>;

/// The engine and the profile of one browser window, for the store providers.
#[derive(Clone)]
pub struct AppData {
    engine: Engine,
    profile: String,
    profile_dir: String,
    redraw: Rc<RefCell<Vec<Redraw>>>,
}

impl AppData {
    pub(super) fn new(engine: Engine, profile: &str, profile_dir: String) -> Self {
        Self {
            engine,
            profile: profile.to_owned(),
            profile_dir,
            redraw: Rc::default(),
        }
    }

    /// The engine call layer of the app, the one whose event sink is live.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The directory name of the loaded profile: `Default` or `Profile <id>`.
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// The folder of the loaded profile: the `profile_dir` of each engine call.
    pub fn profile_dir(&self) -> &str {
        &self.profile_dir
    }

    /// Draw the Rune layers of the window again, after a provider's data changed outside a user action.
    pub fn redraw(&self) {
        for redraw in self.redraw.borrow().iter() {
            redraw();
        }
    }

    pub(super) fn on_redraw(&self, redraw: impl Fn() + 'static) {
        self.redraw.borrow_mut().push(Box::new(redraw));
    }
}
