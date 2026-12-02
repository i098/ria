// Ported from ardia apps/browser/src/components/onboarding/LookStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `LookStep`: the six look questions (colour, appearance, style, frame, site colour, finishing touches), each a
//! `Page` with a live mock window or the style preview, Continue and Skip.
//!
//! Changes from Ardia:
//! - The onboarding draft, its picked lines and the chosen app icon are a placeholder (captain order 2026-11-28: UI
//!   first, stores later): [`LookDraft`] is what this module reads from `state/settings`, `state/onboarding` and
//!   `state/app/appSettings`, and [`LookSeed`] is its one implementation until a store slice calls [`set_draft`].
//!   As the layout step's `SettingsDraft`, one `settings` getter and one `change` patch setter cover every key.
//! - The theme colour is a placeholder: [`ThemeSwatches`] is what this module reads from `state/profiles` and
//!   `previewColor` / `previewTheme`, and [`SwatchSeed`] reads and writes window `w-1` of the settings theme
//!   placeholder until a store slice calls [`set_swatches`].
//! - `previewLive` changes the real window in Ardia. Until `state/settings` lands the mock window is the live
//!   preview: it reads the draft on each frame, so each pick shows at once, and it crossfades light and dark.
//! - `MockPanel` and `StylePanel` of the frame draw the sample profile until `state/profiles` lands. This step draws
//!   both for the profile of the onboarding window, so the preview follows the picked colour (`useAccent`).
//! - `liquidGlass` is true: Ria targets macOS 26, so the style question is always asked.
//! - `noteOnboardingStyle` (telemetry) is not ported. `RIA_OPEN=onboarding-look` opens the card at this step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ria_state::kernel::Number;
use ria_state::onboarding::OnboardingStep;
use ria_state::settings::{
    Settings, SettingsAppearance, SettingsBookmarksBar, SettingsInterfaceStyle,
};
use ria_state::shared::platform_terms::PLATFORM_TERMS;
use ria_state::shared::profile_look::{PresetLookFields, ProfileColor, ProfileTheme, theme_accent};
use ria_state::shared::window_layout::{PAGE_FRAME, PageFrameSettings, page_frame_inset};
use rune::{Color, Cx, El, Tx, col, el, row};

use crate::host::Host;
use crate::onboarding::frame::choice_list::{ChoiceOption, choice_list, mock_focus};
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::{RowOption, card, close, option_row};
use crate::onboarding::frame::screen::{MOCK_SIZE, hovered_style, screen_settings};
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::onboarding::preview_window::exports::{
    MockProfile, MockWindow, PreviewId, mock_window, sample_mock_profile, style_preview,
};
use crate::route::Route;
use crate::settings::appearance::placeholder::{choose_app_icon, placeholder_app_icons};
use crate::settings::theme::placeholder::{
    placeholder_presets, preset, theme_source, update_theme_source,
};
use crate::settings::theme::theme_controls::hex_color;
use crate::settings::theme::{Slider, ThemePicker};
use crate::ui::primitives::Text;
use crate::ui::theme::look::{RadiusName, TypeSize, radius};
use crate::ui::theme::space;

/// The questions of the `look` step (`questionList.ts:42-49`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionId {
    Color,
    Appearance,
    Style,
    Frame,
    SiteColor,
    LookMore,
}

pub const LOOK: [QuestionId; 6] = [
    QuestionId::Color,
    QuestionId::Appearance,
    QuestionId::Style,
    QuestionId::Frame,
    QuestionId::SiteColor,
    QuestionId::LookMore,
];

/// `useQuestion("look")` (LayoutSteps.tsx:54-58): the question on screen; a missing one draws the first page.
fn question(sub: usize) -> QuestionId {
    LOOK.get(sub).copied().unwrap_or(LOOK[0])
}

