// Ria original, no Ardia source.
// The placeholder provider of the developer tools (issue #225). Ardia reads these values from its stores and engines.

//! What the developer tools read from the state and send to the host, behind one trait that a store replaces later.
//!
//! Ardia reads the selected tab and its engine from `state/browser` and `state/commands`, the main resource and the
//! inspector from the web view of `platform/webviews`. Ria has no such store yet, so [`PlaceholderDeveloper`] gives
//! one WebKit tab with inert sample HTML and acts as the engine inspector for the actions it receives. A screen reads
//! the source through [`developer_source`], never through the placeholder type. There is no evaluation or control
//! socket: an action is a value the host runs.

use std::cell::RefCell;
use std::rc::Rc;

/// The engine of a tab (`tabEngine` of `state/engines`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Chromium,
    Webkit,
}

impl Engine {
    pub fn title(self) -> &'static str {
        match self {
            Engine::Chromium => "Chromium",
            Engine::Webkit => "WebKit",
        }
    }
}

/// The selected tab of the window, as the developer commands read it (commands.ts:252-262).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevTab {
    pub id: String,
    pub engine: Engine,
    pub url: String,
}

/// The panel the inspector shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorPanel {
    #[default]
    Elements,
    Console,
}

/// The engine inspector of a tab: a host surface, never drawn by Rune (WebKitTab+DevTools.swift:5-8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inspector {
    /// `isVisible`.
    pub visible: bool,
    pub panel: InspectorPanel,
    /// `isElementSelectionActive`.
    pub selecting: bool,
}

/// A message to the WebKit inspector object (WebKitTab+DevTools.swift:25-39).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectorCall {
    Show,
    Close,
    ShowConsole,
    ToggleElementSelection,
}

/// What the developer tools ask the host to do. The host runs it on the tab it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeveloperAction {
    /// Chromium: `runChromeCommand` with the command id of the panel (ArdiaWebView+PageCommands.mm:80-87).
    ChromeCommand { tab: String, command: i32 },
    /// WebKit: the messages to `_inspector`, in order (WebKitTab+DevTools.swift:20-42).
    Inspector {
        tab: String,
        calls: Vec<InspectorCall>,
    },
    /// WebKit: `runPageCommand("viewSource")`. The host reads the main resource and opens the source tab.
    ViewSource { tab: String },
    /// Chromium: a new tab on `view-source:<url>`, opened by the page (commands.ts:262).
    OpenTab { url: String, opener: String },
}

impl DeveloperAction {
    /// One line for the action log of the developer panel.
    pub fn describe(&self) -> String {
        match self {
            DeveloperAction::ChromeCommand { tab, command } => {
                format!("{tab}: Chromium command {command}")
            }
            DeveloperAction::Inspector { tab, calls } => {
                let calls: Vec<String> = calls.iter().map(|call| format!("{call:?}")).collect();
                format!("{tab}: WebKit inspector {}", calls.join(", "))
            }
            DeveloperAction::ViewSource { tab } => format!("{tab}: WebKit view source"),
            DeveloperAction::OpenTab { url, opener } => format!("{opener}: new tab {url}"),
        }
    }
}

/// Where the developer tools read the state and send their actions.
pub trait DeveloperSource {
    /// The selected tab of the window. Later: `state/browser`.
    fn selected_tab(&self) -> Option<DevTab>;

    /// The inspector of a tab. Later: the web view of the tab (`platform/webviews`).
    fn inspector(&self, tab: &str) -> Inspector;

    /// The main resource of a tab as text. Later: `_getMainResourceDataWithCompletionHandler:` through the host.
    fn main_resource(&self, tab: &str) -> Option<String>;

    /// Give an action to the host. Later: the host entry of the scaffold.
    fn send(&self, action: &DeveloperAction);
}

thread_local! {
    static SOURCE: RefCell<Rc<dyn DeveloperSource>> = RefCell::new(Rc::new(PlaceholderDeveloper::webkit()));
}

/// The developer source of this thread.
pub fn developer_source() -> Rc<dyn DeveloperSource> {
    SOURCE.with(|s| Rc::clone(&s.borrow()))
}

/// Replaces the developer source of this thread. A store calls this once when it starts; a test calls it to give a
/// source with other values.
pub fn set_developer_source(source: Rc<dyn DeveloperSource>) {
    SOURCE.with(|s| *s.borrow_mut() = source);
}

/// Inert sample HTML: a blank line, a script that never runs, a long line, and a line that ends in `\r`.
pub const SAMPLE_HTML: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>Example Domain</title>\n  <script>document.body.innerHTML = \"this script never runs\";</script>\r\n</head>\n\n<body>\n  <div>\n    <h1>Example Domain</h1>\n    <p>This domain is for use in illustrative examples in documents. You may use this domain in literature without prior coordination or asking for permission, and this line is long so that it scrolls or wraps.</p>\n    <p><a href=\"https://www.iana.org/domains/example\">More information...</a></p>\n  </div>\n\n\n</body>\n</html>\n";

/// The placeholder source: one selected tab, its HTML, and an inspector that follows the actions it receives as the
/// engine would.
pub struct PlaceholderDeveloper {
    tab: DevTab,
    html: String,
    inspector: RefCell<Inspector>,
}

impl PlaceholderDeveloper {
    /// A WebKit tab on `https://example.com/` with [`SAMPLE_HTML`] and a closed inspector.
    pub fn webkit() -> PlaceholderDeveloper {
        PlaceholderDeveloper::new(Engine::Webkit, "https://example.com/")
    }

    pub fn new(engine: Engine, url: &str) -> PlaceholderDeveloper {
        PlaceholderDeveloper {
            tab: DevTab {
                id: "tab-1".into(),
                engine,
                url: url.into(),
            },
            html: SAMPLE_HTML.into(),
            inspector: RefCell::new(Inspector::default()),
        }
    }
}

impl DeveloperSource for PlaceholderDeveloper {
    fn selected_tab(&self) -> Option<DevTab> {
        Some(self.tab.clone())
    }

    fn inspector(&self, _tab: &str) -> Inspector {
        *self.inspector.borrow()
    }

    fn main_resource(&self, _tab: &str) -> Option<String> {
        Some(self.html.clone())
    }

    fn send(&self, action: &DeveloperAction) {
        let mut inspector = self.inspector.borrow_mut();
        match action {
            // Chrome's IDC_DEV_TOOLS_TOGGLE, IDC_DEV_TOOLS_INSPECT and IDC_DEV_TOOLS_CONSOLE.
            DeveloperAction::ChromeCommand { command, .. } => match *command {
                40237 => {
                    inspector.visible = !inspector.visible;
                    inspector.selecting = false;
                }
                40023 => {
                    inspector.visible = true;
                    inspector.panel = InspectorPanel::Elements;
                    inspector.selecting = true;
                }
                40005 => {
                    inspector.visible = true;
                    inspector.panel = InspectorPanel::Console;
                }
                _ => {}
            },
            DeveloperAction::Inspector { calls, .. } => {
                for call in calls {
                    match call {
                        InspectorCall::Show => inspector.visible = true,
                        InspectorCall::Close => *inspector = Inspector::default(),
                        InspectorCall::ShowConsole => {
                            inspector.visible = true;
                            inspector.panel = InspectorPanel::Console;
                        }
                        InspectorCall::ToggleElementSelection => {
                            inspector.panel = InspectorPanel::Elements;
                            inspector.selecting = !inspector.selecting;
                        }
                    }
                }
            }
            DeveloperAction::ViewSource { .. } | DeveloperAction::OpenTab { .. } => {}
        }
    }
}
