// Ported from ardia apps/browser/src/components/sidebar/TabIcon.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The icons of the sidebar: the icon of a tab with the mark of its engine, the folder of a group, the icon of
//! a live folder, the mark of a shared folder, the status marks of a tile, and the refresh spinner (`TabIcon.tsx`,
//! `AnimatedFolder.tsx`, `LiveFolderIcon.tsx`, `SharedFolderMark.tsx`, `TileStatus.tsx`, `RefreshSpinner.tsx`).
//!
//! Changes from Ardia:
//! - Ardia reads the tab, its sleeping state and its marks in hooks. A Rust view gives the facts through
//!   [`TabIcon`], which [`TabIcon::from_facts`] makes from a `TabFacts`.
//! - The favicon image comes from `IconImages`, and the folder art from `FolderArt`: Ardia draws both in the
//!   native layer.
//! - The text scope of a view is an argument (`in_sidebar`), not a context.

use ria_state::shared::custom_icon::{icon_symbol, symbol_icon};
use rune::{Color, El, LoopSpec, TextStyle, el, text};

use super::placeholder::{
    FaviconRequest, FolderArt, GroupFacts, IconImages, PageEngine, SidebarLook, TabFacts,
};
use super::tokens::{folder_palette, sidebar_tokens, tile_status};
use crate::ui::primitives::symbol;
use crate::ui::theme::look::{TypeSize, WeightName};
use crate::ui::theme::{Theme, font, sidebar_icon_size, tokens::space, with_alpha};

/// The opacity of the icon of a sleeping or unloaded tab (`TabIcon.tsx:140`).
pub const SLEEPING_OPACITY: f32 = 0.45;
/// `ICON` (`TabIcon.tsx:141`).
pub const ICON: f32 = 16.0;
/// `COMPACT_ICON` (`TabIcon.tsx:142`).
pub const COMPACT_ICON: f32 = 14.0;
/// `FOLDER_SIDE` (`AnimatedFolder.tsx:10`).
pub const FOLDER_SIDE: f32 = 16.0;
/// `period.spinner` (`ui/motion.ts:54`): one turn of the refresh icon takes 900 ms.
pub const SPINNER_MS: f64 = 900.0;

/// `FADED` (`state/sidebar/rowState.ts:18`): the tab is unloaded and its icon fades.
pub const FADED: u32 = 16;
const MARK_CHROMIUM: u32 = 32;
const MARK_WEBKIT: u32 = 64;
/// `ICON_MARKS` (`rowState.ts:25`).
pub const ICON_MARKS: u32 = FADED | MARK_CHROMIUM | MARK_WEBKIT;

/// `iconMarks` (`rowState.ts:30-34`): the faded mark and the mark of the engine of the tab.
pub fn icon_marks(faded: bool, engine: Option<PageEngine>) -> u32 {
    let fade = if faded { FADED } else { 0 };
    match engine {
        Some(PageEngine::Chromium) => fade | MARK_CHROMIUM,
        Some(PageEngine::Webkit) => fade | MARK_WEBKIT,
        None => fade,
    }
}

/// `markedEngine` (`rowState.ts:38-39`): WebKit before Chromium.
pub fn marked_engine(marks: u32) -> Option<PageEngine> {
    if marks & MARK_WEBKIT != 0 {
        Some(PageEngine::Webkit)
    } else if marks & MARK_CHROMIUM != 0 {
        Some(PageEngine::Chromium)
    } else {
        None
    }
}

/// `ENGINE_NAMES` (`state/engines/engines.ts:11`).
pub fn engine_name(engine: PageEngine) -> &'static str {
    match engine {
        PageEngine::Chromium => "Chromium",
        PageEngine::Webkit => "WebKit",
    }
}

/// `ENGINE_SYMBOLS` (`state/engines/engines.ts:12`).
pub fn engine_symbol(engine: PageEngine) -> &'static str {
    match engine {
        PageEngine::Chromium => "globe",
        PageEngine::Webkit => "safari",
    }
}

