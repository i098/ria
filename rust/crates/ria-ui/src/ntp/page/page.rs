// Ported from ardia apps/browser/src/components/ntp/NewTabPage.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The New Tab page: the mark and its intro, the incognito heading and the centred hero bar.
//!
//! Changes from Ardia:
//! - The sizes are layout reads: the page, the card, the bar ([`BAR_KEY`], the bar height sink of
//!   `setPanelHeight`) and the heading ([`incognito_heading::KEY`]) report through `cx.layout`.
//! - The intro set, the size cache and the [`MarkState`] of each tab live in a thread-local [`PageCache`].
//! - The window facts come from [`PageWindow`]; [`DemoWindow`] stands in until `ria_state::browser`,
//!   `ria_state::profiles` and `ria_state::onboarding` land.
//! - The power-up band is the [`PowerUp`] seam: [`NoPowerUp`] has no palette, so the page draws no band until
//!   `ria_shaders` draws it around the bar frame.
//! - The mark is three Rune layers in the palettes of `ntp-mark-*.png` (a sun disc and two hills traced from the
//!   images) until the bundle carries the images. The intro is an entrance of each layer: a smooth spring from
//!   its hidden offset after its delay. Reduce Motion and a tab that played it already start at rest.
//! - The rest shows in the bar's first layout, not one animation frame later.
//! - `NewTabExtras` ([`crate::ntp::cards::view`]) draws once the rest shows, over the bar.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ria_state::shared::platform_features::PLATFORM_FEATURES;
use rune::{Color, Cx, El, Shape, Spring, SpringPair, Transition, canvas, el};

use super::incognito_heading;
use super::layout::{DIA_OFFSET, MARK_ABOVE_BAR, bar_top, bar_width};
use super::tokens::{color, ntp_bar};
use crate::host::Host;
use crate::omnibox::bar::omnibox;
use crate::omnibox::field::chrome::BarVariant;
use crate::omnibox::field::tokens::bar;
use crate::ui::motion::{motion_allowed, springs};
use crate::ui::theme::{TOOLBAR_ROWS, use_theme};

/// `BAR_HEIGHT`: the bar height before the bar reports its layout.
pub const BAR_HEIGHT: f32 = 112.0;
/// `MARK_SIZE`: the mark images are 100 points square.
pub const MARK_SIZE: f32 = 100.0;
/// The layout key of the page.
pub const PAGE_KEY: &str = "ntp-page";
/// The layout key of the bar box.
pub const BAR_KEY: &str = "ntp-bar";
/// `SUN_DRIFT`: the sun starts this far right.
const SUN_DRIFT: f32 = 6.0;

/// `Size` (`NewTabPage.tsx:38`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

impl PageSize {
    fn of(rect: [f32; 4]) -> PageSize {
        PageSize {
            width: rect[2],
            height: rect[3],
        }
    }
}

/// The image set of the mark (`MARKS`, `NewTabPage.tsx:17-27`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkPalette {
    Green,
    Plum,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Neutral,
}

impl MarkPalette {
    /// The sun, back hill and front hill colours, the main colour of each `ntp-mark-*.png`.
    pub fn colours(self) -> [&'static str; 3] {
        match self {
            MarkPalette::Green => ["#F7B92B", "#728D4A", "#184233"],
            MarkPalette::Plum => ["#F7B92B", "#BB91A3", "#553644"],
            MarkPalette::Blue => ["#F7B92B", "#719EBC", "#204157"],
            MarkPalette::Purple => ["#F7B92B", "#8F8CB0", "#36344E"],
            MarkPalette::Pink => ["#F7B92B", "#C6919B", "#5E373E"],
            MarkPalette::Red => ["#F7B92B", "#BB7B7E", "#562729"],
            MarkPalette::Orange => ["#F3D06F", "#C98C73", "#603321"],
            MarkPalette::Yellow => ["#F3E8C8", "#CFAF69", "#654C19"],
            MarkPalette::Neutral => ["#F7B92B", "#9D9D9D", "#3F3F3F"],
        }
    }
}

