// Ported from ardia apps/browser/src/components/sidebar/Sidebar.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The sidebar frame (`Sidebar.tsx`): the header, the profile pages, the footer, the resize handle, the drop
//! area and the layers over the pages (pin zones, edge glow, drag ghost, selected-row pill).
//!
//! Changes from Ardia:
//! - The stores that the frame reads (`state/windows/profilePager`, `state/windows/layout`,
//!   `state/sidebar/shownWidth`, `state/sidebar/hooks`, `state/sidebar/reveal`, `state/sidebar/sidebarUi`,
//!   `state/profiles/hooks`) are the traits [`SidebarStore`], [`SidebarGeometrySource`] and [`SidebarPager`].
//!   [`SidebarFixture`] implements them over placeholder data until those stores land. The pager is the profile
//!   switcher of `crate::profiles::switcher`, so the footer dots switch the pages.
//! - `RIA_SIDEBAR` picks the launch case: a comma list of `field-top`, `field-bottom`, `collapsed`, `right`,
//!   `downloads`, `footer-downloads`, `no-dots`, `pill`, `ghost`, `glow` and `over-profiles`.
//! - The list of the current page is the tab list of `crate::sidebar::list`; the resting pages draw the name of
//!   their profile. The scroll offset of the list is not read yet, so the frame keeps it at 0.

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::browser::SidebarSide;
use ria_state::shared::window_chrome::{WINDOW_CHROME, caption_room};
use ria_state::shared::window_layout::{
    CARD_INSET, DEFAULT_SIDEBAR_WIDTH, SIDEBAR_MIN_WIDTH, sidebar_width_limit,
};
use rune::{Cx, El, Phase, PointerPress, Tx, el, row};

use super::drop_area::drop_area;
use super::edge_glow::edge_glow;
use super::ghost::{ghost_view, sample_ghost};
use super::page::page;
use super::pill::{PillAway, pill, sample_pill};
use super::resize::{Release, ResizeBounds, ResizeGesture, handle};
use super::reveal::RevealTabs;
use super::selected_row::{RevealSpot, RowSpot};
use crate::downloads::button::downloads_button;
use crate::host::Host;
use crate::profiles::switcher::dots::{PROFILE_DOTS_HEIGHT, profile_dots};
use crate::profiles::switcher::indicator::profile_indicator;
use crate::profiles::switcher::{Window, switch_profile, with_switcher};
use crate::sidebar::address_bar::address_row::address_row;
use crate::sidebar::address_bar::header_tools::header_tools;
use crate::sidebar::drag::model::Ghost;
use crate::sidebar::drag::profiles::Edge;
use crate::sidebar::kit::geometry::{
    SIDEBAR_FIELD_BOTTOM, SIDEBAR_FOOTER_DOWNLOADS, bottom_field_band, first_row_top_of,
    sidebar_field, sidebar_header_of, toolbar_lights_center,
};
use crate::sidebar::list::clear_divider::SIDEBAR_MENU;
use crate::sidebar::list::model::{ListClock, SystemClock};
use crate::sidebar::list::page_layout::GLOW_ROOM;
use crate::sidebar::pinned::pinned_grid::{pin_field_zone, pin_slot_zone};
use crate::sidebar::rows::placeholder::FIXTURE_WINDOW;
use crate::ui::controls::Lit;
use crate::ui::motion::springs;
use crate::ui::theme::{Theme, space, use_theme};

/// `HEADER_RIGHT` (`Sidebar.tsx:34`): the room right of the header's controls.
const HEADER_RIGHT: f32 = space::M;
/// `COLLAPSED_SIDEBAR_HEADER_MIN` (`state/windows/layout.ts:183`).
const COLLAPSED_HEADER_MIN: f32 = 6.0;
/// How far above the lights the top of the profile indicator sits (`Sidebar.tsx:156`).
const INDICATOR_ABOVE_LIGHTS: f32 = 17.0;

/// The header of the sidebar (`useSidebarField`, `useAddressBarInSidebar`, `useSidebarHeaderCollapsed`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeaderMode {
    /// The address bar is in the sidebar with its field on top of the list.
    FieldTop,
    /// The address bar is in the sidebar with its field in the footer.
    FieldBottom,
    /// The profile indicator and the downloads button.
    #[default]
    Normal,
    /// A header as high as the page frame with nothing in it (`sidebarHeaderCollapsed`).
    Collapsed,
}

impl HeaderMode {
    pub fn address_bar(self) -> bool {
        matches!(self, HeaderMode::FieldTop | HeaderMode::FieldBottom)
    }
}

