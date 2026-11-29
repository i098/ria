// Ported from ardia apps/browser/src/components/ui/Field.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The text fields of `Field.tsx` (`SearchField`, `TextField`) and the keys they listen for (`fieldKeys.ts`).
//!
//! Changes from Ardia:
//! - A field edits a `rune::TextEdit` the screen keeps, routed back with `El::on_edit`; Ardia takes a string and an
//!   `onChangeText`.
//! - `keyDownEvents` is one list of extra keys and [`route_key`]: Escape, Enter, then the arrows when the field has a
//!   handler for them, then the first extra key that matches.
//! - A key a field routes never reaches the editor or the elements around it. Ardia's handler calls no
//!   `preventDefault`, so its editor still acts on a routed key, and Rune's editor would submit on Enter.
//! - A multi-line field breaks the line on Enter itself, as Ardia's does: Rune's editor leaves the line break to the
//!   app.
//! - `selectOnFocus`, `onBlur` and `OutsidePressArea` are not built: Rune has no select-all-on-focus and no
//!   per-element focus callback (`App::on_focus` is window-wide), and the area adds none around the field.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, Mods, TextEdit, Tx, edit_access, el, row, text, text_input};

use crate::ui::motion::press::button_motion;
use crate::ui::primitives::symbol;
use crate::ui::theme::Theme;
use crate::ui::theme::look;
use crate::ui::theme::tokens::{opacity, space};

use super::{button::press_scale, button_kinds::HAIRLINE_X2};

const FIELD_HEIGHT: f32 = 24.0;
const SEARCH_HEIGHT: f32 = 28.0;
/// `MULTILINE_HEIGHT` (Field.tsx:195).
const MULTILINE_HEIGHT: f32 = 96.0;
const GLYPH: f32 = 12.0;
const GLYPH_BOX: f32 = 14.0;
/// `BARE_SEARCH` (Field.tsx:18).
const BARE_GLYPH: f32 = 13.0;
const BARE_GLYPH_BOX: f32 = 16.0;
/// `CLEAR_GLYPH` (Field.tsx:272).
const CLEAR_GLYPH: f32 = 12.0;
const CLEAR_BOX: f32 = 16.0;

/// A key a field listens for with the exact modifiers it needs (`ExtraKey`, fieldKeys.ts:3).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraKey {
    pub key: Key,
    pub mods: Mods,
}

impl ExtraKey {
    pub fn new(key: Key) -> Self {
        ExtraKey {
            key,
            mods: Mods::default(),
        }
    }
    pub fn shift(mut self) -> Self {
        self.mods.shift = true;
        self
    }
    pub fn alt(mut self) -> Self {
        self.mods.alt = true;
        self
    }
    pub fn ctrl(mut self) -> Self {
        self.mods.ctrl = true;
        self
    }
    /// Command on macOS, Ctrl elsewhere: the platform's primary shortcut modifier.
    pub fn cmd(mut self) -> Self {
        if cfg!(target_os = "macos") {
            self.mods.logo = true;
        } else {
            self.mods.ctrl = true;
        }
        self.mods.cmd = true;
        self
    }
}

/// The listener a key press reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKey {
    Escape,
    /// Enter, with Shift held or not.
    Submit {
        shift: bool,
    },
    ArrowDown,
    ArrowUp,
    /// The extra key at this index of the field's list.
    Extra(usize),
}

/// Which listener `key` reaches (Field.tsx:17, 52): Escape, Enter, Down and Up in that order, then the first extra
/// key that matches. A field that does not take the arrows leaves them to the editor.
pub fn route_key<'a>(
    key: &KeyEvent,
    arrows: bool,
    extra: impl IntoIterator<Item = &'a ExtraKey>,
) -> Option<FieldKey> {
    let plain = |mods: Mods| !mods.cmd && !mods.alt && !mods.ctrl;
    match &key.key {
        Key::Escape => Some(FieldKey::Escape),
        Key::Enter if plain(key.mods) => Some(FieldKey::Submit {
            shift: key.mods.shift,
        }),
        // Ardia lists the arrows with no modifier flag, so only the bare key matches (fieldKeys.ts:17).
        Key::Down if arrows && key.mods == Mods::default() => Some(FieldKey::ArrowDown),
        Key::Up if arrows && key.mods == Mods::default() => Some(FieldKey::ArrowUp),
        Key::Enter | Key::Down | Key::Up => None,
        _ => extra
            .into_iter()
            .position(|extra| extra.key == key.key && extra.mods == key.mods)
            .map(FieldKey::Extra),
    }
}