/// `NewTabPage.tsx:132`: the set of the profile colour, the neutral set for `incognito`, else green.
pub fn mark_palette(profile_color: Option<&str>) -> MarkPalette {
    match profile_color {
        Some("plum") => MarkPalette::Plum,
        Some("blue") => MarkPalette::Blue,
        Some("purple") => MarkPalette::Purple,
        Some("pink") => MarkPalette::Pink,
        Some("red") => MarkPalette::Red,
        Some("orange") => MarkPalette::Orange,
        Some("yellow") => MarkPalette::Yellow,
        Some("neutral" | "incognito") => MarkPalette::Neutral,
        _ => MarkPalette::Green,
    }
}

/// The mark of one tab's page: its palette, whether its intro played before this page, whether the rest shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkState {
    pub palette: MarkPalette,
    pub intro_played: bool,
    pub rest_shown: bool,
}

/// The facts of the window that the page reads.
pub trait PageWindow {
    /// The window is private (`w?.kind === "private"`).
    fn incognito(&self) -> bool;
    /// The profile colour of the window's theme.
    fn profile_color(&self) -> Option<&str>;
    /// Onboarding owns this window.
    fn onboarding(&self) -> bool;
}

/// The placeholder window: a normal window of the default profile (plum, `theme.ts:203`) with no onboarding.
pub struct DemoWindow;

impl PageWindow for DemoWindow {
    fn incognito(&self) -> bool {
        false
    }

    fn profile_color(&self) -> Option<&str> {
        Some("plum")
    }

    fn onboarding(&self) -> bool {
        false
    }
}

/// The power-up band (`PowerUp`, ANIMATIONS A-179): its palette, or `None` for no band.
pub trait PowerUp {
    fn palette(&self) -> Option<Vec<Color>>;
}

/// The placeholder band: no palette, so nothing draws.
pub struct NoPowerUp;

impl PowerUp for NoPowerUp {
    fn palette(&self) -> Option<Vec<Color>> {
        None
    }
}

/// The values that outlive one page: `introPlayed`, `lastSize` and the mark of each tab.
#[derive(Default)]
pub struct PageCache {
    intro_played: HashSet<String>,
    last_size: Option<(PageSize, PageSize)>,
    marks: HashMap<String, MarkState>,
}

thread_local! {
    static CACHE: RefCell<PageCache> = RefCell::default();
}

impl PageCache {
    /// `useState(lastSize...)` and `setSize` (`NewTabPage.tsx:58-62`): the measured size, else the cached size
    /// when the card size is unchanged. A measured size is cached with its card.
    fn size(&mut self, measured: Option<PageSize>, card: Option<PageSize>) -> Option<PageSize> {
        match (measured, card) {
            (Some(size), Some(card)) => {
                self.last_size = Some((card, size));
                Some(size)
            }
            (Some(size), None) => Some(size),
            (None, _) => self
                .last_size
                .filter(|(cached, _)| card.is_none_or(|card| card == *cached))
                .map(|(_, size)| size),
        }
    }

    /// The mark of `tab`: the first page of a tab plays the intro and marks it played (`NewTabPage.tsx:66-83`).
    fn mark(&mut self, tab: &str, palette: MarkPalette) -> MarkState {
        let intro_played = self.intro_played.contains(tab);
        self.intro_played.insert(tab.to_owned());
        let mark = self.marks.entry(tab.to_owned()).or_insert(MarkState {
            palette,
            intro_played,
            rest_shown: !PLATFORM_FEATURES.new_tab_bar_first || intro_played,
        });
        mark.palette = palette;
        *mark
    }
}

/// The page of the route `new-tab`, under the toolbar row.
pub fn view<S: Host>(state: &S, cx: &mut Cx<S>) -> El {
    new_tab_page(state, cx, &DemoWindow, true)
}

