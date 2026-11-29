// Ported from ardia apps/browser/src/components/sidebar/AddressBar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SidebarHeaderTools` and `NavigationButtons` (AddressBar.tsx:43-126): the Hide Tabs button and the back,
//! forward and reload buttons on the centre line of the traffic lights.
//!
//! Changes from Ardia:
//! - The slot math of `components/window/dockMotion.ts:43-68` (`HEADER_TOOLS`, `headerToggleXIn`,
//!   `navButtonsFitting`) is here, because the sidebar dock (#315) has not landed.
//! - The window and the page are never full screen and the sidebar has no controls row on the Mac, so
//!   [`header_toggle_x_in`] gets a default [`HeaderToggleState`].
//! - The handoff slide of a history button, its history menu and the reload menu (NavButtons.tsx) are not built:
//!   they belong to the toolbar (#319).
//! - The shortcut hints are the macOS defaults of `commandCatalog.ts`, not the user's bindings.

use std::rc::Rc;

use ria_state::shared::window_chrome::{
    TRAFFIC_LIGHTS_WIDTH, WINDOW_CHROME, WindowChrome, caption_room,
};
use rune::El;

use super::placeholder::{
    ActiveTab, HistoryAvailability, PLACEHOLDER_WINDOW, SidebarFieldSource, with_source,
};
use crate::sidebar::kit::geometry::ARC_LIGHTS_CENTER;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{ButtonHit, IconPalette, Lit};
use crate::ui::theme::{RadiusName, Theme, layout, radius, toolbar_palette};

/// `HEADER_TOOLS` (dockMotion.ts:45-49): the distance between two buttons, the plate and the edge room.
pub const PITCH: f32 = 35.0;
pub const PLATE: f32 = 32.0;
pub const EDGE: f32 = layout::SIDEBAR_INSET + 1.0;
/// The glyph of a toolbar button (`components/toolbar/tokens.ts:4`).
const GLYPH: f32 = 13.0;
const FULL_SCREEN_TOGGLE_X: f32 = 29.0;

/// `headerToggleXFor` (dockMotion.ts:43): beside the traffic lights when the window draws them.
pub fn header_toggle_x_for(chrome: &WindowChrome) -> f32 {
    if chrome.leading_width > 0.0 {
        (70.75 + 27.0 + chrome.leading_width - TRAFFIC_LIGHTS_WIDTH) as f32
    } else {
        FULL_SCREEN_TOGGLE_X
    }
}

/// `HeaderToggleState` (dockMotion.ts:51).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeaderToggleState {
    pub window_full_screen: bool,
    pub page_full_screen: bool,
    pub controls_row: bool,
}

/// `headerToggleXIn` (dockMotion.ts:53-56).
pub fn header_toggle_x_in(state: HeaderToggleState, chrome: &WindowChrome) -> f32 {
    if state.window_full_screen
        || (!chrome.leading_buttons.is_empty() && (state.controls_row || state.page_full_screen))
    {
        FULL_SCREEN_TOGGLE_X
    } else {
        header_toggle_x_for(chrome)
    }
}

/// `HeaderButton` (dockMotion.ts:60).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderButton {
    Back,
    Forward,
    Reload,
}

/// `navButtonsFitting` (dockMotion.ts:62-68): the buttons that fit between the toggle and the edge, and the step
/// between their centres.
pub fn nav_buttons_fitting(
    width: f32,
    button: f32,
    toggle: bool,
    toggle_x: f32,
) -> (Vec<HeaderButton>, f32) {
    let span = width - EDGE - button / 2.0 - if toggle { toggle_x } else { toggle_x - PITCH };
    let count = (span / button).floor().clamp(0.0, 3.0) as usize;
    let all = [
        HeaderButton::Back,
        HeaderButton::Forward,
        HeaderButton::Reload,
    ];
    let step = if count > 0 {
        PITCH.min(span / count as f32)
    } else {
        PITCH
    };
    (all[..count].to_vec(), step)
}

/// The place of each header button: the toggle centre, the centre of each nav button, and the plate size
/// (AddressBar.tsx:60-71).
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderPlaces {
    pub toggle: Option<f32>,
    pub buttons: Vec<(HeaderButton, f32)>,
    pub plate: f32,
}

