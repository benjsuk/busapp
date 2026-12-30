# Busmap — guide for coding agents

This file is the starting point for an AI working in this repository. Read it before editing. Follow the user's latest instructions when they override this guide, and update this file when the architecture or operating workflow changes.

## Purpose and owner expectations

Busmap is an Inverness-first bus tracker and journey planner. Production is **https://busapp.benjs.uk**, repository **benjsuk/busapp**, public brand **BenJS.uk**, support/privacy **dev@benjs.uk**. It combines Stagecoach, Ember and Highland Council services. UK App Store availability does not mean nationwide transport coverage.

- Keep iOS and the web PWA in sync for features, fixes and visual style. Windows normally inherits the hosted interface too.
- Put reusable feed, timetable, planning, ETA, progress and validation behaviour in **Rust**. Keep browser/native bridge and presentation code in their respective clients.
- Premium UX is a requirement: stable cards, smooth updates, restrained information, deliberate padding, consistent icons/colours, accessible controls and responsive maps. Do not sacrifice usability for a simplistic stability workaround.
- Complete and verify the requested work. User-visible changes are normally expected to be **deployed**, using the existing script, with a version increment. Documentation-only changes do not need an application release.
- Preserve known working behaviour and user edits. Inspect `git status` and the relevant diff first. Do not reset, overwrite or include unrelated changes. macOS metadata such as `.DS_Store`/`._*` may be present; it is not application source.
- Prefer concrete results over repeated permission questions or deployment narration. Do not start unrelated infrastructure migrations, redesigns or broad refactors.
- Marketing/store-preview images are currently deprioritised; work on them only when requested. Never present browser previews, demo data or partial test captures as verified native/device behaviour.

## Start here on every task

1. Read this file; inspect `git status --short`, `git diff`, `git log -5 --oneline` and relevant source.
2. Read the version from `Cargo.toml`, native version/build from `ios/project.yml`, and the live backend version from `/api/version` if production state matters. Do not infer current versions from old release directories.
3. Identify all affected clients and the shared Rust contract before changing behaviour.
4. Implement a focused change, run the applicable checks below, and inspect real interactions when needed.
5. For a functional release, bump once, deploy through the script, verify production and back up the source. Report exactly which checks passed and which native checks remain pending.

`README.md`, `AUDIT.md` and `release/<version>/` contain useful material, but some describe **older architectures or old verification results**. Source, current workflows and observed runtime behaviour take precedence. Do not copy historical success claims into a new release report.

## Current client architecture — important

### Web PWA

Vanilla HTML/CSS/JavaScript calls the Rust core compiled to WASM. There is no root npm application build or frontend framework. Google Maps JavaScript is the primary map, with custom markers and route overlays. Leaflet/OpenStreetMap is an intentional failure fallback, not the default.

### iOS

The **current default** app is a native host for the hosted web interface:

- Rust/Objective-C lifecycle entry in `src/ios.rs` and `ios/entry.S`.
- `ios/GO/WebShell.swift`: WKWebView, trusted-origin bridge, native location, share sheet and installed app metadata.
- `ios/GO/GOBridge.swift`: native GO, background location and notifications.
- `ios/GO/GOAttributes.swift` and `ios/GOActivity/`: ActivityKit/WidgetKit Live Activities.

The optional **`--native-ui`** path retains the Rust/UIKit/MapKit client (`src/ios/app.rs`, `ios/GO/MapMarkers.swift`, `ios/GO/NativeCards.swift`). Preserve MapKit and native functionality in that path. The default web-shell experiment was an explicit owner choice; do not silently switch it back or delete the native path. The shell deliberately reuses the web map/UI. This distinction explains why older README sections refer to an entirely native MapKit interface.

New shells expose `window.busmapNativeEdgeToEdge=true` and pin WKWebView to the full root view. Only this capability enables the hosted top status-bar blur and map under translucent navigation; older safe-area-constrained shells retain their layout. On non-map pages the sticky header owns the top safe-area padding: keep `#page` top padding and `.pagehead` sticky offset at zero, so the inset is counted once and the header stays in normal flow above the content. Keep controls within CSS safe-area insets, preserve visible provider attribution, and retain the reduced-transparency fallback. On compact edge-to-edge iOS, `setupNativeMapOverlap` measures the active GO/shared sheet and keeps 24 px of map behind its top edge, including safe-area padding and automatic sheet heights. Resize updates settle before changing map geometry; closing the sheet restores the full map. Floating bus-detail cards retain the full map underneath, including their side margins and gap above navigation. Set `BUSMAP_NATIVE_EDGE=1` for the GO-sheet and shared-journey browser checks to exercise the native overlap. Changing the native constraints requires a rebuilt iOS app.