/// `NewTabPage` (`NewTabPage.tsx:52-163`): `toolbar` is false when the page reaches under the toolbar row.
pub fn new_tab_page<S: Host>(
    state: &S,
    cx: &mut Cx<S>,
    window: &dyn PageWindow,
    toolbar: bool,
) -> El {
    let measured = cx.layout(PAGE_KEY).map(PageSize::of);
    let card = cx.layout("card").map(PageSize::of);
    let tab = state
        .tabs()
        .into_iter()
        .find(|t| t.active)
        .map(|t| t.key)
        .unwrap_or_default();
    let Some(size) = CACHE.with(|c| c.borrow_mut().size(measured, card)) else {
        // The first pass draws one flex view that only reports its layout (`NewTabPage.tsx:96`).
        return el().key(PAGE_KEY).w_full().h_full();
    };
    let palette = if window.incognito() {
        MarkPalette::Neutral
    } else {
        mark_palette(window.profile_color())
    };
    let mark = CACHE.with(|c| c.borrow_mut().mark(&tab, palette));
    let onboarding = window.onboarding();
    let heading = !onboarding && window.incognito();
    let heading_height = if heading {
        cx.layout(incognito_heading::KEY).map_or(0.0, |r| r[3])
    } else {
        0.0
    };

    let width = bar_width(size.width);
    let x = (size.width / 2.0 - width / 2.0).max(14.0) + DIA_OFFSET;
    let under = if toolbar { 0.0 } else { TOOLBAR_ROWS[0].height };
    let top = bar_top(size.height, under, heading_height);

    let mut page = el().key(PAGE_KEY).w_full().h_full();
    if heading {
        page = page.child(incognito_heading::view(x, top, width, heading_height));
    }
    if mark.rest_shown {
        page = page.child(mark_view(
            &mark,
            size.width / 2.0 + DIA_OFFSET - MARK_SIZE / 2.0,
            top - MARK_ABOVE_BAR,
        ));
    }
    page = page.child(bar_box(state, &tab, &mark, x, top, width, onboarding));
    if mark.rest_shown {
        let bar = [x, top, width, BAR_HEIGHT];
        page = page.child(crate::ntp::cards::view(
            state,
            cx,
            [size.width, size.height],
            bar,
            window.incognito(),
        ));
    }
    page
}

/// The bar box (`NewTabPage.tsx:142-159`): the two shadow levels, the solid surface with the hero bar, and the
/// hairline border. Its first layout opens the hero bar and shows the rest.
fn bar_box<S: Host>(
    state: &S,
    tab: &str,
    mark: &MarkState,
    x: f32,
    top: f32,
    width: f32,
    onboarding: bool,
) -> El {
    let theme = use_theme();
    let content = if onboarding {
        el().w_full().h(BAR_HEIGHT - 2.0 * ntp_bar::CONTENT_INSET)
    } else {
        omnibox::view(state, BarVariant::Hero, bar::panel::HEIGHT, 0.0)
    };
    let mut surface = el()
        .w_full()
        .padding(ntp_bar::CONTENT_INSET)
        .fill(theme.roles.ntp_bar_solid)
        .radius(ntp_bar::RADIUS)
        .border(ntp_bar::BORDER, theme.roles.ntp_bar_border)
        .child(content);
    if mark.rest_shown {
        for level in ntp_bar::SHADOWS {
            surface = surface.box_shadow(level.rune());
        }
    }
    let tab = tab.to_owned();
    el().key(BAR_KEY)
        .absolute(x, top)
        .w(width)
        .child(surface)
        .on_layout_tx(move |s: &mut S, _, tx| {
            CACHE.with(|c| {
                if let Some(mark) = c.borrow_mut().marks.get_mut(&tab) {
                    mark.rest_shown = true;
                }
            });
            let bar = &mut s.ui_mut().bar;
            if !onboarding && !bar.mounted {
                bar.open(true, &tab, "", (tx.clock() * 1000.0) as u64);
            }
        })
}

