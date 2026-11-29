// Ria original, no Ardia source.

//! The drag engine of the sidebar (`components/sidebar/drag*.ts`, `pinZone.ts`). It has no route of its own: a
//! press on a sidebar row starts a drag.
//!
//! - [`pin_zone`]: the grid math of the pinned tiles and the edge between the pins and the list.

pub mod pin_zone;

#[cfg(test)]
mod tests;
