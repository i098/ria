// Ported from ardia apps/browser/src/components/settings/SettingsWindow.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
// It also ports UtilityWindow.tsx.

//! The Settings window: the sidebar, the divider, the toolbar with back, forward and the title, the scrolling pane,
//! the sheet slot and the consent sheet.
//!
//! Changes from Ardia:
//! - The `useEffect` hooks are [`poll`], which a host calls from its poll hook, as it calls the hover card's: the
//!   pane hold and prefetch, the section telemetry, the scroll reset, the reveal, the result preview, the key-search
//!   note and the empty-window warning. Their timers are clock deadlines in [`super::Timers`].
//! - The window controls and the traffic lights are the platform's: the titlebar band is the toolbar's height, so
//!   the lights sit at its middle (`setTrafficLightsCenter`, SettingsWindow.tsx:79).
//! - `NativeFormContext` and `SettingsPaneContext` are [`with_settings_pane`]. Each pane is its pane module's view,
//!   on that module's placeholder stores ([`pane_body`]); a pane's own sheets cover the window with the others.
//! - The profile icon picker is the `Route::ProfileIconPicker` overlay; it is not part of this window.

use std::cell::Cell;

use rune::{Cx, El, Key, KeyEvent, ScrollPos, ScrollSpec, Titlebar, Tx, col, el, row};

use super::nav::{SETTINGS_WINDOW_ID, SettingsPlace};
use super::placeholder::{
    consent_token, every_pane, pane_loaded, plugin_title, prepare_pane, track_settings_section,
    warn_window_empty,
};
use super::result_layout::PREVIEW_DELAY;
use super::search::{
    KEY_SEARCH_SETTLE, Selected, command_key_hits, focus_field, selected, settings_results,
    sync_query,
};
use super::search_state::{
    DropWhy, clear_settings_reveal, drop_settings_search, flash_setting, note_settings_key_search,
    note_settings_search_empty, preview_command_keys, preview_setting,
};
use super::{SettingsUi, sidebar};
use crate::host::Host;
use crate::pages::layout::{PageToolbarSize, page_toolbar};
use crate::settings::form::anchors::anchor_view;
use crate::settings::form::placeholder::placeholder_profiles;
use crate::settings::form::tokens::settings_layout;
use crate::settings::form::{
    begin_frame, use_settings_colors, use_unshown_settings, with_settings_pane,
};
use crate::settings::index::{SettingsPane, pane_title, setting};
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::tokens::hairline;
use crate::ui::theme::tokens::space;
use crate::ui::theme::use_theme;

/// `HOLD_CAP_MS` (SettingsWindow.tsx:46), in seconds: the longest the old pane stays while the new one loads.
pub const HOLD_CAP: f64 = 0.250;
/// `REVEAL_MARGIN` (SettingsWindow.tsx:47).
pub const REVEAL_MARGIN: f32 = 16.0;
/// The longest a reveal waits for its anchor's layout before it flashes without a scroll (Ria original).
pub const REVEAL_WAIT: f64 = 0.2;
/// `EMPTY_CHECK_MS` (UtilityWindow.tsx:9), in seconds.
pub const EMPTY_CHECK: f64 = 2.0;
/// The key of the pane's scroll view.
pub const PANE_SCROLL: &str = "settings-pane";

thread_local! {
    static BACK_LIT: Lit = Lit::new(false);
    static FORWARD_LIT: Lit = Lit::new(false);
    /// The pane scroll view: its top in window points, its offset and its viewport height.
    static PANE: Cell<[f32; 3]> = const { Cell::new([0.0; 3]) };
    /// The laid-out size of the window's content (`size` of `useReportEmptyContent`).
    static CONTENT: Cell<Option<[f32; 2]>> = const { Cell::new(None) };
}

/// `pageToolbar.window.height`: the toolbar, and the titlebar band of the window.
fn toolbar_height() -> f32 {
    PageToolbarSize::Window.spec().height
}

/// `shownKey` (SettingsWindow.tsx:49).
pub fn shown_key(place: &SettingsPlace) -> String {
    format!(
        "{:?}:{}:{}",
        place.pane,
        place.profile_id.as_deref().unwrap_or(""),
        place.detail.as_deref().unwrap_or("")
    )
}

/// `pageKey` (SettingsWindow.tsx:50): the Profiles overview keeps one page across profiles, so a profile switch
/// keeps its scroll.
pub fn page_key(place: &SettingsPlace) -> String {
    if place.pane == SettingsPane::Profiles && place.detail.is_none() {
        "profiles::".to_owned()
    } else {
        shown_key(place)
    }
}

