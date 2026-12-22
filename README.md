# Busmap

Inverness-first Stagecoach tracker deployed at https://busapp.benjs.uk. The map opens at Falcon Square. The map requests location on launch and the crosshair recentres it on request. In Safari choose Share → Add to Home Screen to install the PWA.

## Design and data

The native iPhone client uses Rust and Apple MapKit through the arm64 Objective-C runtime. The web client calls the shared Rust parser and journey calculations as WebAssembly; journey searches and sorting run in a dedicated worker so they do not occupy the interface thread. The web map uses the Google Maps JavaScript API with custom OverlayView markers and native polylines. Leaflet loads only for the OpenStreetMap fallback if the SDK cannot load. Windows hosts the same web app in a Rust WebView2 desktop shell with a custom draggable title bar and native window controls. The service worker bypasses Google resources.

The gateway uses the endpoints in [staged](https://github.com/benjsuk/staged/blob/main/src/App.tsx). It requests stop events within 670 m of the centre and vehicles within 20 km. A wider area can contain services outside the visible map. Live stop requests include up to 300 events starting 45 minutes in the past. Overdue calls are shown when a fresh vehicle report indicates that the bus has not passed the stop or a later prediction is still pending. Reports older than 90 seconds cannot keep expired calls on the board. Stop labels join the two TIS collections. Vehicle positions refresh every 15 seconds while visible. Live trip matching requires both service ID and trip ID.

Selecting a departure opens its vehicle or a route preview. A typical service pattern can differ from the actual trip. Scheduled Stagecoach routes use the operator’s published TransXChange tracks, indexed by line and matched to the departure stop, UK time, and direction. The shared shapes are refreshed on the 1st and 15th of each month. If no shape matches, the clients display available stops without drawing a misleading straight line. Route geometry is not GPS history. Passed stops are inferred from the reported next stop. The route is drawn without fitting its bounds. Times use Europe/London.

Stagecoach often omits predicted arrivals. A lower bound on current lateness uses the last vehicle observation minus scheduled departure at the reported next stop. Future projections carry that offset forward and may change. A tilde indicates an estimate. Intermediate times between known calls use approximate stop-to-stop distances. A bus location alone does not confirm an arrival prediction.

## Build

Install stable Rust and Node, then run

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked --lib
cargo check --locked --features ios-check
cargo build --locked --release --lib --target wasm32-unknown-unknown
node pack.mjs
node test.mjs
```

Deploy worker.mjs with generated assets.mjs as ES modules to the Cloudflare Worker benjsuk-busapp. Preserve both Worker secrets. SC_KEY is server-only. GAPI is a Google browser key and visible to clients via the SDK request. Restrict the public GAPI browser key to the Maps JavaScript API, Places API (New) and authorised website referrers such as https://busapp.benjs.uk/*. The Windows gateway uses an optional PLACES_SERVER_KEY for Places API (New) and Map Tiles API, falling back to GAPI when explicitly configured for server access. The executable contains no API keys. The desktop gateway requires the DESKTOP_LIMITER rate limit binding. The local .env file is ignored and never packed. The service worker caches the shell only. Bump its version for a shell release. The gateway has short public caches for location queries. Confirm upstream usage permissions and configure appropriate usage limits before a broad public launch.

## Windows

The Windows client is a Rust desktop shell around the live PWA, so it shares the web app's map, journey planning, live data and visual updates. A custom Busmap title bar provides drag, minimise, maximise and close controls while keeping the familiar app layout. It stores the WebView2 profile under the current Windows user and requires no administrator rights. Windows 11 includes the WebView2 Runtime; some Windows 10 installations may need Microsoft's free [Evergreen WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Download a portable Windows x64 executable or ZIP from [GitHub Releases](https://github.com/benjsuk/busapp/releases). See [Windows build instructions](windows/README.md).

## iPhone

On an Apple silicon Mac with Xcode, XcodeGen and Rust installed, run

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd ios
xcodegen generate
open Busmap.xcodeproj
```

Select a development team and confirm the bundle identifier. The Xcode build phase compiles the Rust static library. The project targets arm64 iPhones and arm64 simulators, portrait orientation. Test UIKit launch, annotation selection, stop buttons and route overlays on a simulator and device before archiving. Linux type checking does not validate Apple ABI, linking, signing or runtime behaviour.

## UX references

[Transit](https://help.transitapp.com/article/445-how-to-track-departures-on-your-transit-line) uses a real-time indicator and vehicle update age. [Stagecoach](https://www.stagecoachbus.com/promos-and-offers/national/live-bus-information) differentiates real-time and timetable information. Busmap separates vehicle freshness from arrival estimates, uses consistent route colours and opens the stop list around the selected stop.

## Location, caching and refresh

During GO, the active trip uses the freshest matching service/trip observation
and is explicitly added to the map even when it is outside the normal viewport
query. GO requests vehicles every three seconds without overlapping requests,
using a separate three-second edge cache; upstream telemetry may update less
often. Position age remains visible. Your location dot updates on each GO GPS
callback. iOS requests best accuracy without a distance threshold during active
tracking; actual foreground/background delivery remains controlled by iOS.
The web GO card and Live Activity share Rust's route-distance and
duration-weighted journey progress. Final arrival estimates include remaining
walks, and a projected missed connection is flagged rather than given a new
invented departure time. Native Live Activity changes require a new iOS build.

Startup requests foreground location. Denial leaves Inverness available. The web client stores up to 3,000 stop IDs, names and coordinates on the device. Departure boards stay in memory and older boards are trimmed. Bus positions are session-only. A missing vehicle turns grey once its last report is 30 seconds old, as does a report older than 30 seconds. Unselected vehicles drop out after 30 minutes without a refresh, with a session ceiling of 750. Native MapKit releases unselected stops and stale buses on an iOS memory warning.

Direction is estimated from the selected journey geometry, recent movement or feed heading. A triangle indicates a bearing, not a turn instruction. Journey lines and stop rows are updated in place. Refresh errors retain the last visible route. A permission prompt, map pan and intermittent connections can be tested via browser geolocation overrides and network throttling.

## Planning and personalisation

Map, Plan, Saved and Settings are available across iOS, Windows and the web. Choose an endpoint from saved places, cached stops, the map centre, current location, a UK address, a full UK postcode or the bundled places list. Address suggestions appear as you type using Google Places (New) on the web and native Windows, and Apple MapKit on iOS. Search text and a nearby location bias are sent to the respective provider. Google Places requires Places API (New) enabled and permitted for the existing GAPI key. Verify the full address before selecting a result. For postcode searches the Worker sends the entered postcode to [Postcodes.io](https://postcodes.io/). A planning request sends coordinates and the departure time to the gateway. Saved places, journey shortcuts and settings stay on the device. A saved journey reruns the search at the current time when opened. It is not a ticket or reservation.

The Rust planner in src/planner.rs consumes Stagecoach stop-event boards for both endpoints, with an optional central Inverness interchange board. It uses London time, a 28-day departure picker, up to 300 returned events per board and an eight-hour event window. Results are limited by timetable publication and may be incomplete at busy stops and termini. It matches service and trip IDs, checks time order and boarding restrictions, and estimates walks at 75 metres per minute from the walking distances in the stop query. A transfer must allow at least four minutes plus an allowance for walking between stands. It is not a full national routing engine. Bus arrival times are scheduled. For a direct walk, all clients request the pedestrian route from the FOSSGIS OpenStreetMap OSRM service, sending the two endpoint coordinates when a journey search is submitted. The shared planner ranks walking and bus journeys by arrival time, with bus transfer and walking penalties breaking ties. Walking routes and arrival times are approximate, and unavailable routes are identified.

Plan from the map by selecting a stop and using From here or To here. On the web, Choose on map opens a crosshair. On iOS, pan Apple Maps first and choose Use map centre. The native project uses Rust UIKit controls, MapKit and NSUserDefaults. Test the date picker, location permission, stop actions, search, saved journey reopening, map styles and persistence on a physical phone before release. Native changes require a new signed build.

## Accessibility and gestures

The web client targets WCAG 2.2 AA. Use List to browse nearby stops and vehicles without picking a small marker. Keyboard users can skip the map, tab to the card handle, press Enter or Space to toggle its size, use Up and Down to expand or collapse, and Escape to collapse or close. Expanded details make the background inert. Swipe vertically on the card header to change its size. The timetable itself scrolls normally.

On the web, double tap the map, hold the second tap and drag down to zoom in or up to zoom out. A pinch with one contact on a control and the other on the map adjusts the map. Both contacts on page content leave document zoom available. The native app uses MapKit gestures, UIKit swipe recognisers, Dynamic Type, a nearby list and an explicit expand/collapse button.

Release checks should cover VoiceOver, keyboard and switch access, large text, contrast, reduced motion and real multi-touch devices. Automated checks alone do not establish WCAG conformance. The native app needs an Apple build and physical device verification.

### Ember

Busmap integrates Ember's official static GTFS and GTFS-Realtime data with Stagecoach. The daily timetable workflow refreshes a compact public data index in the `ember-data` branch. The gateway combines nearby stops and scheduled calls with the live vehicle feed and predictions. Select an Ember bus or departure for its route and stop times. The shared planner can include connections between operators, including two interchanges when needed. Ember services may require advance booking, so check [Ember's booking information](https://www.ember.to/faq/) before travelling.

### Quick web deployment

The app has an authenticated [Carbon fallback](server/README.md), used only
after a GET returns HTTP 5xx from the primary Worker. Normal traffic stays on
Cloudflare. The local deployment script syncs Carbon before updating the Worker.

On Carbon or another machine with Wrangler logged in, run `scripts/deploy-web.sh --bump`. This increments the shared Rust, native iOS and Windows versions, builds and packs the web app, and deploys the existing Cloudflare Worker. Use `--bump-minor` for a new feature release. Commit the updated version files with the app changes. GitHub Actions will publish a version change automatically when the repository has a Cloudflare Workers Scripts write token in the `CLOUDFLARE_API_TOKEN` Actions secret.

The journey map displays published bus tracks clipped to boarding and alighting stops, and pedestrian routes requested on selection. Unavailable segments remain undrawn.

### Share a journey

Use **Share journey** in an expanded plan or the share icon in GO to send a link to the exact itinerary. Recipients can follow expected progress and a refreshing ETA, including walking and connections, without sharing anyone’s phone GPS. [Behaviour, privacy and validation](docs/shared-journeys.md). iOS Settings shows the installed app/build and current server versions separately.
