# ria-ui

The Rune UI of Ria in one crate (ADR-S4): one module per Ardia component folder, the routes between the screens, and the placeholder providers that stand in for the stores that are not wired yet.
It depends on `rune`, `ria-core` and `ria-state` only.
It does not depend on `ria-surface`, so it checks on Linux (ADR-S1).

## Commands

CI runs the `cargo` commands, so they are the proof. Run them from `rust/`:

```sh
cargo check -p ria-ui
cargo test -p ria-ui
cargo clippy -p ria-ui --all-targets -- -D warnings
```

`blaze check -p ria-ui` is faster, but it does not report every error of `rustc`.
`blaze test -p ria-ui` cannot build the test harness of this crate on this host.

## Layout

| File | Role |
| --- | --- |
| `src/route.rs` | `Route`, one variant per screen of milestone 1, its kebab name and `Route::parse`. |
| `src/host.rs` | The model of a window: `Host`, `Ui`, `Router`, and the metrics of the chrome. |
| `src/shell.rs` | The drawing of a window over `host`: chrome column, page slot, card and overlay stack. |
| `src/provider.rs` | One trait per data family and its fixed `Seed` rows. |
| `src/entry.rs` | `Command` ids, the entry table (menu title, shortcut, route) and the macOS key chords. |
| `src/windows.rs` | Which routes open a secondary window (`Settings`, `Import`, `LittleArdia`). |
| `src/env.rs` | `RIA_OPEN`: the first route at launch. |
| `src/ui/` | The kit (theme, motion, primitives, controls, floating) and `gallery::view`. |

A screen module is a folder with a `mod.rs` that has `pub fn view(state: &S, cx: &mut Cx<S>) -> El`.
A screen imports `Host` from `crate::host`, never from `crate::shell`: the shell draws every screen, so that import makes a cycle, and `sentrux gate` fails on it.
Each screen issue of [milestone 1](https://github.com/i098/ria/milestone/1) replaces only its own stub.

## Open a screen at launch

Set `RIA_OPEN` to the kebab name of a route: `RIA_OPEN=kit-gallery`, `RIA_OPEN=icon-picker`, `RIA_OPEN=settings-site=example.com`.
An unknown name or no value opens the normal browser window.
See `RIA_OPEN` in `../ria-app/src/launch/README.md`.

## Placeholder data

A screen reads its data through `Providers` (`ui.tabs()`, `ui.bookmarks()`, ...), never through `Seed` directly.
A store slice swaps the implementation of one family and deletes nothing in a screen.
