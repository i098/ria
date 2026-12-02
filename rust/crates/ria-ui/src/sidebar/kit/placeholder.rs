// Ria original, no Ardia source.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Placeholder data for the kit: the facts that the sidebar's stores and native views give its parts, and the
//! fixtures that show them. A later port of `state/sidebar/hooks`, `state/sidebar/hover`,
//! `state/settings/settings`, `state/browser/store`, `state/live/sources`, `state/sharedFolders/hooks` and
//! `state/pins/*` replaces each trait with its store. A view takes its facts as a trait object, so nothing here
//! is a default that a caller can forget to replace.

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use ria_state::sidebar::{Anchor, Hover, Target, TargetKind};
use rune::{Color, El, el};

use super::hover::{HoverCardFrame, HoverStore, Rect, hover_card_at};
use super::icons::SharedFolderMark;
use super::labels::AwayTitle;
use super::tokens::{FolderPalette, FolderStyle, GroupColor, SidebarTokens, sidebar_tokens};
use crate::ui::theme::{GlowLevel, Theme, with_alpha};

/// The glow that a selected row draws.
pub type Glow = GlowLevel;

/// The icon that a live folder shows: its folder, or the icon of its service (`settings.ts:158`).
pub type LiveFolderIconChoice = ria_state::settings::SettingsLiveFolderIcon;

/// The appearance that a table of tokens or a fixture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Dark,
    Light,
}

/// The engine that opens a page (`state/engines/engines.ts:9`, `PageEngine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageEngine {
    Chromium,
    Webkit,
}

/// The settings and the look that the tokens read.
pub trait SidebarLook {
    fn dark(&self) -> bool;
    fn high_contrast_text(&self) -> bool;
    fn sidebar_scale(&self) -> f32;
    fn folder_style(&self) -> FolderStyle;
    fn live_folder_icon(&self) -> LiveFolderIconChoice;
}

/// The look of the rows (`components/sidebar/rowLook.ts`): the minimalism setting, the chosen glow and the
/// text of two hints.
pub trait RowLookSource {
    fn quiet(&self) -> bool;
    fn selected_glow(&self) -> Glow;
    fn return_to_pin_hint(&self) -> Option<String>;
    fn close_tab_hint(&self) -> Option<String>;
    fn hover_cards(&self) -> bool;
}

/// What a tab's icon and status marks read (`state/sidebar/rowState.ts:30-34`, `tabs/sleepingTabs`,
/// `tabs/mute`, `media/media`, `browser/store`).
pub trait TabFacts {
    fn url(&self) -> &str;
    fn sleeping(&self) -> bool;
    /// The tab is unloaded and fades (`FADED`).
    fn faded(&self) -> bool;
    fn engine(&self) -> Option<PageEngine>;
    fn favicon(&self) -> Option<&str>;
    /// The custom icon of the tab, as stored.
    fn custom_icon(&self) -> Option<&str>;
    fn profile_id(&self) -> Option<&str>;
    fn playing_audio(&self) -> bool;
    fn muted(&self) -> bool;
    fn pip_open(&self) -> bool;
    fn unread_count(&self) -> usize;
}

/// What a group's or a live folder's icon reads (`state/groups/groupIcons.ts`,
/// `state/sharedFolders/hooks.ts:useSharedFolderMark`, `state/live/sources.ts:235-237`).
pub trait GroupFacts {
    fn color(&self) -> Option<GroupColor>;
    /// The stored icon of the group.
    fn icon(&self) -> Option<&str>;
    fn shared_mark(&self) -> Option<SharedFolderMark>;
    /// `liveFolderIcon`: the site of the folder's first source, and the icon of its service.
    fn live_folder_icon(&self) -> (String, Option<String>);
}

