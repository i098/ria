// Ported from ardia apps/browser/src/state/tabs/pageSession.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The page of a tab: loaded, adopted, frozen on a holder, asleep or idle.

use crate::browser::{AdoptId, Navigation, Tab, TabPage, navigation_to};

pub const IDLE: TabPage = TabPage::Idle { wake: None };
pub const ASLEEP: TabPage = TabPage::Asleep { wake: None };

pub fn loaded_page(nav: Navigation) -> TabPage {
    TabPage::Loaded { nav }
}

pub fn adopted_page(adopt: AdoptId, nav: Option<Navigation>) -> TabPage {
    TabPage::Adopted { adopt, nav }
}

pub fn has_page(t: &Tab) -> bool {
    matches!(t.page, TabPage::Loaded { .. } | TabPage::Adopted { .. })
}

pub fn has_loaded_page(t: &Tab) -> bool {
    !t.url.is_empty() && has_page(t)
}

pub fn navigation_of(t: Option<&Tab>) -> Option<&Navigation> {
    match &t?.page {
        TabPage::Loaded { nav } => Some(nav),
        TabPage::Adopted { nav, .. } => nav.as_ref(),
        _ => None,
    }
}

pub fn adopt_of(t: Option<&Tab>) -> Option<&AdoptId> {
    match &t?.page {
        TabPage::Adopted { adopt, .. } => Some(adopt),
        _ => None,
    }
}

pub fn has_navigated_page(t: &Tab) -> bool {
    !t.url.is_empty() && navigation_of(Some(t)).is_some()
}

pub fn holder_of_page(t: Option<&Tab>) -> Option<&str> {
    match &t?.page {
        TabPage::Frozen { holder_id, .. } => Some(holder_id),
        _ => None,
    }
}

pub fn has_own_or_shared_page(t: &Tab) -> bool {
    has_page(t) || matches!(t.page, TabPage::Frozen { .. })
}

pub fn is_asleep(t: Option<&Tab>) -> bool {
    matches!(t.map(|t| &t.page), Some(TabPage::Asleep { .. }))
}

pub fn is_lazy(t: &Tab) -> bool {
    !t.url.is_empty() && !has_page(t)
}

pub fn needs_page(t: &Tab) -> bool {
    is_lazy(t) && !matches!(t.page, TabPage::Frozen { .. })
}

pub fn restored_lazily(t: &Tab) -> bool {
    !t.url.is_empty() && matches!(t.page, TabPage::Idle { .. })
}

pub fn wake_of(t: Option<&Tab>) -> Option<&AdoptId> {
    page_wake(&t?.page)
}

fn page_wake(page: &TabPage) -> Option<&AdoptId> {
    match page {
        TabPage::Idle { wake } | TabPage::Asleep { wake } | TabPage::Frozen { wake, .. } => {
            wake.as_ref()
        }
        _ => None,
    }
}

pub fn with_wake(page: TabPage, wake: Option<AdoptId>) -> TabPage {
    match page {
        TabPage::Idle { .. } => TabPage::Idle { wake },
        TabPage::Asleep { .. } => TabPage::Asleep { wake },
        TabPage::Frozen { holder_id, .. } => TabPage::Frozen { holder_id, wake },
        other => other,
    }
}

pub fn woken_page(t: &Tab) -> TabPage {
    match wake_of(Some(t)) {
        Some(wake) => adopted_page(wake.clone(), None),
        None => loaded_page(navigation_to(&t.url, false)),
    }
}

pub fn frozen_on(t: &Tab, holder_id: &str) -> TabPage {
    with_wake(
        TabPage::Frozen {
            holder_id: holder_id.into(),
            wake: None,
        },
        wake_of(Some(t)).cloned(),
    )
}

pub fn asleep_from(t: &Tab) -> TabPage {
    with_wake(ASLEEP, wake_of(Some(t)).cloned())
}

pub fn with_navigation_at(t: &Tab) -> TabPage {
    let at = |nav: &Navigation| Navigation {
        url: if t.url.is_empty() {
            nav.url.clone()
        } else {
            t.url.clone()
        },
        ..nav.clone()
    };
    match &t.page {
        TabPage::Loaded { nav } => loaded_page(at(nav)),
        TabPage::Adopted {
            adopt,
            nav: Some(nav),
        } => adopted_page(adopt.clone(), Some(at(nav))),
        page => page.clone(),
    }
}

pub fn renavigated(t: &Tab, nav: Navigation) -> TabPage {
    match &t.page {
        TabPage::Adopted { adopt, .. } => adopted_page(adopt.clone(), Some(nav)),
        _ => loaded_page(nav),
    }
}
