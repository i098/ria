// Ported from ardia apps/browser/src/state/site/permissions.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder data of the page prompts and the device chooser (captain order 2026-11-28: UI first, stores
//! later).
//!
//! `state/site/prompts`, `state/site/permissions`, `state/site/deviceChoosers`, `state/site/autofill`,
//! `state/site/verificationCodes`, `state/engines/actions` and `state/tabs/pageState` replace
//! [`site_prompts_fixture`] when their stores land. Every request is synthetic: no real password, card, external
//! app or device. State changes and action results stay in this struct; [`SitePrompts::results`] logs each answer.

use std::cell::RefCell;

use ria_state::shared::url::origin_for_security_display;
use rune::Color;

thread_local! {
    /// The placeholder provider: the one fixture tab, changed in place by the prompt actions.
    static PROMPTS: RefCell<SitePrompts> =
        RefCell::new(launch_fixture(std::env::var("RIA_PROMPT_SCENE").ok().as_deref()));
}

/// Read or change the placeholder provider.
pub fn with<R>(f: impl FnOnce(&mut SitePrompts) -> R) -> R {
    PROMPTS.with(|p| f(&mut p.borrow_mut()))
}

/// A permission request of a page (`PermissionRequest`, `pageState.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermissionRequest {
    pub id: u32,
    pub origin: String,
    /// `PermissionKind` names, such as `camera`.
    pub permissions: Vec<&'static str>,
}

/// A blocked pop-up (`BlockedPopup`, `pageState.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedPopup {
    pub id: u32,
    pub origin: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordState {
    Save,
    Update,
}

/// A password save or update offer (`PasswordPrompt`, `pageState.ts`). `password_length` is a synthetic length:
/// the fixture keeps no password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordPrompt {
    pub origin: String,
    pub username: String,
    pub usernames: Vec<String>,
    pub federation: Option<String>,
    pub password_length: usize,
    pub state: PasswordState,
}

impl PasswordPrompt {
    /// The key of `usePromptInputGuard` and of the popover (`Prompts.tsx:156`, `:167`).
    pub fn key(&self) -> String {
        let state = match self.state {
            PasswordState::Save => "save",
            PasswordState::Update => "update",
        };
        format!("{}|{}|{state}", self.origin, self.username)
    }
}

/// `PasswordPromptAnswer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordAnswer {
    Never,
    Dismiss,
    Nope,
    Save,
    Update,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutofillKind {
    SaveCard,
    SaveAddress,
    UpdateAddress,
}

/// One changed address value of an update (`changes`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressChange {
    pub from: Option<String>,
    pub to: Option<String>,
}

/// A card or address save or update offer (`AutofillPrompt`, `pageState.ts`), with summary text only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutofillPrompt {
    pub id: u32,
    pub kind: AutofillKind,
    pub title: String,
    pub message: String,
    pub lines: Vec<String>,
    pub changes: Vec<AddressChange>,
    pub new_label: Option<String>,
    pub old_label: Option<String>,
    pub footer: Option<String>,
    pub decline: String,
    pub accept: String,
}

/// `AutofillPromptAnswer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutofillAnswer {
    Accept,
    Decline,
    Dismiss,
}

/// A verification code setup offer (`verificationCode`, `pageState.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationOffer {
    pub token: String,
    pub app: String,
    pub host: String,
}

/// A request to open an external app (`ExternalAppRequest`, `pageState.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExternalAppRequest {
    pub id: u32,
    /// shortcut: a synthetic app icon, drawn as a 32 point tile of this colour in place of the image data URL;
    /// upgrade to the image when `state/site/prompts` lands.
    pub icon: Option<Color>,
    pub title: String,
    pub message: String,
    pub remember: Option<String>,
}

/// An offer to play a site in WebKit (`EngineOffer`, `engines/actions.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineOffer {
    pub site: String,
    pub host: String,
    pub can_remember: bool,
}

