// Ported from ardia apps/browser/src/components/import/importDevHandle.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The development handle of the import window: the fields of the flow that a check reads, its actions, and a row
//! that puts the window in each fixture state.
//!
//! Changes from Ardia:
//! - `devRegister("acImport", ...)` gives a script the handle; Ria has no dev registry yet, so [`handle`] returns the
//!   fields and [`dev_bar`] draws the states as chips in debug builds only.
//! - The actions of the steps that `import/steps` owns (`unlock`, `skipEncrypted`, kinds, spaces, extensions, the
//!   search engine) are not here; that module adds them with its steps.

use rune::{El, row};

use super::model::{self, SafariAccess, sample_safari_access};
use crate::ui::controls::Pill;
use crate::ui::primitives::Text;
use crate::ui::theme::look::TypeSize;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;
use ria_state::import::ImportStep;

/// The fields of `useImportDevHandle` (importDevHandle.ts:39-46) that the window and the Safari page set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevHandle {
    pub step: &'static str,
    pub error: Option<String>,
    pub source: Option<String>,
    pub source_profiles: Vec<String>,
    pub spaces: Vec<String>,
    pub full_disk_access: bool,
    pub target: &'static str,
    pub safari_cookies: bool,
    pub drop_over: bool,
    pub closed: bool,
    pub log: Vec<String>,
}

/// The name of a step, as `step.name` gives it.
pub fn step_name(step: &ImportStep) -> &'static str {
    match step {
        ImportStep::Loading => "loading",
        ImportStep::Choose { .. } => "choose",
        ImportStep::Profiles => "profiles",
        ImportStep::Access => "access",
        ImportStep::Safari { .. } => "safari",
        ImportStep::Unlock { .. } => "unlock",
        ImportStep::Progress { .. } => "progress",
        ImportStep::Done { .. } => "done",
    }
}

/// The handle as the flow is now.
pub fn handle() -> DevHandle {
    let f = model::flow();
    let error = match &f.step {
        ImportStep::Choose { error }
        | ImportStep::Safari { error }
        | ImportStep::Unlock { error, .. } => error.clone(),
        _ => None,
    };
    DevHandle {
        step: step_name(&f.step),
        error,
        source: f.source.map(|s| s.id),
        source_profiles: f.source_profiles,
        spaces: f.spaces,
        full_disk_access: f.full_disk_access,
        target: f.target,
        safari_cookies: f.safari_cookies,
        drop_over: f.drop_over,
        closed: f.closed,
        log: f.log,
    }
}

/// The actions of the handle (importDevHandle.ts:15-29), by their Ardia names.
pub use model::{
    back_to_choose as back, choose_source as select, close_import as close,
    continue_import as next, import_safari_direct, import_safari_export as import_safari,
};

/// A fixture state that the dev row selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevState {
    Loading,
    Choose,
    SafariGranted,
    SafariDenied,
    SafariChanged,
    DropOver,
    SafariError,
    Access,
}

impl DevState {
    pub const ALL: [DevState; 8] = [
        DevState::Loading,
        DevState::Choose,
        DevState::SafariGranted,
        DevState::SafariDenied,
        DevState::SafariChanged,
        DevState::DropOver,
        DevState::SafariError,
        DevState::Access,
    ];

    pub fn title(self) -> &'static str {
        match self {
            DevState::Loading => "Loading",
            DevState::Choose => "Choose",
            DevState::SafariGranted => "Safari granted",
            DevState::SafariDenied => "Safari denied",
            DevState::SafariChanged => "Safari changed",
            DevState::DropOver => "Drop over",
            DevState::SafariError => "Safari error",
            DevState::Access => "Arc access",
        }
    }

    /// The name of the state for `RIA_IMPORT_STATE`, in kebab case.
    pub fn parse(name: &str) -> Option<DevState> {
        DevState::ALL
            .into_iter()
            .find(|s| s.title().to_lowercase().replace(' ', "-") == name)
    }
}

/// Put the flow in `state`, from a fresh fixture.
pub fn select_state(state: DevState) {
    match state {
        DevState::Loading => {
            model::start_import();
            model::update(|f| f.hold_loading = true);
        }
        DevState::Choose => {
            model::start_import();
            model::catalog_returned();
        }
        DevState::SafariGranted => {
            model::reset(sample_safari_access(SafariAccess::Granted, true, None))
        }
        DevState::SafariDenied => {
            model::reset(sample_safari_access(SafariAccess::Denied, true, None))
        }
        DevState::SafariChanged => {
            model::reset(sample_safari_access(SafariAccess::Changed, true, None))
        }
        DevState::DropOver => {
            model::reset(sample_safari_access(SafariAccess::Denied, true, None));
            model::set_drop_over(true);
        }
        DevState::SafariError => model::reset(sample_safari_access(
            SafariAccess::Granted,
            false,
            Some("The selected file is invalid. Please try again."),
        )),
        DevState::Access => {
            model::start_import();
            model::catalog_returned();
            model::choose_source("arc");
            model::continue_import();
        }
    }
}

/// The dev row: one chip per fixture state, and the step, access and last action of the flow. Debug builds only.
pub fn dev_bar<S: 'static>() -> Option<El> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let theme = use_theme();
    let h = handle();
    let fields = format!(
        "step {} · access {} · target {} · {}",
        h.step,
        h.full_disk_access,
        h.target,
        h.log.last().map_or("no action", String::as_str)
    );
    Some(
        row()
            .key("import-dev")
            .w_full()
            .gap(space::S)
            .items_center()
            .flex_wrap()
            .children(DevState::ALL.map(|state| {
                Pill::chip(state.title()).build(&theme, move |_: &mut S| select_state(state))
            }))
            .child(
                Text::new(fields)
                    .size(TypeSize::Caption)
                    .tone(|r| r.text_tertiary)
                    .build(),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_reaches_its_step_and_access() {
        let reached = |state| {
            select_state(state);
            let h = handle();
            (h.step, h.full_disk_access, h.drop_over, h.error.is_some())
        };
        assert_eq!(reached(DevState::Loading), ("loading", false, false, false));
        assert_eq!(reached(DevState::Choose), ("choose", false, false, false));
        assert_eq!(
            reached(DevState::SafariGranted),
            ("safari", true, false, false)
        );
        assert_eq!(
            reached(DevState::SafariDenied),
            ("safari", false, false, false)
        );
        assert_eq!(reached(DevState::DropOver), ("safari", false, true, false));
        assert_eq!(
            reached(DevState::SafariError),
            ("safari", true, false, true)
        );
        assert_eq!(reached(DevState::Access), ("access", false, false, false));
        assert_eq!(DevState::parse("safari-error"), Some(DevState::SafariError));
    }
}
