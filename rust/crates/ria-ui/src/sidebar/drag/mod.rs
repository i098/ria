// Ria original, no Ardia source.

//! The drag engine of the sidebar (`components/sidebar/drag*.ts`, `pinZone.ts`). It has no route of its own: a
//! press on a sidebar row starts a drag.
//!
//! - [`pin_zone`]: the grid math of the pinned tiles and the edge between the pins and the list.
//! - [`model`]: the items, their live values, the ghost and the store and world that a drag talks to.
//! - [`gesture`]: the press that becomes a drag once it leaves the click slop.
//! - [`items`]: the items that a sidebar page registers.
//! - [`profiles`]: the holds over a profile icon and the edge band of the sidebar.
//! - [`zones`]: the drop zones, in the order that they take the pointer.
//! - [`geometry`], [`targeting`] and [`controller`]: the session, the targeting and the controller of a drag.
//! - [`provider`]: the drag that a sidebar state owns, its mark readers and the drag item wrapper.

pub mod controller;
pub mod geometry;
pub mod gesture;
pub mod items;
pub mod model;
pub mod pin_zone;
pub mod profiles;
pub mod provider;
pub mod targeting;
pub mod zones;

#[cfg(test)]
mod test_scene;
#[cfg(test)]
mod tests;
