// Ported from ardia apps/browser/src/components/site/Autofill.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `NetworkBadge`: the 28 by 19 card network badge.
//!
//! Changes from Ardia: the Saved cards page (#271) ported `NetworkBadge` first, as
//! `settings::autofill::profile_autofill::network_badge`; this module re-exports it, so the badge has one port, and
//! adds the strip of every network that the fixture page shows.

use rune::{El, row};

pub use crate::settings::autofill::placeholder::CardNetwork;
pub use crate::settings::autofill::profile_autofill::network_badge;
use crate::ui::theme::space;

/// Every network of `CARD_BADGES` (`site/tokens.ts:32-41`), with the fallback last.
pub const NETWORKS: [CardNetwork; 8] = [
    CardNetwork::Visa,
    CardNetwork::Mastercard,
    CardNetwork::Amex,
    CardNetwork::Discover,
    CardNetwork::Diners,
    CardNetwork::Jcb,
    CardNetwork::Unionpay,
    CardNetwork::Card,
];

/// The badge of each network in a row.
pub fn badges() -> El {
    row()
        .gap(space::S)
        .items_center()
        .children(NETWORKS.into_iter().map(network_badge))
}