/// The settings of the frame (`useSettings`, `useSidebarPart`, `usePageFrameInset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarSettings {
    /// `showProfileDots` and the `profile` part.
    pub show_dots: bool,
    /// `downloadsInSidebarFooter`.
    pub downloads_in_footer: bool,
    /// A compact toolbar row.
    pub compact: bool,
    /// The inset of the page frame.
    pub page_frame: f32,
}

impl Default for SidebarSettings {
    fn default() -> Self {
        SidebarSettings {
            show_dots: true,
            downloads_in_footer: false,
            compact: false,
            page_frame: CARD_INSET as f32,
        }
    }
}

/// One profile page (`PagerPage`, `state/windows/profilePager.ts:198-205`). `slot` is the profile's place in the
/// order; a resting page is a neighbour that does not show while the pager is still.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub slot: i32,
    pub resting: bool,
}

/// The store of the frame: what `Sidebar.tsx` reads from the window, settings and sidebar stores.
pub trait SidebarStore {
    fn pages(&self, window: &str) -> Vec<Page>;
    fn current_profile(&self, window: &str) -> Option<String>;
    fn profile_order(&self) -> Vec<String>;
    /// The shown width (`useShownSidebarWidth`): the live width of a resize, else the saved width.
    fn width(&self) -> f32;
    fn side(&self) -> SidebarSide;
    fn settings(&self) -> SidebarSettings;
    fn has_downloads(&self, window: &str) -> bool;
    fn no_tiles(&self, window: &str, profile: &str) -> bool;
    fn header_mode(&self, window: &str) -> HeaderMode;
}

/// The geometry of the frame: the header and footer heights, the indicator, the dots and the rows.
pub trait SidebarGeometrySource {
    /// The height of the header.
    fn header_frame(&self) -> f32;
    /// The height of the footer; 0 when it has no content.
    fn footer_frame(&self) -> f32;
    fn indicator_x(&self) -> f32;
    /// The frames of the profile dots as `[x, y, w, h]` in the footer.
    fn profile_dot_frames(&self) -> Vec<[f32; 4]>;
    fn reveal_spot(&self, window: &str, tab: &str) -> Option<RevealSpot>;
    fn measure_row(&self, window: &str, tab: &str) -> Option<RowSpot>;
}

/// The profile pager (`state/windows/profilePager.ts`).
pub trait SidebarPager {
    /// The position in slots; a fraction while the pages slide.
    fn position(&self) -> f32;
    fn step(&mut self, delta: i32);
    fn switch_to(&mut self, profile: &str);
    /// `usePageStyle` (`profilePager.ts:230-236`): the x of the page in `slot`.
    fn page_style(&self, slot: i32, width: f32) -> f32;
}

/// The placeholder provider of the frame.
#[derive(Clone, Debug)]
pub struct SidebarFixture {
    pub saved_width: f32,
    pub side: SidebarSide,
    pub header: HeaderMode,
    pub settings: SidebarSettings,
    pub downloads: bool,
    pub tiles: bool,
    pub pill: Option<PillAway>,
    pub ghost: Option<Ghost>,
    pub edge_hold: Option<Edge>,
    pub over_profiles: bool,
    /// The count of an external drag over the frame (`SidebarDropArea`).
    pub external: Option<usize>,
    pub gesture: ResizeGesture,
    pub reveal: RevealTabs,
    pub scroll_y: f32,
    /// What the frame sent to owners that are not built yet.
    pub log: Vec<String>,
}

/// `sample_pages`: three profile pages, one current and two resting.
pub fn sample_pages() -> Vec<Page> {
    let page = |id: &str, name: &str, slot, resting| Page {
        id: id.into(),
        name: name.into(),
        slot,
        resting,
    };
    vec![
        page("personal", "Personal", 0, true),
        page("work", "Work", 1, false),
        page("side", "Side", 2, true),
    ]
}

/// The frame of a launch case (`RIA_SIDEBAR`, see the module notes).
pub fn sidebar_fixture(case: Option<&str>) -> SidebarFixture {
    let flags: Vec<&str> = case.unwrap_or("").split(',').map(str::trim).collect();
    let has = |flag: &str| flags.contains(&flag);
    let header = if has("field-top") {
        HeaderMode::FieldTop
    } else if has("field-bottom") {
        HeaderMode::FieldBottom
    } else if has("collapsed") {
        HeaderMode::Collapsed
    } else {
        HeaderMode::Normal
    };
    SidebarFixture {
        saved_width: DEFAULT_SIDEBAR_WIDTH as f32,
        side: if has("right") {
            SidebarSide::Right
        } else {
            SidebarSide::Left
        },
        header,
        settings: SidebarSettings {
            show_dots: !has("no-dots"),
            downloads_in_footer: has("footer-downloads"),
            ..SidebarSettings::default()
        },
        downloads: has("downloads") || has("footer-downloads"),
        tiles: !has("ghost"),
        pill: has("pill").then(sample_pill).flatten(),
        ghost: (has("ghost") || has("glow")).then(sample_ghost).flatten(),
        edge_hold: has("glow").then_some(Edge::Left),
        over_profiles: has("over-profiles"),
        external: None,
        gesture: ResizeGesture::default(),
        reveal: RevealTabs::default(),
        scroll_y: 0.0,
        log: Vec::new(),
    }
}

