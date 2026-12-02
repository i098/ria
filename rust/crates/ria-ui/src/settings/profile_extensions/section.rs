// Ported from ardia apps/browser/src/components/settings/panes/ProfileExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ExtensionsSection` (`ProfileExtensions.tsx:61-96`) and its More menu (`:52-59`).

use rune::{El, FileDialogOptions, PopupItem, PopupMenu, TextEdit, Tx, col, el, row};

use super::placeholder::InstalledExtension;
use super::{knob, open_in_profile, with_source};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::SettingId;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Push, Switch};
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{WeightName, use_theme};

/// The key of the More button, the anchor of its menu.
const MORE_KEY: &str = "extensions-more";
/// The row icon: 24 points (`:77`).
const ROW_ICON: f32 = 24.0;
/// The puzzle symbol inside the row icon.
const ROW_GLYPH: f32 = 18.0;
/// The icon of a turned-off extension (`:77`).
const OFF_OPACITY: f32 = 0.5;

/// `ExtensionsSection` for the Profiles overview of `profile_id`: the header with its More button and the group.
pub fn extensions_section<S: Host>(state: &S, profile_id: &str) -> El {
    let ui = &state.ui().profile_extensions;
    let theme = use_theme();
    // shortcut: the engine profile is the profile id (`currentEngineProfile`); map it when profiles land.
    let profile = profile_id.to_owned();
    let list = ui.source.borrow().list(&profile);

    let more_profile = profile.clone();
    let more = el().key(MORE_KEY).child(
        IconButton::new("ellipsis")
            .size(IconSize::M)
            .tooltip("More")
            .build(&theme, &ui.more, |_: &mut S, _| {}, None)
            .on_press_tx(move |_: &mut S, tx: &mut Tx| {
                open_more_menu::<S>(tx, more_profile.clone())
            }),
    );

    let mut rows = Vec::with_capacity(list.len() + 2);
    let mut installed = Row::<S>::new().anchor(SettingId::ProfilesExtensions);
    if list.is_empty() {
        installed = installed.description(
            "Extensions you add appear here and in the Extensions menu. Each profile has its own.",
        );
    }
    rows.push(installed.build());
    rows.extend(list.iter().map(|ext| extension_row::<S>(ext, &profile)));
    let store_profile = profile.clone();
    rows.push(
        Row::<S>::new()
            .anchor(SettingId::ProfilesWebStore)
            .child(Push::new("Open Web Store").build(&theme, move |s: &mut S| {
                let url = with_source(s, |x| x.open_web_store(&store_profile));
                open_in_profile(s, url);
            }))
            .build(),
    );

    col()
        .children(
            SectionHeader::new()
                .title("Extensions")
                .action(more)
                .build::<S>(),
        )
        .children(group(None, rows))
}

/// `openMoreMenu` (`:52-59`).
fn open_more_menu<S: Host>(tx: &mut Tx, profile: String) {
    let menu = PopupMenu::new()
        .item(PopupItem::new("link", "Add from a Link…").symbol("link"))
        .item(PopupItem::new("unpacked", "Load Unpacked Extension…").symbol("folder"));
    tx.popup_menu(menu, MORE_KEY, move |s: &mut S, picked, tx| match picked {
        Some("link") => {
            let ui = &mut s.ui_mut().profile_extensions;
            ui.prompt = Some(TextEdit::new(""));
            ui.prompt_profile = profile;
        }
        Some("unpacked") => {
            let options = FileDialogOptions {
                title: "Load Unpacked Extension".into(),
                ..Default::default()
            };
            tx.open_folder(options, move |s: &mut S, answer, _| {
                if let Ok(Some(path)) = answer {
                    with_source(s, |x| x.load_unpacked(&profile, &path));
                }
            });
        }
        _ => {}
    });
}

/// The row icon (`:77`): the extension's icon, dimmed when it is off.
pub(super) fn extension_icon(ext: &InstalledExtension, size: f32, glyph: f32) -> El {
    let icon = el().size(size, size).center().child(symbol(
        ext.icon,
        glyph,
        WeightName::Regular,
        use_theme().roles.icon,
    ));
    if ext.enabled {
        icon
    } else {
        icon.opacity(OFF_OPACITY)
    }
}

/// One installed extension (`:75-88`).
fn extension_row<S: Host>(ext: &InstalledExtension, profile: &str) -> Option<El> {
    let theme = use_theme();
    let developer = if ext.from_web_store {
        ""
    } else {
        " · Developer"
    };
    let title = row()
        .min_w(0.0)
        .child(Text::new(ext.name.clone()).lines(1).build().shrink())
        .child(
            Text::new(format!("  {}{developer}", ext.version))
                .tone(|r| r.text_tertiary)
                .lines(1)
                .build(),
        );
    let description = match ext.errors.first() {
        Some(error) if !ext.enabled => error.clone(),
        _ => ext.description.clone(),
    };
    let (id, toggle_id, profile) = (ext.id.clone(), ext.id.clone(), profile.to_owned());
    let toggle = Switch::new(ext.enabled).label(ext.name.clone()).build(
        &theme,
        &knob(format!("row:{}", ext.id)),
        move |s: &mut S, on| with_source(s, |x| x.set_enabled(&profile, &toggle_id, on)),
    );
    let mut row = Row::<S>::new()
        .icon(extension_icon(ext, ROW_ICON, ROW_GLYPH))
        .title(title)
        .on_press(move |s: &mut S| {
            let ui = s.ui_mut();
            ui.profile_extensions.section = false;
            ui.open(Route::SettingsExtension { id: id.clone() });
        })
        .child(toggle);
    if !description.is_empty() {
        row = row.description(description);
    }
    row.build()
}