/// The centres of the header buttons in a sidebar `width` wide, less `caption` room at the right; the nav buttons
/// count from the right edge.
pub fn header_places(
    width: f32,
    caption: f32,
    toggle: bool,
    nav_shown: bool,
    toggle_x: f32,
) -> HeaderPlaces {
    let usable = width - caption;
    let button = layout::TOOLBAR_BUTTON;
    let (buttons, step) = nav_buttons_fitting(usable, button, toggle, toggle_x);
    let shown = if nav_shown { buttons } else { Vec::new() };
    let last = usable - EDGE - button / 2.0;
    let n = shown.len();
    HeaderPlaces {
        toggle: toggle.then_some(toggle_x),
        buttons: shown
            .into_iter()
            .enumerate()
            .map(|(i, b)| (b, last - (n - 1 - i) as f32 * step))
            .collect(),
        plate: PLATE.min(step),
    }
}

/// `sidebarCaptionRoom` (`state/windows/layout.ts:123-127`): the room of the caption buttons at the right of a
/// right sidebar, on a platform that draws them there.
pub fn sidebar_caption_room(right: bool) -> f32 {
    if WINDOW_CHROME.trailing_width == 0.0 || !right {
        return 0.0;
    }
    caption_room(0.0, Some(0.0), None) as f32
}

/// `withShortcut` (`commandShortcuts.ts:110-112`).
fn with_shortcut(title: &str, hint: &str) -> String {
    format!("{title} ({hint})")
}

/// The palette of a toolbar icon button (`toolbarPalette(theme, null)`).
pub fn icon_palette(theme: &Rc<Theme>) -> IconPalette {
    let p = toolbar_palette(theme, None);
    IconPalette {
        icon: p.icon,
        icon_disabled: p.icon_disabled,
        hover: p.hover,
        pressed: p.pressed,
    }
}

/// A header button named `name`, on its plate centred at `center` on the lights line, with the toolbar radius
/// (AddressBar.tsx:67-70).
fn placed<S: 'static>(
    theme: &Rc<Theme>,
    button: IconButton,
    name: &'static str,
    center: f32,
    plate: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let mut button = button
        .toolbar()
        .palette(icon_palette(theme))
        .hit(ButtonHit {
            width: plate,
            height: plate,
            plate_x: 0.0,
            plate_y: 0.0,
            box_: Some(plate),
            radius: Some(radius(RadiusName::Toolbar)),
        });
    button.glyph = Some(GLYPH);
    button
        .build(
            theme,
            &Lit::new(false),
            move |s: &mut S, _| on_press(s),
            None,
        )
        .label(name)
        .absolute(center - plate / 2.0, ARC_LIGHTS_CENTER[1] - plate / 2.0)
}

/// The Hide Tabs button: `sidebar.right` on a right sidebar, else `sidebar.left`; a press toggles the sidebar
/// (AddressBar.tsx:73-82). `shown` is false for the Show Tabs button that stands in for the toolbar's while the
/// sidebar is hidden (`Toolbar.tsx:149`).
pub fn toggle_button<S: 'static>(theme: &Rc<Theme>, right: bool, shown: bool, x: f32) -> El {
    let icon = if right {
        "sidebar.right"
    } else {
        "sidebar.left"
    };
    let title = if shown { "Hide Tabs" } else { "Show Tabs" };
    // commandCatalog.ts:63: `toggleSidebar` is ⌘S.
    let button = IconButton::new(icon).tooltip(with_shortcut(title, "⌘S"));
    placed(theme, button, title, x, PLATE, |_: &mut S| {
        with_source(|source| source.toggle_sidebar(PLACEHOLDER_WINDOW))
    })
    .key("sidebar-toggle")
}

