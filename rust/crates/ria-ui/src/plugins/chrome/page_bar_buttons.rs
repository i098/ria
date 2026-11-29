// Ported from ardia apps/browser/src/components/plugins/PageBarButtons.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PageBarButtons` (PageBarButtons.tsx:43-76): the host action buttons of a page bar, in a row or in the address
//! field, with the developer bar tokens (`toolbar/tokens.ts:57-70`) and icons (`toolbar/developerIcons.ts`).
//!
//! Changes from Ardia:
//! - The icons are the alpha of the `@2x` developer bar images (`assets/developer-bar/*@2x.png`), kept here as one
//!   hex digit a pixel and drawn in the ink of the palette, as `tintedImage` draws the template images.
//! - The tooltips name the default key of their command (`Cmd::spec().keys`), as the downloads button does; a
//!   rebound key is not shown.
//! - The extension overflow button keeps the 28 point extension box of the regular toolbar row: Rune has two
//!   toolbar rows, not the 24 point developer row.
//! - The overflow button activates a picked extension without `mayActivate`: Rune's button takes a plain `fn`,
//!   which cannot carry the window, tab and document of the bar.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ria_state::plugins::PageBarButton;
use ria_state::shared::platform_features::PLATFORM_FEATURES;
use ria_state::shared::plugin_page_bar::HOST_ACTIONS;
use ria_state::splits::splits::split_view_available;
use rune::{Color, El, Pixels, el, row};

use super::fixture::{fixture, update};
use crate::commands::catalog::Cmd;
use crate::commands::shortcuts::with_shortcut;
use crate::extensions::toolbar::button::lit;
use crate::extensions::toolbar::overflow::OverflowButton;
use crate::ui::controls::button::{IconButton, icon_metrics};
use crate::ui::controls::{IconLook, IconPalette, IconSize};
use crate::ui::primitives::Divider;
use crate::ui::primitives::symbol::{tint_rgba, tinted_image_key};
use crate::ui::theme::{ToolbarPalette, use_theme, use_toolbar_row};

/// `DEVELOPER_ROW` (`toolbar/tokens.ts:57`): the row of a page bar.
pub const ROW_HEIGHT: f32 = 34.0;
pub const ROW_BUTTON: f32 = 24.0;
pub const ROW_BUTTON_RADIUS: f32 = 6.0;

/// `DEVELOPER_BAR` (`toolbar/tokens.ts:59-70`).
pub mod bar {
    pub const HEIGHT: f32 = super::ROW_HEIGHT;
    /// The opacity of the stripes in light and in dark ink.
    pub const STRIPE_LIGHT_INK: f32 = 0.025;
    pub const STRIPE_DARK_INK: f32 = 0.035;
    pub const URL_SIZE: f32 = 11.0;
    pub const DIVIDER_LENGTH: f32 = 14.0;
    pub const LEADING_EDGE: f32 = 7.0;
    pub const TRAILING_EDGE: f32 = 5.0;
    pub const URL_GAP: f32 = 6.0;
    pub const GROUP_GAP: f32 = 7.5;
    pub const GLYPH: f32 = 15.0;
    pub const EXTENSIONS_GLYPH: f32 = 14.0;
}

/// `DEVELOPER_BAR_ANCHOR` (`toolbarAnchors.ts:10`): the anchor slot of the overflow button of a page bar.
pub const DEVELOPER_BAR_ANCHOR: &str = "developerBar";

/// The look of the buttons: in the page bar row, or in the address field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Row,
    Field,
}

/// The name of a button (`HostAction`, or `"|"`).
pub fn name(button: PageBarButton) -> &'static str {
    match button {
        PageBarButton::Extensions => "extensions",
        PageBarButton::Split => "split",
        PageBarButton::Empty => "|",
        PageBarButton::Address => "address",
        PageBarButton::SiteControls => "siteControls",
        PageBarButton::CopyLink => "copyLink",
        PageBarButton::Console => "console",
        PageBarButton::Network => "network",
        PageBarButton::Inspect => "inspect",
    }
}

