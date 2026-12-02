// Ported from ardia apps/browser/src/components/tabstrip/TabChip.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `TabChip`, `DraggableChip`, `ChipRow`, `ItemRow`, `MuteToggle` and `AudioBadge` (`TabChip.tsx`): one chip of the
//! top strip.
//!
//! - The selected chip draws its card ([`super::selected_tab`]) in the surface theme, on the eased site band when
//!   the page has a theme colour, and its text takes the site ink (A-051, `:131-138`, `:176-177`).
//! - The resting plate is the tab hover over the group tray over the window tint (`:178`); the hover fill fades in
//!   at the tab radius, the press fill shows while pressed, and the selected chip takes neither (A-054).
//! - Under the pointer the close button replaces the badge; an active chip, a grouped member (minus, "Hide in
//!   Group") and a chip at least 84 points wide keep one (`:163`, `:175`, `:195-204`).
//! - A chip under 80 points is compact: no title, the favicon centred, and a speaker badge at its corner when it
//!   plays or is muted (`:173-174`, `:210`, `:228-234`). A wider chip shows the mute toggle beside the title
//!   (A-053, `:236-247`). The title fades over 8 to 24 points (`:174`); a sleeping tab shows its away title, struck
//!   through when struck (`:215-216`).
//! - A drag lifts the chip above its neighbours, puts the window tint under it and drops its band; a chip dragged
//!   out of the strip fades to nothing (A-052, `:112-115`, `:183-185`). A width change eases over `TOGGLE_MS`, or
//!   steps when the strip does not animate widths or motion is reduced (A-050, `:140-151`).
//!
//! Changes from Ardia:
//! - `useStripDrag` is the drag engine of the strip surface (issue #316). Until it lands, the chip runs Rune's
//!   `on_drag` itself: it lifts past `LIFT_SLOP`, follows the pointer along the strip, and on release moves the
//!   tab to the slot under its centre ([`drop_index`]). "Crossing" is leaving the strip vertically, which also lights
//!   the window drop glow; the pinned dock that a chip crosses into in Ardia is issue #321.
//! - `TabPressArea`'s press scale is the kit's control press scale, run from the same drag handler as the press.
//! - `TabBadges` (the capture marks) read the media access of the page, which the chip store does not carry yet.
//! - The close button is the kit's extra-small icon button; Rune's icon button takes no glyph weight, so the
//!   `semibold` glyph is regular.

use std::rc::Rc;

use ria_state::shared::single_line::single_line;
use ria_state::shared::unread::{Unread, title_without_unread};
use rune::{Anim, Color, Curve, Drag, El, Phase, Transition, Tx, el, row, text};

use super::hover::hover_props;
use super::hover_card::{card_hover, chip_pressed};
use super::placeholder_chips::with_chips;
use super::selected_tab::selected_tab;
use super::state::{ChipDrag, ChipStore, StripUi};
use super::tokens::{
    AUDIO_BADGE, CHIP_LABEL_GAP, CHIP_PAD_LEFT, CHIP_PAD_RIGHT, CLOSE_MIN_CHIP, FAVICON,
    GROUP_TRAY_ALPHA, ITEM_HEIGHT, ITEM_TOP, LIFT_SLOP, TITLE_FADE_MAX, TITLE_FADE_MIN,
    TITLE_MIN_CHIP, TOGGLE_MS, TOP_STRIP_HEIGHT, tab_radius,
};
use crate::host::{Host, StripAction};
use crate::sidebar::hover_card::card::Favicons;
use crate::sidebar::hover_card::placeholder::CardTab;
use crate::sidebar::kit::icons::{TabIcon, tab_icon};
use crate::sidebar::kit::labels::{AwayTitle, away_title_label};
use crate::sidebar::kit::tokens::{
    GroupColor, SLEEPING_TITLE_OPACITY, SidebarTokens, group_tint, sidebar_tokens,
};
use crate::sidebar::rows::Muted;
use crate::sidebar::rows::placeholder::CloseControl;
use crate::ui::controls::IconSize;
use crate::ui::controls::button::IconButton;
use crate::ui::floating::timing_spring;
use crate::ui::motion::press::button_motion;
use crate::ui::motion::{curve, hover_fill, reduce_motion};
use crate::ui::primitives::symbol;
use crate::ui::theme::{
    RadiusName, Theme, TypeSize, WeightName, font, hex, ink, over, radius, surface_theme,
    toolbar_palette, with_alpha, with_theme_override,
};
use crate::unread::unread_count;

