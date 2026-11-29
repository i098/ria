// Ported from ardia apps/browser/src/components/import/steps/ProfilesStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The profiles step: the spaces of an Arc or Zen source, or the profiles of another source, and its footer.
//!
//! Changes from Ardia:
//! - The step reads the placeholder flow of `window::model`; its actions are the fixture transitions of
//!   [`super`].

use rune::{El, col, row};

use super::rows::{monogram, profile_avatar, select_row, space_icon};
use super::{
    BackTo, SourceSpace, back_to, continue_import, imports_by_spaces, spaceless_profiles,
    spaces_of, toggle_import_space, toggle_source_profile,
};
use crate::import::window::model::{APP, BrowserSource, ImportFixture};
use crate::import::window::parts::{spacer, target_picker, title};
use crate::ui::controls::{Push, PushKind};
use crate::ui::primitives::{Text, group};
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::browser::plural;

const FIRST_SPACE_NOTE: &str = "The first space goes into your selected profile and the others become new profiles. If Personal is your only profile and you haven't changed it, it takes the first space's name, emoji and color instead.";

/// `spacesNote` (ProfilesStep.tsx:21-24).
fn spaces_note(name: &str, zen: bool) -> String {
    if zen {
        format!(
            "Customize which spaces to bring over to {APP}. {FIRST_SPACE_NOTE} The spaces of one {name} profile share its logins, cookies and history, and a space tied to a container gets a profile of its own with that container's Essentials."
        )
    } else {
        format!(
            "Customize which spaces to bring over to {APP}. {FIRST_SPACE_NOTE} The spaces of one {name} profile share its logins, cookies, extensions and history, as in {name}."
        )
    }
}

/// `spaceSubtitle` (ProfilesStep.tsx:26-32): the pinned and tab counts, the source profile when more than one profile
/// has spaces, and the container.
pub fn space_subtitle(source: &BrowserSource, s: &SourceSpace) -> String {
    let with_spaces = source
        .profiles
        .iter()
        .filter(|p| p.spaces.as_ref().is_some_and(|v| !v.is_empty()))
        .count();
    let from = (with_spaces > 1)
        .then(|| source.profiles.iter().find(|p| p.id == s.profile_id))
        .flatten()
        .map(|p| p.name.clone());
    [
        Some(plural(s.space.pinned_count as usize, "pinned tab")),
        Some(plural(s.space.tab_count as usize, "tab")),
        from,
        s.space
            .container_name
            .as_ref()
            .map(|c| format!("{c} container")),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

fn caption(content: String) -> El {
    Text::new(content)
        .size(TypeSize::Small)
        .tone(|r| r.text_secondary)
        .build()
        .mb(space::ML)
}

/// `ProfilesBody` (ProfilesStep.tsx:34-86).
pub fn body<S: 'static>(flow: &ImportFixture) -> El {
    let Some(source) = &flow.source else {
        return col();
    };
    if imports_by_spaces(Some(source)) {
        let zen = source.sidebar == Some("zen");
        let spaces = spaces_of(source).into_iter().map(|s| {
            let id = s.space.id.clone();
            let subtitle = space_subtitle(source, &s);
            let name = if s.space.name.is_empty() {
                "Space"
            } else {
                s.space.name.as_str()
            };
            select_row::<S>(
                format!("import-space-{id}"),
                flow.spaces.contains(&id),
                move |on| toggle_import_space(&id, on),
                space_icon(&s.space),
                name,
                Some(subtitle),
            )
        });
        let spaceless = spaceless_profiles(source)
            .into_iter()
            .filter(|_| zen)
            .map(|p| {
                let id = p.id.clone();
                select_row::<S>(
                    format!("import-profile-{id}"),
                    flow.source_profiles.contains(&id),
                    move |on| toggle_source_profile(&id, on),
                    monogram(&p.name, p.color.as_deref()),
                    &p.name,
                    p.is_default.then(|| "Default profile".to_owned()),
                )
            });
        return col()
            .w_full()
            .child(title(
                "Select spaces to import",
                Some(&format!(
                    "We'll import your {} spaces, tabs, and folders to {APP}.",
                    source.name
                )),
                false,
            ))
            .child(caption(spaces_note(&source.name, zen)))
            .child(group(spaces.chain(spaceless).collect::<Vec<_>>()));
    }
    let profiles = source.profiles.iter().map(|p| {
        let id = p.id.clone();
        select_row::<S>(
            format!("import-profile-{id}"),
            flow.source_profiles.contains(&id),
            move |on| toggle_source_profile(&id, on),
            profile_avatar(&p.name, p.color.as_deref()),
            &p.name,
            p.email
                .clone()
                .or_else(|| p.is_default.then(|| "Default profile".to_owned())),
        )
    });
    col()
        .w_full()
        .child(title(
            "Unlock your data for import",
            Some("Select the profiles you want to import."),
            false,
        ))
        .child(caption(format!(
            "Customize which profiles to bring over to {APP}. The first goes into your selected profile; the others become new profiles."
        )))
        .child(group(profiles.collect::<Vec<_>>()))
}

/// Whether Continue takes a press (ProfilesStep.tsx:99): a space, or for Zen a spaceless profile; else a profile.
pub fn can_continue(flow: &ImportFixture) -> bool {
    let Some(source) = &flow.source else {
        return false;
    };
    if !imports_by_spaces(Some(source)) {
        return !flow.source_profiles.is_empty();
    }
    !flow.spaces.is_empty()
        || (source.sidebar == Some("zen")
            && spaceless_profiles(source)
                .iter()
                .any(|p| flow.source_profiles.contains(&p.id)))
}

/// `ProfilesFooter` (ProfilesStep.tsx:89-105).
pub fn footer<S: 'static>(flow: &ImportFixture) -> El {
    if flow.source.is_none() {
        return col();
    }
    let theme = use_theme();
    row()
        .w_full()
        .items_center()
        .gap(space::M)
        .child(Push::new("Back").build(&theme, |_: &mut S| back_to(BackTo::Choose)))
        .child(spacer())
        .child(target_picker::<S>(flow.target, &flow.profiles))
        .child(
            Push::new("Continue")
                .kind(PushKind::Primary)
                .disabled(!can_continue(flow))
                .build(&theme, |_: &mut S| continue_import()),
        )
}
