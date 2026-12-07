// Ria original, no Ardia source.

//! Find in page on a live engine tab (issue #597, flow F13): a word that is 3 times in the page gives the count 3,
//! and the same search again (the Return key of the find bar) moves to match 2. The find delegate answers the result
//! and hands the other tab callbacks to the delegate that the tab had.
//!
//! Run on a Mac: `ENGINE_DIR=<engine folder> cargo test -p ria-host-mac --test live_find`.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("live_find: skipped, the prebuilt engine runs on macOS only");
}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::{Cell, RefCell};
    use std::ffi::CString;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{AllocAnyThread, DefinedClass, class, define_class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use ria_engine::call::main_queue;
    use ria_host_mac::core::bindings::{Engine, Profile, Tab, Window};
    use ria_host_mac::core::delegate::FindDelegate;

    /// A page where "cat" is 3 times, with the title [`TITLE`].
    const PAGE: &str = "data:text/html,%3Ctitle%3ERia%20find%20fixture%3C/title%3E%3Cp%3Ecat%20dog%20cat%20bird%20cat%3C/p%3E";
    const TITLE: &str = "Ria find fixture";
    const NAME: &str = "live_find";

    thread_local! {
        static RESULT: Cell<bool> = const { Cell::new(false) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "RiaFindLiveEngineDelegate"]
        struct Delegate;

        impl Delegate {
            #[unsafe(method(engineDidStart))]
            fn started(&self) {
                main_queue::post(Box::new(start));
            }

            #[unsafe(method(engineWillShutDown))]
            fn shutdown(&self) {}
        }
    );

    define_class!(
        /// The delegate that the tab had before the find delegate: it counts the loading changes.
        #[unsafe(super(NSObject))]
        #[name = "RiaFindLiveLoadingObserver"]
        #[ivars = Cell<u32>]
        struct LoadingObserver;

        impl LoadingObserver {
            #[unsafe(method(tabDidChangeLoading:))]
            fn loading_changed(&self, _tab: &Tab) {
                self.ivars().set(self.ivars().get() + 1);
            }
        }
    );

    pub fn run() {
        match std::env::var_os("RIA_FIND_LIVE_PROFILE") {
            Some(profile) => child(Path::new(&profile)),
            None => parent(),
        }
    }

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn parent() {
        let engine = PathBuf::from(
            std::env::var_os("ENGINE_DIR").expect("set ENGINE_DIR to the prebuilt engine folder"),
        );
        let root =
            Scratch(std::env::temp_dir().join(format!("ria-live-find-{}", std::process::id())));
        let contents = root.0.join("RiaFind.app/Contents");
        let (macos, frameworks) = (contents.join("MacOS"), contents.join("Frameworks"));
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::create_dir(&frameworks).unwrap();
        std::fs::write(
            contents.join("Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>{NAME}</string>
<key>CFBundleIdentifier</key><string>sh.ria.find-live</string>
<key>CFBundleName</key><string>Ria Find Live</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>0</string>
<key>NSPrincipalClass</key><string>BrowserCrApplication</string>
<key>LSBackgroundOnly</key><true/>
</dict></plist>"#
            ),
        )
        .unwrap();
        let exe = macos.join(NAME);
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let run = |command: &mut Command| assert!(command.status().unwrap().success());
        run(Command::new("cp")
            .arg("-cR")
            .arg(engine.join("Chromium Framework.framework"))
            .arg(&frameworks));
        run(Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(&exe));
        let profile = root.0.join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut child = Command::new(exe)
            .env("RIA_FIND_LIVE_PROFILE", profile)
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "live_find child failed: {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(50) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("live_find child timed out");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn child(profile: &Path) {
        let executable = std::env::current_exe().unwrap();
        let contents = executable.parent().and_then(Path::parent).unwrap();
        let library = contents
            .join("Frameworks/Chromium Framework.framework/Versions/Current/Chromium Framework");
        let library = CString::new(library.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: This loads the prebuilt engine before we use its Objective-C classes.
        assert!(
            !unsafe { libc::dlopen(library.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) }
                .is_null()
        );
        let args = [
            executable.to_string_lossy().into_owned(),
            format!("--user-data-dir={}", profile.display()),
            "--use-mock-keychain".into(),
            "--profile-directory=Default".into(),
            "--no-first-run".into(),
            "--disable-stack-profiler".into(),
        ]
        .map(|arg| CString::new(arg).unwrap());
        let pointers = args
            .iter()
            .map(|arg| arg.as_ptr())
            .chain(std::iter::once(std::ptr::null()))
            .collect::<Vec<_>>();
        // SAFETY: NSObject initializes the allocated delegate; argv and the delegate live until the engine quits.
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
        let code = unsafe { Engine::run(args.len() as i32, pointers.as_ptr(), &delegate) };
        assert_eq!(code, 0);
        assert!(RESULT.with(Cell::get), "a live find check failed");
    }

    fn start() {
        let Some(engine) = Engine::shared() else {
            return;
        };
        let profile = engine.default_profile();
        if profile.path().to_string().is_empty() {
            engine.load_profile(&NSString::from_str("Default"), move |profile| {
                if let Some(profile) = profile {
                    main_queue::post(Box::new(move || open_page(&profile)));
                }
            });
        } else {
            open_page(&profile);
        }
    }

    /// The last final answer of the page: the number of matches and the active match.
    type Found = Rc<RefCell<Option<(i32, i32)>>>;

    fn open_page(profile: &Profile) {
        let rect = NSRect::new(NSPoint::new(-3000.0, -3000.0), NSSize::new(420.0, 300.0));
        // SAFETY: The engine registered this class and this call is on the main thread.
        let window: Retained<Window> = unsafe {
            Window::init_with_content_rect(msg_send![class!(ArdiaCoreWindow), alloc], rect)
        };
        window.set_internal(true);
        window.prepare_profile(profile);
        let tab = window.open_tab(&NSString::from_str("about:blank"), profile, false);
        let loading = LoadingObserver::alloc().set_ivars(Cell::new(0));
        // SAFETY: NSObject initializes the observer; it implements the tab callback and lives until the check ends.
        let loading: Retained<LoadingObserver> = unsafe { msg_send![super(loading), init] };
        unsafe { tab.set_delegate(Some(&loading)) };
        let found: Found = Rc::default();
        let answers = found.clone();
        FindDelegate::install(
            &tab,
            Rc::new(move |_, count, active, final_result| {
                if final_result {
                    *answers.borrow_mut() = Some((count, active));
                }
            }),
        );
        window.activate_tab(&tab);
        let view = tab.view().expect("open tab has a view");
        // A page view of size zero lays out no text to find.
        view.setFrame(window.host_view().bounds());
        window.host_view().addSubview(&view);
        tab.load_url(&NSString::from_str(PAGE), true);
        let deadline = Instant::now() + Duration::from_secs(30);
        let page = tab.clone();
        wait(
            deadline,
            move || page.title().to_string() == TITLE && !page.loading(),
            move |loaded| {
                if !loaded {
                    eprintln!("{NAME}: the page did not load");
                    return finish(&window, &tab, false);
                }
                search(window, tab, found, deadline, loading);
            },
        );
    }

    /// Search "cat" and wait for the count 3 at match 1; search it again (Return) and wait for match 2.
    fn search(
        window: Retained<Window>,
        tab: Retained<Tab>,
        found: Found,
        deadline: Instant,
        loading: Retained<LoadingObserver>,
    ) {
        let query = NSString::from_str("cat");
        tab.find(&query, true);
        let first = found.clone();
        wait(
            deadline,
            move || *first.borrow() == Some((3, 1)),
            move |counted| {
                if !counted {
                    eprintln!(
                        "{NAME}: count {:?} on {:?}, want Some((3, 1))",
                        found.borrow(),
                        tab.title()
                    );
                    return finish(&window, &tab, false);
                }
                println!("{NAME}: count 3, match 1");
                tab.find(&query, true);
                let second = found.clone();
                wait(
                    deadline,
                    move || *second.borrow() == Some((3, 2)),
                    move |stepped| {
                        if !stepped {
                            eprintln!(
                                "{NAME}: after Return {:?}, want Some((3, 2))",
                                found.borrow()
                            );
                        } else {
                            println!("{NAME}: after Return, count 3, match 2");
                        }
                        // The previous delegate keeps the other callbacks: it saw the page load.
                        let forwarded = loading.ivars().get();
                        println!("{NAME}: previous delegate saw {forwarded} loading changes");
                        finish(&window, &tab, stepped && forwarded > 0);
                    },
                );
            },
        );
    }

    fn wait(
        deadline: Instant,
        ready: impl Fn() -> bool + 'static,
        then: impl FnOnce(bool) + 'static,
    ) {
        if ready() {
            then(true);
        } else if Instant::now() >= deadline {
            then(false);
        } else {
            main_queue::after(
                Duration::from_millis(20),
                Box::new(move || wait(deadline, ready, then)),
            );
        }
    }

    fn finish(window: &Window, tab: &Tab, pass: bool) {
        println!("{NAME}: flow=F13 {}", if pass { "pass" } else { "fail" });
        RESULT.with(|result| result.set(pass));
        tab.stop_finding();
        tab.close();
        window.close();
        if let Some(engine) = Engine::shared() {
            engine.quit();
        }
    }
}