The iOS shell supports Scottish Gaelic (`gd`) through the system's preferred app language. Native strings are in `ios/Localization/gd.lproj`; the shell enables the hosted `web/gaelic.js` catalogue only when its bundle selects Gaelic. Keep translated labels separate from navigation IDs, timetable keys and stored values. The standalone PWA and Windows shell use English.

Keep native bridge changes backward compatible with older installed shells. A hosted update cannot change a compiled Swift bridge, Live Activity extension or bundle metadata; those need a new iOS build. Use capability checks and a usable fallback rather than assuming a new native handler exists.

The web shell enables the UIKit tab bar by default. The hosted page replaces its compact web tabs only when the shell exposes the `busmapTabs` bridge. The web app still owns navigation and reports the selected tab and availability to the shell. The 72-point tab area plus the bottom safe inset matches the existing web layout reservation. Keep map attribution above this area and retain the existing GO and shared sheet layout. Verify layout on both Liquid Glass and earlier iOS versions.

### Windows

`windows/src/main.rs` is the active Rust **WebView2/wry** shell around the live app, with native title-bar/window controls and per-user storage. It is a portable executable requiring no administrator privileges. Older GPU/tile code and audit descriptions are not the current entry point. Do not restore WinUI or egui/wgpu architecture unless requested. Preserve web/desktop map interaction and title-bar behaviour.

## Source map

| Area | Main files | Responsibility |
| --- | --- | --- |
| Shared model/API | `src/lib.rs` | JSON `kind`/`data` operations; native and WASM dispatch |
| Feed/boards | `src/feed.rs`, `src/board.rs` | Provider normalisation, service/trip joins, freshness and late departures |
| Journey geometry | `src/journey.rs` | Published tracks, stop times, snapping, delays and scheduled previews |
| Planning | `src/planner.rs`, `src/address.rs` | Walking/bus connections, arrive-by, London time, search helpers |
| GO | `src/guide.rs` | Matching the bus, progress, arrival including walking, missed connections |
| Shared links | `src/shared.rs`, `docs/shared-journeys.md` | Validated itinerary snapshots, expected position and refreshing ETA |
| Appearance/selection | `src/appearance.rs`, `src/cluster.rs`, `src/direction.rs` | Operator colours, visible overlap groups, headings |
| Web bootstrap | `web/boot.js`, `web/planner-worker.js` | WASM loading/model calls; planning/sorting off the UI thread |
| App interface | `web/app.js`, `web/app.css`, `web/access.css` | Plan/Saved/Settings/GO/shared observer, layout and accessibility |
| Map/cache/gestures | `web/map.js`, `web/google.js`, `web/cache.js`, `web/gestures.js`, `web/sheet.js` | Provider adapter, retained data, overlays and card/map interactions |
| Public gateway | `worker.mjs`, `wrangler.jsonc` | Provider APIs, routing and packed assets |
| Fallback/router | `server/`, `wrangler-router.jsonc` | Carbon adapter and HTTP-5xx-only failover |
| Build/release | `pack.mjs`, `scripts/deploy-web.sh`, `scripts/bump-version.py` | Asset generation, shared versioning and publication |
| Provider indexes | `scripts/*-index.py`, `.github/workflows/*-index.yml` | Public timetable/geometry data branches |
| Checks | `test.mjs`, `checks/`, `ios/Tests/`, `.github/workflows/checks.yml` | Rust/WASM/gateway and platform verification |

The Rust JSON interface is `{"kind":"operation","data":...}`. `model_value` is the shared dispatcher. The browser uses the WASM memory/input/process/output ABI in `web/boot.js`. Contract changes may also affect the planner worker, iOS GO bridge and Live Activity content state.

## Setup and local checks

Use stable Rust, Node **24+**, Python **3.11+**, a working host C linker and Wrangler for this existing configured Worker. Basic Rust/web checks use Node built-ins; there is no root `npm install` requirement. Python timetable tools mostly use the standard library; Highland coordinate conversion additionally uses `pyproj`.

