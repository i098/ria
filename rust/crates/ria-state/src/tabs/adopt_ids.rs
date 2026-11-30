// Ported from ardia apps/browser/src/state/tabs/adoptIds.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Adopt ids: `<kind>:<key>` names of a page that a new tab takes over.

use super::page_session::wake_of;
use crate::browser::{AdoptId, Tab};

const KINDS: [&str; 6] = ["restore", "clone", "tab", "ardiacore", "webkit", "link"];

pub fn restore_id(tab_id: &str) -> AdoptId {
    format!("restore:{tab_id}")
}

pub fn clone_id(tab_id: &str) -> AdoptId {
    format!("clone:{tab_id}")
}

/// `adoptKind`: the kind and the key of `id`, or `None` when `id` is no adopt id.
pub fn adopt_kind(id: Option<&str>) -> Option<(&str, &str)> {
    let (kind, key) = id?.split_once(':')?;
    KINDS.contains(&kind).then_some((kind, key))
}

pub fn as_adopt_id(id: Option<&str>) -> Option<AdoptId> {
    adopt_kind(id).and(id).map(str::to_owned)
}

pub fn is_adopt_kind(id: Option<&str>, kind: &str) -> bool {
    adopt_kind(id).is_some_and(|(k, _)| k == kind)
}

pub fn pending_restore(t: Option<&Tab>) -> Option<String> {
    match adopt_kind(wake_of(t).map(String::as_str)) {
        Some(("restore", key)) => Some(key.to_owned()),
        _ => None,
    }
}
