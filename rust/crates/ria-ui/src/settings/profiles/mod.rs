// Ported from ardia apps/browser/src/components/settings/panes/Profiles.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Settings Profiles pane (issue #296) and the screen of the route `settings-profiles`.
//!
//! Changes from Ardia:
//! - Until the Settings window draws panes, the route draws the pane alone on the Settings window fill, as the
//!   Passwords route does. The Settings window's place picks the profile and the detail page when its pane is
//!   Profiles; else the pane shows the default profile's overview.
//! - The name draft and the export status live in [`ProfilesUi`], a field of [`crate::host::Ui`].
//! - `useSelectedProfile` reads the profiles of [`placeholder`], so a place on a profile that only this pane's
//!   placeholder has (School) still selects it.

pub mod export_bookmarks_row;
pub mod placeholder;
pub mod preload_pages_row;
pub mod profile_switcher;
#[allow(clippy::module_inception)]
pub mod profiles;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ria_state::settings::SettingsAppearance;
use rune::{Cx, El, ScrollSpec, TextEdit, col};

use crate::host::Host;
use crate::settings::form::placeholder::placeholder_settings;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{begin_frame, use_settings_colors, with_settings_pane};
use crate::settings::index::SettingsPane;
use crate::ui::controls::Knob;
use crate::ui::theme::tokens::space;
use crate::ui::theme::{theme_for, use_theme, with_theme_override};
use placeholder::{ProfilesSource, placeholder, scene_has, seed};

/// The pane's state in the host.
#[derive(Clone, Default)]
pub struct ProfilesUi {
    /// `name` of `ThisProfileSection` (Profiles.tsx:144).
    pub name: TextEdit,
    /// The profile and saved name the draft was made from; `None` before the first edit.
    pub name_from: Option<(String, String)>,
    /// `status` of `ExportBookmarksRow` (ExportBookmarksRow.tsx:7), with the profile the row was keyed by.
    pub export: Option<(String, String)>,
    /// `busy` of `ExportBookmarksRow` (ExportBookmarksRow.tsx:8).
    pub export_busy: bool,
}

thread_local! {
    static KNOBS: RefCell<HashMap<String, Knob>> = RefCell::new(HashMap::new());
    static DRAG_SCENE: Cell<bool> = const { Cell::new(false) };
}

/// The toggle knob of the part with `key`, kept across frames.
fn knob(key: &str) -> Knob {
    KNOBS.with(|k| k.borrow_mut().entry(key.to_owned()).or_default().clone())
}

/// The profile and detail of the window's place, when its pane is Profiles.
fn place_of<S: Host>(state: &S) -> (Option<String>, Option<String>) {
    let place = &state.ui().settings.nav.place;
    if place.pane == SettingsPane::Profiles {
        (place.profile_id.clone(), place.detail.clone())
    } else {
        (None, None)
    }
}

/// `useSelectedProfile` (ProfileSubPage.tsx:6-10): the chosen profile when it exists, else the default profile. The
/// proof scene `shared` chooses School, which shares the data of Work.
fn selected_profile(chosen: Option<&str>) -> String {
    let src = placeholder();
    let chosen = chosen.or(scene_has("shared").then_some("p-3"));
    match chosen {
        Some(id) if src.profile(id).is_some() => id.to_owned(),
        _ => src.default_profile_id(),
    }
}

/// The profile the pane shows now.
fn current_profile<S: Host>(state: &S) -> String {
    selected_profile(place_of(state).0.as_deref())
}

/// `replaceSettingsPlace(profileId)` (ProfileSwitcher.tsx:183): the Profiles pane on `id`, without a back entry when
/// the window is already on that pane.
fn place_profile<S: Host>(s: &mut S, id: &str) {
    let nav = &mut s.ui_mut().settings.nav;
    if nav.place.pane == SettingsPane::Profiles {
        nav.replace(Some(id.to_owned()), None);
    } else {
        nav.go_to(SettingsPane::Profiles, Some(id.to_owned()), None);
    }
}

/// `commitName` (Profiles.tsx:163-166): save the trimmed draft; an empty name goes back to the saved one. Then the
/// draft follows the saved name again.
fn commit_name<S: Host>(s: &mut S) {
    let ui = &mut s.ui_mut().profiles_pane;
    let Some((id, saved)) = ui.name_from.take() else {
        return;
    };
    let name = ui.name.text.trim().to_owned();
    if !name.is_empty() && name != saved {
        placeholder().rename(&id, &name);
    }
}

/// The draft of the name of `id`, made again from `saved` when it was made from another profile or name
/// (Profiles.tsx:150-152).
fn name_draft<'a>(ui: &'a mut ProfilesUi, id: &str, saved: &str) -> &'a mut TextEdit {
    let from = (id.to_owned(), saved.to_owned());
    if ui.name_from.as_ref() != Some(&from) {
        ui.name = TextEdit::new(saved);
        ui.name_from = Some(from);
    }
    &mut ui.name
}

/// The pane at the Settings window's place: the chosen profile, or the default one, and its detail page.
pub fn body<S: Host>(state: &S) -> El {
    seed();
    let (chosen, detail) = place_of(state);
    let profile_id = selected_profile(chosen.as_deref());
    profiles::profiles_pane::<S>(state, &profile_id, detail.as_deref())
}

/// The screen of the route `settings-profiles`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    // `body` seeds the placeholder too; the drag scene needs it first.
    seed();
    if scene_has("drag") && !DRAG_SCENE.with(|d| d.replace(true)) {
        // Work, short of School's midpoint: no neighbour moves on the guessed widths of the first frame.
        profile_switcher::drag_scene("p-1", 30.0);
    }
    let dark = match placeholder_settings().appearance {
        SettingsAppearance::Auto => cx.system_dark(),
        SettingsAppearance::Light => false,
        SettingsAppearance::Dark => true,
    };
    let color = use_theme().profile_color.map_or("plum", |c| c.key());
    let theme = theme_for(
        &format!("{color}:{}", if dark { "dark" } else { "light" }),
        None,
    );
    begin_frame();
    with_theme_override(theme, || {
        with_settings_pane(SettingsPane::Profiles, || {
            col()
                .key("settings-profiles")
                .w_full()
                .h_full()
                .fill(use_settings_colors().window_fill)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                        .padding(space::XXL)
                        .pb(settings_layout::PANE_BOTTOM)
                        .child(body::<S>(state)),
                )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_profile_falls_back_to_the_default() {
        assert_eq!(selected_profile(Some("p-3")), "p-3");
        assert_eq!(
            selected_profile(Some("gone")),
            placeholder().default_profile_id()
        );
        assert_eq!(selected_profile(None), placeholder().default_profile_id());
    }

    #[test]
    fn the_draft_follows_the_profile_and_its_saved_name() {
        let mut ui = ProfilesUi::default();
        name_draft(&mut ui, "p-1", "Work").text = "Job".into();
        assert_eq!(name_draft(&mut ui, "p-1", "Work").text, "Job");
        assert_eq!(name_draft(&mut ui, "p-2", "Personal").text, "Personal");
    }
}
