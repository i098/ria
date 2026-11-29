// Ported from ardia apps/browser/src/components/iconPicker/IconPickerPanel.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `IconPickerLayer` and `IconPickerPanel` (`IconPickerPanel.tsx:1-133`): the press layer, the panel with its
//! field, tab buttons, grid and action chips, and its motion.
//!
//! Changes from Ardia:
//! - The query, the tab and the grid's scroll state live in `Ui::icon_picker`, because a Rune handler gets the
//!   host state. [`close`] empties them for the next open.
//! - The room and the panel height are the sizes of the last frame (`Cx::layout_size`), in place of `onLayout`
//!   and `onSize`. Until both are known the panel draws hidden and inert under another key; once placed it
//!   mounts under the panel key, so its enter motion runs.
//! - A [`PickerAction`] chooses its `choose` value through `on_choose`, in place of its own callback.
//! - Rune has no blur event for a field at the pinned revision, so only Escape and a press outside close it.

use std::cell::OnceCell;
use std::rc::Rc;

use rune::{Cx, El, SpringPair, TextEdit, Transition, Tx, Vec2, col, el, row};

use super::grid::{GridIcon, GridProps, GridSection, icon_grid};
use super::place::{Place, Room};
use super::search::{icon_symbol, matches_terms, search_emoji, search_terms, symbol_icon};
use super::source::{PickerAction, PickerSymbol, with_source};
use super::tokens::{PAD, SHADOW, WIDTH};
use crate::host::Host;
use crate::ui::controls::button::IconButton;
use crate::ui::controls::{IconSize, Lit, Pill, SearchField};
use crate::ui::floating::Panel;
use crate::ui::floating::popover::timing_spring;
use crate::ui::motion::duration;
use crate::ui::theme::{RadiusName, radius, space, use_theme};

/// `Tab` (`IconPickerPanel.tsx:14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Emoji,
    Symbols,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Emoji => "emoji",
            Tab::Symbols => "symbols",
        }
    }
}

/// `TABS` (`IconPickerPanel.tsx:16-19`).
const TABS: [(Tab, &str, &str); 2] = [
    (Tab::Emoji, "face.smiling", "Emoji"),
    (Tab::Symbols, "star.square.on.square", "Symbols"),
];

/// `SECTION_SYMBOLS` (`IconPickerPanel.tsx:21-31`).
fn section_symbol(title: &str) -> Option<&'static str> {
    Some(match title {
        "Smileys" => "face.smiling",
        "People" => "person",
        "Animals & Nature" => "pawprint",
        "Food & Drink" => "fork.knife",
        "Activities" => "soccerball",
        "Travel & Places" => "car",
        "Objects" => "lightbulb",
        "Symbols" => "heart",
        "Flags" => "flag",
        _ => return None,
    })
}

/// The local state of the open picker (`IconPickerPanel.tsx:62-64`, `IconGrid.tsx:36-48`).
#[derive(Clone, Default)]
pub struct PickerUi {
    pub query: TextEdit,
    /// `None` until a tab button is pressed: the initial tab follows the current icon.
    pub tab: Option<Tab>,
    /// The section at the top of the grid, and the scroll key it belongs to.
    pub shown: usize,
    pub shown_key: String,
    /// Whether the grid made its first scroll to the current icon.
    pub scrolled: bool,
    /// The hover handles of the two tab buttons and of the jump buttons.
    pub tab_lits: [Lit; 2],
    pub jump_lits: [Lit; 9],
}

/// A choice of the picker; `None` resets the icon.
pub type ChooseIcon<S> = Rc<dyn Fn(&mut S, Option<String>)>;

/// What a caller gives the picker for one open (`PanelProps` and `placeIn`, `IconPickerPanel.tsx:50-58`, `:116`).
pub struct PickerProps<S> {
    pub current: Option<String>,
    pub symbols: Vec<PickerSymbol>,
    pub actions: Vec<PickerAction>,
    /// A cell, Enter or an action chip; `None` is an action that resets the icon.
    pub on_choose: ChooseIcon<S>,
    pub on_close: Rc<dyn Fn(&mut S)>,
    /// `placeIn`: where the panel goes, from its height and the room of the window.
    pub place_in: Rc<dyn Fn(f32, Room) -> Place>,
}

/// The key of the full-window press layer, whose size is the room.
const LAYER: &str = "icon-picker-layer";
/// The key of the placed panel, and of the hidden panel that measures its height.
const PANEL: &str = "icon-picker-panel";
const MEASURE: &str = "icon-picker-measure";

thread_local! {
    /// `allEmoji` (`IconPickerPanel.tsx:33-40`): the emoji grid, mapped once.
    static ALL_EMOJI: OnceCell<Rc<Vec<GridSection>>> = const { OnceCell::new() };
}

