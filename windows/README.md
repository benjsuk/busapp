# Busmap for Windows

Busmap for Windows is a Rust desktop shell around the live Busmap web app. It opens directly into the full app, with a compact custom title bar, native minimise/maximise/close controls, window dragging, and persistent app storage. Web changes appear in the Windows app without waiting for an executable update.

Download `Busmap-<version>-Windows-x64.exe` from the GitHub release and run it directly. The ZIP contains the same portable executable and this README. No installer or administrator rights are needed. Windows 11 includes the WebView2 Runtime. If the app reports that the runtime is missing on Windows 10, install Microsoft's [Evergreen WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

Settings and saved places use a per-user WebView2 profile under `%LOCALAPPDATA%\Busmap\WebView2`. Location access is provided by WebView2 and Windows privacy settings. The app requires an internet connection and uses the existing Busmap web and Cloudflare APIs.

## Build from source

On Windows with stable Rust and the Microsoft C++ Build Tools:

```powershell
cargo build --release --manifest-path windows/Cargo.toml
```

GitHub Actions builds and publishes the portable executable and ZIP with standard SemVer tags.