/// `drawnIcon` (`state/pins/rowIcons.ts:6-8`): the custom icon of a tab when it draws one.
pub fn drawn_icon(icon: Option<&str>) -> Option<&str> {
    icon.filter(|icon| *icon != symbol_icon("ardia:no-icon"))
}

/// `hasOwnGroupIcon` (`state/groups/groupIcons.ts:3-5`): the group has an icon that is its own.
pub fn has_own_group_icon(icon: Option<&str>) -> bool {
    icon.is_some_and(|icon| icon != symbol_icon("square.stack.fill"))
}

/// What the icon of a tab shows (`tabIconView`, `TabIcon.tsx:76-98`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabIcon {
    /// Only a tab with an id can carry the mark of an engine.
    pub tab_id: Option<String>,
    pub url: String,
    pub favicon: Option<String>,
    /// The custom icon of the tab, as the store keeps it.
    pub icon: Option<String>,
    /// The side of the icon. It is [`ICON`], or [`COMPACT_ICON`] when `compact` is set.
    pub size: Option<f32>,
    pub compact: bool,
    /// The colour of the ink. The icon colour of the theme when it is `None`.
    pub color: Option<Color>,
    /// The profile of the tab, which selects the storage of its favicon.
    pub profile_id: Option<String>,
    /// The tab shows the icon of its site.
    pub direct: bool,
    pub marks: u32,
    pub sleeping: bool,
    /// The icon draws in the sidebar, where its size scales with the sidebar.
    pub in_sidebar: bool,
}

impl TabIcon {
    /// `TabIcon` (`TabIcon.tsx:14-40`): the icon of a tab from its facts. The profile is the tab's, which Ardia
    /// reads from the tab store.
    pub fn from_facts(tab: &impl TabFacts, in_sidebar: bool) -> TabIcon {
        TabIcon {
            url: tab.url().to_owned(),
            favicon: tab.favicon().map(str::to_owned),
            icon: tab.custom_icon().map(str::to_owned),
            profile_id: tab.profile_id().map(str::to_owned),
            marks: icon_marks(tab.faded(), tab.engine()),
            sleeping: tab.sleeping(),
            in_sidebar,
            ..Default::default()
        }
    }

    /// `useIconSize` (`TabIcon.tsx:70-74`).
    pub fn size(&self) -> f32 {
        if self.compact {
            if self.in_sidebar {
                sidebar_icon_size(COMPACT_ICON)
            } else {
                COMPACT_ICON
            }
        } else {
            self.size.unwrap_or(if self.in_sidebar {
                sidebar_icon_size(ICON)
            } else {
                ICON
            })
        }
    }
}

/// The icon of a tab (`tabIconView`, `TabIcon.tsx:76-109`). A sleeping or unloaded tab draws it at
/// [`SLEEPING_OPACITY`]. A tab of 14 points or more with a marked engine draws the mark of the engine over the
/// corner at its right and bottom.
pub fn tab_icon(theme: &Theme, images: &dyn IconImages, icon: &TabIcon) -> El {
    let size = icon.size();
    let opacity = if icon.sleeping || icon.marks & FADED != 0 {
        SLEEPING_OPACITY
    } else {
        1.0
    };
    let face = icon_face(theme, images, icon, size);
    let engine = if size >= 14.0 {
        icon.tab_id.as_ref().and_then(|_| marked_engine(icon.marks))
    } else {
        None
    };
    match engine {
        None => face.opacity(opacity),
        Some(engine) => el()
            .size(size, size)
            .opacity(opacity)
            .transition(rune::Transition::none())
            .child(face)
            .child(engine_mark(theme, engine, size)),
    }
}

