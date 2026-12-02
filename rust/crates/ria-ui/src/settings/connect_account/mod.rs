// Ported from ardia apps/browser/src/components/settings/panes/ConnectAccountSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Connect Account sheet of live folders (issue #272).
//!
//! - [`connect_sheet`]: the sheet, its state ([`connect_sheet::ConnectUi`]) and `Help`.
//! - [`forms`]: the body of each source.
//! - [`placeholder`]: the stores that Ria does not have yet.

pub mod connect_sheet;
pub mod forms;
pub mod placeholder;

use rune::{Cx, El, el};

use crate::host::Host;

/// `RIA_OPEN=settings-connect-account`: the Automations pane with the sheet open over it, for the source of
/// `RIA_CONNECT_ACCOUNT` (GitHub by default; see [`connect_sheet::ConnectUi::fixture`]).
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    el().w_full()
        .h_full()
        .child(crate::settings::automations::view(state, cx))
        .child(el().absolute(0.0, 0.0).w_full().h_full().child(
            connect_sheet::connect_account_sheet::<S>(&state.ui().connect_account),
        ))
}
