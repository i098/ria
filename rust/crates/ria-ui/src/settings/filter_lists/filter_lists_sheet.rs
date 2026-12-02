// Ported from ardia apps/browser/src/components/settings/panes/FilterListsSheet.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The filter lists of the content blocker: the custom lists with their add field, the lists of each category, and
//! the Advanced Ad Block Settings sheet.
//!
//! Changes from Ardia:
//! - `useContentBlocker` is [`use_content_blocker`], which reads the source each frame; its retry timer is
//!   [`super::poll`]. `refresh` is [`refresh`].
//! - The add is synchronous over the placeholder source, so "Adding…" never shows and the add has no busy state.
//! - The usage telemetry (`noteContentBlockerWriteFailure`, `noteCustomFilterList`) is not sent: Ria has no
//!   telemetry store yet.
//! - The sheet slot keeps a builder with no state, so the sheet reads the field and the note from
//!   [`super::shown_ui`], which the page view records.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{El, ScrollSpec, TextEdit, Tx, col};

use super::placeholder::{
    ContentBlockerSource, ContentBlockerState, FilterList, FilterListCategory, WriteResult,
    blocker_available, filter_list_address, filter_list_label, set_filter_list, with_blocker,
};
use super::{AddNote, FilterListsUi};
use crate::host::Host;
use crate::settings::form::{Row, SectionHeader, group};
use crate::settings::index::{SettingId, setting};
use crate::settings::window::SettingsUi;
use crate::settings::window::sheet::{close_settings_sheet, show_settings_sheet};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{
    Checkbox, ClickModifiers, FieldKeys, IconSize, Lit, Push, PushKind, TextField,
};
use crate::ui::floating::dialog::{Note, SheetSize, Subtitle, dialog_actions, dialog_title, sheet};
use crate::ui::primitives::Text;
use crate::ui::theme::{TypeSize, space, use_theme};

/// One category of `CATEGORIES` (FilterListsSheet.tsx:23-30).
pub struct Category {
    pub id: FilterListCategory,
    pub section: &'static str,
    pub anchor: Option<SettingId>,
}

/// `CATEGORIES` (FilterListsSheet.tsx:23-30): the sections of the built-in lists, in order.
pub const CATEGORIES: [Category; 6] = [
    Category {
        id: FilterListCategory::Ads,
        section: "Ad blockers",
        anchor: Some(SettingId::GeneralBlockAds),
    },
    Category {
        id: FilterListCategory::Trackers,
        section: "Trackers",
        anchor: Some(SettingId::GeneralBlockTrackers),
    },
    Category {
        id: FilterListCategory::Cookies,
        section: "Cookie banners",
        anchor: Some(SettingId::GeneralBlockCookieBanners),
    },
    Category {
        id: FilterListCategory::Annoyances,
        section: "Annoyances",
        anchor: None,
    },
    Category {
        id: FilterListCategory::Security,
        section: "Malware and scams",
        anchor: None,
    },
    Category {
        id: FilterListCategory::Regional,
        section: "Regional blockers",
        anchor: None,
    },
];

/// `toLocaleString(UI_LOCALE)` of a count: English groups of three digits.
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `filtersText` (FilterListsSheet.tsx:32).
fn filters_text(n: u64) -> String {
    format!(
        "{} {}",
        grouped(n),
        if n == 1 { "filter" } else { "filters" }
    )
}

/// `customListText` (FilterListsSheet.tsx:34).
fn custom_list_text(l: &FilterList) -> String {
    if l.failed {
        "Couldn't download. uBlock Origin tries again at the next update.".into()
    } else if l.filters > 0 {
        filters_text(l.filters)
    } else {
        "Downloading…".into()
    }
}

/// Whether a custom list still downloads (FilterListsSheet.tsx:138).
pub fn downloading(l: &FilterList) -> bool {
    l.category == FilterListCategory::Custom && !l.failed && l.filters == 0
}

/// `LIST_DOWNLOAD_RECHECK_MS` (FilterListsSheet.tsx:36), in seconds.
pub const LIST_DOWNLOAD_RECHECK: f64 = 10.0;
/// `UNAVAILABLE_RETRY_MS` (FilterListsSheet.tsx:38), in seconds.
pub const UNAVAILABLE_RETRY: f64 = 3.0;

/// `useContentBlocker` (FilterListsSheet.tsx:40-63): the state when the blocker answers, and whether it is loaded but
/// does not answer.
pub fn use_content_blocker() -> (Option<ContentBlockerState>, bool) {
    let state = with_blocker(|b| b.state());
    let available = blocker_available(state.as_ref());
    let unavailable = state.is_some() && !available;
    (state.filter(|_| available), unavailable)
}

/// `refresh` of `useContentBlocker`: load the state again.
pub fn refresh() {
    with_blocker(|b| b.reload());
}

