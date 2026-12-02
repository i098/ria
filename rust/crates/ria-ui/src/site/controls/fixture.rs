// Ported from ardia apps/browser/src/state/site/siteControls.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The placeholder provider of Site Controls (`site_controls_fixture`): the tabs with their origins, connection
//! security and certificates, the site permissions of each origin and engine, the content blocker, the engine
//! rules, zoom, Reader, translation and media capability, and the state of the panel and the zoom popover.
//!
//! Changes from Ardia:
//! - Every value and every action result stays in this thread's fixture. Nothing reads or clears real site data,
//!   and an action that would open another surface (Share, Find, Cast, Settings) writes a line to [`Fixture::log`].
//! - The settings of the `loading` tab never arrive, so the panel shows the loading looks.
//! - The zoom bubble closes when [`super::poll`] finds its wall-clock deadline past (`zoomBubble.ts:31-43`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::url::is_web_page_url;

/// The window of the extensions toolbar fixture whose extensions the panel shows.
pub const WINDOW: &str = "wide";
/// `CLOSE_AFTER_MS` (`zoomBubble.ts:4`).
pub const BUBBLE_CLOSE: Duration = Duration::from_millis(1500);
/// `READER_SIZE_NAMES` (`state/reader/tokens.ts:2`).
pub const READER_SIZES: [&str; 5] = ["small", "medium", "large", "larger", "largest"];
/// The zoom levels of a page, as Chromium steps them.
const ZOOM_LEVELS: [f32; 17] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

/// `ALL_UNREAD_TITLE` (`unreadSites.ts:33`).
pub const ALL_UNREAD_TITLE: &str = "Show Unread Counts";

/// A page engine (`PageEngine`) with its name and symbol (`engines.ts:11-14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Engine {
    Chromium,
    Webkit,
}

impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Engine::Chromium => "Chromium",
            Engine::Webkit => "WebKit",
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Engine::Chromium => "globe",
            Engine::Webkit => "safari",
        }
    }
    pub fn other(self) -> Engine {
        match self {
            Engine::Chromium => Engine::Webkit,
            Engine::Webkit => Engine::Chromium,
        }
    }
}

/// The security level of a page (`PageState["security"]["level"]`); no security info reads as local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Secure,
    Local,
    Mixed,
    Insecure,
    CertificateError,
}

/// A certificate name (`CertificatePrincipal`).
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub common_name: String,
    pub display_name: String,
    pub organizations: Vec<String>,
}

/// A page certificate. Dates are `(year, month, day)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Certificate {
    pub subject: Name,
    pub issuer: Name,
    pub valid_from: (u32, u32, u32),
    pub valid_until: (u32, u32, u32),
    pub sha256: Option<String>,
}

/// `PageState["security"]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Security {
    pub level: Level,
    pub certificate: Option<Certificate>,
    pub protocol: Option<String>,
}

/// `SiteSettingType`, the ones Site Controls offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettingType {
    Camera,
    Microphone,
    Location,
    Notifications,
    Popups,
    Sound,
    Autoplay,
}

/// `SiteSettingValue`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingValue {
    Ask,
    Allow,
    Block,
    Default,
}

impl SettingValue {
    pub fn id(self) -> &'static str {
        match self {
            SettingValue::Ask => "ask",
            SettingValue::Allow => "allow",
            SettingValue::Block => "block",
            SettingValue::Default => "default",
        }
    }
    pub fn from_id(id: &str) -> Option<SettingValue> {
        [
            SettingValue::Ask,
            SettingValue::Allow,
            SettingValue::Block,
            SettingValue::Default,
        ]
        .into_iter()
        .find(|v| v.id() == id)
    }
}

/// One site setting of an origin (`SiteSettings[type]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub value: SettingValue,
    pub is_default: bool,
}

/// `SitePermission` (`siteControls.ts:12`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Permission {
    pub kind: SettingType,
    pub title: &'static str,
    pub icon: &'static str,
    pub badge: &'static str,
    pub choices: &'static [SettingValue],
}

const ASK_ALLOW_BLOCK: &[SettingValue] =
    &[SettingValue::Ask, SettingValue::Allow, SettingValue::Block];
const ALLOW_BLOCK: &[SettingValue] = &[SettingValue::Allow, SettingValue::Block];

/// `SITE_PERMISSIONS` (`siteControls.ts:14-22`). Every one is in `WEBKIT_SITE_SETTINGS` or is Sound, so both
/// engines offer the whole list (`sitePermissionsFor`, `siteControls.ts:26-27`).
pub const PERMISSIONS: [Permission; 7] = [
    permission(
        SettingType::Camera,
        "Camera",
        "video",
        "video.fill",
        ASK_ALLOW_BLOCK,
    ),
    permission(
        SettingType::Microphone,
        "Microphone",
        "mic",
        "mic.fill",
        ASK_ALLOW_BLOCK,
    ),
    permission(
        SettingType::Location,
        "Location",
        "location",
        "location.fill",
        ASK_ALLOW_BLOCK,
    ),
    permission(
        SettingType::Notifications,
        "Notifications",
        "bell",
        "bell.fill",
        ASK_ALLOW_BLOCK,
    ),
    permission(
        SettingType::Popups,
        "Pop-ups and Redirects",
        "macwindow.on.rectangle",
        "macwindow.on.rectangle",
        ALLOW_BLOCK,
    ),
    permission(
        SettingType::Sound,
        "Sound",
        "speaker.wave.2",
        "speaker.wave.2.fill",
        ALLOW_BLOCK,
    ),
    permission(
        SettingType::Autoplay,
        "Autoplay",
        "play.rectangle",
        "play.rectangle.fill",
        ALLOW_BLOCK,
    ),
];

