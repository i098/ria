// Ported from ardia apps/browser/src/components/littleArdia/SmallChrome.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `SmallBar`, the compact bar of the small window and of the Peek bar, and `PageLabel`, the host and title of a
//! page in that bar.
//!
//! Changes from Ardia:
//! - `ToolbarRowContext` with `smallBarRow` is the hit of each button ([`small_bar_hit`]).
//! - A button's `onPress` gets the `Tx` too, as copying to the clipboard and closing the window need it.
//! - The field and the buttons are pinned by their left, right and top, as Ardia's absolute views are.
//! - `PageLabel` takes the room it has (`width`) for the 60 % cap of the host: Rune has no percent width.
//! - The title fades over the kit's `FADE_WIDTH`, not Ardia's 14 points.

use std::rc::Rc;

use ria_state::shared::url::page_host_label;
use ria_state::shared::window_layout::CARD_INSET;
use rune::{El, Tx, el, row};

use super::placeholder::TabRow;
use super::tokens::{
    SMALL_BAR_BUTTON, SMALL_BAR_GAP, SMALL_BAR_HEIGHT, SMALL_FIELD_GAP, SMALL_FIELD_HEIGHT,
    small_bar_hit,
};
use crate::favicon::PlaceholderFavicons;
use crate::favicon::favicon::{FaviconProps, favicon};
use crate::sidebar::address_bar::field_fill::load_fill;
use crate::ui::controls::Lit;
use crate::ui::controls::button::IconButton;
use crate::ui::primitives::{Text, symbol};
use crate::ui::theme::{RadiusName, WeightName, radius, space, use_theme};

/// The press handler of a bar button.
pub type OnPress<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// `SMALL_INSET`.
pub const SMALL_INSET: f32 = CARD_INSET as f32;

/// `SmallBarButton`.
pub struct SmallBarButton<S> {
    pub icon: &'static str,
    pub tooltip: String,
    /// A face drawn in place of the symbol of `icon`, for a glyph the kit's symbol table lacks.
    pub face: Option<El>,
    pub disabled: bool,
    pub on_press: OnPress<S>,
}

/// The parts of a `SmallBar`.
pub struct SmallBar<S> {
    pub height: f32,
    pub trailing_room: f32,
    pub field_left: f32,
    pub field: Option<El>,
    pub buttons: Vec<SmallBarButton<S>>,
    pub trailing: Vec<El>,
    /// Drawn first, under the field and the buttons.
    pub children: Vec<El>,
}

impl<S> SmallBar<S> {
    pub fn new(field_left: f32) -> Self {
        SmallBar {
            height: SMALL_BAR_HEIGHT,
            trailing_room: 0.0,
            field_left,
            field: None,
            buttons: Vec::new(),
            trailing: Vec::new(),
            children: Vec::new(),
        }
    }
}

impl<S: 'static> SmallBar<S> {
    /// The width the buttons and the trailing parts take, with their gaps.
    pub fn buttons_width(&self) -> f32 {
        let count = (self.buttons.len() + self.trailing.len()) as f32;
        count * SMALL_BAR_BUTTON + (count - 1.0).max(0.0) * SMALL_BAR_GAP
    }

    /// The right edge of the field, from the right of the bar.
    pub fn field_right(&self) -> f32 {
        SMALL_INSET + self.trailing_room + self.buttons_width() + SMALL_FIELD_GAP
    }

    pub fn build(self) -> El {
        let theme = use_theme();
        let mid = self.height / 2.0;
        let right = SMALL_INSET + self.trailing_room;
        let field_right = self.field_right();
        let mut bar = el().w_full().h(self.height).children(self.children);
        if let Some(field) = self.field {
            bar = bar.child(
                el().pin(
                    Some(self.field_left),
                    Some(mid - SMALL_FIELD_HEIGHT / 2.0),
                    Some(field_right),
                    None,
                )
                .h(SMALL_FIELD_HEIGHT)
                .child(field),
            );
        }
        let buttons = self.buttons.into_iter().map(|b| {
            let mut button = IconButton::new(b.icon)
                .hit(small_bar_hit())
                .toolbar()
                .disabled(b.disabled)
                .tooltip(b.tooltip);
            if let Some(face) = b.face {
                button = button.child(face);
            }
            let button = button.build(&theme, &Lit::new(true), |_: &mut S, _| {}, None);
            if b.disabled {
                return button;
            }
            let on_press = b.on_press;
            button.on_press_tx(move |s: &mut S, tx| on_press(s, tx))
        });
        bar.child(
            row()
                .pin(None, Some(mid - SMALL_BAR_BUTTON / 2.0), Some(right), None)
                .gap(SMALL_BAR_GAP)
                .children(buttons)
                .children(self.trailing),
        )
    }
}

/// `PageLabel`: the load fill, the page's icon, its host and its title. `width` is the room of the label, for the
/// 60 % cap of the host; `label` names the host to assistive tech.
pub fn page_label(tab: &TabRow, hovered: bool, label: Option<&str>, width: Option<f32>) -> El {
    let theme = use_theme();
    let has_url = !tab.url.is_empty();
    let insecure = tab.insecure && has_url;
    let host = if has_url {
        page_host_label(&tab.url).unwrap_or_default()
    } else {
        String::new()
    };
    let title = tab
        .custom_title
        .clone()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| tab.title.clone());
    let tile = radius(RadiusName::Tile);

    let mut label_row = row()
        .w_full()
        .h(SMALL_FIELD_HEIGHT)
        .items_center()
        .gap(space::M)
        .px(space::M)
        .radius(tile);
    if hovered {
        label_row = label_row.fill(theme.toolbar_hover);
    }
    if let Some(progress) = tab.loading {
        label_row = label_row.child(load_fill(&theme, progress));
    }
    let icon = if insecure {
        el().size(16.0, 16.0).center().child(symbol(
            "lock.open.trianglebadge.exclamationmark.fill",
            12.0,
            WeightName::Regular,
            theme.text_secondary,
        ))
    } else if has_url {
        let mut props = FaviconProps::new(tab.url.clone());
        props.favicon = tab.favicon.clone();
        props.profile_id = Some(tab.profile.clone());
        favicon(&*PlaceholderFavicons::themed(theme.dark), &props)
    } else {
        el().size(16.0, 16.0).center().child(symbol(
            "magnifyingglass",
            12.0,
            WeightName::Regular,
            theme.placeholder,
        ))
    };
    label_row = label_row.child(icon);
    if !has_url {
        return label_row.child(
            Text::new("Search or enter address")
                .lines(1)
                .tone(|r| r.placeholder)
                .build()
                .grow(1.0)
                .min_w(0.0),
        );
    }
    let mut host_el = Text::new(host.clone())
        .lines(1)
        .weight(WeightName::Medium)
        .build()
        .truncate_head();
    if let Some(width) = width {
        // The row's padding, the icon and its gap are not the text's room.
        host_el = host_el.max_w(((width - 2.0 * space::M - 16.0 - space::M) * 0.6).max(0.0));
    }
    if let Some(label) = label {
        host_el = host_el.label(label);
    }
    let mut text_row = row().grow(1.0).min_w(0.0).items_center().child(host_el);
    if !title.is_empty() && title != host {
        text_row = text_row.child(
            Text::new(format!("  {title}"))
                .color(theme.text_secondary)
                .build_fading()
                .grow(1.0)
                .min_w(0.0)
                .h(18.0),
        );
    }
    label_row.child(text_row)
}