/// What one chip shows: the facts of its tab and the state of the strip around it.
#[derive(Clone, Debug)]
pub struct ChipFacts {
    pub tab: CardTab,
    pub active: bool,
    pub playing: bool,
    pub mute: Option<Muted>,
    pub unread: Option<Unread>,
    pub struck: bool,
    pub away: Option<AwayTitle>,
    pub group: Option<GroupColor>,
    pub site: Option<Color>,
    pub close: CloseControl,
    pub width: f32,
    pub hovered: bool,
    pub tuck: bool,
    pub floating: bool,
    pub animate_width: bool,
    /// The chip is dragging, and by how much along the strip.
    pub drag: Option<f32>,
    /// The dragged chip left the strip.
    pub crossed: bool,
}

impl ChipFacts {
    /// The facts of the chip `id`, or `None` when the store has no such tab.
    pub fn read(
        store: &impl ChipStore,
        ui: &StripUi,
        id: &str,
        floating: bool,
    ) -> Option<ChipFacts> {
        let drag = ui.drag.as_ref().filter(|d| d.id == id);
        Some(ChipFacts {
            tab: store.tab(id)?,
            active: store.is_active(id),
            playing: store.playing_audio(id),
            mute: store.mute_state(id),
            unread: store.unread(id),
            struck: store.struck(id),
            away: store.away_title(id),
            group: store.group_colour(id),
            site: store.site_colour(id),
            close: store.close_control(id),
            width: store.width(id),
            hovered: store.chip_hover().as_deref() == Some(id),
            tuck: store.tuckable(id),
            floating,
            animate_width: ui.animate_widths,
            drag: drag.map(|d| d.dx),
            crossed: drag.is_some_and(|d| crossed(d.dy)),
        })
    }
}

/// The layout key of the chip of `id`, which the hover card reads.
pub fn chip_key(id: &str) -> String {
    format!("tab-chip-{id}")
}

/// A drag this far above or below the strip has left it.
fn crossed(dy: f32) -> bool {
    dy.abs() > TOP_STRIP_HEIGHT
}

/// `muteTitle` (`state/tabs/mute.ts:42-45`).
pub fn mute_title(mute: Option<Muted>) -> &'static str {
    match mute {
        Some(Muted::Site) => "Unmute Site",
        Some(Muted::Tab) => "Unmute Tab",
        None => "Mute Tab",
    }
}

/// `groupTray` (`TabChip.tsx:285-290`): no tray outside a group or for a group with no colour.
fn group_tray(color: Option<GroupColor>, tokens: &SidebarTokens) -> Color {
    match color {
        None | Some(GroupColor::None) => ink::CLEAR,
        color => {
            group_tint(color).map_or(tokens.group_fill, |tint| with_alpha(tint, GROUP_TRAY_ALPHA))
        }
    }
}

/// The slot a chip dragged by `dx` from slot `from` lands in: the number of other chips whose centre lies before
/// its centre (`stripReorder.ts`).
pub fn drop_index(widths: &[f32], gap: f32, from: usize, dx: f32) -> usize {
    let mut left = 0.0;
    let centres: Vec<f32> = widths
        .iter()
        .map(|w| {
            let centre = left + w / 2.0;
            left += w + gap;
            centre
        })
        .collect();
    let moved = centres[from] + dx;
    centres
        .iter()
        .enumerate()
        .filter(|&(i, c)| i != from && *c < moved)
        .count()
}

/// The drag and press of the chip `id`.
fn drag_chip(id: &str, d: &Drag, tx: &mut Tx) {
    with_chips(|c| {
        let press =
            c.ui.press(&chip_key(id), button_motion::CONTROL_PRESS_SCALE);
        match d.phase {
            Phase::Down => press.borrow_mut().press_in(tx.clock()),
            Phase::Move => {
                let dragging = c.ui.drag.as_ref().is_some_and(|g| g.id == id);
                if dragging || d.dx.abs() > LIFT_SLOP {
                    c.ui.drag = Some(ChipDrag {
                        id: id.to_owned(),
                        dx: d.dx,
                        dy: d.dy,
                    });
                    c.ui.drop_over = crossed(d.dy);
                    c.ui.card = None;
                }
            }
            Phase::Up => {
                press.borrow_mut().press_out(tx.clock());
                let Some(drag) = c.ui.drag.take().filter(|g| g.id == id) else {
                    return;
                };
                c.ui.drop_over = false;
                if d.cancelled() || crossed(drag.dy) {
                    return;
                }
                let ids = c.ids();
                let widths: Vec<f32> = ids.iter().map(|id| c.width(id)).collect();
                if let Some(from) = ids.iter().position(|t| t == id) {
                    c.move_to(id, drop_index(&widths, super::tokens::GAP, from, drag.dx));
                }
            }
        }
    });
    tx.animated();
}