/// One device of a chooser (`ChooserOption`, `deviceChoosers.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceOption {
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    /// 0 to 4 bars.
    pub signal: i32,
}

/// A Bluetooth, USB, HID or serial chooser of a page (`DeviceChooser`, `deviceChoosers.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceChooser {
    pub id: u32,
    pub title: String,
    pub options: Vec<DeviceOption>,
    pub show_signal: bool,
    /// Chromium's scan-only chooser: Connect is always available and no list shows.
    pub both_buttons_enabled: bool,
    pub adapter_off: bool,
    pub unauthorized: bool,
    pub refreshing: bool,
    pub can_refresh: bool,
    pub scanning_text: String,
    pub no_options_text: String,
    pub ok_label: String,
    pub cancel_label: String,
}

/// The prompts of the fixture tab and the results of their actions.
#[derive(Clone, Debug, PartialEq)]
pub struct SitePrompts {
    pub url: String,
    pub permission: Option<PermissionRequest>,
    pub popups: Vec<BlockedPopup>,
    /// The `popups` popover of `pageState` shows.
    pub popups_open: bool,
    pub password: Option<PasswordPrompt>,
    /// The username the user picked in an update (`chosen`, `Prompts.tsx:155`).
    pub password_choice: Option<String>,
    pub autofill: Option<AutofillPrompt>,
    pub verification: Option<VerificationOffer>,
    pub external_app: Option<ExternalAppRequest>,
    /// The remember check of the external app prompt (`always`, `Prompts.tsx:285`).
    pub external_always: bool,
    pub engine_offer: Option<EngineOffer>,
    /// The remember check of the engine offer (`remember`, `EnginePrompt.tsx:16`).
    pub engine_remember: bool,
    pub device: Option<DeviceChooser>,
    /// The selected row and the chooser it belongs to (`selected`, `DeviceChooser.tsx:52-53`).
    pub device_selected: Option<(u32, usize)>,
    /// The site settings the prompts wrote: origin, key and value (`setSiteSetting`).
    pub site_settings: Vec<(String, &'static str, &'static str)>,
    /// Each action result, newest last.
    pub results: Vec<String>,
    /// The id of the next request.
    pub next_id: u32,
}

impl SitePrompts {
    fn note(&mut self, result: String) {
        self.results.push(result);
    }

    /// `answerPermission`.
    pub fn answer_permission(&mut self, id: u32, answer: &'static str) {
        if self.permission.as_ref().is_some_and(|r| r.id == id) {
            self.permission = None;
            self.note(format!("permission {id}: {answer}"));
        }
    }

    fn popups_done(&mut self) {
        self.popups.clear();
        self.popups_open = false;
    }

    /// Always Deny (`Prompts.tsx:110-113`).
    pub fn popups_always_deny(&mut self) {
        if let Some(origin) = self.popups.first().map(|p| p.origin.clone()) {
            self.note(format!("pop-ups from {origin}: block"));
            self.site_settings.push((origin, "popups", "block"));
        }
        self.popups_done();
    }

    /// Only Once and Always Allow (`Prompts.tsx:117-128`): open every blocked pop-up.
    pub fn popups_open_all(&mut self, always: bool) {
        let popups = std::mem::take(&mut self.popups);
        for p in &popups {
            self.note(format!("opened {} (always {always})", p.url));
        }
        self.popups_done();
    }

    /// A press on one blocked pop-up row (`Prompts.tsx:137-142`).
    pub fn open_popup(&mut self, id: u32) {
        let Some(at) = self.popups.iter().position(|p| p.id == id) else {
            return;
        };
        let p = self.popups.remove(at);
        self.note(format!("opened {} (always false)", p.url));
        if self.popups.is_empty() {
            self.popups_open = false;
        }
    }

    /// `answerPasswordPrompt`.
    pub fn answer_password(&mut self, answer: PasswordAnswer, username: &str) {
        if self.password.take().is_some() {
            self.password_choice = None;
            self.note(format!("password {answer:?} for {username:?}"));
        }
    }

