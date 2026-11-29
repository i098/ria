// Ria original, no Ardia source.

//! The placeholder store of the window card: what `ContentCard.tsx` reads from the browser, window, settings and
//! split stores. [`CardStore`] is the store the card reads; a later `ria-state` window module replaces
//! [`PlaceholderCard`] behind it. [`chrome_of`], [`pane_bars`] and [`pane_rects`] are functions over the trait.
//!
//! `RIA_CARD` seeds the placeholder once, for a proof render: a comma list of `single` (one tab, no split),
//! `stacked` (a split of three panes), `sidebar` (tabs and address in the sidebar), `small`, `minimal`, `auto-hide`
//! (hide the toolbar while scrolling), `fullscreen` (the active tab shows full screen), `frameless` (no card inset),
//! `developer`, `compact`, `bar-always`, `empty` (the single tab has no page), `light` and `dark`.

use std::cell::RefCell;

use ria_state::shared::window_chrome::caption_room;
use ria_state::shared::window_layout::CARD_INSET;

use super::chrome::{CardChrome, ChromeFacts, PaneBar, PaneFacts, card_chrome, pane_bar};
use super::geometry::Rect;
use super::pane_layout::{PaneInput, PaneLayout, pane_layout};
use crate::split_view::placeholder::{SplitSource, SplitTab, SplitView, WINDOW};

/// `tabLayoutOf` (`state/windows/layout.ts`): where the tabs show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabLayout {
    #[default]
    Top,
    Sidebar,
}

/// `BookmarksBarMode` (`state/bookmarks`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarMode {
    Always,
    #[default]
    NewTab,
    Never,
}

/// The rect of the card in window points, for popover placement (`setCardAnchor`, `ContentCard.tsx:118-120`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardAnchor {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// The shape of the window root (`windowRootShape`, `ContentCard.tsx:122-128`): its corner radius and size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowShape {
    pub radius: f32,
    pub width: f32,
    pub height: f32,
}

/// The store the card reads.
pub trait CardStore {
    /// The focused tab of the window.
    fn active_tab(&self) -> Option<String>;
    /// The split of the active tab.
    fn split(&self) -> Option<SplitView>;
    /// The tab that shows its page full screen.
    fn fullscreen_tab(&self) -> Option<String>;
    fn tab(&self, id: &str) -> Option<SplitTab>;
    fn tab_layout(&self) -> TabLayout;
    fn address_in_sidebar(&self) -> bool;
    fn small_window(&self) -> bool;
    fn minimalism(&self) -> bool;
    fn hide_while_scrolling(&self) -> bool;
    fn show_sidebar_button(&self) -> bool;
    fn bookmarks_bar_mode(&self) -> BarMode;
    fn interface_scale(&self) -> f64;
    fn window_full_screen(&self) -> bool;
    /// `usePageFrameInset`: the inset of the card from the window edge.
    fn page_frame_inset(&self) -> f64;
    /// `useCardCaptionRoom`: the room the window captions take at the right edge of the top pane.
    fn caption_room(&self) -> f32;
    /// `useDeveloperMode` of the active tab's address.
    fn developer_mode(&self) -> bool;
    /// `newTabOpensOf(settings) === "commandBar"`: a new tab shows an empty card under the command bar.
    fn new_tab_card(&self) -> bool;
    /// The tabs whose page stays mounted (`useMountedTabIds`).
    fn mounted(&self) -> Vec<String>;
    /// The tabs kept warm under the card (`useWarmPanes`).
    fn warm(&self) -> Vec<String>;
}

