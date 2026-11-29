// Ported from ardia apps/browser/src/components/onboarding/LayoutSteps.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `LayoutStep` and `TabsStep`: the three layout questions and the six tab-habit questions, each a `Page` with a
//! live mock window, Continue and Skip.
//!
//! Changes from Ardia:
//! - The onboarding draft, the saved settings, the picked lines and the preset are a placeholder (captain order
//!   2026-11-28: UI first, stores later): [`SettingsDraft`] is what this module reads from `state/settings` and
//!   `state/onboarding`, and [`DraftSeed`] is its one implementation until a store slice calls [`set_draft`].
//! - `previewLive` changes the real window in Ardia. Until `state/settings` lands the mock window is the live
//!   preview: it reads the draft on each frame, so each pick shows at once.
//! - `keyText` of Ardia returns the Mac text unchanged, so the keys are written as macOS text. `Ardia` in the copy
//!   is "Ria".
//! - `RIA_OPEN=onboarding-layout` and `RIA_OPEN=onboarding-tabs` open the overlay card at that step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ria_state::kernel::Number;
use ria_state::onboarding::OnboardingStep;
use ria_state::settings::{
    Settings, SettingsAddressBar, SettingsCommandBarPlacement, SettingsNewTabButtonPosition,
    SettingsNewTabOpens, SettingsNewTabPosition, SettingsPeekModifier, SettingsTabLayout,
};
use ria_state::shared::time::duration_title;
use rune::{Cx, El, Tx, col};

use crate::host::Host;
use crate::onboarding::frame::choice_list::{ChoiceOption, choice_list, mock_focus};
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::{RowOption, close, option_row};
use crate::onboarding::frame::screen::{mock_panel, screen_settings};
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::onboarding::preview_window::exports::PreviewId;
use crate::route::Route;
use crate::ui::theme::space;

/// The questions of the `layout` and `tabs` steps (`questionList.ts:30-43`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionId {
    Tabs,
    Address,
    Cmdl,
    NewTab,
    NewTabPosition,
    Tidy,
    Quit,
    Windows,
    TabsMore,
}

const LAYOUT: [QuestionId; 3] = [QuestionId::Tabs, QuestionId::Address, QuestionId::Cmdl];
const TABS: [QuestionId; 6] = [
    QuestionId::NewTab,
    QuestionId::NewTabPosition,
    QuestionId::Tidy,
    QuestionId::Quit,
    QuestionId::Windows,
    QuestionId::TabsMore,
];

/// `useQuestion(step)` (LayoutSteps.tsx:54-58): the question on screen; a missing one draws the first page.
fn question(step: OnboardingStep, sub: usize) -> QuestionId {
    let list: &[QuestionId] = if step == OnboardingStep::Tabs {
        &TABS
    } else {
        &LAYOUT
    };
    list.get(sub).copied().unwrap_or(list[0])
}

/// Copies the settings keys of `id` (`Question.keys`) from `from` to `to`.
fn copy_keys(id: QuestionId, from: &Settings, to: &mut Settings) {
    match id {
        QuestionId::Tabs => to.tab_layout = from.tab_layout,
        QuestionId::Address => to.address_bar = from.address_bar,
        QuestionId::Cmdl => to.command_bar_placement = from.command_bar_placement,
        QuestionId::NewTab => to.new_tab_opens = from.new_tab_opens,
        QuestionId::NewTabPosition => {
            to.new_tab_position = from.new_tab_position;
            to.new_tab_button_position = from.new_tab_button_position;
        }
        QuestionId::Tidy => {
            to.clean_up_inactive_tabs_after_minutes = from.clean_up_inactive_tabs_after_minutes
        }
        QuestionId::Quit => to.restore_session = from.restore_session,
        QuestionId::Windows => to.share_tabs_across_windows = from.share_tabs_across_windows,
        QuestionId::TabsMore => {
            to.balanced_top_apps = from.balanced_top_apps;
            to.peek_modifier = from.peek_modifier;
            to.undo_reopens_closed_tab = from.undo_reopens_closed_tab;
            to.cmd_click_creates_tab_group = from.cmd_click_creates_tab_group;
        }
    }
}

