// Ported from ardia apps/browser/src/components/plugins/PluginQuickPick.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! `PluginQuickPick`: the title and the plugin, the search field, the filtered rows with the highlight, and in
//! many-choice mode the count of checked items with Cancel and Done.
//!
//! Changes from Ardia:
//! - The local state (`query`, `highlight`, `picked`) lives in [`super::with`] and starts fresh when the request ID
//!   changes, as the remount of `key={quickPick.id}` does. The query is a `TextEdit` in the surface kit's edit
//!   store, because a field binds its text to the host state.
//! - `useRevealRow` reads no row layout: each row is [`ITEM_HEIGHT`] tall, so a row's frame is its index times that.

use std::rc::Rc;

use rune::{El, ScrollPos, ScrollSpec, TextEdit, Tx, col, el, row};

use super::fixture::{QuickPickItem, QuickPickRequest, plugin_title};
use super::{OverlaysState, with};
use crate::host::Host;
use crate::plugins::surface_kit::surface::kit;
use crate::plugins::surface_kit::tokens::{ICON, ICON_BOX, ITEM_HEIGHT};
use crate::plugins::surface_runtime::nodes::{RowFrame, fuzzy_filter, reveal_target};
use crate::ui::controls::{FieldKeys, Push, PushKind, SearchField};
use crate::ui::floating::{Dialog, SheetSize};
use crate::ui::primitives::{Badge, BadgeTone, ListRow, Text, empty_state, symbol};
use crate::ui::theme::{Theme, TypeSize, WeightName, space, use_theme};

/// `OVERLAY.quickPickHeight` (tokens.ts:7): the tallest the rows draw before they scroll.
pub const QUICK_PICK_HEIGHT: f32 = 360.0;
/// The scroll key of the rows.
const LIST: &str = "plugin-quick-pick-list";

/// The local state of the open quick pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickState {
    /// The request ID this state belongs to.
    pub key: String,
    pub highlight: usize,
    /// The checked item IDs, in the order they were checked.
    pub picked: Vec<String>,
    /// The query of the last render, to reset the highlight when it changes.
    pub seen_query: String,
    pub scroll_y: f32,
    pub hover: Option<String>,
}

impl PickState {
    /// The state of a new request: nothing typed, the first row highlighted, the supplied checked items.
    fn fresh(request: &QuickPickRequest) -> PickState {
        PickState {
            key: request.id.clone(),
            picked: request
                .items
                .iter()
                .filter(|i| i.picked)
                .map(|i| i.id.clone())
                .collect(),
            ..PickState::default()
        }
    }
}

/// The key of the query in the edit store.
fn edit_key(id: &str) -> String {
    format!("plugin-quick-pick:{id}")
}

/// `fuzzyFilter(items, query, itemFields)` (PluginQuickPick.tsx:11, 20): titles, subtitles and keywords.
pub fn shown<'a>(items: &'a [QuickPickItem], query: &str) -> Vec<&'a QuickPickItem> {
    fuzzy_filter(items, query, |i| {
        let mut fields = vec![Some(i.title.as_str()), i.subtitle.as_deref()];
        fields.extend(i.keywords.iter().map(|k| Some(k.as_str())));
        fields
    })
}

/// `(at + step + shown.length) % shown.length` (PluginQuickPick.tsx:61): the next row, wrapping at both ends.
pub fn wrap(at: usize, step: i8, len: usize) -> usize {
    (at as isize + isize::from(step)).rem_euclid(len as isize) as usize
}

/// `toggle` (PluginQuickPick.tsx:25-31).
pub fn toggle(picked: &mut Vec<String>, id: &str) {
    match picked.iter().position(|p| p == id) {
        Some(at) => {
            picked.remove(at);
        }
        None => picked.push(id.to_owned()),
    }
}

/// `resolveQuickPick`: answer the plugin and drop the query. `None` is a cancellation.
fn resolve<S: Host>(s: &mut S, id: &str, picked: Option<Vec<String>>) {
    with(|o| o.fixture.resolve_quick_pick(id, picked));
    kit(s).edits.remove(&edit_key(id));
}

/// `confirm` (PluginQuickPick.tsx:24): the checked items.
fn confirm<S: Host>(s: &mut S, id: &str) {
    let picked = with(|o| o.pick.picked.clone());
    resolve(s, id, Some(picked));
}

/// `choose` (PluginQuickPick.tsx:32-36): a single choice answers, a many choice toggles its check.
fn choose<S: Host>(s: &mut S, id: &str, item_id: &str) {
    let many = with(|o| {
        let many = o
            .fixture
            .quick_pick
            .as_ref()
            .is_some_and(|r| r.options.can_pick_many);
        if many {
            toggle(&mut o.pick.picked, item_id);
        }
        many
    });
    if !many {
        resolve(s, id, Some(vec![item_id.to_owned()]));
    }
}

fn query_of<S: Host>(s: &mut S, id: &str) -> String {
    kit(s)
        .edits
        .get(&edit_key(id))
        .map(|e| e.text.clone())
        .unwrap_or_default()
}

