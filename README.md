# Ria

A Dia-style browser shell for macOS, drawn with [Rune](https://github.com/anomalyco/rune) in Rust. It has one engine: Ria's build of [Helium](https://github.com/imputnet/helium)'s tree with the [Ardia](https://github.com/ardia-browser/ardia) recipe and its embed layer. Ria ships no Ardia engine archive ([ADR-E1](rust/DECISIONS.md#adr-e1-ria-is-a-dia-style-shell-drawn-with-rune-on-one-engine)).

**State: early alpha.** Phase 0 (proofs) and Phase 1 (core logic) passed their gates. A test build for the Mac is on the [releases page](https://github.com/i098/ria/releases); you do not need to build from source.

## What works today

The macOS app starts the prebuilt engine (a Chromium build, until Ria's Helium engine ships) and opens a native window with a tab strip.
It uses its own profile and restores the tabs of the last window after a restart: their URLs, order, pins and selected tab.
Use the address field to load a page.
Use the toolbar to go back, go forward, reload, or open a tab.
A blank tab shows the New Tab page.
Another app can send it a page URL.

The Mac proofs of Phase 0 (Rust host on the Ardia engine, Rune layers, accessibility) and the Linux proof of the port loop passed. Results: [`rust/GATES.md`](rust/GATES.md).

## Install (Mac, Apple silicon)

1. Download `Ria-<version>-mac-arm64.dmg` from the newest prerelease on the [releases page](https://github.com/i098/ria/releases), or run `gh release download --repo i098/ria --pattern '*.dmg'`.
2. Open the disk image and drag `Ria` to `Applications`.
3. The app has an ad hoc signature and is not notarized, so macOS kills a downloaded copy at launch (`Killed: 9`, or a dialog that says Ria cannot be opened). If that dialog is open, click Done first: while it is open, macOS holds every launch of Ria, also after the command below. Then run this command once in Terminal:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Ria.app && open /Applications/Ria.app
   ```

After that, open Ria by a double click. It needs no environment variables and no Xcode.
The first launch opens one window with a tab strip, a toolbar, a bookmarks bar and the New Tab page. Type a URL in the address field and press Return to load a page.
To test without touching your Ria profile, run `RIA_DATA_DIR="$(mktemp -d)" /Applications/Ria.app/Contents/MacOS/ria-app`.

### Known not to work yet

- Most screens other than the tab strip, the toolbar and the page show placeholder data, for example the bookmarks bar. They do not save what you change. Status per screen: [`rust/UI-STATUS.md`](rust/UI-STATUS.md).
- No automatic updates ([ADR-D3](rust/DECISIONS.md#adr-d3-the-updater-is-not-ported)). Install a newer build by hand.
- A URL that another app sends opens in a new tab behind the current tab.
- The build is a debug build, and the profile uses a mock keychain: do not use real passwords.
- Apple silicon only. No Developer ID signature and no notarization.

Maintainers publish a build with `rust/tools/bundle/release-mac.sh` (see [the bundle guide](rust/tools/bundle/README.md#publish-a-prerelease)).

## Build and test

Start with [Setup](setup.md) to clone the repository and install the patched [Blaze](https://github.com/indexable-inc/blaze) build tool.
On macOS, follow the [macOS launch guide](rust/crates/ria-app/src/launch/README.md) to fetch the engine, build `Ria.app` and start it.
Use `blaze check -p ria-app` from `rust/` on macOS. The workspace-wide check includes a Linux-only target.

## Phases

Plan version 5: 7 phases, 137 slices, 213 PRs. State and gate results: [`rust/GATES.md`](rust/GATES.md).

| Phase | Work | Slices | PRs | Gate | Gate state | Phase state |
| --- | --- | ---: | ---: | --- | --- | --- |
| 0 | Decide and prove | 10 | 10 | G0: go or no-go with evidence | passed | done |
| 1 | Core logic | 8 | 8 | G1: all phase checks pass in one run | passed | done |
| 2 | State and data | 49 | 62 | G2: all phase checks pass in one run, with all store diffs | open | todo |
| 3 | Rust host on the engine | 16 | 24 | G3: all phase checks pass in one run | open | [in work](rust/MAP.md) |
| 4 | UI in Rune | 32 | 75 | G4: all phase checks pass in one run; resource numbers in the limit | open | todo |
| 5 | Native services | 17 | 29 | G5: all phase checks pass in one run | open | todo |
| 6 | Prove and cut over | 5 | 5 | G6: full parity run and resource check pass; owner go | open | todo |
| Total | | 137 | 213 | | | |

Build order:

| Lane | Starts at | Work |
| --- | --- | --- |
| Linux | G0 | Phase 1; phase 2 starts at G1; slice 2.29 comes before slice 3.12 |
| Linux | G2 | Phase 4: slice 4.1 first, then the other UI slices in parallel |
| Mac | G0 | Slices 3.1 to 3.11 and 4.31; Mac work shares one machine, one slice at a time |

Gate slices are Linux work, except G4 (slice 4.32), which is Mac work.

The goal is equality with Ardia at commit `551d3c13c` in behaviour, data formats and animation, within the tolerances of the parity rig. Out of scope: Linux, Windows and phone apps; changes to the Chromium engine; new features.

## Repository map

| Path | Content |
| --- | --- |
| `ardia/` | Ardia, a git submodule frozen at `551d3c13c` |
| `rust/` | Cargo workspace, proofs, parity rig, blaze patches |
| `rust/MAP.md` | Unit map: each Ardia unit with its target |
| `rust/DECISIONS.md` | Decision records |
| `rust/GATES.md` | Gate results and [Phase 1 replay setup](rust/GATES.md#phase-1-check-u) |
| `rust/ANIMATIONS.md` | Animation inventory |

## Contribute

Read [`CONTRIBUTING.md`](CONTRIBUTING.md). Report a vulnerability as [`SECURITY.md`](SECURITY.md) says.

## License

Apache-2.0, see [`LICENSE`](LICENSE). Ria is a port of Ardia, copyright 2026 Mantra Patel; see [`NOTICE`](NOTICE).
