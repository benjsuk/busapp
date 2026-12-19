# Busmap release audit

## Shared Rust performance

Synthetic benchmark comparing the v0.1.0 and optimised models, in the same local Node WebAssembly runtime. Each input included 300 timetable events (50 stops for the board, and 150 origin and destination calls plus 300 central interchange calls for the planner). Outputs were compared for equality before timing.

| Model | Baseline | Optimised | Improvement |
|---|---:|---:|---:|
| Stop board parsing | 33.63 ms | 8.83 ms | 3.81× |
| Transfer planning | 46.69 ms | 4.43 ms | 10.53× |

These are synthetic processing timings, not measured end-to-end network latency. The parser now indexes stops, events and trip calls once. The planner limits transfer candidates by departure time and only formats the itineraries shown to the user.

## Application efficiencies

- Web: load Leaflet only for fallback maps, fetch the panel and Rust WASM in parallel, reuse the encoded journey calculation for unchanged inputs, revalidate static assets using ETags, correct stale-vehicle cache handling, and retain mobile and desktop-specific map interactions.
- iOS: poll buses every 15 seconds and stops every 30 seconds independently, avoid unnecessary JSON serialisation, cache twelve route geometries, discard outdated route calculations, cap retained markers, avoid unchanged annotation styles and enforce network timeouts.
- Windows: the v0.2.0 replacement uses egui/wgpu and a directly linked shared Rust core. GPU tile textures are loaded only as needed for the visible viewport, concurrent tile requests are limited, and the app requests background repaints at a low rate while idle. Bus positions are maintained in a bounded cache. Google Places and tile requests use a rate-limited Worker without embedding credentials. OpenStreetMap fallback uses a local disk cache and conditional requests.

## Verification

Rust and WebAssembly tests cover live feeds, route joins, bearings, cache retention, map adapters, timetables, walking routes and UK departure-time validation. The deployed web planner was visually checked on a desktop viewport, including fastest walking results and map controls alongside the sidebar. Previous live mobile checks include the departure picker and address selection.

GitHub Actions builds the Windows executable and portable release, and builds the iPhone device and simulator targets separately. Unsigned iPhone device builds do not establish physical-device behaviour. Simulator and Windows smoke-test outcomes are recorded in Actions.

## Web and iOS stability and polish

- Shared scheduled previews use timetable calls when typical geometry is missing or unsuitable, and route progress accepts either numeric or string telemetry coordinates.
- Web marker styling skips unchanged updates, departure rows retain stable identity, route downloads have a timeout, and address suggestions fall back to the rate-limited Places endpoint if the browser SDK is unavailable.
- iOS has a compact native map toolbar with a manual location button, retained scheduled departures with automatic live matching, a back-to-departures action, and coloured completed and upcoming route segments. Timetable data is included in live journey estimates, older vehicle reports are discarded, and polling pauses while the app is inactive.

Previous iOS device and simulator builds passed; the updated device and simulator checks run on GitHub Actions. The iOS device build is unsigned.
- Web retained stop and vehicle data stays in memory while off-screen marker elements are culled with a viewport margin. Cached stops reappear immediately when panning back, and persistent coordinate storage is only rewritten when coordinates or retained entries change.
- Live PWA interaction checks passed on desktop and mobile, including card expansion, collapse, map interaction, saved settings, journey planning and a Google Places lookup through the REST fallback.

## Ember integration

Ember publishes a public GTFS schedule and GTFS-Realtime feed. A daily GitHub Actions job indexes the official static archive into geographic stop cells, service calendars, trip calls and route shapes. The gateway retrieves only the relevant cells and joins live vehicle reports to running trip IDs and predictions. Both native iOS and the PWA consume the merged Stagecoach and Ember feed, including full route geometry and stop-level schedule times. The Rust planner searches regional interchanges and can find a three-bus itinerary when direct and single-transfer options are unavailable.

The deployed gateway check found 48 Ember departures near Inverness Union Street across seven routes and three live Ember vehicles near Inverness. Route geometry retrieval passed, as did desktop and mobile browser checks. The Google Maps JavaScript SDK reported an exhausted daily Maps Demo Key quota on one browser session. The app uses its fallback map when Google rejects the request. A regular Maps JavaScript key with available quota or a billing upgrade is required for uninterrupted Google Maps.
