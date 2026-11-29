// Ported from ardia apps/browser/src/components/pages/ClearDataDialog.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ClearDataDialog` and `Option` (`ClearDataDialog.tsx:23-109`): the time range, the two kinds of data, the error
//! and the actions.
//!
//! Changes from Ardia:
//! - React keeps the range, the choices, `busy`, `error` and the `pending` and `left` refs in the component. Here
//!   they are [`ClearDataUi`], kept by this module for the one dialog of the window; closing the dialog resets it,
//!   as React drops the state of an unmounted dialog.
//! - `clear` awaits a promise. Here it keeps the outcome of the request and when it is due. The view asks for a
//!   wake at that time, then shows its content under a new key whose `on_visible` settles it, as the Connect
//!   Account sheet does. A dismissal drops the pending request, so a late result changes nothing (`left`).
//! - The dialog is the `Route::ClearDataDialog` overlay of the window, for the profile of the History tab.
//! - `skipInRunningImports`, `pruneEngineFavicons` and the telemetry calls are not here: Ria has no import runner,
//!   favicon cache or telemetry yet; the store behind [`super::source`] owns the clear.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use rune::{El, col, row};

use super::source::{BrowsingDataType, ClearDataAction, ClearRange, with_source};
use crate::host::Host;
use crate::pages::layout::source::PLACEHOLDER_TAB;
use crate::pages::layout::tokens::clear_data_dialog::RANGE_MIN_WIDTH;
use crate::pages::layout::{internal_page_source, local_clock};
use crate::route::Route;
use crate::ui::controls::{Checkbox, ClickModifiers, PickOption, PopUp, Push, PushKind};
use crate::ui::floating::{Dialog, SheetSize, Subtitle, dialog_actions, dialog_title};
use crate::ui::primitives::{Row, Text, group};
use crate::ui::theme::{TypeSize, space, use_theme};

const DIALOG_KEY: &str = "clear-data-dialog";
const ERROR: &str = "Some browsing data could not be cleared. Please try again.";

/// A request that runs: whether it succeeds, and when. A due of `None` never settles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub due: Option<Instant>,
    pub ok: bool,
}

/// The state of the dialog (`ClearDataDialog.tsx:26-32`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClearDataUi {
    pub range: ClearRange,
    /// Clear the browsing history.
    pub history: bool,
    /// Clear cookies, site data and cached files.
    pub site_data: bool,
    /// The request that runs (`busy` and the `pending` ref).
    pub pending: Option<Pending>,
    pub error: bool,
}

impl ClearDataUi {
    /// The dialog as it opens: the last hour, both kinds chosen (`ClearDataDialog.tsx:26-28`).
    pub fn opened() -> ClearDataUi {
        ClearDataUi {
            history: true,
            site_data: true,
            ..ClearDataUi::default()
        }
    }

