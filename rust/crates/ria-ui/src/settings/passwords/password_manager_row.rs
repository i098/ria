// Ported from ardia apps/browser/src/components/settings/panes/PasswordManagerRow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PasswordManagerRow`: the pop-up that picks who saves and fills logins in a profile, and its notes.
//!
//! Changes from Ardia:
//! - The product is Ria, so the built-in choice reads "Ria"; its stored value stays `"ardia"`.
//! - A pop-up option is `'static`, so the titles of plugins are interned once.
//! - The stores are the placeholders of `placeholder.rs`.

use std::cell::RefCell;
use std::collections::HashSet;

use rune::El;

use super::placeholder::{
    ManagerPlugin, PasswordManagerSource, StoredPlugin, choice_plugin, placeholder_password_manager,
};
use crate::settings::form::Row;
use crate::settings::index::SettingId;
use crate::settings::index::placeholder::placeholder_platform;
use crate::ui::controls::{PickOption, PopUp};
use crate::ui::theme::use_theme;

/// `minWidth` of the pop-up (PasswordManagerRow.tsx:57).
const MIN_WIDTH: f32 = 210.0;

/// One option of the pop-up: value, title, and a separator before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagerOption {
    pub value: String,
    pub title: String,
    pub separator_before: bool,
}

/// `managerPopUp` (PasswordManagerRow.tsx:10-21): the value the pop-up shows and its options. A stored plugin that
/// is not in force stays chosen, as an "(off)" or "(not installed)" option.
pub fn manager_pop_up(
    plugins: &[ManagerPlugin],
    stored: Option<&str>,
    effective: &str,
    stored_plugin: Option<&StoredPlugin>,
) -> (String, Vec<ManagerOption>) {
    let option = |value: String, title: String| ManagerOption {
        value,
        title,
        separator_before: false,
    };
    let off_plugin = stored.filter(|&s| s != effective && choice_plugin(s).is_some());
    let mut options = vec![option("ardia".to_owned(), "Ria".to_owned())];
    options.extend(
        plugins
            .iter()
            .map(|p| option(format!("plugin:{}", p.name), p.title.to_owned())),
    );
    if let Some(off) = off_plugin {
        let title = stored_plugin.map_or_else(
            || choice_plugin(off).unwrap_or(off).to_owned(),
            |p| p.title.clone(),
        );
        let state = if stored_plugin.is_some_and(|p| !p.installed) {
            "not installed"
        } else {
            "off"
        };
        options.push(option(off.to_owned(), format!("{title} ({state})")));
    }
    options.push(ManagerOption {
        value: "none".to_owned(),
        title: "None (an extension handles logins)".to_owned(),
        separator_before: true,
    });
    (off_plugin.unwrap_or(effective).to_owned(), options)
}

/// `sharedChoiceNote` (PasswordManagerRow.tsx:23-27).
pub fn shared_choice_note(names: &[String]) -> Option<String> {
    let others = match names {
        [] => return None,
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [first, rest @ ..] => format!("{first} and {} others", rest.len()),
    };
    let verb = if names.len() == 1 { "shares" } else { "share" };
    Some(format!(
        "Also applies to {others}, which {verb} this profile's browser data."
    ))
}

/// `unavailableNote` (PasswordManagerRow.tsx:36-40): why a stored plugin is not the one in force.
pub fn unavailable_note(
    stored: Option<&str>,
    effective: &str,
    stored_plugin: Option<&StoredPlugin>,
) -> Option<String> {
    let stored = stored?;
    choice_plugin(stored)?;
    let plugin = stored_plugin.filter(|_| stored != effective)?;
    Some(if plugin.installed {
        format!(
            "{} is off, so this profile uses Ria until you turn it back on in Plugins or pick another password \
             manager.",
            plugin.title
        )
    } else {
        format!(
            "{} isn't installed, so this profile uses Ria. Pick another password manager, or install it again.",
            plugin.title
        )
    })
}

/// `offerToSaveHandedOver` (PasswordManagerRow.tsx:62-67): the note when another manager handles logins.
pub fn offer_to_save_handed_over(effective: &str, plugins: &[ManagerPlugin]) -> Option<String> {
    match effective {
        "ardia" => None,
        "none" => Some(
            "Your password manager extension handles logins in this profile, so Ria doesn't offer to save them."
                .to_owned(),
        ),
        _ => {
            let title = plugins
                .iter()
                .find(|p| choice_plugin(effective) == Some(p.name))
                .map_or("Another password manager", |p| p.title);
            Some(format!(
                "{title} handles logins in this profile, so Ria doesn't offer to save them. Logins already saved in \
                 Ria still fill."
            ))
        }
    }
}

