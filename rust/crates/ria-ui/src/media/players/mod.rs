// Ria original, no Ardia source.
//! The media players (`components/media`): the mini player of a pinned tab's hover card, the sidebar player and the
//! capture badges on a tab icon, drawn against the placeholder media store of [`fixture`] (`RIA_OPEN=media-players`).

pub mod fixture;
pub mod marquee;
pub mod mini_player;
pub mod tab_badges;
pub mod tokens;

use rune::{Cx, El, col, el, row, text};

use crate::host::Host;
use crate::ui::theme::look::{TypeSize, text_style};
use crate::ui::theme::scope::use_theme;
use crate::ui::theme::tokens::space;

fn section(title: &str, body: El) -> El {
    col().gap(space::M).child(text(title.to_owned()).font(text_style(TypeSize::Caption)).color(use_theme().text_secondary)).child(body)
}

/// The screen of the media players: each player and badge state of the fixture.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let tabs = fixture::read(|p| p.tabs.clone());
    let minis = tabs
        .iter()
        .filter(|t| fixture::read(|p| p.shows_mini_player(&t.id)))
        .filter_map(|t| {
            let id = t.id.clone();
            mini_player::mini_player::<S>(t, move |_| fixture::write(|p| p.back_to_tab(&id)))
        })
        .map(|m| el().radius(12.0).fill(tokens::media_tokens().background).child(m));
    let badges = tabs.iter().map(|t| {
        let icon = el().size(16.0, 16.0).child(mini_player::tab_favicon(t, 16.0));
        row().gap(space::S).items_center().child(icon).children(tab_badges::tab_badges(t, 16.0, None)).child(
            text(t.title.clone()).font(text_style(TypeSize::Small)).color(use_theme().text_primary),
        )
    });
    col()
        .padding(space::XXL)
        .gap(space::XXL)
        .child(section("Mini player", col().gap(space::L).children(minis)))
        .child(section("Tab capture badges", col().gap(space::S).children(badges)))
}