thread_local! {
    // shortcut: the frame lives here because `Ui` has no field for it; move it into the host state when the
    // sidebar stores (state/windows/profilePager, state/sidebar/*) land.
    static FIXTURE: RefCell<SidebarFixture> =
        RefCell::new(sidebar_fixture(std::env::var("RIA_SIDEBAR").ok().as_deref()));
}

/// The provider of this thread.
pub fn fixture() -> SidebarFixture {
    FIXTURE.with(|f| f.borrow().clone())
}

/// Change the provider of this thread.
pub fn update<T>(f: impl FnOnce(&mut SidebarFixture) -> T) -> T {
    FIXTURE.with(|fixture| f(&mut fixture.borrow_mut()))
}

impl SidebarFixture {
    fn lights_y(&self) -> f32 {
        toolbar_lights_center(self.settings.compact, self.settings.page_frame)[1]
    }

    fn bounds(&self) -> ResizeBounds {
        ResizeBounds {
            min: SIDEBAR_MIN_WIDTH as f32,
            max: sidebar_width_limit(None) as f32,
        }
    }

    fn direction(&self) -> f32 {
        if self.side == SidebarSide::Right {
            -1.0
        } else {
            1.0
        }
    }

    fn dots(&self) -> bool {
        self.settings.show_dots
    }

    fn footer_downloads(&self) -> bool {
        self.settings.downloads_in_footer && self.downloads
    }

    /// One phase of a drag of the resize handle (`useResizeDrag`, `ResizeHandle.tsx:17-32`); `phase` is `None`
    /// for a cancelled drag. A second click restores the default width (`resetSidebarWidth`).
    pub fn resize(&mut self, phase: Option<Phase>, from_edge: f32, dx: f32, clicks: u32) {
        let (b, dir) = (self.bounds(), self.direction());
        match phase {
            Some(Phase::Down) if clicks >= 2 => {
                self.gesture = ResizeGesture::default();
                self.saved_width = DEFAULT_SIDEBAR_WIDTH as f32;
            }
            Some(Phase::Down) => {
                self.gesture.press(b, dir, self.saved_width, from_edge);
            }
            Some(Phase::Move) => {
                self.gesture.move_by(b, dir, dx);
            }
            Some(Phase::Up) => match self.gesture.release(b, dir, dx) {
                Release::Commit { width, dragged } => self.commit(width, dragged),
                Release::Spring { .. } => {
                    if let Some((width, dragged)) = self.gesture.settle() {
                        self.commit(width, dragged);
                    }
                }
            },
            None => {
                let (width, dragged) = self.gesture.terminate(b, self.saved_width);
                self.commit(width, dragged);
            }
        }
    }

    /// `onCommit` (`ResizeHandle.tsx:23-26`): save the width; a drag notes the resize.
    fn commit(&mut self, width: f32, dragged: bool) {
        if dragged {
            self.log.push(format!("Resize sidebar to {width:.0}"));
        }
        self.saved_width = width;
    }
}

impl SidebarStore for SidebarFixture {
    fn pages(&self, _window: &str) -> Vec<Page> {
        let (profiles, current, position) = with_switcher(Window::Main, |s| {
            (s.profiles.clone(), s.current.clone(), s.pager_position())
        });
        let Some(at) = profiles.iter().position(|p| p.id == current) else {
            return Vec::new();
        };
        let paging = (position - at as f32).abs() > 0.001;
        profiles
            .iter()
            .enumerate()
            .filter(|(i, _)| i.abs_diff(at) <= 1)
            .map(|(i, p)| Page {
                id: p.id.clone(),
                name: p.name.clone(),
                slot: i as i32,
                resting: i != at && !paging,
            })
            .collect()
    }

    fn current_profile(&self, _window: &str) -> Option<String> {
        Some(with_switcher(Window::Main, |s| s.current.clone()))
    }

    fn profile_order(&self) -> Vec<String> {
        with_switcher(Window::Main, |s| {
            s.profiles.iter().map(|p| p.id.clone()).collect()
        })
    }

