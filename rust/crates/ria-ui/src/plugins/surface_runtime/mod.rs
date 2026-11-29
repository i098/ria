// Ported from ardia apps/browser/src/components/plugins/SurfaceActions.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The plugin surface actions (`Route::PluginSurfaceActions`, issue #248): a fixture surface with a searchable
//! list, a detail pane, a form and their action panels, over the placeholder provider of [`fixture`].
//!
//! The screen takes the keys: a shortcut that a panel wins runs its action, other characters type in the search,
//! the arrows move the active row and scroll only as far as it needs, Return opens the detail pane, Escape closes
//! the menu, then the pane.
//!
//! Changes from Ardia:
//! - Ardia has no screen of its own for these parts: a plugin surface mounts them. This route mounts them over the
//!   fixture surface so that a user can open them with `RIA_OPEN=plugin-surface-actions`.

pub mod actions;
pub mod fixture;
pub mod form_values;
pub mod nodes;
pub mod shortcuts;

use rune::{Cx, El, Key, KeyEvent, ScrollPos, ScrollSpec, Tx, col, el, row};

use self::actions::{action_buttons, action_menu, action_menu_button, result_tone, title_of};
use self::fixture::{LIST_HEIGHT, PanelId, ROW_HEIGHT, SurfaceActionsState, with};
use self::form_values::{FormValue, field_nodes, form_values};
use self::nodes::{actions_in, prop, str_};
use self::shortcuts::{key_event_of, panel_shortcuts, shortcut_hint};
use crate::host::Host;
use crate::ui::controls::{Lit, Pill};
use crate::ui::primitives::{Role, Text};
use crate::ui::theme::{ColorRoles, Theme, TypeSize, WeightName, space, use_theme};

/// The scroll key of the list.
const LIST: &str = "surface-list";
/// The menu's distance from the top and the right of the screen.
const MENU_TOP: f32 = 56.0;
const MENU_RIGHT: f32 = 24.0;
/// The results the screen lists, newest first.
const RESULTS_SHOWN: usize = 5;

thread_local! {
    static MENU_LIT: Lit = Lit::new(false);
    static DETAIL_LIT: Lit = Lit::new(false);
}

/// The screen of `Route::PluginSurfaceActions`.
pub fn view<S: Host>(_state: &S, _cx: &mut Cx<S>) -> El {
    let theme = use_theme();
    let st = with(|st| st.clone());
    let mut body = col()
        .key("plugin-surface-actions")
        .w_full()
        .h_full()
        .padding(space::XL)
        .gap(space::M)
        .fill(theme.roles.card)
        .focusable(true)
        .autofocus()
        .on_key(on_key::<S>)
        .child(header::<S>(&theme, &st))
        .child(search_line(&st))
        .child(list::<S>(&theme, &st));
    if st.detail_open {
        body = body.child(detail::<S>(&theme, &st));
    }
    body = body
        .child(form::<S>(&theme, &st))
        .child(panel_row::<S>(
            &theme,
            &st,
            PanelId::Root,
            "Surface actions",
        ))
        .child(host_row::<S>(&theme, &st))
        .child(results(&st));
    let mut screen = el().w_full().h_full().child(body);
    if let Some(menu) = st.menu {
        let actions = actions_in(Some(st.panel(menu)));
        let hints = panel_shortcuts(&actions, &st.host);
        screen = screen.child(action_menu::<S>(
            &actions,
            &hints,
            MENU_TOP,
            MENU_RIGHT,
            move |_: &mut S, index| choose(menu, index),
            |_: &mut S, _| with(|st| st.menu = None),
        ));
    }
    screen
}

fn label(content: impl Into<String>, size: TypeSize, tone: Role) -> El {
    Text::new(content).size(size).tone(tone).build()
}

fn secondary(r: &ColorRoles) -> rune::Color {
    r.text_secondary
}

fn tertiary(r: &ColorRoles) -> rune::Color {
    r.text_tertiary
}

fn primary(r: &ColorRoles) -> rune::Color {
    r.text_primary
}

/// The title of the surface and the ellipsis of its root panel.
fn header<S: Host>(theme: &Theme, st: &SurfaceActionsState) -> El {
    let actions = actions_in(Some(st.panel(PanelId::Root)));
    let mut header = row().w_full().center_y().gap(space::S).child(
        col()
            .grow(1.0)
            .child(
                Text::new(st.fixture.title.clone())
                    .size(TypeSize::Title)
                    .weight(WeightName::Semibold)
                    .build(),
            )
            .child(label(
                format!("Plugin “{}”", st.fixture.plugin),
                TypeSize::Small,
                tertiary,
            )),
    );
    let lit = MENU_LIT.with(Lit::clone);
    if let Some(button) = action_menu_button::<S>(theme, &lit, &actions, "Actions", |_| {
        with(|st| st.menu = Some(PanelId::Root));
    }) {
        header = header.child(button);
    }
    header
}