    /// `answerAutofillPrompt`: only the shown prompt answers.
    pub fn answer_autofill(&mut self, answer: AutofillAnswer, id: u32) {
        if self.autofill.as_ref().is_some_and(|p| p.id == id) {
            self.autofill = None;
            self.note(format!("autofill {id}: {answer:?}"));
        }
    }

    /// `acceptVerificationCode` and `declineVerificationCode`.
    pub fn answer_verification(&mut self, accept: bool) {
        if let Some(offer) = self.verification.take() {
            self.note(format!(
                "verification code in {}: set up {accept}",
                offer.app
            ));
        }
    }

    /// `answerExternalApp`.
    pub fn answer_external_app(&mut self, open: bool, remember: bool) {
        if let Some(r) = self.external_app.take() {
            self.external_always = false;
            self.note(format!(
                "external app {}: open {open}, remember {remember}",
                r.id
            ));
        }
    }

    /// `acceptEngineOffer`.
    pub fn accept_engine_offer(&mut self) {
        if let Some(o) = self.engine_offer.take() {
            self.engine_remember = false;
            self.note(format!("opened {} in WebKit", o.host));
        }
    }

    /// `stayOnPage`.
    pub fn stay_on_page(&mut self, remember: bool) {
        if let Some(o) = self.engine_offer.take() {
            self.engine_remember = false;
            self.note(format!("stayed on {} (remember {remember})", o.host));
        }
    }

    /// The selected row of the shown chooser; a selection of an earlier request does not count.
    pub fn device_selected(&self) -> Option<usize> {
        let (chooser, row) = self.device_selected?;
        (self.device.as_ref()?.id == chooser).then_some(row)
    }

    pub fn select_device(&mut self, row: usize) {
        if let Some(c) = &self.device {
            self.device_selected = Some((c.id, row));
        }
    }

    /// `chooseDevice`: -1 is the scan-only answer.
    pub fn choose_device(&mut self, id: u32, index: i32) {
        if self.device.as_ref().is_some_and(|c| c.id == id) {
            let c = self.device.take().expect("checked above");
            let name = usize::try_from(index)
                .ok()
                .and_then(|i| c.options.get(i))
                .map_or("(scan only)", |o| o.name.as_str());
            self.note(format!("chooser {id}: chose {name}"));
        }
    }

    /// `cancelChooser`.
    pub fn cancel_chooser(&mut self, id: u32) {
        if self.device.as_ref().is_some_and(|c| c.id == id) {
            self.device = None;
            self.note(format!("chooser {id}: cancelled"));
        }
    }

    /// `rescanDevices`.
    pub fn rescan(&mut self, id: u32) {
        if let Some(c) = self.device.as_mut().filter(|c| c.id == id) {
            c.refreshing = true;
            self.note(format!("chooser {id}: scan again"));
        }
    }

    /// `openChooserBluetoothSettings`.
    pub fn open_bluetooth_settings(&mut self, id: u32) {
        self.note(format!("chooser {id}: opened Bluetooth settings"));
    }
}

/// The icon and the noun or the question of a permission kind (`KINDS`, `permissions.ts:116-146`).
struct Describe {
    icon: &'static str,
    noun: Option<&'static str>,
    question: Option<&'static str>,
}

const fn noun(icon: &'static str, noun: &'static str) -> Describe {
    Describe {
        icon,
        noun: Some(noun),
        question: None,
    }
}

/// `question` holds `{}` where the site goes.
const fn ask(icon: &'static str, question: &'static str) -> Describe {
    Describe {
        icon,
        noun: None,
        question: Some(question),
    }
}

