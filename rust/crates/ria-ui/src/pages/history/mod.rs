// Ria original, no Ardia source.

//! The History page (issue #266): the visits of the tab's profile, grouped by local day, with search, selection,
//! the row menu and bulk removal. `crate::shell` draws it for `Route::HistoryPage` (`RIA_OPEN=history-page`).
//!
//! The page reads its visits and requests through [`source`]; its query, selection and pending removal live in
//! [`HistoryUi`], the `history` field of the window's `Ui`.

pub mod history_layout;
pub mod history_list;
pub mod history_page;
pub mod history_row;
pub mod source;

pub use history_page::{HistoryUi, view};
