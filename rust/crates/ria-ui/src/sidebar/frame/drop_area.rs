// Ported from ardia apps/browser/src/components/sidebar/SidebarDropArea.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.
//! The drop area of the sidebar (`SidebarDropArea.tsx`): a drag of tabs from another window enters with a count,
//! moves, leaves or drops over the sidebar.
//!
//! Changes from Ardia: the drag controller of `crate::sidebar::drag` is not mounted in the frame yet, so the
//! target records the external drag in the placeholder provider ([`super::frame::SidebarFixture::external`]) and
//! its log, and a drop lets the window choose the place (`None`).

use std::cell::RefCell;
use std::rc::Rc;

use ria_state::pins::TabPlacement;
use rune::El;

use super::frame::update;
use crate::sidebar::rows::placeholder::FIXTURE_WINDOW;
use crate::window::overlays::tab_drop_area::{DropGate, DropPoint, TabDropTarget, tab_drop_area};

/// The target of the sidebar (`SidebarDropArea.tsx:10-19`).
struct SidebarTarget;

impl TabDropTarget for SidebarTarget {
    fn window_id(&self) -> String {
        FIXTURE_WINDOW.to_owned()
    }

    /// `controller.beginExternal(count, x, y)`.
    fn enter(&self, count: usize, at: DropPoint, _token: u64) {
        update(|f| {
            f.external = Some(count);
            f.log.push(format!("External drag of {count} at {at:?}"));
        });
    }

    /// `controller.move(x, y)`.
    fn move_to(&self, _at: DropPoint, _token: u64) {}

    /// `controller.finishExternal(false)`.
    fn leave(&self, _token: u64) {
        update(|f| f.external = None);
    }

    /// `controller.move(x, y)` and `controller.finishExternal(true)`.
    fn drop(&self, at: DropPoint, _token: u64) -> Option<TabPlacement> {
        update(|f| {
            if let Some(count) = f.external.take() {
                f.log.push(format!("Drop {count} tabs at {at:?}"));
            }
        });
        None
    }
}

thread_local! {
    static GATE: Rc<RefCell<DropGate>> = Rc::new(RefCell::new(DropGate::default()));
}

/// `SidebarDropArea` (`SidebarDropArea.tsx:7-26`): `child` takes the tab drags of other windows.
pub fn drop_area<S: 'static>(child: El) -> El {
    tab_drop_area::<S>(GATE.with(Rc::clone), Rc::new(SidebarTarget), child)
}
