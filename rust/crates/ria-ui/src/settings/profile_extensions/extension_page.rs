// Ported from ardia apps/browser/src/components/settings/panes/ProfileExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ExtensionPage` and `ExtensionDetails` (`ProfileExtensions.tsx:98-205`).
//!
//! Changes from Ardia:
//! - The page leaves for the profile overview in the press that removes the extension; Ardia's effect does it on
//!   the next render that finds the extension gone. No other path removes an extension from the placeholder list.

use rune::{El, col, el, row};

use super::placeholder::{Configure, InstalledExtension, SITE_ACCESS, SiteAccess};
use super::section::extension_icon;
use super::{ExtensionsUi, knob, open_in_profile, with_source};
use crate::host::Host;
use crate::route::Route;
use crate::settings::form::{Row, SectionHeader, group, profile_sub_page};
use crate::ui::controls::{PickOption, PopUp, Push, PushKind, Switch};
use crate::ui::primitives::Text;
use crate::ui::theme::look::prose_line_height;
use crate::ui::theme::{TypeSize, WeightName, space, use_theme};

/// `DETAILS_ICON` (`:202`).
const DETAILS_ICON: f32 = 48.0;
/// The puzzle symbol inside the details icon.
const DETAILS_GLYPH: f32 = 36.0;
/// The errors the Errors row lists (`:186`).
const SHOWN_ERRORS: usize = 5;

/// `ExtensionPage` (`:98-114`): the page of extension `id`, the first extension when `id` is empty, and nothing
/// until it is found.
pub fn view<S: Host>(ui: &ExtensionsUi, profile_id: &str, id: &str) -> El {
    // shortcut: the engine profile is the profile id (`currentEngineProfile`); map it when profiles land.
    let profile = profile_id;
    let list = ui.source.borrow().list(profile);
    let ext = if id.is_empty() {
        list.first()
    } else {
        list.iter().find(|x| x.id == id)
    };
    match ext {
        Some(ext) => profile_sub_page(details::<S>(ext, profile)),
        None => el(),
    }
}

/// A switch of the page, keyed by the extension and `what`.
fn toggle<S: Host>(
    ext: &InstalledExtension,
    what: &str,
    value: bool,
    label: &str,
    change: impl Fn(&mut S, bool) + 'static,
) -> El {
    Switch::new(value).label(label).build(
        &use_theme(),
        &knob(format!("page:{}:{what}", ext.id)),
        change,
    )
}

