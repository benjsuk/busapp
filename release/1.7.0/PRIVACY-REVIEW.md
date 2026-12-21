# Privacy inventory — owner review required before submission

This is an implementation inventory and draft questionnaire guide, not a completed App Store privacy declaration. Required-reason manifests and App Store privacy labels answer different questions.

| Data / feature | Current handling | What must be verified |
|---|---|---|
| GPS position during GO | Native Core Location and/or Web Geolocation; shared Rust calculates progress on device; nearby coordinates are sent to the Busmap API and map/search services | Whether precise coordinates, request URLs or IP-associated traces are retained by Cloudflare, server logs or providers beyond request servicing |
| Map area / nearby queries | Coordinates in API URLs; short edge response caches; Carbon fallback after HTTP 5xx | Cloudflare cache/log retention and operational access; a cache URL can itself include coordinates |
| Address text / chosen places | Google Places in the shipped web shell; postcode requests through the gateway to Postcodes.io | Provider retention and identifier/cookie behaviour; whether text is retained as search history |
| Walking routes | Coordinates sent to the FOSSGIS OSRM walking service | Provider policy, request logs, and any data retained beyond servicing the query |
| Bus feeds | Operator queries and returned public timetable/live data | Stagecoach/Ember/council usage terms and whether query coordinates are passed upstream |
| Saved places and journeys | Local WKWebView storage; native UserDefaults for GO state | User-controlled deletion; device/iCloud backup behaviour. Local-only saved places do not prove network location queries are uncollected |
| Activity / notifications | ActivityKit and UserNotifications on device; no push token server is implemented | Device testing, permission copy, and that background updates end when GO ends |
| Network metadata | IP addresses and HTTP requests visible to Cloudflare and providers | Actual diagnostics/security retention, support access and deletion arrangements |
| Support messages | BenJS.uk support mailbox: dev@benjs.uk | Email provider, retention and how users request deletion |

No app account, in-app purchase flow, advertising SDK, or custom advertising analytics was found. Do not infer that Google Maps JavaScript performs no provider-side telemetry or storage.

Apple defines collection as transmission that allows the developer or a partner to access data for longer than necessary to service the request in real time. Even transient data can be retained in logs or by a partner. Audit those facts before choosing "Data Not Collected".

Likely questionnaire categories to assess: Precise Location and/or Coarse Location (App Functionality), Search History if retained, Diagnostics if retained, and identifiers/other data used by providers if applicable. Linkage to identity and tracking must follow actual handling, not whether Busmap has a login. Do not select boxes solely from this draft. No declared ad tracking was found, but review Google's applicable Maps Platform privacy documentation and configuration before certifying the final answers.

Public policy must name the controller/publisher, monitored contact, purposes, providers, retention, user choices/deletion and any applicable UK rights. Do not promise fixed log retention or "we never store your location" without verifying infrastructure and provider settings. A link must exist in the app as well as App Store Connect.

Sources:
- https://developer.apple.com/app-store/app-privacy-details/
- https://developer.apple.com/help/app-store-connect/manage-app-information/manage-app-privacy/
- https://developer.apple.com/app-store/review/guidelines/
- https://policies.google.com/privacy
- https://cloud.google.com/maps-platform/terms/maps-controller-terms

Contact confirmed: **BenJS.uk**, **dev@benjs.uk**. Public pages are `/support.html` and `/privacy.html`; both clients link from Settings. Before App Store submission, the publisher must verify the legal controller identity, lawful basis, email and infrastructure retention, and international-transfer safeguards. Publishing factual pages is not certification that those legal/privacy declarations have been completed.

[ICO: privacy notice information](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/individual-rights/the-right-to-be-informed/what-privacy-information-should-we-provide/)