const KINDS: &[(&str, Describe)] = &[
    ("camera", noun("video", "camera")),
    ("microphone", noun("mic", "microphone")),
    (
        "cameraPanTiltZoom",
        noun("video", "camera's pan, tilt and zoom"),
    ),
    (
        "screen",
        ask("rectangle.on.rectangle", "Allow {} to share your screen?"),
    ),
    ("location", noun("location", "location")),
    (
        "notifications",
        ask("bell", "Allow {} to send you notifications?"),
    ),
    ("clipboard", noun("doc.on.clipboard", "clipboard")),
    ("midi", noun("pianokeys", "MIDI devices")),
    (
        "multipleDownloads",
        ask("arrow.down.circle", "Allow {} to download multiple files?"),
    ),
    ("localFonts", noun("textformat", "fonts")),
    (
        "idleDetection",
        ask(
            "person.crop.circle.badge.clock",
            "Allow {} to know when you're actively using this device?",
        ),
    ),
    (
        "storageAccess",
        ask(
            "externaldrive",
            "Allow {} to use cookies and site data while embedded?",
        ),
    ),
    (
        "diskQuota",
        ask("internaldrive", "Allow {} to store files on your device?"),
    ),
    (
        "windowManagement",
        noun(
            "macwindow.on.rectangle",
            "displays to open and place windows",
        ),
    ),
    ("fileSystem", noun("folder", "files")),
    ("keyboardLock", noun("keyboard", "keyboard")),
    ("pointerLock", noun("cursorarrow", "mouse pointer")),
    (
        "protectedMedia",
        ask("lock.shield", "Allow {} to play protected content?"),
    ),
    (
        "protocolHandler",
        ask("envelope", "Make {} your default mail app?"),
    ),
    ("sensors", noun("gyroscope", "motion sensors")),
    (
        "localNetwork",
        noun("network", "devices on your local network"),
    ),
    ("vr", noun("visionpro", "virtual reality devices")),
    ("ar", noun("visionpro", "augmented reality data")),
    ("handTracking", noun("hand.raised", "hand tracking")),
    (
        "identityProvider",
        ask(
            "person.badge.key",
            "Allow {} to sign you in with an identity provider?",
        ),
    ),
    (
        "webAppInstallation",
        ask("app.badge", "Allow {} to install web apps?"),
    ),
    (
        "capturedSurfaceControl",
        ask(
            "rectangle.on.rectangle",
            "Allow {} to scroll and zoom the tab you share?",
        ),
    ),
];

const UNKNOWN: Describe = Describe {
    icon: "questionmark.circle",
    noun: None,
    question: None,
};

fn kind(name: &str) -> &'static Describe {
    KINDS
        .iter()
        .find(|(k, _)| *k == name)
        .map_or(&UNKNOWN, |(_, d)| d)
}

/// `list` (`permissions.ts:148`): "a", "a and b", "a, b and c".
fn list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `describePermission` (`permissions.ts:150-159`): the distinct icons and the question of a request.
pub fn describe_permission(request: &PermissionRequest) -> (Vec<&'static str>, String) {
    let site = origin_for_security_display(&request.origin);
    let kinds: Vec<&Describe> = request.permissions.iter().map(|k| kind(k)).collect();
    let mut icons = Vec::new();
    for k in &kinds {
        if !icons.contains(&k.icon) {
            icons.push(k.icon);
        }
    }
    if let [only] = kinds.as_slice()
        && let Some(question) = only.question
    {
        return (icons, question.replace("{}", &site));
    }
    let nouns: Vec<&str> = kinds.iter().filter_map(|k| k.noun).collect();
    if nouns.len() == kinds.len() {
        return (
            icons,
            format!("Allow {site} to access your {}?", list(&nouns)),
        );
    }
    let words: Vec<&str> = request
        .permissions
        .iter()
        .zip(&kinds)
        .map(|(name, k)| k.noun.unwrap_or(name))
        .collect();
    (icons, format!("Allow {site} to use {}?", list(&words)))
}

const MAX_APP: usize = 40;

/// `clipped` (`verificationCodes.ts:12`).
fn clipped(text: &str, max: usize) -> String {
    match text.char_indices().nth(max - 1) {
        Some((cut, _)) if text.chars().count() > max => format!("{}…", text[..cut].trim_end()),
        _ => text.to_owned(),
    }
}

