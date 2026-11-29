// Ported from ardia apps/browser/src/components/site/TranslateControls.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Translation: the toolbar button with its menu, and the translation rows of More.
//!
//! Changes from Ardia:
//! - The languages, the page's source and target, and the never-translate sites are the fixture's
//!   ([`super::fixture`]); the platform always supports translation.
//! - "Choose Another Language" closes the panel, so its language menu drops from the address field control, not
//!   from the pointer.

use rune::{El, PopupItem, PopupMenu, Tx, col};

use super::fixture::{Fixture, Tab, fixture, update};
use super::panel::ANCHOR_KEY;
use super::parts::field_button;
use crate::ui::controls::{Knob, Switch, SwitchKind};
use crate::ui::floating::{MenuRow, menu_separator};
use crate::ui::theme::{Theme, ToolbarPalette};

thread_local! {
    static NEVER_KNOB: Knob = Knob::new();
}

/// The id prefix of a language item.
const LANGUAGE: &str = "language:";

/// `TranslateButton` shows (TranslateControls.tsx:28): a source language or a translation, and in a quiet field
/// only a translation.
pub fn button_shown(tab: &Tab, quiet: bool) -> bool {
    let translated = tab.translate.translated_to.is_some();
    (tab.translate.source.is_some() || translated) && (!quiet || translated)
}

/// `TranslateRows` show (TranslateControls.tsx:78): a source language, a translation, or a never rule.
pub fn rows_shown(tab: &Tab, never: bool) -> bool {
    tab.translate.source.is_some() || tab.translate.translated_to.is_some() || never
}

fn source_name(f: &Fixture, tab: &Tab) -> String {
    f.language_name(tab.translate.source.as_deref().unwrap_or_default())
}

/// The languages to choose with the current target checked (`otherLanguages`, `translationTarget`).
fn language_menu(f: &Fixture, tab: &Tab) -> PopupMenu {
    let current = tab.translate.translated_to.as_deref();
    let mut languages = f.languages.clone();
    languages.sort_by(|a, b| a.1.cmp(b.1));
    PopupMenu::new().items(languages.into_iter().map(|(id, name)| {
        PopupItem::new(format!("{LANGUAGE}{id}"), name).checked(Some(id) == current)
    }))
}

/// `translateMenuItems` (`translateMenu.ts:13-27`): Translate or Show Original, the languages, and in a window
/// that is not private the never-translate choice.
pub fn translate_menu(f: &Fixture, tab: &Tab) -> PopupMenu {
    let first = if tab.translate.translated_to.is_some() {
        PopupItem::new("original", "Show Original").symbol("arrow.uturn.backward")
    } else {
        PopupItem::new(
            "translate",
            format!("Translate to {}", f.language_name(f.default_target().0)),
        )
        .symbol("translate")
    };
    let mut menu = PopupMenu::new()
        .item(first)
        .submenu("Choose Another Language", language_menu(f, tab));
    if !tab.private {
        menu = menu.separator().item(
            PopupItem::new("never", "Never Translate This Site")
                .checked(f.is_never_translated(tab)),
        );
    }
    menu
}

/// Run a pick of [`translate_menu`] or of the language menu for `tab`.
pub fn run_choice(f: &mut Fixture, tab: &str, choice: &str) {
    match choice {
        "original" => f.revert_page(tab),
        "translate" => f.translate_page(tab, None),
        "never" => {
            let never = f.tab(tab).is_some_and(|t| f.is_never_translated(t));
            f.set_never_translate(tab, !never);
        }
        other => {
            if let Some(language) = other.strip_prefix(LANGUAGE) {
                f.translate_page(tab, Some(language));
            }
        }
    }
}

fn open_menu<S: 'static>(
    tx: &mut Tx,
    at: impl Into<rune::PopupAnchor>,
    menu: PopupMenu,
    tab: String,
) {
    tx.popup_menu(menu, at, move |_: &mut S, picked, _| {
        if let Some(choice) = picked {
            update(|f| run_choice(f, &tab, choice));
        }
    });
}

