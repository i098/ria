// Ria original, no Ardia source.

//! The Settings window (issue #257): its state, its view and its effects.
//!
//! - [`window`]: the layout, the pane hold, the reveal and the effects ([`window::poll`]).
//! - [`sidebar`]: the pane list. [`search`]: the field and the results, ranked by [`search_match`] and laid out by
//!   [`result_layout`].
//! - [`nav`], [`search_state`] and [`sheet`]: the stores of the window, as fields of [`SettingsUi`].
//! - [`placeholder`]: the stores that Ria does not have yet.

pub mod nav;
pub mod placeholder;
pub mod result_layout;
pub mod search;
pub mod search_match;
pub mod search_state;
pub mod sheet;
pub mod sidebar;
#[allow(clippy::module_inception)]
pub mod window;

use rune::{Cx, El, TextEdit};

use crate::host::Host;
use crate::settings::index::SettingsPane;
use nav::{Nav, SettingsPlace};
use search::Selected;
use search_state::SearchUi;
use sheet::Sheet;

/// The deadlines and remembered values of the window's effects ([`window::poll`]). Times are `Tx::clock` seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timers {
    /// The opening's empty-content check; infinite once done.
    pub empty_check: Option<f64>,
    /// The key of the place that waits for its data, and when its hold ends.
    pub hold: Option<(String, f64)>,
    /// The key whose hold ran out (`expired`).
    pub expired: Option<String>,
    /// The last place shown (`last`).
    pub last: Option<SettingsPlace>,
    /// Every pane was prepared once.
    pub prefetched: bool,
    /// The pane that `trackSettingsSection` heard last.
    pub tracked: Option<SettingsPane>,
    /// The page key of the scroll reset.
    pub page: Option<String>,
    /// The shown key of the last poll (`switched`).
    pub switched: Option<String>,
    /// The stamp of the reveal that waits for its anchor, whether its pane had just switched, and when it stops waiting.
    pub reveal_armed: Option<(u64, bool, f64)>,
    /// The first command keys and when they settle; infinite once noted.
    pub key_settle: Option<(String, f64)>,
    /// The selected row and when its preview runs; infinite once run.
    pub preview: Option<(Option<Selected>, f64)>,
}

/// The state of the Settings window, a field of [`crate::host::Ui`].
#[derive(Clone, Default)]
pub struct SettingsUi {
    pub nav: Nav,
    pub search: SearchUi,
    /// The text of the search field.
    pub field: TextEdit,
    pub sheet: Option<Sheet>,
    pub timers: Timers,
}

/// The screen of the Settings window.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    window::window(state, cx)
}