/// `verificationCodeCopy` (`verificationCodes.ts:14-20`): the title and the message of the offer.
pub fn verification_code_copy(app: &str, host: &str) -> (String, String) {
    let name = clipped(app, MAX_APP);
    let shows = if host.is_empty() {
        String::new()
    } else {
        format!("{} shows a two-factor setup code. ", clipped(host, 64))
    };
    (
        format!("Set Up Verification Code in {name}?"),
        format!("{shows}{name} fills its codes from now on."),
    )
}

/// A prompt or a chooser state that one trigger of the fixture page raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Permission,
    Notifications,
    Popups,
    SavePassword,
    SaveFederated,
    UpdatePassword,
    UpdateAccounts,
    SaveCard,
    SaveAddress,
    UpdateAddressLabeled,
    UpdateAddressPlain,
    Verification,
    ExternalApp,
    ExternalAppPlain,
    Engine,
    DevicesScanning,
    DevicesEmpty,
    DevicesReady,
    DevicesUsb,
    DevicesScanOnly,
    DevicesOff,
    DevicesDenied,
}

impl Scene {
    pub const PROMPTS: [Scene; 15] = [
        Scene::Permission,
        Scene::Notifications,
        Scene::Popups,
        Scene::SavePassword,
        Scene::SaveFederated,
        Scene::UpdatePassword,
        Scene::UpdateAccounts,
        Scene::SaveCard,
        Scene::SaveAddress,
        Scene::UpdateAddressLabeled,
        Scene::UpdateAddressPlain,
        Scene::Verification,
        Scene::ExternalApp,
        Scene::ExternalAppPlain,
        Scene::Engine,
    ];
    pub const DEVICES: [Scene; 7] = [
        Scene::DevicesScanning,
        Scene::DevicesEmpty,
        Scene::DevicesReady,
        Scene::DevicesUsb,
        Scene::DevicesScanOnly,
        Scene::DevicesOff,
        Scene::DevicesDenied,
    ];

    /// The name of the scene in `RIA_PROMPT_SCENE`: the title in lower case, words joined by `-`.
    pub fn name(self) -> String {
        self.title()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>()
            .join("-")
    }

    pub fn parse(name: &str) -> Option<Scene> {
        Scene::PROMPTS
            .into_iter()
            .chain(Scene::DEVICES)
            .find(|s| s.name() == name)
    }

    pub fn title(self) -> &'static str {
        // In the order of the variants.
        const TITLES: [&str; 22] = [
            "Camera and Microphone",
            "Notifications",
            "Blocked Pop-ups",
            "Save Password",
            "Save Federated Sign-in",
            "Update Password",
            "Update, Several Accounts",
            "Save Card",
            "Save Address",
            "Update Address",
            "Update Address, No Labels",
            "Verification Code",
            "External App",
            "External App, No Icon",
            "Play in WebKit",
            "Scanning",
            "No Devices",
            "Bluetooth Devices",
            "USB Devices",
            "Scan Only",
            "Bluetooth Off",
            "Bluetooth Denied",
        ];
        TITLES[self as usize]
    }
}

const SITE: &str = "https://meet.example.com";

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn device(name: &str, paired: bool, connected: bool, signal: i32) -> DeviceOption {
    DeviceOption {
        name: name.to_owned(),
        paired,
        connected,
        signal,
    }
}

fn bluetooth(id: u32) -> DeviceChooser {
    DeviceChooser {
        id,
        title: "meet.example.com wants to pair".to_owned(),
        options: vec![
            device("Sample Headset", true, true, 4),
            device("Sample Keyboard", true, false, 3),
            device("Sample Heart Rate Strap", false, false, 2),
            device("Sample Light Bulb", false, false, 1),
            device("Sample Scale", false, false, 0),
            device("Sample Thermometer", false, false, 2),
            device("Sample Speaker", false, false, 3),
        ],
        show_signal: true,
        both_buttons_enabled: false,
        adapter_off: false,
        unauthorized: false,
        refreshing: false,
        can_refresh: true,
        scanning_text: "Scanning for devices…".to_owned(),
        no_options_text: "No compatible devices found.".to_owned(),
        ok_label: "Pair".to_owned(),
        cancel_label: "Cancel".to_owned(),
    }
}

