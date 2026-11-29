// Ported from ardia apps/browser/src/components/ui/ThemeOverride.tsx, TintInk.tsx, nativeForm.ts,
// toolbarRowContext.ts and lib/toolbarRow.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of those files, with changes.

//! The theme scopes and the two small contexts of the kit.
//!
//! Changes from Ardia:
//! - Ardia's scopes are React contexts: a provider wraps children and `use` reads the nearest one. Rune has no
//!   context here, so each scope is a thread-local slot that a view sets for the part of the tree it builds:
//!   [`with_page_theme`] and [`with_theme_override`] run a closure under a scope, and the shell sets the window
//!   scope with [`set_window_theme`] before it builds the window. A view that builds its children inside the
//!   closure reads the scope; one that returns elements built later does not, so set the scope where the tree
//!   is built, not where the element is placed.
//! - `ThemeOverride` replaces the page context when one is set, else the window context (`ThemeOverride.tsx:5`).
//!   The reader here cannot tell which scope an override replaced, so an override wins over both while it is set.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread::LocalKey;

use super::theme::{Theme, theme_for, tint_theme};

thread_local! {
    static WINDOW: RefCell<Option<Rc<Theme>>> = const { RefCell::new(None) };
    static PAGE: RefCell<Option<Rc<Theme>>> = const { RefCell::new(None) };
    static OVERRIDE: RefCell<Option<Rc<Theme>>> = const { RefCell::new(None) };
    static NATIVE_FORM: RefCell<bool> = const { RefCell::new(false) };
    static TOOLBAR_ROW: RefCell<ToolbarRowKind> = const { RefCell::new(ToolbarRowKind::Regular) };
}

/// Sets the theme of the window scope (`ThemeContext`). The shell calls it before it builds the window.
pub fn set_window_theme(theme: Rc<Theme>) {
    WINDOW.with(|w| *w.borrow_mut() = Some(theme));
}

/// The theme of the window scope, when the shell set one.
pub fn window_theme() -> Option<Rc<Theme>> {
    WINDOW.with(|w| w.borrow().clone())
}

/// Runs `body` under the page scope (`PageThemeContext`): the page theme wins over the window theme.
pub fn with_page_theme<R>(theme: Rc<Theme>, body: impl FnOnce() -> R) -> R {
    scoped(&PAGE, Some(theme), body)
}

/// Sets `slot` to `value` while `body` runs, then puts the last value back, also when `body` panics, so a caught
/// panic does not leave its scope set for the views that build later.
fn scoped<T: Clone + 'static, R>(
    slot: &'static LocalKey<RefCell<T>>,
    value: T,
    body: impl FnOnce() -> R,
) -> R {
    struct Restore<T: Clone + 'static>(&'static LocalKey<RefCell<T>>, T);
    impl<T: Clone + 'static> Drop for Restore<T> {
        fn drop(&mut self) {
            self.0.with(|s| *s.borrow_mut() = self.1.clone());
        }
    }
    let last = slot.with(|s| s.replace(value));
    let _restore = Restore(slot, last);
    body()
}

/// Runs `body` under an override of the window scope (`ThemeContext`): the override wins over the window theme,
/// and a page theme set inside it still wins over the override, as a nearer provider does.
pub fn with_theme_override<R>(theme: Rc<Theme>, body: impl FnOnce() -> R) -> R {
    scoped(&OVERRIDE, Some(theme), body)
}

/// `ThemeOverride.tsx:4-11` `themeOverride`: the override replaces the page scope when one is set, else the
/// window scope.
pub fn theme_override<R>(theme: Rc<Theme>, body: impl FnOnce() -> R) -> R {
    if PAGE.with(|p| p.borrow().is_some()) {
        with_page_theme(theme, body)
    } else {
        with_theme_override(theme, body)
    }
}

