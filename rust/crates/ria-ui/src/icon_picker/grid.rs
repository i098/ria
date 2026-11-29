// Ported from ardia apps/browser/src/components/iconPicker/IconGrid.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `IconGrid` (`IconGrid.tsx`): the section titles and the rows of cells, the jump buttons and the cell.
//!
//! Changes from Ardia:
//! - The list is Rune's virtual rows, which build only the rows near the viewport, in place of a `FlatList`
//!   window of 7 + 2 rows and batches of 14.
//! - The shown section follows the first visible row (`on_visible_rows`) instead of a scroll event every 16 ms.
//! - A new scroll key is a new list, which starts at the top (`scrollToOffset({ offset: 0 })`).
//! - The jump buttons and the initial row scroll to the row by its key (`Tx::scroll_key_to`), so the offset of a
//!   row that is not built yet does not matter.
//! - The cell's press scale dips the whole cell, because Rune scales the element that takes the press.
//! - Rune has no switch to hide a scroll indicator, so the grid shows Rune's overlay scroll bar.
//! - The colours are read when the view runs, because the rows are built at layout time, outside the theme scope.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Color, El, GrowthSpec, ScrollSpec, Spring, Tx, col, el, row, text};

use super::search::{icon_symbol, same_icon};
use super::tokens::{CELL, COLUMNS, EMOJI, HEADER, ROWS, SYMBOL, SYMBOL_BOX, cell_hover};
use crate::ui::controls::button::{IconButton, press_scale};
use crate::ui::controls::{IconSize, Lit};
use crate::ui::motion::press::button_motion;
use crate::ui::primitives::symbol;
use crate::ui::theme::tokens::icon_button;
use crate::ui::theme::{RadiusName, TypeSize, WeightName, font, radius, space, use_theme, weight};

/// `GridIcon`: an icon value and its accessibility label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridIcon {
    pub icon: String,
    pub label: String,
}

/// `GridSection`: a titled (or untitled) group of icons, and the symbol of its jump button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridSection {
    pub title: Option<String>,
    pub symbol: Option<&'static str>,
    pub icons: Vec<GridIcon>,
}

/// `GridRow`: a section title, or up to [`COLUMNS`] icons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GridRow {
    Title(String),
    Icons(Vec<GridIcon>),
}

impl GridRow {
    /// `rowHeight` (`IconGrid.tsx:17`).
    pub fn height(&self) -> f32 {
        match self {
            GridRow::Title(_) => HEADER,
            GridRow::Icons(_) => CELL,
        }
    }
}

/// A row and its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyedRow {
    pub key: String,
    pub row: GridRow,
}

/// `gridRows` (`IconGrid.tsx:19-26`): a title row for each titled section, then its icons in rows of nine.
pub fn grid_rows(sections: &[GridSection]) -> Vec<KeyedRow> {
    let mut rows = Vec::new();
    for section in sections {
        let title = section.title.clone().unwrap_or_default();
        if section.title.is_some() {
            rows.push(KeyedRow {
                key: format!("icon-row:title:{title}"),
                row: GridRow::Title(title.clone()),
            });
        }
        for (n, icons) in section.icons.chunks(COLUMNS).enumerate() {
            rows.push(KeyedRow {
                key: format!("icon-row:{title}:{}", n * COLUMNS),
                row: GridRow::Icons(icons.to_vec()),
            });
        }
    }
    rows
}

/// `initialScrollIndex` (`IconGrid.tsx:46`, `:75`): the row above the row that holds `current`, when that row is
/// row 2 or later.
pub fn initial_row(rows: &[KeyedRow], current: Option<&str>) -> Option<usize> {
    let at = rows.iter().position(|row| match &row.row {
        GridRow::Icons(icons) => icons.iter().any(|i| same_icon(Some(&i.icon), current)),
        GridRow::Title(_) => false,
    })?;
    (at > 1).then(|| at - 1)
}

/// The section at the top of the viewport (`onScroll`, `IconGrid.tsx:57-60`): the last title row at or above
/// the first visible row.
pub fn shown_section(rows: &[KeyedRow], first_visible: usize) -> usize {
    rows.iter()
        .take(first_visible + 1)
        .filter(|row| matches!(row.row, GridRow::Title(_)))
        .count()
        .saturating_sub(1)
}

/// A press on a cell: the icon it chooses.
pub type OnChoose<S> = Rc<dyn Fn(&mut S, String)>;
/// The section at the top changed; true when the state the view reads changed.
pub type OnShown<S> = Rc<dyn Fn(&mut S, usize) -> bool>;