/// `writeBlocker` (FilterListsSheet.tsx:65-74): run the write, ignore a failure, then refresh.
pub fn write_blocker(write: impl FnOnce(&mut dyn ContentBlockerSource) -> WriteResult) {
    with_blocker(|b| {
        let _ = write(b);
        b.reload();
    });
}

/// `blockerVersionNote` (FilterListsSheet.tsx:79-80).
pub fn blocker_version_note(blocker: Option<&ContentBlockerState>) -> String {
    match blocker {
        Some(b) if !b.version.is_empty() => format!(
            "Blocking by uBlock Origin {}, included with Ardia. Its lists update on their own.",
            b.version
        ),
        _ => String::new(),
    }
}

/// `toggle` (FilterListsSheet.tsx:83-86, 175-177): turn a list on or off over the current state.
fn toggle(id: &str, on: bool) {
    write_blocker(
        |src| match src.state().filter(|s| blocker_available(Some(s))) {
            Some(s) => set_filter_list(src, &s, id, on),
            None => Ok(()),
        },
    );
}

/// A list's checkbox row (kit A-013), with an optional control at its trailing edge.
fn list_row<S: Host>(
    l: &FilterList,
    title: String,
    description: String,
    trailing: Option<El>,
) -> Option<El> {
    let id = l.id.clone();
    let check = Checkbox::new(l.enabled).label(title).build(
        &use_theme(),
        Some(move |_: &mut S, on: bool, _: ClickModifiers| toggle(&id, on)),
    );
    let mut row = Row::<S>::new().title(check).description(description);
    if let Some(trailing) = trailing {
        row = row.child(trailing);
    }
    row.build()
}

/// `FilterLists` (FilterListsSheet.tsx:82-110): the custom lists, then each category that has lists.
pub fn filter_lists<S: Host>(blocker: Option<&ContentBlockerState>, ui: &FilterListsUi) -> El {
    let mut out = col().w_full().child(custom_lists::<S>(blocker, ui));
    for c in &CATEGORIES {
        let lists: Vec<&FilterList> = blocker
            .map(|b| b.lists.iter().filter(|l| l.category == c.id).collect())
            .unwrap_or_default();
        if lists.is_empty() {
            continue;
        }
        let rows = lists.iter().map(|l| {
            let count = filters_text(l.filters);
            let description = if l.default_on {
                format!("{count} · On by default")
            } else {
                count
            };
            list_row::<S>(l, l.title.clone(), description, None)
        });
        out = out
            .children(SectionHeader::new().title(c.section).build::<S>())
            .children(group(None, rows));
    }
    out
}

thread_local! {
    /// The hover handles of the Remove buttons, by list id.
    static REMOVE_LIT: RefCell<HashMap<String, Lit>> = RefCell::new(HashMap::new());
}

fn remove_lit(id: &str) -> Lit {
    REMOVE_LIT.with(|l| {
        l.borrow_mut()
            .entry(id.to_owned())
            .or_insert_with(|| Lit::new(false))
            .clone()
    })
}

const NOT_AN_ADDRESS: &str = "That doesn't look like a web address.";
const NOT_TAKEN: &str = "uBlock Origin didn't take that list. Check the address and try again.";

/// The body of `add` (FilterListsSheet.tsx:153-172): the note to show, or the error note.
fn add_list(
    src: &mut dyn ContentBlockerSource,
    blocker: &ContentBlockerState,
    address: &str,
) -> Result<Option<String>, &'static str> {
    let added = src.add_list(address).map_err(|_| NOT_TAKEN)?;
    let known = blocker.lists.iter().find(|l| l.id == added.id);
    let title = filter_list_label(&added.id, known.map_or("", |l| &l.title));
    if added.failed && added.custom && !added.existed {
        let _ = src.remove_list(&added.id);
        return Err("Couldn't download a filter list from that address.");
    }
    if !blocker.enabled {
        src.set_enabled(true).map_err(|_| NOT_TAKEN)?;
    }
    Ok(if added.existed {
        Some(format!("{title} is already on."))
    } else if !added.custom {
        Some(format!(
            "That's {title}, one of the lists below. It's on now."
        ))
    } else {
        None
    })
}

/// `add` (FilterListsSheet.tsx:146-174): add the typed address and set the note.
pub fn add(ui: &mut FilterListsUi) {
    let Some(blocker) = use_content_blocker().0 else {
        return;
    };
    let typed = ui.typed.text.clone();
    let Some(address) = filter_list_address(&typed) else {
        ui.tried = Some(typed.clone());
        ui.note = Some(AddNote::new(NOT_AN_ADDRESS, true, typed));
        return;
    };
    let outcome = with_blocker(|src| {
        let outcome = add_list(src, &blocker, &address);
        src.reload();
        outcome
    });
    match outcome {
        Ok(note) => {
            ui.typed.replace_text("");
            ui.note = note.map(|text| AddNote::new(&text, false, String::new()));
        }
        Err(text) => ui.note = Some(AddNote::new(text, true, typed)),
    }
}

