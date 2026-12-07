// Ria original, no Ardia source.

#[cfg(target_os = "macos")]
#[path = "mod.rs"]
mod app_launch;

#[cfg(target_os = "macos")]
#[path = "../providers/mod.rs"]
// The live target builds the unit tests of the providers with no test harness, so their helpers look unused.
#[allow(dead_code, unused_imports)]
mod providers;

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("Check L needs macOS and the prebuilt Chromium framework");
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--live-child") {
        mac::child()
    } else {
        mac::parent();
        std::process::ExitCode::SUCCESS
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::{Cell, RefCell};
    use std::collections::{BTreeMap, HashMap};
    use std::fs;
    use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode};
    use std::rc::Rc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use ria_host_mac::core::bindings::{Engine, Tab, Window};
    use ria_host_mac::diagnostics::ardia_field_timing;
    use ria_host_mac::launch::host_launch::{self, LaunchEvent};
    use ria_host_mac::launch::launch_config::LaunchConfig;
    use ria_host_mac::launch::strip_layer::{
        Button, Row, Tool, button_center, new_tab_center, toolbar_center,
    };
    use ria_host_mac::launch::system_signals;
    use ria_host_mac::launch::window_host::WindowHost;
    use ria_host_mac::tabs::ardia_web_view::ArdiaWebView;
    use ria_host_mac::tabs::chromium_tab_view::ChromiumTabView;
    use serde_json::{Value, json};

    const TITLE: &str = "Ria proof page";
    const PAGE: &str = include_str!("../../../../proofs/abc-host/src/page.html");
    const PLIST: &str = include_str!("Info.plist");

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn parent() {
        let engine = std::env::var_os("ENGINE_DIR")
            .expect("set ENGINE_DIR to the directory with Chromium Framework.framework");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Path::new("/tmp").join(format!("ria-app-live-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let scratch = Scratch(root);
        let root = &scratch.0;
        let contents = root.join("Ria.app/Contents");
        let bin = contents.join("MacOS/ria-app");
        let frameworks = contents.join("Frameworks");
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::create_dir(&frameworks).unwrap();
        // Chromium treats LSUIElement bundles as helpers and looks for resources above them.
        fs::write(contents.join("Info.plist"), PLIST).unwrap();
        fs::copy(std::env::current_exe().unwrap(), &bin).unwrap();
        run(Command::new("cp")
            .arg("-cR")
            .arg(Path::new(&engine).join("Chromium Framework.framework"))
            .arg(&frameworks));
        // The content blocker of flow F11 loads uBlock Origin from Resources/Extensions/ublock, as in the release
        // bundle (`bundle-mac.sh`); `check-engine.sh` sets RIA_UBLOCK_DIR to the copy that `ubo.sh` prepares.
        if let Some(ublock) = std::env::var_os("RIA_UBLOCK_DIR") {
            let extensions = contents.join("Resources/Extensions");
            fs::create_dir_all(&extensions).unwrap();
            run(Command::new("cp")
                .arg("-cR")
                .arg(ublock)
                .arg(extensions.join("ublock")));
        }
        run(Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(&bin));
        let home = root.join("home");
        fs::create_dir(&home).unwrap();
        let data = root.join("profile");
        let config = LaunchConfig::from_environment(
            [("RIA_DATA_DIR", data.to_str().unwrap())],
            &home,
            root,
            false,
        )
        .unwrap();
        assert!(config.test_instance);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        fs::write(
            data.join("session.json"),
            format!(
                r#"{{"version":11,"launchTab":{{"id":"fixture","profile":"","url":"{url}"}}}}"#
            ),
        )
        .unwrap();
        let mut flows = Flows::default();
        let out = launch(root, &listener, 1, "", Duration::from_millis(300));
        flows.check(
            "F1",
            (has(&out, "engineDidStart"))
                .then_some(())
                .ok_or("the engine did not start"),
        );
        flows.check(
            "F1",
            (out.lines()
                .filter(|line| line.starts_with("windowOpened "))
                .eq(["windowOpened windows=1 tabs=1"]))
            .then_some(())
            .ok_or("the first launch did not open one window with one tab"),
        );
        flows.check(
            "F1",
            (has(&out, "engineWillShutDown") && has(&out, "exitStatus ok"))
                .then_some(())
                .ok_or("the engine did not shut down with exit 0 within 60 s"),
        );
        flows.check(
            "F2",
            (out.contains("tabTitle Ria proof page"))
                .then_some(())
                .ok_or("the fixture page title did not show"),
        );
        for (flow, line) in [
            ("F3", "stripTabs 3"),
            ("F3", "stripSelected"),
            ("F3", "stripPinned"),
            ("F3", "stripClosed"),
            ("F3", "navNewTab"),
            ("F2", "navLoaded"),
            ("F2", "navEdited"),
            ("F4", "navReload"),
            ("F4", "navBack"),
            ("F4", "navForward"),
        ] {
            flows.check(
                flow,
                (has(&out, line))
                    .then_some(())
                    .ok_or(&format!("the strip or toolbar did not reach {line}")),
            );
        }
        flows.check(
            "F4",
            (out.lines()
                .filter_map(|line| line.strip_prefix("fixtureHit /nav-b "))
                .any(|count| count.parse::<u32>().is_ok_and(|count| count >= 2)))
            .then_some(())
            .ok_or("the reload did not request the page again"),
        );
        flows.check(
            "F9",
            (out.contains("downloadMoved ok"))
                .then_some(())
                .ok_or("the app's system-signals host did not move the download"),
        );
        for (line, what) in [
            (
                "revealCounts 1 1",
                "selecting a tab did not begin and end one reveal",
            ),
            (
                "mountedPages 3",
                "the strip did not keep every tab's page mounted",
            ),
            (
                "focusAfterSwitch true",
                "a press that selected a tab did not move focus to its page",
            ),
            (
                "pageFocused true",
                "the launch page did not take focus after its load",
            ),
            (
                "liveViews 1 paintViews 1 detached false",
                "the app did not build a live page view for the launch tab",
            ),
            (
                "attachLoading slow true",
                "the slow-load launch tab was not loading at attach",
            ),
            (
                "firstPaintHeld true",
                "the launch page was not held for first paint at attach",
            ),
            (
                "firstPaintOpacity 1",
                "the launch page is not opaque after the reveal",
            ),
            (
                "fieldTiming on",
                "the app's field-timing switch did not reach set_enabled",
            ),
            (
                "fieldTiming off",
                "the app's field-timing switch did not reach set_enabled",
            ),
        ] {
            flows.check("", (has(&out, line)).then_some(()).ok_or(what));
        }
        flows.check("", (revealed_after_ms(&out, "slow") < 1500).then_some(()).ok_or("the slow-load launch page waited 1.5 s or more: the load-finished reveal did not run before the 4 s timeout"));
        let before = format!(
            r#"sessionStrip [("file:///etc/hosts", true, false), ("{url}", false, false), ("{url}nav-b", false, true)]"#
        );
        flows.check(
            "F12",
            (has(&out, &before))
                .then_some(())
                .ok_or("native tabs did not reach the expected state"),
        );
        flows.check(
            "",
            (out.lines()
                .any(|line| line.starts_with("commandBarKey mainMenu")))
            .then_some(())
            .ok_or("Cmd+L did not reach the main menu"),
        );
        // The child quits through `Engine::quit`, as `quit_when_done` does.
        let restarted = launch(root, &listener, 2, "", Duration::ZERO);
        flows.check(
            "F12",
            (restarted.contains("windowOpened windows=1 tabs=3"))
                .then_some(())
                .ok_or("restart did not open the three tabs"),
        );
        flows.check(
            "F12",
            (has(&restarted, &before))
                .then_some(())
                .ok_or("restart changed the native strip"),
        );
        flows.check(
            "F12",
            (has(&restarted, "restoredPage /nav-b hit 1"))
                .then_some(())
                .ok_or("restart did not load the selected page again"),
        );
        flows.check(
            "F12",
            (has(&restarted, "engineWillShutDown") && has(&restarted, "exitStatus ok"))
                .then_some(())
                .ok_or("restart did not shut down with exit 0"),
        );

        // The saved layout only restores under the appearance it was saved in.
        let dark = Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .is_ok_and(|out| out.stdout.starts_with(b"Dark"));
        // Second launch on the same profile with a saved window layout: the strip layer must still be installed.
        fs::write(
            data.join("session.json"),
            format!(
                r#"{{"version":11,"focusedWindowId":"w","windows":[{{"id":"w","profile":"","tabIds":["fixture"],"frame":[100,100,1000,700]}}],"launchTab":{{"id":"fixture","profile":"","url":"{url}"}},"launchBackdrop":{{"dark":{dark}}}}}"#
            ),
        )
        .and_then(|()| {
            fs::write(
            data.join("launch-layout.json"),
                r#"{"version":5,"windows":{"w":{"state":"{}","page":[8,44,8,8],"card":[8,44,8,8],"radius":10}}}"#,
            )
        })
        .unwrap();
        let again = launch(root, &listener, 3, "launchTab=on", Duration::ZERO);
        for (line, what) in [
            (
                "attachLoading fast false",
                "the fast-case tab was still loading when it was attached",
            ),
            (
                "firstPaintHeldFast false",
                "a tab that finished loading was held for first paint",
            ),
            (
                "firstPaintOpacityAtAttachFast 1",
                "the page was not opaque at attach",
            ),
            (
                "stripClosed",
                "the strip layer is missing on a restored layout",
            ),
            (
                "engineWillShutDown",
                "the restored-layout launch did not shut down",
            ),
            ("exitStatus ok", "the restored-layout launch did not exit 0"),
        ] {
            flows.check("", (has(&again, line)).then_some(()).ok_or(what));
        }
        flows.check(
            "",
            (revealed_after_ms(&again, "fast") < 1500)
                .then_some(())
                .ok_or("the fast-load launch page waited 1.5 s or more for its reveal"),
        );
        flows.check(
            "F12",
            (again.contains("windowFrame 1000x700"))
                .then_some(())
                .ok_or("the saved layout was not restored"),
        );

        // Launch 4 runs the flows of plan v5 section 8 that launches 1 to 3 do not reach, on a new launch tab.
        fs::write(
            data.join("session.json"),
            format!(
                r#"{{"version":11,"launchTab":{{"id":"fixture","profile":"","url":"{url}"}}}}"#
            ),
        )
        .and_then(|()| fs::remove_file(data.join("launch-layout.json")))
        .unwrap();
        let flow = launch(root, &listener, FLOWS, "", Duration::ZERO);
        flows.check(
            "",
            (has(&flow, "exitStatus ok"))
                .then_some(())
                .ok_or("the flow launch did not exit 0"),
        );
        check_flows(&mut flows, &flow);
        flows.check(
            "F14",
            (!has_crash_report(root))
                .then_some(())
                .ok_or("a crash report exists"),
        );
        flows.finish();
        println!(
            "launch live: engine exit 0; one window; one tab; fixture title; Rune strip shows 3 tabs and real clicks select, pin and close them; real clicks and keys in the toolbar open a tab, load a typed address, reload, go back and forward; restored-layout relaunch on the same profile keeps the strip; download moved by the app's system-signals host; page frame, input, profiles, extension and blocking flows; shutdown; no crash report"
        );
    }

    /// The launch that runs flows F6, F7, F8, F10 and F11.
    const FLOWS: u32 = 4;
    /// Maps every `.test` host to the fixture server, so that a page can request a blocked and an allowed host.
    const RESOLVER: &str = "chromiumSwitches=--host-resolver-rules=MAP *.test 127.0.0.1";

    /// The pass condition of each flow that launch 4 runs, from what its child printed and the fixture server saw.
    fn check_flows(flows: &mut Flows, out: &str) {
        let hit = |path: &str| fixture_hit(out, path);
        for step in ["split", "resize", "sidebar"] {
            flows.check(
                "F7",
                (has(out, &format!("pageFrame {step} true")))
                    .then_some(())
                    .ok_or(&format!(
                        "the page view frame is not the page slot frame after the {step}"
                    )),
            );
        }
        flows.check(
            "F7",
            (has(out, "splitPicked true"))
                .then_some(())
                .ok_or("the tab menu did not pick Open as Split"),
        );
        flows.check(
            "F7",
            (has(out, "pageFrameMoved resize true"))
                .then_some(())
                .ok_or("the page slot did not follow the resize"),
        );
        flows.check(
            "F7",
            (has(out, "pageFrameMoved sidebar true"))
                .then_some(())
                .ok_or("the page slot did not grow when the sidebar hid"),
        );
        flows.check(
            "F8",
            (has(out, "pageFocusAfterClick true") && hit("/form?f=ria8"))
                .then_some(())
                .ok_or("a click and typed text did not reach the page field"),
        );
        flows.check(
            "F8",
            (out.lines()
                .any(|line| line.starts_with("commandBarKey mainMenu")))
            .then_some(())
            .ok_or("Cmd+L did not reach the main menu"),
        );
        flows.check(
            "F8",
            (has(out, "pageFocusAfterCommandBar false"))
                .then_some(())
                .ok_or("Cmd+L did not move the focus from the page to the command bar"),
        );
        check_data_flows(flows, out);
    }

    fn fixture_hit(out: &str, path: &str) -> bool {
        out.lines()
            .any(|line| line.starts_with(&format!("fixtureHit {path} ")))
    }

    /// The pass conditions of F6, F10 and F11, which the fixture server and the extension see.
    fn check_data_flows(flows: &mut Flows, out: &str) {
        let hit = |path: &str| fixture_hit(out, path);
        // The fixture server sees the cookie that each profile sends.
        flows.check(
            "F6",
            (hit("/cookie-read?p=1 cookie"))
                .then_some(())
                .ok_or("the first profile did not keep its cookie"),
        );
        flows.check(
            "F6",
            (hit("/cookie-read?p=2") && !hit("/cookie-read?p=2 cookie"))
                .then_some(())
                .ok_or("the second profile saw the cookie of the first"),
        );
        flows.check(
            "F10",
            (hit("/ext-ran"))
                .then_some(())
                .ok_or("the extension's content script did not run on the page"),
        );
        flows.check(
            "F10",
            (has(out, "extensionAction popup"))
                .then_some(())
                .ok_or("the extension's action did not ask for its popup"),
        );
        flows.check(
            "F10",
            (has(out, "extensionPopup Ria live popup"))
                .then_some(())
                .ok_or("the extension's popup view did not open"),
        );
        flows.check(
            "F11",
            (has(out, "blockListAdded ok"))
                .then_some(())
                .ok_or("the block list was not added"),
        );
        flows.check(
            "F11",
            (hit("/beacon-ok"))
                .then_some(())
                .ok_or("the request to the allowed host did not reach the fixture server"),
        );
        flows.check(
            "F11",
            (!hit("/beacon-blocked"))
                .then_some(())
                .ok_or("the request to the blocked host reached the fixture server"),
        );
    }

    /// The checks of each flow of plan v5 section 8. A flow prints `flow=F<n> pass` only when all its checks held;
    /// a check with no flow fails the run but prints no flow line.
    #[derive(Default)]
    struct Flows {
        passed: BTreeMap<&'static str, bool>,
        failed: Vec<String>,
    }

    impl Flows {
        /// Records `outcome` for `flow`; `Err` holds what failed.
        fn check(&mut self, flow: &'static str, outcome: Result<(), &str>) {
            *self.passed.entry(flow).or_insert(true) &= outcome.is_ok();
            if let Err(what) = outcome {
                self.failed.push(format!("{flow}: {what}"));
            }
        }

        fn finish(self) {
            for (flow, ok) in self.passed.iter().filter(|(flow, _)| !flow.is_empty()) {
                println!("flow={flow} {}", if *ok { "pass" } else { "fail" });
            }
            assert!(
                self.failed.is_empty(),
                "check L failed:\n{}",
                self.failed.join("\n")
            );
        }
    }

    fn has(out: &str, line: &str) -> bool {
        out.lines().any(|out| out == line)
    }

    fn revealed_after_ms(out: &str, case: &str) -> u64 {
        let prefix = format!("firstPaintRevealMs {case} ");
        out.lines()
            .find_map(|line| line.strip_prefix(prefix.as_str()))
            .and_then(|ms| ms.parse().ok())
            .unwrap_or(u64::MAX)
    }

    /// Run the app once on `data` and return what it printed.
    fn launch(
        root: &Path,
        listener: &TcpListener,
        launch: u32,
        switches: &str,
        delay: Duration,
    ) -> String {
        let bin = root.join("Ria.app/Contents/MacOS/ria-app");
        let (home, data) = (root.join("home"), root.join("profile"));
        let stdout = root.join(format!("stdout-{launch}"));
        let stderr = root.join(format!("stderr-{launch}"));
        let mut child = Command::new(bin)
            .arg("--live-child")
            .env("HOME", &home)
            .env("CFFIXED_USER_HOME", &home)
            .env("RIA_DATA_DIR", &data)
            .env("RIA_BACKGROUND", "1")
            .envs(delay.is_zero().then_some(("RIA_LIVE_FAST", "1")))
            .env("RIA_LIVE_RESTART", launch.to_string())
            // An address error leaves the base empty, so the flows that load fixture pages fail.
            .env(
                "RIA_LIVE_BASE",
                listener
                    .local_addr()
                    .map(|addr| format!("http://{addr}"))
                    .unwrap_or_default(),
            )
            // An empty value is no instance entry, as when the variable is unset.
            .env("RIA_INSTANCE", if launch == FLOWS { RESOLVER } else { "" })
            .env("RIA_SWITCHES", switches)
            .env_remove("RIA_TEST")
            .env_remove("RIA_TRACE")
            .env_remove("RIA_REMOTE_DEBUGGING_PORT")
            .stdout(fs::File::create(&stdout).unwrap())
            .stderr(fs::File::create(&stderr).unwrap())
            .spawn()
            .expect("run Ria in a new profile");
        let mut hits = HashMap::new();
        // Launch 4 runs five flows, one after the other.
        let limit = if launch == FLOWS { 150 } else { 60 };
        let deadline = Instant::now() + Duration::from_secs(limit);
        let status = loop {
            if let Some(status) = child.try_wait().expect("wait for Ria") {
                break Some(status);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                child.wait().expect("reap Ria after timeout");
                break None;
            }
            serve_fixture(listener, delay, &mut hits);
            std::thread::sleep(Duration::from_millis(50));
        };
        let out = fs::read(&stdout).unwrap();
        let mut out = String::from_utf8_lossy(&out).into_owned();
        for (path, count) in &hits {
            out.push_str(&format!("fixtureHit {path} {count}\n"));
        }
        out.push_str(&match status {
            Some(status) if status.success() => "exitStatus ok\n".to_owned(),
            Some(status) => format!("exitStatus {status}\n"),
            None => format!("exitStatus timeout after {limit} s\n"),
        });
        eprint!("{}", String::from_utf8_lossy(&fs::read(&stderr).unwrap()));
        print!("{out}");
        out
    }

    /// Answer one request and count it by path, with ` cookie` after the path when it carries the cookie of flow F6.
    /// The navigation pages show their path and request count in the title.
    fn serve_fixture(listener: &TcpListener, delay: Duration, hits: &mut HashMap<String, u32>) {
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(error) if error.kind() == ErrorKind::WouldBlock => return,
            Err(error) => panic!("accept fixture connection: {error}"),
        };
        std::thread::sleep(delay);
        let timeout = Some(Duration::from_millis(100));
        stream
            .set_nonblocking(false)
            .and_then(|()| stream.set_read_timeout(timeout))
            .and_then(|()| stream.set_write_timeout(timeout))
            .unwrap();
        let mut request = BufReader::new((&mut stream).take(4096));
        let mut line = Vec::new();
        let mut path = None;
        let mut cookie = false;
        loop {
            line.clear();
            if !request.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                return;
            }
            if path.is_none() {
                path = String::from_utf8_lossy(&line)
                    .split(' ')
                    .nth(1)
                    .map(str::to_owned);
            }
            cookie |=
                line.starts_with(b"Cookie:") && String::from_utf8_lossy(&line).contains("ria596=1");
            if line == b"\r\n" {
                break;
            }
        }
        let path = path.unwrap_or_default();
        let key = if cookie {
            format!("{path} cookie")
        } else {
            path.clone()
        };
        let count = hits.entry(key).or_default();
        *count += 1;
        let port = listener.local_addr().unwrap().port();
        let (header, page) = fixture_page(&path, *count, port);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{header}Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
            page.len()
        );
    }

    /// The extra header and the body that the fixture server answers for `path`, its `count`th request.
    fn fixture_page(path: &str, count: u32, port: u16) -> (&'static str, String) {
        let mut header = "";
        let page = match path {
            "/nav-a" | "/nav-b" => {
                format!("<!doctype html><title>{path} hit {count}</title><p>navigation fixture</p>")
            }
            // The field fills the page, so a click anywhere on the page lands in it.
            _ if path == "/form" || path.starts_with("/form?") => r#"<!doctype html><title>form</title><form><input id="f" name="f" style="position:fixed;left:0;top:0;width:100%;height:100%"></form>"#.to_owned(),
            "/cookie-set" => {
                header = "Set-Cookie: ria596=1; Path=/\r\n";
                "<!doctype html><title>cookie set</title>".to_owned()
            }
            // uBlock Origin adds a cache-busting query (`?_=0`).
            _ if path.starts_with("/blocklist.txt") => "! Title: Ria live block list\n||blocked.test^\n".to_owned(),
            "/block" => format!(
                r#"<!doctype html><title>block</title><img src="http://allowed.test:{port}/beacon-ok"><img src="http://blocked.test:{port}/beacon-blocked">"#
            ),
            _ if path.starts_with("/cookie-read") || path.starts_with("/beacon") || path == "/ext" => {
                format!("<!doctype html><title>{path}</title>")
            }
            _ => PAGE.to_owned(),
        };
        (header, page)
    }

    fn run(command: &mut Command) {
        assert!(command.status().unwrap().success(), "failed: {command:?}");
    }

    fn has_crash_report(path: &Path) -> bool {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .any(|entry| {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    return has_crash_report(&entry.path());
                }
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext, "crash" | "ips" | "dmp"))
            })
    }

    /// The app's own system-signals host moves a real finished download into an approved folder.
    struct Move {
        pid: u32,
        content: String,
        folder: String,
        target: PathBuf,
        source: PathBuf,
        window: RefCell<Option<(Retained<Window>, Retained<Tab>)>>,
        started: Cell<bool>,
        done: Cell<bool>,
    }

    impl Move {
        fn new() -> Rc<Self> {
            let pid = std::process::id();
            let source = std::env::temp_dir().join(format!("ria-app-dl-{pid}/payload-{pid}.bin"));
            let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
            Rc::new(Self {
                pid,
                content: format!("ria app download {pid}\n"),
                folder: format!("~/Downloads/ria-app-{pid}"),
                target: home.join(format!("Downloads/ria-app-{pid}")),
                source,
                window: RefCell::default(),
                started: Cell::new(false),
                done: Cell::new(false),
            })
        }

        /// After `engineDidStart`: approve the folder through the app's host.
        fn approve(&self) {
            let signals = system_signals::current().expect("the app has a system-signals host");
            fs::create_dir_all(self.source.parent().unwrap()).unwrap();
            fs::write(&self.source, &self.content).unwrap();
            signals.call(
                "setApprovedDownloadFolders",
                &json!([[self.folder]]),
                Box::new(|reply| assert_eq!(reply, Ok(Value::Null))),
            );
        }

        /// After the first window: download the file in a hidden window.
        fn download(&self) {
            let url = format!("file://{}", self.source.display());
            *self.window.borrow_mut() = Some(hidden_tab(&engine().default_profile(), &url));
        }

        /// On each event: when the download has finished, move it through the app's host.
        fn emitted(self: &Rc<Self>, topic: &str, data: &Value, finished: Rc<dyn Fn()>) {
            let finished_here = topic == "downloads.changed"
                && data["state"] == "finished"
                && data["path"]
                    .as_str()
                    .is_some_and(|p| p.contains(&format!("payload-{}", self.pid)));
            if !finished_here || self.started.replace(true) {
                return;
            }
            let path = data["path"].as_str().unwrap().to_owned();
            let this = self.clone();
            let signals = system_signals::current().expect("the app has a system-signals host");
            signals.call(
                "moveCompletedDownload",
                &json!([path, self.folder]),
                Box::new(move |reply| {
                    let moved = reply.as_ref().ok().and_then(|r| r["path"].as_str());
                    let placed = moved.and_then(|p| fs::read_to_string(p).ok());
                    let target = fs::canonicalize(&this.target).ok();
                    let ok = moved
                        .and_then(|p| fs::canonicalize(p).ok())
                        .zip(target)
                        .is_some_and(|(moved, target)| moved.starts_with(target))
                        && placed.as_deref() == Some(this.content.as_str());
                    println!(
                        "downloadMoved {} {reply:?}",
                        if ok { "ok" } else { "FAILED" }
                    );
                    if let Some((window, tab)) = this.window.take() {
                        tab.close();
                        window.close();
                    }
                    let _ = fs::remove_dir_all(&this.target);
                    let _ = fs::remove_dir_all(this.source.parent().unwrap());
                    this.done.set(ok);
                    finished();
                }),
            );
        }
    }

    /// Prints the time from the first-paint hold to the reveal of the launch page, and the opacity after it.
    fn reveal_poll(
        view: Retained<ArdiaWebView>,
        held: Instant,
        case: &'static str,
        revealed: Rc<Cell<bool>>,
        done: Rc<dyn Fn()>,
    ) {
        if view.page_opacity() == Some(1.0) {
            if case == "slow" {
                println!("firstPaintRevealMs {case} {}", held.elapsed().as_millis());
            }
            println!("firstPaintOpacity 1");
            if case == "slow" {
                println!("pageFocused {}", view.has_page_focus());
            }
            revealed.set(true);
            done();
        } else if held.elapsed() < Duration::from_secs(10) {
            host_launch::after(Duration::from_millis(10), move || {
                reveal_poll(view, held, case, revealed, done)
            });
        }
    }

    /// The launch page is revealed, so its tab finished loading: attach the tab to a new view the way `page_for` does.
    fn attach_after_load(host: &WindowHost) {
        let core = host.main().expect("browser window");
        let profile = core.active_profile().expect("active profile");
        let tab = core
            .tabs_for_profile(&profile)
            .firstObject()
            .expect("launch tab");
        assert!(!tab.loading(), "the launch tab is still loading");
        let mtm = MainThreadMarker::new().expect("main thread");
        let page = ChromiumTabView::make_page(mtm, host.hooks());
        let attached = Instant::now();
        let _ = page.attach_tab(
            tab.retain(),
            "fastproof".into(),
            host.chrome().tab_registry(),
            true,
        );
        println!("attachLoading fast {}", tab.loading());
        println!("firstPaintHeldFast {}", page.page_opacity() == Some(0.0));
        println!(
            "firstPaintOpacityAtAttachFast {}",
            page.page_opacity().unwrap_or(-1.0)
        );
        println!("firstPaintRevealMs fast {}", attached.elapsed().as_millis());
    }

    fn all_set(flags: &[&Cell<bool>]) -> bool {
        flags.iter().all(|flag| flag.get())
    }

    /// Drives the Rune strip with real clicks: three tabs show, a press selects one, pins one and closes one. Then,
    /// in the first launch, it drives the toolbar with real clicks and keys.
    struct Drive {
        host: Rc<WindowHost>,
        stage: Cell<u32>,
        pinned: Rc<Cell<bool>>,
        done: Rc<dyn Fn()>,
        /// The fixture server's address when the toolbar check runs.
        nav: Option<String>,
        navigated: Rc<Cell<bool>>,
        rows: RefCell<Vec<Row>>,
    }

    impl Drive {
        /// Click `at` until the strip leaves `stage`. A press that the strip handled changes the rows at once.
        fn press(self: &Rc<Self>, at: (f64, f64), stage: u32, tries: u32) {
            if self.stage.get() != stage || tries == 8 {
                return;
            }
            if let Some(window) = self.host.main() {
                let action = format!("click:{},{}", at.0, at.1);
                self.host
                    .chrome()
                    .dev_action(&window.window(), &action, true);
            }
            let this = self.clone();
            host_launch::after(Duration::from_millis(1500), move || {
                this.press(at, stage, tries + 1)
            });
        }

        fn advance(self: &Rc<Self>, stage: u32, at: Option<(f64, f64)>) {
            self.stage.set(stage);
            if let Some(at) = at {
                self.press(at, stage, 0);
            }
        }

        /// Print whether a visible page holds the window's focus half a second after the press selected a tab, then
        /// go on to `next` and pin the second tab. A press would give the focus to the strip again, so it waits for
        /// the check.
        fn focus_after_switch(self: &Rc<Self>, next: u32) {
            self.stage.set(9);
            let this = self.clone();
            host_launch::after(Duration::from_millis(500), move || {
                let focused = this
                    .host
                    .hooks()
                    .live()
                    .all()
                    .iter()
                    .any(|view| view.visible() && view.has_page_focus());
                println!("focusAfterSwitch {focused}");
                this.advance(next, None);
                this.pin_second();
            });
        }

        /// Pin the second tab as a user does in Ardia (`TabChip.tsx` has no pin button): a secondary click on its
        /// chip opens the tab menu, and a click on its first row, the pin toggle (`tabMenu.ts:77`), pins it.
        fn pin_second(self: &Rc<Self>) {
            let at = self.tab_point(1, Button::Select);
            println!(
                "tabMenu {}",
                self.dev(&format!("click:{},{},right", at.0, at.1))
            );
            let this = self.clone();
            host_launch::after(Duration::from_millis(800), move || {
                this.shot(&format!("{}-tab-menu", std::process::id()));
                use ria_ui::menus::geometry::{PAD, ROW, menu_size, place_root};
                // The menu moves up when it does not fit below the press, as `popup` places it.
                let size = this
                    .host
                    .main()
                    .expect("browser window")
                    .window()
                    .frame()
                    .size;
                let room = [size.width as f32, size.height as f32 - TITLE_BAR as f32];
                let top = ria_ui::menus::source::read(|m| {
                    m.open
                        .as_ref()
                        .map(|open| place_root(open.at, menu_size(&open.items, open.alt), room)[1])
                })
                .expect("the tab menu is open");
                this.click((at.0 + 40.0, TITLE_BAR + f64::from(top + PAD + ROW / 2.0)));
            });
        }

        fn shot(&self, name: &str) {
            let (Some(dir), Some(window)) = (std::env::var_os("RIA_LIVE_SHOT"), self.host.main())
            else {
                return;
            };
            let path = Path::new(&dir).join(format!("{name}.png"));
            if let Err(error) = ria_surface::shot(&window.window(), &path) {
                eprintln!("[live] shot {name}: {error}");
            }
        }

        /// Let the strip draw the new rows, take the picture when `RIA_LIVE_SHOT` names a folder, then go to `next`.
        fn shot_then(self: &Rc<Self>, name: &'static str, next: u32, at: Option<(f64, f64)>) {
            self.stage.set(9);
            let this = self.clone();
            host_launch::after(Duration::from_millis(800), move || {
                this.shot(&format!("{}-{name}", std::process::id()));
                this.advance(next, at);
                if next == 5 {
                    if this.nav.is_some() {
                        this.navigate();
                    } else {
                        (this.done)();
                    }
                }
            });
        }

        /// Open two more tabs after the strip installed.
        fn start(&self) {
            self.stage.set(1);
            if let Some(window) = self.host.main() {
                let profile = window.active_profile().expect("window profile");
                for _ in 0..2 {
                    let tab =
                        window.open_tab(&NSString::from_str("file:///etc/hosts"), &profile, true);
                    window.activate_tab(&tab);
                }
            }
        }

        fn rows(self: &Rc<Self>, rows: &[Row]) {
            *self.rows.borrow_mut() = rows.to_vec();
            let keys: Vec<_> = rows
                .iter()
                .map(|row| {
                    format!(
                        "{}{}{}",
                        row.key,
                        if row.active { "*" } else { "" },
                        if row.pinned { "^" } else { "" }
                    )
                })
                .collect();
            println!("stripRows {keys:?}");
            match self.stage.get() {
                1 if rows.len() == 3 => {
                    println!("stripTabs 3");
                    let window = self.host.main().expect("browser window").window();
                    let mounted = self
                        .host
                        .hooks()
                        .live()
                        .all()
                        .iter()
                        .filter(|view| {
                            view.window()
                                .is_some_and(|owner| std::ptr::eq(&*owner, &*window))
                        })
                        .count();
                    println!("mountedPages {mounted}");
                    self.shot_then("three-tabs", 2, Some(self.tab_point(2, Button::Select)));
                }
                2 if rows.get(2).is_some_and(|row| row.active) => {
                    println!("stripSelected");
                    let (began, ended) = self.host.hooks().reveal_counts();
                    println!("revealCounts {began} {ended}");
                    self.focus_after_switch(3);
                }
                3 if rows.first().is_some_and(|row| row.pinned) => {
                    println!("stripPinned");
                    self.pinned.set(true);
                    self.shot_then("pinned", 4, Some(self.tab_point(2, Button::Close)));
                }
                4 if rows.len() == 2 => {
                    println!("stripClosed");
                    self.shot_then("closed", 5, None);
                }
                _ => {}
            }
        }

        /// A real event through the window, as the strip clicks go. Returns the dev action's reply.
        fn dev(&self, action: &str) -> String {
            let window = self.host.main().expect("browser window").window();
            self.host
                .chrome()
                .dev_action(&window, action, true)
                .unwrap_or_default()
        }

        fn click(&self, at: (f64, f64)) {
            self.dev(&format!("click:{},{}", at.0, at.1));
        }

        fn tab_is(&self, check: impl Fn(&Tab) -> bool) -> bool {
            let key = self
                .rows
                .borrow()
                .iter()
                .find(|row| row.active)
                .map(|row| row.key.clone());
            let tab = key.and_then(|key| {
                self.host
                    .chrome()
                    .tab_registry()
                    .borrow()
                    .tab_with_app_id(&key)
            });
            tab.is_some_and(|tab| check(&tab))
        }

        /// Run `then` once `ready` holds, polled every 100 ms. After 20 s print `navTimeout` and end the run.
        fn until(
            self: &Rc<Self>,
            what: &'static str,
            since: Instant,
            ready: impl Fn(&Drive) -> bool + 'static,
            then: impl FnOnce(&Rc<Self>) + 'static,
        ) {
            if ready(self) {
                return then(self);
            }
            if since.elapsed() > Duration::from_secs(20) {
                println!("navTimeout {what}");
                self.navigated.set(true);
                (self.done)();
                return;
            }
            let this = self.clone();
            host_launch::after(Duration::from_millis(100), move || {
                this.until(what, since, ready, then)
            });
        }

        /// Click the address field, type `url` and press Return, then wait until the active tab shows it. With
        /// `select_all` the typed text replaces what the field held.
        fn go_to(
            self: &Rc<Self>,
            url: String,
            select_all: bool,
            then: impl FnOnce(&Rc<Self>) + 'static,
        ) {
            self.click(tool_point(Tool::Address));
            let this = self.clone();
            host_launch::after(Duration::from_millis(700), move || {
                if select_all {
                    println!("navSelectAll {}", this.dev("keys:1048576:a:0"));
                }
                println!("navType {}", this.dev(&format!("type:{url}")));
                host_launch::after(Duration::from_millis(300), move || {
                    println!("navReturn {}", this.dev("keys:0:\r:36"));
                    let loaded = move |d: &Drive| {
                        d.tab_is(|tab| tab.url().to_string() == url && !tab.loading())
                            && d.rows.borrow().iter().any(|row| {
                                row.active
                                    && row
                                        .title
                                        .strip_suffix(" hit 1")
                                        .is_some_and(|path| url.ends_with(path))
                            })
                    };
                    this.until("load", Instant::now(), loaded, then);
                });
            });
        }

        /// Click a toolbar button that is dim until the tab has history, then wait for `ready`.
        fn step_history(
            self: &Rc<Self>,
            tool: Tool,
            enabled: fn(&Tab) -> bool,
            ready: impl Fn(&Drive) -> bool + 'static,
            then: impl FnOnce(&Rc<Self>) + 'static,
        ) {
            self.until(
                "history",
                Instant::now(),
                move |d| d.tab_is(enabled),
                move |this| {
                    // The toolbar reads the tab every 500 ms; wait for it to draw the button enabled.
                    let this = this.clone();
                    host_launch::after(Duration::from_millis(1000), move || {
                        this.click(tool_point(tool));
                        this.until("history step", Instant::now(), ready, then);
                    });
                },
            );
        }

        /// New tab, a typed address, a retyped address, reload, back, forward: each by real clicks and keys.
        fn navigate(self: &Rc<Self>) {
            let base = self
                .nav
                .clone()
                .expect("the toolbar check has the fixture address");
            let (a, b) = (format!("{base}/nav-a"), format!("{base}/nav-b"));
            let tabs = self.rows.borrow().len();
            self.click(self.new_tab_point());
            let opened = move |d: &Drive| {
                d.rows.borrow().len() == tabs + 1
                    && d.tab_is(|tab| tab.url().to_string() == "about:blank")
            };
            self.until("new tab", Instant::now(), opened, move |this| {
                println!("navNewTab");
                let (a2, b2) = (a.clone(), b.clone());
                this.go_to(a.clone(), false, move |this| {
                    println!("navLoaded");
                    this.go_to(b2.clone(), true, move |this| {
                        println!("navEdited");
                        this.click(tool_point(Tool::Reload));
                        let reloaded =
                            |d: &Drive| d.tab_is(|tab| tab.title().to_string() == "/nav-b hit 2");
                        this.until("reload", Instant::now(), reloaded, move |this| {
                            println!("navReload");
                            let at_a = move |d: &Drive| {
                                d.tab_is(|tab| tab.url().to_string() == a2 && !tab.loading())
                            };
                            this.step_history(Tool::Back, Tab::can_go_back, at_a, move |this| {
                                println!("navBack");
                                let in_strip = b.clone();
                                let at_b = move |d: &Drive| {
                                    d.tab_is(|tab| tab.url().to_string() == b && !tab.loading())
                                };
                                this.step_history(
                                    Tool::Forward,
                                    Tab::can_go_forward,
                                    at_b,
                                    move |this| {
                                        println!("navForward");
                                        // The strip reads the tab on its poll; save and print only after it shows the page.
                                        let shown = move |d: &Drive| {
                                            d.rows
                                                .borrow()
                                                .iter()
                                                .any(|row| row.active && row.url == in_strip)
                                        };
                                        this.until(
                                            "strip shows page",
                                            Instant::now(),
                                            shown,
                                            |this| {
                                                this.shot("before-quit");
                                                // Cmd+L (key code 37) goes through the main menu to the command bar (#531).
                                                println!(
                                                    "commandBarKey {}",
                                                    this.dev("keys:1048576:l:37")
                                                );
                                                let this = this.clone();
                                                host_launch::after(
                                                    Duration::from_millis(800),
                                                    move || {
                                                        this.shot(&format!(
                                                            "{}-command-bar",
                                                            std::process::id()
                                                        ));
                                                        print_session_strip(&this.rows.borrow());
                                                        this.navigated.set(true);
                                                        (this.done)();
                                                    },
                                                );
                                            },
                                        );
                                    },
                                );
                            });
                        });
                    });
                });
            });
        }

        /// The window point of a part of the tab at `index`: its sidebar row (`ria_ui::sidebar::window`) by default,
        /// its top-strip chip when the tab menu turned the sidebar off. In the sidebar a pinned tab is a Top Apps
        /// tile, so `index` must name a tab that is not pinned.
        fn tab_point(&self, index: usize, button: Button) -> (f64, f64) {
            if !in_sidebar() {
                return button_center(index, button);
            }
            let pinned = self.rows.borrow().iter().filter(|row| row.pinned).count();
            let x = match button {
                Button::Select => SIDEBAR_WIDTH / 2.0,
                Button::Close => {
                    SIDEBAR_WIDTH
                        - f64::from(
                            ria_ui::ui::theme::layout::SIDEBAR_INSET
                                + ria_ui::sidebar::kit::tokens::tab_row::TRAILING
                                + ria_ui::ui::theme::icon_button::S.box_ / 2.0,
                        )
                }
            };
            (x, sidebar_row_y(pinned, index - pinned))
        }

        /// The window point of the New Tab row under the sidebar rows, or of the strip's plus.
        fn new_tab_point(&self) -> (f64, f64) {
            let rows = self.rows.borrow();
            if !in_sidebar() {
                return new_tab_center(rows.len());
            }
            let pinned = rows.iter().filter(|row| row.pinned).count();
            (
                SIDEBAR_WIDTH / 2.0,
                sidebar_row_y(pinned, rows.len() - pinned),
            )
        }
    }

    /// The Rune layer starts under the title bar, as in `strip_layer::button_center`.
    const TITLE_BAR: f64 = 40.0;
    const SIDEBAR_WIDTH: f64 = ria_state::shared::window_layout::DEFAULT_SIDEBAR_WIDTH;

    /// `tabLayout` (`settings.ts:68`), as `ria_ui::shell` reads it.
    fn in_sidebar() -> bool {
        ria_ui::menus::source::read(|s| s.settings.tabs_in_sidebar)
    }

    /// The window y of the center of sidebar row `row`: the rows start at `pinnedTop`, or under the tile row and the
    /// divider when `pinned` tabs show as tiles (`sidebar::window` test geometry).
    fn sidebar_row_y(pinned: usize, row: usize) -> f64 {
        use ria_ui::ui::theme::layout;
        let first = if pinned == 0 {
            layout::PINNED_TOP
        } else {
            layout::PINNED_TOP
                + layout::pinned_height()
                + ria_ui::sidebar::list::clear_divider::band_height()
        };
        let pitch = layout::row_height() + layout::row_gap();
        TITLE_BAR + f64::from(first + pitch * row as f32 + layout::row_height() / 2.0)
    }

    /// The window point of a toolbar control. In the sidebar layout the content card sits right of the sidebar at
    /// the card inset from the top, not under the strip.
    fn tool_point(tool: Tool) -> (f64, f64) {
        let (x, y) = toolbar_center(tool);
        if !in_sidebar() {
            return (x, y);
        }
        let inset = ria_ui::shell::content_card().inset;
        (
            x - inset + SIDEBAR_WIDTH,
            y - f64::from(ria_ui::host::STRIP_HEIGHT) + inset,
        )
    }

    fn print_session_strip(rows: &[Row]) {
        let tabs: Vec<_> = rows
            .iter()
            .map(|tab| (tab.url.as_str(), tab.pinned, tab.active))
            .collect();
        println!("sessionStrip {tabs:?}");
    }

    fn restored_child() -> ExitCode {
        let host: Rc<RefCell<Option<Rc<WindowHost>>>> = Rc::default();
        super::app_launch::start(
            Rc::new(move |event| match event {
                LaunchEvent::EngineStarted => {
                    host_launch::after(Duration::from_secs(12), host_launch::quit);
                }
                LaunchEvent::WindowOpened { windows, tabs } => {
                    println!("windowOpened windows={windows} tabs={tabs}");
                }
                LaunchEvent::WindowHostReady(window) => *host.borrow_mut() = Some(window),
                LaunchEvent::StripRows(rows) => {
                    print_session_strip(&rows);
                    if rows
                        .iter()
                        .any(|row| row.active && row.title == "/nav-b hit 1")
                        && let Some(host) = host.borrow_mut().take()
                    {
                        let drive = Drive {
                            host,
                            stage: Cell::new(0),
                            pinned: Rc::default(),
                            done: Rc::new(|| {}),
                            nav: None,
                            navigated: Rc::default(),
                            rows: RefCell::default(),
                        };
                        host_launch::after(Duration::from_millis(800), move || {
                            drive.shot("after-restart");
                            println!("restoredPage /nav-b hit 1");
                            host_launch::quit();
                        });
                    }
                }
                LaunchEvent::EngineWillShutDown => println!("engineWillShutDown"),
                LaunchEvent::Error(error) => eprintln!("{error}"),
                _ => {}
            }),
            Rc::new(super::providers::register),
        )
    }

    /// The unpacked extension of flow F10.
    const EXTENSION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/launch/fixtures/ext");

    type Next = Box<dyn FnOnce()>;

    /// Run `then(true)` once `ready` holds, polled every 100 ms, or print `waitTimeout` and run `then(false)` after 15 s.
    fn wait_for(
        what: &'static str,
        ready: impl Fn() -> bool + 'static,
        then: impl FnOnce(bool) + 'static,
    ) {
        poll(what, Instant::now(), Box::new(ready), Box::new(then));
    }

    fn poll(
        what: &'static str,
        since: Instant,
        ready: Box<dyn Fn() -> bool>,
        then: Box<dyn FnOnce(bool)>,
    ) {
        if ready() {
            return then(true);
        }
        if since.elapsed() > Duration::from_secs(15) {
            println!("waitTimeout {what}");
            return then(false);
        }
        host_launch::after(Duration::from_millis(100), move || {
            poll(what, since, ready, then)
        });
    }

    fn loaded(tab: &Tab, url: &str) -> bool {
        !tab.loading() && tab.url().to_string() == url
    }

    /// A tab of `profile` in a hidden window, as `Move::download` opens one.
    fn hidden_tab(
        profile: &ria_host_mac::core::bindings::Profile,
        url: &str,
    ) -> (Retained<Window>, Retained<Tab>) {
        let rect = NSRect::new(NSPoint::new(-3000.0, -3000.0), NSSize::new(400.0, 300.0));
        // SAFETY: `alloc` gives a fresh `ArdiaCoreWindow` that `init_with_content_rect` initializes once.
        let window: Retained<Window> = unsafe {
            Window::init_with_content_rect(msg_send![class!(ArdiaCoreWindow), alloc], rect)
        };
        window.set_internal(true);
        window.prepare_profile(profile);
        let tab = window.open_tab(&NSString::from_str(url), profile, false);
        (window, tab)
    }

    /// The window's profile, or the engine's default profile when the window reports none.
    fn active_profile(window: &Window) -> Retained<ria_host_mac::core::bindings::Profile> {
        window
            .active_profile()
            .unwrap_or_else(|| engine().default_profile())
    }

    fn engine() -> Retained<Engine> {
        Engine::shared().expect("engine")
    }

    /// The running app of launch 4 and the strip rows it last showed.
    struct Shell {
        host: Rc<WindowHost>,
        rows: Rc<RefCell<Vec<Row>>>,
        base: String,
        hidden: RefCell<Vec<(Retained<Window>, Retained<Tab>)>>,
    }

    impl Shell {
        fn main(&self) -> Retained<Window> {
            self.host.main().expect("browser window")
        }

        fn dev(&self, action: &str) -> String {
            let window = self.main().window();
            self.host
                .chrome()
                .dev_action(&window, action, true)
                .unwrap_or_default()
        }

        fn click(&self, at: (f64, f64)) {
            self.dev(&format!("click:{},{}", at.0, at.1));
        }

        /// Load `path` of the fixture server in the tab that the shell shows, as typing it in the command bar does.
        fn open(&self, path: &str) -> (Retained<Tab>, String) {
            let (_, tab) = self.shown().expect("a shown page");
            let url = format!("{}{path}", self.base);
            tab.load_url(&NSString::from_str(&url), true);
            (tab, url)
        }

        /// The visible page view and the tab it shows.
        fn shown(&self) -> Option<(Retained<ArdiaWebView>, Retained<Tab>)> {
            let window = self.host.main()?;
            let profile = window.active_profile()?;
            let tabs = window.tabs_for_profile(&profile);
            self.host
                .hooks()
                .live()
                .all()
                .into_iter()
                .filter(|view| view.visible())
                .find_map(|view| {
                    tabs.iter()
                        .find(|tab| view.shows_tab(tab))
                        .map(|tab| (view, tab))
                })
        }

        /// The page slot frame (the frame of the mounted page view, which `place_page` sets from the slot) and the
        /// frame of the engine's page view inside it, both in root view coordinates.
        fn frames(&self) -> Option<(NSRect, NSRect)> {
            let root = self.host.main()?.window().contentView()?;
            let (slot, tab) = self.shown()?;
            let page = tab.view()?;
            Some((
                slot.convertRect_toView(slot.bounds(), Some(&root)),
                page.convertRect_toView(page.bounds(), Some(&root)),
            ))
        }

        /// Print whether the page view frame equals the page slot frame after `step`, and return the slot frame.
        fn check_frames(&self, step: &str) -> Option<NSRect> {
            let (slot, page) = self.frames()?;
            let near = |a: f64, b: f64| (a - b).abs() < 0.5;
            let equal = near(slot.origin.x, page.origin.x)
                && near(slot.origin.y, page.origin.y)
                && near(slot.size.width, page.size.width)
                && near(slot.size.height, page.size.height)
                && slot.size.width > 0.0
                && slot.size.height > 0.0;
            println!("pageFrame {step} {equal}");
            println!("pageFrameRects {step} slot={slot:?} page={page:?}");
            Some(slot)
        }

        /// The click point, from the top left of the root view, of `[x, y]` CSS pixels inside the shown page.
        fn page_point(&self, at: [f64; 2]) -> Option<(f64, f64)> {
            let root = self.host.main()?.window().contentView()?;
            let (_, page) = self.frames()?;
            let top = if root.isFlipped() {
                page.origin.y
            } else {
                root.bounds().size.height - page.origin.y - page.size.height
            };
            Some((page.origin.x + at[0], top + at[1]))
        }

        /// The point of the active tab's row in the sidebar, or of its chip in the top strip.
        fn active_tab_point(&self) -> Option<(f64, f64)> {
            let rows = self.rows.borrow();
            let index = rows.iter().position(|row| row.active)?;
            if !in_sidebar() {
                return Some(button_center(index, Button::Select));
            }
            let pinned = rows.iter().filter(|row| row.pinned).count();
            Some((
                SIDEBAR_WIDTH / 2.0,
                sidebar_row_y(pinned, index.checked_sub(pinned)?),
            ))
        }
    }

    /// F8: a click and typed text reach a page field; Cmd+L then takes the focus from the page to the command bar.
    fn input_flow(shell: Rc<Shell>, next: Next) {
        let (tab, url) = shell.open("/form");
        let (s, t) = (shell.clone(), tab.clone());
        // Compare by URL: the engine can hand out a new wrapper object for the same tab.
        let shown = move || {
            loaded(&t, &url)
                && s.shown()
                    .is_some_and(|(_, shown)| shown.url().to_string() == url)
        };
        wait_for("form", shown, move |ok| {
            if !ok {
                let shown = shell.shown().map(|(_, tab)| tab.url().to_string());
                println!(
                    "formState url={} loading={} shown={shown:?}",
                    tab.url(),
                    tab.loading()
                );
                return next();
            }
            // Let the reveal of the new page finish before the click.
            host_launch::after(Duration::from_millis(800), move || {
                // A point inside the fixture's field, in CSS pixels (`/form` in `serve_fixture`).
                let Some(at) = shell.page_point([100.0, 100.0]) else {
                    println!("fieldPoint none");
                    return next();
                };
                println!(
                    "fieldClick {:?} {}",
                    at,
                    shell.dev(&format!("click:{},{}", at.0, at.1))
                );
                host_launch::after(Duration::from_millis(300), move || {
                    let focused = shell.shown().is_some_and(|(view, _)| view.has_page_focus());
                    println!("pageFocusAfterClick {focused}");
                    println!("fieldType {}", shell.dev("type:ria8"));
                    let sent = format!("{}/form?f=ria8", shell.base);
                    let s = shell.clone();
                    // Return submits the form, so the fixture server sees what the field holds.
                    let submit = Cell::new(false);
                    wait_for(
                        "form sent",
                        move || {
                            // Press Return on the second poll, once the typed text is in the field.
                            if !submit.replace(true) {
                                return false;
                            }
                            if !tab.loading() && tab.url().to_string() != sent {
                                s.dev("keys:0:\r:36");
                            }
                            loaded(&tab, &sent)
                        },
                        move |_| {
                            let s = shell;
                            host_launch::after(Duration::from_millis(500), move || {
                                s.click(at);
                                host_launch::after(Duration::from_millis(300), move || {
                                    println!("commandBarKey {}", s.dev("keys:1048576:l:37"));
                                    host_launch::after(Duration::from_millis(800), move || {
                                        let focused = s
                                            .shown()
                                            .is_some_and(|(view, _)| view.has_page_focus());
                                        println!("pageFocusAfterCommandBar {focused}");
                                        s.dev("keys:0:\u{1b}:53");
                                        host_launch::after(Duration::from_millis(500), next);
                                    });
                                });
                            });
                        },
                    );
                });
            });
        });
    }

    /// F7: the page view frame equals the page slot frame after a split, a window resize and a sidebar hide.
    fn frame_flow(shell: Rc<Shell>, next: Next) {
        // Open as Split from the tab menu, as a user does (`tabMenu.ts:244`).
        let Some(at) = shell.active_tab_point() else {
            println!("splitPicked false");
            return next();
        };
        shell.dev(&format!("click:{},{},right", at.0, at.1));
        host_launch::after(Duration::from_millis(800), move || {
            use ria_ui::menus::geometry::{ROW, menu_size, place_root, row_tops};
            let size = shell.main().window().frame().size;
            let room = [size.width as f32, size.height as f32 - TITLE_BAR as f32];
            let row = ria_ui::menus::source::read(|m| {
                let open = m.open.as_ref()?;
                let top = place_root(open.at, menu_size(&open.items, open.alt), room)[1];
                let split = open.items.iter().position(|item| item.id == "split")?;
                let (_, y) = row_tops(&open.items, open.alt)
                    .into_iter()
                    .find(|(i, _)| *i == split)?;
                Some(top + y + ROW / 2.0)
            });
            if let Some(y) = row {
                shell.click((at.0 + 40.0, TITLE_BAR + f64::from(y)));
            }
            host_launch::after(Duration::from_millis(1000), move || {
                let closed = ria_ui::menus::source::read(|m| m.open.is_none());
                println!("splitPicked {}", row.is_some() && closed);
                let before = shell.check_frames("split");
                let window = shell.main().window();
                let mut frame = window.frame();
                frame.size.width -= 160.0;
                frame.size.height -= 80.0;
                window.setFrame_display(frame, true);
                host_launch::after(Duration::from_millis(1000), move || {
                    let resized = shell.check_frames("resize");
                    let moved = before
                        .zip(resized)
                        .is_some_and(|(a, b)| a.size.width - b.size.width > 100.0);
                    println!("pageFrameMoved resize {moved}");
                    // The sidebar menu's "tabLayout" row (`sidebarMenu.ts:47-65`) hides the sidebar: the shell lays
                    // out its width only when `tabs_in_sidebar` holds. A 1 px resize makes the shell lay out again.
                    ria_ui::menus::source::write(|s| ria_ui::menus::sidebar::run(s, "tabLayout"));
                    let window = shell.main().window();
                    let mut frame = window.frame();
                    frame.size.width += 1.0;
                    window.setFrame_display(frame, true);
                    host_launch::after(Duration::from_millis(1500), move || {
                        let hidden = shell.check_frames("sidebar");
                        let moved = resized
                            .zip(hidden)
                            .is_some_and(|(a, b)| b.size.width - a.size.width > 50.0);
                        println!("pageFrameMoved sidebar {moved}");
                        next();
                    });
                });
            });
        });
    }

    /// F6: a cookie that the default profile gets is not sent or shown in a second profile.
    fn profile_flow(shell: Rc<Shell>, next: Next) {
        let engine = engine();
        let first = engine.default_profile();
        let set = format!("{}/cookie-set", shell.base);
        let (window, tab) = hidden_tab(&first, &set);
        shell.hidden.borrow_mut().push((window, tab.clone()));
        wait_for(
            "cookie set",
            move || loaded(&tab, &set),
            move |_| {
                let read = format!("{}/cookie-read?p=1", shell.base);
                let (window, tab) = hidden_tab(&first, &read);
                shell.hidden.borrow_mut().push((window, tab.clone()));
                let t = tab.clone();
                wait_for(
                    "cookie read 1",
                    move || loaded(&t, &read),
                    move |_| {
                        let once = RefCell::new(Some((shell, next)));
                        engine.load_profile(&NSString::from_str("Profile ria596"), move |second| {
                            let Some((shell, next)) = once.borrow_mut().take() else {
                                return;
                            };
                            let Some(second) = second else {
                                println!("secondProfile none");
                                return next();
                            };
                            let read = format!("{}/cookie-read?p=2", shell.base);
                            let (window, tab) = hidden_tab(&second, &read);
                            shell.hidden.borrow_mut().push((window, tab.clone()));
                            wait_for(
                                "cookie read 2",
                                move || loaded(&tab, &read),
                                move |_| {
                                    for (window, tab) in shell.hidden.take() {
                                        tab.close();
                                        window.close();
                                    }
                                    println!("profileFlowDone");
                                    next();
                                },
                            );
                        });
                    },
                );
            },
        );
    }

    /// F10: the unpacked test extension's content script marks a page, and its action opens its popup view.
    fn extension_flow(shell: Rc<Shell>, next: Next) {
        let window = shell.main();
        let profile = active_profile(&window);
        let Some(id) = profile.load_component_extension(&NSString::from_str(EXTENSION)) else {
            println!("extensionLoaded false");
            return next();
        };
        println!("extensionLoaded {id}");
        let (tab, url) = shell.open("/ext");
        let t = tab.clone();
        wait_for(
            "extension page",
            move || loaded(&t, &url),
            move |_| {
                // The content script runs at document end and requests `/ext-ran` from the fixture server.
                host_launch::after(Duration::from_millis(1000), move || {
                    // What the extension's toolbar button runs (`actions.ts:190`).
                    println!("extensionAction {}", tab.execute_extension_action(&id));
                    let popup = NSString::from_str(&format!("chrome-extension://{id}/popup.html"));
                    let Some(view) =
                        window.open_extension_view(&popup, &profile, &NSString::from_str("popup"))
                    else {
                        println!("extensionPopup none");
                        return next();
                    };
                    let v = view.clone();
                    wait_for(
                        "extension popup",
                        move || v.title().to_string() == "Ria live popup",
                        move |_| {
                            println!("extensionPopup {}", view.title());
                            view.close();
                            next();
                        },
                    );
                });
            },
        );
    }

    /// F11: with a block list that names `blocked.test`, a page's request to that host does not reach the server.
    fn block_flow(shell: Rc<Shell>, next: Next) {
        println!("blockFlow");
        let Some(blocker) = ria_host_mac::core::content_blocker::blocker() else {
            println!("blockListAdded noBlocker");
            return next();
        };
        let list = format!("{}/blocklist.txt", shell.base);
        blocker.add_list(
            &list,
            Box::new(move |added| {
                println!(
                    "blockListAdded {}",
                    if added.is_ok() {
                        "ok".to_owned()
                    } else {
                        format!("{added:?}")
                    }
                );
                println!("blockListReply {added:?}");
                // uBlock Origin compiles the new list after it answers; give it time before the page loads.
                host_launch::after(Duration::from_secs(5), move || {
                    let (tab, url) = shell.open("/block");
                    wait_for(
                        "block page",
                        move || loaded(&tab, &url),
                        move |_| {
                            // Let both image requests reach the server or the blocker.
                            host_launch::after(Duration::from_secs(2), next);
                        },
                    );
                });
            }),
        );
    }

    /// Launch 4: runs F8, F7, F6, F10 and F11 one after the other on the launch tab's window, then quits.
    fn flows_child() -> ExitCode {
        let rows: Rc<RefCell<Vec<Row>>> = Rc::default();
        let shell: Rc<RefCell<Option<Rc<Shell>>>> = Rc::default();
        let started = Rc::new(Cell::new(false));
        let base = std::env::var("RIA_LIVE_BASE").expect("the parent sets the fixture address");
        super::app_launch::start(
            Rc::new(move |event| match event {
                LaunchEvent::EngineStarted => {
                    host_launch::after(Duration::from_secs(130), host_launch::quit);
                }
                LaunchEvent::WindowHostReady(host) => {
                    *shell.borrow_mut() = Some(Rc::new(Shell {
                        host,
                        rows: rows.clone(),
                        base: base.clone(),
                        hidden: RefCell::default(),
                    }));
                }
                LaunchEvent::StripRows(strip) => {
                    let any = !strip.is_empty();
                    *rows.borrow_mut() = strip;
                    let ready = shell.borrow().clone();
                    if let Some(shell) = ready.filter(|_| any && !started.replace(true)) {
                        host_launch::after(Duration::from_millis(1500), move || run_flows(shell));
                    }
                }
                LaunchEvent::EngineWillShutDown => println!("engineWillShutDown"),
                LaunchEvent::Error(error) => eprintln!("{error}"),
                _ => {}
            }),
            Rc::new(super::providers::register),
        )
    }

    fn run_flows(shell: Rc<Shell>) {
        let steps: [fn(Rc<Shell>, Next); 5] = [
            input_flow,
            frame_flow,
            profile_flow,
            extension_flow,
            block_flow,
        ];
        let quit: Next = Box::new(|| host_launch::later(host_launch::quit));
        let chain = steps.into_iter().rev().fold(quit, |next, step| {
            let shell = shell.clone();
            Box::new(move || step(shell, next))
        });
        chain();
    }

    pub fn child() -> ExitCode {
        match std::env::var("RIA_LIVE_RESTART").as_deref() {
            Ok("2") => return restored_child(),
            Ok("4") => return flows_child(),
            _ => {}
        }
        let matched = Rc::new(Cell::new(false));
        let shutdown = Rc::new(Cell::new(false));
        let moving = Move::new();
        let pinned = Rc::new(Cell::new(false));
        let revealed = Rc::new(Cell::new(false));
        let fast = std::env::var_os("RIA_LIVE_FAST").is_some();
        let navigated = Rc::new(Cell::new(fast));
        let case = if fast { "fast" } else { "slow" };
        let ready_host: Rc<RefCell<Option<Rc<WindowHost>>>> = Rc::default();
        // Quit when the fixture title, the download move, the pin and the first-paint reveal are done.
        let quit_when_done: Rc<dyn Fn()> = {
            let (matched, moving, pinned, revealed, navigated) = (
                matched.clone(),
                moving.clone(),
                pinned.clone(),
                revealed.clone(),
                navigated.clone(),
            );
            let ready_host = ready_host.clone();
            let proven = Cell::new(false);
            Rc::new(move || {
                if all_set(&[&matched, &moving.done, &pinned, &revealed, &navigated]) {
                    if fast && !proven.replace(true) {
                        let host = ready_host.borrow().clone();
                        attach_after_load(&host.expect("the window host was ready"));
                    }
                    host_launch::later(host_launch::quit);
                }
            })
        };
        let drive: Rc<RefCell<Option<Rc<Drive>>>> = Rc::default();
        let check_drive = drive.clone();
        let check_title = matched.clone();
        let check_pin = pinned.clone();
        let check_revealed = revealed.clone();
        let check_ready = ready_host.clone();
        let check_shutdown = shutdown.clone();
        let check_moving = moving.clone();
        let check_navigated = navigated.clone();
        let status = super::app_launch::start(
            Rc::new(move |event| match event {
                LaunchEvent::EngineStarted => {
                    println!("engineDidStart");
                    check_moving.approve();
                    host_launch::after(Duration::from_secs(45), host_launch::quit);
                }
                LaunchEvent::WindowOpened { windows, tabs } => {
                    println!("windowOpened windows={windows} tabs={tabs}");
                    let moving = check_moving.clone();
                    host_launch::later(move || moving.download());
                }
                LaunchEvent::WindowHostReady(host) => {
                    if let Some(window) = host.main() {
                        let size = window.window().frame().size;
                        println!("windowFrame {}x{}", size.width, size.height);
                    }
                    let window = host.main().expect("browser window").window();
                    let facts = host.hooks().paint_views(&window);
                    println!(
                        "liveViews {} paintViews {} detached {}",
                        host.hooks().live().all().len(),
                        facts.len(),
                        facts.iter().any(|view| view.page_detached)
                    );
                    *check_ready.borrow_mut() = Some(host.clone());
                    let view = host.hooks().live().all().remove(0);
                    println!(
                        "attachLoading {case} {}",
                        host.launch_attach_loading()
                            .expect("the launch tab attached")
                    );
                    println!("firstPaintHeld {}", view.page_opacity() == Some(0.0));
                    reveal_poll(
                        view,
                        Instant::now(),
                        case,
                        check_revealed.clone(),
                        quit_when_done.clone(),
                    );
                    let signals =
                        system_signals::current().expect("the app has a system-signals host");
                    signals.call(
                        "ACFieldTiming.setEnabled",
                        &json!([true]),
                        Box::new(|reply| assert_eq!(reply, Ok(Value::Null))),
                    );
                    println!(
                        "fieldTiming {}",
                        if ardia_field_timing::enabled() {
                            "on"
                        } else {
                            "off"
                        }
                    );
                    signals.call(
                        "ACFieldTiming.setEnabled",
                        &json!([false]),
                        Box::new(|reply| assert_eq!(reply, Ok(Value::Null))),
                    );
                    println!(
                        "fieldTiming {}",
                        if ardia_field_timing::enabled() {
                            "on"
                        } else {
                            "off"
                        }
                    );
                    let drive = Rc::new(Drive {
                        host,
                        stage: Cell::new(0),
                        pinned: pinned.clone(),
                        done: quit_when_done.clone(),
                        nav: (!fast).then(|| {
                            std::env::var("RIA_LIVE_BASE")
                                .expect("the parent sets the fixture address")
                        }),
                        navigated: check_navigated.clone(),
                        rows: RefCell::default(),
                    });
                    *check_drive.borrow_mut() = Some(drive.clone());
                    host_launch::later(move || drive.start());
                }
                LaunchEvent::StripRows(rows) => {
                    let drive = check_drive.borrow().clone();
                    if let Some(drive) = drive {
                        drive.rows(&rows);
                    }
                }
                LaunchEvent::Emit { topic, data } => {
                    check_moving.emitted(&topic, &data, quit_when_done.clone());
                }
                LaunchEvent::TabTitle(title) if title == TITLE && !check_title.replace(true) => {
                    println!("tabTitle {title}");
                    quit_when_done();
                }
                LaunchEvent::EngineWillShutDown => {
                    check_shutdown.set(true);
                    println!("engineWillShutDown");
                }
                LaunchEvent::Error(error) => eprintln!("{error}"),
                _ => {}
            }),
            Rc::new(super::providers::register),
        );
        if all_set(&[
            &matched,
            &shutdown,
            &moving.done,
            &check_pin,
            &revealed,
            &navigated,
        ]) {
            status
        } else {
            ExitCode::FAILURE
        }
    }
}