const fn permission(
    kind: SettingType,
    title: &'static str,
    icon: &'static str,
    badge: &'static str,
    choices: &'static [SettingValue],
) -> Permission {
    Permission {
        kind,
        title,
        icon,
        badge,
        choices,
    }
}

/// `choiceTitle` (`siteControls.ts:29-30`).
pub fn choice_title(kind: SettingType, value: SettingValue) -> &'static str {
    match (kind, value) {
        (SettingType::Sound, SettingValue::Block) => "Muted",
        (SettingType::Sound, _) => "Allowed",
        (_, SettingValue::Allow) => "Allowed",
        (_, SettingValue::Block) => "Blocked",
        _ => "Ask",
    }
}

/// The content blocker for one host (`getContentBlocker`, `isContentBlockerAllowed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocker {
    pub enabled: bool,
    pub allowed: bool,
}

/// `blockerLabel` (`siteControls.ts:99-104`).
pub fn blocker_label(blocker: Option<Blocker>, blocked: u32) -> String {
    match blocker {
        None => "\u{2026}".into(),
        Some(b) if !b.enabled => "Off in Settings".into(),
        Some(b) if b.allowed => "Off for this site".into(),
        Some(_) if blocked > 0 => format!("On \u{00b7} {blocked} blocked on this page"),
        Some(_) => "On".into(),
    }
}

/// The Reader state of a tab (`useReaderState`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    pub available: bool,
    pub active: bool,
}

/// The translation state of a tab (`useTranslateState`): its source language, and the target it shows when
/// translated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Translate {
    pub source: Option<String>,
    pub translated_to: Option<String>,
}

/// One tab and its page.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub id: String,
    pub title: String,
    pub url: String,
    /// `siteOrigin(url)`: the `http(s)` origin, `None` for an internal page.
    pub origin: Option<String>,
    pub private: bool,
    pub zoom: f32,
    pub security: Option<Security>,
    /// Requests the blocker stopped on this page.
    pub blocked: u32,
    pub engine: Engine,
    pub video: bool,
    pub pip: bool,
    pub camera_in_use: bool,
    pub site_muted: bool,
    pub playing_audio: bool,
    pub reader: Reader,
    pub translate: Translate,
    /// The settings and the blocker state arrive; false keeps the panel loading.
    pub loads: bool,
    /// The tab of the plugin chrome fixture whose site switches this page shows.
    pub plugin_tab: Option<&'static str>,
}

impl Tab {
    /// The host of the origin, empty for an internal page.
    pub fn host(&self) -> String {
        self.origin
            .as_deref()
            .and_then(|o| o.split("://").nth(1))
            .unwrap_or_default()
            .to_string()
    }

    /// `canSwitchEngine` (`engines.ts:44`): a web page that is not the Web Store (`webStorePage`), on a platform
    /// that offers WebKit.
    pub fn can_switch_engine(&self) -> bool {
        const STORES: [&str; 2] = [
            "https://chromewebstore.google.com",
            "https://chrome.google.com/webstore",
        ];
        let url = self.url.to_ascii_lowercase();
        let store = STORES.iter().any(|base| {
            url.strip_prefix(base)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
        });
        PLATFORM_FEATURES.web_kit && is_web_page_url(&self.url) && !store
    }
}

/// Which footer section is open (`Expanded`, `SiteControls.tsx:47`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expanded {
    Connection,
    More,
}

/// The zoom popover of the shown tab (`popover === "zoom"`, `zoomBubble.ts`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomUi {
    pub open: bool,
    /// Opened by a zoom change rather than the toolbar button; it closes on its own and is not modal.
    pub bubble: bool,
    pub hovered: bool,
    pub closes_at: Option<Instant>,
}