fn add_from<S: Host>(s: &mut S) {
    add(&mut s.ui_mut().filter_lists);
}

fn typed_of<S: Host>(s: &mut S) -> &mut TextEdit {
    &mut s.ui_mut().filter_lists.typed
}

/// `CustomLists` (FilterListsSheet.tsx:133-225): the custom lists, the add row and the note.
fn custom_lists<S: Host>(blocker: Option<&ContentBlockerState>, ui: &FilterListsUi) -> El {
    let theme = use_theme();
    let lists: Vec<&FilterList> = blocker
        .map(|b| {
            b.lists
                .iter()
                .filter(|l| l.category == FilterListCategory::Custom)
                .collect()
        })
        .unwrap_or_default();
    let mut rows: Vec<Option<El>> = lists
        .iter()
        .map(|l| {
            let id = l.id.clone();
            let remove = IconButton::new("trash")
                .size(IconSize::M)
                .tooltip("Remove")
                .build(
                    &theme,
                    &remove_lit(&l.id),
                    move |_: &mut S, _: ClickModifiers| {
                        let id = id.clone();
                        write_blocker(move |src| src.remove_list(&id));
                    },
                    None,
                );
            list_row::<S>(
                l,
                filter_list_label(&l.id, &l.title),
                custom_list_text(l),
                Some(remove),
            )
        })
        .collect();
    let typed = ui.typed.text.as_str();
    let mut field = TextField::new(&ui.typed, typed_of::<S>, "https://example.com/filters.txt")
        .keys(FieldKeys {
            submit: Some(Box::new(|s: &mut S, _: bool, _: &mut Tx| add_from(s))),
            ..FieldKeys::default()
        });
    if ui.tried.as_deref() == Some(typed) && filter_list_address(typed).is_none() {
        field = field.invalid();
    }
    let add_button = Push::new("Add")
        .disabled(blocker.is_none() || typed.trim().is_empty())
        .build(&theme, add_from::<S>);
    rows.push(
        Row::<S>::new()
            .title(col().w_full().child(field.build(&theme)))
            .child(add_button)
            .build(),
    );
    let mut out = col()
        .w_full()
        .children(
            SectionHeader::new()
                .title("Your lists")
                .description(
                    "Filter lists you add by address, in Adblock Plus or uBlock Origin format.",
                )
                .build::<S>(),
        )
        .children(group(None, rows));
    // Typing clears the note: it shows only while the field holds the text it was set for.
    if let Some(note) = ui.note.as_ref().filter(|n| n.at == typed) {
        let color = if note.error {
            theme.roles.destructive
        } else {
            theme.roles.text_tertiary
        };
        out = out.child(el_note(
            Text::new(note.text.clone())
                .size(TypeSize::Caption)
                .color(color)
                .build(),
        ));
    }
    out
}

fn el_note(text: El) -> El {
    col().mt(space::S).child(text)
}

fn close<S: Host>(s: &mut S) {
    close_settings_sheet(&mut s.ui_mut().settings);
}

/// `showSettingsSheet(<FilterListsSheet />)`: only the dev harness opens the sheet in Ardia (devHarness.ts:208).
pub fn show<S: Host>(ui: &mut SettingsUi) {
    show_settings_sheet(ui, Rc::new(filter_lists_sheet::<S>));
}

/// `FilterListsSheet` (FilterListsSheet.tsx:112-131).
pub fn filter_lists_sheet<S: Host>() -> El {
    let (blocker, _) = use_content_blocker();
    let ui = super::shown_ui();
    let theme = use_theme();
    let intro = setting(SettingId::GeneralFilterLists)
        .description
        .clone()
        .unwrap_or_default();
    let note = Text::new(blocker_version_note(blocker.as_ref()))
        .size(TypeSize::Caption)
        .tone(|r| r.text_tertiary)
        .build();
    let done = Push::new("Done")
        .kind(PushKind::Primary)
        .build(&theme, close::<S>);
    sheet::<S>(SheetSize::L, true, |s: &mut S, _| close(s)).build("filter-lists-sheet", || {
        col()
            .w_full()
            .min_h(0.0)
            .shrink()
            .child(dialog_title(
                "Advanced Ad Block Settings",
                None,
                Some(Subtitle::Text(intro)),
            ))
            .child(
                col()
                    .min_h(0.0)
                    .shrink()
                    .mt(space::M)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(filter_lists::<S>(blocker.as_ref(), &ui)),
            )
            .child(dialog_actions(None, Some(Note::View(note)), vec![done]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_group_by_three_digits() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(148_212), "148,212");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(filters_text(1), "1 filter");
    }
}