/// `ExtensionDetails` (`:116-198`).
fn details<S: Host>(ext: &InstalledExtension, profile: &str) -> El {
    let theme = use_theme();
    let (id, p) = (ext.id.clone(), profile.to_owned());
    let enabled = {
        let (id, p) = (id.clone(), p.clone());
        toggle::<S>(ext, "enabled", ext.enabled, &ext.name, move |s, on| {
            with_source(s, |x| x.set_enabled(&p, &id, on))
        })
    };
    let source = if ext.from_web_store {
        " · Chrome Web Store"
    } else {
        " · Unpacked"
    };
    let top = col().mt(space::XL).gap(space::XL).children(group(
        None,
        [Row::<S>::new()
            .icon(extension_icon(ext, DETAILS_ICON, DETAILS_GLYPH))
            .title(
                Text::new(ext.name.clone())
                    .size(TypeSize::Large)
                    .weight(WeightName::Semibold)
                    .build(),
            )
            .description(format!("Version {}{source}", ext.version))
            .child(enabled)
            .build()],
    ));
    let mut page = col().child(top);
    if !ext.description.is_empty() {
        page = page.child(
            Text::new(ext.description.clone())
                .tone(|r| r.text_secondary)
                .line_height(prose_line_height::body())
                .build()
                .mt(space::L),
        );
    }

    // Permissions (`:141-153`).
    let mut permissions: Vec<Option<El>> = if ext.permissions.is_empty() {
        vec![
            Row::<S>::new()
                .title("This extension requires no special permissions.")
                .build(),
        ]
    } else {
        ext.permissions
            .iter()
            .map(|p| Row::<S>::new().title(p.as_str()).build())
            .collect()
    };
    if let Some(access) = ext.site_access {
        let (id, p) = (id.clone(), p.clone());
        let options = SITE_ACCESS
            .iter()
            .map(|&(_, value, title)| PickOption::new(value, title))
            .collect();
        let pop_up = PopUp::new("extension-site-access", access.value(), options).build(
            &theme,
            move |s: &mut S, value| {
                if let Some(access) = SiteAccess::of(value) {
                    with_source(s, |x| x.configure(&p, &id, Configure::SiteAccess(access)));
                }
            },
        );
        permissions.push(
            Row::<S>::new()
                .title("Site access")
                .description("Which sites the extension can read and change.")
                .child(pop_up)
                .build(),
        );
    }
    page = page
        .children(SectionHeader::new().title("Permissions").build::<S>())
        .children(group(None, permissions));

    // Settings (`:155-188`).
    let pinned = {
        let (id, p) = (id.clone(), p.clone());
        toggle::<S>(ext, "pinned", ext.pinned, "Pin to toolbar", move |s, on| {
            with_source(s, |x| x.set_pinned(&p, &id, on))
        })
    };
    let incognito = {
        let (id, p) = (id.clone(), p.clone());
        toggle::<S>(
            ext,
            "incognito",
            ext.incognito,
            "Allow in Incognito",
            move |s, on| with_source(s, |x| x.configure(&p, &id, Configure::Incognito(on))),
        )
    };
    let mut settings = vec![
        Row::<S>::new()
            .title("Pin to toolbar")
            .description("Show its button next to the address.")
            .child(pinned)
            .build(),
        Row::<S>::new()
            .title("Allow in Incognito")
            .description("Incognito can't stop extensions from recording your browsing.")
            .child(incognito)
            .build(),
    ];
    if ext.user_scripts_available {
        let (id, p) = (id.clone(), p.clone());
        let scripts = toggle::<S>(
            ext,
            "userScripts",
            ext.user_scripts,
            "Allow User Scripts",
            move |s, on| with_source(s, |x| x.configure(&p, &id, Configure::UserScripts(on))),
        );
        settings.push(
            Row::<S>::new()
                .title("Allow User Scripts")
                .description(
                    "Lets it run unreviewed code, like userscripts. Only for code you trust.",
                )
                .child(scripts)
                .build(),
        );
    }
    let open_row = |title: &str, url: &str| {
        let url = url.to_owned();
        Row::<S>::new()
            .title(title)
            .child(
                Push::new("Open").build(&theme, move |s: &mut S| open_in_profile(s, url.clone())),
            )
            .build()
    };
    if let Some(url) = &ext.options_url {
        settings.push(open_row("Extension options", url));
    }
    if let Some(url) = &ext.web_store_url {
        settings.push(open_row("View in Chrome Web Store", url));
    }
    if !ext.from_web_store {
        let (id, p) = (id.clone(), p.clone());
        let mut reload = Row::<S>::new().title("Reload").child(
            Push::new("Reload").build(&theme, move |s: &mut S| {
                with_source(s, |x| x.reload(&p, &id))
            }),
        );
        if let Some(path) = &ext.path {
            reload = reload.description(path.as_str());
        }
        settings.push(reload.build());
    }
    if !ext.errors.is_empty() {
        let errors = ext.errors[..ext.errors.len().min(SHOWN_ERRORS)].join("\n");
        settings.push(Row::<S>::new().title("Errors").description(errors).build());
    }
    settings.push(
        Row::<S>::new()
            .title(
                Text::new(format!("ID {}", ext.id))
                    .tone(|r| r.text_tertiary)
                    .build(),
            )
            .build(),
    );
    page = page
        .children(SectionHeader::new().title("Settings").build::<S>())
        .children(group(None, settings));

    // `REMOVE` (`:190-197`, `:204`): left aligned.
    let remove = Push::new("Remove Extension…")
        .kind(PushKind::Destructive)
        .disabled(!ext.may_modify)
        .build(&theme, move |s: &mut S| {
            with_source(s, |x| x.remove(&p, &id));
            s.ui_mut().router.replace(Route::SettingsProfiles);
        });
    page.child(row().mt(space::XL).child(remove))
}