/// The whole placeholder state of Site Controls.
#[derive(Clone, Debug)]
pub struct Fixture {
    pub tabs: Vec<Tab>,
    /// The tab the toolbar and the panel show.
    pub shown: String,
    /// `(origin, engine, type)` to the stored setting; a missing one is the default.
    pub settings: BTreeMap<(String, Engine, SettingType), Setting>,
    pub blocker_enabled: bool,
    /// Hosts the blocker is off for.
    pub blocker_allowed: BTreeSet<String>,
    /// Host to the engine rule the user chose.
    pub engine_rules: BTreeMap<String, Engine>,
    /// Hosts that are streaming sites, which recommend WebKit.
    pub streaming: BTreeSet<String>,
    pub block_autoplay_everywhere: bool,
    /// Origin to the cookies a clear removes.
    pub cookies: BTreeMap<String, u32>,
    pub show_full_url: bool,
    pub show_unread_counts: bool,
    pub unread_hidden: BTreeSet<String>,
    pub never_translate: BTreeSet<String>,
    /// `(id, name)` of the translation languages; the first is the default target.
    pub languages: Vec<(&'static str, &'static str)>,
    pub reader_size: usize,
    pub reader_serif: bool,
    pub panel_open: bool,
    pub expanded: Option<Expanded>,
    /// The permissions featured when the panel opened (`SiteControls.tsx:101`).
    pub featured: Option<BTreeSet<SettingType>>,
    pub cleared: Option<String>,
    pub confirm_clear: bool,
    pub zoom: ZoomUi,
    /// The window rect of the Share tile, measured before the panel closes (`SiteControls.tsx:135-139`).
    pub share_anchor: [f32; 4],
    pub log: Vec<String>,
}

fn name(common: &str, organization: Option<&str>) -> Name {
    Name {
        common_name: common.into(),
        display_name: common.into(),
        organizations: organization.into_iter().map(str::to_string).collect(),
    }
}

fn secure(subject: &str, organization: Option<&str>, issuer: Name) -> Option<Security> {
    Some(Security {
        level: Level::Secure,
        certificate: Some(Certificate {
            subject: name(subject, organization),
            issuer,
            valid_from: (2026, 3, 4),
            valid_until: (2027, 3, 4),
            sha256: Some(
                "3a:7f:c2:19:e4:5b:08:d1:6e:92:af:43:b7:0c:58:e1:24:9d:f6:3b:7a:c0:15:8e:d2:61:4f:b9:03:ce:77:a8".into(),
            ),
        }),
        protocol: Some("TLS 1.3".into()),
    })
}

fn tab(id: &str, title: &str, url: &str) -> Tab {
    let origin = (url.starts_with("https://") || url.starts_with("http://")).then(|| {
        let scheme_end = url.find("://").map_or(0, |i| i + 3);
        let end = url[scheme_end..]
            .find('/')
            .map_or(url.len(), |i| scheme_end + i);
        url[..end].to_string()
    });
    Tab {
        id: id.into(),
        title: title.into(),
        url: url.into(),
        origin,
        private: false,
        zoom: 1.0,
        security: None,
        blocked: 0,
        engine: Engine::Chromium,
        video: false,
        pip: false,
        camera_in_use: false,
        site_muted: false,
        playing_audio: false,
        reader: Reader::default(),
        translate: Translate::default(),
        loads: true,
        plugin_tab: None,
    }
}

/// `site_controls_fixture()`: a secure page with a certificate, a video page on a streaming site, a page to
/// translate at 125%, a private page, mixed, insecure and certificate-error pages, an internal page, and a page
/// whose settings never arrive.
pub fn site_controls_fixture() -> Fixture {
    let lets_encrypt = name("R11", Some("Let's Encrypt"));
    let tabs = vec![
        Tab {
            security: secure(
                "github.com",
                Some("GitHub, Inc."),
                name("Sectigo ECC Domain Validation", Some("Sectigo Limited")),
            ),
            blocked: 12,
            reader: Reader {
                available: true,
                active: false,
            },
            plugin_tab: Some("tab-plain"),
            ..tab(
                "secure",
                "anomalyco/rune: native UI for Rust",
                "https://github.com/anomalyco/rune",
            )
        },
        Tab {
            security: secure(
                "*.youtube.com",
                None,
                name("WR2", Some("Google Trust Services")),
            ),
            blocked: 31,
            video: true,
            playing_audio: true,
            ..tab(
                "video",
                "Rune in 100 seconds - YouTube",
                "https://www.youtube.com/watch?v=rune",
            )
        },
        Tab {
            security: secure("lemonde.fr", None, lets_encrypt.clone()),
            zoom: 1.25,
            reader: Reader {
                available: true,
                active: true,
            },
            translate: Translate {
                source: Some("fr".into()),
                translated_to: None,
            },
            ..tab(
                "translate",
                "Le Monde.fr - Actualités et Infos",
                "https://www.lemonde.fr/",
            )
        },
        Tab {
            security: secure("example.com", None, lets_encrypt),
            private: true,
            plugin_tab: Some("tab-plain"),
            ..tab("private", "Example Domain", "https://example.com/")
        },
        Tab {
            security: Some(Security {
                level: Level::Mixed,
                certificate: None,
                protocol: Some("TLS 1.2".into()),
            }),
            ..tab("mixed", "mixed.badssl.com", "https://mixed.badssl.com/")
        },
        Tab {
            security: Some(Security {
                level: Level::Insecure,
                certificate: None,
                protocol: None,
            }),
            ..tab(
                "insecure",
                "NeverSSL - Connecting ...",
                "http://neverssl.com/",
            )
        },
        Tab {
            security: Some(Security {
                level: Level::CertificateError,
                certificate: Some(Certificate {
                    valid_from: (2015, 4, 9),
                    valid_until: (2015, 4, 12),
                    sha256: None,
                    ..secure(
                        "*.badssl.com",
                        None,
                        name("COMODO RSA Domain Validation Secure Server CA", None),
                    )
                    .and_then(|s| s.certificate)
                    .expect("a secure page has a certificate")
                }),
                protocol: None,
            }),
            ..tab(
                "expired",
                "expired.badssl.com",
                "https://expired.badssl.com/",
            )
        },
        tab("internal", "Settings", "ria://settings"),
        Tab {
            loads: false,
            ..tab("loading", "Hacker News", "https://news.ycombinator.com/")
        },
    ];
    let mut settings = BTreeMap::new();
    let mut set = |origin: &str, engine: Engine, kind: SettingType, value: SettingValue| {
        settings.insert(
            (origin.to_string(), engine, kind),
            Setting {
                value,
                is_default: false,
            },
        );
    };
    set(
        "https://github.com",
        Engine::Chromium,
        SettingType::Camera,
        SettingValue::Allow,
    );
    set(
        "https://github.com",
        Engine::Chromium,
        SettingType::Notifications,
        SettingValue::Block,
    );
    set(
        "https://github.com",
        Engine::Webkit,
        SettingType::Location,
        SettingValue::Allow,
    );
    set(
        "https://www.lemonde.fr",
        Engine::Chromium,
        SettingType::Popups,
        SettingValue::Allow,
    );
    let mut f = Fixture {
        tabs,
        shown: "secure".into(),
        settings,
        blocker_enabled: true,
        blocker_allowed: BTreeSet::from(["www.lemonde.fr".to_string()]),
        engine_rules: BTreeMap::new(),
        streaming: BTreeSet::from(["www.youtube.com".to_string()]),
        block_autoplay_everywhere: true,
        cookies: BTreeMap::from([
            ("https://github.com".to_string(), 14),
            ("https://www.youtube.com".to_string(), 1),
        ]),
        show_full_url: false,
        show_unread_counts: true,
        unread_hidden: BTreeSet::new(),
        never_translate: BTreeSet::new(),
        languages: vec![
            ("en", "English"),
            ("de", "German"),
            ("es", "Spanish"),
            ("ja", "Japanese"),
        ],
        reader_size: 2,
        reader_serif: true,
        panel_open: true,
        expanded: None,
        featured: None,
        cleared: None,
        confirm_clear: false,
        zoom: ZoomUi::default(),
        share_anchor: [0.0; 4],
        log: Vec::new(),
    };
    f.open_panel();
    f
}