/// The window, settings and layout facts of the placeholder card.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderCard {
    pub split: bool,
    pub single_tab: String,
    pub fullscreen: bool,
    pub tab_layout: TabLayout,
    pub address_in_sidebar: bool,
    pub small_window: bool,
    pub minimalism: bool,
    pub hide_while_scrolling: bool,
    pub show_sidebar_button: bool,
    pub bar_mode: BarMode,
    pub interface_scale: f64,
    pub window_full_screen: bool,
    pub page_frame_inset: f64,
    pub developer_mode: bool,
    pub new_tab_card: bool,
    pub compact_toolbar: bool,
    /// The scene asked for a light or a dark card; `None` follows the system.
    pub dark: Option<bool>,
    /// The scene asked for the stacked split.
    pub stacked: bool,
    /// The measured size of the card: zero until the first layout (`ContentCard.tsx:64`).
    pub size: [f32; 2],
    /// Where the card sits in the window: `None` until the first measure (`ContentCard.tsx:65`).
    pub origin: Option<[f32; 2]>,
    pub window_shape: Option<WindowShape>,
    /// The tabs the new tab bar showed over once (`shownOver`, `newTabBar.ts:82`).
    pub shown_over: Vec<String>,
}

impl Default for PlaceholderCard {
    fn default() -> PlaceholderCard {
        PlaceholderCard {
            split: true,
            single_tab: "tab-1".into(),
            fullscreen: false,
            tab_layout: TabLayout::Top,
            address_in_sidebar: false,
            small_window: false,
            minimalism: false,
            hide_while_scrolling: false,
            show_sidebar_button: true,
            bar_mode: BarMode::NewTab,
            interface_scale: 1.0,
            window_full_screen: false,
            page_frame_inset: CARD_INSET,
            developer_mode: false,
            new_tab_card: true,
            compact_toolbar: false,
            dark: None,
            stacked: false,
            size: [0.0, 0.0],
            origin: None,
            window_shape: None,
            shown_over: Vec::new(),
        }
    }
}

/// What one `RIA_CARD` token sets on the card.
type SceneSet = fn(&mut PlaceholderCard);

/// The `RIA_CARD` tokens and what each sets on the card.
const SCENE: &[(&str, SceneSet)] = &[
    ("single", |c| c.split = false),
    ("stacked", |c| c.stacked = true),
    ("sidebar", PlaceholderCard::toggle_tab_layout),
    ("small", |c| c.small_window = true),
    ("minimal", |c| c.minimalism = true),
    ("auto-hide", |c| c.hide_while_scrolling = true),
    ("fullscreen", |c| c.fullscreen = true),
    ("frameless", |c| c.page_frame_inset = 0.0),
    ("developer", |c| c.developer_mode = true),
    ("compact", |c| c.compact_toolbar = true),
    ("bar-always", |c| c.bar_mode = BarMode::Always),
    ("empty", |c| c.single_tab = "tab-empty".into()),
    ("light", |c| c.dark = Some(false)),
    ("dark", |c| c.dark = Some(true)),
];

impl PlaceholderCard {
    /// The card of the `RIA_CARD` tokens (see the module notes).
    pub fn from_scene(tokens: &str) -> PlaceholderCard {
        let mut card = PlaceholderCard::default();
        for token in tokens.split(',').map(str::trim) {
            if let Some((_, apply)) = SCENE.iter().find(|(name, _)| *name == token) {
                apply(&mut card);
            }
        }
        card
    }

    /// `Show Tabs in Sidebar` (`toggleTabLayout`): the tabs and the address field move between the top strip and
    /// the sidebar, so the card drops or gets its toolbar.
    pub fn toggle_tab_layout(&mut self) {
        let sidebar = self.tab_layout == TabLayout::Top;
        self.tab_layout = if sidebar {
            TabLayout::Sidebar
        } else {
            TabLayout::Top
        };
        self.address_in_sidebar = sidebar;
    }
}

thread_local! {
    static CARD: RefCell<PlaceholderCard> =
        RefCell::new(PlaceholderCard::from_scene(&std::env::var("RIA_CARD").unwrap_or_default()));
}

/// Run `body` on the placeholder card of the UI thread.
// shortcut: one in-memory card per UI thread, replace with the ria-state window module when it lands.
pub fn with_card<R>(body: impl FnOnce(&mut PlaceholderCard) -> R) -> R {
    CARD.with(|card| body(&mut card.borrow_mut()))
}