/// `TintInk.tsx:5-7`: the override with `tint_theme` of the scoped theme.
pub fn with_tint_ink<R>(body: impl FnOnce() -> R) -> R {
    theme_override(tint_theme(&use_theme()), body)
}

/// `theme.ts:227` `useScopedTheme`: the page theme, else an override of the window theme, else the window theme,
/// else `None`.
pub fn use_scoped_theme() -> Option<Rc<Theme>> {
    PAGE.with(|p| p.borrow().clone())
        .or_else(|| OVERRIDE.with(|o| o.borrow().clone()))
        .or_else(|| WINDOW.with(|w| w.borrow().clone()))
}

/// `theme.ts:229-233` `useTheme`: the scoped theme; outside every scope `plum:dark`.
pub fn use_theme() -> Rc<Theme> {
    use_scoped_theme().unwrap_or_else(|| theme_for("plum:dark", None))
}

/// `nativeForm.ts:3-5`: the form control draws with the platform's native style inside this scope.
pub fn with_native_form<R>(body: impl FnOnce() -> R) -> R {
    scoped(&NATIVE_FORM, true, body)
}

/// `nativeForm.ts:5` `useNativeForm`.
pub fn use_native_form() -> bool {
    NATIVE_FORM.with(|n| *n.borrow())
}

/// `lib/toolbarRow.ts:13-16`: the two toolbar rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarRow {
    pub height: f32,
    pub center: f32,
    pub button: f32,
    pub button_radius: f32,
    pub field: f32,
    pub field_radius: f32,
    pub field_button: f32,
    pub field_button_radius: f32,
    pub extension_button: f32,
}

pub const TOOLBAR_ROWS: [ToolbarRow; 2] = [
    ToolbarRow {
        height: 41.0,
        center: 21.2,
        button: 30.0,
        button_radius: 7.0,
        field: 30.0,
        field_radius: 8.0,
        field_button: 24.0,
        field_button_radius: 5.0,
        extension_button: 28.0,
    },
    ToolbarRow {
        height: 28.0,
        center: 14.0,
        button: 22.0,
        button_radius: 4.0,
        field: 22.0,
        field_radius: 4.0,
        field_button: 18.0,
        field_button_radius: 2.0,
        extension_button: 22.0,
    },
];

/// Which toolbar row a scope uses; the index of [`TOOLBAR_ROWS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarRowKind {
    Regular,
    Compact,
}

impl ToolbarRowKind {
    pub const REGULAR: ToolbarRowKind = ToolbarRowKind::Regular;
    pub const COMPACT: ToolbarRowKind = ToolbarRowKind::Compact;

    /// `lib/toolbarRow.ts:18` `toolbarRowOf`.
    pub const fn of(compact: bool) -> ToolbarRowKind {
        if compact {
            ToolbarRowKind::Compact
        } else {
            ToolbarRowKind::Regular
        }
    }

    pub const fn row(self) -> ToolbarRow {
        TOOLBAR_ROWS[self as usize]
    }
}

/// Runs `body` under a toolbar row (`ToolbarRowContext`).
pub fn with_toolbar_row<R>(row: ToolbarRowKind, body: impl FnOnce() -> R) -> R {
    scoped(&TOOLBAR_ROW, row, body)
}