/// What the grid does with a press, and the state it reads and writes.
pub struct GridProps<S> {
    pub sections: Rc<Vec<GridSection>>,
    pub current: Option<String>,
    /// `scrollKey`: a new key draws the list again from the top.
    pub scroll_key: String,
    /// The section that shows at the top, from the state of the screen.
    pub shown: usize,
    /// Whether the grid has made its first scroll to the current icon.
    pub scrolled: bool,
    pub on_choose: OnChoose<S>,
    pub on_shown: OnShown<S>,
    pub on_scrolled: Rc<dyn Fn(&mut S)>,
    /// The hover handles of the jump buttons, one per section.
    pub lits: Vec<Lit>,
}

/// The colours of a cell and of a title, read in the theme scope of the view.
#[derive(Clone, Copy)]
struct Inks {
    hover: Color,
    icon: Color,
    title: Color,
}

/// `IconGrid` (`IconGrid.tsx:28-118`): the scrolling rows, then the jump buttons when there is more than one
/// section.
pub fn icon_grid<S: 'static>(props: GridProps<S>) -> El {
    let theme = use_theme();
    let inks = Inks {
        hover: cell_hover(theme.dark),
        icon: theme.roles.icon,
        title: theme.roles.text_secondary,
    };
    let rows = Rc::new(grid_rows(&props.sections));
    let jumps = props.sections.len() > 1;
    let height = ROWS as f32 * CELL
        + if jumps {
            0.0
        } else {
            icon_button::M.box_ + space::M
        };
    let width = COLUMNS as f32 * CELL;
    let list_key = format!("icon-grid:{}", props.scroll_key);

    let list = if rows.is_empty() {
        // `ListEmptyComponent` (`IconGrid.tsx:96-100`).
        col().child(
            text("No matches")
                .font(font(TypeSize::Small))
                .color(theme.roles.text_tertiary)
                .padding(space::M),
        )
    } else {
        let (key_rows, build_rows, shown_rows) = (rows.clone(), rows.clone(), rows.clone());
        let (current, on_choose, on_shown) = (
            props.current.clone(),
            props.on_choose.clone(),
            props.on_shown,
        );
        col()
            .key(format!("{list_key}/rows"))
            .w(width)
            .growth(GrowthSpec {
                spring: Spring::NONE,
                ..GrowthSpec::default()
            })
            .virtual_rows(
                rows.len(),
                CELL,
                move |_: &S, i| Cow::Owned(key_rows[i].key.clone()),
                move |_: &S, i| {
                    grid_row::<S>(&build_rows[i].row, current.as_deref(), &on_choose, inks)
                },
            )
            .on_visible_rows(move |s: &mut S, range| {
                on_shown(s, shown_section(&shown_rows, range.start))
            })
    };
    let mut viewport = col()
        .key(list_key.clone())
        .w(width)
        .h(height)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(list);
    if !props.scrolled {
        let target = initial_row(&rows, props.current.as_deref()).map(|i| rows[i].key.clone());
        let on_scrolled = props.on_scrolled.clone();
        viewport = viewport.on_layout_tx(move |s: &mut S, _, tx: &mut Tx| {
            on_scrolled(s);
            if let Some(key) = &target {
                tx.scroll_key_to(key.clone(), 0.0);
            }
        });
    }

    let mut grid = col().items_center().gap(space::M).child(viewport);
    if jumps {
        // The jump buttons (`IconGrid.tsx:102-116`): one per section, the shown one active.
        let headers: Vec<String> = rows
            .iter()
            .filter(|row| matches!(row.row, GridRow::Title(_)))
            .map(|row| row.key.clone())
            .collect();
        let mut bar = row().w(width).justify_between();
        for (i, section) in props.sections.iter().enumerate() {
            let header = headers.get(i).cloned();
            let lit = props.lits.get(i).cloned().unwrap_or_default();
            let mut button = IconButton::new(section.symbol.unwrap_or("circle"))
                .size(IconSize::M)
                .active(i == props.shown);
            if let Some(title) = &section.title {
                button = button.tooltip(title.clone());
            }
            let list_key = list_key.clone();
            bar = bar.child(
                button
                    .build(&theme, &lit, move |_: &mut S, _| {}, None)
                    .on_press_tx(move |_: &mut S, tx: &mut Tx| {
                        if let Some(header) = &header {
                            tx.scroll_key_to(format!("{list_key}/{header}"), 0.0);
                        }
                    }),
            );
        }
        grid = grid.child(bar);
    }
    grid
}

