# Busmap for Windows

Extract the entire Busmap-0.1.0-Windows-x64.zip to a directory owned by your user, then double-click Busmap.exe. Keep the included runtime files beside the executable. No administrator installation is required. Windows 10/11 x64 and Microsoft Edge WebView2 Runtime are required. Windows 11 includes WebView2. On a machine missing it, install the Evergreen WebView2 Runtime per-user from https://developer.microsoft.com/en-us/microsoft-edge/webview2/.

The Rust app uses native WinUI 3 controls and the Windows App SDK runtime bundled in the portable folder. The map, live tracking, planner and saved places are served by https://busapp.benjs.uk/ in a WebView2 control. They use the shared Rust WebAssembly model and update when the hosted app is deployed. Settings and saved places use the per-user browser profile at %LOCALAPPDATA%\Busmap\WebView2.

The executable is unsigned. Windows may display a SmartScreen warning. Managed computers may restrict unsigned programs or WebView2 access through their own administrator policies.

## Build from source

On Windows with Rust stable, Visual Studio Build Tools (MSVC, Windows SDK) and network access:

    cargo build --release --manifest-path windows/Cargo.toml

The build script stages a private Windows App Runtime in windows/target/release. Distribute the runtime DLLs and runtime directories together with Busmap.exe. GitHub Actions packages the complete portable folder. Version releases use SemVer (vMAJOR.MINOR.PATCH). The Windows and shared Rust Cargo manifests must use the same version.