/// Copies the settings keys of `id` (`Question.keys`) from `from` to `to`.
pub fn copy_keys(id: QuestionId, from: &Settings, to: &mut Settings) {
    match id {
        QuestionId::Color => {}
        QuestionId::Appearance => to.appearance = from.appearance,
        QuestionId::Style => {
            to.interface_style = from.interface_style;
            to.glass_tint_with_theme = from.glass_tint_with_theme;
            to.glass_tint_amount = from.glass_tint_amount;
        }
        QuestionId::Frame => {
            to.page_frame = from.page_frame;
            to.borderless_mode = from.borderless_mode;
        }
        QuestionId::SiteColor => to.extend_website_color = from.extend_website_color,
        QuestionId::LookMore => {
            to.hide_toolbar_while_scrolling = from.hide_toolbar_while_scrolling;
            to.bookmarks_bar = from.bookmarks_bar;
        }
    }
}

/// The onboarding draft of the look keys, its picked lines and the chosen app icon, as this module reads them from
/// `state/settings/settings.ts`, `state/onboarding/onboarding.ts` and `state/app/appSettings.ts`.
pub trait LookDraft {
    /// The saved settings with the draft over them (`useScreen(LOOK_KEYS).values`).
    fn settings(&self) -> &Settings;
    /// Changes the draft (`change(patch, true)`).
    fn change(&mut self, patch: &dyn Fn(&mut Settings));
    /// Drops the draft of `ids` (`skipStep`'s `revertLive` and draft delete).
    fn revert(&mut self, ids: &[QuestionId]);
    /// Saves the draft of `id` and records its picked lines for the outro (`confirmAnswer`).
    fn confirm(&mut self, id: QuestionId, picked: Vec<String>);
    /// The picked lines of each answered question, in answer order (`picked`).
    fn picked(&self) -> Vec<(QuestionId, Vec<String>)>;
    /// The app icon picked in this run (`extras.appIcon`).
    fn app_icon(&self) -> Option<&'static str>;
    /// Picks an app icon for this run (`setOnboardingExtras({ appIcon })`).
    fn set_app_icon(&mut self, id: &'static str);
}

/// The placeholder draft: the seed of issue 308 over the sample settings of the mock window.
pub struct LookSeed {
    saved: Settings,
    draft: Settings,
    picked: Vec<(QuestionId, Vec<String>)>,
    app_icon: Option<&'static str>,
}

impl Default for LookSeed {
    fn default() -> LookSeed {
        let saved = screen_settings(|s| {
            s.appearance = SettingsAppearance::Auto;
            s.interface_style = SettingsInterfaceStyle::Glass;
            s.glass_tint_with_theme = false;
            s.page_frame = Number(PAGE_FRAME.default);
            s.borderless_mode = false;
            s.extend_website_color = true;
            s.hide_toolbar_while_scrolling = false;
            s.bookmarks_bar = SettingsBookmarksBar::NewTab;
        });
        LookSeed {
            draft: saved.clone(),
            saved,
            picked: Vec::new(),
            app_icon: None,
        }
    }
}

impl LookDraft for LookSeed {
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
    fn app_icon(&self) -> Option<&'static str> {
        self.app_icon
    }
    fn set_app_icon(&mut self, id: &'static str) {
        self.app_icon = Some(id);
    }
}

/// The theme colour of the onboarding window's profile, as this module reads it from `state/profiles` and writes
/// it through `previewColor` and `previewTheme` (`state/onboarding/onboarding.ts:183-200`).
pub trait ThemeSwatches {
    /// The preset colours and their names, in swatch order (`PROFILE_COLORS`).
    fn presets(&self) -> Vec<(ProfileColor, String)>;
    /// The profile's colour (`p?.color`).
    fn current(&self) -> Option<ProfileColor>;
    /// The profile's edited theme (`p?.theme`).
    fn theme(&self) -> Option<ProfileTheme>;
    /// Whether the profile has an edited theme (`!!p?.theme`).
    fn edited(&self) -> bool {
        self.theme().is_some()
    }
    /// `previewColor`.
    fn preview_color(&mut self, color: ProfileColor);
    /// `previewTheme`.
    fn preview_theme(&mut self, theme: Option<ProfileTheme>);
    /// Puts back the colour and theme the step started with (`revertLive(["color", "looks"])`).
    fn revert(&mut self);
}

/// The window the placeholder swatches read: `w-1` of the settings theme placeholder.
const SWATCH_WINDOW: &str = "w-1";