/// `toolbarRowContext.ts:6` `useToolbarRowContext`: the row of the scope; the regular row outside one.
pub fn use_toolbar_row() -> ToolbarRow {
    TOOLBAR_ROW.with(|t| t.borrow().row())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{ProfileColor, ProfileLook, scoped_theme};

    fn key(theme: &Theme) -> (Option<ProfileColor>, bool) {
        (theme.profile_color, theme.dark)
    }

    #[test]
    fn a_panic_inside_a_scope_restores_the_outer_scope() {
        let outer = theme_for("blue:dark", None);
        let inner = theme_for("red:dark", None);
        with_page_theme(Rc::clone(&outer), || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                with_page_theme(Rc::clone(&inner), || {
                    panic!("view failed");
                })
            }));
            assert!(result.is_err());
            assert!(Rc::ptr_eq(&use_theme(), &outer));
        });
    }

    #[test]
    fn the_page_theme_wins_over_the_window_theme_and_an_override_replaces_the_page_scope() {
        assert_eq!(use_scoped_theme(), None);
        assert_eq!(
            key(&use_theme()),
            (Some(ProfileColor::Plum), true),
            "outside a scope: plum:dark"
        );
        let window = scoped_theme(false, None, true, Default::default(), None, true);
        set_window_theme(Rc::clone(&window));
        assert!(Rc::ptr_eq(&use_theme(), &window));
        let page = scoped_theme(
            false,
            Some(&ProfileLook {
                color: ProfileColor::Green,
                custom: None,
            }),
            false,
            Default::default(),
            None,
            true,
        );
        assert!(Rc::ptr_eq(
            &with_page_theme(Rc::clone(&page), use_theme),
            &page
        ));
        assert!(
            Rc::ptr_eq(&use_theme(), &window),
            "the page scope ends with its closure"
        );

        // An override with no page scope replaces the window scope; a page theme inside it is nearer and wins.
        let over = scoped_theme(false, None, false, Default::default(), None, true);
        let (outer, inner) = theme_override(Rc::clone(&over), || {
            (
                key(&use_theme()),
                with_page_theme(Rc::clone(&page), || key(&use_theme())),
            )
        });
        assert_eq!(outer, (Some(ProfileColor::Plum), false));
        assert_eq!(inner, (Some(ProfileColor::Green), false));
        assert!(
            Rc::ptr_eq(&use_theme(), &window),
            "the override ends with its closure"
        );

        // An override inside a page scope replaces the page scope.
        let replaced = with_page_theme(Rc::clone(&page), || {
            theme_override(Rc::clone(&window), use_theme)
        });
        assert!(Rc::ptr_eq(&replaced, &window));
        WINDOW.with(|w| *w.borrow_mut() = None);
    }

    #[test]
    fn the_tinted_ink_scope_gives_the_tint_theme_without_a_component() {
        let look = ProfileLook {
            color: ProfileColor::Neutral,
            custom: Some(Rc::new(crate::ui::theme::CustomLook {
                accent: crate::ui::theme::tokens::ink::WHITE,
                palette: vec![],
                window_tint: [crate::ui::theme::tokens::ink::WHITE; 2],
                dark: true,
            })),
        };
        // A dark custom theme on a white tint: the ink does not read, so the tinted scope takes the light roles.
        let theme = scoped_theme(false, Some(&look), true, Default::default(), None, true);
        assert!(theme.dark);
        set_window_theme(Rc::clone(&theme));
        let in_tint = with_tint_ink(use_theme);
        assert!(!in_tint.dark);
        assert!(Rc::ptr_eq(&in_tint, &tint_theme(&theme)));
        WINDOW.with(|w| *w.borrow_mut() = None);
    }

    #[test]
    fn the_native_form_and_toolbar_row_contexts_default_and_nest() {
        assert!(!use_native_form());
        assert_eq!(use_toolbar_row(), TOOLBAR_ROWS[0]);
        let (form, row, again) = with_native_form(|| {
            let row = with_toolbar_row(ToolbarRowKind::Compact, use_toolbar_row);
            (use_native_form(), row, use_toolbar_row())
        });
        assert!(form);
        assert_eq!(row, TOOLBAR_ROWS[1]);
        assert_eq!(again, TOOLBAR_ROWS[0]);
        assert!(!use_native_form());
        assert_eq!(use_toolbar_row(), TOOLBAR_ROWS[0]);
        assert_eq!(ToolbarRowKind::of(true), ToolbarRowKind::Compact);
        assert_eq!(ToolbarRowKind::of(false).row().center, 21.2);
    }
}