/// The card the view reads: the placeholder facts over the window's split source.
pub struct CardSource<'a> {
    pub card: PlaceholderCard,
    pub splits: &'a dyn SplitSource,
}

impl<'a> CardSource<'a> {
    pub fn new(splits: &'a dyn SplitSource) -> CardSource<'a> {
        CardSource {
            card: with_card(|card| card.clone()),
            splits,
        }
    }
}

impl CardStore for CardSource<'_> {
    fn active_tab(&self) -> Option<String> {
        if self.card.split {
            self.splits.active_tab(WINDOW)
        } else {
            Some(self.card.single_tab.clone())
        }
    }

    fn split(&self) -> Option<SplitView> {
        self.card.split.then(|| self.splits.split(WINDOW)).flatten()
    }

    fn fullscreen_tab(&self) -> Option<String> {
        self.card.fullscreen.then(|| self.active_tab()).flatten()
    }

    fn tab(&self, id: &str) -> Option<SplitTab> {
        self.splits.tab(id)
    }

    fn tab_layout(&self) -> TabLayout {
        self.card.tab_layout
    }

    fn address_in_sidebar(&self) -> bool {
        self.card.address_in_sidebar
    }

    fn small_window(&self) -> bool {
        self.card.small_window
    }

    fn minimalism(&self) -> bool {
        self.card.minimalism
    }

    fn hide_while_scrolling(&self) -> bool {
        self.card.hide_while_scrolling
    }

    fn show_sidebar_button(&self) -> bool {
        self.card.show_sidebar_button
    }

    fn bookmarks_bar_mode(&self) -> BarMode {
        self.card.bar_mode
    }

    fn interface_scale(&self) -> f64 {
        self.card.interface_scale
    }

    fn window_full_screen(&self) -> bool {
        self.card.window_full_screen
    }

    fn page_frame_inset(&self) -> f64 {
        self.card.page_frame_inset
    }

    /// `cardCaptionRoom` (`state/windows/layout.ts:111-115`): the card reaches the captions when the tabs are not
    /// in a top strip.
    fn caption_room(&self) -> f32 {
        if self.card.tab_layout == TabLayout::Top || self.card.window_full_screen {
            0.0
        } else {
            caption_room(self.card.page_frame_inset, None, None) as f32
        }
    }

    fn developer_mode(&self) -> bool {
        self.card.developer_mode
    }

    fn new_tab_card(&self) -> bool {
        self.card.new_tab_card
    }

    fn mounted(&self) -> Vec<String> {
        let mut mounted = self.split().map(|s| s.tabs()).unwrap_or_default();
        if let Some(tab) = self.active_tab().filter(|tab| !mounted.contains(tab)) {
            mounted.push(tab);
        }
        mounted
    }

