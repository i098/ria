// Ported from ardia apps/browser/src/components/find/ at 551d3c13c.
// Copyright 2026 Mantra Patel, Apache-2.0.
// This file is a Rust port of that folder, with changes.

//! The find bar (`components/find/`): `find_bar` ports `FindBar.tsx`, `tokens` ports `tokens.ts`.

pub mod find_bar;
pub mod tokens;

pub use find_bar::view;