/// A title row or a row of cells (`renderItem`, `IconGrid.tsx:84-95`).
fn grid_row<S: 'static>(
    row_: &GridRow,
    current: Option<&str>,
    on_choose: &OnChoose<S>,
    inks: Inks,
) -> El {
    match row_ {
        GridRow::Title(title) => {
            let style = rune::TextStyle {
                weight: weight(WeightName::Semibold),
                ..font(TypeSize::Caption)
            };
            el().h(HEADER)
                .pt(space::ML)
                .pl(space::XS)
                .child(text(title.clone()).font(style).color(inks.title))
        }
        GridRow::Icons(icons) => icons.iter().fold(row().h(CELL), |line, icon| {
            line.child(cell::<S>(
                icon,
                same_icon(Some(&icon.icon), current),
                on_choose.clone(),
                inks,
            ))
        }),
    }
}

/// `Cell` (`IconGrid.tsx:121-159`): a tile-radius cell with the hover fill under the pointer and when selected, a
/// symbol at 15 points in the icon colour or an emoji at 20 points, and the press dip.
fn cell<S: 'static>(icon: &GridIcon, selected: bool, on_choose: OnChoose<S>, inks: Inks) -> El {
    let face = match icon_symbol(Some(&icon.icon)) {
        Some(name) => el().size(SYMBOL_BOX, SYMBOL_BOX).center().child(symbol(
            name,
            SYMBOL,
            WeightName::Regular,
            inks.icon,
        )),
        None => {
            let style = rune::TextStyle {
                size: EMOJI,
                line_height: EMOJI * 1.25,
                ..font(TypeSize::Body)
            };
            text(icon.icon.clone()).font(style)
        }
    };
    let mut plate = el()
        .size(CELL, CELL)
        .radius(radius(RadiusName::Tile))
        .center()
        .child(face)
        .role("button")
        .label(icon.label.clone())
        .checked(selected);
    plate = if selected {
        plate.fill(inks.hover)
    } else {
        plate.hover(inks.hover)
    };
    let value = icon.icon.clone();
    press_scale(plate, true, button_motion::ICON_PRESS_SCALE)
        .on_press(move |s: &mut S| on_choose(s, value.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icons(n: usize, prefix: &str) -> Vec<GridIcon> {
        (0..n)
            .map(|i| GridIcon {
                icon: format!("{prefix}{i}"),
                label: format!("{prefix} {i}"),
            })
            .collect()
    }

    fn sections() -> Vec<GridSection> {
        vec![
            GridSection {
                title: Some("A".into()),
                symbol: None,
                icons: icons(10, "a"),
            },
            GridSection {
                title: Some("B".into()),
                symbol: None,
                icons: icons(20, "b"),
            },
        ]
    }

    #[test]
    fn rows_hold_a_title_then_nine_icons_each() {
        let rows = grid_rows(&sections());
        let shape: Vec<String> = rows
            .iter()
            .map(|row| match &row.row {
                GridRow::Title(t) => t.clone(),
                GridRow::Icons(i) => i.len().to_string(),
            })
            .collect();
        assert_eq!(shape, ["A", "9", "1", "B", "9", "9", "2"]);
        assert_eq!(rows[4].key, "icon-row:B:0");
        // An untitled section has no title row.
        let untitled = grid_rows(&[GridSection {
            title: None,
            symbol: None,
            icons: icons(3, "x"),
        }]);
        assert_eq!(untitled.len(), 1);
    }

    #[test]
    fn the_grid_opens_one_row_above_the_current_icon() {
        let rows = grid_rows(&sections());
        // Row 1 holds a0: no initial scroll.
        assert_eq!(initial_row(&rows, Some("a0")), None);
        // Row 5 holds b10: the grid opens on row 4.
        assert_eq!(initial_row(&rows, Some("b10")), Some(4));
        assert_eq!(initial_row(&rows, None), None);
    }

    #[test]
    fn the_shown_section_is_the_last_title_at_or_above_the_top_row() {
        let rows = grid_rows(&sections());
        assert_eq!(shown_section(&rows, 0), 0);
        assert_eq!(shown_section(&rows, 2), 0);
        assert_eq!(shown_section(&rows, 3), 1);
        assert_eq!(shown_section(&rows, 6), 1);
    }
}