/// `useShownPane` (SettingsWindow.tsx:52-67): the target when its data is loaded or its hold ran out, else the last
/// shown place.
pub fn shown_place(ui: &SettingsUi) -> Option<SettingsPlace> {
    let target = &ui.nav.place;
    let key = shown_key(target);
    let expired = ui.timers.expired.as_deref() == Some(key.as_str());
    if pane_loaded(target.pane, target.profile_id.as_deref()) || expired {
        Some(target.clone())
    } else {
        ui.timers.last.clone()
    }
}

/// The title rules (SettingsWindow.tsx:85-87): nothing until a pane shows; the Profiles pane shows the profile's name
/// and the Plugins pane the plugin's title when it has them; else the pane's title. The name and title are read as
/// stored, never through a search alias.
pub fn title_of(
    shown: Option<&SettingsPlace>,
    profile_name: impl Fn(&str) -> Option<String>,
    plugin_title: impl Fn(&str) -> Option<&'static str>,
) -> String {
    let Some(shown) = shown else {
        return String::new();
    };
    let named = match shown.pane {
        SettingsPane::Profiles => shown.profile_id.as_deref().and_then(profile_name),
        SettingsPane::Plugins => shown
            .detail
            .as_deref()
            .and_then(plugin_title)
            .map(str::to_owned),
        _ => None,
    };
    named.unwrap_or_else(|| pane_title(shown.pane).to_owned())
}

fn profile_name(id: &str) -> Option<String> {
    placeholder_profiles()
        .into_iter()
        .find(|p| p.id == id)
        .map(|p| p.name.to_owned())
}

/// The window close hook (`settingsSearchHost`, searchState.ts:57-59): a closing window drops its search.
pub fn on_close(ui: &mut SettingsUi) {
    drop_settings_search(ui, consent_token(), DropWhy::Closed);
}

/// The effects of the window, run from the host's poll hook. True when the state changed.
pub fn poll<S: Host>(s: &mut S, tx: &mut Tx) -> bool {
    let now = tx.clock();
    let ui = &mut s.ui_mut().settings;
    let before = (ui.nav.clone(), ui.search.clone(), ui.timers.clone());
    let mut wake: Vec<f64> = Vec::new();
    sync_query(ui);
    poll_empty_check(ui, now, &mut wake);
    poll_pane_hold(ui, now, &mut wake);

    // `trackSettingsSection` on each pane change (SettingsWindow.tsx:89).
    let pane = ui.nav.place.pane;
    if ui.timers.tracked != Some(pane) {
        ui.timers.tracked = Some(pane);
        track_settings_section(pane);
    }

    // The scroll reset on a new page (SettingsWindow.tsx:94).
    let shown = shown_place(ui);
    let page = shown.as_ref().map(page_key);
    if page != ui.timers.page {
        ui.timers.page = page;
        tx.scroll_to_instant(PANE_SCROLL, 0.0, 0.0);
    }
    let shown_key_now = shown.as_ref().map(shown_key);
    let switched = ui.timers.switched != shown_key_now;
    poll_reveal(ui, shown.as_ref(), switched, now, &mut wake, tx);
    ui.timers.switched = shown_key_now;
    poll_results(ui, now, &mut wake);

    if let Some(at) = wake.into_iter().reduce(f64::min) {
        tx.wake_after(std::time::Duration::from_secs_f64((at - now).max(0.0)));
    }
    let ui = &s.ui().settings;
    (ui.nav.clone(), ui.search.clone(), ui.timers.clone()) != before
}

/// The empty-window warning (UtilityWindow.tsx:11-26), once per opening.
fn poll_empty_check(ui: &mut SettingsUi, now: f64, wake: &mut Vec<f64>) {
    let t = &mut ui.timers;
    match t.empty_check {
        None => t.empty_check = Some(now + EMPTY_CHECK),
        Some(at) if at.is_finite() && now >= at => {
            t.empty_check = Some(f64::INFINITY);
            let laid_out = CONTENT.get().filter(|[w, h]| *w > 0.0 && *h > 0.0);
            if laid_out.is_none() {
                let shown = CONTENT.get().map_or("never laid out".to_owned(), |[w, h]| {
                    format!("{w:.0}x{h:.0}")
                });
                warn_window_empty(
                    SETTINGS_WINDOW_ID,
                    &format!("content is empty 2000 ms after opening: {shown}"),
                    consent_token(),
                );
            }
        }
        // A done check is infinite: no wake, as `Duration::from_secs_f64` panics on it.
        Some(at) if at.is_finite() => wake.push(at),
        Some(_) => {}
    }
}