/// `PasswordManagerRow` (PasswordManagerRow.tsx:42-44): only where the platform has system managers and plugins.
pub fn password_manager_row<S: 'static>() -> Option<El> {
    let features = placeholder_platform().features;
    if !(features.system_password_managers && features.plugins) {
        return None;
    }
    password_manager_choice_row::<S>()
}

/// `PasswordManagerChoiceRow` (PasswordManagerRow.tsx:46-60).
fn password_manager_choice_row<S: 'static>() -> Option<El> {
    let source = placeholder_password_manager();
    let plugins = source.manager_plugins();
    let effective = source.effective();
    let stored = source.stored();
    let stored_plugin = source.stored_plugin();
    let unavailable = unavailable_note(stored.as_deref(), &effective, stored_plugin.as_ref());
    let (value, options) = manager_pop_up(
        &plugins,
        stored.as_deref(),
        &effective,
        stored_plugin.as_ref(),
    );
    let description = [unavailable, shared_choice_note(&source.sharing())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let options = options
        .iter()
        .map(|o| {
            let option = PickOption::new(intern(&o.value), intern(&o.title));
            if o.separator_before {
                option.separator()
            } else {
                option
            }
        })
        .collect();
    let pop_up = PopUp::new("profiles-password-manager", intern(&value), options)
        .min_width(MIN_WIDTH)
        .build(&use_theme(), |_: &mut S, choice| {
            placeholder_password_manager().choose(choice)
        });
    let mut row = Row::<S>::new()
        .anchor(SettingId::ProfilesPasswordManager)
        .child(pop_up);
    if !description.is_empty() {
        row = row.description(description);
    }
    row.build()
}

thread_local! {
    static INTERNED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// A `'static` copy of `text`, made once for each distinct text: `PickOption` takes `'static` text, and the
/// choices are a few plugin names and titles, so the set stays small.
fn intern(text: &str) -> &'static str {
    INTERNED.with(|set| {
        let mut set = set.borrow_mut();
        if let Some(known) = set.get(text) {
            return *known;
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        set.insert(leaked);
        leaked
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLUGINS: &[ManagerPlugin] = &[ManagerPlugin {
        name: "1password",
        title: "1Password",
    }];

    fn titles(options: &[ManagerOption]) -> Vec<&str> {
        options.iter().map(|o| o.title.as_str()).collect()
    }

    #[test]
    fn an_off_plugin_stays_chosen_with_its_state() {
        let off = StoredPlugin {
            title: "Proton Pass".to_owned(),
            installed: true,
        };
        let (value, options) =
            manager_pop_up(PLUGINS, Some("plugin:proton-pass"), "ardia", Some(&off));
        assert_eq!(value, "plugin:proton-pass");
        assert_eq!(
            titles(&options),
            [
                "Ria",
                "1Password",
                "Proton Pass (off)",
                "None (an extension handles logins)"
            ]
        );
        assert!(options.last().unwrap().separator_before);
        let gone = StoredPlugin {
            installed: false,
            ..off
        };
        let (_, options) =
            manager_pop_up(PLUGINS, Some("plugin:proton-pass"), "ardia", Some(&gone));
        assert_eq!(options[2].title, "Proton Pass (not installed)");
    }

    #[test]
    fn a_plugin_in_force_adds_no_extra_option() {
        let (value, options) =
            manager_pop_up(PLUGINS, Some("plugin:1password"), "plugin:1password", None);
        assert_eq!(value, "plugin:1password");
        assert_eq!(options.len(), 3);
    }

    #[test]
    fn the_shared_note_names_up_to_two_profiles() {
        assert_eq!(shared_choice_note(&[]), None);
        let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            shared_choice_note(&names(&["Work"])).unwrap(),
            "Also applies to Work, which shares this profile's browser data."
        );
        assert!(
            shared_choice_note(&names(&["Work", "Home"]))
                .unwrap()
                .starts_with("Also applies to Work and Home, which share")
        );
        assert!(
            shared_choice_note(&names(&["Work", "Home", "School"]))
                .unwrap()
                .starts_with("Also applies to Work and 2 others, which share")
        );
    }

    #[test]
    fn the_notes_follow_the_choice_in_force() {
        let off = StoredPlugin {
            title: "Proton Pass".to_owned(),
            installed: true,
        };
        assert_eq!(unavailable_note(Some("ardia"), "ardia", None), None);
        assert!(
            unavailable_note(Some("plugin:proton-pass"), "ardia", Some(&off))
                .unwrap()
                .starts_with("Proton Pass is off")
        );
        assert_eq!(offer_to_save_handed_over("ardia", PLUGINS), None);
        assert!(
            offer_to_save_handed_over("plugin:1password", PLUGINS)
                .unwrap()
                .starts_with("1Password handles logins")
        );
        assert!(
            offer_to_save_handed_over("none", PLUGINS)
                .unwrap()
                .starts_with("Your password manager extension")
        );
    }
}