/// The mark of a page engine (`EngineMark`, `TabIcon.tsx:111-133`): a round plate of 60 % of the icon, with
/// its right and bottom third outside the icon, and the symbol of the engine in it. Its label says which engine
/// opens the page.
pub fn engine_mark(theme: &Theme, engine: PageEngine, size: f32) -> El {
    let plate = (size * 0.6).round();
    let outside = size - plate * 2.0 / 3.0;
    el().absolute(outside, outside)
        .size(plate, plate)
        .radius(plate / 2.0)
        .fill(sidebar_tokens(theme.dark, theme.high_contrast_text).engine_mark_plate)
        .center()
        .inert()
        .transition(rune::Transition::none())
        .role("image")
        .label(format!("Opens in {}", engine_name(engine)))
        .child(symbol(
            engine_symbol(engine),
            plate - 3.0,
            WeightName::Semibold,
            theme.icon,
        ))
}

/// `Icon` (`TabIcon.tsx:144-175`): the symbol of the custom icon, else its text glyph, else the favicon of the
/// page.
fn icon_face(theme: &Theme, images: &dyn IconImages, icon: &TabIcon, size: f32) -> El {
    let color = icon.color.unwrap_or(theme.icon);
    let custom = drawn_icon(icon.icon.as_deref());
    let frame = el()
        .size(size, size)
        .center()
        .transition(rune::Transition::none());
    if let Some(name) = icon_symbol(custom) {
        return frame.child(symbol(name, size - 3.0, WeightName::Medium, color));
    }
    if let Some(glyph) = custom {
        let mut style: TextStyle = font(TypeSize::Body);
        style.size = size - 3.0;
        style.line_height = size;
        return frame.child(text(glyph).font(style).color(color));
    }
    images.favicon(FaviconRequest {
        url: &icon.url,
        favicon: icon.favicon.as_deref(),
        size,
        profile_id: icon.profile_id.as_deref(),
        direct: icon.direct,
        opacity: 1.0,
        fallback_color: icon.color,
    })
}

/// The folder of a group (`AnimatedFolder`, `AnimatedFolder.tsx:12-18`): open or closed, in the palette of the
/// colour of the group, or of the profile when the group has none. `size` is [`FOLDER_SIDE`] when it is `None`.
pub fn animated_folder(
    art: &dyn FolderArt,
    theme: &Theme,
    look: &impl SidebarLook,
    open: bool,
    color: Option<super::tokens::GroupColor>,
    size: Option<f32>,
    in_sidebar: bool,
) -> El {
    let side = size.unwrap_or(if in_sidebar {
        sidebar_icon_size(FOLDER_SIDE)
    } else {
        FOLDER_SIDE
    });
    let tint = theme.power_up_color.unwrap_or(theme.accent);
    let palette = folder_palette(
        color,
        theme.dark,
        tint,
        look.folder_style(),
        &theme.window_tint,
    );
    art.folder(open, &palette, side)
}

/// `FolderOrIcon` (`AnimatedFolder.tsx:20-22`): the icon of the group when it has its own, else its folder.
#[allow(clippy::too_many_arguments)]
pub fn folder_or_icon(
    art: &dyn FolderArt,
    theme: &Theme,
    images: &dyn IconImages,
    look: &impl SidebarLook,
    icon: Option<&str>,
    open: bool,
    color: Option<super::tokens::GroupColor>,
    in_sidebar: bool,
) -> El {
    if has_own_group_icon(icon) {
        return tab_icon(
            theme,
            images,
            &TabIcon {
                icon: icon.map(str::to_owned),
                in_sidebar,
                ..Default::default()
            },
        );
    }
    animated_folder(art, theme, look, open, color, None, in_sidebar)
}

/// The icon of a live folder (`LiveFolderIcon.tsx:7-12`): its folder, or the icon of its service when the
/// setting asks for it.
pub fn live_folder_icon(
    art: &dyn FolderArt,
    theme: &Theme,
    images: &dyn IconImages,
    look: &impl SidebarLook,
    group: &impl GroupFacts,
    open: bool,
    in_sidebar: bool,
) -> El {
    if look.live_folder_icon() != super::placeholder::LiveFolderIconChoice::Service {
        return folder_or_icon(
            art,
            theme,
            images,
            look,
            group.icon(),
            open,
            group.color(),
            in_sidebar,
        );
    }
    let (site, icon) = group.live_folder_icon();
    tab_icon(
        theme,
        images,
        &TabIcon {
            url: site,
            icon,
            in_sidebar,
            ..Default::default()
        },
    )
}

