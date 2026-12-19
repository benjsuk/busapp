#![windows_subsystem = "windows"]

use std::{env, fs};
use windows_reactor::*;
use windows_webview::{
    EventRegistration, PermissionKind, PermissionState, WebView, webview_result,
};

const APP_URL: &str = "https://busapp.benjs.uk/?host=winui";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Map,
    Plan,
    Saved,
    Settings,
}

impl Tab {
    const ALL: [Self; 4] = [Self::Map, Self::Plan, Self::Saved, Self::Settings];

    fn label(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Plan => "Plan",
            Self::Saved => "Saved",
            Self::Settings => "Settings",
        }
    }

    fn from_message(message: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tab| message == format!("busmap-tab:{}", tab.label()))
    }
}

fn is_busmap(uri: &str) -> bool {
    uri == "https://busapp.benjs.uk" || uri.starts_with("https://busapp.benjs.uk/")
}

fn open_https(uri: &str) {
    if !uri.starts_with("https://") {
        return;
    }
    let wide: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
    if wide[..wide.len() - 1].contains(&0) {
        return;
    }
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

#[derive(Clone)]
enum Message {
    Ready(Result<WebView, String>),
    Navigate(Tab),
    Selected(Tab),
    Loaded(bool),
    Reload,
    OpenBrowser,
}

struct Busmap {
    browser: Option<WebView>,
    subscriptions: Vec<EventRegistration>,
    selected: Tab,
    status: String,
}

impl Busmap {
    fn attach(&mut self, browser: WebView, context: &ComponentContext<Self>) {
        if let Ok(settings) = browser.settings() {
            // The page only exchanges navigation messages with Rust. No native objects are exposed.
            let _ = settings.set_host_objects_allowed(false);
            let _ = settings.set_status_bar_enabled(false);
        }

        if let Ok(event) = browser.on_navigation_starting(|args| {
            let uri = args.uri();
            if !is_busmap(&uri) {
                let _ = args.set_cancel(true);
                if args.is_user_initiated() {
                    open_https(&uri);
                }
            }
        }) {
            self.subscriptions.push(event);
        }

        if let Ok(event) = browser.on_new_window_requested(|args| {
            let _ = args.set_handled(true);
            if args.is_user_initiated() {
                open_https(&args.uri());
            }
        }) {
            self.subscriptions.push(event);
        }

        if let Ok(event) = browser.on_permission_requested(|args| {
            if !is_busmap(&args.uri()) || !matches!(args.kind(), PermissionKind::Geolocation) {
                let _ = args.set_state(PermissionState::Deny);
            }
            // Use WebView2's native location permission prompt for Busmap.
        }) {
            self.subscriptions.push(event);
        }

        let sender = context.sender();
        if let Ok(event) = browser.on_navigation_completed(move |args| {
            let _ = sender.send(Message::Loaded(args.is_success()));
        }) {
            self.subscriptions.push(event);
        }

        let sender = context.sender();
        if let Ok(event) = browser.on_web_message_received(move |args| {
            if !is_busmap(&args.source()) {
                return;
            }
            if let Some(tab) = args
                .try_web_message_as_string()
                .ok()
                .and_then(|s| Tab::from_message(&s))
            {
                let _ = sender.send(Message::Selected(tab));
            }
        }) {
            self.subscriptions.push(event);
        }

        self.status = "Connecting…".into();
        if let Err(error) = browser.navigate(APP_URL) {
            self.status = format!("Could not open Busmap: {error}");
        }
        self.browser = Some(browser);
    }
}

impl Component for Busmap {
    type Input = ();
    type Message = Message;

    fn create(_: &(), _: &ComponentContext<Self>) -> Self {
        Self {
            browser: None,
            subscriptions: Vec::new(),
            selected: Tab::Map,
            status: "Starting Busmap…".into(),
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Ready(Ok(browser)) => self.attach(browser, context),
            Message::Ready(Err(error)) => {
                self.status = format!("WebView2 could not start. {error}")
            }
            Message::Navigate(tab) => {
                if let Some(browser) = &self.browser {
                    if is_busmap(&browser.source()) {
                        // Values come only from the fixed Tab enum.
                        let script = format!("window.busmapNavigate?.('{}')", tab.label());
                        let _ = browser.execute_script(&script, |_| {});
                    }
                }
            }
            Message::Selected(tab) => {
                self.selected = tab;
                self.status.clear();
            }
            Message::Loaded(success) => {
                self.status = if success {
                    String::new()
                } else {
                    "Connection unavailable. Try Reload.".into()
                };
            }
            Message::Reload => {
                if let Some(browser) = &self.browser {
                    self.status = "Reconnecting…".into();
                    let _ = browser.navigate(APP_URL);
                }
            }
            Message::OpenBrowser => open_https("https://busapp.benjs.uk/"),
        }
    }

    fn view(&self, _: &(), context: &mut ViewContext<Self>) -> View {
        context.window_title("Busmap");
        context.window_visuals(
            WindowVisuals::new()
                .client_size(1280.0, 820.0)
                .backdrop(SystemBackdrop::Mica),
        );

        let navigation = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .margin(8.0)
            .children((
                Button::new()
                    .content("Map")
                    .style(if self.selected == Tab::Map {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(context.message(Message::Navigate(Tab::Map))),
                Button::new()
                    .content("Plan")
                    .style(if self.selected == Tab::Plan {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(context.message(Message::Navigate(Tab::Plan))),
                Button::new()
                    .content("Saved")
                    .style(if self.selected == Tab::Saved {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(context.message(Message::Navigate(Tab::Saved))),
                Button::new()
                    .content("Settings")
                    .style(if self.selected == Tab::Settings {
                        ButtonStyle::Accent
                    } else {
                        ButtonStyle::Default
                    })
                    .on_click(context.message(Message::Navigate(Tab::Settings))),
                Button::new()
                    .content("Reload")
                    .on_click(context.message(Message::Reload)),
                Button::new()
                    .content("Open in browser")
                    .on_click(context.message(Message::OpenBrowser)),
            ));

        let controls = StackPanel::new()
            .grid_row(0)
            .children((navigation, self.status.clone()));
        let web = Grid::new()
            .grid_row(1)
            .children((webview_result(context.callback(
                |result: Result<WebView, IntegrationError>| {
                    Message::Ready(result.map_err(|error| format!("{error:?}")))
                },
            )),));
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((controls, web))
            .into()
    }
}

fn main() {
    // A portable folder may be read-only. Keep the browser profile in the user's local data.
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let folder = std::path::PathBuf::from(local)
            .join("Busmap")
            .join("WebView2");
        if fs::create_dir_all(&folder).is_ok() {
            // This runs before WinUI or WebView2 has started any threads.
            unsafe {
                env::set_var("WEBVIEW2_USER_DATA_FOLDER", folder);
            }
        }
    }
    App::run_component::<Busmap>(()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_busmap_is_trusted() {
        assert!(is_busmap(APP_URL));
        assert!(!is_busmap("https://busapp.benjs.uk.evil.example/"));
        assert!(!is_busmap("https://busapp.benjs.uk@evil.example/"));
        assert!(!is_busmap("http://busapp.benjs.uk/"));
        assert_eq!(Tab::from_message("busmap-tab:Plan"), Some(Tab::Plan));
        assert_eq!(Tab::from_message("busmap-tab:Nearby"), None);
    }
}
