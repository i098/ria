// Ported from ardia apps/browser/src/components/profiles/ProfileIconPicker.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `ProfileIconPicker` and `PickerFor` (`ProfileIconPicker.tsx:7-36`): the shared icon picker over the profile
//! symbols, with No Icon, for the profile of the open request.
//!
//! Changes from Ardia:
//! - `Route::ProfileIconPicker` also draws the profile switcher of issue #243 under the picker, as that issue lays
//!   it out on this route until the sidebar footer mounts it; a chosen icon shows there at once.
//! - The picker of a profile that is gone closes as it draws, in place of the `useEffect` of
//!   `ProfileIconPicker.tsx:15-17`; Rune has no effect hook.

use std::rc::Rc;

use rune::{Cx, El, el};

use super::{
    ProfilePickerRequest, choose_profile_icon, close_profile_icon_picker, profile_icon,
    profile_picker_request,
};
use crate::host::Host;
use crate::icon_picker::panel::{PickerProps, PickerUi, icon_picker_layer};
use crate::icon_picker::place::near_anchor;
use crate::icon_picker::source::{PickerAction, PickerSymbol};
use crate::profiles::switcher::icons::PROFILE_SYMBOLS;
use crate::profiles::switcher::menu::MenuPlace;

/// The route: the switcher, and the picker over it.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    el().w_full()
        .h_full()
        .child(crate::profiles::switcher::view(state, cx))
        .child(profile_icon_picker(state, cx))
}

/// `ProfileIconPicker` (`ProfileIconPicker.tsx:7-10`): the picker of this window only.
pub fn profile_icon_picker<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    match profile_picker_request() {
        Some(picker) if picker.window == state.ui().kind => picker_for(state, cx, picker),
        _ => el(),
    }
}

/// `PickerFor` (`ProfileIconPicker.tsx:12-36`).
fn picker_for<S: Host>(state: &S, cx: &mut Cx<S>, picker: ProfilePickerRequest) -> El {
    let Some(current) = profile_icon(&picker.profile_id) else {
        // `closeProfileIconPickerIfShown`: the profile is gone.
        close_profile_icon_picker();
        return el();
    };
    let symbols = PROFILE_SYMBOLS
        .iter()
        .map(|(name, title)| PickerSymbol {
            name: (*name).into(),
            title: Some((*title).into()),
        })
        .collect();
    let no_icon = PickerAction {
        title: "No Icon".into(),
        icon: Some(match picker.place {
            MenuPlace::Sidebar => "circle.fill",
            MenuPlace::Settings => "textformat",
        }),
        primary: current.is_none(),
        choose: None,
    };
    let (id, anchor) = (picker.profile_id, picker.anchor);
    icon_picker_layer(
        state,
        cx,
        PickerProps {
            current,
            symbols,
            actions: vec![no_icon],
            on_choose: Rc::new(move |s: &mut S, icon| {
                choose_profile_icon(&id, icon);
                s.ui_mut().icon_picker = PickerUi::default();
            }),
            on_close: Rc::new(|_: &mut S| close_profile_icon_picker()),
            place_in: Rc::new(move |height, room| near_anchor(anchor, height, room)),
        },
    )
}
