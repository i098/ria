// Ria original, no Ardia source.

//! The facts a chip reads (`ChipStore`) and the placeholder store behind them.
//!
//! Ardia reads each fact through its own hook (`useTab`, `useIsActiveTab`, `useTabLive`, `useMuteState`,
//! `useTabUnread`, `useStruckTitle`, `rowAwayTitle`, `useTabGroupColor`, `useWebsiteBand`, `useTabCloseControl`,
//! `useChipHover`). [`ChipStore`] names them in one trait, so the `ria-state` tabs and unread modules can replace
//! [`PlaceholderChips`] without a change in a view. The strip interaction state (hover, card, drag, press) is
//! [`StripUi`]: Ardia keeps it in `state/tabs/stripHover.ts` and `state/drag/tabDrag.ts`.

use std::cell::RefCell;
use std::collections::HashMap;

use ria_state::shared::unread::Unread;
use rune::Color;

use crate::sidebar::hover_card::placeholder::CardTab;
use crate::sidebar::kit::labels::AwayTitle;
use crate::sidebar::kit::tokens::GroupColor;
use crate::sidebar::rows::Muted;
use crate::sidebar::rows::placeholder::CloseControl;
use crate::ui::controls::Lit;
use crate::ui::motion::{Press, PressScale};

/// What a chip reads about one tab.
pub trait ChipStore {
    /// The tabs of the strip, in order.
    fn ids(&self) -> Vec<String>;
    /// `useTab(tabId)`: the tab as its hover card reads it.
    fn tab(&self, id: &str) -> Option<CardTab>;
    /// `useIsActiveTab(tabId)`.
    fn is_active(&self, id: &str) -> bool;
    /// `useTabLive(tabId, l => l.playingAudio)`.
    fn playing_audio(&self, id: &str) -> bool;
    /// `useMuteState(tabId)`.
    fn mute_state(&self, id: &str) -> Option<Muted>;
    /// `useTabUnread(tabId)`.
    fn unread(&self, id: &str) -> Option<Unread>;
    /// `useStruckTitle(tabId)`.
    fn struck(&self, id: &str) -> bool;
    /// `rowAwayTitle(tab)`.
    fn away_title(&self, id: &str) -> Option<AwayTitle>;
    /// `useTabGroupColor(tabId)`: `None` when the tab is in no group.
    fn group_colour(&self, id: &str) -> Option<GroupColor>;
    /// The theme colour of the page, when "Extend website color" is on and minimalism is off (`useWebsiteBand`).
    fn site_colour(&self, id: &str) -> Option<Color>;
    /// `useTabCloseControl(tabId)`.
    fn close_control(&self, id: &str) -> CloseControl;
    /// The width of the chip, from the fit of the strip.
    fn width(&self, id: &str) -> f32;
    /// The chip under the pointer (`useChipHover`).
    fn chip_hover(&self) -> Option<String>;
    /// A grouped member can hide in its group (`tuck`).
    fn tuckable(&self, id: &str) -> bool;
}

/// One tab of the placeholder store.
#[derive(Clone, Debug, Default)]
pub struct ChipTab {
    pub card: CardTab,
    pub playing: bool,
    pub mute: Option<Muted>,
    pub unread: Option<Unread>,
    pub struck: bool,
    pub away: Option<AwayTitle>,
    pub group: Option<GroupColor>,
    pub site: Option<Color>,
    pub width: f32,
}

/// A drag of a chip (`state/drag/tabDrag.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChipDrag {
    pub id: String,
    pub dx: f32,
    pub dy: f32,
}

