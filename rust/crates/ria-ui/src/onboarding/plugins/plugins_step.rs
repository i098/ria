// Ported from ardia apps/browser/src/components/onboarding/PluginsStep.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginsStep`: the optional official plugins as check rows and status rows beside a small terminal, with the
//! install flow of `state/onboarding/pluginsStep.ts` and the onboarding request of the plugin consent sheet.
//!
//! Changes from Ardia:
//! - The data is placeholder data (captain order 2026-11-28: UI first, stores later). [`plugin_catalog`] stands for
//!   `useOfficialPlugins` of `state/plugins/hooks` with `offeredInOnboarding` and `pluginsCatalogueKnown` of
//!   `state/onboarding/pluginsOffer`; [`plugin_step`] stands for `usePluginsStep` of `state/onboarding/pluginsStep`;
//!   [`consent_request`] stands for `usePluginConsent` with `consentOwner` of `state/plugins/consentSurface`.
//! - The placeholder installs nothing: an install waits [`INSTALL_TIME`] and then succeeds, except the first install of
//!   the `failed` sample, which failed already. The linked command and its version are sample text.
//! - `OnboardingConsentSheet` is drawn by the onboarding overlay (`frame::overlay`); this step makes and answers the
//!   request that it shows.
//! - The product name in the copy and in the terminal is Ria.
//! - `RIA_ONBOARDING_PLUGINS` picks a sample: `unknown`, `empty`, `set`, `consent`, `working`, `failed` or
//!   `installed`; unset, the step offers the catalog. The `working` sample holds its install, so it stays on screen.
//! - Back leaves an install that runs; the placeholder settles it when the step shows again, where Ardia cancels it
//!   on unmount (`leavePluginsStep`). The consent sheet is modal, so Back cannot leave a request open.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use ria_state::onboarding::{OnboardingStep, PluginsStepPhase as Phase};
use rune::{Cx, El, col, el, row, text};

use crate::host::Host;
use crate::onboarding::frame::buttons::secondary_button;
use crate::onboarding::frame::choice_card::ChoiceCard;
use crate::onboarding::frame::option_card::{Control, OptionCard};
use crate::onboarding::frame::parts::{colors, tag};
use crate::onboarding::frame::step_layout::{StepActions, StepLayout};
use crate::onboarding::frame::with_flow;
use crate::plugins::consent::fixture::{
    ConsentLine, ConsentOwner, ConsentRequest, Listing, Manifest, PluginConsentFixture,
};
use crate::plugins::consent::with_consent;
use crate::ui::controls::{CheckLook, CheckSize, Checkbox, ClickModifiers};
use crate::ui::primitives::{IconTile, Text, TileSize, spinner, symbol};
use crate::ui::theme::{
    RadiusName, TypeSize, WeightName, font, radius, space, use_theme, with_mono,
};

/// How long the placeholder takes to install a plugin.
pub const INSTALL_TIME: Duration = Duration::from_millis(1600);
/// `SOON_OPACITY` (PluginsStep.tsx:145).
const SOON_OPACITY: f32 = 0.6;
/// `SPINNER` (PluginsStep.tsx:146).
const SPINNER: f32 = 16.0;
/// `WARNING` (PluginsStep.tsx:147).
const WARNING: f32 = 18.0;
/// `TERMINAL_WIDTH` and `DOT` (PluginsStep.tsx:118-119).
const TERMINAL_WIDTH: f32 = 320.0;
const DOT: f32 = 9.0;
/// The reason of the `failed` sample.
const SAMPLE_FAILURE: &str = "The download stopped: the connection to github.com was lost (error 28). Check your connection and try again.";

/// `OfficialPluginState` (official.ts:20), without `unsupported`, which `offeredInOnboarding` drops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginState {
    Available,
    Installed,
    ComingSoon,
}

/// `OfficialPlugin` (official.ts:21), without `update`, which the step does not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfficialPlugin {
    pub name: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub icon: &'static str,
    pub version: Option<&'static str>,
    pub state: PluginState,
}

/// The offered plugins and whether the plugin scan finished (`pluginsCatalogueKnown`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginCatalog {
    pub known: bool,
    pub plugins: Vec<OfficialPlugin>,
}