/// The rows that show and the highlighted one, clamped to them (PluginQuickPick.tsx:20-21).
fn at_and_ids(o: &OverlaysState, query: &str) -> (usize, Vec<String>) {
    let Some(request) = &o.fixture.quick_pick else {
        return (0, Vec::new());
    };
    let ids: Vec<String> = shown(&request.items, query)
        .into_iter()
        .map(|i| i.id.clone())
        .collect();
    (o.pick.highlight.min(ids.len().saturating_sub(1)), ids)
}

/// `onArrow` (PluginQuickPick.tsx:61): move the highlight, wrapping, and reveal its row.
fn arrow<S: Host>(s: &mut S, id: &str, step: i8, tx: &mut Tx) {
    let query = query_of(s, id);
    with(|o| {
        let (at, ids) = at_and_ids(o, &query);
        if ids.is_empty() {
            return;
        }
        let next = wrap(at, step, ids.len());
        o.pick.highlight = next;
        let row = RowFrame {
            y: next as f32 * ITEM_HEIGHT,
            height: ITEM_HEIGHT,
        };
        let view = RowFrame {
            y: o.pick.scroll_y,
            height: (ids.len() as f32 * ITEM_HEIGHT).min(QUICK_PICK_HEIGHT),
        };
        if let Some(y) = reveal_target(row, view) {
            o.pick.scroll_y = y;
            tx.scroll_to_y(LIST, y);
        }
    });
}

/// `onSubmit` (PluginQuickPick.tsx:62): Done in many-choice mode, else the highlighted row.
fn submit<S: Host>(s: &mut S, id: &str) {
    let query = query_of(s, id);
    let (many, item) = with(|o| {
        let many = o
            .fixture
            .quick_pick
            .as_ref()
            .is_some_and(|r| r.options.can_pick_many);
        let (at, ids) = at_and_ids(o, &query);
        (many, ids.get(at).cloned())
    });
    if many {
        confirm(s, id);
    } else if let Some(item) = item {
        choose(s, id, &item);
    }
}

/// The local state of `request`, fresh for a new request, with the highlight reset when the query changed.
fn local_state(request: &QuickPickRequest, query: &str) -> PickState {
    with(|o| {
        if o.pick.key != request.id {
            o.pick = PickState::fresh(request);
        }
        if o.pick.seen_query != query {
            o.pick.seen_query = query.to_owned();
            o.pick.highlight = 0;
        }
        o.pick.clone()
    })
}

/// `PluginQuickPick` (PluginQuickPick.tsx:13-87) for `request`.
pub fn view<S: Host>(state: &S, request: &QuickPickRequest) -> El {
    let theme = use_theme();
    let id: Rc<str> = request.id.as_str().into();
    let many = request.options.can_pick_many;
    let key = edit_key(&id);
    let blank = TextEdit::new("");
    let edit = state.ui().surface_kit.edits.get(&key).unwrap_or(&blank);
    let pick = local_state(request, &edit.text);
    let rows = shown(&request.items, &edit.text);
    let at = pick.highlight.min(rows.len().saturating_sub(1));
    let list: Vec<El> = if rows.is_empty() {
        vec![empty_state("magnifyingglass", "No matches", None)]
    } else {
        rows.iter()
            .enumerate()
            .map(|(index, item)| {
                let checked = many.then(|| pick.picked.contains(&item.id));
                let hovered = pick.hover.as_deref() == Some(item.id.as_str());
                pick_row::<S>(&theme, item, index == at, checked, hovered, Rc::clone(&id))
            })
            .collect()
    };
    let (on_submit, on_escape, on_arrow) = (Rc::clone(&id), Rc::clone(&id), Rc::clone(&id));
    let keys = FieldKeys {
        submit: Some(Box::new(move |s: &mut S, _shift: bool, _tx: &mut Tx| {
            submit(s, &on_submit)
        })),
        escape: Some(Box::new(move |s: &mut S, _tx: &mut Tx| {
            resolve(s, &on_escape, None)
        })),
        arrow: Some(Box::new(move |s: &mut S, step: i8, tx: &mut Tx| {
            arrow(s, &on_arrow, step, tx)
        })),
        extra: Vec::new(),
    };
    let placeholder = request.options.placeholder.as_deref().unwrap_or("Search");
    let field = SearchField::new(edit, move |s: &mut S| kit(s).edit(&key, ""), placeholder)
        .autofocus()
        .keys(keys)
        .build(&theme);
    let list = col()
        .key(LIST)
        .w_full()
        .max_h(QUICK_PICK_HEIGHT)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(|pos: ScrollPos| with(|o| o.pick.scroll_y = pos.offset[1]))
        .children(list);
    let mut body = col().w_full().gap(space::S);
    if let Some(title) = title_row(request) {
        body = body.child(title);
    }
    body = body.child(field).child(list);
    if many {
        body = body.child(footer::<S>(&theme, pick.picked.len(), &id));
    }
    let dismiss = Rc::clone(&id);
    Dialog::<S>::new(SheetSize::M)
        .pad(space::M)
        .animated(true)
        .on_dismiss(move |s: &mut S, _tx: &mut Tx| resolve(s, &dismiss, None))
        .build(&format!("plugin-quick-pick:{id}"), || body)
}

