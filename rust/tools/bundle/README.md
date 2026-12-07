# Build a local Mac test bundle

Finish [Setup: Install](../../../setup.md#install) on an Apple silicon Mac with Xcode.
Run this command from the repository root:

```sh
rust/tools/bundle/bundle-mac.sh
```

The command fetches the pinned Chromium engine and builds `ria-app` with Blaze.
It puts `Ria.app` and the disk image `Ria.dmg` in a new directory under `${TMPDIR:-/tmp}`.
It does not install or replace an application.
It replaces the build paths in the `ria-app` binary with underscores of the same length, so the bundle names no local folder or user.

To use an engine that you built, set `ENGINE_DIR` to the folder that holds its `.framework` folder:

```sh
ENGINE_DIR=/path/to/engine rust/tools/bundle/bundle-mac.sh
```

The bundle keeps the identity `com.i098.ria` and the normal Ria data folder.
Run a bundle made with `ENGINE_DIR` only with a `RIA_DATA_DIR` of its own, so its engine never opens the profile of another engine.

To install, open `Ria.dmg` and drag Ria to Applications, or copy `Ria.app` anywhere.
Ria then starts by a double click, with no environment variables, and uses the normal Ria profile.

Copy the command after `Launch:` into the same shell to start Ria with a fresh profile beside the bundle.
Use that command to keep the test profile separate from the normal Ria profile.
Add `RIA_BACKGROUND=1` before `RIA_DATA_DIR=...` to start Ria without bringing it to the front.
Remove the new directory after you quit Ria if you no longer need the bundle or profile.

## Publish a prerelease

From a pushed commit on the same Mac, with `gh` signed in:

```sh
rust/tools/bundle/release-mac.sh [tag]
```

It builds the bundle and creates the public prerelease `<tag>` with the asset `Ria-<tag>-mac-arm64.dmg`. The default tag is `mac-<commit>`.
The release notes give the kind of signature and the one-line command that opens the app. Edit them on GitHub to add what works and what does not.
GitHub Actions cannot do this: the build needs the patched Blaze ([setup](../../../setup.md)).

## Signing limits

The script signs `Ria.app` with `RIA_SIGN_IDENTITY`. Set it to `-` to sign ad hoc.
If it is not set, the script uses the first `Developer ID Application` identity, else the first `Apple Development` identity, else an ad hoc signature.
It prints the identity after `Signed:`. It keeps the signature of the engine framework as supplied.
Over `ssh`, the login keychain is locked and `codesign` fails with `errSecInternalComponent`. Unlock the keychain, or set `RIA_SIGN_IDENTITY=-`.
The bundle has no notarization. A downloaded copy needs this command once: `xattr -dr com.apple.quarantine /Applications/Ria.app && open /Applications/Ria.app`.
Do not use this profile for real passwords or cookies. Ria uses a [mock keychain](../../DECISIONS.md#adr-d1-own-identity-and-own-data-ad-hoc-signature) with a fixed key.

If Blaze reports `Too many open files`, follow the [daemon recovery steps](../../../setup.md#macos-open-file-limit), then run the bundle command again.