/// The interaction state of the strip.
#[derive(Clone, Default)]
pub struct StripUi {
    /// The chip under the pointer, at once (the hover fill and the close button).
    pub hover: Option<String>,
    /// The chip whose hover card shows (`stripHover.ts`), after the show delay.
    pub card: Option<String>,
    /// A press hides the card of its chip until the pointer leaves it (`stripChipPressed`).
    pub pressed: Option<String>,
    /// The strip is on stage; an offstage strip takes no hover (`reachableHover.ts`).
    pub on_stage: bool,
    pub drag: Option<ChipDrag>,
    /// `useTabDrag(d => d.overWindow === windowId)`: a dragged tab is over this window as a drop target.
    pub drop_over: bool,
    /// Another window's tab aims at this slot (`useIncomingTab`): the slot and the chip width.
    pub incoming: Option<(usize, f32)>,
    /// The pointer is over the new tab pair: its chevron takes the secondary ink.
    pub new_tab_hover: bool,
    /// The width of each chip changes with a toggle animation (`strip.current.animateWidths`).
    pub animate_widths: bool,
    /// The press scale of each chip and each mute toggle, by key.
    pub presses: HashMap<String, Press>,
    /// The lit flag of each button, by key.
    pub lits: HashMap<String, Lit>,
}

impl StripUi {
    pub fn press(&mut self, key: &str, scale: f32) -> Press {
        self.presses
            .entry(key.to_owned())
            .or_insert_with(|| PressScale::new(true, scale))
            .clone()
    }

    pub fn lit(&mut self, key: &str) -> Lit {
        self.lits
            .entry(key.to_owned())
            .or_insert_with(|| Lit::new(false))
            .clone()
    }
}

/// A tab that the strip closed, for the overflow menu.
#[derive(Clone, Debug)]
pub struct Closed {
    pub tab: ChipTab,
    pub at: usize,
}

/// The placeholder store: the tabs of one window, the active tab and the closed tabs.
#[derive(Clone, Default)]
pub struct PlaceholderChips {
    pub tabs: Vec<ChipTab>,
    pub active: String,
    pub closed: Vec<Closed>,
    /// The "Open new tabs in the New Tab bar" setting (`toggleNewTabBar`).
    pub new_tab_bar: bool,
    /// The strip is a floating strip (`FloatingStrip`).
    pub floating: bool,
    pub ui: StripUi,
    next: usize,
}

impl PlaceholderChips {
    fn get(&self, id: &str) -> Option<&ChipTab> {
        self.tabs.iter().find(|t| t.card.id == id)
    }

    /// `selectTab`.
    pub fn select(&mut self, id: &str) {
        if self.get(id).is_some() {
            self.active = id.to_owned();
        }
    }

    /// `pressTabClose`: close the tab; the next tab, else the previous one, becomes active.
    pub fn close(&mut self, id: &str) {
        let Some(at) = self.tabs.iter().position(|t| t.card.id == id) else {
            return;
        };
        let tab = self.tabs.remove(at);
        self.closed.push(Closed { tab, at });
        if self.active == id {
            let next = self.tabs.get(at).or_else(|| self.tabs.last());
            self.active = next.map(|t| t.card.id.clone()).unwrap_or_default();
        }
        for slot in [&mut self.ui.hover, &mut self.ui.card, &mut self.ui.pressed] {
            if slot.as_deref() == Some(id) {
                *slot = None;
            }
        }
    }

    /// A grouped member hides in its group (`tuck`): it leaves the strip but stays open.
    pub fn tuck(&mut self, id: &str) {
        self.tabs.retain(|t| t.card.id != id);
        if self.ui.hover.as_deref() == Some(id) {
            self.ui.hover = None;
        }
    }

    /// `toggleMute(tabId)`: a muted tab or site unmutes, else the tab mutes.
    pub fn toggle_mute(&mut self, id: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.card.id == id) {
            tab.mute = match tab.mute {
                Some(_) => None,
                None => Some(Muted::Tab),
            };
        }
    }

    /// `newTab(windowId)`: a new active tab at the end of the strip.
    pub fn new_tab(&mut self) {
        self.next += 1;
        let id = format!("new-{}", self.next);
        self.tabs.push(ChipTab {
            card: CardTab {
                id: id.clone(),
                title: "New Tab".into(),
                url: "ardia://newtab".into(),
                profile_id: "default".into(),
                ..CardTab::default()
            },
            width: super::MAX_CHIP,
            ..ChipTab::default()
        });
        self.active = id;
    }

    /// Restore a closed tab at its old place (`restoreClosed`).
    pub fn restore(&mut self, index: usize) {
        if index >= self.closed.len() {
            return;
        }
        let Closed { tab, at } = self.closed.remove(index);
        let id = tab.card.id.clone();
        self.tabs.insert(at.min(self.tabs.len()), tab);
        self.active = id;
    }

    /// Move a tab to `to` (`dropAt`).
    pub fn move_to(&mut self, id: &str, to: usize) {
        if let Some(from) = self.tabs.iter().position(|t| t.card.id == id) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to.min(self.tabs.len()), tab);
        }
    }
}