    /// `RIA_CLEAR_DATA` of the first open: `pending` opens with a request that never ends, `retry` with the error
    /// of a failed request; anything else opens as a user opens it.
    pub fn fixture(name: &str) -> ClearDataUi {
        let mut ui = ClearDataUi::opened();
        match name {
            "pending" => {
                ui.pending = Some(Pending {
                    due: None,
                    ok: true,
                })
            }
            "retry" => ui.error = true,
            _ => {}
        }
        ui
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Clear Data is off when no kind is chosen (`ClearDataDialog.tsx:89`).
    pub fn chosen(&self) -> bool {
        self.history || self.site_data
    }

    /// The first half of `clear` (`ClearDataDialog.tsx:39-49`): the request for `profile` at `now_ms`, or `None`
    /// while a request runs or with nothing chosen.
    pub fn request(&self, profile: &str, now_ms: i64) -> Option<ClearDataAction> {
        if self.busy() || !self.chosen() {
            return None;
        }
        let mut types = Vec::new();
        if self.history {
            types.push(BrowsingDataType::History);
        }
        if self.site_data {
            types.extend([BrowsingDataType::SiteData, BrowsingDataType::Cache]);
        }
        Some(ClearDataAction::Request {
            range: self.range,
            since: self.range.since(now_ms),
            profile: profile.to_owned(),
            types,
        })
    }

    /// The end of `clear` (`ClearDataDialog.tsx:61-70`): true when the dialog closes. The error stays for a
    /// failure, and a settle without a request changes nothing.
    pub fn settle(&mut self) -> bool {
        match self.pending.take() {
            Some(pending) => {
                self.error = !pending.ok;
                pending.ok
            }
            None => false,
        }
    }
}

thread_local! {
    static UI: RefCell<ClearDataUi> =
        RefCell::new(ClearDataUi::fixture(&std::env::var("RIA_CLEAR_DATA").unwrap_or_default()));
}

fn with_ui<R>(body: impl FnOnce(&mut ClearDataUi) -> R) -> R {
    UI.with(|ui| body(&mut ui.borrow_mut()))
}

/// The profile of the History tab that asked for the dialog (`HistoryPage.tsx:128`).
fn profile_id() -> String {
    internal_page_source().profile_id(PLACEHOLDER_TAB)
}

/// `leave` and `onClose`: close the dialog and forget its state, with any request that runs.
fn close<S: Host>(s: &mut S) {
    s.ui_mut().overlays.retain(|r| *r != Route::ClearDataDialog);
    with_ui(|ui| *ui = ClearDataUi::opened());
}

/// `clear` (`ClearDataDialog.tsx:38-49`): start the request unless one runs or nothing is chosen.
fn clear() {
    let now_ms = local_clock().now_ms();
    let Some(action) = with_ui(|ui| ui.request(&profile_id(), now_ms)) else {
        return;
    };
    let outcome = with_source(|source| source.apply(action));
    with_ui(|ui| {
        ui.error = false;
        ui.pending = Some(Pending {
            due: outcome.after.map(|after| Instant::now() + after),
            ok: outcome.ok,
        });
    });
}

/// Close on success, keep the error on failure (`ClearDataDialog.tsx:61-70`).
fn settle<S: Host>(s: &mut S) {
    if with_ui(ClearDataUi::settle) {
        close(s);
    }
}

/// The content under a key of its phase: a due request settles when it shows, a running one asks for a wake at its
/// due time.
fn phased<S: Host>(ui: &ClearDataUi, body: El) -> El {
    let now = Instant::now();
    match ui.pending.and_then(|p| p.due) {
        Some(due) if due <= now => body
            .key("clear-data-due")
            .on_visible(|s: &mut S, shown, _| {
                if shown {
                    settle(s);
                }
            }),
        Some(due) => {
            // One frame late, so the wake finds the request due and the content changes key.
            let wait = due - now + Duration::from_millis(16);
            body.key("clear-data-busy")
                .on_visible(move |_: &mut S, shown, tx| {
                    if shown {
                        tx.wake_after(wait);
                    }
                })
        }
        None if ui.busy() => body.key("clear-data-waiting"),
        None => body.key("clear-data-idle"),
    }
}

/// `Option` (`ClearDataDialog.tsx:103-109`): a row with a check; a press on the row or the check flips it.
fn option<S: Host>(
    key: &str,
    value: bool,
    busy: bool,
    title: &str,
    subtitle: &str,
    flip: fn(&mut ClearDataUi, bool),
) -> El {
    let theme = use_theme();
    let mut check = Checkbox::new(value);
    if busy {
        check = check.disabled();
    }
    let check = check.build(
        &theme,
        (!busy).then_some(move |_: &mut S, on: bool, _: ClickModifiers| with_ui(|ui| flip(ui, on))),
    );
    let row = Row::new()
        .icon(check)
        .title(title)
        .description(subtitle)
        .build()
        .key(key)
        .role("checkbox")
        .label(title.to_owned())
        .checked(value)
        .disabled(busy);
    if busy {
        return row;
    }
    row.on_press(move |_: &mut S| with_ui(|ui| flip(ui, !value)))
}

/// `ClearDataDialog` (`ClearDataDialog.tsx:23-97`).
pub fn clear_data_dialog<S: Host>(ui: &ClearDataUi) -> El {
    let theme = use_theme();
    let busy = ui.busy();
    let (name, multiple) = with_source(|source| {
        (
            source.profile_name(&profile_id()),
            source.profile_count() > 1,
        )
    });
    let subtitle = multiple.then(|| Subtitle::Text(format!("From your {name} profile")));

    let options: Vec<PickOption> = ClearRange::ALL
        .into_iter()
        .map(|r| PickOption::new(r.value(), r.title()))
        .collect();
    let mut range = PopUp::new("clear-data-range", ui.range.value(), options)
        .min_width(RANGE_MIN_WIDTH)
        .accessibility_label("Time range");
    if busy {
        range = range.disabled();
    }
    let range = range.build(&theme, |_: &mut S, value: &'static str| {
        if let Some(range) = ClearRange::parse(value) {
            with_ui(|ui| ui.range = range);
        }
    });