/// The pane hold (SettingsWindow.tsx:52-67) and the prefetch of every pane (:69-76).
fn poll_pane_hold(ui: &mut SettingsUi, now: f64, wake: &mut Vec<f64>) {
    let target = ui.nav.place.clone();
    let key = shown_key(&target);
    if pane_loaded(target.pane, target.profile_id.as_deref())
        || ui.timers.expired.as_deref() == Some(key.as_str())
    {
        ui.timers.last = Some(target);
        ui.timers.hold = None;
        if !ui.timers.prefetched {
            ui.timers.prefetched = true;
            every_pane().for_each(|pane| prepare_pane(pane, None));
        }
        return;
    }
    match ui.timers.hold.clone() {
        Some((held, at)) if held == key && now >= at => {
            ui.timers.expired = Some(key);
            ui.timers.hold = None;
            ui.timers.last = Some(target);
        }
        Some((held, at)) if held == key => wake.push(at),
        _ => {
            prepare_pane(target.pane, target.profile_id.as_deref());
            ui.timers.hold = Some((key, now + HOLD_CAP));
            wake.push(now + HOLD_CAP);
        }
    }
}

/// The reveal (SettingsWindow.tsx:103-125): one frame after the pane shows, scroll the anchor in view and flash it.
fn poll_reveal(
    ui: &mut SettingsUi,
    shown: Option<&SettingsPlace>,
    switched: bool,
    now: f64,
    wake: &mut Vec<f64>,
    tx: &mut Tx,
) {
    let Some(reveal) = ui.search.reveal else {
        return;
    };
    let pane = setting(reveal.id).pane;
    if ui.nav.place.pane != pane {
        clear_settings_reveal(ui);
    } else if shown.is_some_and(|p| p.pane == pane) {
        // Rune reports a new pane's layout a frame or two after it draws, so wait for the anchor, up to a cap.
        let (switched, deadline) = match ui.timers.reveal_armed {
            Some((at, switched_then, deadline)) if at == reveal.at => (switched_then, deadline),
            _ => {
                ui.timers.reveal_armed = Some((reveal.at, switched, now + REVEAL_WAIT));
                wake.push(now);
                return;
            }
        };
        let anchor = anchor_view(reveal.id);
        if anchor.is_none() && now < deadline {
            wake.push(now);
            return;
        }
        ui.timers.reveal_armed = None;
        if let Some([_, y, _, h]) = anchor {
            scroll_to_reveal(y, h, switched, tx);
        }
        flash_setting(ui, reveal.id);
    }
}

/// Scroll the pane so the anchor at window `y`, `h` tall, sits a third down the viewport, unless it is in view.
fn scroll_to_reveal(y: f32, h: f32, switched: bool, tx: &mut Tx) {
    let [pane_top, offset, viewport] = PANE.get();
    let top = if switched { 0.0 } else { offset };
    let y = y - pane_top + offset;
    let in_view = y >= top + REVEAL_MARGIN && y + h <= top + viewport - REVEAL_MARGIN;
    if in_view {
        return;
    }
    let to = (y - viewport / 3.0).max(0.0);
    if switched {
        tx.scroll_to_instant(PANE_SCROLL, 0.0, to);
    } else {
        tx.scroll_to(PANE_SCROLL, 0.0, to);
    }
}

/// The result effects (SettingsSearch.tsx:118-142): the empty note, the key-search note and the preview.
fn poll_results(ui: &mut SettingsUi, now: f64, wake: &mut Vec<f64>) {
    let query = ui.search.query.clone();
    if query.trim().is_empty() {
        ui.timers.key_settle = None;
        ui.timers.preview = None;
        return;
    }
    let keys = command_key_hits(&query);
    if keys.is_empty()
        && query.trim().chars().count() >= 2
        && settings_results(&query, &use_unshown_settings()).is_empty()
    {
        note_settings_search_empty(ui);
    }
    let first = keys.first().map(|k| k.keys.clone());
    if first != ui.timers.key_settle.as_ref().map(|(k, _)| k.clone()) {
        ui.timers.key_settle = first.map(|k| (k, now + KEY_SEARCH_SETTLE));
    }
    if let Some((keys, at)) = ui.timers.key_settle.clone() {
        if now >= at {
            ui.timers.key_settle = Some((keys, f64::INFINITY));
            note_settings_key_search(consent_token());
        } else if at.is_finite() {
            wake.push(at);
        }
    }
    poll_preview(ui, now, wake);
}