/// The sample of `RIA_ONBOARDING_PLUGINS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Offer,
    Unknown,
    Empty,
    Set,
    Consent,
    Working,
    Failed,
    Installed,
}

impl Sample {
    fn from_env() -> Sample {
        match std::env::var("RIA_ONBOARDING_PLUGINS").as_deref() {
            Ok("unknown") => Sample::Unknown,
            Ok("empty") => Sample::Empty,
            Ok("set") => Sample::Set,
            Ok("consent") => Sample::Consent,
            Ok("working") => Sample::Working,
            Ok("failed") => Sample::Failed,
            Ok("installed") => Sample::Installed,
            _ => Sample::Offer,
        }
    }
}

/// `official-plugins.json`: the command line plugin, preselected (`PRESELECTED_PLUGINS`).
const CLI: OfficialPlugin = OfficialPlugin {
    name: "cli",
    title: "Command Line",
    blurb: "Drive Ria from your terminal or an agent.",
    icon: "terminal.fill",
    version: Some("0.6.0"),
    state: PluginState::Available,
};
/// `official-plugins.json` `comingSoon`.
const AI: OfficialPlugin = OfficialPlugin {
    name: "ai",
    title: "AI",
    blurb: "Chat that can use your tabs, on your Claude plan.",
    icon: "sparkles",
    version: None,
    state: PluginState::ComingSoon,
};
const PRESELECTED: [&str; 1] = ["cli"];

/// The placeholder catalog of `sample`: unknown while scanning, empty (only a plugin that comes soon), set (the
/// command line is installed) or the command line on offer.
/// shortcut: sample data, read `state/plugins/hooks` and `state/onboarding/pluginsOffer` when those stores land.
pub fn plugin_catalog(sample: Sample) -> PluginCatalog {
    let cli = OfficialPlugin {
        state: if sample == Sample::Set {
            PluginState::Installed
        } else {
            PluginState::Available
        },
        ..CLI
    };
    PluginCatalog {
        known: sample != Sample::Unknown,
        plugins: if sample == Sample::Empty {
            vec![AI]
        } else {
            vec![cli, AI]
        },
    }
}

/// The programs the plugin linked on the PATH (`usePluginPrograms`): the sample command of an installed command line.
/// shortcut: sample data, read `state/plugins/hooks` when the plugin store lands.
fn linked_program(plugin: &OfficialPlugin) -> Option<&'static str> {
    (plugin.state == PluginState::Installed && plugin.name == CLI.name).then_some("ria")
}

/// What the step waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    /// The answer to the consent request of this ID.
    Consent(u64),
    /// The end of the install, or never for the `working` sample.
    Install(Option<Instant>),
}

/// `PluginsStepState` (pluginsStep.ts:12-20), and the install that runs.
#[derive(Clone, Debug)]
pub struct PluginStep {
    pub sample: Sample,
    pub picks: Vec<(&'static str, bool)>,
    pub phase: Phase,
    pub current: Option<&'static str>,
    pub failures: Vec<(&'static str, String)>,
    pub installed: Vec<&'static str>,
    session: u32,
    queue: Vec<&'static str>,
    wait: Option<Wait>,
    /// A new number for each install and request: the keys of the spinner and of the sheet.
    ticket: u64,
    /// The plugins the user approved in this step; the placeholder asks once for each.
    approved: Vec<&'static str>,
    /// The consent placeholder while onboarding borrows it for its request.
    lent: Option<PluginConsentFixture>,
}

impl PluginStep {
    /// `FRESH` (pluginsStep.ts:26), then the state of `sample`.
    fn new(session: u32, sample: Sample) -> PluginStep {
        let mut step = PluginStep {
            sample,
            picks: Vec::new(),
            phase: Phase::Offer,
            current: None,
            failures: Vec::new(),
            installed: Vec::new(),
            session,
            queue: Vec::new(),
            wait: None,
            ticket: 0,
            approved: Vec::new(),
            lent: None,
        };
        match sample {
            Sample::Consent => run(&mut step, vec![CLI.name]),
            Sample::Working => {
                step.approved.push(CLI.name);
                run(&mut step, vec![CLI.name]);
                step.wait = Some(Wait::Install(None));
            }
            Sample::Failed => {
                step.approved.push(CLI.name);
                step.failures.push((CLI.name, SAMPLE_FAILURE.to_owned()));
                step.phase = Phase::Failed;
            }
            Sample::Installed => {
                step.installed.push(CLI.name);
                step.phase = Phase::Installed;
            }
            _ => {}
        }
        step
    }

    /// The catalog after the installs of this step (the rescan of the store).
    fn catalog(&self) -> PluginCatalog {
        let mut catalog = plugin_catalog(self.sample);
        for p in &mut catalog.plugins {
            if self.installed.contains(&p.name) {
                p.state = PluginState::Installed;
            }
        }
        catalog
    }

    fn failure(&self, name: &str) -> Option<&str> {
        self.failures
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, r)| r.as_str())
    }

