// Ported from ardia apps/browser/src/state/tabs/mute.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Tab mutes and site mutes.
//!
//! Changes from Ardia:
//! - `cachedHost` is left out: `host_of` is cheap in Rust and the cache changes no result.
//! - `setSiteMuted` returns the new `mutedSites` list for a regular profile; the caller runs `updateSettings` with it.
//! - `sessionWithOwnTabMutes` stays with the session slice that reads the saved document.

use ria_core::omnibox::omnibox::host_of;

use crate::browser::{BrowserState, Tab, is_incognito_profile, without};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteState {
    Site,
    Tab,
}

/// `isHostMuted`.
pub fn is_host_muted(s: &BrowserState, tab: &Tab, host: &str) -> bool {
    let own = is_incognito_profile(&tab.profile_id)
        .then(|| {
            s.private_site_mutes
                .get(&tab.window_id)
                .and_then(|m| m.get(host))
                .copied()
        })
        .flatten();
    own.unwrap_or_else(|| s.settings.muted_sites.iter().any(|h| h == host))
}

/// `isSiteMuted`.
pub fn is_site_muted(s: &BrowserState, tab: &Tab) -> bool {
    let any_muted = !s.settings.muted_sites.is_empty()
        || (is_incognito_profile(&tab.profile_id)
            && s.private_site_mutes.contains_key(&tab.window_id));
    if !any_muted || tab.url.is_empty() {
        return false;
    }
    let host = host_of(&tab.url);
    !host.is_empty() && is_host_muted(s, tab, &host)
}

/// `muteState`.
pub fn mute_state(s: &BrowserState, tab: &Tab) -> Option<MuteState> {
    if is_site_muted(s, tab) {
        Some(MuteState::Site)
    } else {
        tab.muted.then_some(MuteState::Tab)
    }
}

/// `isSilenced`.
pub fn is_silenced(s: &BrowserState, tab: &Tab) -> bool {
    tab.muted || is_site_muted(s, tab)
}

/// `muteTitle`.
pub fn mute_title(state: Option<MuteState>) -> &'static str {
    match state {
        Some(MuteState::Site) => "Unmute Site",
        Some(MuteState::Tab) => "Unmute Tab",
        None => "Mute Tab",
    }
}

/// `siteMuteTitle`.
pub fn site_mute_title(state: Option<MuteState>) -> &'static str {
    if state == Some(MuteState::Site) {
        "Unmute Site"
    } else {
        "Mute Site"
    }
}

/// `muteSymbol`.
pub fn mute_symbol(state: Option<MuteState>) -> &'static str {
    if state.is_some() {
        "speaker.wave.2"
    } else {
        "speaker.slash"
    }
}

/// `forgetClosedWindowMutes`: drop the private mutes of windows that are gone.
pub fn forget_closed_window_mutes(s: &mut BrowserState) {
    let gone: Vec<String> = s
        .private_site_mutes
        .keys()
        .filter(|id| !s.windows.contains_key(*id))
        .cloned()
        .collect();
    if !gone.is_empty() {
        s.private_site_mutes = without(&s.private_site_mutes, &gone);
    }
}

/// `setMuted`.
pub fn set_muted(s: &mut BrowserState, ids: &[String], muted: bool) {
    for id in ids {
        if let Some(t) = s.tabs.get_mut(id) {
            t.muted = muted;
        }
    }
}

/// `setSiteMuted`: `Some(mutedSites)` when the caller must write the setting.
pub fn set_site_muted(s: &mut BrowserState, tab_id: &str, muted: bool) -> Option<Vec<String>> {
    let tab = s.tabs.get(tab_id)?;
    let host = host_of(&tab.url);
    if host.is_empty() {
        return None;
    }
    if is_incognito_profile(&tab.profile_id) {
        let window = tab.window_id.clone();
        s.private_site_mutes
            .entry(window)
            .or_default()
            .insert(host, muted);
        return None;
    }
    let mut sites = s.settings.muted_sites.clone();
    sites.retain(|h| *h != host);
    if muted {
        sites.push(host);
    }
    Some(sites)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::make_tab;

    fn state(url: &str, profile: &str) -> (BrowserState, String) {
        let mut s = BrowserState::default();
        let t = make_tab("t1".into(), "w1", profile, url, None, 0.0);
        s.tabs.insert("t1".into(), t);
        (s, "t1".into())
    }

    #[test]
    fn site_mute_writes_the_setting_for_a_regular_profile() {
        let (mut s, id) = state("https://www.a.test/x", "p");
        assert_eq!(
            set_site_muted(&mut s, &id, true),
            Some(vec!["a.test".to_string()])
        );
        s.settings.muted_sites = vec!["a.test".into(), "b.test".into()];
        assert_eq!(
            set_site_muted(&mut s, &id, false),
            Some(vec!["b.test".to_string()])
        );
        assert_eq!(mute_state(&s, &s.tabs[&id]), Some(MuteState::Site));
    }

    #[test]
    fn a_private_window_keeps_its_own_site_mutes() {
        let profile = crate::browser::incognito_profile_id("w1", "p");
        let (mut s, id) = state("https://a.test/", &profile);
        s.settings.muted_sites = vec!["a.test".into()];
        assert_eq!(set_site_muted(&mut s, &id, false), None);
        assert!(!is_site_muted(&s, &s.tabs[&id]));
        forget_closed_window_mutes(&mut s);
        assert!(s.private_site_mutes.is_empty());
        assert!(is_site_muted(&s, &s.tabs[&id]));
    }
}
