// Ported from ardia apps/browser/src/components/plugins/SiteSwitchRows.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SiteSwitchRows` (SiteSwitchRows.tsx:5-14): the site switches plugins contribute, as Site Controls rows.
//!
//! Changes from Ardia:
//! - The host gives the row builder (`SettingRow` of Site Controls), so this module does not import Site
//!   Controls.
//! - No consent token goes with a change: the fixture keeps the switch on this thread only.

use std::rc::Rc;

use rune::{El, col, el};

use super::fixture::{fixture, update};

/// What the host's setting row draws for one switch.
pub struct SettingRowArgs<S> {
    pub key: String,
    pub icon: String,
    pub title: String,
    /// "On" or "Off".
    pub value: &'static str,
    pub on: bool,
    pub on_press: Rc<dyn Fn(&mut S)>,
}

/// `SiteSwitchRows` for the page of `tab`: one row for each contributed switch, with its value for the origin.
pub fn site_switch_rows<S: 'static>(
    tab: &str,
    setting_row: impl Fn(SettingRowArgs<S>) -> El,
) -> El {
    let f = fixture();
    let Some(url) = f.tab(tab).map(|t| t.url.clone()) else {
        return el();
    };
    col()
        .w_full()
        .children(f.site_switch_rows(&url).into_iter().map(|r| {
            let url = url.clone();
            let (plugin, key, on) = (r.plugin.clone(), r.key.clone(), r.on);
            setting_row(SettingRowArgs {
                key: format!("{}/{}", r.plugin, r.key),
                icon: r.icon,
                title: r.title,
                value: if r.on { "On" } else { "Off" },
                on: r.on,
                on_press: Rc::new(move |_: &mut S| {
                    update(|f| f.set_site_switch(&plugin, &key, &url, !on));
                }),
            })
        }))
}
