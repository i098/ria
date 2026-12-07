// Ria original, no Ardia source.

//! The store providers of the app (milestone 1, issues #466 to #471). Each data family has its own file here with a
//! `register` function that puts its store in place of the seed provider of its screens: through a `Providers` setter
//! (`providers.set_bookmarks(...)`) or the `set_source` of the screen's own source module. A family adds its file and
//! one line to `mod` and one line to [`FAMILIES`]; it touches no other family's file.
//!
//! The seed providers of `ria-ui` stay the fallback of the tests and of a window that the engine cannot serve.

mod bookmarks;
mod downloads;
mod extensions;
mod find;
mod hidden_elements;
mod history;
mod live;
mod omnibox;
mod onboarding;
mod plugins;
mod settings;
mod site_controls;
mod tabs;

use ria_host_mac::launch::app_data::AppData;
use ria_ui::provider::Providers;

/// The `register` function of each family, in the order the launch runs them.
const FAMILIES: &[fn(&AppData, &mut Providers)] = &[
    bookmarks::register,
    history::register,
    live::register,
    omnibox::register,
    downloads::register, // issue #467
    tabs::register,
    settings::register,        // issue #468
    onboarding::register,      // issue #470
    plugins::register,         // issue #470
    hidden_elements::register, // issue #558
    find::register,            // issue #597
    site_controls::register,   // issue #578
    extensions::register,      // issue #470
];

/// Put the store of each family in the providers of a new browser window (`host_launch::run`).
pub fn register(data: &AppData, providers: &mut Providers) {
    for family in FAMILIES {
        family(data, providers);
    }
}