thread_local! {
    static FIXTURE: RefCell<Fixture> = RefCell::new(site_controls_fixture());
    static STORE: RefCell<Option<Rc<dyn SiteStore>>> = const { RefCell::new(None) };
}

/// The real stores behind the header and toggles: `ria-app` sets it; tests and the gallery keep the fixture.
pub trait SiteStore {
    /// `sites.settings` of `origin` as last read, `None` until the read arrives. A miss starts a read.
    fn settings(&self, origin: &str) -> Option<BTreeMap<SettingType, Setting>>;
    /// `contentBlocker.state`: whether it is on and the hosts it is off for, `None` until the read arrives.
    fn blocker(&self) -> Option<(bool, BTreeSet<String>)>;
    /// `sites.setSetting`.
    fn set_setting(&self, origin: &str, kind: SettingType, value: SettingValue);
    /// `contentBlocker.setAllowed`.
    fn set_allowed(&self, host: &str, allowed: bool);
}

/// Put the real stores in place of the fixture values.
pub fn set_store(store: Rc<dyn SiteStore>) {
    STORE.set(Some(store));
}

fn store() -> Option<Rc<dyn SiteStore>> {
    STORE.with_borrow(Clone::clone)
}

/// The id of the open tab's page when a store is set.
const OPEN: &str = "open";

/// With a store, the shown page is the open tab: its host, the stored settings of its origin and the blocker
/// state. The fixture tabs go; a new URL starts a fresh tab.
pub fn load_open_tab(title: &str, url: &str) {
    let Some(store) = store() else {
        return;
    };
    let settings_of = |origin: Option<&str>| origin.and_then(|o| store.settings(o));
    update(|f| {
        if f.tab(OPEN).is_none_or(|t| t.url != url) {
            f.tabs = vec![tab(OPEN, title, url)];
            f.shown = OPEN.into();
            f.featured = None;
        }
        let origin = f.tabs[0].origin.clone();
        let settings = settings_of(origin.as_deref());
        let blocker = store.blocker();
        f.tabs[0].loads = blocker.is_some() && (origin.is_none() || settings.is_some());
        if let (Some(origin), Some(settings)) = (origin, settings) {
            let engine = f.tabs[0].engine;
            f.settings.retain(|(o, _, _), _| *o != origin);
            f.settings.extend(
                settings
                    .into_iter()
                    .map(|(kind, s)| ((origin.clone(), engine, kind), s)),
            );
        }
        if let Some((enabled, allowed)) = blocker {
            f.blocker_enabled = enabled;
            f.blocker_allowed = allowed;
        }
        // `SiteControls.tsx:101`: the featured permissions are fixed once the settings of the page arrive.
        if f.panel_open && f.featured.is_none() {
            let t = f.tabs[0].clone();
            f.featured = f.settings_of(&t).map(|s| f.featured_of(&t, &s));
        }
    });
}