    /// Whether the sheet asks for the plugin that installs now (PluginsStep.tsx:26).
    fn asking(&self) -> bool {
        self.phase == Phase::Working
            && self.current.is_some()
            && matches!(self.wait, Some(Wait::Consent(_)))
    }
}

thread_local! {
    static STEP: RefCell<Option<PluginStep>> = const { RefCell::new(None) };
}

/// Runs `f` on the step of onboarding session `session`; a new session starts fresh (`resetPluginsStep`).
fn with_step<R>(session: u32, f: impl FnOnce(&mut PluginStep) -> R) -> R {
    STEP.with_borrow_mut(|s| {
        if s.as_ref().is_none_or(|s| s.session != session) {
            if let Some(old) = s.as_mut() {
                stop_installing(old);
            }
            *s = Some(PluginStep::new(session, Sample::from_env()));
        }
        f(s.as_mut().expect("the step was made above"))
    })
}

fn session() -> u32 {
    with_flow(|f| f.session())
}

/// The step state of this onboarding session.
pub fn plugin_step() -> PluginStep {
    with_step(session(), |s| s.clone())
}

/// The consent request that onboarding owns, if one is open.
pub fn consent_request() -> Option<ConsentRequest> {
    with_consent(|c| {
        (c.fixture.owner == ConsentOwner::Onboarding)
            .then(|| c.fixture.consent.clone())
            .flatten()
    })
}

/// `isPicked` (pluginsStep.ts:54).
fn is_picked(plugin: &OfficialPlugin, picks: &[(&str, bool)]) -> bool {
    plugin.state == PluginState::Available
        && picks
            .iter()
            .find(|(n, _)| *n == plugin.name)
            .map_or(PRESELECTED.contains(&plugin.name), |(_, on)| *on)
}

/// `pickedPlugins` (pluginsStep.ts:56).
fn picked_names(plugins: &[OfficialPlugin], picks: &[(&str, bool)]) -> Vec<&'static str> {
    plugins
        .iter()
        .filter(|p| is_picked(p, picks))
        .map(|p| p.name)
        .collect()
}

/// `primaryTitle` (pluginsStep.ts:60-64).
pub fn primary_title(
    plugins: &[OfficialPlugin],
    picks: &[(&str, bool)],
    phase: Phase,
) -> &'static str {
    match phase {
        Phase::Working => "Installing\u{2026}",
        Phase::Offer if !picked_names(plugins, picks).is_empty() => "Install",
        _ => "Continue",
    }
}

/// `togglePluginPick` (pluginsStep.ts:66-69).
fn toggle(step: &mut PluginStep, plugin: &OfficialPlugin) {
    if step.phase != Phase::Offer || plugin.state != PluginState::Available {
        return;
    }
    let on = !is_picked(plugin, &step.picks);
    step.picks.retain(|(n, _)| *n != plugin.name);
    step.picks.push((plugin.name, on));
}

/// `runInstall` (pluginsStep.ts:91-97): installs `names` one after the other.
fn run(step: &mut PluginStep, names: Vec<&'static str>) {
    step.queue = names;
    install_next(step);
}

/// One turn of `installEach` (pluginsStep.ts:77-89): the next plugin asks for approval once, then installs.
fn install_next(step: &mut PluginStep) {
    if step.queue.is_empty() {
        end(step, false);
        return;
    }
    let name = step.queue.remove(0);
    step.phase = Phase::Working;
    step.current = Some(name);
    step.failures.retain(|(n, _)| *n != name);
    step.ticket += 1;
    if step.approved.contains(&name) {
        step.wait = Some(Wait::Install(Some(Instant::now() + INSTALL_TIME)));
    } else {
        ask_consent(step);
    }
}