/// The preview of the selected result after `PREVIEW_DELAY_MS` (SettingsSearch.tsx:129-142).
fn poll_preview(ui: &mut SettingsUi, now: f64, wake: &mut Vec<f64>) {
    let pick = selected(ui);
    if pick != ui.timers.preview.as_ref().and_then(|(p, _)| p.clone()) {
        ui.timers.preview = Some((pick, now + PREVIEW_DELAY));
    }
    let Some((pick, at)) = ui.timers.preview.clone() else {
        return;
    };
    if now < at {
        if at.is_finite() {
            wake.push(at);
        }
        return;
    }
    ui.timers.preview = Some((pick.clone(), f64::INFINITY));
    match pick {
        Some(Selected::Keys(keys)) => preview_command_keys(ui, &keys),
        Some(Selected::Setting(target)) => preview_setting(ui, target),
        None => {}
    }
}

/// `SettingsWindow` (SettingsWindow.tsx:78-199), inside `UtilityWindow` (UtilityWindow.tsx:28-34).
pub fn window<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let toolbar = toolbar_height();
    cx.set_titlebar(Titlebar::new(toolbar));
    let theme = use_theme();
    let look = use_settings_colors();
    let settings = &state.ui().settings;
    let nav = &settings.nav;
    let shown = shown_place(settings);
    let title = title_of(shown.as_ref(), profile_name, plugin_title);
    let leading = ria_state::shared::window_chrome::WINDOW_CHROME.leading_width > 0.0;
    let top = if leading { toolbar } else { space::ML };

    let back = BACK_LIT.with(|lit| {
        IconButton::new("chevron.left")
            .toolbar()
            .size(IconSize::L)
            .disabled(nav.back.is_empty())
            .tooltip("Back")
            .build(
                &theme,
                lit,
                |s: &mut S, _| s.ui_mut().settings.nav.back(),
                None,
            )
    });
    let forward = FORWARD_LIT.with(|lit| {
        IconButton::new("chevron.right")
            .toolbar()
            .size(IconSize::L)
            .disabled(nav.forward.is_empty())
            .tooltip("Forward")
            .build(
                &theme,
                lit,
                |s: &mut S, _| s.ui_mut().settings.nav.forward(),
                None,
            )
    });
    let heading = Text::new(title)
        .size(TypeSize::Title)
        .weight(WeightName::Semibold)
        .lines(1)
        .build()
        .ml(space::M);
    let bar = page_toolbar(
        PageToolbarSize::Window,
        false,
        true,
        [back, forward, heading],
    );

    begin_frame();
    let body = shown.map(|place| {
        let pane = place.pane;
        with_settings_pane(pane, || pane_body(state, &place)).key(page_key(&place))
    });
    let column = col()
        .w_full()
        .max_w(settings_layout::PANE_MAX_WIDTH)
        .px(space::XXXL)
        .children(body);
    let scroller = col()
        .key(PANE_SCROLL)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .pb(settings_layout::PANE_BOTTOM)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_layout_tx(|_s: &mut S, [_, y, _, _], _tx: &mut Tx| {
            PANE.set([y, PANE.get()[1], PANE.get()[2]])
        })
        .on_scroll_offset(|pos: ScrollPos| {
            PANE.set([PANE.get()[0], pos.offset[1], pos.viewport[1]])
        })
        .child(column);
    let main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .child(bar)
        .child(scroller);

    let mut root = row()
        .key("settings-window")
        .w_full()
        .h_full()
        .fill(look.window_fill)
        .child(sidebar::view::<S>(state, top))
        .child(
            el().w(hairline::PANEL * 2.0)
                .h_full()
                .fill(look.sidebar_divider),
        )
        .child(main)
        .on_layout_tx(|_s: &mut S, [_, _, w, h], _tx: &mut Tx| CONTENT.set(Some([w, h])))
        .on_key(|s: &mut S, key: &KeyEvent, _tx: &mut Tx| {
            // ⌘F focuses the search field and selects its query (focusSettingsSearch, searchState.ts:76).
            let find = matches!(&key.key, Key::Text(t) if t.eq_ignore_ascii_case("f"));
            if find && key.mods.cmd && !key.mods.ctrl && !key.mods.alt {
                focus_field(&mut s.ui_mut().settings);
                return true;
            }
            false
        });
    // The sheets cover the window; as row children they would take the pane's width.
    let cover = |sheet: El| el().absolute(0.0, 0.0).w_full().h_full().child(sheet);
    let sheets = [
        settings.sheet.as_ref().map(|sheet| sheet()),
        crate::settings::advanced::open_sheet::<S>(state),
        state
            .ui()
            .tabs_pane
            .clean_up
            .as_ref()
            .map(crate::settings::tabs::clean_up_sheet::view::<S>),
    ];
    for sheet in sheets.into_iter().flatten() {
        root = root.child(cover(sheet));
    }
    root.child(cover(crate::plugins::consent::settings_sheet::view::<S>()))
}