fn address(id: u32, kind: AutofillKind, labeled: bool) -> AutofillPrompt {
    let change = |from: Option<&str>, to: Option<&str>| AddressChange {
        from: from.map(str::to_owned),
        to: to.map(str::to_owned),
    };
    let update = kind == AutofillKind::UpdateAddress;
    AutofillPrompt {
        id,
        kind,
        title: if update {
            "Update address?".to_owned()
        } else {
            "Save address?".to_owned()
        },
        message: if update {
            String::new()
        } else {
            "Fill forms faster next time.".to_owned()
        },
        lines: owned(&["Sample Person", "1 Example Street", "Sampletown, ST 00000"]),
        changes: vec![
            change(Some("1 Example Street"), Some("2 Example Avenue")),
            change(Some("Sampletown, ST 00000"), Some("Sampleville, ST 11111")),
            change(None, Some("+1 555 0100")),
        ],
        new_label: labeled.then(|| "New".to_owned()),
        old_label: labeled.then(|| "Old".to_owned()),
        footer: None,
        decline: if update { "Not Now" } else { "No Thanks" }.to_owned(),
        accept: if update { "Update" } else { "Save" }.to_owned(),
    }
}

fn password(state: PasswordState, username: &str, usernames: &[&str]) -> PasswordPrompt {
    PasswordPrompt {
        origin: "https://login.example.com".to_owned(),
        username: username.to_owned(),
        usernames: owned(usernames),
        federation: None,
        password_length: 21,
        state,
    }
}

/// The fixture tab with no prompt.
pub fn site_prompts_fixture() -> SitePrompts {
    SitePrompts {
        url: format!("{SITE}/room/sample"),
        permission: None,
        popups: Vec::new(),
        popups_open: false,
        password: None,
        password_choice: None,
        autofill: None,
        verification: None,
        external_app: None,
        external_always: false,
        engine_offer: None,
        engine_remember: false,
        device: None,
        device_selected: None,
        site_settings: Vec::new(),
        results: Vec::new(),
        next_id: 1,
    }
}

/// The fixture tab at launch: the scenes that `RIA_PROMPT_SCENE` names, comma separated, raised in order. An
/// unknown name raises nothing.
pub fn launch_fixture(scenes: Option<&str>) -> SitePrompts {
    let mut p = site_prompts_fixture();
    for scene in scenes
        .unwrap_or("")
        .split(',')
        .filter_map(|s| Scene::parse(s.trim()))
    {
        p.raise_next(scene);
    }
    p
}

impl SitePrompts {
    /// Raise `scene` as a new request.
    pub fn raise_next(&mut self, scene: Scene) {
        let id = self.next_id;
        self.next_id += 1;
        raise(self, scene, id);
    }
}

/// Raise the prompt of `scene` with request id `id`, as the matching page request does. The other prompts and the
/// results stay, so prompts stack as they do on one Ardia tab.
pub fn raise(p: &mut SitePrompts, scene: Scene, id: u32) {
    if let Some(c) = device_scene(scene, id) {
        p.device = Some(c);
    } else if let Some(prompt) = password_scene(scene) {
        p.password = Some(prompt);
    } else if let Some(prompt) = autofill_scene(scene, id) {
        p.autofill = Some(prompt);
    } else {
        raise_site(p, scene, id);
    }
}

