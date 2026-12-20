#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Icon, Window, WindowId},
};
use windows::{
    core::{PCWSTR, w},
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
};
use wry::{
    WebContext, WebView, WebViewBuilder,
    http::Request,
    PermissionKind, PermissionResponse,
};

const APP_URL: &str = "https://busapp.benjs.uk/";

const DESKTOP_CHROME: &str = r#"(() => {
  if (location.hostname !== 'busapp.benjs.uk') return;
  const install = () => {
    if (!document.body || document.getElementById('busmap-desktop-chrome')) return;
    const style = document.createElement('style');
    style.textContent = `
      #busmap-desktop-chrome{position:fixed;z-index:2147483000;inset:0 0 auto;height:44px;display:flex;align-items:center;padding:0 8px 0 15px;gap:11px;background:#fff;border-bottom:1px solid #e4eaf0;color:#162f48;font:600 13px/1 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;user-select:none}
      #busmap-desktop-chrome .brand{display:flex;align-items:center;gap:9px;min-width:0;flex:1;height:100%;cursor:default}
      #busmap-desktop-chrome .mark{width:27px;height:27px;display:grid;place-items:center;border-radius:9px;background:#ef8057;color:white}
      #busmap-desktop-chrome .mark svg{width:17px;height:17px}
      #busmap-desktop-chrome .name{font-size:14px;font-weight:750;letter-spacing:-.2px}
      #busmap-desktop-chrome .context{margin-left:7px;color:#77889a;font-size:12px;font-weight:500}
      #busmap-desktop-chrome .live{width:7px;height:7px;margin-left:3px;border-radius:50%;background:#149979;box-shadow:0 0 0 3px #e0f3ed}
      #busmap-desktop-chrome .controls{height:100%;display:flex;align-items:center;gap:2px}
      #busmap-desktop-chrome button{width:42px;height:32px;padding:0;border:0;border-radius:9px;background:transparent;color:#62758a;display:grid;place-items:center;cursor:pointer}
      #busmap-desktop-chrome button:hover{background:#edf2f7;color:#142e46}
      #busmap-desktop-chrome button[data-command=close]:hover{background:#d93d3d;color:#fff}
      #busmap-desktop-chrome button svg{width:14px;height:14px;stroke:currentColor;stroke-width:1.6;fill:none;stroke-linecap:round;stroke-linejoin:round}
      #map{top:44px!important;height:calc(100dvh - 44px)!important}
      #panel{top:60px!important}
      #page{top:60px!important}
      #busmap-desktop-chrome~#app{padding-top:44px}
    `;
    document.head.append(style);
    const bar=document.createElement('div');
    bar.id='busmap-desktop-chrome';
    bar.innerHTML=`<div class="brand" data-drag><span class="mark"><svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M5 3h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2v2h-2v-2H7v2H5v-2a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Zm0 3v7h14V6H5Zm2 9a1.6 1.6 0 1 0 0 3.2A1.6 1.6 0 0 0 7 15Zm10 0a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2Z"/></svg></span><span class="name">Busmap</span><span class="context">Live bus tracker</span><span class="live" title="Live service"></span></div><div class="controls"><button type="button" data-command="minimize" aria-label="Minimise"><svg viewBox="0 0 16 16"><path d="M3 8h10"/></svg></button><button type="button" data-command="maximize" aria-label="Maximise or restore"><svg viewBox="0 0 16 16"><rect x="3" y="3" width="10" height="10" rx="1"/></svg></button><button type="button" data-command="close" aria-label="Close"><svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8"/></svg></button></div>`;
    document.body.append(bar);
    const command = name => window.ipc?.postMessage(name);
    bar.addEventListener('pointerdown', event => {
      if (event.button === 0 && event.target.closest('[data-drag]') && !event.target.closest('button')) command('drag');
    });
    bar.addEventListener('dblclick', event => {
      if (event.target.closest('[data-drag]')) command('maximize');
    });
    bar.querySelectorAll('[data-command]').forEach(button => button.addEventListener('click', () => command(button.dataset.command)));
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', install, {once:true}); else install();
})();"#;

#[derive(Clone, Copy)]
enum WindowAction {
    Drag,
    Minimize,
    ToggleMaximize,
    Close,
}

struct BusmapApp {
    window: Option<Arc<Window>>,
    webview: Option<WebView>,
    proxy: EventLoopProxy<WindowAction>,
}

impl BusmapApp {
    fn new(proxy: EventLoopProxy<WindowAction>) -> Self {
        Self { window: None, webview: None, proxy }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let icon = image::load_from_memory(include_bytes!("../../web/192.png"))
            .ok()
            .and_then(|image| {
                let image = image.into_rgba8();
                Icon::from_rgba(image.into_raw(), 192, 192).ok()
            });
        let attributes = Window::default_attributes()
            .with_title("Busmap")
            .with_inner_size(LogicalSize::new(1360.0, 900.0))
            .with_min_inner_size(LogicalSize::new(720.0, 560.0))
            .with_resizable(true)
            .with_decorations(false)
            .with_window_icon(icon);
        let window = Arc::new(event_loop.create_window(attributes).map_err(|error| error.to_string())?);
        let proxy = self.proxy.clone();
        let user_data = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Busmap")
            .join("WebView2");
        std::fs::create_dir_all(&user_data).map_err(|error| format!("Could not create Busmap's local profile: {error}"))?;
        // The profile lives for the process lifetime and keeps web app settings between launches.
        let context = Box::leak(Box::new(WebContext::new(Some(user_data))));
        let builder = WebViewBuilder::new_with_web_context(context)
            .with_url(APP_URL)
            .with_initialization_script(DESKTOP_CHROME)
            .with_ipc_handler(move |request: Request<String>| {
                let action = match request.body().as_str() {
                    "drag" => Some(WindowAction::Drag),
                    "minimize" => Some(WindowAction::Minimize),
                    "maximize" => Some(WindowAction::ToggleMaximize),
                    "close" => Some(WindowAction::Close),
                    _ => None,
                };
                if let Some(action) = action {
                    let _ = proxy.send_event(action);
                }
            })
            .with_permission_handler(|kind| match kind {
                PermissionKind::Geolocation => PermissionResponse::Allow,
                _ => PermissionResponse::Default,
            })
            .with_background_color((244, 247, 250, 255))
            .with_hotkeys_zoom(false);
        let webview = builder.build(&window).map_err(|error| format!("Busmap could not start its embedded browser.\n\nInstall or update the Microsoft Edge WebView2 Runtime, then open Busmap again.\n\n{error}"))?;
        self.window = Some(window);
        self.webview = Some(webview);
        Ok(())
    }
}

impl ApplicationHandler<WindowAction> for BusmapApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(error) = self.create_window(event_loop) {
                let message: Vec<u16> = error.encode_utf16().chain(Some(0)).collect();
                unsafe { MessageBoxW(None, PCWSTR(message.as_ptr()), w!("Busmap"), MB_OK | MB_ICONERROR); }
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: WindowAction) {
        let Some(window) = self.window.as_ref() else { return; };
        match event {
            WindowAction::Drag => { let _ = window.drag_window(); }
            WindowAction::Minimize => window.set_minimized(true),
            WindowAction::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowAction::Close => event_loop.exit(),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<WindowAction>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let mut app = BusmapApp::new(proxy);
    event_loop.run_app(&mut app)?;
    Ok(())
}