From the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked --lib
cargo check --locked --features ios-check
cargo build --locked --release --lib --target wasm32-unknown-unknown
node pack.mjs
node test.mjs
```

**Order matters:** `test.mjs` imports the packed Worker/WASM. Rebuild WASM and run `pack.mjs` after Rust/web changes, otherwise tests can run against stale generated assets. `assets.mjs` and `target/` are generated/ignored; do not hand-edit or commit them. `pack.mjs` also exports the backend version used by `/api/version`.

On Ubuntu, a missing `cc` is a host-toolchain problem. Install/use the appropriate C build tools. This workspace may already have an ignored executable `.linker`; when it exists, the local workaround is:

```sh
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/.linker"
```

Do not assume that file exists in a fresh checkout or commit it. The deploy script handles this existing workaround automatically.

For targeted browser coverage, install Playwright/Chromium in a temporary or ignored tooling directory, then run:

```sh
BUSMAP_PLAYWRIGHT_MODULE=/absolute/path/to/playwright/index.mjs node scripts/check-shared-journey.mjs
```

That script uses controlled feed fixtures for desktop/mobile link round-trips, changing ETA, GPS independence, GO sharing and separate version labels. Browser emulation is not an iPhone device test. Real provider checks in `checks/` require network/data availability; do not treat them as deterministic unit tests or run heavy indexing/discovery as routine validation.

Run checks appropriate to the change. Documentation-only changes need link/path/diff validation, not an application rebuild. Do not add tests that merely repeat a trivial implementation.

## iOS build and release

On an **Apple-silicon Mac** with Xcode, XcodeGen and Rust:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd ios
xcodegen generate
open Busmap.xcodeproj
```

`ios/project.yml` is the project source of truth; regenerate instead of editing the generated project. Its build phase compiles/copies the correct Rust static library for device or simulator.

- App ID: `uk.benjs.busapp`; extension: `uk.benjs.busapp.goactivity`.
- Select the same developer team and automatic signing for both targets.
- Keep app/extension marketing versions and build numbers aligned. Preserve extension `CFBundleDisplayName`, privacy manifests, scene lifecycle, background-location configuration and `NSSupportsLiveActivities`.
- Product intent is iPhone-only and UK-only App Store availability. Country availability and Mac/Vision storefront options are App Store Connect settings, not something a source edit proves. An iPhone-only target can still have iPad compatibility behaviour.
- **App version/build** comes from the installed bundle; **Server version** comes from an uncached `/api/version` request. Do not substitute the WASM/interface version for an unknown installed iOS version. Old shells need rebuilding to expose their bundle metadata.
- Keep GO/Live Activity models in sync across Rust, the Swift bridge and widget. Test locked-screen updates, background location, notifications, loss of connectivity, denied permission and End GO on a physical phone.
- Signing, upload, TestFlight, App Review and public App Store release are separate actions. Do not claim any happened because an unsigned build or CI job passed. Do not submit/release through the owner's Apple account without authorisation for that action.

Report validation precisely: **host Rust type-check**, **unsigned device build**, **simulator launch/UI test**, **signed physical-device test**, and **App Store/TestFlight upload** are different evidence. A queued, failed or timed-out CI job is not a pass. A screenshot captured before a later test failure does not establish a passing UI test.

The screenshot tooling exists (`scripts/capture-ios-app-store.sh`, `scripts/render-store-previews.mjs`) but is not routine release work unless requested. Review capture provenance, current Apple slot dimensions and opacity before store use. Contact sheets are previews, not upload screenshots. Historical `release/<version>/` packs must be checked against the version actually being archived.

## Windows build and publication

On Windows with stable Rust satisfying `windows/Cargo.toml`'s `rust-version`, Microsoft C++ Build Tools and WebView2:

```sh
cargo build --locked --release --manifest-path windows/Cargo.toml
cargo test --locked --release --manifest-path windows/Cargo.toml
```

The binary is `windows/target/release/Busmap.exe`. `.github/workflows/windows.yml` builds, tests, smoke-launches and packages it, checks that Windows/core SemVer match, and publishes versioned portable EXE/ZIP assets on `main`. A Windows process surviving startup does not prove the map or all UI flows work. Do not assume a Linux host check validates Windows APIs/runtime. See `windows/README.md`; no administrator-only installer or embedded provider credentials should be introduced.

## Web publication and versioning

Use standard SemVer and the existing script; avoid manually repeating deployment commands or bumping each client independently.