/// `Preset` (`presets.ts:5`): the browser the user comes from. The classic-tab browsers share one layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Arc,
    Dia,
    Zen,
    Fresh,
    /// Chrome, Safari, Firefox and the other classic-tab browsers, by name.
    Classic(&'static str),
}

impl Preset {
    /// `PRESET_NAMES` (`presets.ts:7-21`).
    fn name(self) -> &'static str {
        match self {
            Preset::Arc => "Arc",
            Preset::Dia => "Dia",
            Preset::Zen => "Zen",
            Preset::Fresh => "Ria",
            Preset::Classic(name) => name,
        }
    }

    /// The layout keys of `PRESETS[p]`, a missing key as `DEFAULT_SETTINGS` (`presets.ts:23-133`).
    fn layout(
        self,
    ) -> (
        SettingsTabLayout,
        SettingsAddressBar,
        SettingsCommandBarPlacement,
    ) {
        use SettingsAddressBar as A;
        use SettingsCommandBarPlacement as C;
        use SettingsTabLayout as T;
        match self {
            Preset::Arc | Preset::Zen | Preset::Fresh => (T::Sidebar, A::Sidebar, C::Centred),
            Preset::Dia => (T::Sidebar, A::Toolbar, C::Field),
            Preset::Classic(_) => (T::Top, A::Toolbar, C::Field),
        }
    }
}

/// `styleOf` (LayoutSteps.tsx:80-85): `<Preset>-style` while the layout matches the user's preset, Arc or Dia,
/// else "Your mix". The top layout has no address bar choice, so it is not compared.
pub fn style_of(values: &Settings, preset: Preset) -> String {
    let top = values.tab_layout == SettingsTabLayout::Top;
    let matches = |p: Preset| {
        let (tabs, address, cmdl) = p.layout();
        values.tab_layout == tabs
            && values.command_bar_placement == cmdl
            && (top || values.address_bar == address)
    };
    [preset, Preset::Arc, Preset::Dia]
        .into_iter()
        .find(|p| matches(*p))
        .map_or_else(|| "Your mix".to_owned(), |p| format!("{}-style", p.name()))
}

/// The onboarding draft over the saved settings, the picked lines and the preset, as this module reads them from
/// `state/settings/settings.ts`, `state/onboarding/onboarding.ts` and `presets.ts`.
pub trait SettingsDraft {
    /// The saved settings with the draft over them (`useScreen(...).values`).
    fn settings(&self) -> &Settings;
    /// Changes the draft (`setOnboardingDraft`).
    fn change(&mut self, patch: &dyn Fn(&mut Settings));
    /// Drops the draft of `ids` (`skipStep`'s `revertLive` and draft delete).
    fn revert(&mut self, ids: &[QuestionId]);
    /// Saves the draft of `id` and records its picked lines for the outro (`confirmAnswer`).
    fn confirm(&mut self, id: QuestionId, picked: Vec<String>);
    /// The picked lines of each answered question, in answer order (`picked`).
    fn picked(&self) -> Vec<(QuestionId, Vec<String>)>;
    /// The preset of the user's source browser (`preset`).
    fn preset(&self) -> Preset;
}

/// The placeholder draft: the seed of issue 299 and the Dia preset (`presetFor(null)`).
pub struct DraftSeed {
    saved: Settings,
    draft: Settings,
    picked: Vec<(QuestionId, Vec<String>)>,
    preset: Preset,
}

impl Default for DraftSeed {
    fn default() -> DraftSeed {
        // shortcut: env knob so the proof can show a custom "Tidy after" value, drop when state/settings lands.
        let tidy = std::env::var("RIA_ONBOARDING_TIDY_MINUTES")
            .ok()
            .and_then(|m| m.parse().ok())
            .map(Number);
        let saved = Settings {
            tab_layout: SettingsTabLayout::Sidebar,
            address_bar: SettingsAddressBar::Toolbar,
            command_bar_placement: SettingsCommandBarPlacement::Field,
            new_tab_opens: SettingsNewTabOpens::Page,
            new_tab_position: SettingsNewTabPosition::Bottom,
            new_tab_button_position: SettingsNewTabButtonPosition::Bottom,
            clean_up_inactive_tabs_after_minutes: tidy,
            restore_session: true,
            share_tabs_across_windows: false,
            ..Settings::default()
        };
        DraftSeed {
            draft: saved.clone(),
            saved,
            picked: Vec::new(),
            preset: Preset::Dia,
        }
    }
}

