// Ported from ardia apps/browser/src/components/sidebar/TabSwitcher.tsx at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that file, with changes.

//! The tab switcher (`TabSwitcher.tsx`, `switcherPreview.ts`, `switcherScroll.ts`, `state/sidebar/switcher.ts`):
//! `overlay` draws the panel and the row, `card` a card, `preview` its backdrop, `scroll` the scroll rule, and
//! `placeholder` the session over a placeholder source of tabs.

pub mod card;
pub mod overlay;
pub mod placeholder;
pub mod preview;
pub mod scroll;

pub use overlay::{view, window_focus};
pub use placeholder::{SwitcherSource, set_switcher_source, switcher_step};