fn emoji_grid() -> Rc<Vec<GridSection>> {
    ALL_EMOJI.with(|cell| {
        cell.get_or_init(|| {
            let sections = with_source(|source| source.emoji());
            Rc::new(
                sections
                    .iter()
                    .map(|s| GridSection {
                        title: Some(s.title.clone()),
                        symbol: section_symbol(&s.title),
                        icons: s
                            .emoji
                            .iter()
                            .map(|e| GridIcon {
                                icon: e.emoji.clone(),
                                label: e.name.clone(),
                            })
                            .collect(),
                    })
                    .collect(),
            )
        })
        .clone()
    })
}

/// `pickerSections` (`IconPickerPanel.tsx:42-48`).
pub fn picker_sections(
    tab: Tab,
    terms: &[String],
    symbols: &[PickerSymbol],
) -> Rc<Vec<GridSection>> {
    let untitled = |icons| {
        Rc::new(vec![GridSection {
            title: None,
            symbol: None,
            icons,
        }])
    };
    match tab {
        Tab::Symbols => untitled(
            symbols
                .iter()
                .filter(|s| {
                    terms.is_empty()
                        || matches_terms(
                            &format!("{} {}", s.name, s.title.as_deref().unwrap_or("")),
                            terms,
                        )
                })
                .map(|s| GridIcon {
                    icon: symbol_icon(&s.name),
                    label: s.title.clone().unwrap_or_else(|| s.name.clone()),
                })
                .collect(),
        ),
        Tab::Emoji if !terms.is_empty() => {
            let emoji = with_source(|source| source.emoji());
            untitled(
                search_emoji(&emoji, terms)
                    .into_iter()
                    .map(|e| GridIcon {
                        icon: e.emoji.clone(),
                        label: e.name.clone(),
                    })
                    .collect(),
            )
        }
        Tab::Emoji => emoji_grid(),
    }
}

/// The tab that shows: the pressed one, else Symbols for a `symbol:` icon (`IconPickerPanel.tsx:63`).
pub fn shown_tab(pressed: Option<Tab>, current: Option<&str>) -> Tab {
    pressed.unwrap_or(if icon_symbol(current).is_some() {
        Tab::Symbols
    } else {
        Tab::Emoji
    })
}

/// The open and close motion (`usePopoverMotion`, `usePopoverMotionStyle`, A-277): a fade and a scale from 0.94
/// about the bottom centre when the panel opens upward, the top centre otherwise, in over 150 ms.
pub fn picker_transition(upward: bool) -> Transition {
    Transition::scale_anchor(0.94, Vec2::new(0.5, if upward { 1.0 } else { 0.0 })).springs(
        SpringPair::new(timing_spring(duration::BASE), timing_spring(duration::FAST)),
    )
}

/// Empty the picker state, then run the caller's close.
fn close<S: Host>(s: &mut S, on_close: &Rc<dyn Fn(&mut S)>) {
    s.ui_mut().icon_picker = PickerUi::default();
    on_close(s);
}

/// `IconPickerLayer` (`IconPickerPanel.tsx:113-133`): the full-window press layer that closes the picker, and
/// the panel where `place_in` puts it.
pub fn icon_picker_layer<S: Host>(state: &S, cx: &mut Cx<S>, props: PickerProps<S>) -> El {
    let room = cx
        .layout_size(LAYER)
        .map(|[width, height]| Room { width, height });
    let height = cx
        .layout_size(PANEL)
        .or_else(|| cx.layout_size(MEASURE))
        .map(|[_, h]| h);
    let place = room
        .zip(height)
        .map(|(room, height)| (props.place_in)(height, room));

    let on_close = props.on_close.clone();
    let layer = el()
        .key(LAYER)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_press(move |s: &mut S| close(s, &on_close));
    let panel = picker_panel(state, &props);
    let panel = match place {
        Some(place) => panel
            .key(PANEL)
            .absolute(place.left, place.top)
            .transition(picker_transition(place.upward)),
        None => panel.key(MEASURE).absolute(0.0, 0.0).opacity(0.0).inert(),
    };
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(layer)
        .child(panel)
}