/// The place of a row in its window (`state/sidebar/sidebarUi.ts`: `measureRow`). A view registers the anchor
/// of a row when the runtime lays the row out.
pub trait RowAnchors {
    fn register_row(&mut self, window: &str, id: &str, anchor: Anchor);
    fn measure_row(&self, window: &str, id: &str) -> Option<Anchor>;
}

/// The hover state that views and stores outside the hover store read and feed.
pub trait HoverFeed {
    fn hover(&self) -> Option<Hover>;
    fn rows_covered(&self, window: &str) -> bool;
    fn hover_held(&self, window: &str) -> bool;
    fn sliding(&self, window: &str) -> bool;
    fn set_hover_space(&mut self, window: &str, height: f32);
}

/// The delays of the hover store (`state/sidebar/hover.ts:14-16`, `:232`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverTiming {
    pub show_ms: u64,
    pub hide_ms: u64,
    pub aim_ms: u64,
    pub scroll_settle_ms: u64,
    pub peek_arrival_ms: u64,
    pub exit_slop: f32,
}

impl Default for HoverTiming {
    fn default() -> HoverTiming {
        HoverTiming {
            show_ms: 800,
            hide_ms: 160,
            aim_ms: 200,
            scroll_settle_ms: 150,
            peek_arrival_ms: 400,
            exit_slop: 1.0,
        }
    }
}

/// A favicon image (`components/favicon/Favicon.tsx`), which is not in this kit.
pub trait IconImages {
    fn favicon(&self, request: FaviconRequest<'_>) -> El;
}

/// What a favicon image needs (`TabIcon.tsx:174`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaviconRequest<'a> {
    pub url: &'a str,
    pub favicon: Option<&'a str>,
    pub size: f32,
    pub profile_id: Option<&'a str>,
    /// The tab shows the icon of its site, not of a page in it.
    pub direct: bool,
    pub opacity: f32,
    pub fallback_color: Option<Color>,
}

/// The folder art (`components/ui/FolderIcon`, `packages/shell/ios/FolderIconView.swift`). Ardia draws it in
/// the native layer; Ria has no port of it yet (`rust/MAP.md` 5.7).
pub trait FolderArt {
    fn folder(&self, open: bool, palette: &FolderPalette, side: f32) -> El;
}

/// The tokens of a mode, at their default text strength.
pub fn fixture_tokens(mode: Mode) -> SidebarTokens {
    sidebar_tokens(mode == Mode::Dark, false)
}

/// A look for the fixtures and the gallery.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixtureLook {
    pub mode: Mode,
    pub live_folder_icon: LiveFolderIconChoice,
}

impl Default for FixtureLook {
    fn default() -> FixtureLook {
        FixtureLook {
            mode: Mode::Dark,
            live_folder_icon: ria_state::settings::SettingsLiveFolderIcon::Folder,
        }
    }
}

impl SidebarLook for FixtureLook {
    fn dark(&self) -> bool {
        self.mode == Mode::Dark
    }

    fn high_contrast_text(&self) -> bool {
        false
    }

    fn sidebar_scale(&self) -> f32 {
        1.0
    }

    fn folder_style(&self) -> FolderStyle {
        FolderStyle::Profile
    }

    fn live_folder_icon(&self) -> LiveFolderIconChoice {
        self.live_folder_icon
    }
}

/// The tab facts of a [`RowFixture`].
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureTab {
    pub url: String,
    pub favicon: Option<String>,
    pub custom_icon: Option<String>,
    pub profile_id: Option<String>,
    pub sleeping: bool,
    pub faded: bool,
    pub engine: Option<PageEngine>,
    pub playing_audio: bool,
    pub muted: bool,
    pub pip_open: bool,
    pub unread_count: usize,
}

impl TabFacts for FixtureTab {
    fn url(&self) -> &str {
        &self.url
    }

    fn sleeping(&self) -> bool {
        self.sleeping
    }

    fn faded(&self) -> bool {
        self.faded
    }

    fn engine(&self) -> Option<PageEngine> {
        self.engine
    }