impl ChipStore for PlaceholderChips {
    fn ids(&self) -> Vec<String> {
        self.tabs.iter().map(|t| t.card.id.clone()).collect()
    }
    fn tab(&self, id: &str) -> Option<CardTab> {
        self.get(id).map(|t| t.card.clone())
    }
    fn is_active(&self, id: &str) -> bool {
        self.active == id
    }
    fn playing_audio(&self, id: &str) -> bool {
        self.get(id).is_some_and(|t| t.playing)
    }
    fn mute_state(&self, id: &str) -> Option<Muted> {
        self.get(id).and_then(|t| t.mute)
    }
    fn unread(&self, id: &str) -> Option<Unread> {
        self.get(id).and_then(|t| t.unread.clone())
    }
    fn struck(&self, id: &str) -> bool {
        self.get(id).is_some_and(|t| t.struck)
    }
    fn away_title(&self, id: &str) -> Option<AwayTitle> {
        self.get(id).and_then(|t| t.away.clone())
    }
    fn group_colour(&self, id: &str) -> Option<GroupColor> {
        self.get(id).and_then(|t| t.group)
    }
    fn site_colour(&self, id: &str) -> Option<Color> {
        self.get(id).and_then(|t| t.site)
    }
    fn close_control(&self, _id: &str) -> CloseControl {
        CloseControl::close()
    }
    fn width(&self, id: &str) -> f32 {
        self.get(id).map_or(0.0, |t| t.width)
    }
    fn chip_hover(&self) -> Option<String> {
        self.ui.hover.clone().filter(|_| self.ui.on_stage)
    }
    fn tuckable(&self, id: &str) -> bool {
        self.group_colour(id).is_some()
    }
}

thread_local! {
    static CHIPS: RefCell<Option<PlaceholderChips>> = const { RefCell::new(None) };
}

/// Run `f` on the store of this thread; the first call fills it with the placeholder chips.
pub fn with_chips<T>(f: impl FnOnce(&mut PlaceholderChips) -> T) -> T {
    CHIPS.with(|chips| {
        let mut chips = chips.borrow_mut();
        f(chips.get_or_insert_with(super::placeholder_chips::placeholder_chips))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> PlaceholderChips {
        super::super::placeholder_chips::placeholder_chips()
    }

    #[test]
    fn closing_the_active_tab_activates_its_right_neighbour_and_restore_puts_it_back() {
        let mut s = store();
        let ids = s.ids();
        let active = s.active.clone();
        let at = ids.iter().position(|id| *id == active).unwrap();
        s.close(&active);
        assert_eq!(s.active, ids[at + 1]);
        assert!(!s.ids().contains(&active));
        s.restore(s.closed.len() - 1);
        assert_eq!(s.ids(), ids);
        assert_eq!(s.active, active);
    }

    #[test]
    fn the_mute_toggle_unmutes_a_muted_tab_and_mutes_a_playing_one() {
        let mut s = store();
        let muted = s
            .ids()
            .into_iter()
            .find(|id| s.mute_state(id).is_some())
            .unwrap();
        s.toggle_mute(&muted);
        assert_eq!(s.mute_state(&muted), None);
        s.toggle_mute(&muted);
        assert_eq!(s.mute_state(&muted), Some(Muted::Tab));
    }

    #[test]
    fn an_offstage_strip_reports_no_hover() {
        let mut s = store();
        s.ui.hover = Some(s.active.clone());
        s.ui.on_stage = false;
        assert_eq!(s.chip_hover(), None);
    }
}
