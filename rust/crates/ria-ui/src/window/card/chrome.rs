// Ported from ardia apps/browser/src/components/window/paneChrome.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! Which toolbar the card draws (`cardChrome`), which bar each pane draws (`paneBar`), and when the developer bar
//! shows (`developerBarShown`).

/// `CardChrome` (`paneChrome.ts:1`): no toolbar, a toolbar in each pane, or one toolbar over the window's pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardChrome {
    None,
    Pane { auto_hide: bool },
    Window { auto_hide: bool },
}

impl CardChrome {
    fn auto_hide(self) -> bool {
        matches!(
            self,
            CardChrome::Pane { auto_hide: true } | CardChrome::Window { auto_hide: true }
        )
    }
}

/// The bar that an auto-hidden toolbar shows when it slides in (`paneChrome.ts:8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoHideBar {
    Pane,
    Window,
    Backdrop,
}

/// `PaneBar` (`paneChrome.ts:3-8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneBar {
    None,
    Toolbar,
    Backdrop,
    Spacer,
    AutoHide(Option<AutoHideBar>),
}

/// The facts `cardChrome` reads (`paneChrome.ts:10`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChromeFacts {
    pub address_in_sidebar: bool,
    pub small: bool,
    pub minimal: bool,
    pub split: bool,
    pub fullscreen: bool,
    pub hide_while_scrolling: bool,
}

/// `cardChrome` (`paneChrome.ts:10-13`).
pub fn card_chrome(o: ChromeFacts) -> CardChrome {
    if o.address_in_sidebar || o.small || o.minimal {
        return CardChrome::None;
    }
    let auto_hide = o.hide_while_scrolling;
    if o.split || o.fullscreen {
        CardChrome::Pane { auto_hide }
    } else {
        CardChrome::Window { auto_hide }
    }
}

/// The facts of one pane that `paneBar` reads (`paneChrome.ts:15`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaneFacts {
    pub visible: bool,
    pub fullscreen: bool,
    pub lingering: bool,
}

/// `paneBar` (`paneChrome.ts:15-24`).
pub fn pane_bar(chrome: CardChrome, pane: PaneFacts) -> PaneBar {
    if chrome == CardChrome::None || pane.fullscreen {
        return PaneBar::None;
    }
    let in_pane = matches!(chrome, CardChrome::Pane { .. });
    if chrome.auto_hide() {
        return PaneBar::AutoHide(match (pane.visible, in_pane, pane.lingering) {
            (false, _, _) => None,
            (true, true, _) => Some(AutoHideBar::Pane),
            (true, false, true) => Some(AutoHideBar::Backdrop),
            (true, false, false) => Some(AutoHideBar::Window),
        });
    }
    match (pane.visible, in_pane) {
        (false, _) => PaneBar::Spacer,
        (true, true) => PaneBar::Toolbar,
        (true, false) => PaneBar::Backdrop,
    }
}

/// `developerBarShown` (`paneChrome.ts:26-27`). Ardia shows the developer bar only where no toolbar draws
/// (`chrome.kind === "none"`), outside a small window and a full-screen tab.
pub fn developer_bar_shown(
    chrome: CardChrome,
    developer_mode: bool,
    small: bool,
    fullscreen: bool,
) -> bool {
    developer_mode && chrome == CardChrome::None && !small && !fullscreen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chrome_follows_the_window_facts() {
        let plain = ChromeFacts::default();
        assert_eq!(card_chrome(plain), CardChrome::Window { auto_hide: false });
        for none in [
            ChromeFacts {
                address_in_sidebar: true,
                ..plain
            },
            ChromeFacts {
                small: true,
                ..plain
            },
            ChromeFacts {
                minimal: true,
                split: true,
                ..plain
            },
        ] {
            assert_eq!(card_chrome(none), CardChrome::None);
        }
        assert_eq!(
            card_chrome(ChromeFacts {
                split: true,
                hide_while_scrolling: true,
                ..plain
            }),
            CardChrome::Pane { auto_hide: true }
        );
        assert_eq!(
            card_chrome(ChromeFacts {
                fullscreen: true,
                ..plain
            }),
            CardChrome::Pane { auto_hide: false }
        );
    }

    #[test]
    fn each_pane_gets_its_bar() {
        let shown = PaneFacts {
            visible: true,
            ..PaneFacts::default()
        };
        let hidden = PaneFacts::default();
        let window = CardChrome::Window { auto_hide: false };
        let pane = CardChrome::Pane { auto_hide: false };
        assert_eq!(pane_bar(CardChrome::None, shown), PaneBar::None);
        assert_eq!(
            pane_bar(
                pane,
                PaneFacts {
                    fullscreen: true,
                    ..shown
                }
            ),
            PaneBar::None
        );
        assert_eq!(pane_bar(pane, shown), PaneBar::Toolbar);
        assert_eq!(pane_bar(window, shown), PaneBar::Backdrop);
        assert_eq!(pane_bar(window, hidden), PaneBar::Spacer);
        let auto = CardChrome::Window { auto_hide: true };
        assert_eq!(pane_bar(auto, hidden), PaneBar::AutoHide(None));
        assert_eq!(
            pane_bar(auto, shown),
            PaneBar::AutoHide(Some(AutoHideBar::Window))
        );
        assert_eq!(
            pane_bar(
                auto,
                PaneFacts {
                    lingering: true,
                    ..shown
                }
            ),
            PaneBar::AutoHide(Some(AutoHideBar::Backdrop))
        );
        assert_eq!(
            pane_bar(CardChrome::Pane { auto_hide: true }, shown),
            PaneBar::AutoHide(Some(AutoHideBar::Pane))
        );
    }

    #[test]
    fn the_developer_bar_shows_only_without_a_toolbar() {
        assert!(developer_bar_shown(CardChrome::None, true, false, false));
        assert!(!developer_bar_shown(
            CardChrome::Window { auto_hide: false },
            true,
            false,
            false
        ));
        assert!(!developer_bar_shown(CardChrome::None, true, true, false));
        assert!(!developer_bar_shown(CardChrome::None, true, false, true));
        assert!(!developer_bar_shown(CardChrome::None, false, false, false));
    }
}