/// The site prompts: permission, pop-ups, verification code, external app and engine offer.
fn raise_site(p: &mut SitePrompts, scene: Scene, id: u32) {
    match scene {
        Scene::Permission | Scene::Notifications => {
            p.permission = Some(PermissionRequest {
                id,
                origin: SITE.to_owned(),
                permissions: if scene == Scene::Permission {
                    vec!["camera", "microphone"]
                } else {
                    vec!["notifications"]
                },
            });
        }
        Scene::Popups => {
            p.popups = (0..7)
                .map(|i| BlockedPopup {
                    id: id * 100 + i,
                    origin: "https://deals.example.com".to_owned(),
                    url: format!("https://deals.example.com/offer/{}", i + 1),
                })
                .collect();
            p.popups_open = true;
        }
        Scene::Verification => {
            p.verification = Some(VerificationOffer {
                token: format!("offer-{id}"),
                app: "Sample Authenticator".to_owned(),
                host: "login.example.com".to_owned(),
            });
        }
        Scene::ExternalApp | Scene::ExternalAppPlain => {
            p.external_app = Some(external_app(id, scene == Scene::ExternalAppPlain));
            p.external_always = false;
        }
        Scene::Engine => {
            p.engine_offer = Some(EngineOffer {
                site: "video.example.com".to_owned(),
                host: "video.example.com".to_owned(),
                can_remember: true,
            });
            p.engine_remember = false;
        }
        _ => {}
    }
}

fn external_app(id: u32, plain: bool) -> ExternalAppRequest {
    ExternalAppRequest {
        id,
        icon: (!plain).then_some(Color {
            r: 0.26,
            g: 0.52,
            b: 0.96,
            a: 1.0,
        }),
        title: if plain {
            "Open “Sample Tool”?".to_owned()
        } else {
            "Open “Sample Meetings”?".to_owned()
        },
        message: "meet.example.com wants to open this application.".to_owned(),
        remember: (!plain).then(|| {
            "Always allow meet.example.com to open links of this type in the associated app"
                .to_owned()
        }),
    }
}

fn password_scene(scene: Scene) -> Option<PasswordPrompt> {
    Some(match scene {
        Scene::SavePassword => password(PasswordState::Save, "sample.person", &[]),
        Scene::SaveFederated => PasswordPrompt {
            federation: Some("https://accounts.example.org".to_owned()),
            password_length: 0,
            ..password(PasswordState::Save, "", &[])
        },
        Scene::UpdatePassword => password(PasswordState::Update, "sample.person", &[]),
        Scene::UpdateAccounts => password(
            PasswordState::Update,
            "sample.person",
            &["sample.person", "sample.team", ""],
        ),
        _ => return None,
    })
}

fn autofill_scene(scene: Scene, id: u32) -> Option<AutofillPrompt> {
    Some(match scene {
        Scene::SaveCard => AutofillPrompt {
            id,
            kind: AutofillKind::SaveCard,
            title: "Save card?".to_owned(),
            message: "Pay faster next time.".to_owned(),
            lines: owned(&["Visa •••• 0000", "Expires 01/30", "Sample Person"]),
            changes: Vec::new(),
            new_label: None,
            old_label: None,
            footer: Some("The card number stays on this Mac.".to_owned()),
            decline: "No Thanks".to_owned(),
            accept: "Save".to_owned(),
        },
        Scene::SaveAddress => address(id, AutofillKind::SaveAddress, false),
        Scene::UpdateAddressLabeled => address(id, AutofillKind::UpdateAddress, true),
        Scene::UpdateAddressPlain => address(id, AutofillKind::UpdateAddress, false),
        _ => return None,
    })
}

