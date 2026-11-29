// Ria original, no Ardia source.
//! The media players (`components/media`): the mini player of a pinned tab's hover card, the sidebar player and the
//! capture badges on a tab icon, drawn against the placeholder media store of [`fixture`] (`RIA_OPEN=media-players`).

pub mod fixture;
pub mod hover_player;
pub mod marquee;
pub mod mini_player;
pub mod sidebar_player;
pub mod tab_badges;
pub mod tokens;

use ria_state::browser::SidebarSide;
use ria_state::kernel::Number;
use ria_state::sidebar::Anchor;
use rune::{Cx, El, col, el, row, text};

use crate::host::Host;
use crate::sidebar::kit::hover::HoverCardFrame;
use crate::ui::theme::look::{TypeSize, text_style};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::space;

/// The width of the sidebar the screen draws the players in.
const SIDEBAR_WIDTH: f32 = 260.0;
/// The pinned tab row a hover card anchors to.
const ROW: f32 = 40.0;

fn section(title: &str, body: El) -> El {
    col()
        .gap(space::M)
        .child(
            text(title.to_owned())
                .font(text_style(TypeSize::Caption))
                .color(use_theme().text_secondary),
        )
        .child(body)
}

/// A pinned tab icon and its hover player, as the sidebar shows them.
fn hover_demo<S: Host>(tab: &fixture::MediaTab) -> Option<El> {
    let anchor = Anchor {
        x: Number(0.0),
        y: Number(0.0),
        width: Number(f64::from(ROW)),
        height: Number(f64::from(ROW)),
    };
    let frame = HoverCardFrame {
        side: SidebarSide::Left,
        window_width: 1200.0,
        sidebar_edge: ROW,
    };
    let card = hover_player::hover_player::<S>(tab, &anchor, frame, |_| {})?;
    let icon = el()
        .size(ROW, ROW)
        .center()
        .child(mini_player::tab_favicon(tab, 16.0));
    Some(
        el().size(ROW + 8.0 + mini_player::MINI_PLAYER_WIDTH, 96.0)
            .child(icon)
            .child(card),
    )
}

/// The screen of the media players: each player and badge state of the fixture.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let tabs = fixture::read(|p| p.tabs.clone());
    let cards = tabs.iter().filter_map(hover_demo::<S>);
    let sidebar = sidebar_player::sidebar_player_tab().map_or_else(
        || vec![text("No media in the sidebar".to_owned()).font(text_style(TypeSize::Small))],
        |tab| {
            ["collapsed", "expanded"]
                .into_iter()
                .filter_map(|state| {
                    let player = sidebar_player::sidebar_player::<S>(
                        state,
                        &tab,
                        SIDEBAR_WIDTH,
                        true,
                        state == "expanded",
                    )?;
                    Some(
                        col()
                            .gap(space::XS)
                            .child(text(state.to_owned()).font(text_style(TypeSize::Tiny)))
                            .child(player),
                    )
                })
                .collect()
        },
    );
    let badges = tabs.iter().map(|t| {
        let icon = el()
            .size(16.0, 16.0)
            .child(mini_player::tab_favicon(t, 16.0));
        row()
            .gap(space::S)
            .items_center()
            .child(icon)
            .children(tab_badges::tab_badges(t, 16.0, None))
            .child(
                text(t.title.clone())
                    .font(text_style(TypeSize::Small))
                    .color(use_theme().text_primary),
            )
    });
    col()
        .padding(space::XXL)
        .gap(space::XXL)
        .child(section("Mini player", col().gap(space::L).children(cards)))
        .child(section(
            "Sidebar player",
            row().gap(space::XXL).items_end().children(sidebar),
        ))
        .child(section(
            "Tab capture badges",
            col().gap(space::S).children(badges),
        ))
}
