# macOS launch

Run the commands below from `rust/` on macOS (Apple silicon, Xcode), in one shell.
Finish the [setup](../../../../../setup.md#install) first: it installs blaze.

## Prepare

```sh
ulimit -n 10240
framework=$(../ardia/packages/ardiacore/scripts/fetch-engine.sh) &&
  ENGINE_DIR=$(dirname "$framework")
```

`fetch-engine.sh` downloads the prebuilt Chromium engine for the pinned Ardia commit into `ardia/apps/browser/build-ardiacore/prebuilt/<key>/`.
It prints the path of `Chromium Framework.framework`; `ENGINE_DIR` is the directory that contains it.
It needs the `ardia` submodule (`git clone --recurse-submodules`) and keeps the engine for later runs.

## Launch checks

```sh
blaze test -p ria-host-mac --lib launch::
ENGINE_DIR="$ENGINE_DIR" blaze test -p ria-app --test live
```

If Blaze reports `Too many open files`, run `ulimit -n 10240` and `blaze stop`, then run the command again (see [setup](../../../../../setup.md#macos-open-file-limit)).

Check N runs the native launch unit tests.
Check L makes a temporary app bundle with a new profile and a saved launch tab.
It serves the fixture page over loopback HTTP.
It checks engine start, one native window, one engine tab, the fixture page title, and engine shutdown.
It opens two more tabs and requires the Rune strip to show three. It clicks the strip to select a tab, pin a tab through its tab menu (a secondary click on the tab, then the pin row; the pinned tab moves first) and close a tab, and requires each result.
It then drives the toolbar with real pointer and key events, not engine calls: a click in the address field and typed text, with Return, load a loopback page (`navLoaded`); the new-tab button adds a tab (`navNewTab`); back and forward move through history (`navBack`, `navForward`); reload loads the page again (`navReload`).
It then relaunches on the same profile with a saved window layout and checks the restored frame (`windowFrame 1000x700`) and that the strip layer is present.
It also downloads a `file:` payload and moves it into an approved folder through `system_signals::current()`, the app's host of `setApprovedDownloadFolders` and `moveCompletedDownload`.
It requires one live page view for the launch tab (`liveViews 1 paintViews 1 detached false`) and that `ACFieldTiming.setEnabled` switches field timing on and then off through the same host.
It prints the strip's tab URLs, pins and selection (`sessionStrip`) before it quits. It then starts the app a second time on the same profile and requires the same URLs, order, pins and selected tab, and the selected page loaded again (`session restart`).
It requires a successful exit within 60 seconds and checks the temporary directory for crash reports.
It calls the shared launch entry point from the test executable, not from the `ria-app` binary.

## Profile and startup

By default, Ria stores data in `~/Library/Application Support/com.i098.ria` and reads configuration from `~/.config/ria`.
For an isolated profile, set `RIA_DATA_DIR` to a new directory, an empty directory, or an existing Ria profile.
An isolated profile reads configuration from its own `config/` subdirectory.
Do not point `RIA_DATA_DIR` at an Ardia profile. Ria also rejects a case-alias of the Ardia data path.
Ria checks the profile directory identity before engine startup.
For the normal profile only, Ria also checks the directory identity before it registers native messaging hosts.
Ria reports `launch profile directory changed` and does not open the first window if the final profile check fails.
See the [launch configuration module](../../../ria-host-mac/src/launch/launch_config.rs) for the Chromium handoff and its limits.
See [ADR-D1](../../../../DECISIONS.md#adr-d1-own-identity-and-own-data-ad-hoc-signature) for the keychain policy.

Ria saves the strip of the browser window in `session.json` of the profile when the strip changes and at shutdown. The file keeps its other fields.
On launch, Ria opens the saved tabs of the focused regular window in the loaded profile, with their order, pins and selected tab. Pinned tabs come first.
A saved URL that is not `http`, `https`, `file` or `data` opens as `about:blank`. Ria does not restore tabs from private profiles.
If the file has no eligible tabs, Ria reopens the saved launch tab for an HTTP or HTTPS URL, a nonempty tab ID and a usable profile. Without one, Ria opens `about:blank` in the default profile.
On a normal foreground launch, Ria uses the saved layout if it passes the layout checks.
The cached picture must match the content signature.
Ria removes the picture when the window changes size.
This startup path restores one window. It does not restore other saved windows or their tabs.

Ria opens an `http` or `https` URL that another macOS app sends in a new tab of the browser window, and drops every other scheme.
`Info.plist` declares `CFBundleURLTypes` for `http` and `https`, so LaunchServices sends those URLs to Ria; Ria does not set itself as the default browser.
It queues URLs that arrive before the window is ready, and opens them in order when it is.
A click on the Dock icon, with no visible window, shows the browser window again, or opens a new one if the user closed it.
A URL that arrives while every window is closed also opens a new window.
Ria registers Apple Event handlers for both events, because the engine gives the application no delegate.
The sender of a URL is not recorded.

Ria accepts raw switches from `chromiumSwitches` in `RIA_INSTANCE` and from the command line for [Ardia parity](https://github.com/ardia-browser/ardia/blob/551d3c13c1c9ede130724ea9f1056d4b586fbe55/packages/ardiacore/ios/ArdiaHost%2BLaunch.mm#L506-L526).
Ria filters reserved engine switches from both inputs, including the profile, process type, and remote debugging switches.
Ria accepts `RIA_REMOTE_DEBUGGING_PORT` only with an isolated profile and a build without a distribution signature.
The same restriction applies to `RIA_TEST` and `RIA_TRACE`.
Set `RIA_BACKGROUND=1` to start without bringing Ria to the front.
Set `RIA_OPEN` to the kebab name of a `ria-ui` route to open that screen at launch, for example `RIA_OPEN=settings` or `RIA_OPEN=history-page`. `rust/UI-STATUS.md` lists the routes.
A Settings, Import or Little Ardia route opens a window of its own; a page route shows in place of the page; an overlay route shows over it.
An unknown name opens the normal browser window.
Set `RIA_LIVE_SHOT` to a folder with `RIA_OPEN` to write a picture of that screen 1.5 seconds after launch: `open-<route>.png` of the browser window, and `open-<route>-window.png` when the route opens a window of its own. Ria renders the pictures offscreen, so a covered or background window works.
Set `RIA_SCRIPT` to steps separated by `;` to add data the way a user does, 3 seconds apart, for example `RIA_SCRIPT='bookmark=https://www.rust-lang.org/;open=https://example.com/;setting=separateDownloadFolders=true;quit'`.
`bookmark=<url>` adds the link to the end of the bookmarks bar, `open=<url>` loads the URL in the first tab (a page adds a history visit, a file starts a download), `setting=<key>=<value>` changes a setting by its `session.json` key, `wait=<ms>` waits longer, and `quit` quits so that the stores save.
`type=<text>` types the text into the Search Tabs field when `RIA_OPEN=search-tabs` shows it, else into the command bar, which opens first. `newtab` opens a new tab, `close` closes the first tab (Search Tabs lists it under Recently Closed), and `shot=<name>` writes `<name>.png` of the browser window to the `RIA_LIVE_SHOT` folder.
`profile=<name>` loads the engine profile `name` (the engine makes its `Profile <name>` folder when it is new), `deleteprofile=<name>` deletes the data of that profile, and `releaseprofile=<name>` releases it from the engine; the log shows each result.
`swipe=back|forward` swipes over the page, and `swipe=sidebar-back|sidebar-forward` swipes over the sidebar, where the profile pager pages to the previous or next loaded profile.
`stall=<ms>` blocks the main thread so that the freeze watch logs an `ardiaFreeze` record (set `RIA_TEST=freezeWatchActive` when the window is in the background), and `probes` runs one hover check and logs the hover probe, the paint probe and the profile pager of the window.
`menu=<id>` runs the main menu row of command `<id>` as a click does; for example, `menu=newIncognitoWindow` opens a private window, and the later steps act on that window. A menu row acts on the key window, and in a background run on the window that the steps act on.
For example, `RIA_OPEN=search-tabs RIA_LIVE_SHOT=/tmp/shots RIA_SCRIPT='open=https://www.rust-lang.org/;newtab;close;type=rust;shot=typed'` pictures typed Search Tabs results with the closed tab.
Relaunch with the same `RIA_DATA_DIR`, `RIA_OPEN` and `RIA_LIVE_SHOT` to take a picture of the kept data.

## Run the app binary

```sh
blaze build -p ria-app
scratch=$(mktemp -d)
app="$scratch/Ria.app/Contents"
mkdir -p "$app/MacOS" "$app/Frameworks"
cp crates/ria-app/src/launch/Info.plist "$app/Info.plist"
cp target/debug/ria-app "$app/MacOS/ria-app"
cp -cR "$ENGINE_DIR/Chromium Framework.framework" "$app/Frameworks/"
codesign --force --sign - "$app/MacOS/ria-app"
printf 'Bundle: %s\n' "$scratch/Ria.app"
RIA_DATA_DIR="$scratch/profile" "$app/MacOS/ria-app"
```

## Use the app

Ria opens one window with a tab strip and one `about:blank` tab, which shows the New Tab page.
A blank tab shows the New Tab page in place of its page; when the tab loads a URL, its page shows again.
Click the address field, type `https://example.com`, and press Return.
Use Back and Forward to move through the tab's history.
Use Reload to load the current page again.
Click New Tab to open an empty tab in the current window.
Choose File > New Incognito Window (⇧⌘N) to open a private window: a dark window over a private session of the profile, whose tabs Ria does not save.

You can also open a page in a new tab from another shell.
Replace `/path/to/Ria.app` with the bundle path printed above.

```sh
open -g -a /path/to/Ria.app https://example.com
```

Ria opens it in a new tab.
On the next launch, Ria restores the saved tabs, or shows `about:blank` if the profile has none.

## Window host

`host_launch::run` builds one `WindowHost` (`ria-host-mac/src/launch/window_host.rs`): the `ChromeWindowHost`, its shared `TabStrips`, and the `Popups` built on them.
The engine hooks for popup permissions and for popup windows that Chromium makes go to it, and `WindowHost::strip_command` routes `tabs.stripCommand` into the shared `TabStrips`.
The browser window also hosts a Rune tab strip layer around the page (`strip_layer.rs`, through `ria-surface`). The strip shows every tab of the window: a tab button, a pin button and a close button for each. A press selects, pins (the pinned tab moves first, by an Arrange command through `WindowHost::strip_command`) or closes the tab. The strip reads the tab list every 500 ms. A toolbar row under the strip has back, forward, reload, new tab and an address field for the active tab: Return in the field loads a URL, or a Google search for other text (`ria_core::omnibox::resolve_input`); a new tab opens `about:blank` with an empty field. Back and forward are dimmed when the tab has no history in that direction. Check L covers three tabs, the three presses, the toolbar and the restored-layout relaunch.
The layer draws the `ria-ui` shell (`ria_ui::shell::view`) over placeholder data: the strip, the toolbar, the bookmarks bar, then the page slot or the screen of the current route, and the overlay routes. No store is wired to it yet.
`WindowHost::page_for` makes one `ArdiaWebView` per tab and shows it in the Rune page slot, where every tab's page stays mounted and only the active one is visible. The host starts the paint probe over those views, and the system-signals host switches `ACFieldTiming` on and off.
`blaze test -p ria-host-mac --test live_windows` checks, through this host, that an Arrange command pins a popup tab and that moving the tab out of the popup clears the pin.