    fn width(&self) -> f32 {
        self.gesture.live().unwrap_or(self.saved_width)
    }

    fn side(&self) -> SidebarSide {
        self.side
    }

    fn settings(&self) -> SidebarSettings {
        self.settings
    }

    fn has_downloads(&self, _window: &str) -> bool {
        self.downloads
    }

    fn no_tiles(&self, _window: &str, _profile: &str) -> bool {
        !self.tiles
    }

    fn header_mode(&self, _window: &str) -> HeaderMode {
        self.header
    }
}

impl SidebarGeometrySource for SidebarFixture {
    /// `Sidebar.tsx:58`: a collapsed header is as high as the page frame, at least 6 points.
    fn header_frame(&self) -> f32 {
        match self.header {
            HeaderMode::Collapsed => self.settings.page_frame.max(COLLAPSED_HEADER_MIN),
            mode => sidebar_header_of(
                mode.address_bar(),
                self.lights_y(),
                mode == HeaderMode::FieldTop,
            ),
        }
    }

    /// `Sidebar.tsx:63-67`.
    fn footer_frame(&self) -> f32 {
        let band = if self.dots() || self.footer_downloads() {
            PROFILE_DOTS_HEIGHT
        } else {
            0.0
        };
        let field = if self.header == HeaderMode::FieldBottom {
            bottom_field_band()
        } else {
            0.0
        };
        band + field
    }

    /// `profileIndicatorX` (`ProfileIndicator.tsx:17`).
    fn indicator_x(&self) -> f32 {
        ((WINDOW_CHROME.leading_width + 6.0) as f32).max(CARD_INSET as f32)
    }

    fn profile_dot_frames(&self) -> Vec<[f32; 4]> {
        // shortcut: the dots lay themselves out in `profile_dots`; read their frames when the profile store
        // reports them (state/profiles/hooks).
        Vec::new()
    }

    fn reveal_spot(&self, _window: &str, tab: &str) -> Option<RevealSpot> {
        let at = crate::sidebar::rows::placeholder::fixture_tabs()
            .iter()
            .position(|r| r.id == tab)?;
        let pitch = crate::ui::theme::layout::row_height() + crate::ui::theme::layout::row_gap();
        Some(RevealSpot::Span {
            region: 0.0,
            top: at as f32 * pitch,
            height: crate::ui::theme::layout::row_height(),
        })
    }

    fn measure_row(&self, _window: &str, _tab: &str) -> Option<RowSpot> {
        None
    }
}

impl SidebarPager for SidebarFixture {
    fn position(&self) -> f32 {
        with_switcher(Window::Main, |s| s.pager_position())
    }

    /// `step` (`profilePager.ts:139-145`): the profile `delta` places from the current one.
    fn step(&mut self, delta: i32) {
        let order = self.profile_order();
        let Some(current) = self.current_profile(FIXTURE_WINDOW) else {
            return;
        };
        let Some(at) = order.iter().position(|id| *id == current) else {
            return;
        };
        if let Some(next) = order.get((at as i32 + delta).max(0) as usize) {
            switch_profile(Window::Main, next);
        }
    }

    fn switch_to(&mut self, profile: &str) {
        switch_profile(Window::Main, profile);
    }

    fn page_style(&self, slot: i32, width: f32) -> f32 {
        width * (slot as f32 - self.position())
    }
}

/// `openSidebarMenu`: the sidebar menu of the tab list, at the press.
fn open_menu(at: PointerPress) {
    crate::sidebar::list::model::update(|f| f.menu = Some((SIDEBAR_MENU.to_owned(), [at.x, at.y])));
}

/// The footer of the sidebar (`Sidebar.tsx:176-190`): the bottom field, the profile dots and the downloads button.
fn footer_view<S: Host>(
    f: &SidebarFixture,
    theme: &Rc<Theme>,
    mode: HeaderMode,
    width: f32,
    footer: f32,
) -> El {
    let footer_downloads = f.footer_downloads();
    let mut foot = el()
        .key("sidebar-footer")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(footer)
        .on_secondary_press(|_: &mut S, at: PointerPress, _: &mut Tx| open_menu(at));
    if mode == HeaderMode::FieldBottom {
        foot = foot.child(address_row::<S>(theme, width, SIDEBAR_FIELD_BOTTOM.above));
    }
    if f.dots() {
        foot = foot.child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .child(profile_dots::<S>(Window::Main, width, footer_downloads)),
        );
    }
    if footer_downloads {
        foot = foot.child(
            el().pin(
                Some(SIDEBAR_FOOTER_DOWNLOADS.left),
                None,
                None,
                Some(SIDEBAR_FOOTER_DOWNLOADS.bottom),
            )
            .child(downloads_button::<S>(theme, &Lit::new(false), false)),
        );
    }
    foot
}

