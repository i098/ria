# Ria real test of main 067434d (2026-11-30)

Mac lid closed (`AppleClamshellState = Yes`) for the whole run. Nothing came to the front. All Mac work ran under /tmp/ria-mac.lock.

## Steps
1. `git checkout --detach origin/main` (067434d, includes PR 537) on the Mac, `RIA_SIGN_IDENTITY=- rust/tools/bundle/bundle-mac.sh`: exit 0, `Signed: -`.
2. Replace /Applications/Ria.app with the new bundle; `codesign --verify --strict /Applications/Ria.app`: exit 0.
3. `RIA_BACKGROUND=1 RIA_LIVE_SHOT=/tmp/rrt/live2 blaze test -j 6 -p ria-app --test live`: **exit 0**, 11 PNGs, all painted (offscreen render works with the lid closed).
4. Earlier run (main 642be05, before PR 537) of the same test: exit 101 at live.rs:339 `engine exit: exit status: 1` after the pin step; log kept in live.log. It passes on 067434d.

Limit: `RIA_LIVE_SHOT` exists only in the live test harness, not in the installed ria-app binary, and its picture holds the Rune chrome only, not the Chromium page.

## Results
| Issue | Result | Evidence |
|---|---|---|
| #472 bundle | PASS (build, install, signature, background launch, link open from other apps). Not proven: double click by a fresh user account, hosted .dmg, New Tab shot of the installed binary. | bundle2.log; first-run log `[ria] opened 1 URL(s) from other apps` |
| #469 tabs, pins, session | PASS: three tabs, pin through tab menu moves the tab first (`tab:2^`), close, new tab; `session restart: exact native tab URLs, order, pins and selection restored` | ![three](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/20441-three-tabs.png?raw=true) ![menu](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/20441-tab-menu.png?raw=true) ![pinned](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/20441-pinned.png?raw=true) ![closed](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/20441-closed.png?raw=true) ![before quit](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/before-quit.png?raw=true) ![after restart](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/after-restart.png?raw=true) |
| #531 Cmd+L | PASS: `commandBarKey mainMenu`, command bar opens | ![command bar](https://github.com/i098/ria/blob/8577b54cb09f4beccdfe37978673169c4b1aa446/proof-472-real-test/20441-command-bar.png?raw=true) |
| #533 command bar size | PASS: panel draws below the toolbar at full width with its footer (`Open a tab or file`, `Go`) | same shot |
| #467 downloads | PARTIAL: `downloadMoved ok` into the approved folder; Downloads screen across relaunch not shot (no shot hook in the installed app) | live2.log |
| #466 bookmarks and history | NOT TESTED: no shot path for RIA_OPEN screens in the installed app | - |
| #468 settings and profiles | NOT TESTED: same | - |
| #471 omnibox suggestions | NOT TESTED: the command bar shot has an empty query; the harness types no query into it | - |

Gap: to shoot #466, #467, #468, #471 the installed app (or the live harness with RIA_OPEN) needs the RIA_LIVE_SHOT capture. That needs a source change, so it is not in this task.