/// A copy of the fixture as it is now.
pub fn fixture() -> Fixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the fixture.
pub fn update<T>(f: impl FnOnce(&mut Fixture) -> T) -> T {
    FIXTURE.with(|x| f(&mut x.borrow_mut()))
}

fn default_value(kind: SettingType) -> SettingValue {
    match kind {
        SettingType::Popups | SettingType::Autoplay => SettingValue::Block,
        SettingType::Sound => SettingValue::Allow,
        _ => SettingValue::Ask,
    }
}

impl Fixture {
    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// The tab the toolbar shows.
    pub fn current(&self) -> &Tab {
        self.tab(&self.shown).unwrap_or(&self.tabs[0])
    }

    pub fn note(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    /// `readSiteSettings`: every offered setting of the page's origin and engine, or `None` while loading.
    pub fn settings_of(&self, tab: &Tab) -> Option<BTreeMap<SettingType, Setting>> {
        let origin = tab.origin.as_ref().filter(|_| tab.loads)?;
        Some(
            PERMISSIONS
                .iter()
                .map(|p| {
                    let stored = self
                        .settings
                        .get(&(origin.clone(), tab.engine, p.kind))
                        .copied();
                    let setting = stored.unwrap_or(Setting {
                        value: default_value(p.kind),
                        is_default: true,
                    });
                    (p.kind, setting)
                })
                .collect(),
        )
    }

    /// `permissionValue` and `effectiveSettingValue` (`siteControls.ts:56-63`): the shown value, with Sound from
    /// the site mute and autoplay from the block-everywhere setting.
    pub fn permission_value(
        &self,
        tab: &Tab,
        kind: SettingType,
        settings: Option<&BTreeMap<SettingType, Setting>>,
    ) -> Option<SettingValue> {
        let setting = settings.and_then(|s| s.get(&kind).copied());
        if kind == SettingType::Sound {
            let blocked = setting.is_some_and(|s| s.value == SettingValue::Block);
            return Some(if tab.site_muted || blocked {
                SettingValue::Block
            } else {
                SettingValue::Allow
            });
        }
        if kind == SettingType::Autoplay
            && setting.is_some_and(|s| s.is_default)
            && self.block_autoplay_everywhere
        {
            return Some(SettingValue::Block);
        }
        setting.map(|s| s.value)
    }

    /// `featuredPermissions` (`siteControls.ts:34-43`): the changed settings and the ones in use.
    pub fn featured_of(
        &self,
        tab: &Tab,
        settings: &BTreeMap<SettingType, Setting>,
    ) -> BTreeSet<SettingType> {
        PERMISSIONS
            .iter()
            .map(|p| p.kind)
            .filter(|kind| {
                let in_use = match kind {
                    SettingType::Camera => tab.camera_in_use,
                    SettingType::Sound => tab.site_muted || tab.playing_audio,
                    SettingType::Autoplay => self.block_autoplay_everywhere,
                    _ => false,
                };
                !settings.get(kind).is_some_and(|s| s.is_default) || in_use
            })
            .collect()
    }

    /// `setSitePermission` (`siteControls.ts:65-82`) for the page of `tab`: Sound mutes the site, any other
    /// setting stores the value for the origin and the page engine.
    pub fn set_permission(&mut self, tab: &str, kind: SettingType, value: SettingValue) {
        let Some(t) = self.tab(tab).cloned() else {
            return;
        };
        let Some(origin) = t.origin.clone() else {
            return;
        };
        let key = (origin.clone(), t.engine, kind);
        if kind == SettingType::Sound {
            if let Some(t) = self.tab_mut(tab) {
                t.site_muted = value == SettingValue::Block;
            }
            if value == SettingValue::Allow {
                self.settings.remove(&key);
                if let Some(store) = store() {
                    store.set_setting(&origin, kind, SettingValue::Default);
                }
            }
        } else if value == SettingValue::Default {
            self.settings.remove(&key);
        } else {
            self.settings.insert(
                key,
                Setting {
                    value,
                    is_default: false,
                },
            );
        }
        if kind != SettingType::Sound
            && let Some(store) = store()
        {
            store.set_setting(&origin, kind, value);
        }
        self.note(format!("{origin}: {kind:?} set to {}", value.id()));
    }

    /// The blocker of the page, or `None` while it loads.
    pub fn blocker(&self, tab: &Tab) -> Option<Blocker> {
        tab.loads.then(|| Blocker {
            enabled: self.blocker_enabled,
            allowed: self.blocker_allowed.contains(&tab.host()),
        })
    }

    /// `setSiteBlocking`: `allow` turns the blocker off for the host.
    pub fn set_blocking(&mut self, host: &str, allow: bool) {
        if allow {
            self.blocker_allowed.insert(host.into());
        } else {
            self.blocker_allowed.remove(host);
        }
        if let Some(store) = store() {
            store.set_allowed(host, allow);
        }
        self.note(format!(
            "Blocker {} for {host}",
            if allow { "off" } else { "on" }
        ));
    }

    /// `useRecommendedEngine` and `useStreamingSite`: a streaming site recommends WebKit.
    pub fn recommended(&self, tab: &Tab) -> (Engine, bool) {
        let streaming = self.streaming.contains(&tab.host());
        (
            if streaming {
                Engine::Webkit
            } else {
                Engine::Chromium
            },
            streaming,
        )
    }

    /// `openPageIn` (`engines/actions.ts`): reopens the page in `engine` and stores the rule (`None` clears it).
    /// A private window keeps no rule.
    pub fn open_page_in(&mut self, tab: &str, engine: Engine, rule: Option<Engine>) {
        let Some(t) = self.tab_mut(tab) else {
            return;
        };
        t.engine = engine;
        let (host, private) = (t.host(), t.private);
        if !private {
            match rule {
                Some(rule) => self.engine_rules.insert(host.clone(), rule),
                None => self.engine_rules.remove(&host),
            };
        }
        self.note(format!("Opened {host} in {}", engine.name()));
    }

    /// `togglePageEngine` (`engines/actions.ts:185`): opens the page in its other engine. The rule of its site
    /// stays.
    pub fn toggle_page_engine(&mut self, tab: &str) {
        let Some(t) = self.tab(tab) else { return };
        let (engine, rule) = (t.engine.other(), self.engine_rules.get(&t.host()).copied());
        self.open_page_in(tab, engine, rule);
    }

    /// `clearSiteDataEverywhere`: the cookies it removed.
    pub fn clear_site_data(&mut self, origin: &str) -> u32 {
        let n = self.cookies.remove(origin).unwrap_or(0);
        self.note(format!("Cleared site data of {origin}"));
        n
    }

    /// `zoomStep`: -1 out, 1 in, 0 back to 100%.
    pub fn zoom_step(&mut self, tab: &str, direction: i32) {
        let Some(t) = self.tab_mut(tab) else {
            return;
        };
        let at = ZOOM_LEVELS
            .iter()
            .position(|z| (z - t.zoom).abs() < 0.001)
            .unwrap_or(7);
        t.zoom = match direction {
            0 => 1.0,
            d if d < 0 => ZOOM_LEVELS[at.saturating_sub(1)],
            _ => ZOOM_LEVELS[(at + 1).min(ZOOM_LEVELS.len() - 1)],
        };
    }

    /// `zoomChangedByUser` (`zoomBubble.ts:50-56`): a zoom shortcut shows the bubble unless another popover is open.
    pub fn zoom_changed_by_user(&mut self, now: Instant) {
        if self.panel_open || (self.zoom.open && !self.zoom.bubble) {
            return;
        }
        self.zoom.open = true;
        self.zoom.bubble = true;
        self.zoom.closes_at = (!self.zoom.hovered).then(|| now + BUBBLE_CLOSE);
    }

    /// `toggleZoomPopover` (`zoomBubble.ts:58-63`): a bubble becomes the popover; the popover closes.
    pub fn toggle_zoom(&mut self) {
        let bubble = self.zoom.bubble;
        self.zoom.bubble = false;
        self.zoom.closes_at = None;
        self.zoom.open = !self.zoom.open || bubble;
        if self.zoom.open {
            self.panel_open = false;
        }
    }

    /// `dismissPopoverByPress` for the zoom popover. A press outside it or Escape dismisses it; Rune gives that
    /// press to no other control, so the indicator cannot reopen it with the same press.
    pub fn dismiss_zoom(&mut self) {
        self.zoom = ZoomUi {
            hovered: self.zoom.hovered,
            ..ZoomUi::default()
        };
    }

    /// `hoverZoomPopover` (`zoomBubble.ts:71-79`): a hovered bubble stays; leaving it restarts the clock.
    pub fn hover_zoom(&mut self, over: bool, now: Instant) {
        self.zoom.hovered = over;
        if self.zoom.bubble {
            self.zoom.closes_at = (!over).then(|| now + BUBBLE_CLOSE);
        }
    }

    /// Close the bubble once its clock ran out (`closeZoomBubble`, `zoomBubble.ts:44-48`). True when it closed.
    pub fn expire_bubble(&mut self, now: Instant) -> bool {
        let due = self.zoom.bubble && self.zoom.closes_at.is_some_and(|at| now >= at);
        if due {
            self.zoom = ZoomUi::default();
        }
        due
    }

    /// `toggleReader`.
    pub fn toggle_reader(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab) {
            t.reader.active = !t.reader.active;
            let line = format!(
                "{} Reader for {}",
                if t.reader.active { "Showed" } else { "Hid" },
                t.id
            );
            self.note(line);
        }
    }

