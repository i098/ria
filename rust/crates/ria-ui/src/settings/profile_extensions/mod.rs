// Ported from ardia apps/browser/src/components/settings/panes/ProfileExtensions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The Extensions section of the Profiles overview and the page of one extension (`Route::SettingsExtension`,
//! issue #278): the section ([`section`]), the page ([`extension_page`]) and the placeholder store ([`placeholder`]).
//!
//! Changes from Ardia:
//! - The page draws in the page area on the Settings window colour, until the Settings window hosts it.
//! - The system `prompt` of "Add from a Link…" is a Rune dialog ([`prompt`]). A page that embeds
//!   [`extensions_section`] layers [`prompt`] over itself.
//! - An "Open" button opens a new tab in this window and shows it; Ardia picks a window of the extension's profile.
//! - The install sheet (`InstallDialogHost`) and the remove confirm belong to the extensions owner and are not shown
//!   here: an add opens the Web Store page, a chosen folder adds its row, and "Remove Extension…" removes at once.
//! - `RIA_EXTENSIONS_SCENE=section` draws the section alone and `prompt` adds the open prompt, for the proof
//!   screenshots until the Profiles overview embeds the section.

pub mod extension_page;
pub mod placeholder;
pub mod section;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, el};

use crate::host::{Host, TabAction};
use crate::route::Route;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{use_selected_profile, use_settings_colors};
use crate::ui::controls::{FieldKeys, Knob, Lit, Push, PushKind, TextField};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::theme::{space, use_theme};
use placeholder::{ExtensionSource, PlaceholderExtensions};

pub use section::extensions_section;

/// The screens' state in the host: the store, the More button and the add-from-link prompt.
#[derive(Clone)]
pub struct ExtensionsUi {
    pub source: Rc<RefCell<dyn ExtensionSource>>,
    pub more: Lit,
    /// The text of the add-from-link prompt while it shows, and the engine profile it adds to.
    pub prompt: Option<TextEdit>,
    pub prompt_profile: String,
    /// The route draws the section alone (`RIA_EXTENSIONS_SCENE`).
    pub section: bool,
}

impl Default for ExtensionsUi {
    fn default() -> Self {
        let scene = std::env::var("RIA_EXTENSIONS_SCENE").unwrap_or_default();
        ExtensionsUi {
            source: SOURCE
                .with_borrow(Clone::clone)
                .unwrap_or_else(|| Rc::new(RefCell::new(PlaceholderExtensions::default()))),
            more: Lit::default(),
            prompt: (scene == "prompt").then(|| TextEdit::new("")),
            prompt_profile: use_selected_profile(None),
            section: matches!(scene.as_str(), "section" | "prompt"),
        }
    }
}

type Source = Rc<RefCell<dyn ExtensionSource>>;

thread_local! {
    static KNOBS: RefCell<HashMap<String, Knob>> = RefCell::new(HashMap::new());
    static SOURCE: RefCell<Option<Source>> = const { RefCell::new(None) };
}

/// Put a store in place of the placeholder list in every window made after this call (`ria-app` providers, issue
/// #470). The windows share the store.
pub fn set_source(source: Source) {
    SOURCE.set(Some(source));
}

/// The store that [`set_source`] put in place, if any; the Site Controls grid reads it too.
pub(crate) fn live_source() -> Option<Source> {
    SOURCE.with_borrow(Clone::clone)
}

/// The knob of the switch `key`, kept across frames.
pub(crate) fn knob(key: String) -> Knob {
    KNOBS.with(|k| k.borrow_mut().entry(key).or_default().clone())
}

/// Run `f` on the store of the host.
pub(crate) fn with_source<S: Host, R>(
    s: &mut S,
    f: impl FnOnce(&mut dyn ExtensionSource) -> R,
) -> R {
    f(&mut *s.ui().profile_extensions.source.borrow_mut())
}

/// `openInExtensionProfile` (`state/extensions/actions.ts:54-64`): a new tab of `url`, shown in place of Settings.
pub(crate) fn open_in_profile<S: Host>(s: &mut S, url: String) {
    s.tab(TabAction::NewTab);
    s.tab(TabAction::Go(url));
    s.ui_mut().router.push(Route::home());
}

/// The extension page of the route, or the section alone in a scene, at the width of a Settings pane, with the
/// prompt over it.
pub fn view<S: Host>(state: &S, _cx: &mut Cx<S>) -> El {
    let ui = &state.ui().profile_extensions;
    let profile_id = use_selected_profile(None);
    let page = if ui.section {
        extensions_section::<S>(state, &profile_id)
    } else {
        let id = match state.ui().router.current() {
            Route::SettingsExtension { id } => id,
            _ => String::new(),
        };
        extension_page::view::<S>(ui, &profile_id, &id)
    };
    let pane = col()
        .key("extension-page")
        .w_full()
        .h_full()
        .items_center()
        .fill(use_settings_colors().window_fill)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .max_w(settings_layout::PANE_MAX_WIDTH + 2.0 * space::XXL)
                .px(space::XXL)
                .pb(settings_layout::PANE_BOTTOM)
                .child(page),
        );
    el().key("extensions")
        .w_full()
        .h_full()
        .child(pane)
        .children(prompt::<S>(state))
}

/// `addFromLink`'s `prompt` (`ProfileExtensions.tsx:40-50`), while it shows.
pub fn prompt<S: Host>(state: &S) -> Option<El> {
    let edit = state.ui().profile_extensions.prompt.as_ref()?;
    let theme = use_theme();
    let keys = FieldKeys {
        submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| add_from_link(s))),
        escape: Some(Box::new(|s: &mut S, _: &mut Tx| close_prompt(s))),
        ..FieldKeys::default()
    };
    let field = TextField::new(
        edit,
        |s: &mut S| {
            s.ui_mut()
                .profile_extensions
                .prompt
                .get_or_insert_with(|| TextEdit::new(""))
        },
        "chromewebstore.google.com/detail/…",
    )
    .autofocus()
    .keys(keys)
    .build(&theme);
    let content = col()
        .w_full()
        .child(dialog_title(
            "Add Extension from a Link",
            None,
            Some(Subtitle::Text(
                "Paste a Chrome Web Store link or extension ID.".into(),
            )),
        ))
        .child(field.mt(space::L))
        .child(dialog_actions(
            None,
            None,
            vec![
                Push::new("Cancel").build(&theme, close_prompt::<S>),
                Push::new("Add")
                    .kind(PushKind::Primary)
                    .build(&theme, add_from_link::<S>),
            ],
        ));
    Some(
        Dialog::new(SheetSize::Xs)
            .pad(space::XL)
            .on_dismiss(|s: &mut S, _| close_prompt(s))
            .build("extension-link-prompt", || content),
    )
}

fn close_prompt<S: Host>(s: &mut S) {
    s.ui_mut().profile_extensions.prompt = None;
}

/// `addFromLink` after the prompt (`ProfileExtensions.tsx:47-49`): a blank link does nothing.
fn add_from_link<S: Host>(s: &mut S) {
    let Some(edit) = s.ui_mut().profile_extensions.prompt.take() else {
        return;
    };
    let link = edit.text.trim();
    if link.is_empty() {
        return;
    }
    let profile = s.ui().profile_extensions.prompt_profile.clone();
    if let Some(url) = with_source(s, |x| x.add_from_link(&profile, link)) {
        open_in_profile(s, url);
    }
}