    fn favicon(&self) -> Option<&str> {
        self.favicon.as_deref()
    }

    fn custom_icon(&self) -> Option<&str> {
        self.custom_icon.as_deref()
    }

    fn profile_id(&self) -> Option<&str> {
        self.profile_id.as_deref()
    }

    fn playing_audio(&self) -> bool {
        self.playing_audio
    }

    fn muted(&self) -> bool {
        self.muted
    }

    fn pip_open(&self) -> bool {
        self.pip_open
    }

    fn unread_count(&self) -> usize {
        self.unread_count
    }
}

/// The group facts of a [`RowFixture`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixtureGroup {
    pub color: Option<GroupColor>,
    pub icon: Option<String>,
    pub shared_mark: Option<SharedFolderMark>,
    pub live_folder_icon: Option<(String, Option<String>)>,
}

impl GroupFacts for FixtureGroup {
    fn color(&self) -> Option<GroupColor> {
        self.color
    }

    fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    fn shared_mark(&self) -> Option<SharedFolderMark> {
        self.shared_mark
    }

    fn live_folder_icon(&self) -> (String, Option<String>) {
        self.live_folder_icon.clone().unwrap_or_default()
    }
}

/// A row of [`fixture_rows`]: what the row shows, and the facts that its parts read.
#[derive(Clone, Debug, PartialEq)]
pub struct RowFixture {
    pub id: &'static str,
    pub title: String,
    pub quiet: bool,
    pub away: Option<AwayTitle>,
    pub tab: FixtureTab,
    pub group: FixtureGroup,
}

impl Default for FixtureTab {
    fn default() -> FixtureTab {
        FixtureTab {
            url: "https://ardia.example/".into(),
            favicon: None,
            custom_icon: None,
            profile_id: Some("default".into()),
            sleeping: false,
            faded: false,
            engine: None,
            playing_audio: false,
            muted: false,
            pip_open: false,
            unread_count: 0,
        }
    }
}

/// The rows that show every state of the kit: active, sleeping, quiet, muted, engine, shared, live service,
/// away, and three unread.
pub fn fixture_rows() -> Vec<RowFixture> {
    fn row(id: &'static str, title: &str) -> RowFixture {
        RowFixture {
            id,
            title: title.into(),
            quiet: id == "quiet",
            away: None,
            tab: FixtureTab::default(),
            group: FixtureGroup::default(),
        }
    }
    vec![
        row("active", "Ardia"),
        RowFixture {
            tab: FixtureTab {
                sleeping: true,
                ..Default::default()
            },
            ..row("sleeping", "Sleeping tab")
        },
        row("quiet", "Quiet row"),
        RowFixture {
            tab: FixtureTab {
                muted: true,
                ..Default::default()
            },
            ..row("muted", "Muted video")
        },
        RowFixture {
            tab: FixtureTab {
                engine: Some(PageEngine::Webkit),
                ..Default::default()
            },
            ..row("engine", "WebKit page")
        },
        RowFixture {
            tab: FixtureTab {
                faded: true,
                ..Default::default()
            },
            ..row("faded", "Unloaded tab")
        },
        RowFixture {
            tab: FixtureTab {
                custom_icon: Some("A".into()),
                ..Default::default()
            },
            ..row("glyph", "Text glyph")
        },
        RowFixture {
            tab: FixtureTab {
                playing_audio: true,
                ..Default::default()
            },
            ..row("playing", "Music")
        },
        RowFixture {
            group: FixtureGroup {
                color: Some(GroupColor::Red),
                shared_mark: Some(SharedFolderMark::Waiting),
                ..Default::default()
            },
            ..row("shared", "Shared folder")
        },
        RowFixture {
            group: FixtureGroup {
                live_folder_icon: Some((
                    "https://github.com/".into(),
                    Some("symbol:github".into()),
                )),
                ..Default::default()
            },
            ..row("live", "Live folder")
        },
        RowFixture {
            away: Some(AwayTitle {
                pinned: Some("Pinned".into()),
                page: "Other page".into(),
                renamed: false,
            }),
            tab: FixtureTab {
                pip_open: true,
                ..Default::default()
            },
            ..row("away", "Away")
        },
        RowFixture {
            tab: FixtureTab {
                unread_count: 3,
                ..Default::default()
            },
            ..row("unread", "Three unread")
        },
    ]
}