    let rows = vec![
        option::<S>(
            "clear-data-history",
            ui.history,
            busy,
            "Browsing history",
            "Clears the pages you visited from History and the command bar.",
            |ui, on| ui.history = on,
        ),
        option::<S>(
            "clear-data-site-data",
            ui.site_data,
            busy,
            "Cookies, site data and cached files",
            "Signs you out of most sites.",
            |ui, on| ui.site_data = on,
        ),
    ];

    let primary = if ui.error { "Retry" } else { "Clear Data" };
    let actions = vec![
        Push::new("Cancel").build(&theme, close::<S>),
        Push::new(primary)
            .kind(PushKind::Primary)
            .disabled(busy || !ui.chosen())
            .build(&theme, |_: &mut S| clear()),
    ];

    let content = col()
        .w_full()
        .child(dialog_title("Clear Browsing Data", None, subtitle))
        .child(
            row()
                .items_center()
                .gap(space::ML)
                .mt(space::XL)
                .child(Text::new("Time range").build())
                .child(range),
        )
        .child(col().w_full().mt(space::XL).child(group(rows)))
        .children(ui.error.then(|| {
            Text::new(ERROR)
                .size(TypeSize::Caption)
                .tone(|r| r.destructive)
                .build()
                .mt(space::ML)
        }))
        .child(dialog_actions(None, None, actions));
    let content = phased::<S>(ui, content);

    Dialog::new(SheetSize::M)
        .on_dismiss(|s: &mut S, _| close(s))
        .on_submit(|_: &mut S, _| clear())
        .build(DIALOG_KEY, move || content)
}

/// The dialog of the window, from the state this module keeps.
pub fn view<S: Host>(_state: &S, _cx: &mut rune::Cx<S>) -> El {
    let ui = with_ui(|ui| ui.clone());
    clear_data_dialog::<S>(&ui)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_needs_a_choice_and_no_request_running() {
        let mut ui = ClearDataUi::opened();
        let Some(ClearDataAction::Request { types, since, .. }) = ui.request("default", 10_000_000)
        else {
            panic!("the opened dialog clears");
        };
        assert_eq!(
            types,
            [
                BrowsingDataType::History,
                BrowsingDataType::SiteData,
                BrowsingDataType::Cache
            ]
        );
        assert_eq!(since, Some(6_400_000));
        ui.pending = Some(Pending {
            due: None,
            ok: true,
        });
        assert_eq!(ui.request("default", 0), None);
        let mut none = ClearDataUi::default();
        assert!(!none.chosen());
        assert_eq!(none.request("default", 0), None);
        none.site_data = true;
        let Some(ClearDataAction::Request { types, .. }) = none.request("default", 0) else {
            panic!("site data alone clears");
        };
        assert_eq!(types, [BrowsingDataType::SiteData, BrowsingDataType::Cache]);
    }

    #[test]
    fn settle_closes_on_success_and_keeps_the_error_on_failure() {
        let mut ui = ClearDataUi::fixture("retry");
        assert!(!ui.settle() && ui.error);
        ui.pending = Some(Pending {
            due: Some(Instant::now()),
            ok: false,
        });
        assert!(!ui.settle() && ui.error && !ui.busy());
        ui.pending = Some(Pending {
            due: Some(Instant::now()),
            ok: true,
        });
        assert!(ui.settle() && !ui.error);
    }
}