/// The phase after the run (pluginsStep.ts:95-96).
fn end(step: &mut PluginStep, cancelled: bool) {
    step.current = None;
    step.wait = None;
    step.queue.clear();
    step.phase = match (step.failures.is_empty(), cancelled) {
        (false, _) => Phase::Failed,
        (true, true) => Phase::Offer,
        (true, false) => Phase::Installed,
    };
}

/// `claimOnboardingConsent`: onboarding opens the request of the command line plugin.
/// shortcut: the consent placeholder holds one request for one plugin, so onboarding lends it (with the listing of the
/// command line) and gives it back when the request is answered; ask `state/plugins/consentSurface` when it lands.
fn ask_consent(step: &mut PluginStep) {
    let id = 100 + step.ticket;
    with_consent(|c| {
        step.lent.get_or_insert_with(|| c.fixture.clone());
        let f = &mut c.fixture;
        f.consent = None;
        f.approved = None;
        f.request(ConsentOwner::Onboarding);
        if let Some(request) = f.consent.as_mut() {
            request.id = id;
            f.listing = cli_listing(&request.hash);
        }
    });
    step.wait = Some(Wait::Consent(id));
}

/// The listing of the command line plugin that the sheet shows.
fn cli_listing(hash: &str) -> Listing {
    let line = |icon, text: &str| ConsentLine {
        icon,
        text: text.to_owned(),
    };
    Listing {
        hash: hash.to_owned(),
        official: true,
        manifest: Some(Manifest {
            title: CLI.title.to_owned(),
            description: CLI.blurb.to_owned(),
            icon: Some(CLI.icon),
            lines: vec![
                line("gearshape", "Adds a program to your PATH: ria"),
                line(
                    "hand.raised",
                    "Lets any program you run drive your tabs and pages, with your logins, while control is on in Settings \u{203a} Advanced",
                ),
            ],
            more: Vec::new(),
            control: true,
            password_manager: false,
        }),
    }
}

/// Gives the consent placeholder back; true when onboarding's request was approved.
fn give_back(step: &mut PluginStep) -> bool {
    with_consent(|c| {
        let approved = c.fixture.approved.is_some();
        if let Some(lent) = step.lent.take() {
            c.fixture = lent;
        }
        approved
    })
}

/// `stopInstalling` (pluginsStep.ts:33-37): drops the install and the request that onboarding owns.
fn stop_installing(step: &mut PluginStep) {
    if let Some(Wait::Consent(id)) = step.wait {
        with_consent(|c| c.fixture.dismiss_as(ConsentOwner::Onboarding, id));
    }
    if step.lent.is_some() {
        give_back(step);
    }
    step.wait = None;
}

/// Moves the step on: an answered request (`confirmPluginConsent`, `cancelPluginConsent`) and an install that is due.
fn settle(step: &mut PluginStep, now: Instant) {
    match step.wait {
        Some(Wait::Consent(id)) => {
            let open = with_consent(|c| {
                c.fixture.owner == ConsentOwner::Onboarding
                    && c.fixture.consent.as_ref().is_some_and(|r| r.id == id)
            });
            if open {
                return;
            }
            if give_back(step) {
                step.approved.extend(step.current);
                step.wait = Some(Wait::Install(Some(now + INSTALL_TIME)));
            } else {
                end(step, true);
            }
        }
        Some(Wait::Install(Some(due))) if due <= now => {
            let name = step.current.expect("an install has a plugin");
            step.installed.push(name);
            install_next(step);
        }
        _ => {}
    }
}

/// `installPickedPlugins` (pluginsStep.ts:99-108); true when the step is done.
fn install_picked(step: &mut PluginStep) -> bool {
    if step.phase != Phase::Offer {
        return false;
    }
    let names = picked_names(&step.catalog().plugins, &step.picks);
    if names.is_empty() {
        return true;
    }
    run(step, names);
    false
}