/// `NavigationButtons` (AddressBar.tsx:88-126) with `ReloadButton` and `HistoryButton` (NavButtons.tsx:123-269):
/// reload shows the live load and stops it; back and forward disable from the history; back closes the tab on
/// its last entry.
fn nav_button<S: 'static>(
    theme: &Rc<Theme>,
    tab: &ActiveTab,
    history: HistoryAvailability,
    which: HeaderButton,
    center: f32,
    plate: f32,
) -> El {
    let id = tab.id.clone();
    let (key, name, button) = match which {
        HeaderButton::Back => (
            "sidebar-back",
            "Back",
            IconButton::new("chevron.left")
                .disabled(!history.back)
                .tooltip(with_shortcut(
                    if history.back_closes {
                        "Close Tab and Go Back"
                    } else {
                        "Go Back"
                    },
                    "⌘[",
                )),
        ),
        HeaderButton::Forward => (
            "sidebar-forward",
            "Forward",
            IconButton::new("chevron.right")
                .disabled(!history.forward)
                .tooltip(with_shortcut("Go Forward", "⌘]")),
        ),
        HeaderButton::Reload => (
            "sidebar-reload",
            "Reload",
            IconButton::new(if tab.loading {
                "xmark"
            } else {
                "arrow.clockwise"
            })
            .disabled(tab.url.is_none())
            .tooltip(if tab.loading {
                "Stop Loading This Page".to_owned()
            } else {
                with_shortcut("Refresh", "⌘R")
            }),
        ),
    };
    placed(theme, button, name, center, plate, move |_: &mut S| {
        with_source(|source| match which {
            HeaderButton::Back => source.go_back(&id),
            HeaderButton::Forward => source.go_forward(&id),
            HeaderButton::Reload => source.reload(&id),
        })
    })
    .key(key)
}

/// `SidebarHeaderTools` (AddressBar.tsx:51-84): the toggle and the nav buttons that fit `width`.
pub fn header_tools<S: 'static>(theme: &Rc<Theme>, width: f32) -> Vec<El> {
    let (tab, side, toggle, history) = with_source(|source| {
        let tab = source.active_tab(PLACEHOLDER_WINDOW);
        let history = tab
            .as_ref()
            .map(|t| source.history_availability(&t.id))
            .unwrap_or_default();
        (
            tab,
            source.sidebar_side(PLACEHOLDER_WINDOW),
            source.sidebar_button_shown(PLACEHOLDER_WINDOW),
            history,
        )
    });
    let right = side == ria_state::browser::SidebarSide::Right;
    let toggle_x = header_toggle_x_in(HeaderToggleState::default(), &WINDOW_CHROME);
    let places = header_places(
        width,
        sidebar_caption_room(right),
        toggle,
        tab.is_some(),
        toggle_x,
    );
    let mut tools: Vec<El> = places
        .toggle
        .map(|x| toggle_button::<S>(theme, right, true, x))
        .into_iter()
        .collect();
    if let Some(tab) = tab {
        tools.extend(places.buttons.iter().map(|&(which, center)| {
            nav_button::<S>(theme, &tab, history, which, center, places.plate)
        }));
    }
    tools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toggle_sits_beside_the_traffic_lights_on_the_mac() {
        assert_eq!(header_toggle_x_for(&WINDOW_CHROME), 97.75);
        let full = HeaderToggleState {
            window_full_screen: true,
            ..HeaderToggleState::default()
        };
        assert_eq!(header_toggle_x_in(full, &WINDOW_CHROME), 29.0);
    }

    #[test]
    fn nav_buttons_fit_from_the_right_edge() {
        // 280 wide: span 157.25 fits all three at the full pitch, the last 25 from the edge.
        let places = header_places(280.0, 0.0, true, true, 97.75);
        assert_eq!(places.toggle, Some(97.75));
        assert_eq!(
            places.buttons,
            [
                (HeaderButton::Back, 185.0),
                (HeaderButton::Forward, 220.0),
                (HeaderButton::Reload, 255.0)
            ]
        );
        assert_eq!(places.plate, 32.0);
        // The default 190 sidebar: span 67.25 fits two, closer than the pitch, on smaller plates.
        let (buttons, step) = nav_buttons_fitting(190.0, 30.0, true, 97.75);
        assert_eq!(buttons, [HeaderButton::Back, HeaderButton::Forward]);
        assert_eq!(step, 33.625);
        // Without the toggle the buttons take its pitch back.
        assert_eq!(nav_buttons_fitting(190.0, 30.0, false, 97.75).0.len(), 3);
        // Too narrow for any.
        assert!(nav_buttons_fitting(120.0, 30.0, true, 97.75).0.is_empty());
        // A tab-less sidebar shows only the toggle.
        assert!(
            header_places(280.0, 0.0, true, false, 97.75)
                .buttons
                .is_empty()
        );
    }
}