    fn warm(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `cardChrome` over the store (`ContentCard.tsx:84-87`).
pub fn chrome_of(card: &dyn CardStore) -> CardChrome {
    card_chrome(ChromeFacts {
        address_in_sidebar: card.address_in_sidebar(),
        small: card.small_window(),
        minimal: card.minimalism(),
        split: card.split().is_some(),
        fullscreen: card.fullscreen_tab().is_some(),
        hide_while_scrolling: card.hide_while_scrolling(),
    })
}

/// The panes of the card at `size` with the split `gap` (`usePaneLayout`, `ContentCard.tsx:82`).
pub fn pane_rects(card: &dyn CardStore, size: [f32; 2], gap: f32) -> PaneLayout {
    let active = card.active_tab();
    let split = card.split();
    let fullscreen = card.fullscreen_tab();
    let mounted = card.mounted();
    let warm = card.warm();
    pane_layout(PaneInput {
        active: active.as_deref(),
        split: split.as_ref(),
        fullscreen: fullscreen.as_deref(),
        size,
        gap,
        mounted: &mounted,
        warm: &warm,
        linger: None,
    })
}

/// The bar of each shown pane (`paneBar` with the facts of `ContentCard.tsx:93-96`).
pub fn pane_bars(card: &dyn CardStore, layout: &PaneLayout) -> Vec<(String, PaneBar)> {
    let chrome = chrome_of(card);
    let fullscreen = card.fullscreen_tab();
    layout
        .shown
        .iter()
        .map(|tab| {
            let lingering = layout.linger_id.as_deref() == Some(tab.as_str());
            let visible = layout.pane(tab).is_some() || (lingering && layout.linger_rect.is_some());
            let facts = PaneFacts {
                visible,
                fullscreen: fullscreen.as_deref() == Some(tab.as_str()),
                lingering,
            };
            (tab.clone(), pane_bar(chrome, facts))
        })
        .collect()
}

/// `measure` (`ContentCard.tsx:129-133`): keep the card's size and origin from its laid-out rect `[x, y, w, h]` in
/// window points, and the window shape (`measureWindowShape`, `:122-126`) of a window `window` points large.
pub fn measure(rect: [f32; 4], window: [f32; 2], radius: f32) {
    with_card(|card| {
        card.size = [rect[2], rect[3]];
        card.origin = Some([rect[0], rect[1]]);
        card.window_shape = Some(WindowShape {
            radius,
            width: window[0],
            height: window[1],
        });
    });
}

/// `setCardAnchor` (`ContentCard.tsx:118-120`): the card rect for popover placement, once it has a size.
pub fn card_anchor() -> Option<CardAnchor> {
    with_card(|card| {
        let [x, y] = card.origin?;
        (card.size[0] > 0.0).then_some(CardAnchor {
            left: x,
            top: y,
            width: card.size[0],
            height: card.size[1],
        })
    })
}

/// The rect of `tab`'s pane, if it has one.
pub fn rect_of(layout: &PaneLayout, tab: &str) -> Option<Rect> {
    layout.pane(tab).or_else(|| {
        (layout.linger_id.as_deref() == Some(tab))
            .then_some(layout.linger_rect)
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_view::placeholder::PlaceholderSplits;

    #[test]
    fn the_scene_tokens_set_the_card() {
        let card = PlaceholderCard::from_scene("single, sidebar,auto-hide,light,frameless");
        assert!(!card.split);
        assert_eq!(card.tab_layout, TabLayout::Sidebar);
        assert!(card.address_in_sidebar && card.hide_while_scrolling);
        assert_eq!((card.dark, card.page_frame_inset), (Some(false), 0.0));
        assert_eq!(PlaceholderCard::from_scene(""), PlaceholderCard::default());
    }

    #[test]
    fn the_chrome_and_the_bars_follow_the_store() {
        let splits = PlaceholderSplits::default();
        let split_card = CardSource {
            card: PlaceholderCard::default(),
            splits: &splits,
        };
        assert_eq!(
            chrome_of(&split_card),
            CardChrome::Pane { auto_hide: false }
        );
        let layout = pane_rects(&split_card, [1000.0, 600.0], 10.0);
        assert_eq!(layout.panes.len(), 2);
        assert!(
            pane_bars(&split_card, &layout)
                .iter()
                .all(|(_, bar)| *bar == PaneBar::Toolbar)
        );

        let mut card = PlaceholderCard::from_scene("single");
        let single = CardSource {
            card: card.clone(),
            splits: &splits,
        };
        assert_eq!(chrome_of(&single), CardChrome::Window { auto_hide: false });
        let layout = pane_rects(&single, [1000.0, 600.0], 10.0);
        assert_eq!(
            layout.pane("tab-1"),
            Some(Rect::new(0.0, 0.0, 1000.0, 600.0))
        );
        assert_eq!(single.caption_room(), 0.0);

        card.toggle_tab_layout();
        let sidebar = CardSource {
            card,
            splits: &splits,
        };
        assert_eq!(chrome_of(&sidebar), CardChrome::None);
        assert_eq!(
            sidebar.caption_room(),
            caption_room(CARD_INSET, None, None) as f32
        );
        let layout = pane_rects(&sidebar, [1000.0, 600.0], 10.0);
        assert_eq!(
            pane_bars(&sidebar, &layout),
            [("tab-1".to_owned(), PaneBar::None)]
        );
    }
}
