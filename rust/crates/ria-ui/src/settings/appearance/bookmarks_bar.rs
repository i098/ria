// Ported from ardia apps/browser/src/components/settings/panes/BookmarksBarSection.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `BookmarksBarRow`: when the bookmarks bar shows, or no bookmarks at all.
//!
//! Changes from Ardia: `BookmarksBarSection` is not ported, as no Ardia file uses it.

use ria_state::settings::{Settings, SettingsBookmarksBar};
use rune::El;

use super::appearance::choice_pop_up;
use super::placeholder::{
    AppearanceSettingsSource, placeholder_appearance_settings, update_settings,
};
use crate::settings::form::Row;
use crate::settings::index::SettingId;

/// `BookmarksBarChoice` (BookmarksBarSection.tsx:7): a bar mode, or bookmarks hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarksBarChoice {
    Bar(SettingsBookmarksBar),
    Hidden,
}

/// `BOOKMARKS_BAR_CHOICES` (BookmarksBarSection.tsx:9-14).
const CHOICES: &[(BookmarksBarChoice, &str)] = &[
    (
        BookmarksBarChoice::Bar(SettingsBookmarksBar::Always),
        "Always",
    ),
    (
        BookmarksBarChoice::Bar(SettingsBookmarksBar::NewTab),
        "On new tabs",
    ),
    (
        BookmarksBarChoice::Bar(SettingsBookmarksBar::Never),
        "Never",
    ),
    (BookmarksBarChoice::Hidden, "Hide bookmarks entirely"),
];

/// The choice that the settings show (BookmarksBarSection.tsx:22).
pub fn bookmarks_bar_choice(settings: &Settings) -> BookmarksBarChoice {
    if settings.show_bookmarks {
        BookmarksBarChoice::Bar(settings.bookmarks_bar)
    } else {
        BookmarksBarChoice::Hidden
    }
}

/// The patch of a choice (BookmarksBarSection.tsx:24): "hidden" turns bookmarks off and keeps the bar mode.
pub fn apply_bookmarks_bar_choice(settings: &mut Settings, choice: BookmarksBarChoice) {
    match choice {
        BookmarksBarChoice::Hidden => settings.show_bookmarks = false,
        BookmarksBarChoice::Bar(mode) => {
            settings.show_bookmarks = true;
            settings.bookmarks_bar = mode;
        }
    }
}

/// `BookmarksBarRow` (BookmarksBarSection.tsx:16-29).
pub fn bookmarks_bar_row<S: 'static>() -> Option<El> {
    let current = bookmarks_bar_choice(&placeholder_appearance_settings().settings());
    let pop_up = choice_pop_up::<S, _>("appearance-bookmarks-bar", current, CHOICES, 190.0, |v| {
        update_settings(|s| apply_bookmarks_bar_choice(s, v))
    });
    Row::<S>::new()
        .anchor(SettingId::AppearanceBookmarksBar)
        .child(pop_up)
        .build()
}