/// `AudioBadge` (`TabChip.tsx:228-234`): the speaker of a compact chip, on a round plate at the favicon corner.
fn audio_badge(mute: Option<Muted>, color: Color, plate: Color) -> El {
    let inset = -AUDIO_BADGE / 2.0 + 2.0;
    el().pin(None, None, Some(inset), Some(inset))
        .size(AUDIO_BADGE, AUDIO_BADGE)
        .radius(AUDIO_BADGE / 2.0)
        .fill(plate)
        .center()
        .child(symbol(
            if mute.is_some() {
                "speaker.slash.fill"
            } else {
                "speaker.wave.2.fill"
            },
            7.0,
            WeightName::Regular,
            color,
        ))
}

/// `MuteToggle` (`TabChip.tsx:236-247`), A-053: a press toggles the mute of the tab and dips the speaker.
fn mute_toggle<S: 'static>(id: &str, mute: Option<Muted>, color: Color) -> El {
    let key = format!("tab-chip-mute-{id}");
    let press = with_chips(|c| c.ui.press(&key, button_motion::ICON_PRESS_SCALE));
    let tip = mute_title(mute);
    let id = id.to_owned();
    let glyph = el().size(FAVICON, FAVICON).center().inert().child(symbol(
        if mute.is_some() {
            "speaker.slash"
        } else {
            "speaker.wave.2"
        },
        11.0,
        WeightName::Regular,
        color,
    ));
    let glyph = crate::ui::motion::press_scale(glyph, &press);
    el().key(key)
        .ml(CHIP_LABEL_GAP)
        .role("button")
        .label(tip)
        .help(tip)
        .child(glyph)
        .on_press(move |_: &mut S| with_chips(|c| c.toggle_mute(&id)))
}

/// The title of the chip: the away title of a sleeping tab, else the title faded at its trailing edge.
fn title(f: &ChipFacts, ink: Color, fade: f32, room: f32) -> El {
    let style = font(TypeSize::Small);
    let label = match &f.away {
        Some(away) => away_title_label(away, ink, style.size, false, 16.0, room, f.struck),
        None => {
            let content = match &f.tab.custom_title {
                Some(custom) => custom.clone(),
                None => title_without_unread(&f.tab.title, f.unread.as_ref()),
            };
            let content = single_line(&content);
            let mut label = text(content.clone())
                .font(style)
                .color(ink)
                .truncate_fade_width(fade / style.size)
                .transition(Transition::none());
            if f.struck {
                label = label
                    .strike(0, content.len(), None)
                    .opacity(SLEEPING_TITLE_OPACITY);
            }
            label
        }
    };
    let label = label
        .h(16.0)
        .ml(CHIP_LABEL_GAP)
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    // Rune draws a strike under the whole text, past the fade, so a struck title stops at its own box.
    if f.struck {
        label.clip_rounded(0.0)
    } else {
        label
    }
}

/// `TabChip` inside `DraggableChip`: the chip of one tab, in the window theme `on_tint`.
pub fn tab_chip<S: 'static>(on_tint: &Rc<Theme>, f: &ChipFacts) -> El {
    let (select, close, tuck) = (f.tab.id.clone(), f.tab.id.clone(), f.tuck);
    chip_in_theme(
        on_tint,
        f,
        move |_: &mut S| {
            with_chips(|c| {
                c.select(&select);
                chip_pressed(&mut c.ui, &select);
            })
        },
        Rc::new(move |_: &mut S| {
            with_chips(|c| {
                if tuck {
                    c.tuck(&close)
                } else {
                    c.close(&close)
                }
            })
        }),
    )
}

/// A chip of the host window: a press selects its tab, the close button closes it, and a secondary press opens the
/// tab menu (`openTabMenu`), whose pin rows pin the live tab.
pub fn host_chip<S: Host>(on_tint: &Rc<Theme>, f: &ChipFacts) -> El {
    let (select, close) = (f.tab.id.clone(), f.tab.id.clone());
    let chip = chip_in_theme(
        on_tint,
        f,
        move |s: &mut S| s.strip(StripAction::Select(select.clone())),
        Rc::new(move |s: &mut S| s.strip(StripAction::Close(close.clone()))),
    );
    crate::menus::popup::tab_area::<S>(chip, f.tab.id.clone())
}

fn chip_in_theme<S: 'static>(
    on_tint: &Rc<Theme>,
    f: &ChipFacts,
    select: impl Fn(&mut S) + 'static,
    close: Rc<dyn Fn(&mut S)>,
) -> El {
    let theme = if f.active {
        surface_theme(on_tint)
    } else {
        on_tint.clone()
    };
    with_theme_override(theme.clone(), || chip_body(&theme, f, select, close))
}

