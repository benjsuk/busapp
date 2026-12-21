# Release preparation checks

Version: **1.7.1**, iOS build **78**. Public brand BenJS.uk; support/privacy dev@benjs.uk.

Passed locally: 17 Rust unit tests, WASM release build, web/Worker suite including the exact scheduled-selection renderer regression, live-route failure fallback, timetable-only departure visibility, and stale-vehicle selection fallback. The Rust `ios-check` host type-check passed; it is not a Swift build or device test.

Passed in CI for 1.7.1: core/web checks. The new iPhone build/simulator capture jobs were queued at preparation time. An unsigned iPhone device build and a simulator test build passed for 1.7.0/build 77. Its capture test produced genuine Map and Plan images before failing to locate a WebKit accessibility toggle; the selector is corrected for the next run. No full iOS test pass is claimed.

Verified on the deployed 1.7.1 website with Playwright in desktop and touch/mobile layouts: opening a scheduled M96 departure from a nearby stop displayed all 12 route stops, completed loading and produced no page errors. Deployed map.js bytes match the tested local source. Public support/privacy pages returned successfully with the confirmed brand and contact. Cloudflare scripted deployment also synchronised Carbon fallback.

The timetable fallback retains published times and routes when no fresh matching live vehicle exists. A selected bus's unavailable live KML can fall back to the stop departure's exact timetable route reference. Timetable-only Rust previews discard inherited live-delay metadata. No invented GPS positions are introduced by this fix.

Still required on the Mac/iPhone: sign and build 1.7.1 (78), upload through Xcode, install via TestFlight, and verify GO, locked-screen Live Activity, notifications, background location, End GO, denied permissions and network recovery. Complete the privacy/provider-rights review before submission. App Store availability, submission and release have not been changed by this work.