/// The placeholder swatches: the profile of window `w-1` in the settings theme placeholder.
#[derive(Default)]
pub struct SwatchSeed {
    /// The profile's look before the first preview.
    baseline: Option<PresetLookFields>,
}

impl SwatchSeed {
    fn profile_id() -> Option<String> {
        theme_source(|s| s.window(SWATCH_WINDOW)).map(|(id, _)| id)
    }
    fn fields() -> Option<PresetLookFields> {
        let id = SwatchSeed::profile_id()?;
        theme_source(|s| s.profile(&id))
    }
    /// `recordLookBaseline`: keeps the look from before the first preview.
    fn record(&mut self) {
        if self.baseline.is_none() {
            self.baseline = SwatchSeed::fields();
        }
    }
}

impl ThemeSwatches for SwatchSeed {
    fn presets(&self) -> Vec<(ProfileColor, String)> {
        placeholder_presets()
            .into_iter()
            .map(|p| (p.color, p.name.to_owned()))
            .collect()
    }
    fn current(&self) -> Option<ProfileColor> {
        SwatchSeed::fields().map(|f| f.color)
    }
    fn theme(&self) -> Option<ProfileTheme> {
        SwatchSeed::fields().and_then(|f| f.theme)
    }
    fn preview_color(&mut self, color: ProfileColor) {
        self.record();
        if let Some(id) = SwatchSeed::profile_id() {
            update_theme_source(|s| s.choose_preset(&id, color));
        }
    }
    fn preview_theme(&mut self, theme: Option<ProfileTheme>) {
        self.record();
        if let Some(id) = SwatchSeed::profile_id() {
            update_theme_source(|s| s.set_theme(&id, theme));
        }
    }
    fn revert(&mut self) {
        let (Some(base), Some(id)) = (self.baseline.take(), SwatchSeed::profile_id()) else {
            return;
        };
        update_theme_source(|s| {
            s.choose_preset(&id, base.color);
            s.set_theme(&id, base.theme);
        });
    }
}