/// `installPluginAgain` (pluginsStep.ts:110-113).
fn install_again(step: &mut PluginStep, name: &'static str) {
    if step.phase == Phase::Failed {
        run(step, vec![name]);
    }
}

/// `finishPluginsStep` and `skipPluginsStep` (pluginsStep.ts:115-131): the step starts fresh and onboarding goes on
/// to `outro`, the step after `plugins` (`STEPS`, onboarding.ts:36).
fn leave(step: &mut PluginStep) {
    stop_installing(step);
    *step = PluginStep::new(step.session, step.sample);
    with_flow(|f| f.go_to(OnboardingStep::Outro));
}

/// `onContinue` (PluginsStep.tsx:49): `installPickedPlugins` on the offer, else `finishPluginsStep`.
fn continue_step(step: &mut PluginStep) {
    let done = match step.phase {
        Phase::Working => false,
        Phase::Offer => install_picked(step),
        Phase::Installed | Phase::Failed => true,
    };
    if done {
        leave(step);
    }
}

/// `pluginsStepHasSomething` (pluginsOffer.ts:9).
fn step_has_something(plugins: &[OfficialPlugin]) -> bool {
    plugins
        .iter()
        .any(|p| matches!(p.state, PluginState::Available | PluginState::Installed))
}

/// `PluginsStep` (PluginsStep.tsx:20-62).
pub fn view<S: Host>(_state: &S, cx: &mut Cx<S>) -> El {
    let session = session();
    let step = with_step(session, |s| {
        settle(s, Instant::now());
        s.clone()
    });
    let catalog = step.catalog();
    let plugins = &catalog.plugins;
    let asking = step.asking();
    let shown_phase = if asking { Phase::Offer } else { step.phase };
    let known = catalog.known;
    let nothing_to_do = known
        && step.phase == Phase::Offer
        && !plugins.iter().any(|p| p.state == PluginState::Available);
    // `pluginsStepShown` (pluginsOffer.ts:13).
    let pass = known && !step_has_something(plugins);
    let subject = plugins
        .iter()
        .find(|p| Some(p.name) == step.current)
        .or(plugins.first());

    let (title, subtitle) = if nothing_to_do {
        ("You're already set", "Nothing to install.")
    } else if step.phase == Phase::Installed {
        ("Installed", "Open a new terminal to use it.")
    } else {
        ("Want the extras?", "Official plugins. Optional.")
    };
    let mut actions = StepActions::<S>::new(move |_| with_step(session, continue_step));
    actions.continue_title = primary_title(plugins, &step.picks, shown_phase).to_owned();
    actions.disabled = step.phase == Phase::Working || !known;
    if step.phase != Phase::Installed && !nothing_to_do {
        actions.on_skip = Some(std::rc::Rc::new(move |_: &mut S| with_step(session, leave)));
    }
    let cards = plugins.iter().map(|p| plugin_card::<S>(&step, p, asking));
    let mut body = col().gap(space::M).children(cards);
    if pass {
        // `passEmptyPluginsStep` (pluginsStep.ts:138-143), once the step shows.
        body = body
            .key(format!("onboarding-plugins-pass-{session}"))
            .on_visible(move |_: &mut S, shown, _| {
                if shown {
                    with_step(session, leave);
                }
            });
    }
    let mut layout = StepLayout::new(title, body, actions.build(), terminal(subject));
    layout.subtitle = Some(subtitle.to_owned());
    layout.page_key = Some("plugins".to_owned());
    layout.build(cx)
}

/// `PluginCard` (PluginsStep.tsx:64-74): a check row while the plugin is on offer, else a status row.
fn plugin_card<S: Host>(step: &PluginStep, plugin: &OfficialPlugin, asking: bool) -> El {
    let session = step.session;
    let current = step.current == Some(plugin.name);
    if plugin.state == PluginState::Available && (step.phase == Phase::Offer || (asking && current))
    {
        let mut card = OptionCard::<S>::new(
            format!("onboarding-plugin-{}", plugin.name),
            plugin.title,
            Control::Check,
        );
        card.icon = Some(plugin.icon.to_owned());
        card.subtitle = Some(plugin.blurb.to_owned());
        card.subtitle_lines = 1;
        card.selected = is_picked(plugin, &step.picks);
        let plugin = *plugin;
        return card.build(move |_, _| with_step(session, |s| toggle(s, &plugin)));
    }
    let working = step.phase == Phase::Working && current;
    let view = official_view(plugin, step.failure(plugin.name), working);
    let spin = working.then(|| busy_spinner::<S>(step));
    let failed = view.failed;
    let again = (failed && step.phase == Phase::Failed).then(|| {
        let name = plugin.name;
        row().child(secondary_button::<S>(
            &format!("onboarding-plugin-again-{name}"),
            "Try Again",
            false,
            move |_| with_step(session, |s| install_again(s, name)),
        ))
    });
    status_card::<S>(plugin, view, spin).children(again)
}