/// The search as typed: the screen takes the characters.
fn search_line(st: &SurfaceActionsState) -> El {
    let (text, tone): (String, Role) = if st.query.is_empty() {
        ("Type to search the list".into(), tertiary)
    } else {
        (format!("Search: {}", st.query), primary)
    };
    label(text, TypeSize::Body, tone)
}

/// The filtered rows; the active one is selected, a press makes it active and opens its detail pane.
fn list<S: Host>(theme: &Theme, st: &SurfaceActionsState) -> El {
    let items = st.filtered();
    if items.is_empty() {
        return label("No results", TypeSize::Body, secondary).h(LIST_HEIGHT);
    }
    let rows = items.iter().enumerate().map(|(index, item)| {
        let mut r = col()
            .key(item.id.clone())
            .w_full()
            .h(ROW_HEIGHT)
            .px(space::M)
            .justify_center()
            .radius(space::XS)
            .child(label(item.title.clone(), TypeSize::Body, primary))
            .child(label(item.subtitle.clone(), TypeSize::Small, secondary))
            .on_press(move |_: &mut S| {
                with(|st| {
                    st.active = index;
                    open_detail(st, true);
                })
            });
        if index == st.active {
            r = r.fill(theme.roles.row_selected);
        }
        r
    });
    col()
        .key(LIST)
        .w_full()
        .h(LIST_HEIGHT)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset(|pos: ScrollPos| with(|st| st.frames.viewport.y = pos.offset[1]))
        .children(rows)
}

/// The detail pane of the active row with its own action panel (depth 1).
fn detail<S: Host>(theme: &Theme, st: &SurfaceActionsState) -> El {
    let title = st
        .filtered()
        .get(st.active)
        .map_or_else(String::new, |i| i.title.clone());
    let actions = actions_in(Some(st.panel(PanelId::Detail)));
    let lit = DETAIL_LIT.with(Lit::clone);
    let mut top = row()
        .w_full()
        .center_y()
        .child(label(title, TypeSize::Body, primary).grow(1.0));
    if let Some(button) = action_menu_button::<S>(theme, &lit, &actions, "Detail actions", |_| {
        with(|st| st.menu = Some(PanelId::Detail));
    }) {
        top = top.child(button);
    }
    col()
        .key("detail")
        .w_full()
        .gap(space::S)
        .padding(space::M)
        .radius(space::S)
        .fill(theme.roles.row_hover)
        .child(top)
        .child(panel_row::<S>(theme, st, PanelId::Detail, "Detail actions"))
}

/// The form: each field's value as `formValues` collects it, and its action panel.
fn form<S: Host>(theme: &Theme, st: &SurfaceActionsState) -> El {
    let fields = field_nodes(&st.fixture.form);
    let values = form_values(&fields, &st.edits);
    let rows = values.into_iter().map(|(id, value)| {
        let title = fields
            .iter()
            .find(|f| str_(prop(f, "id")).as_deref() == Some(id.as_str()))
            .and_then(|f| str_(prop(f, "title")))
            .unwrap_or_else(|| id.clone());
        let shown = match &value {
            FormValue::Bool(on) => {
                let flip = id.clone();
                let on = *on;
                Pill::chip(if on { "On" } else { "Off" })
                    .primary(on)
                    .build(theme, move |_: &mut S| {
                        with(|st| set_edit(st, &flip, FormValue::Bool(!on)))
                    })
            }
            FormValue::Text(text) => label(format!("“{text}”"), TypeSize::Body, primary),
        };
        row()
            .w_full()
            .center_y()
            .gap(space::S)
            .child(label(title, TypeSize::Body, secondary).grow(1.0))
            .child(shown)
    });
    col()
        .key("form")
        .w_full()
        .gap(space::XS)
        .child(label("Form", TypeSize::Small, tertiary))
        .children(rows)
        .child(panel_row::<S>(theme, st, PanelId::Form, "Form actions"))
}

/// The buttons of one panel, with the hints of the shortcuts they win.
fn panel_row<S: Host>(theme: &Theme, st: &SurfaceActionsState, panel: PanelId, name: &str) -> El {
    let actions = actions_in(Some(st.panel(panel)));
    let hints = panel_shortcuts(&actions, &st.host);
    let legend: Vec<String> = actions
        .iter()
        .zip(&hints)
        .filter_map(|(a, s)| Some(format!("{} {}", shortcut_hint(s.as_ref())?, title_of(a))))
        .collect();
    let mut panel_col = col().w_full().gap(space::XS);
    if let Some(buttons) =
        action_buttons::<S>(theme, &actions, &hints, true, move |_: &mut S, index| {
            run_panel(panel, index)
        })
    {
        panel_col = panel_col.child(buttons);
    }
    panel_col.child(label(
        format!("{name}: {}", legend.join(" · ")),
        TypeSize::Caption,
        tertiary,
    ))
}