/// The title and, under an own title, the plugin (PluginQuickPick.tsx:40-51).
fn title_row(request: &QuickPickRequest) -> Option<El> {
    let plugin = plugin_title(request.plugin);
    let title = request.options.title.as_deref().or(plugin)?;
    let mut line = row().w_full().gap(space::S).px(space::XS).center_y().child(
        Text::new(title)
            .weight(WeightName::Semibold)
            .lines(1)
            .build()
            .grow(1.0)
            .min_w(0.0),
    );
    if let (Some(_), Some(plugin)) = (&request.options.title, plugin) {
        line = line.child(
            Text::new(plugin)
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build(),
        );
    }
    Some(line)
}

/// The count of checked items, Cancel and Done (PluginQuickPick.tsx:75-83).
fn footer<S: Host>(theme: &Theme, count: usize, id: &Rc<str>) -> El {
    let (cancel, done) = (Rc::clone(id), Rc::clone(id));
    row()
        .w_full()
        .gap(space::S)
        .center_y()
        .child(
            Text::new(format!("{count} selected"))
                .size(TypeSize::Caption)
                .tone(|r| r.text_tertiary)
                .build()
                .grow(1.0),
        )
        .child(Push::new("Cancel").build(theme, move |s: &mut S| resolve(s, &cancel, None)))
        .child(
            Push::new("Done")
                .kind(PushKind::Primary)
                .build(theme, move |s: &mut S| confirm(s, &done)),
        )
}

fn icon_box(glyph: El) -> El {
    el().size(ICON_BOX, ICON_BOX).center().child(glyph)
}

/// `PickRow` (PluginQuickPick.tsx:89-108): the check in many-choice mode, the icon, the title and subtitle, and
/// the badge.
fn pick_row<S: Host>(
    theme: &Theme,
    item: &QuickPickItem,
    highlighted: bool,
    checked: Option<bool>,
    hovered: bool,
    id: Rc<str>,
) -> El {
    let roles = &theme.roles;
    // The kit has no "circle" glyph (Ardia's unchecked symbol), so the ring is drawn.
    let check = checked.map(|on| {
        icon_box(if on {
            symbol(
                "checkmark.circle.fill",
                ICON,
                WeightName::Regular,
                roles.form_accent,
            )
        } else {
            el().size(ICON - 2.0, ICON - 2.0)
                .radius((ICON - 2.0) / 2.0)
                .border(1.25, roles.text_tertiary)
        })
    });
    let icon = item
        .icon
        .map(|name| icon_box(symbol(name, ICON, WeightName::Regular, roles.icon)));
    let subtitle = item.subtitle.clone().map(|t| {
        Text::new(t)
            .size(TypeSize::Small)
            .tone(|r| r.text_secondary)
            .lines(1)
            .build()
            .shrink()
    });
    let badge = item
        .badge
        .clone()
        .map(|b| Badge::new(b).tone(BadgeTone::Chip).build());
    let title = item.title.clone();
    let (item_id, hover_id) = (item.id.clone(), item.id.clone());
    ListRow::new()
        .selected(highlighted)
        .hovered(hovered)
        .height(ITEM_HEIGHT)
        .build(|_| {
            row()
                .w_full()
                .gap(space::M)
                .center_y()
                .children(check)
                .children(icon)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(space::S)
                        .center_y()
                        .child(Text::new(title).lines(1).build().shrink())
                        .children(subtitle),
                )
                .children(badge)
        })
        .key(format!("pick-row:{}", item.id))
        .role("option")
        .on_press(move |s: &mut S| choose(s, &id, &item_id))
        .on_hover_change(move |_: &mut S, on: bool, _: &mut Tx| {
            with(|o| {
                if on {
                    o.pick.hover = Some(hover_id.clone());
                } else if o.pick.hover.as_deref() == Some(hover_id.as_str()) {
                    o.pick.hover = None;
                }
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::overlays::fixture::plugin_overlay_fixture;

    #[test]
    fn the_highlight_wraps_and_checks_survive_filtering() {
        assert_eq!(wrap(0, -1, 4), 3);
        assert_eq!(wrap(3, 1, 4), 0);
        let mut f = plugin_overlay_fixture();
        f.show_quick_pick(true);
        let request = f.quick_pick.unwrap();
        let mut pick = PickState::fresh(&request);
        assert_eq!(pick.picked, ["t1", "t3"], "the supplied checked items");
        assert_eq!(shown(&request.items, "buy")[0].id, "t5", "keywords match");
        toggle(&mut pick.picked, "t1");
        toggle(&mut pick.picked, "t5");
        assert_eq!(pick.picked, ["t3", "t5"]);
        assert!(shown(&request.items, "zzz").is_empty());
    }
}