/// The title of a host action (`HOST_ACTIONS[b].title`).
fn title(button: PageBarButton) -> &'static str {
    let name = name(button);
    HOST_ACTIONS
        .iter()
        .find(|a| a.name == name)
        .map_or(name, |a| a.title)
}

/// `DEVTOOLS` (PageBarButtons.tsx:17).
const DEVTOOLS: [PageBarButton; 3] = [
    PageBarButton::Console,
    PageBarButton::Network,
    PageBarButton::Inspect,
];

/// `usable` (PageBarButtons.tsx:29-34): WebKit has no developer tools, the Network panel and split view need the
/// platform, and the address is drawn by the bar itself.
pub fn usable(action: PageBarButton, webkit: bool) -> bool {
    if DEVTOOLS.contains(&action) && webkit {
        return false;
    }
    match action {
        PageBarButton::Network => PLATFORM_FEATURES.dev_tools_panels,
        PageBarButton::Split => split_view_available(),
        _ => action != PageBarButton::Address,
    }
}

/// `trimmed` (PageBarButtons.tsx:36-41): no divider first, last or next to another.
pub fn trimmed(buttons: &[PageBarButton]) -> Vec<PageBarButton> {
    let mut out: Vec<PageBarButton> = Vec::new();
    for &b in buttons {
        if b != PageBarButton::Empty || out.last().is_some_and(|l| *l != PageBarButton::Empty) {
            out.push(b);
        }
    }
    while out.last() == Some(&PageBarButton::Empty) {
        out.pop();
    }
    out
}

/// The shortcut of a button's command (`useShortcutHint`, PageBarButtons.tsx:45).
fn hint(button: PageBarButton) -> Option<&'static str> {
    let cmd = match button {
        PageBarButton::CopyLink => Cmd::CopyUrl,
        PageBarButton::Console => Cmd::JavaScriptConsole,
        PageBarButton::Inspect => Cmd::InspectElements,
        _ => return None,
    };
    cmd.spec().keys.first().copied()
}

/// What a press runs before its host action: the address field focuses its pane (`onFocus`).
pub type OnFocus<S> = Rc<dyn Fn(&mut S)>;

/// A toolbar palette as the palette of an icon button.
pub fn icon_palette(palette: &ToolbarPalette) -> IconPalette {
    IconPalette {
        icon: palette.icon,
        icon_disabled: palette.icon_disabled,
        hover: palette.hover,
        pressed: palette.pressed,
    }
}

/// `PageBarButtons` (PageBarButtons.tsx:43-76).
pub fn page_bar_buttons<S: 'static>(
    window: &str,
    tab: &str,
    buttons: &[PageBarButton],
    palette: &ToolbarPalette,
    look: Look,
    active: Option<PageBarButton>,
    on_focus: Option<OnFocus<S>>,
) -> El {
    let theme = use_theme();
    let icons = icon_palette(palette);
    let webkit = fixture().tab(tab).is_some_and(|t| t.webkit);
    let shown: Vec<PageBarButton> = buttons
        .iter()
        .copied()
        .filter(|b| *b == PageBarButton::Empty || usable(*b, webkit))
        .collect();
    let children = trimmed(&shown).into_iter().enumerate().map(|(i, b)| {
        if b == PageBarButton::Empty {
            return Divider::new()
                .vertical()
                .length(bar::DIVIDER_LENGTH)
                .color(palette.divider)
                .build()
                .key(format!("divider-{i}"))
                .mx(bar::GROUP_GAP);
        }
        if b == PageBarButton::Extensions {
            return OverflowButton {
                slot: DEVELOPER_BAR_ANCHOR.into(),
                asset: Some(icon_pixels(PageBarButton::Extensions, palette.icon)),
                glyph: Some(bar::EXTENSIONS_GLYPH),
                ..OverflowButton::new(window, tab, Vec::new())
            }
            .build::<S>();
        }
        let key = format!("page-bar-{window}-{tab}-{}-{look:?}", name(b));
        let mut button = IconButton::new("info.circle")
            .look(match look {
                Look::Row => IconLook::Row,
                Look::Field => IconLook::Field,
            })
            .palette(icons)
            .active(active == Some(b))
            .tooltip(with_shortcut(title(b), hint(b)))
            .toolbar();
        if look == Look::Row {
            button.box_ = Some(ROW_BUTTON);
            button.radius = Some(ROW_BUTTON_RADIUS);
            button.glyph = Some(bar::GLYPH);
        }
        let glyph = icon_metrics(
            button.look,
            IconSize::Toolbar,
            &use_toolbar_row(),
            None,
            button.glyph,
            None,
        )
        .glyph;
        let button = button.child(
            el().pixels(&icon_pixels(b, palette.icon))
                .size(glyph, glyph)
                .inert(),
        );
        let (window, tab, on_focus) = (window.to_owned(), tab.to_owned(), on_focus.clone());
        button
            .build(
                &theme,
                &lit(&key),
                move |s: &mut S, _| {
                    if let Some(focus) = &on_focus {
                        focus(s);
                    }
                    update(|f| f.run_host_action(b, &window, &tab));
                },
                None,
            )
            .key(key)
    });
    row().center_y().children(children)
}