/// The mark of a shared folder (`SharedFolderMark.tsx:8-9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SharedFolderMark {
    Shared,
    Waiting,
    Error,
}

impl SharedFolderMark {
    /// `GLYPH`.
    pub fn glyph(self) -> &'static str {
        match self {
            SharedFolderMark::Shared => "person.2.fill",
            SharedFolderMark::Waiting => "icloud.and.arrow.down",
            SharedFolderMark::Error => "exclamationmark.icloud",
        }
    }

    /// `SPOKEN`: what a screen reader says.
    pub fn spoken(self) -> &'static str {
        match self {
            SharedFolderMark::Shared => "Shared folder",
            SharedFolderMark::Waiting => "Shared folder, waiting for downloads",
            SharedFolderMark::Error => "Shared folder, can’t sync",
        }
    }
}

/// The mark of a shared folder (`SharedFolderMark.tsx:11-22`): its glyph at 10 points, semibold, in a box of
/// 16 by 10, with a 4-point margin on its right. The mark of an error is destructive; the others have the
/// colour of the title of a group at half its alpha.
pub fn shared_folder_mark(theme: &Theme, mark: SharedFolderMark) -> El {
    let color = if mark == SharedFolderMark::Error {
        theme.destructive
    } else {
        with_alpha(
            sidebar_tokens(theme.dark, theme.high_contrast_text).group_title,
            0.5,
        )
    };
    el().mr(space::XS)
        .w(16.0)
        .h(10.0)
        .items_center()
        .transition(rune::Transition::none())
        .role("image")
        .label(mark.spoken())
        .child(symbol(mark.glyph(), 10.0, WeightName::Semibold, color))
}

/// The status marks of a tile (`TileStatus.tsx:11-36`). They are `None` when the badges of the top apps are
/// off. Else: the picture in picture at the bottom left, the speaker or the mute at the bottom right, and then
/// the unread badge. The marks take no pointer.
pub fn tile_status(
    theme: &Theme,
    tab: &impl TabFacts,
    show_badges: bool,
    unread: Option<El>,
) -> Option<El> {
    if !show_badges {
        return None;
    }
    let [width, height] = tile_status::BOX;
    let [x, y] = tile_status::INSET;
    let mut marks = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .transition(rune::Transition::none());
    if tab.pip_open() {
        marks = marks.child(
            el().pin(Some(x), None, None, Some(y))
                .size(width, height)
                .center()
                .child(symbol(
                    "pip",
                    tile_status::PIP,
                    WeightName::Regular,
                    theme.text_secondary,
                )),
        );
    }
    if tab.playing_audio() || tab.muted() {
        let name = if tab.muted() {
            "speaker.slash"
        } else {
            "speaker.wave.2"
        };
        marks = marks.child(
            el().pin(None, None, Some(x), Some(y))
                .size(width, height)
                .center()
                .child(symbol(
                    name,
                    tile_status::SPEAKER,
                    WeightName::Regular,
                    theme.text_secondary,
                )),
        );
    }
    Some(marks.children(unread))
}

/// `RefreshSpinner` (`RefreshSpinner.tsx:5-15`): `child` turns from 0 to 360 degrees every [`SPINNER_MS`],
/// at a constant speed and without an end, while `spinning` is set. It stops when `spinning` clears.
pub fn refresh_spinner(spinning: bool, child: El) -> El {
    let spinner = el().transition(rune::Transition::none()).child(child);
    if spinning {
        spinner.looping(LoopSpec::rotation(SPINNER_MS / 1000.0))
    } else {
        spinner
    }
}