/// The browser's shortcuts, and the button that gives it one more so that the bindings recalculate.
fn host_row<S: Host>(theme: &Theme, st: &SurfaceActionsState) -> El {
    let extra = &st.fixture.host_extra;
    let held = st.host.contains(extra);
    let names: Vec<String> = st
        .host
        .iter()
        .map(|h| format!("{} {}", host_hint(h), h.command))
        .collect();
    let title = if held {
        format!("Give {} back to the plugin", host_hint(extra))
    } else {
        format!("Give {} to the browser", host_hint(extra))
    };
    row()
        .w_full()
        .center_y()
        .gap(space::S)
        .child(
            label(
                format!("Browser holds: {}", names.join(" · ")),
                TypeSize::Small,
                secondary,
            )
            .grow(1.0),
        )
        .child(Pill::prompt(title).build(theme, |_: &mut S| with(|st| st.toggle_host_extra())))
}

fn host_hint(h: &shortcuts::HostShortcut) -> String {
    let order = [
        (
            ria_state::shared::plugin_shortcuts::PluginShortcutModifier::Control,
            '⌃',
        ),
        (
            ria_state::shared::plugin_shortcuts::PluginShortcutModifier::Option,
            '⌥',
        ),
        (
            ria_state::shared::plugin_shortcuts::PluginShortcutModifier::Shift,
            '⇧',
        ),
        (
            ria_state::shared::plugin_shortcuts::PluginShortcutModifier::Command,
            '⌘',
        ),
    ];
    let glyphs: String = order
        .iter()
        .filter(|(m, _)| h.modifiers.contains(m))
        .map(|(_, g)| *g)
        .collect();
    glyphs + &h.key.to_uppercase()
}

/// The results of the actions, newest first.
fn results(st: &SurfaceActionsState) -> El {
    let lines = st
        .results
        .iter()
        .rev()
        .take(RESULTS_SHOWN)
        .map(|r| label(st.describe(r), TypeSize::Small, result_tone(r)));
    let empty = st.results.is_empty();
    col()
        .key("results")
        .w_full()
        .gap(space::XXS)
        .child(label(
            if empty {
                "Press an action or its shortcut"
            } else {
                "Results"
            },
            TypeSize::Small,
            tertiary,
        ))
        .children(lines)
}

fn run_panel(panel: PanelId, index: usize) {
    with(|st| {
        let action = actions_in(Some(st.panel(panel)))
            .get(index)
            .map(|a| (*a).clone());
        if let Some(action) = action {
            st.run(&action);
        }
    });
}

fn choose(panel: PanelId, index: usize) {
    with(|st| st.menu = None);
    run_panel(panel, index);
}

fn set_edit(st: &mut SurfaceActionsState, id: &str, value: FormValue) {
    match st.edits.iter_mut().find(|(k, _)| k == id) {
        Some(edit) => edit.1 = value,
        None => st.edits.push((id.to_owned(), value)),
    }
}

/// Open or close the detail pane; its panel registers and unregisters with it.
fn open_detail(st: &mut SurfaceActionsState, open: bool) {
    st.detail_open = open;
    st.mount(PanelId::Detail, open);
}

/// Move the active row by `step` and reveal it.
fn step(st: &mut SurfaceActionsState, step: isize, tx: &mut Tx) {
    let count = st.filtered().len();
    if count == 0 {
        return;
    }
    st.active = (st.active as isize + step).clamp(0, count as isize - 1) as usize;
    let key = st.filtered()[st.active].id.clone();
    if let Some(y) = st.frames.reveal(&key) {
        tx.scroll_to_y(LIST, y);
    }
}

fn on_key<S: Host>(_: &mut S, key: &KeyEvent, tx: &mut Tx) -> bool {
    with(|st| {
        if let Some(action) = st.scope.press(&key_event_of(key), &st.host).cloned() {
            st.menu = None;
            st.run(&action);
            return true;
        }
        if key.mods.cmd || key.mods.ctrl {
            return false;
        }
        match &key.key {
            Key::Escape if st.menu.is_some() => st.menu = None,
            Key::Escape if st.detail_open => open_detail(st, false),
            Key::Up => step(st, -1, tx),
            Key::Down => step(st, 1, tx),
            Key::Enter => {
                let open = !st.detail_open;
                open_detail(st, open);
            }
            Key::Backspace if !st.query.is_empty() => {
                st.query.pop();
                search_changed(st, tx);
            }
            Key::Text(t) if !t.chars().any(char::is_control) => {
                st.query.push_str(t);
                search_changed(st, tx);
            }
            _ => return false,
        }
        true
    })
}

fn search_changed(st: &mut SurfaceActionsState, tx: &mut Tx) {
    st.active = 0;
    st.relayout();
    st.frames.viewport.y = 0.0;
    tx.scroll_to_y(LIST, 0.0);
}