/// The colours of a chip: the site band of a selected chip, the ink of its text, the ink of its buttons, and the
/// plate under its close button.
struct ChipInk {
    band: Option<Color>,
    text: Color,
    button: Color,
    plate: Color,
}

fn chip_ink(theme: &Rc<Theme>, f: &ChipFacts) -> ChipInk {
    let palette = toolbar_palette(theme, f.site);
    let band = palette.background.filter(|_| f.active && !f.floating);
    let text = match band {
        Some(_) => palette.text,
        None if f.active => theme.tab_selected_text,
        None => theme.text_tab,
    };
    let tokens = sidebar_tokens(theme.dark, theme.high_contrast_text);
    let plate = match (f.active, band) {
        (true, Some(band)) => band,
        (true, None) => theme.card,
        _ => over(
            theme.tab_hover,
            over(group_tray(f.group, &tokens), theme.window_tint[0]),
        ),
    };
    ChipInk {
        band,
        text,
        button: if band.is_some() {
            palette.icon
        } else {
            theme.text_tab
        },
        plate,
    }
}

/// The favicon, with the audio badge of a compact chip at its corner.
fn chip_icon(theme: &Theme, f: &ChipFacts, ink: &ChipInk, badge: bool) -> El {
    let icon = el().size(FAVICON, FAVICON).inert().child(tab_icon(
        theme,
        &Favicons::themed(theme.dark),
        &TabIcon {
            tab_id: Some(f.tab.id.clone()),
            url: f.tab.url.clone(),
            favicon: f.tab.favicon.clone(),
            icon: f.tab.custom_icon.clone(),
            color: f.active.then_some(ink.text),
            profile_id: Some(f.tab.profile_id.clone()),
            ..TabIcon::default()
        },
    ));
    if badge {
        icon.child(audio_badge(f.mute, theme.text_tab, theme.window_tint[0]))
    } else {
        icon
    }
}

/// The close button, or the minus of a grouped member, on the plate of the chip at its trailing edge.
fn close_button<S: 'static>(
    theme: &Theme,
    f: &ChipFacts,
    ink: &ChipInk,
    close: Rc<dyn Fn(&mut S)>,
) -> El {
    let id = f.tab.id.clone();
    let lit = with_chips(|c| c.ui.lit(&format!("tab-chip-close-{id}")));
    let (icon, tip) = if f.tuck {
        ("minus", "Hide in Group".to_owned())
    } else {
        (f.close.icon, f.close.tooltip.clone())
    };
    let mut button = IconButton::new(icon).size(IconSize::Xs).tooltip(tip);
    if ink.band.is_some() {
        button = button.color(ink.button);
    }
    let button = button.build(theme, &lit, move |s: &mut S, _| close(s), None);
    el().pin(None, Some(0.0), Some(CHIP_PAD_RIGHT), Some(0.0))
        .center_y()
        .child(
            el().radius(radius(RadiusName::Control))
                .fill(ink.plate)
                .child(button),
        )
}

/// `ItemRow`: the 32-point row of the chip, with its hover and press fills and its parts.
fn chip_item<S: 'static>(
    theme: &Theme,
    f: &ChipFacts,
    ink: &ChipInk,
    close: Rc<dyn Fn(&mut S)>,
) -> El {
    let compact = !f.active && !f.tuck && f.width < TITLE_MIN_CHIP;
    let audio = f.playing || f.mute.is_some();
    let item = item_frame(theme, f, compact).child(chip_icon(theme, f, ink, compact && audio));
    if compact {
        item
    } else {
        item_tail(item, theme, f, ink, audio, close)
    }
}

/// The frame of the row: its padding (centred on the icon when compact), the hover fill, and the press fill.
fn item_frame(theme: &Theme, f: &ChipFacts, compact: bool) -> El {
    let r = tab_radius();
    let inset = compact.then(|| (f.width - FAVICON) / 2.0);
    let item = row()
        .pin(Some(0.0), Some(ITEM_TOP), Some(0.0), None)
        .h(ITEM_HEIGHT)
        .center_y()
        .pl(inset.unwrap_or(CHIP_PAD_LEFT))
        .pr(inset.unwrap_or(CHIP_PAD_RIGHT))
        .radius(r)
        .child(
            hover_fill()
                .shown((f.hovered || f.drag.is_some()) && !f.active)
                .color(theme.tab_hover)
                .radius(r)
                .build(),
        );
    if f.active {
        item
    } else {
        item.press(theme.tab_pressed)
    }
}