/// `TranslateButton` (TranslateControls.tsx:24-44): in the accent while translated; a secondary press opens
/// [`translate_menu`]. `None` when it does not show.
pub fn translate_button<S: 'static>(
    theme: &Theme,
    palette: &ToolbarPalette,
    f: &Fixture,
    tab: &Tab,
    quiet: bool,
) -> Option<El> {
    if !button_shown(tab, quiet) {
        return None;
    }
    let translated = tab.translate.translated_to.is_some();
    let tooltip = if translated {
        format!("Show Original ({})", source_name(f, tab))
    } else {
        "Translate this page".to_string()
    };
    let (press_id, menu_id) = (tab.id.clone(), tab.id.clone());
    Some(field_button(
        theme,
        "translate",
        "translate",
        palette,
        false,
        translated.then_some(theme.roles.accent),
        tooltip,
        move |_: &mut S| update(|f| f.toggle_translation(&press_id)),
        Some(std::rc::Rc::new(
            move |_: &mut S, p: rune::PointerPress, tx: &mut Tx| {
                let f = fixture();
                let Some(tab) = f.tab(&menu_id) else {
                    return;
                };
                open_menu::<S>(tx, (p.x, p.y), translate_menu(&f, tab), menu_id.clone());
            },
        )),
    ))
}

/// `TranslateRows` (TranslateControls.tsx:73-108): Translate or Show Original and Choose Another Language unless
/// the site is never translated, the never toggle outside a private window, then a separator.
pub fn translate_rows<S: 'static>(
    theme: &Theme,
    f: &Fixture,
    tab: &Tab,
    close: fn(&mut S),
) -> Option<El> {
    let never = f.is_never_translated(tab);
    if !rows_shown(tab, never) {
        return None;
    }
    let translated = tab.translate.translated_to.is_some();
    let mut rows = col().w_full().key("site-translate");
    if !never {
        let id = tab.id.clone();
        let (icon, title) = if translated {
            (
                "arrow.uturn.backward",
                format!("Show Original ({})", source_name(f, tab)),
            )
        } else {
            (
                "translate",
                format!("Translate to {}", f.language_name(f.default_target().0)),
            )
        };
        rows = rows.child(
            MenuRow::new(title)
                .icon(icon)
                .on_press(move |s: &mut S| {
                    close(s);
                    update(|f| f.toggle_translation(&id));
                })
                .build(),
        );
        let id = tab.id.clone();
        rows = rows.child(
            MenuRow::new("Choose Another Language\u{2026}")
                .icon("globe")
                .action(move |row| {
                    row.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                        close(s);
                        let f = fixture();
                        if let Some(tab) = f.tab(&id) {
                            open_menu::<S>(tx, ANCHOR_KEY, language_menu(&f, tab), id.clone());
                        }
                    })
                })
                .build(),
        );
    }
    if !tab.private {
        let id = tab.id.clone();
        let toggle = NEVER_KNOB.with(|knob| {
            Switch::new(never)
                .kind(SwitchKind::Panel)
                .build(theme, knob, move |_: &mut S, on| {
                    update(|f| f.set_never_translate(&id, on))
                })
        });
        rows = rows.child(
            MenuRow::new("Never Translate This Site")
                .icon("nosign")
                .accessory(toggle)
                .build(),
        );
    }
    Some(rows.child(menu_separator()))
}

#[cfg(test)]
mod tests {
    use super::super::fixture::site_controls_fixture;
    use super::*;

    #[test]
    fn the_menu_checks_the_target_and_translates_to_a_language() {
        let mut f = site_controls_fixture();
        let tab = f.tab("translate").cloned().unwrap();
        assert!(button_shown(&tab, false));
        assert!(
            !button_shown(&tab, true),
            "a quiet field hides an untranslated page's button"
        );
        run_choice(&mut f, "translate", "language:de");
        let tab = f.tab("translate").cloned().unwrap();
        assert_eq!(tab.translate.translated_to.as_deref(), Some("de"));
        assert!(button_shown(&tab, true));
        run_choice(&mut f, "translate", "never");
        assert!(f.is_never_translated(&tab));
        run_choice(&mut f, "translate", "original");
        assert_eq!(f.tab("translate").unwrap().translate.translated_to, None);
    }
}