fn device_scene(scene: Scene, id: u32) -> Option<DeviceChooser> {
    let base = bluetooth(id);
    Some(match scene {
        Scene::DevicesScanning => DeviceChooser {
            options: base.options[..2].to_vec(),
            refreshing: true,
            ..base
        },
        Scene::DevicesEmpty => DeviceChooser {
            options: Vec::new(),
            ..base
        },
        Scene::DevicesReady => base,
        Scene::DevicesUsb => DeviceChooser {
            title: "meet.example.com wants to connect to a USB device".to_owned(),
            options: vec![
                device("Sample Camera", true, false, -1),
                device("Sample Security Key", false, false, -1),
            ],
            show_signal: false,
            can_refresh: false,
            ok_label: "Connect".to_owned(),
            ..base
        },
        Scene::DevicesScanOnly => DeviceChooser {
            title: "meet.example.com wants to scan for nearby Bluetooth devices".to_owned(),
            options: Vec::new(),
            both_buttons_enabled: true,
            ok_label: "Allow".to_owned(),
            cancel_label: "Block".to_owned(),
            ..base
        },
        Scene::DevicesOff => DeviceChooser {
            adapter_off: true,
            ..base
        },
        Scene::DevicesDenied => DeviceChooser {
            unauthorized: true,
            ..base
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(kinds: &[&'static str]) -> PermissionRequest {
        PermissionRequest {
            id: 1,
            origin: "https://a.example".to_owned(),
            permissions: kinds.to_vec(),
        }
    }

    #[test]
    fn permission_questions_follow_ardia() {
        assert_eq!(
            describe_permission(&request(&["notifications"])),
            (
                vec!["bell"],
                "Allow a.example to send you notifications?".to_owned()
            )
        );
        assert_eq!(
            describe_permission(&request(&["camera", "cameraPanTiltZoom", "microphone"])),
            (
                vec!["video", "mic"],
                "Allow a.example to access your camera, camera's pan, tilt and zoom and microphone?"
                    .to_owned()
            )
        );
        // A kind with a question among others, and an unknown kind: their names.
        assert_eq!(
            describe_permission(&request(&["camera", "screen", "zz"])).1,
            "Allow a.example to use camera, screen and zz?"
        );
    }

    #[test]
    fn verification_copy_clips_the_app() {
        let (title, message) = verification_code_copy(&"A".repeat(45), "");
        assert_eq!(
            title,
            format!("Set Up Verification Code in {}…?", "A".repeat(39))
        );
        assert_eq!(
            message,
            format!("{}… fills its codes from now on.", "A".repeat(39))
        );
        assert_eq!(
            verification_code_copy("Auth", "x.com").1,
            "x.com shows a two-factor setup code. Auth fills its codes from now on."
        );
    }

    #[test]
    fn device_selection_resets_per_request() {
        let mut p = site_prompts_fixture();
        raise(&mut p, Scene::DevicesReady, 1);
        p.select_device(2);
        assert_eq!(p.device_selected(), Some(2));
        raise(&mut p, Scene::DevicesReady, 2);
        assert_eq!(p.device_selected(), None);
        p.choose_device(2, 0);
        assert!(p.device.is_none());
        assert_eq!(p.results.last().unwrap(), "chooser 2: chose Sample Headset");
    }

    #[test]
    fn a_blocked_popup_row_opens_one_and_the_last_closes() {
        let mut p = site_prompts_fixture();
        raise(&mut p, Scene::Popups, 1);
        let ids: Vec<u32> = p.popups.iter().map(|x| x.id).collect();
        for id in &ids[1..] {
            p.open_popup(*id);
        }
        assert!(p.popups_open);
        p.open_popup(ids[0]);
        assert!(!p.popups_open && p.popups.is_empty());
        raise(&mut p, Scene::Popups, 2);
        p.popups_always_deny();
        assert_eq!(
            p.site_settings,
            vec![("https://deals.example.com".to_owned(), "popups", "block")]
        );
    }

    #[test]
    fn launch_raises_each_named_scene() {
        for scene in Scene::PROMPTS.into_iter().chain(Scene::DEVICES) {
            assert_eq!(Scene::parse(&scene.name()), Some(scene));
        }
        let p = launch_fixture(Some("save-card, bluetooth-off, nope"));
        assert!(p.autofill.is_some());
        assert!(p.device.as_ref().is_some_and(|c| c.adapter_off));
        assert_eq!(p.next_id, 3);
    }
}