/// The parts after the icon of a titled chip: the mute toggle, the title, then the close button or the unread count.
fn item_tail<S: 'static>(
    item: El,
    theme: &Theme,
    f: &ChipFacts,
    ink: &ChipInk,
    audio: bool,
    close: Rc<dyn Fn(&mut S)>,
) -> El {
    let width = f.width;
    let closing = f.hovered && (f.active || f.tuck || width >= CLOSE_MIN_CHIP);
    let bare = width - CHIP_PAD_LEFT - FAVICON - CHIP_LABEL_GAP - CHIP_PAD_RIGHT;
    let fade = (bare / 3.0).clamp(TITLE_FADE_MIN, TITLE_FADE_MAX);
    let mute_room = if audio { CHIP_LABEL_GAP + FAVICON } else { 0.0 };
    let item = if audio {
        item.child(mute_toggle::<S>(&f.tab.id, f.mute, ink.button))
    } else {
        item
    };
    let item = item.child(title(f, ink.text, fade, (bare - mute_room).max(0.0)));
    if closing {
        item.child(close_button(theme, f, ink, close))
    } else {
        item.children(unread_count(
            theme.dark,
            f.unread.as_ref(),
            Some(&hex(ink.text)),
        ))
    }
}

/// The motion of a chip: the press scale, the cross fade, and the width ease or step.
fn chip_motion(chip: El, f: &ChipFacts) -> El {
    let (scale, scale_anim) = with_chips(|c| {
        let press =
            c.ui.press(&chip_key(&f.tab.id), button_motion::CONTROL_PRESS_SCALE);
        let press = press.borrow();
        (press.scale(), press.anim())
    });
    let reduced = reduce_motion() != Some(false);
    let fade = if reduced {
        Anim::INSTANT
    } else {
        Anim::new(Curve::tween(TOGGLE_MS / 1000.0, curve::ENTER.easing()))
    };
    let chip = chip
        .scale(scale)
        .scale_motion(scale_anim)
        .opacity(if f.crossed { 0.0 } else { 1.0 })
        .opacity_motion(fade);
    let chip = if reduced || !f.animate_width {
        chip.instant_changes()
    } else {
        chip.motion(timing_spring(TOGGLE_MS))
    };
    match f.drag {
        Some(dx) => chip.offset(dx, 0.0).offset_motion(Anim::INSTANT).raise(),
        None => chip,
    }
}

fn chip_body<S: 'static>(
    theme: &Rc<Theme>,
    f: &ChipFacts,
    select: impl Fn(&mut S) + 'static,
    close: Rc<dyn Fn(&mut S)>,
) -> El {
    let id = f.tab.id.as_str();
    let ink = chip_ink(theme, f);
    let dragged = f.drag.is_some();
    let mut chip = el()
        .key(chip_key(id))
        .w(f.width)
        .h(TOP_STRIP_HEIGHT)
        .role("tab")
        .label(f.tab.title.clone())
        .checked(f.active);
    if f.active {
        let band = if dragged { None } else { ink.band };
        chip = chip.child(selected_tab(theme, f.width, band, dragged, f.floating));
    } else if dragged {
        chip = chip.child(
            el().absolute(0.0, ITEM_TOP)
                .size(f.width, ITEM_HEIGHT)
                .radius(tab_radius())
                .fill(theme.window_tint[0])
                .inert(),
        );
    }
    let drag = id.to_owned();
    let chip = chip
        .child(chip_item(theme, f, &ink, close))
        .on_press(select)
        .on_drag(move |_: &mut S, d: &mut Drag, tx: &mut Tx| drag_chip(&drag, d, tx));
    let chip = hover_props::<S>(chip_motion(chip, f), id);
    card_hover::<S>(el().child(chip), id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_lands_in_the_slot_under_its_centre() {
        let widths = [100.0, 100.0, 100.0];
        assert_eq!(drop_index(&widths, 4.0, 0, 30.0), 0);
        assert_eq!(drop_index(&widths, 4.0, 0, 120.0), 1);
        assert_eq!(drop_index(&widths, 4.0, 0, 300.0), 2);
        assert_eq!(drop_index(&widths, 4.0, 2, -250.0), 0);
    }

    #[test]
    fn a_group_with_no_colour_draws_no_tray() {
        let tokens = sidebar_tokens(false, false);
        assert_eq!(group_tray(None, &tokens), ink::CLEAR);
        assert_eq!(group_tray(Some(GroupColor::None), &tokens), ink::CLEAR);
        assert_eq!(
            group_tray(Some(GroupColor::Blue), &tokens).a,
            GROUP_TRAY_ALPHA
        );
    }
}
