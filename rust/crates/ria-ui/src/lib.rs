// Ria original, no Ardia source.
//! The shared UI of Ria: the routes, the entry table, the shell of the window and the tree of the screens.
//!
//! A screen module is one folder with a `view` over the state of its host, as [`host`] documents. The crate
//! owns no window and no engine: `ria-host-mac` gives it a Rune window, and the screen modules read their data
//! through the placeholder providers of [`provider`] until their real sources land.

pub mod bookmarks;
pub mod commands;
pub mod dev;
pub mod downloads;
pub mod extensions;
/// Issue #222 owns the favicons; the kit gallery stacks its `gallery`.
pub mod favicon;
pub mod find;
pub mod glyph;
pub mod host;
pub mod icon_picker;
pub mod import;
pub mod little_ardia;
pub mod live;
pub mod media;
pub mod menus;
pub mod ntp;
pub mod omnibox;
pub mod onboarding;
pub mod pages;
pub mod peek;
pub mod plugins;
pub mod profiles;
pub mod report;
pub mod route;
pub mod settings;
pub mod shell;
pub mod sidebar;
pub mod site;
pub mod split_view;
pub mod tabstrip;
pub mod toolbar;
pub mod ui;
pub mod unread;
pub mod window;
pub mod windows;

pub mod entry;
pub mod env;
pub mod provider;
