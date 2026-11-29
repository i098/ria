// Ported from ardia packages/shell/ios/MenusModule.swift at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The keys of an open menu, as `NSMenu` reads them: the arrows move the highlight over the rows that can be
//! chosen, Right and Left enter and leave a submenu, Return and Space choose, Escape closes.
//!
//! Changes from Ardia:
//! - `NSMenu` does this itself; Rune draws the menu, so the keys are mapped here.
//! - Typing a title's first letters to jump to it has no port.

use rune::{Key, KeyEvent};

use super::source::{MenuItem, Nav};

/// The move of a key, or `None` for a key the menu leaves alone.
pub fn nav_of(event: &KeyEvent) -> Option<Nav> {
    Some(match &event.key {
        Key::Up => Nav::Up,
        Key::Down => Nav::Down,
        Key::Home | Key::PageUp => Nav::First,
        Key::End | Key::PageDown => Nav::Last,
        Key::Right => Nav::Enter,
        Key::Left => Nav::Leave,
        Key::Enter => Nav::Choose,
        Key::Text(t) if t == " " => Nav::Choose,
        Key::Escape => Nav::Escape,
        _ => return None,
    })
}

/// The row the highlight moves to from `current` over the `visible` rows of `items`. Separators and disabled rows
/// are skipped; Up and Down wrap round, as in `NSMenu`. With nothing highlighted, Down and First take the first
/// row and Up and Last the last.
pub fn step(
    items: &[MenuItem],
    visible: &[usize],
    current: Option<usize>,
    nav: Nav,
) -> Option<usize> {
    let can: Vec<usize> = visible
        .iter()
        .copied()
        .filter(|&i| items[i].selectable())
        .collect();
    let (first, last) = (can.first().copied(), can.last().copied());
    let at = current.and_then(|c| can.iter().position(|&i| i == c));
    match (nav, at) {
        (Nav::First, _) | (Nav::Down, None) => first,
        (Nav::Last, _) | (Nav::Up, None) => last,
        (Nav::Down, Some(p)) => can.get(p + 1).copied().or(first),
        (Nav::Up, Some(p)) => p.checked_sub(1).map(|q| can[q]).or(last),
        _ => current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_skips_separators_and_disabled_rows_and_wraps() {
        let items = vec![
            MenuItem::new("a", "A"),
            MenuItem::separator(),
            MenuItem::new("b", "B").enabled(false),
            MenuItem::new("c", "C"),
        ];
        let all = [0, 1, 2, 3];
        assert_eq!(step(&items, &all, None, Nav::Down), Some(0));
        assert_eq!(step(&items, &all, Some(0), Nav::Down), Some(3));
        assert_eq!(step(&items, &all, Some(3), Nav::Down), Some(0));
        assert_eq!(step(&items, &all, Some(0), Nav::Up), Some(3));
        assert_eq!(step(&items, &all, None, Nav::Last), Some(3));
        assert_eq!(step(&[MenuItem::separator()], &[0], None, Nav::Down), None);
    }
}