/// The favicon images of the fixtures: a round square in the colour that the icon gives.
pub struct FixtureImages;

impl IconImages for FixtureImages {
    fn favicon(&self, request: FaviconRequest<'_>) -> El {
        el().size(request.size, request.size)
            .fill(
                request
                    .fallback_color
                    .unwrap_or(with_alpha(crate::ui::theme::tokens::ink::WHITE, 0.25)),
            )
            .opacity(request.opacity)
    }
}

/// The folder art of the fixtures: a folder shape in the colours of the palette, with its paper in view when it
/// is open.
pub struct FixtureFolder;

impl FolderArt for FixtureFolder {
    fn folder(&self, open: bool, palette: &FolderPalette, side: f32) -> El {
        let radius = side * 0.22;
        let paper = el()
            .absolute(side * 0.12, side * 0.16)
            .size(side * 0.76, side * 0.34)
            .radius(radius * 0.5)
            .fill(palette.inside_top);
        let mut folder = el()
            .size(side, side)
            .radius(radius)
            .fill(palette.face)
            .border(1.0, palette.stroke)
            .transition(rune::Transition::none());
        if open {
            folder = folder.child(paper);
        }
        folder
    }
}

/// The row look of the fixtures: loud rows, the full glow, no hint, and hover cards on.
pub struct FixtureRowLook;

impl RowLookSource for FixtureRowLook {
    fn quiet(&self) -> bool {
        false
    }

    fn selected_glow(&self) -> Glow {
        GlowLevel::Full
    }

    fn return_to_pin_hint(&self) -> Option<String> {
        None
    }

    fn close_tab_hint(&self) -> Option<String> {
        None
    }

    fn hover_cards(&self) -> bool {
        true
    }
}

/// The theme of the fixtures' mode.
pub fn fixture_theme(mode: Mode) -> std::rc::Rc<Theme> {
    crate::ui::theme::theme_for(if mode == Mode::Dark { "dark" } else { "light" }, None)
}

/// A hover store as the fixtures leave it: the pointer is on the row `tab:a` of the window `w1` (the first row
/// under the header, in a sidebar of 250 points on the left of a window of 1200), and its card shows. With
/// `pointer_on_card`, the pointer moved on to the card.
pub fn fixture_hover(pointer_on_card: bool) -> HoverStore {
    let anchor = anchor(9.0, 54.0, 232.0, 34.0);
    let mut store = HoverStore::new(HoverTiming::default());
    let target = Target {
        kind: TargetKind::Tab,
        id: "tab:a".into(),
    };
    store.set_hover_space("w1", 1200.0);
    store.register_row("w1", &target.id, anchor.clone());
    store.hover_enter("w1", target.clone());
    store.run_due(store.due().expect("the show timer is set"));
    let frame = HoverCardFrame {
        side: SidebarSide::Left,
        window_width: 1200.0,
        sidebar_edge: 250.0,
    };
    let at = hover_card_at(&anchor, frame);
    store.card_laid_out(Rect {
        x: at.x,
        y: at.top,
        width: 280.0,
        height: 120.0,
    });
    if pointer_on_card {
        store.card_entered();
    }
    store
}

/// An anchor from its numbers.
pub fn anchor(x: f64, y: f64, width: f64, height: f64) -> Anchor {
    Anchor {
        x: Number(x),
        y: Number(y),
        width: Number(width),
        height: Number(height),
    }
}