    /// `stepReaderSize`.
    pub fn step_reader_size(&mut self, by: i32) {
        self.reader_size = self
            .reader_size
            .saturating_add_signed(by as isize)
            .min(READER_SIZES.len() - 1);
    }

    /// `defaultTarget`: the first language of the user.
    pub fn default_target(&self) -> (&'static str, &'static str) {
        self.languages[0]
    }

    /// `languageName`.
    pub fn language_name(&self, id: &str) -> String {
        match id {
            "fr" => "French".into(),
            _ => self
                .languages
                .iter()
                .find(|(l, _)| *l == id)
                .map_or(id.to_string(), |(_, n)| n.to_string()),
        }
    }

    /// `isNeverTranslated`.
    pub fn is_never_translated(&self, tab: &Tab) -> bool {
        self.never_translate.contains(&tab.host())
    }

    /// `translatePage`, to `language` or the default target.
    pub fn translate_page(&mut self, tab: &str, language: Option<&str>) {
        let target = language.unwrap_or(self.default_target().0).to_string();
        if let Some(t) = self.tab_mut(tab) {
            t.translate.translated_to = Some(target.clone());
        }
        self.note(format!("Translated {tab} to {target}"));
    }

    /// `revertPage`.
    pub fn revert_page(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab) {
            t.translate.translated_to = None;
        }
        self.note(format!("Showed the original of {tab}"));
    }

    /// `toggleTranslation`.
    pub fn toggle_translation(&mut self, tab: &str) {
        match self.tab(tab).map(|t| t.translate.translated_to.is_some()) {
            Some(true) => self.revert_page(tab),
            Some(false) => self.translate_page(tab, None),
            None => {}
        }
    }

    /// `setNeverTranslate`.
    pub fn set_never_translate(&mut self, tab: &str, on: bool) {
        let Some(host) = self.tab(tab).map(Tab::host) else {
            return;
        };
        if on {
            self.never_translate.insert(host);
        } else {
            self.never_translate.remove(&host);
        }
    }

    /// `togglePictureInPicture`.
    pub fn toggle_pip(&mut self, tab: &str) {
        if let Some(t) = self.tab_mut(tab) {
            t.pip = !t.pip;
        }
    }

    /// Open the panel on the shown tab, with fresh featured permissions and no section open.
    pub fn open_panel(&mut self) {
        self.panel_open = true;
        self.zoom = ZoomUi::default();
        self.expanded = None;
        self.cleared = None;
        let tab = self.current().clone();
        self.featured = self.settings_of(&tab).map(|s| self.featured_of(&tab, &s));
    }

    /// Show another tab; the panel keeps its place and reloads.
    pub fn show_tab(&mut self, id: &str) {
        self.shown = id.into();
        if self.panel_open {
            self.open_panel();
        } else {
            self.zoom = ZoomUi::default();
        }
    }
}