/// The header of the sidebar (`Sidebar.tsx:130-160`): the address bar tools and field, or the profile indicator
/// and the downloads button.
fn header_view<S: Host>(
    f: &SidebarFixture,
    theme: &Rc<Theme>,
    mode: HeaderMode,
    width: f32,
    header: f32,
) -> El {
    let mut head = el()
        .key("sidebar-header")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(header)
        .on_secondary_press(|_: &mut S, at: PointerPress, _: &mut Tx| open_menu(at));
    if mode.address_bar() {
        head = head.children(header_tools::<S>(theme, width));
        if mode == HeaderMode::FieldTop {
            head = head.child(address_row::<S>(theme, width, sidebar_field::TOP));
        }
    } else if mode == HeaderMode::Normal {
        let downloads_here = f.has_downloads(FIXTURE_WINDOW) && !f.footer_downloads();
        let indicator_x = f.indicator_x();
        let caption = caption_room(0.0, Some(0.0), None) as f32;
        let downloads_room = if downloads_here {
            SIDEBAR_FOOTER_DOWNLOADS.size + 2.0
        } else {
            0.0
        };
        let room = width - indicator_x - HEADER_RIGHT - caption - downloads_room;
        let mut tools = row()
            .w_full()
            .h(header)
            .pl(indicator_x)
            .pr(HEADER_RIGHT + caption)
            .pt((f.lights_y() - INDICATOR_ABOVE_LIGHTS).max(0.0))
            .child(profile_indicator::<S>(Window::Main, room, f.dots()))
            .child(el().grow(1.0));
        if downloads_here {
            tools = tools.child(downloads_button::<S>(theme, &Lit::new(false), false));
        }
        head = head.child(tools);
    }
    head
}

/// The screen of `Route::Sidebar` (`Sidebar.tsx:36-193`). Open it with `RIA_OPEN=sidebar`.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    let f = fixture();
    let theme = use_theme();
    let window = FIXTURE_WINDOW;
    let width = f.width();
    let right = f.side() == SidebarSide::Right;
    let mode = f.header_mode(window);
    let header = f.header_frame();
    let footer = f.footer_frame();
    let lights_y = f.lights_y();
    let current = f.current_profile(window).unwrap_or_default();
    let pages = f.pages(window);
    let paging = pages.iter().all(|p| !p.resting) && pages.len() > 1;
    let nothing_pinned = f.no_tiles(window, &current);
    let field_top = mode == HeaderMode::FieldTop;

    let mut area =
        el().key("sidebar-pages")
            .pin(Some(0.0), Some(header - GLOW_ROOM), Some(0.0), Some(footer));
    if paging {
        area = area.clip_rounded(0.0);
    }
    for p in &pages {
        if let Some(view) = page(
            state,
            cx,
            p,
            width,
            f.page_style(p.slot, width),
            p.id == current,
        ) {
            area = area.child(view);
        }
    }
    if let Some(away) = &f.pill {
        let viewport = cx.layout_size("sidebar-pages").map_or(0.0, |[_, h]| h);
        area = area.child(pill::<S>(&theme, away, viewport));
    }
    let mut out = el().key("sidebar-frame").w(width).h_full().child(area);
    if footer > 0.0 {
        out = out.child(footer_view::<S>(&f, &theme, mode, width, footer));
    }
    out = out.child(header_view::<S>(&f, &theme, mode, width, header));

    if let Some(ghost) = &f.ghost {
        if !ghost.landing && nothing_pinned {
            out = out.child(if field_top {
                pin_field_zone(&theme, sidebar_field::TOP, sidebar_field::height(), false)
            } else {
                let address_bar = mode.address_bar();
                pin_slot_zone(
                    &theme,
                    header - sidebar_header_of(address_bar, lights_y, false),
                    first_row_top_of(address_bar, lights_y, false),
                    None,
                    false,
                )
            });
        }
        let height = cx.layout_size("sidebar-frame").map_or(0.0, |[_, h]| h);
        out = out.children(edge_glow(&theme, f.edge_hold, height));
        out = out.child(
            el().key("sidebar-ghost-clip")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .clip_rounded(0.0)
                .children(ghost_view(
                    &theme,
                    ghost,
                    SystemClock.now_ms(),
                    f.over_profiles,
                    false,
                )),
        );
    }

    out = out.child(handle::<S>(right));
    drop_area::<S>(out.animate_layout().motion(springs::BOUNCY.rune()))
}