/// A listener that reports `A` to the screen.
type Handler<S, A> = Box<dyn Fn(&mut S, A, &mut Tx)>;
/// A listener that only acts on the screen.
type Action<S> = Box<dyn Fn(&mut S, &mut Tx)>;
/// A listener for an extra key; true keeps the key from the elements around.
type Check<S> = Box<dyn Fn(&mut S, &mut Tx) -> bool>;

/// What a field does with the keys it routes (Field.tsx:29-52, 91-97, 182-186). A listener left out does nothing.
pub struct FieldKeys<S: 'static> {
    /// Enter, with Shift held or not. A multi-line field never reports it.
    pub submit: Option<Handler<S, bool>>,
    /// Escape. A search field with none clears its text; a text field with none leaves the key alone.
    pub escape: Option<Action<S>>,
    /// Down and Up: one step down (1) or up (-1). A field takes the arrows only when it has this.
    pub arrow: Option<Handler<S, i8>>,
    /// The extra keys and what each does; true keeps the key from the elements around.
    pub extra: Vec<(ExtraKey, Check<S>)>,
}

impl<S: 'static> Default for FieldKeys<S> {
    fn default() -> Self {
        FieldKeys {
            submit: None,
            escape: None,
            arrow: None,
            extra: Vec::new(),
        }
    }
}

type Access<S> = Rc<dyn Fn(&mut S) -> &mut TextEdit>;

impl<S: 'static> FieldKeys<S> {
    /// Wire a field's edits, focus and keys.
    fn input(self, edit: Access<S>, field: El, escape_clears: bool, multiline: bool) -> El {
        if super::inert() {
            return field;
        }
        let on_edit = Rc::clone(&edit);
        let field = field.on_edit(edit_access(move |s: &mut S| on_edit(s)));
        field.on_input_key(move |s: &mut S, key: &KeyEvent, tx: &mut Tx| {
            self.press(s, key, tx, &*edit, escape_clears, multiline)
        })
    }

    /// Route `key`; true keeps it from the editor and the elements around.
    fn press(
        &self,
        s: &mut S,
        key: &KeyEvent,
        tx: &mut Tx,
        edit: &dyn Fn(&mut S) -> &mut TextEdit,
        escape_clears: bool,
        multiline: bool,
    ) -> bool {
        match route_key(
            key,
            self.arrow.is_some(),
            self.extra.iter().map(|(extra, _)| extra),
        ) {
            Some(FieldKey::Escape) => match &self.escape {
                Some(escape) => escape(s, tx),
                // A search field with no handler clears its text (Field.tsx:93).
                None if escape_clears => edit(s).replace_text(""),
                None => return false,
            },
            // A multi-line field breaks the line and does not submit: `onSubmitEditing` fires for a single-line
            // field only.
            Some(FieldKey::Submit { shift }) => {
                if multiline {
                    edit(s).insert("\n");
                } else if let Some(submit) = &self.submit {
                    submit(s, shift, tx);
                }
            }
            Some(FieldKey::ArrowDown | FieldKey::ArrowUp) => {
                if let Some(arrow) = &self.arrow {
                    arrow(s, if key.key == Key::Down { 1 } else { -1 }, tx);
                }
            }
            Some(FieldKey::Extra(index)) => return (self.extra[index].1)(s, tx),
            None => return false,
        }
        true
    }
}

/// The `look` of a search field (Field.tsx:41): a boxed field, or a bare one on a toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchLook {
    #[default]
    Field,
    Bare,
}

/// `SearchField` (Field.tsx:32-116). The screen keeps the field's text as a `TextEdit`.
pub struct SearchField<'a, S: 'static> {
    pub edit: &'a TextEdit,
    /// Where the field's text lives in the screen.
    pub access: Access<S>,
    pub placeholder: &'a str,
    pub look: SearchLook,
    pub autofocus: bool,
    pub width: Option<f32>,
    pub keys: FieldKeys<S>,
}