/// The sun disc: centre (56, 41), 24 points across, in the 100 point image.
const SUN: [f32; 3] = [44.0, 29.0, 24.0];
/// The back hill, traced from `ntp-mark-back.png`.
const BACK: [[f32; 2]; 22] = [
    [3.0, 69.0],
    [8.5, 56.0],
    [13.5, 50.0],
    [18.5, 47.0],
    [23.5, 45.0],
    [28.5, 45.0],
    [33.5, 46.0],
    [38.5, 49.0],
    [43.5, 53.0],
    [53.5, 59.0],
    [63.5, 63.0],
    [73.5, 68.0],
    [83.5, 73.0],
    [95.5, 79.0],
    [96.0, 84.0],
    [94.0, 90.0],
    [89.0, 96.0],
    [79.0, 99.0],
    [19.0, 99.0],
    [14.0, 97.0],
    [9.0, 93.0],
    [4.0, 82.0],
];
/// The front hill, traced from `ntp-mark-front.png`.
const FRONT: [[f32; 2]; 25] = [
    [6.0, 87.0],
    [11.5, 83.0],
    [16.5, 80.0],
    [26.5, 76.0],
    [36.5, 71.0],
    [41.5, 68.0],
    [46.5, 65.0],
    [51.5, 61.0],
    [56.5, 60.0],
    [61.5, 57.0],
    [66.5, 54.0],
    [71.5, 52.0],
    [81.5, 52.0],
    [86.5, 54.0],
    [91.5, 58.0],
    [96.5, 70.0],
    [97.0, 82.0],
    [92.0, 94.0],
    [87.0, 98.0],
    [82.0, 99.0],
    [77.0, 100.0],
    [22.0, 100.0],
    [17.0, 99.0],
    [12.0, 97.0],
    [7.0, 91.0],
];

/// The mark clip box (`NewTabPage.tsx:118-141`): 100 points wide and 84.1 high above the bar, its three layers
/// rising from their `MARK_LAYERS` offsets in the intro.
fn mark_view(mark: &MarkState, left: f32, top: f32) -> El {
    let [sun, back, front] = mark.palette.colours().map(color);
    let intro = !mark.intro_played && motion_allowed();
    // `MARK_LAYERS` (`NewTabPage.tsx:30-36`): x offset, y offset and delay in seconds; the sun drifts too.
    let rise = |layer: El, dx: f32, dy: f32, delay: f32| {
        let layer = layer.absolute(0.0, 0.0).size(MARK_SIZE, MARK_SIZE);
        if !intro {
            return layer.transition(Transition::none());
        }
        let spring = springs::SMOOTH.rune();
        layer
            .transition(Transition::offset(dx, dy).springs(SpringPair::new(spring, Spring::NONE)))
            .enter_delay(delay)
    };
    let sun_disc = el().child(
        el().absolute(SUN[0], SUN[1])
            .size(SUN[2], SUN[2])
            .radius(SUN[2] / 2.0)
            .fill(sun),
    );
    el().key("ntp-mark")
        .absolute(left, top)
        .size(MARK_SIZE, MARK_ABOVE_BAR)
        .clip_rounded(0.0)
        .inert()
        .child(rise(sun_disc, SUN_DRIFT, 56.0, 0.25))
        .child(rise(canvas(Shape::new().fill(BACK, back)), 0.0, 40.5, 0.17))
        .child(rise(
            canvas(Shape::new().fill(FRONT, front)),
            0.0,
            34.0,
            0.08,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_follows_the_profile_colour() {
        assert_eq!(mark_palette(Some("blue")), MarkPalette::Blue);
        assert_eq!(mark_palette(Some("incognito")), MarkPalette::Neutral);
        assert_eq!(mark_palette(None), MarkPalette::Green);
        assert_eq!(mark_palette(Some("teal")), MarkPalette::Green);
    }

    #[test]
    fn the_size_cache_holds_only_for_the_same_card() {
        let mut cache = PageCache::default();
        let card = PageSize {
            width: 900.0,
            height: 700.0,
        };
        let page = PageSize {
            width: 880.0,
            height: 640.0,
        };
        assert_eq!(cache.size(None, Some(card)), None);
        assert_eq!(cache.size(Some(page), Some(card)), Some(page));
        assert_eq!(cache.size(None, Some(card)), Some(page));
        let resized = PageSize {
            width: 1000.0,
            height: 700.0,
        };
        assert_eq!(cache.size(None, Some(resized)), None);
    }
}