impl SettingsDraft for DraftSeed {
    fn settings(&self) -> &Settings {
        &self.draft
    }
    fn change(&mut self, patch: &dyn Fn(&mut Settings)) {
        patch(&mut self.draft);
    }
    fn revert(&mut self, ids: &[QuestionId]) {
        for id in ids {
            copy_keys(*id, &self.saved, &mut self.draft);
        }
    }
    fn confirm(&mut self, id: QuestionId, picked: Vec<String>) {
        copy_keys(id, &self.draft, &mut self.saved);
        self.picked.retain(|(q, _)| *q != id);
        self.picked.push((id, picked));
    }
    fn picked(&self) -> Vec<(QuestionId, Vec<String>)> {
        self.picked.clone()
    }
    fn preset(&self) -> Preset {
        self.preset
    }
}

thread_local! {
    static DRAFT: RefCell<Box<dyn SettingsDraft>> = RefCell::new(Box::new(DraftSeed::default()));
    /// Set while this module draws the overlay card for its own route, so the card's call back draws the step.
    static IN_CARD: Cell<bool> = const { Cell::new(false) };
    /// Whether the route has moved the flow to its step once.
    static OPENED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` on the draft of this thread.
pub fn with_draft<R>(f: impl FnOnce(&mut dyn SettingsDraft) -> R) -> R {
    DRAFT.with_borrow_mut(|d| f(d.as_mut()))
}

/// Replaces the draft: the store slices of `state/settings` and `state/onboarding` call it.
pub fn set_draft(draft: Box<dyn SettingsDraft>) {
    DRAFT.with_borrow_mut(|d| *d = draft);
}

/// `change` (LayoutSteps.tsx:60-63).
fn change(patch: impl Fn(&mut Settings)) {
    with_draft(|d| d.change(&patch));
}

/// The layout and tabs step: the step inside the onboarding card, or for `Route::OnboardingLayout` and
/// `Route::OnboardingTabs` the card itself, opened at that step.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let ui = state.ui();
    if ui.overlays.contains(&Route::Onboarding) || IN_CARD.get() {
        return step_view(cx);
    }
    if !OPENED.replace(true) {
        let step = if ui.overlays.contains(&Route::OnboardingTabs) {
            OnboardingStep::Tabs
        } else {
            OnboardingStep::Layout
        };
        with_flow(|f| f.go_to(step));
    }
    IN_CARD.set(true);
    let card = crate::onboarding::frame::view(state, cx);
    IN_CARD.set(false);
    card
}

/// `Page`'s props (LayoutSteps.tsx:16-36), without the preview that every page shares.
struct Page {
    id: QuestionId,
    title: String,
    subtitle: &'static str,
    tag: Option<String>,
    picked: Vec<String>,
    body: El,
}

/// `LayoutStep` and `TabsStep` (LayoutSteps.tsx:87-294).
fn step_view<S: Host>(cx: &mut Cx<S>) -> El {
    let (step, sub) = with_flow(|f| (f.step(), f.sub()));
    let values = with_draft(|d| d.settings().clone());
    let mock = screen_settings(|s| {
        for id in LAYOUT.iter().chain(&TABS) {
            copy_keys(*id, &values, s);
        }
    });
    let preview = mock_panel(cx, "onboarding-layout-mock", &mock, mock_focus(), None);
    let id = question(step, sub);
    let page = if step == OnboardingStep::Tabs {
        tabs_page::<S>(id, &values)
    } else {
        layout_page::<S>(id, &values)
    };
    build_page(cx, step, page, preview)
}

/// `Page` (LayoutSteps.tsx:16-52): Continue saves the answer and its picked lines; Skip drops the rest of the step.
fn build_page<S: Host>(cx: &mut Cx<S>, step: OnboardingStep, page: Page, preview: El) -> El {
    let Page {
        id,
        title,
        subtitle,
        tag,
        picked,
        body,
    } = page;
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        with_draft(|d| d.confirm(id, picked.clone()));
        if !with_flow(|f| f.next()) {
            close(s);
        }
    });
    actions.on_skip = Some(Rc::new(move |s: &mut S| skip_step(s, step)));
    let mut layout = StepLayout::new(title, body, actions.build(), preview);
    layout.subtitle = Some(subtitle.to_owned());
    layout.tag = tag;
    layout.page_key = Some(format!("onboarding-{id:?}"));
    layout.build(cx)
}

/// `skipStep` (`onboarding.ts:231-245`): drops the draft of this and the later questions of the step.
fn skip_step<S: Host>(s: &mut S, step: OnboardingStep) {
    let sub = with_flow(|f| f.sub());
    let rest: &[QuestionId] = if step == OnboardingStep::Tabs {
        &TABS
    } else {
        &LAYOUT
    };
    with_draft(|d| d.revert(rest.get(sub..).unwrap_or_default()));
    if !with_flow(|f| f.skip()) {
        close(s);
    }
}

fn choices(list: &[(PreviewId, &str, &str)]) -> Vec<ChoiceOption> {
    list.iter()
        .map(|(preview, title, subtitle)| ChoiceOption {
            preview: *preview,
            title: (*title).to_owned(),
            subtitle: (*subtitle).to_owned(),
        })
        .collect()
}

/// `TAB_CHOICES` (LayoutSteps.tsx:67-70).
const TAB_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::TabsSidebar,
        "In the sidebar",
        "A tall list down the side, as in Arc",
    ),
    (
        PreviewId::TabsTop,
        "Along the top",
        "Classic tabs above the page",
    ),
];
/// `ADDRESS_CHOICES` (LayoutSteps.tsx:71-74).
const ADDRESS_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::AddressToolbar,
        "In the toolbar",
        "Above the page, as in Dia",
    ),
    (
        PreviewId::AddressSidebar,
        "In the sidebar",
        "On top of your tabs, as in Arc",
    ),
];
/// `CMDL_CHOICES` (LayoutSteps.tsx:75-78).
const CMDL_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::CmdlField,
        "Under the address",
        "Drops down from the field, as in Dia",
    ),
    (
        PreviewId::CmdlCentred,
        "In the center",
        "Floats over the page, as in Arc",
    ),
];

/// `LayoutStep` (LayoutSteps.tsx:87-142).
fn layout_page<S: Host>(id: QuestionId, values: &Settings) -> Page {
    let tag = Some(style_of(values, with_draft(|d| d.preset())));
    match id {
        QuestionId::Address => {
            let sidebar = values.address_bar == SettingsAddressBar::Sidebar;
            Page {
                id,
                title: "Where's the address bar?".into(),
                subtitle: "Your window changes as you pick.",
                tag,
                picked: vec![
                    if sidebar {
                        "Address in the sidebar"
                    } else {
                        "Address in the toolbar"
                    }
                    .into(),
                ],
                body: choice_list::<S>(
                    "onboarding-address",
                    &choices(&ADDRESS_CHOICES),
                    Some(usize::from(sidebar)),
                    |_, i| {
                        change(move |s| {
                            s.address_bar = if i == 1 {
                                SettingsAddressBar::Sidebar
                            } else {
                                SettingsAddressBar::Toolbar
                            }
                        })
                    },
                ),
            }
        }
        QuestionId::Cmdl => {
            let current = values.command_bar_placement;
            let field = current == SettingsCommandBarPlacement::Field;
            Page {
                id,
                title: "Where does ⌘L open?".into(),
                subtitle: "The command bar, for going anywhere.",
                tag,
                picked: vec![
                    if field {
                        "⌘L opens under the address"
                    } else {
                        "⌘L opens in the center"
                    }
                    .into(),
                ],
                // `placementCard` and `placementFromCard` (`barPlacement.ts:31-34`): "centred on click" stays.
                body: choice_list::<S>(
                    "onboarding-cmdl",
                    &choices(&CMDL_CHOICES),
                    Some(usize::from(!field)),
                    move |_, i| {
                        change(move |s| {
                            s.command_bar_placement = match i {
                                0 => SettingsCommandBarPlacement::Field,
                                _ if current == SettingsCommandBarPlacement::CentredOnClick => {
                                    current
                                }
                                _ => SettingsCommandBarPlacement::Centred,
                            }
                        })
                    },
                ),
            }
        }
        _ => {
            let top = values.tab_layout == SettingsTabLayout::Top;
            Page {
                id: QuestionId::Tabs,
                title: "Where do your tabs go?".into(),
                subtitle: "Your window changes as you pick.",
                tag,
                picked: vec![
                    if top {
                        "Tabs along the top"
                    } else {
                        "Tabs in the sidebar"
                    }
                    .into(),
                ],
                body: choice_list::<S>(
                    "onboarding-tabs",
                    &choices(&TAB_CHOICES),
                    Some(usize::from(top)),
                    |_, i| {
                        change(move |s| {
                            s.tab_layout = if i == 1 {
                                SettingsTabLayout::Top
                            } else {
                                SettingsTabLayout::Sidebar
                            }
                        })
                    },
                ),
            }
        }
    }
}

/// `NEW_TAB_CHOICES` (LayoutSteps.tsx:146-149).
const NEW_TAB_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::NewtabPage,
        "The New Tab page",
        "Your apps and a search box, as in Dia",
    ),
    (
        PreviewId::NewtabCommandbar,
        "The command bar",
        "Start typing right away, as in Arc",
    ),
];
/// `TIDY_CHOICES` (LayoutSteps.tsx:150-153).
const TIDY_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::TidyKeep,
        "Keep them",
        "Tabs stay until you close them",
    ),
    (
        PreviewId::TidyAuto,
        "Tidy them up",
        "Close the ones you haven't used in a while",
    ),
];
/// `QUIT_CHOICES` (LayoutSteps.tsx:154-157): restore first.
const QUIT_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::QuitRestore,
        "Restore my tabs",
        "Pick up where you left off",
    ),
    (
        PreviewId::QuitFresh,
        "Start fresh",
        "Open to a clean window",
    ),
];
/// `WINDOW_CHOICES` (LayoutSteps.tsx:158-161): separate first.
const WINDOW_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::WindowsSeparate,
        "Separate",
        "Each window has its own tabs",
    ),
    (
        PreviewId::WindowsShared,
        "Shared",
        "Every window shows the same tabs, as in Arc",
    ),
];
/// `TIDY_AFTER` (LayoutSteps.tsx:162-166), in minutes.
const TIDY_AFTER: [(f64, &str); 3] = [
    (12.0 * 60.0, "12 h"),
    (24.0 * 60.0, "1 day"),
    (7.0 * 24.0 * 60.0, "1 week"),
];
/// `PEEK_WITH` (LayoutSteps.tsx:167-171).
const PEEK_WITH: [(SettingsPeekModifier, &str); 3] = [
    (SettingsPeekModifier::Shift, "⇧-click"),
    (SettingsPeekModifier::Alt, "⌥-click"),
    (SettingsPeekModifier::Off, "Off"),
];

/// `tidyLabel` (LayoutSteps.tsx:173): the chip title, but the first chip and a custom value as words.
pub fn tidy_label(minutes: f64) -> String {
    TIDY_AFTER
        .iter()
        .skip(1)
        .find(|(m, _)| *m == minutes)
        .map_or_else(|| duration_title(minutes), |(_, t)| (*t).to_owned())
}

/// The options of "Where do new tabs go?" (LayoutSteps.tsx:183-187): along the top they read right and left.
pub fn new_tab_position_options(top: bool) -> Vec<ChoiceOption> {
    let pick = |a: &str, b: &str| (if top { a } else { b }).to_owned();
    vec![
        ChoiceOption {
            preview: PreviewId::NewtabposBottom,
            title: pick("On the right", "At the bottom"),
            subtitle: pick(
                "After your other tabs, as in Dia",
                "Under your other tabs, as in Dia",
            ),
        },
        ChoiceOption {
            preview: PreviewId::NewtabposTop,
            title: pick("On the left", "At the top"),
            subtitle: pick(
                "Before your other tabs, as in Arc",
                "Above your other tabs, as in Arc",
            ),
        },
        ChoiceOption {
            preview: PreviewId::NewtabposNext,
            title: pick("Next to the current tab", "Below the current tab"),
            subtitle: pick(
                "Right after the tab you're on",
                "Right under the tab you're on",
            ),
        },
    ]
}

/// A check row of "A few more tab habits" (LayoutSteps.tsx:269-278).
fn habit<S: Host>(
    key: &str,
    title: &str,
    subtitle: &str,
    on: bool,
    flip: fn(&mut Settings, bool),
) -> El {
    let mut card = OptionCard::<S>::new(format!("onboarding-{key}"), title, Control::Check);
    card.subtitle = Some(subtitle.to_owned());
    card.selected = on;
    card.build(move |_: &mut S, _: &mut Tx| change(|s| flip(s, !on)))
}

/// `TabsStep` (LayoutSteps.tsx:175-294).
fn tabs_page<S: Host>(id: QuestionId, values: &Settings) -> Page {
    let tidy = values.clean_up_inactive_tabs_after_minutes.map(|n| n.0);
    match id {
        QuestionId::NewTabPosition => {
            let top = values.tab_layout == SettingsTabLayout::Top;
            let value = match values.new_tab_position {
                SettingsNewTabPosition::Bottom => 0,
                SettingsNewTabPosition::Top => 1,
                SettingsNewTabPosition::NextToCurrent => 2,
            };
            Page {
                id,
                title: "Where do new tabs go?".into(),
                subtitle: "Where a tab lands when you open it.",
                tag: None,
                picked: Vec::new(),
                body: choice_list::<S>(
                    "onboarding-newtabpos",
                    &new_tab_position_options(top),
                    Some(value),
                    |_, i| {
                        change(move |s| {
                            (s.new_tab_position, s.new_tab_button_position) = match i {
                                0 => (
                                    SettingsNewTabPosition::Bottom,
                                    SettingsNewTabButtonPosition::Bottom,
                                ),
                                1 => (
                                    SettingsNewTabPosition::Top,
                                    SettingsNewTabButtonPosition::Top,
                                ),
                                _ => (
                                    SettingsNewTabPosition::NextToCurrent,
                                    SettingsNewTabButtonPosition::Bottom,
                                ),
                            }
                        })
                    },
                ),
            }
        }
        QuestionId::Tidy => {
            let list = choice_list::<S>(
                "onboarding-tidy",
                &choices(&TIDY_CHOICES),
                Some(usize::from(tidy.is_some())),
                move |_, i| {
                    change(move |s| {
                        s.clean_up_inactive_tabs_after_minutes =
                            (i == 1).then(|| Number(tidy.unwrap_or(TIDY_AFTER[0].0)))
                    })
                },
            );
            let row = tidy.map(|minutes| {
                let mut options: Vec<(f64, String)> = TIDY_AFTER
                    .iter()
                    .map(|(m, t)| (*m, (*t).to_owned()))
                    .collect();
                if !options.iter().any(|(m, _)| *m == minutes) {
                    options.push((minutes, tidy_label(minutes)));
                }
                let value = options.iter().position(|(m, _)| *m == minutes).unwrap_or(0);
                let values: Vec<f64> = options.iter().map(|(m, _)| *m).collect();
                option_row::<S>(
                    "onboarding-tidy-after",
                    "Tidy after",
                    value,
                    options
                        .into_iter()
                        .map(|(_, title)| RowOption { title, image: None })
                        .collect(),
                    move |_, i| {
                        let minutes = values[i];
                        change(move |s| {
                            s.clean_up_inactive_tabs_after_minutes = Some(Number(minutes))
                        })
                    },
                )
            });
            Page {
                id,
                title: "What about old tabs?".into(),
                subtitle: "Tabs you opened and forgot.",
                tag: None,
                picked: vec![match tidy {
                    None => "Old tabs stay until you close them".to_owned(),
                    Some(m) => format!("Old tabs tidy up after {}", tidy_label(m)),
                }],
                body: col().gap(space::M).child(list).children(row),
            }
        }
        QuestionId::Quit => {
            let restore = values.restore_session;
            Page {
                id,
                title: "When you quit and come back?".into(),
                subtitle: "What Ria opens to.",
                tag: None,
                picked: if restore {
                    Vec::new()
                } else {
                    vec!["Ria starts fresh each launch".into()]
                },
                body: choice_list::<S>(
                    "onboarding-quit",
                    &choices(&QUIT_CHOICES),
                    Some(usize::from(!restore)),
                    |_, i| change(move |s| s.restore_session = i == 0),
                ),
            }
        }
        QuestionId::Windows => {
            let shared = values.share_tabs_across_windows;
            Page {
                id,
                title: "Two windows, same tabs?".into(),
                subtitle: "How windows share what's open.",
                tag: None,
                picked: if shared {
                    vec!["Windows share their tabs".into()]
                } else {
                    Vec::new()
                },
                body: choice_list::<S>(
                    "onboarding-windows",
                    &choices(&WINDOW_CHOICES),
                    Some(usize::from(shared)),
                    |_, i| change(move |s| s.share_tabs_across_windows = i == 1),
                ),
            }
        }
        QuestionId::TabsMore => {
            let peek = PEEK_WITH
                .iter()
                .position(|(m, _)| *m == values.peek_modifier)
                .unwrap_or(0);
            let peek_row = option_row::<S>(
                "onboarding-peek",
                "Peek a link with",
                peek,
                PEEK_WITH
                    .iter()
                    .map(|(_, title)| RowOption {
                        title: (*title).to_owned(),
                        image: None,
                    })
                    .collect(),
                |_, i| change(move |s| s.peek_modifier = PEEK_WITH[i].0),
            );
            Page {
                id,
                title: "A few more tab habits".into(),
                subtitle: "Small things Arc and Dia do differently.",
                tag: None,
                picked: Vec::new(),
                body: col()
                    .gap(space::M)
                    .child(habit::<S>(
                        "top-apps",
                        "Top Apps grow with the sidebar",
                        "Up to four across, as in Arc",
                        values.balanced_top_apps,
                        |s, on| s.balanced_top_apps = on,
                    ))
                    .child(peek_row)
                    .child(habit::<S>(
                        "undo-reopens",
                        "⌘Z reopens closed tabs",
                        "Outside text fields, as in Arc",
                        values.undo_reopens_closed_tab,
                        |s, on| s.undo_reopens_closed_tab = on,
                    ))
                    .child(habit::<S>(
                        "cmd-click-group",
                        "⌘-click on a link makes a tab group",
                        "Keeps related tabs together",
                        values.cmd_click_creates_tab_group,
                        |s, on| s.cmd_click_creates_tab_group = on,
                    )),
            }
        }
        _ => {
            let bar = values.new_tab_opens == SettingsNewTabOpens::CommandBar;
            Page {
                id: QuestionId::NewTab,
                title: "What does ⌘T open?".into(),
                subtitle: "What you see when you open a tab.",
                tag: None,
                picked: vec![
                    if bar {
                        "⌘T opens the command bar"
                    } else {
                        "⌘T opens the New Tab page"
                    }
                    .into(),
                ],
                body: choice_list::<S>(
                    "onboarding-newtab",
                    &choices(&NEW_TAB_CHOICES),
                    Some(usize::from(bar)),
                    |_, i| {
                        change(move |s| {
                            s.new_tab_opens = if i == 1 {
                                SettingsNewTabOpens::CommandBar
                            } else {
                                SettingsNewTabOpens::Page
                            }
                        })
                    },
                ),
            }
        }
    }
}