impl<'a, S: 'static> SearchField<'a, S> {
    pub fn new(
        edit: &'a TextEdit,
        access: impl Fn(&mut S) -> &mut TextEdit + 'static,
        placeholder: &'a str,
    ) -> Self {
        SearchField {
            edit,
            access: Rc::new(access),
            placeholder,
            look: SearchLook::Field,
            autofocus: false,
            width: None,
            keys: FieldKeys::default(),
        }
    }
    pub fn look(mut self, look: SearchLook) -> Self {
        self.look = look;
        self
    }
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn keys(mut self, keys: FieldKeys<S>) -> Self {
        self.keys = keys;
        self
    }

    pub fn build(self, theme: &Theme) -> El {
        let roles = &theme.roles;
        let bare = self.look == SearchLook::Bare;
        let (glyph, glyph_box) = if bare {
            (BARE_GLYPH, BARE_GLYPH_BOX)
        } else {
            (GLYPH, GLYPH_BOX)
        };
        let mut field = row()
            .items_center()
            .gap(if bare { space::S } else { space::XS });
        if let Some(width) = self.width {
            field = field.w(width);
        }
        if !bare {
            field = field
                .h(SEARCH_HEIGHT)
                .radius(look::radius(look::RadiusName::Tile))
                .px(space::M)
                .fill(roles.field)
                .border(HAIRLINE_X2, roles.field_border);
        }
        let field = field.child(el().size(glyph_box, glyph_box).center().child(symbol(
            "magnifyingglass",
            glyph,
            look::WeightName::Regular,
            roles.text_secondary,
        )));
        // A bare search field reads a size up and takes the panel's placeholder colour (Field.tsx:53, 97).
        let (size, placeholder) = if bare {
            (look::TypeSize::Title, roles.placeholder)
        } else {
            (look::TypeSize::Body, roles.text_tertiary)
        };
        let mut input = text_input(self.edit, super::font(size, look::WeightName::Regular))
            .single_line()
            .color(roles.text_primary)
            .caret(roles.text_primary, roles.selection)
            .placeholder(self.placeholder, placeholder);
        if self.autofocus {
            input = input.autofocus();
        }
        let mut field = field.child(
            self.keys
                .input(Rc::clone(&self.access), input, true, false)
                .grow(1.0),
        );
        // A boxed field with text shows a clear button (Field.tsx:101).
        if !bare && !self.edit.text.is_empty() {
            let access = Rc::clone(&self.access);
            let clear = el().size(CLEAR_BOX, CLEAR_BOX).center().child(symbol(
                "xmark.circle.fill",
                CLEAR_GLYPH,
                look::WeightName::Regular,
                roles.text_tertiary,
            ));
            let clear = press_scale(clear, true, button_motion::ICON_PRESS_SCALE).help("Clear");
            field = field.child(if super::inert() {
                clear
            } else {
                clear.on_press(move |s: &mut S| access(s).replace_text(""))
            });
        }
        field
    }
}

/// `TextField` (Field.tsx:118-192). The screen keeps the field's text as a `TextEdit`.
pub struct TextField<'a, S: 'static> {
    pub edit: &'a TextEdit,
    /// Where the field's text lives in the screen.
    pub access: Access<S>,
    pub placeholder: Option<&'a str>,
    pub autofocus: bool,
    pub secure: bool,
    pub multiline: bool,
    pub mono: bool,
    pub invalid: bool,
    pub disabled: bool,
    pub width: Option<f32>,
    pub keys: FieldKeys<S>,
}