/// The parts of `OfficialView` (officialView.ts:11-20) that the step reads.
struct OfficialView {
    /// `None` for the blurb, empty for no line (`status`, `note === "comingSoon"`).
    status: Option<String>,
    failed: bool,
    soon: bool,
    /// An installed plugin that neither fails nor installs (PluginsStep.tsx:73).
    done: bool,
}

/// `officialView` (officialView.ts:56-67) for the step: no download, update or program state.
fn official_view(plugin: &OfficialPlugin, failure: Option<&str>, working: bool) -> OfficialView {
    let soon = plugin.state == PluginState::ComingSoon;
    let installed = plugin.state == PluginState::Installed;
    let status = match (soon, failure, working) {
        (true, _, _) => Some(String::new()),
        (false, Some(reason), _) => Some(reason.to_owned()),
        (false, None, true) => Some("Installing\u{2026}".to_owned()),
        (false, None, false) if installed => Some("Installed".to_owned()),
        _ => None,
    };
    let failed = !soon && failure.is_some();
    OfficialView {
        status,
        failed,
        soon,
        done: installed && !failed && !working,
    }
}

/// `ActivitySpinner` (PluginsStep.tsx:94) of the install that runs; it wakes the view when the install is due.
fn busy_spinner<S: Host>(step: &PluginStep) -> El {
    let wait = match step.wait {
        Some(Wait::Install(Some(due))) => Some(due.saturating_duration_since(Instant::now())),
        _ => None,
    };
    spinner(SPINNER)
        .key(format!("onboarding-plugin-busy-{}", step.ticket))
        .on_visible(move |_: &mut S, shown, tx| {
            if let (true, Some(wait)) = (shown, wait) {
                tx.wake_after(wait);
            }
        })
}

/// `StatusCard` (PluginsStep.tsx:76-109).
fn status_card<S: Host>(plugin: &OfficialPlugin, view: OfficialView, spin: Option<El>) -> El {
    let OfficialView {
        status,
        failed,
        soon,
        done,
    } = view;
    let c = colors();
    let line = match status {
        Some(s) if s.is_empty() => None,
        status => {
            let t = Text::new(status.unwrap_or_else(|| plugin.blurb.to_owned()))
                .size(TypeSize::Small)
                .color(c.row_subtitle);
            Some(if failed {
                t.build().selectable(true)
            } else {
                t.lines(1).build()
            })
        }
    };
    let check = done.then(|| {
        el().inert().child(
            Checkbox::new(true)
                .look(CheckLook::Ring)
                .size(CheckSize::M)
                .build(&use_theme(), None::<fn(&mut S, bool, ClickModifiers)>),
        )
    });
    let warning = failed.then(|| {
        el().size(WARNING, WARNING).center().child(symbol(
            "exclamationmark.triangle",
            14.0,
            WeightName::Regular,
            c.title,
        ))
    });
    let head = row()
        .center_y()
        .gap(space::L)
        .child(
            IconTile::new(TileSize::M)
                .symbol(plugin.icon)
                .fill(c.icon_container)
                .glyph(c.title)
                .build(),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(space::XXS)
                .child(
                    Text::new(plugin.title)
                        .weight(WeightName::Medium)
                        .color(c.title)
                        .build(),
                )
                .children(line),
        )
        .children(soon.then(|| tag("Coming soon")))
        .children(spin)
        .children(check)
        .children(warning);
    ChoiceCard::new(radius(RadiusName::Panel))
        .raised(false)
        .build(col())
        .py(space::M)
        .px(space::L)
        .gap(space::M)
        .opacity(if soon { SOON_OPACITY } else { 1.0 })
        .child(head)
}