/// The pane of `place`, as its pane module builds it.
fn pane_body<S: Host>(state: &S, place: &SettingsPlace) -> El {
    use crate::settings as panes;
    let ui = state.ui();
    match place.pane {
        SettingsPane::General => panes::general::body::<S>(state),
        SettingsPane::Profiles => panes::profiles::body::<S>(state),
        SettingsPane::Tabs => panes::tabs::tabs::tabs_pane::<S>(&ui.tabs_pane),
        SettingsPane::Appearance => panes::appearance::appearance_pane::<S>(),
        SettingsPane::Automations => {
            panes::automations::automations_pane::<S>(&ui.automations, place.profile_id.as_deref())
        }
        SettingsPane::Plugins => {
            panes::plugins::plugins_pane::<S>(&ui.plugins_pane, place.detail.as_deref())
        }
        SettingsPane::Shortcuts => panes::shortcuts::body::<S>(state),
        SettingsPane::Advanced => panes::advanced::advanced_pane::<S>(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(pane: SettingsPane, profile: Option<&str>, detail: Option<&str>) -> SettingsPlace {
        SettingsPlace::new(pane, profile.map(str::to_owned), detail.map(str::to_owned))
    }

    #[test]
    fn title_rules_read_names_as_stored() {
        let name = |id: &str| (id == "p-1").then(|| "Work".to_owned());
        let plugin = |n: &str| (n == "cli").then_some("Command Line");
        assert_eq!(title_of(None, name, plugin), "");
        assert_eq!(
            title_of(
                Some(&place(SettingsPane::Profiles, Some("p-1"), None)),
                name,
                plugin
            ),
            "Work"
        );
        // An unknown profile and a profile-less Profiles pane fall back to the pane title.
        assert_eq!(
            title_of(
                Some(&place(SettingsPane::Profiles, Some("p-9"), None)),
                name,
                plugin
            ),
            "Profiles"
        );
        assert_eq!(
            title_of(
                Some(&place(SettingsPane::Plugins, None, Some("cli"))),
                name,
                plugin
            ),
            "Command Line"
        );
        // An alias of the plugin ("commandLine") is not its name, so it names nothing.
        assert_eq!(
            title_of(
                Some(&place(SettingsPane::Plugins, None, Some("commandLine"))),
                name,
                plugin
            ),
            "Plugins"
        );
        // Only the Profiles pane reads a profile.
        assert_eq!(
            title_of(
                Some(&place(SettingsPane::Tabs, Some("p-1"), None)),
                name,
                plugin
            ),
            "Tabs"
        );
    }

    #[test]
    fn the_placeholder_plugin_title_is_alias_free() {
        assert_eq!(plugin_title("cli"), Some("Command Line"));
        assert_eq!(plugin_title("commandLine"), None);
    }

    #[test]
    fn the_profiles_overview_keeps_one_page_key() {
        let a = place(SettingsPane::Profiles, Some("p-1"), None);
        let b = place(SettingsPane::Profiles, Some("p-2"), None);
        assert_eq!(page_key(&a), page_key(&b));
        assert_ne!(shown_key(&a), shown_key(&b));
        let site = place(SettingsPane::Profiles, Some("p-1"), Some("sites"));
        assert_ne!(page_key(&site), page_key(&a));
    }

    #[test]
    fn the_shown_place_holds_until_loaded_or_expired() {
        let mut ui = SettingsUi::default();
        ui.nav
            .go_to(SettingsPane::Automations, Some("hold".into()), None);
        ui.timers.last = Some(place(SettingsPane::General, None, None));
        assert_eq!(shown_place(&ui), ui.timers.last);
        ui.timers.expired = Some(shown_key(&ui.nav.place));
        assert_eq!(shown_place(&ui), Some(ui.nav.place.clone()));
    }
}
