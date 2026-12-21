# Busmap privacy policy — draft, do not submit with placeholders

Publisher / controller: **BenJS.uk**
Privacy contact: **dev@benjs.uk**
Effective date: **21 December 2026**

Busmap helps you find buses and plan journeys around Inverness and the surrounding Highlands. This policy covers the iPhone app and its hosted interface at busapp.benjs.uk.

## Information used to provide the service

If you allow location access, Busmap uses your location to find nearby stops and buses and guide an active GO journey. During GO, native iOS location updates can continue in the background. Ending GO stops that native journey tracking. You can change location permission in iOS Settings. You can browse and plan without enabling location, by choosing places manually.

Map areas, chosen coordinates and search text may be sent to Busmap's gateway and the providers needed to answer a request. These currently include Cloudflare for hosting and networking; Google Maps Platform for the shipped web interface's map and address search; Stagecoach for relevant stop/live-bus queries; Postcodes.io for postcode lookup; and the FOSSGIS OSRM service for walking routes. Ember and Highland Council timetable/live information are also used to show services. Some data is retrieved through public GitHub-hosted timetable indexes. Providers receive normal network metadata such as your IP address when your device connects to them directly; when the gateway makes a request, they may instead see gateway network metadata.

Saved places, journey shortcuts and preferences are stored in app/web storage on your device. Native GO state and Live Activity state are stored locally so an active journey can continue. These values are not a Busmap account or cloud-sync service. Device backups may include local app data depending on your iOS settings.

## Operational data and retention

The gateway caches some query responses briefly to improve performance. Coordinates can appear in request URLs and cache keys. Cloudflare and upstream providers may retain request or diagnostic information under their own policies. Carbon hosts an authenticated standby gateway, used after an HTTP server error from the primary Worker; it also uses a small, time-limited response cache.

**Before publication: document the actual Cloudflare/provider log retention and the publisher's support-email retention here. Do not replace this section with an unverified "we never store location" promise.**

No Busmap user account or in-app payment system is implemented. No custom advertising or behavioural analytics SDK was identified in the app code. This does not override the data handling of map/network providers. **Before publication: verify provider-side telemetry, identifiers and tracking status against the App Store privacy answers.**

## Choices, requests and support

You can deny location or notification access, end GO, and remove saved places/journeys in the app. Uninstalling removes local app storage, subject to device backups and platform behaviour. To ask about personal information held by the publisher or request access/deletion/correction, contact **dev@benjs.uk**. Do not post private home addresses or journey histories in a public issue tracker.

**Before publication: complete the applicable UK lawful-basis, rights, international-transfer and complaint-information wording for the publisher's actual data practices.**

Provider information:

- Google: https://policies.google.com/privacy
- Cloudflare: https://www.cloudflare.com/privacypolicy/
- GitHub: https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement
- Postcodes.io: https://postcodes.io/
- OSRM service: https://routing.openstreetmap.de/

The publisher will update the policy when data handling materially changes and identify the new effective date.

Public factual notice: https://busapp.benjs.uk/privacy.html. This internal draft retains the pre-submission audit actions; it is not the public page. The brand and email are confirmed. The legal controller identity, lawful basis, retention and international-transfer configuration still need owner verification before submission.
