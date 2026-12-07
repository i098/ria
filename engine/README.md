# Engine

Ria's page engine is Chromium 158.0.8127.36 with Helium 0.22.2 patches, built with the Ardia recipe (the `ardia` submodule, `engine/patches/`) and left unchanged.
The build is a `Chromium Framework.framework` that the app loads at run time.

## Core interface

The framework exports ArdiaCore, an Objective-C interface that the engine owns (`ardia/packages/ardiacore`, header `ArdiaCore.h`).
Rust binds it in `rust/crates/ria-engine-sys`. The engine owns the main thread; Ria hosts it from `ria-host-mac`.
The delegate calls the host receives, such as `tab:didFindMatches:active:final:`, are listed in `ArdiaCore.h`.

## Build

On an Apple silicon Mac with Xcode, git and python3, and about 50 GB of free disk:

```sh
git submodule update --init ardia
engine/helium/build.sh
```

`build.sh` builds in `~/ria-engine-build` (set `ENGINE_BUILD_ROOT` to move it).
It fetches depot_tools and the two Helium checkouts at the commits of `ardia/engine/patches/build/helium-pins.ini`.
It then runs the Ardia steps `01-sync.sh`, `03-helium.py`, `04-series.sh` and `02-gn-args.sh` under the Chromium lock (`/tmp/ac-chromium.lockf`),
and last `ardia/scripts/agent/engine-build` at low priority; that script limits the jobs by memory and CPU.
A finished step is recorded in `~/ria-engine-build/.ria-steps`; run the script again to resume after a failure.
The build takes hours. Run it in the background.

The framework is in `~/ria-engine-build/chromium_git/chromium/src/out/Release_GN_arm64`. That folder is the `ENGINE_DIR`.

## Test

```sh
cd rust
ENGINE_DIR=~/ria-engine-build/chromium_git/chromium/src/out/Release_GN_arm64 blaze test -p ria-app --test live
```