/// `Terminal` (PluginsStep.tsx:121-143): three dots over the linked command and its version, or the example.
fn terminal(plugin: Option<&OfficialPlugin>) -> El {
    let c = colors();
    let lines = match plugin.and_then(|p| linked_program(p).map(|cmd| (p, cmd))) {
        Some((p, cmd)) => vec![
            format!("$ {cmd} --version"),
            p.version
                .map_or_else(|| cmd.to_owned(), |v| format!("{cmd} {v}")),
            format!("$ {cmd} tabs"),
        ],
        None => vec!["$ ria tabs".to_owned()],
    };
    let r = radius(RadiusName::Panel);
    let dots = row()
        .gap(space::S)
        .px(space::L)
        .py(space::ML)
        .children((0..3).map(|_| el().size(DOT, DOT).radius(DOT / 2.0).fill(c.progress_track)));
    let text_lines = lines.into_iter().map(|line| {
        let color = if line.starts_with('$') {
            c.title
        } else {
            c.subtitle
        };
        text(line)
            .font(with_mono(font(TypeSize::Small)))
            .color(color)
    });
    col()
        .w(TERMINAL_WIDTH)
        .radius(r)
        .fill(c.card)
        .border(1.0, c.row_border)
        .clip_rounded(r)
        .child(dots)
        .child(el().w_full().h(1.0).fill(c.row_border))
        .child(
            col()
                .padding(space::L)
                .gap(space::S)
                .min_h(96.0)
                .children(text_lines),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(sample: Sample) -> PluginStep {
        with_consent(|c| {
            c.fixture = crate::plugins::consent::fixture::plugin_consent_fixture(false)
        });
        PluginStep::new(1, sample)
    }

    #[test]
    fn the_primary_title_follows_the_picks_and_the_phase() {
        let plugins = plugin_catalog(Sample::Offer).plugins;
        assert_eq!(primary_title(&plugins, &[], Phase::Offer), "Install");
        assert_eq!(
            primary_title(&plugins, &[("cli", false)], Phase::Offer),
            "Continue"
        );
        assert_eq!(
            primary_title(&plugins, &[], Phase::Working),
            "Installing\u{2026}"
        );
        assert_eq!(primary_title(&plugins, &[], Phase::Failed), "Continue");
    }

    #[test]
    fn an_approved_install_ends_installed_and_gives_the_consent_back() {
        let mut step = fresh(Sample::Offer);
        let before = with_consent(|c| c.fixture.clone());
        assert!(!install_picked(&mut step));
        assert!(step.asking());
        let id = consent_request().expect("onboarding asks").id;
        assert!(with_consent(|c| c
            .fixture
            .confirm_as(ConsentOwner::Onboarding, id)));
        let now = Instant::now();
        settle(&mut step, now);
        assert_eq!(step.phase, Phase::Working);
        assert_eq!(with_consent(|c| c.fixture.clone()), before);
        settle(&mut step, now + INSTALL_TIME);
        assert_eq!(
            (step.phase, step.installed.clone()),
            (Phase::Installed, vec!["cli"])
        );
        assert_eq!(step.catalog().plugins[0].state, PluginState::Installed);
    }

    #[test]
    fn a_cancelled_request_goes_back_to_the_offer() {
        let mut step = fresh(Sample::Consent);
        let id = consent_request().expect("the sample asks").id;
        assert!(with_consent(|c| c
            .fixture
            .dismiss_as(ConsentOwner::Onboarding, id)));
        settle(&mut step, Instant::now());
        assert_eq!((step.phase, step.current), (Phase::Offer, None));
        assert_eq!(consent_request(), None);
    }

    #[test]
    fn a_failed_install_tries_again_without_asking() {
        let mut step = fresh(Sample::Failed);
        assert_eq!(step.failure("cli"), Some(SAMPLE_FAILURE));
        install_again(&mut step, "cli");
        assert!(!step.asking() && step.failure("cli").is_none());
        settle(&mut step, Instant::now() + INSTALL_TIME);
        assert_eq!(step.phase, Phase::Installed);
    }
}
