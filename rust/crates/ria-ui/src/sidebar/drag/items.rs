// Ported from ardia apps/browser/src/components/sidebar/dragItems.ts at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The items of a sidebar page (`dragItems.ts`): only the live page gives its items to the drag, and a page that
//! leaves during a drag closes its gaps.
//!
//! Changes from Ardia: the controller's `items` map is an [`ItemMap`] that the controller and each page share.
//! It keeps a key at the place where it was first set, as a JavaScript `Map` does. `add` returns nothing; a row
//! calls [`DragItems::remove`] when it goes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::model::Item;

/// The registered items of the drag, in the order of registration, and whether a drag runs.
#[derive(Clone, Debug, Default)]
pub struct ItemMap {
    items: Rc<RefCell<Vec<Rc<Item>>>>,
    active: Rc<Cell<bool>>,
}

impl ItemMap {
    pub fn get(&self, key: &str) -> Option<Rc<Item>> {
        self.items.borrow().iter().find(|i| i.key == key).cloned()
    }

    /// `Map.set`: a key that is there keeps its place.
    pub fn set(&self, item: Rc<Item>) {
        let mut items = self.items.borrow_mut();
        match items.iter_mut().find(|i| i.key == item.key) {
            Some(slot) => *slot = item,
            None => items.push(item),
        }
    }

    pub fn delete(&self, key: &str) {
        self.items.borrow_mut().retain(|i| i.key != key);
    }

    /// The items in the order of registration.
    pub fn values(&self) -> Vec<Rc<Item>> {
        self.items.borrow().clone()
    }

    pub fn len(&self) -> usize {
        self.items.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.borrow().is_empty()
    }

    /// `controller.active`: a drag with sources runs.
    pub fn active(&self) -> bool {
        self.active.get()
    }

    pub(super) fn set_active(&self, active: bool) {
        self.active.set(active);
    }
}

/// The items of one page (`DragItems`, `dragItems.ts:4-42`).
#[derive(Debug)]
pub struct DragItems {
    own: Vec<Rc<Item>>,
    pub items: ItemMap,
    live: bool,
}

impl DragItems {
    pub fn new(items: ItemMap, live: bool) -> DragItems {
        DragItems {
            own: Vec::new(),
            items,
            live,
        }
    }

    /// `add` (`dragItems.ts:14-21`).
    pub fn add(&mut self, item: Rc<Item>) {
        match self.own.iter_mut().find(|i| i.key == item.key) {
            Some(slot) => *slot = item.clone(),
            None => self.own.push(item.clone()),
        }
        if self.live {
            self.items.set(item);
        }
    }

    /// The remover that `add` returns (`dragItems.ts:17-20`): only this item goes, not a newer one of its key.
    pub fn remove(&mut self, item: &Rc<Item>) {
        self.own.retain(|i| !Rc::ptr_eq(i, item));
        self.withdraw(item);
    }

    /// `setLive` (`dragItems.ts:23-37`).
    pub fn set_live(&mut self, live: bool) {
        if self.live == live {
            return;
        }
        self.live = live;
        for item in &self.own {
            if live {
                self.items.set(item.clone());
                continue;
            }
            if self.items.active() {
                item.gap.set(0.0);
            }
            self.withdraw(item);
        }
    }

    fn withdraw(&self, item: &Rc<Item>) {
        if self
            .items
            .get(&item.key)
            .is_some_and(|i| Rc::ptr_eq(&i, item))
        {
            self.items.delete(&item.key);
        }
    }
}