**Version hold:** Keep all marketing/package versions at **1.9.0** until the owner explicitly resumes version bumps. Deploy via `scripts/deploy-web.sh` without a bump flag. An additional App Store upload under 1.9.0 can use a new native build number for both the app and extension if Apple requires one.

Busmap Supporter is iOS-only and uses StoreKit 2 verified entitlements. The default hosted shell exposes its native purchase sheet through `busmapSupporter`; browsers and older shells lack this handler. Product IDs and sandbox/review setup are in [the iOS subscription guide](docs/ios-supporter.md).

```sh
scripts/deploy-web.sh --bump        # patch fix
scripts/deploy-web.sh --bump-minor  # new feature
```

`--bump-major` exists for a deliberate breaking release. `scripts/bump-version.py` updates root Cargo version/lock, iOS app and extension versions/builds, service-worker cache version and Windows package/lock. If already bumped for this release, run `scripts/deploy-web.sh` **without another bump**.

The deploy script builds WASM, packs assets, syncs/checks Carbon when configured, then deploys `benjsuk-busapp` to the existing custom domain. Preserve secrets, bindings and the deployment topology. Wrangler may already be logged in on this machine. Do not migrate CLIs/platforms or create another Worker/domain just because a CLI banner suggests it.

After publication:

1. Check `https://busapp.benjs.uk/api/version` and relevant deployed asset/behaviour, not just HTTP 200 on the home page.
2. Exercise the changed feature with current data where feasible. Useful public locations: Falcon Square, Inverness bus station, Raigmore Hospital, Union Street and Milton of Leys.
3. Check desktop and touch/mobile layouts; inspect browser errors and loading/recovery paths. Test unavailable live data against timetable fallback.
4. Commit/back up the intended source and version files. Keep unrelated user edits out of the commit.
5. Report the deployed version and any pending native rebuild/device verification honestly.

Pushing a `Cargo.toml` change to `main` can also trigger `.github/workflows/deploy-web.yml` when the repository has its Cloudflare secret. A successful workflow can merely have skipped publication when the secret is absent: inspect its steps and the live site. CI without Carbon's local config skips fallback sync; pull and run `scripts/sync-fallback.sh` on Carbon when necessary. See `server/README.md`.

Normal Git push may lack credentials in this environment even while a connected GitHub tool works. Use the available authenticated connector if needed; inspect the remote head and use an expected-head/fast-forward update. Never force-push over remote work or print credentials. Do not discard local edits to reconcile connector-generated commits.

## Production infrastructure and secrets

- Primary: Cloudflare Worker `benjsuk-busapp`, `wrangler.jsonc`, custom domain `busapp.benjs.uk`.
- Router: `busmap-failover`, `server/router.mjs`, `wrangler-router.jsonc`, route `busapp.benjs.uk/*` in front of the primary Custom Domain Worker.
- Standby: **Carbon**, `https://bus-fallback.benjs.uk`, tunnel to `127.0.0.1:18762`, user service `busmap-fallback.service`.
- **Only a returned GET HTTP 500–599** causes one retry to Carbon. Do not fail over on 4xx, POSTs or thrown transport errors; do not add routine balancing, sticky failover or health polling.
- A failed fallback returns the original primary error. Keep the internal bearer token server-side and strip it before application handling. This does not protect against every Cloudflare or home-network outage.
- Kingfisher is not in this production path. Do not move traffic there or load-test it as an incidental part of another task.

Carbon's configuration is `~/.config/busmap-fallback/env.json`; immutable releases/current link are under `~/.local/share/busmap-fallback/`. The user service is bounded to 256 MB, one CPU, eight concurrent requests and an 8 MB/32-entry response cache. `scripts/sync-fallback.sh` health-checks a new snapshot and restores the previous snapshot if unhealthy, preventing primary deployment. Do not casually lift these limits.

Useful operational commands:

```sh
systemctl --user status busmap-fallback.service
journalctl --user -u busmap-fallback.service
node checks/failover.mjs
```

Router changes deploy **separately**, only when needed: `wrangler deploy --config wrangler-router.jsonc`. Do not remove the primary Custom Domain or change DNS to repair an application bug. Use the existing one-level fallback hostname, not a new nested subdomain. See `server/README.md` for authenticated health checks and the targeted router-bypass procedure.

Secret names, never values:

- `SC_KEY`: Stagecoach gateway credential, server-only.
- `GAPI`: Google browser SDK key; exposed intentionally through the SDK route, with appropriate API/referrer restrictions.
- `PLACES_SERVER_KEY`: optional restricted server-side Google key for desktop endpoints.
- `FALLBACK_TOKEN`: internal router/Carbon authentication.
- `CLOUDFLARE_API_TOKEN`: optional deployment/Actions token.
- Preserve `DESKTOP_LIMITER` and other existing Worker bindings.

Keep Carbon's configuration mode 600. Never commit or print `.env` contents, tokens, Apple signing material, SSH keys/passphrases or Carbon's configuration. The owner may have commented out old `.env` keys; do not select the first matching line or trust an old exported value blindly. Inspect active configuration safely without disclosing values. The existing deployment path preserves remote secrets. Do not embed server credentials in clients or shared links.

## Provider data and correctness invariants

- Stagecoach's live API is not a public, documented integration to reinvent by guessing. Use the existing gateway and the original `benjsuk/staged` reference where relevant.
- Match buses by **service and trip**, with freshness and journey-date checks. A daily reused trip ID must not turn yesterday's link into today's journey.
- Keep a late departure visible while fresh evidence says the bus has not passed it. Do not filter solely on the scheduled clock time.
- Prefer usable live predictions/position-based estimates; fall back to **labelled scheduled** times/routes when unavailable. Do not leave ETA as an unexplained dash or claim a calculated position is live telemetry.
- Scheduled previews must use the right route, departure stop/time/direction and full stop sequence. Never cache a guessed/wrong route as authoritative, draw a misleading straight line between stops, or turn repeated nearby-board calls into repeated timeline stops.
- Preserve recovery from the scheduled-selection `p.rows` bug: planned selections need not contain live-bus rows; async route failures must end the loading state and preserve useful existing content.
- Stagecoach and Highland indexes refresh on the **1st and 15th** into `stagecoach-data` and `highland-data`. Ember GTFS refreshes daily into `ember-data`; its live feed is joined by the gateway. Inspect index scripts/workflows before changing these schemas or running publication jobs.
- Stop locations are independent of departure boards. The Stagecoach index also emits `stops.json` (`stop id → [name, lat, lng]`), which the gateway merges into `/api/stops` within the walk radius, so a stop stays visible when it has no departures inside the 8-hour board window. Do not source Stagecoach stop coordinates back from `stop-event-query` results alone.
- Highland Council has timetable-derived vehicle positions, not a claimed live feed. Preserve coordinate conversion/matched-stop handling, especially Milton of Leys and Falcon Square. Label estimates, retain their distinctive marker styling and use published road-following route geometry.
- Scottish Citylink is an Inverness–Edinburgh pilot using a cached, bounded snapshot of the public coach tracker. The tracker supplies a rolling service window. Use fresh vehicle coordinates when present and label time-based estimates separately. Its stop coordinates do not establish road geometry, so Citylink previews show the stop sequence without a guessed route line.
- The Bus Times adapter covers First Aberdeen (FABD), First Greater Glasgow (FGLA), Lothian Buses (LOTH), and FlixBus (FLIX) within the configured Scottish coverage areas. Only fresh operator-matched telemetry is shown. Nearby boards use a bounded set of stops, and route previews use trip geometry only when the upstream provides complete tracks.
- Ember early/late timestamps need service-day normalisation; keep the existing correction for approximately one-day offsets. A bus that has passed a stop must advance to its next stop.
- For Bus Times legs, the planner can supplement nearby boards through the bounded `/api/planning-calls` lookup for exact trip calls. Preserve boarding and alighting restrictions and existing live predictions when merging those calls. Journey searches allow up to 2 km walking at each endpoint (`planningLimits` / `MAX_ACCESS_WALK_METRES`, `/api/stops?...&at=...&walk=2000`); ordinary nearby boards and interchange discovery retain 670 m. Keep expanded searches in separate gateway cache entries and apply provider bounds consistently. Rust applies the selected sort before deduplication/result limits; Least walking ranks bus itineraries by access, transfer and final walking, followed by the walk-only option.
- All user-facing times use **Europe/London**, including BST, midnight, future departure and arrive-by searches. The planner currently permits 28 days ahead and multiple buses/operators; maintain walking, transfer margins and fastest-walk results.

## UX, performance and privacy invariants