thread_local! {
    static DRAFT: RefCell<Box<dyn LookDraft>> = RefCell::new(Box::new(LookSeed::default()));
    static SWATCHES: RefCell<Box<dyn ThemeSwatches>> = RefCell::new(Box::new(SwatchSeed::default()));
    /// Set while this module draws the overlay card for its own route, so the card's call back draws the step.
    static IN_CARD: Cell<bool> = const { Cell::new(false) };
    /// Whether the route has moved the flow to its step once.
    static OPENED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` on the draft of this thread.
pub fn with_draft<R>(f: impl FnOnce(&mut dyn LookDraft) -> R) -> R {
    DRAFT.with_borrow_mut(|d| f(d.as_mut()))
}

/// Replaces the draft: the store slices of `state/settings` and `state/onboarding` call it.
pub fn set_draft(draft: Box<dyn LookDraft>) {
    DRAFT.with_borrow_mut(|d| *d = draft);
}

/// Runs `f` on the swatches of this thread.
pub fn with_swatches<R>(f: impl FnOnce(&mut dyn ThemeSwatches) -> R) -> R {
    SWATCHES.with_borrow_mut(|s| f(s.as_mut()))
}

/// Replaces the swatches: the store slice of `state/profiles` calls it.
pub fn set_swatches(swatches: Box<dyn ThemeSwatches>) {
    SWATCHES.with_borrow_mut(|s| *s = swatches);
}

/// `change(patch, true)` (LayoutSteps.tsx:60-63).
fn change(patch: impl Fn(&mut Settings)) {
    with_draft(|d| d.change(&patch));
}

/// `APPEARANCE_LABEL` (LookStep.tsx:42).
fn appearance_label(a: SettingsAppearance) -> &'static str {
    match a {
        SettingsAppearance::Auto => "automatic",
        SettingsAppearance::Light => "always light",
        SettingsAppearance::Dark => "always dark",
    }
}

/// The tint amount a slider value saves: rounded to two decimals (LookStep.tsx:104).
pub fn tint_amount(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The picked lines of the style question (LookStep.tsx:89).
pub fn style_picked(style: SettingsInterfaceStyle, tinted: bool, amount: f64) -> Vec<String> {
    if style == SettingsInterfaceStyle::Classic {
        vec!["Classic style".to_owned()]
    } else if tinted {
        vec![format!("Glass tinted {} %", (amount * 100.0).round())]
    } else {
        Vec::new()
    }
}

/// The frame a Thickness slider value saves: the nearest whole point up to `PAGE_FRAME.max` (LookStep.tsx:126).
pub fn frame_from_slider(v: f64) -> f64 {
    (v * PAGE_FRAME.max).round()
}

/// `framePicked` (LookStep.tsx:49).
pub fn frame_picked(frame: f64) -> Vec<String> {
    if frame == PAGE_FRAME.default {
        Vec::new()
    } else if frame == 0.0 {
        vec!["Edge-to-edge page".to_owned()]
    } else {
        vec![format!("Page frame {frame} pt")]
    }
}

/// The picked line of the colour question (LookStep.tsx:184).
pub fn color_picked(name: Option<&str>, edited: bool) -> Vec<String> {
    match name {
        Some(n) if edited => vec![format!("{n} theme, edited")],
        Some(n) => vec![format!("{n} theme")],
        None => Vec::new(),
    }
}

/// `useAccent` (Screen.tsx:25-28): the accent of the profile of the onboarding window. An edited theme gives its
/// own accent; else the swatch of the colour, and plum without a colour.
pub fn accent(theme: Option<&ProfileTheme>, color: Option<ProfileColor>) -> Color {
    theme.map_or_else(
        || preset(color.unwrap_or(ProfileColor::Plum)).swatch,
        |t| hex_color(&theme_accent(&t.look)),
    )
}

/// `windowCornerRadius()` of the style preview, as the frame's screen module takes it.
const CORNER: f32 = 16.0;

/// The look step: the step inside the onboarding card, or for `Route::OnboardingLook` the card itself, opened at
/// this step.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    if state.ui().overlays.contains(&Route::Onboarding) || IN_CARD.get() {
        return step_view(cx);
    }
    if !OPENED.replace(true) {
        with_flow(|f| f.go_to(OnboardingStep::Look));
    }
    IN_CARD.set(true);
    let built = crate::onboarding::frame::view(state, cx);
    IN_CARD.set(false);
    built
}

/// `Page`'s props (LayoutSteps.tsx:16-36).
struct Page {
    id: QuestionId,
    title: &'static str,
    subtitle: &'static str,
    picked: Vec<String>,
    body: El,
    /// The style question draws the style preview, the rest the mock window (LookStep.tsx:60, :90).
    style_preview: bool,
}

/// `LookStep` (LookStep.tsx:51-188).
fn step_view<S: Host>(cx: &mut Cx<S>) -> El {
    let sub = with_flow(|f| f.sub());
    let values = with_draft(|d| d.settings().clone());
    let mock = screen_settings(|s| {
        for id in LOOK {
            copy_keys(id, &values, s);
        }
    });
    let id = question(sub);
    let page = match id {
        QuestionId::Color => color_page::<S>(),
        QuestionId::Appearance => appearance_page::<S>(&values),
        QuestionId::Style => style_page::<S>(&values),
        QuestionId::Frame => frame_page::<S>(&values),
        QuestionId::SiteColor => site_color_page::<S>(&values),
        QuestionId::LookMore => look_more_page::<S>(&values),
    };
    let (color, theme) = with_swatches(|w| (w.current(), w.theme()));
    let profile = MockProfile {
        accent: accent(theme.as_ref(), color),
        theme,
        system_dark: sample_mock_profile().system_dark,
    };
    let focus = mock_focus();
    let preview = if page.style_preview {
        style_preview(
            &mock,
            profile.accent,
            None,
            hovered_style(focus),
            profile.system_dark,
            CORNER,
        )
    } else {
        // `MockPanel` without an overlay (Screen.tsx:34-57).
        el().center()
            .child(el().size(MOCK_SIZE.0, MOCK_SIZE.1).child(mock_window(
                cx,
                MockWindow {
                    key: "onboarding-look-mock",
                    settings: &mock,
                    profile: &profile,
                    focus,
                },
            )))
    };
    build_page(cx, page, preview)
}

/// `Page` (LayoutSteps.tsx:16-52): Continue saves the answer and its picked lines; Skip drops the rest of the step.
fn build_page<S: Host>(cx: &mut Cx<S>, page: Page, preview: El) -> El {
    let Page {
        id,
        title,
        subtitle,
        picked,
        body,
        ..
    } = page;
    let mut actions = StepActions::<S>::new(move |s: &mut S| {
        if id == QuestionId::LookMore {
            apply_app_icon();
        }
        with_draft(|d| d.confirm(id, picked.clone()));
        if !with_flow(|f| f.next()) {
            close(s);
        }
    });
    actions.on_skip = Some(Rc::new(skip_step::<S>));
    let mut layout = StepLayout::new(title, body, actions.build(), preview);
    layout.subtitle = Some(subtitle.to_owned());
    layout.page_key = Some(format!("onboarding-{id:?}"));
    layout.build(cx)
}

/// `onConfirm` of "A few finishing touches" (LookStep.tsx:158-160): the picked icon applies only now.
fn apply_app_icon() {
    let current = placeholder_app_icons().current;
    if let Some(icon) = with_draft(|d| d.app_icon())
        && Some(icon) != current
    {
        choose_app_icon(icon);
    }
}

/// `skipStep` (`onboarding.ts:231-245`): drops the draft of this and the later questions of the step, and the
/// previewed colour while the colour question is among them.
fn skip_step<S: Host>(s: &mut S) {
    let sub = with_flow(|f| f.sub());
    let rest = LOOK.get(sub..).unwrap_or_default();
    with_draft(|d| d.revert(rest));
    if rest.contains(&QuestionId::Color) {
        with_swatches(|w| w.revert());
    }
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

/// `SITE_COLOR_CHOICES` (LookStep.tsx:29-32): on first.
const SITE_COLOR_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::SitecolorOn,
        "Take on the site's color",
        "The tab bar blends into the page",
    ),
    (
        PreviewId::SitecolorOff,
        "Keep my theme color",
        "The same color on every site",
    ),
];
/// `STYLE_CHOICES` (LookStep.tsx:33-36).
const STYLE_CHOICES: [(PreviewId, &str, &str); 2] = [
    (
        PreviewId::StyleGlass,
        "Liquid Glass",
        "Buttons and panels catch the light, as in Tahoe",
    ),
    (
        PreviewId::StyleClassic,
        "Classic",
        "Flat and quiet, as in Dia",
    ),
];
/// `BOOKMARKS_BAR` (LookStep.tsx:37-41).
const BOOKMARKS_BAR: [(SettingsBookmarksBar, &str); 3] = [
    (SettingsBookmarksBar::Always, "Always"),
    (SettingsBookmarksBar::NewTab, "New Tab"),
    (SettingsBookmarksBar::Never, "Never"),
];
/// `FRAME_CHOICES` (LookStep.tsx:43-47).
const FRAME_CHOICES: [(f64, &str, &str); 3] = [
    (
        PAGE_FRAME.default,
        "Framed",
        "Rounded corners with a little room around the page",
    ),
    (4.0, "Thin", "A slim frame and softer corners"),
    (
        0.0,
        "Edge to edge",
        "No frame: the page meets the window and the sidebar",
    ),
];
/// `FRAME_VALUE_WIDTH` (LookStep.tsx:48).
const FRAME_VALUE_WIDTH: f32 = 40.0;
/// The side of an app icon chip's preview.
const APP_ICON_PREVIEW: f32 = 20.0;

/// The "Pick a color" page (LookStep.tsx:182-187): the swatches at 32 points over the theme editor.
fn color_page<S: Host>() -> Page {
    let (name, edited) = with_swatches(|w| {
        let current = w.current();
        let name = w
            .presets()
            .into_iter()
            .find(|(c, _)| Some(*c) == current)
            .map(|(_, n)| n);
        (name, w.edited())
    });
    let picker = ThemePicker::<S>::new(SWATCH_WINDOW)
        .size(32.0)
        .gap(space::XS)
        .on_preset(|_, c| with_swatches(|w| w.preview_color(c)))
        .on_theme(|_, t| with_swatches(|w| w.preview_theme(t)))
        .build();
    Page {
        id: QuestionId::Color,
        title: "Pick a color",
        subtitle: "It tints the sidebar and the window.",
        picked: color_picked(name.as_deref(), edited),
        body: el().children(picker),
        style_preview: false,
    }
}

/// The "Light or dark?" page (LookStep.tsx:69-81).
fn appearance_page<S: Host>(values: &Settings) -> Page {
    let options = vec![
        ChoiceOption {
            preview: PreviewId::AppearanceAuto,
            title: "Automatic".to_owned(),
            subtitle: format!(
                "Light by day, dark by night, like your {}",
                PLATFORM_TERMS.computer
            ),
        },
        ChoiceOption {
            preview: PreviewId::AppearanceLight,
            title: "Light".to_owned(),
            subtitle: "Always light".to_owned(),
        },
        ChoiceOption {
            preview: PreviewId::AppearanceDark,
            title: "Dark".to_owned(),
            subtitle: "Always dark".to_owned(),
        },
    ];
    const MODES: [SettingsAppearance; 3] = [
        SettingsAppearance::Auto,
        SettingsAppearance::Light,
        SettingsAppearance::Dark,
    ];
    let value = MODES.iter().position(|m| *m == values.appearance);
    Page {
        id: QuestionId::Appearance,
        title: "Light or dark?",
        subtitle: "Incognito windows are always dark.",
        picked: vec![format!(
            "Appearance {}",
            appearance_label(values.appearance)
        )],
        body: choice_list::<S>("onboarding-appearance", &options, value, |_, i| {
            change(move |s| s.appearance = MODES[i])
        }),
        style_preview: false,
    }
}

/// The "Glass or classic?" page (LookStep.tsx:82-109): glass reveals the tint check and, when it is on, the slider.
fn style_page<S: Host>(values: &Settings) -> Page {
    let glass = values.interface_style == SettingsInterfaceStyle::Glass;
    let tinted = values.glass_tint_with_theme;
    let amount = values.glass_tint_amount.0;
    let list = choice_list::<S>(
        "onboarding-style",
        &choices(&STYLE_CHOICES),
        Some(usize::from(!glass)),
        |_, i| {
            change(move |s| {
                s.interface_style = if i == 1 {
                    SettingsInterfaceStyle::Classic
                } else {
                    SettingsInterfaceStyle::Glass
                }
            })
        },
    );
    let tint = glass.then(|| {
        let compact = card().compact();
        let mut check = OptionCard::<S>::new(
            "onboarding-glass-tint",
            "Tint the glass with your color",
            Control::Check,
        );
        check.subtitle =
            (!compact).then(|| "Buttons and fields take on your theme color".to_owned());
        check.selected = tinted;
        let check =
            check.build(move |_: &mut S, _: &mut Tx| change(|s| s.glass_tint_with_theme = !tinted));
        let slider = tinted.then(|| {
            Slider::<S>::new("Tint amount", amount, |_, v, _| {
                change(move |s| s.glass_tint_amount = Number(tint_amount(v)))
            })
            .stacked(true)
            .build()
        });
        col()
            .gap(if compact { space::M } else { space::ML })
            .child(check)
            .children(slider)
    });
    Page {
        id: QuestionId::Style,
        title: "Glass or classic?",
        subtitle: "Change it any time in Settings › Appearance.",
        picked: style_picked(values.interface_style, tinted, amount),
        body: col().gap(space::M).child(list).children(tint),
        style_preview: true,
    }
}

/// The "How much frame?" page (LookStep.tsx:110-135): any change clears borderless mode.
fn frame_page<S: Host>(values: &Settings) -> Page {
    let frame = page_frame_inset(&PageFrameSettings {
        page_frame: values.page_frame.0,
        borderless_mode: values.borderless_mode,
    });
    let set = |frame: f64| {
        change(move |s| {
            s.page_frame = Number(frame);
            s.borderless_mode = false;
        })
    };
    let cards = FRAME_CHOICES.iter().map(|(value, title, subtitle)| {
        let value = *value;
        let mut option =
            OptionCard::<S>::new(format!("onboarding-frame-{value}"), *title, Control::Radio);
        option.subtitle = Some((*subtitle).to_owned());
        option.selected = frame == value;
        option.build(move |_: &mut S, _: &mut Tx| set(value))
    });
    let readout = row().w(FRAME_VALUE_WIDTH).justify_end().child(
        Text::new(format!("{frame} pt"))
            .size(TypeSize::Small)
            .tone(|roles| roles.text_secondary)
            .build(),
    );
    let slider = Slider::<S>::new("Thickness", frame / PAGE_FRAME.max, move |_, v, _| {
        set(frame_from_slider(v))
    })
    .stacked(true)
    .child(readout)
    .build();
    Page {
        id: QuestionId::Frame,
        title: "How much frame?",
        subtitle: "The room between the page and the window. Change it any time in Settings › Appearance.",
        picked: frame_picked(frame),
        body: col()
            .gap(space::ML)
            .children(cards)
            .child(slider.mt(space::M)),
        style_preview: false,
    }
}

/// The "Let sites tint the tab bar?" page (LookStep.tsx:136-148).
fn site_color_page<S: Host>(values: &Settings) -> Page {
    Page {
        id: QuestionId::SiteColor,
        title: "Let sites tint the tab bar?",
        subtitle: "Many sites have a color of their own.",
        picked: Vec::new(),
        body: choice_list::<S>(
            "onboarding-sitecolor",
            &choices(&SITE_COLOR_CHOICES),
            Some(usize::from(!values.extend_website_color)),
            |_, i| change(move |s| s.extend_website_color = i == 0),
        ),
        style_preview: false,
    }
}

/// The "A few finishing touches" page (LookStep.tsx:149-181).
fn look_more_page<S: Host>(values: &Settings) -> Page {
    let icons = placeholder_app_icons();
    let icon_row = (icons.icons.len() > 1).then(|| {
        let picked = with_draft(|d| d.app_icon())
            .or(icons.current)
            .unwrap_or(icons.icons[0].id);
        let value = icons.icons.iter().position(|i| i.id == picked).unwrap_or(0);
        let ids: Vec<&'static str> = icons.icons.iter().map(|i| i.id).collect();
        option_row::<S>(
            "onboarding-app-icon",
            "App icon",
            value,
            icons
                .icons
                .iter()
                .map(|i| RowOption {
                    title: i.name.to_owned(),
                    image: i.preview.map(|color| {
                        el().size(APP_ICON_PREVIEW, APP_ICON_PREVIEW)
                            .radius(radius(RadiusName::Panel))
                            .fill(color)
                    }),
                })
                .collect(),
            move |_, i| {
                let id = ids[i];
                with_draft(|d| d.set_app_icon(id))
            },
        )
    });
    let hide = values.hide_toolbar_while_scrolling;
    let mut hide_card = OptionCard::<S>::new(
        "onboarding-hide-toolbar",
        "Hide toolbar while scrolling",
        Control::Check,
    );
    hide_card.subtitle = Some("Scroll up to bring it back".to_owned());
    hide_card.selected = hide;
    let hide_card = hide_card
        .build(move |_: &mut S, _: &mut Tx| change(|s| s.hide_toolbar_while_scrolling = !hide));
    let bar = BOOKMARKS_BAR
        .iter()
        .position(|(b, _)| *b == values.bookmarks_bar)
        .unwrap_or(0);
    let bar_row = option_row::<S>(
        "onboarding-bookmarks-bar",
        "Bookmarks bar",
        bar,
        BOOKMARKS_BAR
            .iter()
            .map(|(_, title)| RowOption {
                title: (*title).to_owned(),
                image: None,
            })
            .collect(),
        |_, i| change(move |s| s.bookmarks_bar = BOOKMARKS_BAR[i].0),
    );
    Page {
        id: QuestionId::LookMore,
        title: "A few finishing touches",
        subtitle: "All of these live in Settings too.",
        picked: Vec::new(),
        body: col()
            .gap(space::M)
            .children(icon_row)
            .child(hide_card)
            .child(bar_row),
        style_preview: false,
    }
}
