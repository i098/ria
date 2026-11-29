// Ported from ardia apps/browser/src/components/settings/panes/PreloadPagesRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The "Preload pages" row of the Profiles pane. The index's `shown` rule hides it where the platform lacks
//! `preloadPages`.

use rune::El;

use super::knob;
use super::placeholder::{ProfileDataSource, placeholder};
use crate::host::Host;
use crate::settings::form::Row;
use crate::settings::index::{SettingId, setting};
use crate::ui::controls::Switch;
use crate::ui::theme::use_theme;

/// `PreloadPagesRow` (PreloadPagesRow.tsx:8-16).
pub fn preload_pages_row<S: Host>(profile_id: &str) -> Option<El> {
    let id = profile_id.to_owned();
    let toggle = Switch::new(placeholder().preload_pages(profile_id))
        .label(setting(SettingId::ProfilesPreloadPages).title.clone())
        .build(
            &use_theme(),
            &knob(&format!("preload-pages-{profile_id}")),
            move |_: &mut S, on| placeholder().set_preload_pages(&id, on),
        );
    Row::<S>::new()
        .anchor(SettingId::ProfilesPreloadPages)
        .child(toggle)
        .build()
}