/// One developer bar image: 30 rows of 30 alpha digits, `.` for none.
type Mask = [&'static str; 30];

/// The `@2x` image of a button (`ICONS`, PageBarButtons.tsx:18-25, and `DEVELOPER_ICONS.extensions`).
fn mask(button: PageBarButton) -> &'static Mask {
    match button {
        PageBarButton::SiteControls => &INFO,
        PageBarButton::CopyLink => &LINK,
        PageBarButton::Console => &CONSOLE,
        PageBarButton::Network => &NETWORK,
        PageBarButton::Inspect => &INSPECT,
        PageBarButton::Split => &SPLIT,
        _ => &EXTENSIONS,
    }
}

/// The template RGBA of `mask`: white, with the alpha of each digit.
fn mask_rgba(mask: &Mask) -> Vec<u8> {
    mask.iter()
        .flat_map(|line| line.bytes())
        .flat_map(|d| {
            [
                255,
                255,
                255,
                ((d as char).to_digit(16).unwrap_or(0) * 17) as u8,
            ]
        })
        .collect()
}

thread_local! {
    static ICONS: RefCell<HashMap<String, Pixels>> = RefCell::new(HashMap::new());
}

/// The image of a button in `ink` (`tintedImage`), made once for each ink.
pub fn icon_pixels(button: PageBarButton, ink: Color) -> Pixels {
    ICONS.with(|icons| {
        icons
            .borrow_mut()
            .entry(tinted_image_key(Some(ink), name(button)))
            .or_insert_with(|| {
                let pixels = Pixels::new();
                pixels.set(30, 30, tint_rgba(&mask_rgba(mask(button)), ink));
                pixels
            })
            .clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use PageBarButton::*;

    #[test]
    fn dividers_are_trimmed_after_the_filter() {
        assert_eq!(
            trimmed(&[Empty, Empty, CopyLink, Empty, Empty, Console, Empty]),
            vec![CopyLink, Empty, Console]
        );
        assert!(trimmed(&[Empty, Empty]).is_empty());
    }

    #[test]
    fn webkit_hides_the_developer_tools_and_the_address_is_never_a_button() {
        assert!(!usable(Console, true) && !usable(Inspect, true) && !usable(Network, true));
        assert!(usable(Console, false) && usable(CopyLink, true) && usable(Extensions, true));
        assert!(!usable(Address, false));
        assert_eq!(usable(Split, false), split_view_available());
    }

    #[test]
    fn every_mask_is_30_by_30_hex() {
        for b in [
            SiteControls,
            CopyLink,
            Console,
            Network,
            Inspect,
            Split,
            Extensions,
        ] {
            assert!(
                mask(b)
                    .iter()
                    .all(|l| l.len() == 30 && l.chars().all(|c| c == '.' || c.is_ascii_hexdigit()))
            );
        }
    }
}

const INFO: Mask = [
    "..............................",
    "..............................",
    "...........27788762...........",
    ".........6cffffffffc6.........",
    ".......3cffffffffffffb3.......",
    "......6efffc844448cfffe5......",
    ".....6fffd4........4dfff5.....",
    "....3eff91..........19ffe3....",
    "....cff9.....9fb......9ffb....",
    "...6ffd1....4fff5.....1dff6...",
    "...cff4.....3fff3......4ffc...",
    "..2ffc.......5b6........cff2..",
    "..7ff8..................8ff6..",
    "..8ff4......1ab5........4ff8..",
    "..8ff4......4fff2.......4ff8..",
    "..8ff4......1cff7.......4ff8..",
    "..8ff4.......8ff8.......4ff8..",
    "..7ff8.......8ff8.......8ff6..",
    "..2ffc.......8ff8.......cff2..",
    "...cff4......7ffb......4ffc...",
    "...6ffd1.....3fff4....1dff6...",
    "....cff9......7ed1....9ffb....",
    "....3eff91..........19ffe3....",
    ".....6fffd4........4dfff5.....",
    "......6efffc844448cfffe5......",
    ".......3cffffffffffffb3.......",
    ".........6cffffffffc6.........",
    "...........27888862...........",
    "..............................",
    "..............................",
];
const LINK: Mask = [
    "..............................",
    "..............................",
    "..................57a761......",
    "................5dfffffe7.....",
    "...............6fffffffff9....",
    "..............6fffc645afff8...",
    ".............6fff9.....6ffe1..",
    "............6fff9.......aff6..",
    "...........3fff9........5ff8..",
    "...........2ff9...2.....4ffa..",
    "............23...6fc....6ff8..",
    "........32......6fff2...cff5..",
    ".......6ff2....6fff6...9ffd...",
    "......6fff3...6fff6...9fff5...",
    ".....6fff9...6fff6...9fff6....",
    "....6fff9...6fff6...9fff6.....",
    "...5fff9...6fff6...3fff6......",
    "...dff9...6fff6....2ff6.......",
    "..5ffc...2fff6......23........",
    "..8ff6....cf6...32............",
    "..aff4.....2...9ff2...........",
    "..8ff5........9fff3...........",
    "..6ffa.......9fff6............",
    "..1eff6.....9fff6.............",
    "...8fffa546cfff6..............",
    "....9fffffffff6...............",
    ".....8efffffd5................",
    "......168a85..................",
    "..............................",
    "..............................",
];
const CONSOLE: Mask = [
    "..............................",
    "..............................",
    "..............................",
    "..............................",
    "...6bbbbbbbbbbbbbbbbbbbbbb6...",
    "..5ffffffffffffffffffffffff5..",
    "..9ffffffffffffffffffffffff9..",
    "..bff4..................4ffb..",
    "..bff4..................4ffb..",
    "..bff4...1..............4ffb..",
    "..bff4..bf91............4ffb..",
    "..bff4..fffc2...........4ffb..",
    "..bff4..6effe4..........4ffb..",
    "..bff4...3dfff7.........4ffb..",
    "..bff4....1bfff5........4ffb..",
    "..bff4....1bfff5........4ffb..",
    "..bff4...3dfff7.........4ffb..",
    "..bff4..6effe4.18bbba5..4ffb..",
    "..bff4..fffc2..7fffffe..4ffb..",
    "..bff4..bf91...4fffffb..4ffb..",
    "..bff4...1......14443...4ffb..",
    "..bff4..................4ffb..",
    "..bff4..................4ffb..",
    "..9ffffffffffffffffffffffff9..",
    "..5ffffffffffffffffffffffff5..",
    "...6bbbbbbbbbbbbbbbbbbbbbb6...",
    "..............................",
    "..............................",
    "..............................",
    "..............................",
];
const INSPECT: Mask = [
    "..............................",
    "..............................",
    "...........27788762...........",
    ".........6cffffffffc6.........",
    ".......3cffffffffffffb3.......",
    "......6efffd89ff98dfffe5......",
    ".....6fffd4..8ff8..4dfff5.....",
    "....3eff9....8ff8....9ffe3....",
    "....cff9.....6ff6.....9ffb....",
    "...6ffd......1aa1.....1dff6...",
    "...cff4................4ffc...",
    "..2ffd..................dff2..",
    "..7ff8..................8ff6..",
    "..8ff97761..........16779ff8..",
    "..8ffffffa..........affffff8..",
    "..8ffffffa..........affffff8..",
    "..8ff98861..........16889ff8..",
    "..7ff8..................8ff6..",
    "..2ffd..................dff2..",
    "...cff4................4ffc...",
    "...6ffd......1aa1.....1dff6...",
    "....cff9.....6ff6.....9ffb....",
    "....3eff9....8ff8...19ffe3....",
    ".....6fffd4..8ff8..4dfff5.....",
    "......6efffd79ff97dfffe5......",
    ".......3cffffffffffffb3.......",
    ".........6cffffffffc6.........",
    "...........27888862...........",
    "..............................",
    "..............................",
];
const NETWORK: Mask = [
    "..............................",
    "..............................",
    "...........27788762...........",
    ".........6cffffffffc6.........",
    ".......3cffffffffffffb3.......",
    "......6efffeffffffefffe5......",
    ".....6fffd6dff77ffd6dfff5.....",
    "....3eff9.7ffb..bff7.9ffe3....",
    "....cff9..dff4..4ffd..9ffb....",
    "...6ffd1.3ffb....cff3.1dff6...",
    "...cff5..8ff6....7ff8..5ffc...",
    "..2ffd...bff2....3ffb...dff2..",
    "..7ff8...eff......ffe...8ff6..",
    "..8ffa777ffd777777dff777aff8..",
    "..8ffffffffffffffffffffffff8..",
    "..8ffffffffffffffffffffffff8..",
    "..8ffa888ffd888888dff888aff8..",
    "..7ff8...eff......ffe...8ff6..",
    "..2ffd...bff3....2ffb...dff2..",
    "...cff5..8ff6....6ff8..5ffc...",
    "...6ffd1.3ffc....bff3.1dff6...",
    "....cff9..dff4..4ffd..9ffb....",
    "....3eff9.7ffb..bff619ffe3....",
    ".....6fffd6dff77ffd6dfff5.....",
    "......6efffeffffffefffe5......",
    ".......3cffffffffffffb3.......",
    ".........6cffffffffc6.........",
    "...........27888862...........",
    "..............................",
    "..............................",
];
const EXTENSIONS: Mask = [
    "..............................",
    "..............5775............",
    "............3cffffc1..........",
    "...........1cffffffc..........",
    "...........7ffc56eff5.........",
    "...........aff3..6ff8.........",
    ".....19effffff2..4ffffffd8....",
    ".....9ffffffff4..8ffffffff7...",
    ".....bfffffffa1..2cfffffffb...",
    ".....bff................ffb...",
    ".....bff................ffb...",
    "....4cff...............4ffb...",
    "..7effff.............8ffffb...",
    ".8fffffe............bfffffa...",
    "2fff98b6...........5ffe99b3...",
    "7ff9...............8ff5.......",
    "8ff4...............bff1.......",
    "6ffa...............8ff7.......",
    "1effdbf8...........4fffccf5...",
    ".6ffffff............8fffffb...",
    "..4bffff.............5cfffb...",
    ".....bff................ffb...",
    ".....bff................ffb...",
    ".....bff................ffb...",
    ".....bffffffffffffffffffffa...",
    ".....8ffffffffffffffffffff6...",
    "......7bbbbbbbbbbbbbbbbba6....",
    "..............................",
    "..............................",
    "..............................",
];
const SPLIT: Mask = [
    "..............................",
    "..............................",
    "..............................",
    "..............................",
    ".....7bbbbbbbbbbbbbbbbbb7.....",
    "....8ffffffffffffffffffff8....",
    "....bffffffffffffffffffffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bff......8ff8......ffb....",
    "....bffffffffffffffffffffb....",
    "....8ffffffffffffffffffff8....",
    ".....8bbbbbbbbbbbbbbbbbb8.....",
    "..............................",
    "..............................",
    "..............................",
    "..............................",
];