/// A date as `toLocaleDateString` with `{ year: "numeric", month: "short", day: "numeric" }` writes it in English.
pub fn short_date((year, month, day): (u32, u32, u32)) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS[(month.clamp(1, 12) - 1) as usize];
    format!("{month} {day}, {year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_follow_the_mute_and_autoplay_rules() {
        let mut f = site_controls_fixture();
        let video = f.tab("video").unwrap().clone();
        let s = f.settings_of(&video).unwrap();
        assert_eq!(
            f.permission_value(&video, SettingType::Autoplay, Some(&s)),
            Some(SettingValue::Block),
            "autoplay is blocked everywhere"
        );
        let featured = f.featured_of(&video, &s);
        assert!(
            featured.contains(&SettingType::Sound),
            "the page plays sound"
        );
        f.set_permission("video", SettingType::Sound, SettingValue::Block);
        let video = f.tab("video").unwrap().clone();
        assert_eq!(
            f.permission_value(&video, SettingType::Sound, Some(&s)),
            Some(SettingValue::Block)
        );
    }

    #[test]
    fn settings_are_kept_per_engine() {
        let mut f = site_controls_fixture();
        let chromium = f.tab("secure").unwrap().clone();
        let cs = f.settings_of(&chromium).unwrap();
        assert_eq!(cs[&SettingType::Camera].value, SettingValue::Allow);
        assert_eq!(cs[&SettingType::Location].value, SettingValue::Ask);
        f.open_page_in("secure", Engine::Webkit, Some(Engine::Webkit));
        let webkit = f.tab("secure").unwrap().clone();
        let ws = f.settings_of(&webkit).unwrap();
        assert_eq!(ws[&SettingType::Camera].value, SettingValue::Ask);
        assert_eq!(ws[&SettingType::Location].value, SettingValue::Allow);
        assert_eq!(f.engine_rules.get("github.com"), Some(&Engine::Webkit));
        f.toggle_page_engine("secure");
        assert_eq!(f.tab("secure").unwrap().engine, Engine::Chromium);
        assert_eq!(
            f.engine_rules.get("github.com"),
            Some(&Engine::Webkit),
            "Open Page in keeps the rule of the site"
        );
        assert!(f.settings_of(f.tab("loading").unwrap()).is_none());
    }

    #[test]
    fn blocker_labels() {
        assert_eq!(blocker_label(None, 3), "\u{2026}");
        let on = Blocker {
            enabled: true,
            allowed: false,
        };
        assert_eq!(
            blocker_label(Some(on), 3),
            "On \u{00b7} 3 blocked on this page"
        );
        assert_eq!(
            blocker_label(
                Some(Blocker {
                    allowed: true,
                    ..on
                }),
                3
            ),
            "Off for this site"
        );
        assert_eq!(
            blocker_label(
                Some(Blocker {
                    enabled: false,
                    ..on
                }),
                3
            ),
            "Off in Settings"
        );
    }

    #[test]
    fn zoom_steps_and_bubble() {
        let mut f = site_controls_fixture();
        f.panel_open = false;
        f.zoom_step("secure", 1);
        assert_eq!(f.tab("secure").unwrap().zoom, 1.1);
        f.zoom_step("secure", 0);
        assert_eq!(f.tab("secure").unwrap().zoom, 1.0);
        let now = Instant::now();
        f.zoom_changed_by_user(now);
        assert!(f.zoom.open && f.zoom.bubble);
        f.hover_zoom(true, now);
        assert!(
            !f.expire_bubble(now + BUBBLE_CLOSE * 2),
            "a hovered bubble stays"
        );
        f.hover_zoom(false, now);
        assert!(f.expire_bubble(now + BUBBLE_CLOSE));
        assert!(!f.zoom.open);
        f.zoom_changed_by_user(now);
        f.toggle_zoom();
        assert!(
            f.zoom.open && !f.zoom.bubble,
            "a bubble becomes the popover"
        );
        f.dismiss_zoom();
        assert!(!f.zoom.open);
        f.toggle_zoom();
        assert!(f.zoom.open, "a press after a dismissal opens the popover");
    }

    #[test]
    fn dates_and_hosts() {
        assert_eq!(short_date((2026, 3, 4)), "Mar 4, 2026");
        let f = site_controls_fixture();
        assert_eq!(f.tab("translate").unwrap().host(), "www.lemonde.fr");
        assert_eq!(f.tab("internal").unwrap().origin, None);
    }

    #[test]
    fn a_page_switches_engine_when_it_is_a_web_page_outside_the_store() {
        let mut f = site_controls_fixture();
        assert!(f.tab("secure").unwrap().can_switch_engine());
        assert!(
            !f.tab("internal").unwrap().can_switch_engine(),
            "not a web page"
        );
        let page = f.tab_mut("secure").unwrap();
        for url in [
            "https://chromewebstore.google.com/detail/abcdefghabcdefgh",
            "https://chrome.google.com/webstore",
            "https://CHROMEWEBSTORE.google.com/",
        ] {
            page.url = url.into();
            assert!(!page.can_switch_engine(), "{url}");
        }
        page.url = "https://chromewebstore.google.com.example.org/".into();
        assert!(
            page.can_switch_engine(),
            "another host that starts with the store name"
        );
    }

    struct Stores(RefCell<Vec<String>>);

    impl SiteStore for Stores {
        fn settings(&self, origin: &str) -> Option<BTreeMap<SettingType, Setting>> {
            (origin == "http://127.0.0.1:8766").then(|| {
                let blocked = Setting {
                    value: SettingValue::Block,
                    is_default: false,
                };
                BTreeMap::from([(SettingType::Microphone, blocked)])
            })
        }
        fn blocker(&self) -> Option<(bool, BTreeSet<String>)> {
            Some((true, BTreeSet::from(["127.0.0.1:8766".to_string()])))
        }
        fn set_setting(&self, origin: &str, kind: SettingType, value: SettingValue) {
            self.0
                .borrow_mut()
                .push(format!("{origin} {kind:?} {}", value.id()));
        }
        fn set_allowed(&self, host: &str, allowed: bool) {
            self.0.borrow_mut().push(format!("{host} {allowed}"));
        }
    }

    #[test]
    fn with_a_store_the_open_tab_replaces_the_sample_page() {
        let stores = Rc::new(Stores(RefCell::default()));
        set_store(stores.clone());
        load_open_tab("Two", "http://127.0.0.1:8766/two.html");
        let f = fixture();
        let tab = f.current().clone();
        assert_eq!((f.tabs.len(), tab.host()), (1, "127.0.0.1:8766".into()));
        let settings = f.settings_of(&tab).unwrap();
        assert_eq!(
            f.permission_value(&tab, SettingType::Microphone, Some(&settings)),
            Some(SettingValue::Block)
        );
        assert_eq!(
            f.permission_value(&tab, SettingType::Camera, Some(&settings)),
            Some(SettingValue::Ask)
        );
        // Autoplay is featured by the fixture's `block_autoplay_everywhere`, which no store sets yet.
        assert_eq!(
            f.featured,
            Some(BTreeSet::from([
                SettingType::Microphone,
                SettingType::Autoplay
            ]))
        );
        assert_eq!(
            blocker_label(f.blocker(&tab), tab.blocked),
            "Off for this site"
        );
        update(|f| {
            f.set_permission(OPEN, SettingType::Camera, SettingValue::Allow);
            f.set_blocking("127.0.0.1:8766", false);
        });
        assert_eq!(
            *stores.0.borrow(),
            ["http://127.0.0.1:8766 Camera allow", "127.0.0.1:8766 false"]
        );
    }
}
