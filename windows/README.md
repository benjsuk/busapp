# Busmap for Windows

Download Busmap-0.2.0-Windows-x64.exe from the GitHub release and run it directly. The ZIP includes the same executable and this README. Windows 10/11 x64 with a compatible graphics driver is required. No installer, WebView2, WinUI runtime or administrator rights are needed.

Busmap is a native Rust application. egui handles controls and wgpu renders the map and UI. The executable fetches map tiles, bus positions, stop departures, routes and timetable data through Rust HTTP clients and shares the Rust core with iOS and WebAssembly. The Cloudflare gateway keeps the Google and Stagecoach API keys out of the executable. Settings and saved places are stored at %LOCALAPPDATA%\Busmap. Location relies on Windows location permissions. Google Maps raster tiles and Places are provided by the Google APIs through the rate-limited gateway. OpenStreetMap is available when Google tiles cannot be loaded.

The executable is unsigned; your Windows security settings may display a SmartScreen prompt. Managed computers can restrict applications through administrator policy.

## Build from source

On Windows with stable Rust, MSVC Build Tools and Windows SDK:

    cargo build --release --manifest-path windows/Cargo.toml

GitHub Actions builds and releases a portable executable and ZIP using SemVer (vMAJOR.MINOR.PATCH).