- Retain Google Maps as primary web map. Calm keeps buildings/detail but hides business/place markers; it is not a blank/minimal map. Maintain an honest usable fallback when the SDK is unavailable.
- Preserve shared colours in `src/appearance.rs`: local numbered Stagecoach amber `#ffae00`, express/letter-led red, Ember turquoise-green `#007f78`. Highland Council markers are white/black; council route/timeline ink is black. Scope outlines so they do not accidentally alter red services.
- Panning must not throw away retained buses/stops. Grey stale buses, keep bounded local stop coordinates and cull off-screen DOM/markers separately. The web visible-stop cap is 140. Bus markers are capped at 50 on compact maps and 80 on wider maps, keeping selected, followed and GO buses ahead of ordinary markers. Unselected markers shrink below zoom 14. The persistent stop-coordinate cap is 3,000. Check source before changing cache limits.
- Route previews hide irrelevant map content. Keep route identity stable during refresh; avoid flashing paths, collapsing cards, lost scroll position and unwanted zoom-to-entire-route on bus selection.
- Enlarge mobile hit areas without making non-overlapping artwork become a cluster. Only visually overlapping markers belong in the chooser. Selecting something else closes the chooser. Wheel zoom over icons must reach the map.
- Preserve desktop map interaction alongside sidebars, app-style touch handling, swipeable card expansion, map pinch and double-tap-drag zoom. Do not introduce document dragging/zoom regressions.
- Target accessible touch/keyboard/VoiceOver interaction, visible focus, contrast, reduced motion and safe-area layouts. Do not claim standards conformance from a screenshot or host test alone.
- The minimised personal GO sheet locks scrolling and expands with an upward swipe anywhere, including over buttons without triggering their action. Expanded content scrolls normally; its heading/handle can collapse it. The `guideTimeline` Rust operation clips published stop sequences for every bus leg and marks passed/next stops. Preserve keyed DOM rows and scroll position during updates; request route data with bounded concurrency and reuse parsed routes. Browser check: `BUSMAP_PLAYWRIGHT_MODULE=/path/to/playwright/index.mjs node scripts/check-go-sheet.mjs`.
- GO waiting ETA must target the boarding stop (`step.point`), never `arrivalPoint` (the alighting stop). Prefer route/position predictions, then fresh reported delay, then labelled scheduled time. `boardingEtaMinutes`/`boardingArrivalAt` drive the explicit waiting message, including when GPS detects arrival during the walk step.
- GO status exposes `leaveInMinutes` for the pre-departure Live Activity countdown and `waitingAtStop` for the approaching-bus camera. Keep the optional Swift content-state field and bridge in sync; widget changes require an installed iOS rebuild. Waiting follows raw telemetry, including the pre-boarding route; riding keeps route snapping. Late walking-geometry responses must not override bus focus.
- GO uses the actual selected bus, fresh telemetry and available device location; progress/ETA includes remaining walking. End GO must stop its native activity/tracking and clear the route and enlarged-bus state.
- New shared links use `#journey=<UUID>` with immutable itinerary snapshots in the `SHARED_JOURNEYS` D1 binding (`migrations/`, 90-day availability, bounded expiry cleanup on creation). Preserve legacy base64url links. Apply migrations before a fresh deployment. Carbon has no D1 binding, so short-link resolution requires the primary/database; do not change the GET-5xx-only failover policy to disguise that limitation. API checks: `node checks/share-links.mjs`.
- Shared journey links are **read-only expected progress**, not a sender GPS broadcast. Keep their bounded/versioned Rust validation, exact itinerary/date, public-bus matching, source labels, route-based position, final walking ETA and missed-transfer warnings. Do not start personal GO or request a receiver GPS watch merely to view a link. Preserve links across compatible updates. See `docs/shared-journeys.md`.
- Keep expensive planning/sorting in the planner worker. Bound caches and request concurrency, reuse parsed route data, pause hidden-view work and avoid rebuilding whole cards/markers on each tick. Do not increase provider polling without a reason; feed freshness is not the same as request frequency.
- `?demo` is opt-in normal app behaviour with explicitly simulated bus/times. Do not pollute real provider data/persistent caches or claim demo output proves live service behaviour.
- Saved places/settings are local. Shared links expose their itinerary to anyone holding the link. Keep public support/privacy pages and in-app links current; do not assert “Data Not Collected” or provider permissions without checking actual handling.

## Handover standard

Leave the requested result usable and reviewable. Summarise what changed, why, deployed/source versions, meaningful checks and material limits. Distinguish source committed, web deployed, native built and App Store released. State concrete failures/queued CI rather than hiding them behind “all tests passed”. Update this guide when future changes make any of these instructions inaccurate.
