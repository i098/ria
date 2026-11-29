// Ported from ardia apps/browser/src/components/profiles/CreateProfile.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `CreateProfileHost`, `CreateProfileSheet` and `ColorStack` (`CreateProfile.tsx:26-114`): the compact sheet with
//! the name field, the theme swatches, the share toggle and the data groups to share with.
//!
//! Changes from Ardia:
//! - The sheet is the `Route::CreateProfile` overlay of the window, and its local state is `Ui::create_profile`
//!   ([`CreateUi`]), because a Rune handler gets the host state. Closing it resets that state for the next open.
//! - The Settings path (`CreateProfile.tsx:15-24`, `showSettingsSheet`) is not built: the Settings sheet slot builds
//!   its element without the host state, so it cannot hold the name field, and the Settings Profiles pane that asks
//!   for it is not built.
//! - `createProfile` and the request are the placeholders of [`super`].

use rune::{El, col, el, row};

use super::{CreateUi, ProfileGroup, create_profile, sample_profile_groups};
use crate::host::Host;
use crate::profiles::switcher::tokens::{SHARE_ROW_HEIGHT, stack_ring};
use crate::route::Route;
use crate::settings::theme::ThemeSwatches;
use crate::ui::controls::button::hover_fill;
use crate::ui::controls::button_kinds::HAIRLINE_X2;
use crate::ui::controls::{FieldKeys, Push, PushKind, RadioLook, Switch, TextField, radio};
use crate::ui::floating::{SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::{Divider, Row, Text, dot, group};
use crate::ui::theme::PROFILE_COLORS;
use crate::ui::theme::tokens::profile_color_spec;
use crate::ui::theme::{RadiusName, radius, space, use_theme};
use ria_state::profiles::profile_names;
use ria_state::shared::profile_look::PROFILE_COLOR_NAMES;

const SUBTITLE: &str =
    "Profiles separate your logins, cookies, passwords, extensions, history and bookmarks.";

/// `onDone`: close the sheet and forget its state.
fn done<S: Host>(s: &mut S) {
    let ui = s.ui_mut();
    ui.overlays.retain(|r| *r != Route::CreateProfile);
    ui.create_profile = CreateUi::default();
}

/// `submit` (`CreateProfile.tsx:46-49`).
fn submit<S: Host>(s: &mut S) {
    let form = &s.ui().create_profile;
    let groups = sample_profile_groups();
    let share_with = form
        .share
        .then(|| groups.selected(&form.share_with))
        .flatten()
        .and_then(|g| g.profiles.first())
        .map(|p| p.id.clone());
    create_profile(&form.name.text, form.color, share_with.as_deref());
    done(s);
}

/// `CreateProfileHost` (`CreateProfile.tsx:26-32`): the sheet of the window that asked.
pub fn view<S: Host>(state: &S, _cx: &mut rune::Cx<S>) -> El {
    let form = &state.ui().create_profile;
    if form.request.window != state.ui().kind {
        return el();
    }
    create_profile_sheet::<S>(form)
}

/// `CreateProfileSheet` (`CreateProfile.tsx:34-99`).
fn create_profile_sheet<S: Host>(form: &CreateUi) -> El {
    let theme = use_theme();
    let groups = sample_profile_groups();
    let single = groups.groups.len() == 1;
    let selected = groups.selected(&form.share_with).map(|g| g.data_id.clone());

    let name = TextField::new(
        &form.name,
        |s: &mut S| &mut s.ui_mut().create_profile.name,
        "Profile name",
    )
    .autofocus()
    .keys(FieldKeys {
        submit: Some(Box::new(|s: &mut S, _, _| submit(s))),
        escape: Some(Box::new(|s: &mut S, _| done(s))),
        ..FieldKeys::default()
    })
    .build(&theme);
    // ThemeSwatches speaks the colour of `ria_state`; both tables list the nine colours in the same order.
    let to_state =
        |c| PROFILE_COLOR_NAMES[PROFILE_COLORS.iter().position(|x| *x == c).unwrap_or(0)];
    let swatches = ThemeSwatches::new(Some(to_state(form.color)), |s: &mut S, color| {
        let i = PROFILE_COLOR_NAMES
            .iter()
            .position(|x| *x == color)
            .unwrap_or(0);
        s.ui_mut().create_profile.color = PROFILE_COLORS[i];
    })
    .key("create-profile-swatches")
    .build();

    let title = if single {
        "Share data with current profile"
    } else {
        "Share data with another profile"
    };
    let mut share_row =
        Row::new()
            .title(title)
            .trailing(Switch::new(form.share).label(title).build(
                &theme,
                &form.knob,
                |s: &mut S, on| s.ui_mut().create_profile.share = on,
            ));
    if form.share {
        let whom = if single {
            "your current profile"
        } else {
            "another profile you choose"
        };
        share_row = share_row.description(format!(
            "This profile will share your cookies, logins, passwords, extensions, bookmarks and history with {whom}. Tabs stay separate."
        ));
    }
    let mut rows = vec![share_row.build()];
    if form.share && !single {
        let list = groups
            .groups
            .iter()
            .enumerate()
            .fold(col(), |list, (i, g)| {
                let list = if i > 0 {
                    list.child(Divider::new().thick().build())
                } else {
                    list
                };
                list.child(share_row_for::<S>(
                    g,
                    selected.as_deref() == Some(g.data_id.as_str()),
                ))
            });
        let corner = radius(RadiusName::Tile);
        rows.push(
            el().padding(space::L).child(
                list.radius(corner)
                    .fill(theme.field)
                    .border(HAIRLINE_X2, theme.field_border)
                    .clip_rounded(corner),
            ),
        );
    }

    sheet::<S>(SheetSize::S, true, |s: &mut S, _| done(s)).build("create-profile", move || {
        col()
            .w_full()
            .gap(space::XL)
            .child(dialog_title(
                "Create a Profile",
                None,
                Some(Subtitle::Text(SUBTITLE.into())),
            ))
            .child(col().gap(space::L).child(name).child(swatches))
            .child(group(rows))
            .child(dialog_actions(
                None,
                None,
                vec![
                    Push::new("Cancel").build(&theme, done::<S>),
                    Push::new("Create Profile")
                        .kind(PushKind::Primary)
                        .build(&theme, submit::<S>),
                ],
            ))
    })
}

/// One data group to share with (`CreateProfile.tsx:77-86`): the compact radio, the colour stack and the names.
fn share_row_for<S: Host>(group: &ProfileGroup, on: bool) -> El {
    let theme = use_theme();
    let names: Vec<String> = group.profiles.iter().map(|p| p.name.clone()).collect();
    let label = profile_names(&names);
    let first = group
        .profiles
        .first()
        .map(|p| p.id.clone())
        .unwrap_or_default();
    let body = row()
        .h(SHARE_ROW_HEIGHT)
        .items_center()
        .gap(space::ML)
        .px(space::ML)
        .child(radio(&theme, on, RadioLook::Compact))
        .child(color_stack(
            &group
                .profiles
                .iter()
                .map(|p| profile_color_spec(p.color).swatch)
                .collect::<Vec<_>>(),
            12.0,
        ))
        .child(
            Text::new(label.clone())
                .lines(1)
                .build()
                .grow(1.0)
                .min_w(0.0),
        );
    hover_fill(body, theme.row_hover, theme.row_hover)
        .role("radio")
        .checked(on)
        .label(label)
        .on_press(move |s: &mut S| s.ui_mut().create_profile.share_with = first.clone())
}

/// `ColorStack` (`CreateProfile.tsx:104-114`): up to four swatches, each over the one before by 40% of its size.
pub fn color_stack(swatches: &[rune::Color], size: f32) -> El {
    let theme = use_theme();
    let shown = &swatches[..swatches.len().min(4)];
    let ring = stack_ring(theme.dark);
    let step = size * 0.6;
    let width = size + shown.len().saturating_sub(1) as f32 * step;
    shown
        .iter()
        .enumerate()
        .fold(el().size(width, size), |stack, (i, c)| {
            stack.child(dot(size, *c, Some((ring, 1.0)), None).absolute(i as f32 * step, 0.0))
        })
}