/// `IconPickerPanel` (`IconPickerPanel.tsx:60-111`): the panel, unplaced.
fn picker_panel<S: Host>(state: &S, props: &PickerProps<S>) -> El {
    let theme = use_theme();
    let ui = &state.ui().icon_picker;
    let tab = shown_tab(ui.tab, props.current.as_deref());
    let terms = search_terms(&ui.query.text);
    let sections = picker_sections(tab, &terms, &props.symbols);
    let scroll_key = format!("{}|{}", tab.name(), terms.join(" "));

    let submit_sections = sections.clone();
    let (submit_choose, escape_close) = (props.on_choose.clone(), props.on_close.clone());
    let keys = crate::ui::controls::FieldKeys {
        // `onSubmit`: with a query, choose the first icon of the first section that has one.
        submit: Some(Box::new(move |s: &mut S, _shift, _tx: &mut Tx| {
            if search_terms(&s.ui().icon_picker.query.text).is_empty() {
                return;
            }
            if let Some(first) = submit_sections.iter().find_map(|sec| sec.icons.first()) {
                submit_choose(s, Some(first.icon.clone()));
            }
        })),
        escape: Some(Box::new(move |s: &mut S, _tx: &mut Tx| {
            close(s, &escape_close)
        })),
        arrow: None,
        extra: Vec::new(),
    };
    let placeholder = match tab {
        Tab::Emoji => "Search emoji",
        Tab::Symbols => "Search symbols",
    };
    let field = SearchField::new(
        &ui.query,
        |s: &mut S| &mut s.ui_mut().icon_picker.query,
        placeholder,
    )
    .autofocus()
    .keys(keys)
    .build(&theme)
    .label(placeholder);

    let mut top = row().items_center().gap(space::S).child(field.grow(1.0));
    for (i, (t, icon, title)) in TABS.into_iter().enumerate() {
        top = top.child(
            IconButton::new(icon)
                .size(IconSize::M)
                .active(tab == t)
                .tooltip(title)
                .build(
                    &theme,
                    &ui.tab_lits[i],
                    move |s: &mut S, _| s.ui_mut().icon_picker.tab = Some(t),
                    None,
                ),
        );
    }

    let on_choose = props.on_choose.clone();
    let key = scroll_key.clone();
    let shown = if ui.shown_key == scroll_key {
        ui.shown
    } else {
        0
    };
    let grid = icon_grid(GridProps {
        sections,
        current: props.current.clone(),
        scroll_key,
        shown,
        scrolled: ui.scrolled,
        on_choose: Rc::new(move |s: &mut S, icon| on_choose(s, Some(icon))),
        on_shown: Rc::new(move |s: &mut S, section| {
            let picker = &mut s.ui_mut().icon_picker;
            let changed = picker.shown != section || picker.shown_key != key;
            picker.shown = section;
            picker.shown_key = key.clone();
            changed
        }),
        on_scrolled: Rc::new(|s: &mut S| s.ui_mut().icon_picker.scrolled = true),
        lits: ui.jump_lits.to_vec(),
    });

    let mut body = col().padding(PAD).gap(space::M).child(top).child(grid);
    if !props.actions.is_empty() {
        let mut chips = row().items_center().gap(space::S);
        for action in &props.actions {
            let mut pill = Pill::chip(action.title.clone()).primary(action.primary);
            if let Some(icon) = action.icon {
                pill = pill.icon(icon);
            }
            let (on_choose, value) = (props.on_choose.clone(), action.choose.clone());
            chips = chips.child(
                el().grow(1.0)
                    .child(pill.build(&theme, move |s: &mut S| on_choose(s, value.clone()))),
            );
        }
        body = body.child(chips);
    }

    Panel::new(radius(RadiusName::Sheet))
        .fill(theme.panel)
        .shadow(SHADOW)
        .build()
        .w(WIDTH)
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols() -> Vec<PickerSymbol> {
        ["star", "heart", "cart"]
            .map(|name| PickerSymbol {
                name: name.into(),
                title: (name == "cart").then(|| "Shopping".into()),
            })
            .to_vec()
    }

    #[test]
    fn the_initial_tab_follows_the_current_icon() {
        assert_eq!(shown_tab(None, Some("symbol:star")), Tab::Symbols);
        assert_eq!(shown_tab(None, Some("🦊")), Tab::Emoji);
        assert_eq!(shown_tab(None, None), Tab::Emoji);
        assert_eq!(shown_tab(Some(Tab::Emoji), Some("symbol:star")), Tab::Emoji);
    }

    #[test]
    fn the_symbols_tab_filters_on_name_and_title() {
        let all = picker_sections(Tab::Symbols, &[], &symbols());
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].title, None);
        assert_eq!(all[0].icons.len(), 3);
        let shop = picker_sections(Tab::Symbols, &search_terms("shop"), &symbols());
        assert_eq!(shop[0].icons[0].icon, "symbol:cart");
        assert_eq!(shop[0].icons[0].label, "Shopping");
    }

    #[test]
    fn the_emoji_tab_has_titled_sections_until_a_query() {
        let all = picker_sections(Tab::Emoji, &[], &[]);
        assert!(all.len() > 1 && all.iter().all(|s| s.title.is_some()));
        assert_eq!(all[0].symbol, Some("face.smiling"));
        let found = picker_sections(Tab::Emoji, &search_terms("fox"), &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, None);
        assert!(found[0].icons.iter().any(|i| i.icon == "🦊"));
    }
}
