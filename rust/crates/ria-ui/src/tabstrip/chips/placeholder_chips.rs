// Ria original, no Ardia source.

//! The chips that `RIA_OPEN=tab-strip-chips` opens with: one selected chip on a site band, one hovered chip with
//! its hover card, one muted chip, one compact chip, and one grouped member with its away title.

use ria_state::shared::unread::unread_count;
use rune::Color;

use super::MAX_CHIP;
use super::state::{ChipTab, PlaceholderChips, StripUi};
use crate::sidebar::hover_card::placeholder::CardTab;
use crate::sidebar::kit::labels::AwayTitle;
use crate::sidebar::kit::tokens::GroupColor;
use crate::sidebar::rows::Muted;

/// The theme colour of the selected page: a dark navy, in linear channels.
const SITE: Color = Color {
    r: 0.010,
    g: 0.024,
    b: 0.060,
    a: 1.0,
};

fn tab(id: &str, title: &str, url: &str, width: f32) -> ChipTab {
    ChipTab {
        card: CardTab {
            id: id.into(),
            title: title.into(),
            url: url.into(),
            profile_id: "default".into(),
            ..CardTab::default()
        },
        width,
        ..ChipTab::default()
    }
}

/// The five chips of the placeholder strip.
pub fn placeholder_chips() -> PlaceholderChips {
    let selected = ChipTab {
        site: Some(SITE),
        ..tab(
            "selected",
            "Ria — the Rust browser",
            "https://github.com/i098/ria",
            MAX_CHIP,
        )
    };
    let hovered = ChipTab {
        unread: unread_count(3.0, false),
        ..tab(
            "hovered",
            "(3) Inbox — Mail",
            "https://mail.example.com/inbox",
            150.0,
        )
    };
    let muted = ChipTab {
        playing: true,
        mute: Some(Muted::Tab),
        ..tab(
            "muted",
            "Lo-fi beats to code to",
            "https://music.example.com/live",
            150.0,
        )
    };
    let compact = ChipTab {
        playing: true,
        ..tab("compact", "Podcast", "https://podcasts.example.com", 40.0)
    };
    let grouped = ChipTab {
        group: Some(GroupColor::Blue),
        struck: true,
        away: Some(AwayTitle {
            pinned: Some("Docs".into()),
            page: "Getting started".into(),
            renamed: false,
        }),
        ..tab(
            "grouped",
            "Getting started",
            "https://docs.example.com/start",
            140.0,
        )
    };
    PlaceholderChips {
        tabs: vec![selected, hovered, muted, compact, grouped],
        active: "selected".into(),
        ui: StripUi {
            hover: Some("hovered".into()),
            card: Some("hovered".into()),
            on_stage: true,
            animate_widths: true,
            ..StripUi::default()
        },
        ..PlaceholderChips::default()
    }
}