impl<'a, S: 'static> TextField<'a, S> {
    pub fn new(
        edit: &'a TextEdit,
        access: impl Fn(&mut S) -> &mut TextEdit + 'static,
        placeholder: &'a str,
    ) -> Self {
        TextField {
            edit,
            access: Rc::new(access),
            placeholder: Some(placeholder),
            autofocus: false,
            secure: false,
            multiline: false,
            mono: false,
            invalid: false,
            disabled: false,
            width: None,
            keys: FieldKeys::default(),
        }
    }
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    pub fn secure(mut self) -> Self {
        self.secure = true;
        self
    }
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn invalid(mut self) -> Self {
        self.invalid = true;
        self
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn keys(mut self, keys: FieldKeys<S>) -> Self {
        self.keys = keys;
        self
    }

    pub fn build(self, theme: &Theme) -> El {
        let roles = &theme.roles;
        let multiline = self.multiline;
        let mut style = super::font(look::TypeSize::Body, look::WeightName::Regular);
        if multiline {
            style = style.lh(look::prose_line_height::body());
        }
        if self.mono {
            style = look::with_mono(style);
        }
        let placeholder = self.placeholder.unwrap_or_default();
        let input = if self.disabled {
            // A disabled field shows its text and takes no edit (Field.tsx:150).
            let shown = if self.edit.text.is_empty() {
                text(placeholder.to_owned()).color(roles.text_tertiary)
            } else {
                text(self.edit.text.clone()).color(roles.text_primary)
            };
            let shown = shown.font(style).grow(1.0);
            if self.secure { shown.secure() } else { shown }
        } else {
            let mut input = text_input(self.edit, style)
                .color(roles.text_primary)
                .caret(roles.text_primary, roles.selection)
                .placeholder(placeholder, roles.text_tertiary);
            if !multiline {
                input = input.single_line();
            }
            if self.secure {
                input = input.secure();
            }
            if self.autofocus {
                input = input.autofocus();
            }
            if self.invalid {
                input = input.invalid(true);
            }
            self.keys
                .input(self.access, input, false, multiline)
                .grow(1.0)
        };
        let mut box_ = el()
            .radius(look::radius(look::RadiusName::Control))
            .fill(roles.field)
            .border(
                HAIRLINE_X2,
                if self.invalid {
                    roles.destructive
                } else {
                    roles.field_border
                },
            );
        if let Some(width) = self.width {
            box_ = box_.w(width);
        }
        // A multi-line field is tall, padded and top-aligned (Field.tsx:155-159).
        if multiline {
            box_ = box_
                .h(MULTILINE_HEIGHT)
                .px(space::M)
                .py(space::M)
                .items_start()
                .child(input);
        } else {
            box_ = box_.h(FIELD_HEIGHT).px(space::M).center_y().child(input);
        }
        if self.disabled {
            el().opacity(opacity::DISABLED).child(box_)
        } else {
            box_
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, mods: Mods) -> KeyEvent {
        KeyEvent { key, mods }
    }

    #[test]
    fn a_search_field_routes_escape_enter_and_the_arrows() {
        let none = Mods::default();
        assert_eq!(
            route_key(&key(Key::Escape, none), true, &[]),
            Some(FieldKey::Escape)
        );
        assert_eq!(
            route_key(&key(Key::Enter, none), true, &[]),
            Some(FieldKey::Submit { shift: false })
        );
        let shift = Mods {
            shift: true,
            ..none
        };
        assert_eq!(
            route_key(&key(Key::Enter, shift), true, &[]),
            Some(FieldKey::Submit { shift: true })
        );
        assert_eq!(
            route_key(&key(Key::Down, none), true, &[]),
            Some(FieldKey::ArrowDown)
        );
        assert_eq!(
            route_key(&key(Key::Up, none), true, &[]),
            Some(FieldKey::ArrowUp)
        );
    }

    #[test]
    fn a_field_without_an_arrow_handler_leaves_the_arrows_to_the_editor() {
        let none = Mods::default();
        assert_eq!(route_key(&key(Key::Down, none), false, &[]), None);
        assert_eq!(route_key(&key(Key::Up, none), false, &[]), None);
        assert_eq!(
            route_key(&key(Key::Escape, none), false, &[]),
            Some(FieldKey::Escape)
        );
    }

    #[test]
    fn a_modified_enter_or_arrow_is_no_field_key() {
        let cmd = ExtraKey::new(Key::Enter).cmd().mods;
        assert_eq!(route_key(&key(Key::Enter, cmd), true, &[]), None);
        assert_eq!(
            route_key(
                &key(
                    Key::Down,
                    Mods {
                        shift: true,
                        ..Mods::default()
                    }
                ),
                true,
                &[]
            ),
            None
        );
    }

    #[test]
    fn an_extra_key_needs_its_exact_modifiers() {
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        let cmd = Mods {
            cmd: true,
            logo: true,
            ..Mods::default()
        };
        let extra = [
            ExtraKey::new(Key::Function(1)).shift(),
            ExtraKey {
                key: Key::Text("k".into()),
                mods: cmd,
            },
        ];
        assert_eq!(
            route_key(&key(Key::Function(1), shift), false, &extra),
            Some(FieldKey::Extra(0))
        );
        assert_eq!(
            route_key(&key(Key::Function(1), Mods::default()), false, &extra),
            None
        );
        assert_eq!(
            route_key(&key(Key::Text("k".into()), cmd), false, &extra),
            Some(FieldKey::Extra(1))
        );
        assert_eq!(
            route_key(&key(Key::Text("j".into()), cmd), false, &extra),
            None
        );
    }
}
