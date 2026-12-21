# Busmap 1.7.1 — iPhone / United Kingdom release

Prepared for marketing version **1.7.1**, iOS build **78**. No App Store submission or public iOS release has been made by these scripts. The web app is already 1.7.1; the native build must still be signed, uploaded, tested and reviewed by Apple.

## Step 1 — Register or confirm the identifiers

Sign in at https://developer.apple.com/account/resources/identifiers/list.

1. Choose Identifiers → + → App IDs → App → Continue.
2. Description: Busmap. Explicit Bundle ID: `uk.benjs.busapp`.
3. Register it. If it already exists in your team, use that existing identifier.
4. Register the widget extension identifier `uk.benjs.busapp.goactivity` if Xcode automatic signing has not already created it.
5. Do not register the UI-test identifier as a store app. Push notifications and an App Group are not required for the current local ActivityKit implementation.

The main app and extension must use the same developer team. Keep these identifiers once the app record exists. [Apple: register an App ID](https://developer.apple.com/help/account/identifiers/register-an-app-id/).

## Step 2 — Create the App Store Connect record

At https://appstoreconnect.apple.com → Apps → + → New App:

- Platform: iOS.
- Name: `Busmap: Live Bus Tracker` (availability is checked by Apple; shorten to Busmap if necessary and available).
- Primary language: English (U.K.).
- Bundle ID: `uk.benjs.busapp`.
- SKU: `busmap-ios-uk` (internal identifier only).
- User Access: Full Access unless you need a team restriction.

If you already created this app for TestFlight, reuse it. A first public App Store version can be 1.7.1; it does not need to start at 1.0. [Apple: add an app](https://developer.apple.com/help/app-store-connect/create-an-app-record/add-a-new-app/).

## Step 3 — Set iPhone-only and UK-only availability

The versioned XcodeGen project sets `TARGETED_DEVICE_FAMILY = 1` on the app and widget. Mac Catalyst, Designed for iPhone on Mac, and Designed for iPhone on Vision Pro are disabled in the main app build settings. After upload, also check App Store Connect's Mac / Apple Vision Pro availability options and disable them if offered. An iPhone-only app may still be offered in iPhone compatibility mode on some iPads; do not add unrelated device-capability requirements to block that.

In App Store Connect → Pricing and Availability / App Availability:

1. Choose a free price if the release is to be free (current draft assumption; no payment/IAP implementation exists).
2. Edit countries or regions; deselect all and select **United Kingdom only**.
3. Disable automatic availability in new countries/regions if the UI offers it.
4. Choose Public distribution, not private/custom or unlisted distribution.
5. Verify there are no additional countries selected before submission.

This restricts the storefront, not GPS use or transport coverage. Users' Apple Account country/region determines their storefront. Do not promise nationwide bus coverage: the listing says Inverness and the surrounding Highlands. [Apple: availability](https://developer.apple.com/help/app-store-connect/manage-your-apps-availability/manage-availability-for-your-app-on-the-app-store/).

## Step 4 — Prepare the Mac and signing

On your Apple-silicon Mac with a current App Store-supported Xcode installed:

```sh
cd ~/busapp
git pull --ff-only
rustup update stable
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
brew install xcodegen
cd ios
xcodegen generate
open Busmap.xcodeproj
```

In Xcode → Settings → Accounts, sign in with your enrolled Apple Developer account. Select the Busmap target → Signing & Capabilities → Automatically manage signing → your team. Repeat for BusmapGOActivity. Check that Xcode's generated project shows version 1.7.1 and build 78 on both targets. If build 78 has already been uploaded, increase **only** CURRENT_PROJECT_VERSION in `ios/project.yml` for both targets and regenerate; do not change marketing version 1.7.1.

Review the built app's Info.plist and privacy report: display name Busmap, iPhone family, portrait orientation, background location, Live Activities, widget display name Busmap GO and bundled PrivacyInfo.xcprivacy. The project declares user-default storage and elapsed-time measurements; it uses OS-provided HTTPS and declares no non-exempt encryption. If you add a crypto SDK, reassess the export declaration. [Apple: encryption export](https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations).

## Step 5 — Complete the release prerequisites

Do these before pressing Submit for Review:

- Public developer brand: **BenJS.uk**. Support/privacy email: **dev@benjs.uk**. The seller name on an Individual account follows Apple's legal-name rules; a listing draft cannot change that.
- Support/privacy pages and both Settings links have been implemented. Review their accuracy before submission. Published URLs: `https://busapp.benjs.uk/support.html` and `/privacy.html`. Do not submit a missing page or a draft with placeholders.
- Complete the data inventory in `PRIVACY-REVIEW.md`. Maps, address search, routing and infrastructure providers must be included. Do not select "Data Not Collected" simply because the app has no accounts or analytics SDK.
- Confirm permission to use/display the provider data and map assets for a public release. This pack does not establish upstream licensing or API usage permission. Declare third-party content rights truthfully in App Store Connect. The listing must remain independent, without claiming official operator affiliation.
- Finish a physical-iPhone GO test: correct tracked bus, foreground location, locked-screen progress, native notifications, ending GO, loss of network, denied location and recovery. Simulator builds do not establish these device behaviours.

Apple requires an in-app privacy-policy link and a public policy URL. The native functionality should be described honestly to App Review: this build uses WKWebView plus native Core Location, notifications and ActivityKit. Those features support its utility, but review approval under minimum functionality is Apple's decision. [Review guidelines](https://developer.apple.com/app-store/review/guidelines/).

## Step 6 — Capture and choose screenshots

Read `screenshots/README.md`. Use actual iPhone simulator/device captures from the shipped configuration. Keep location/map attribution visible. Do not upload an empty/loading map or promotional artwork that invents UI.

Apple currently requires at least one **medium Dynamic Island iPhone** screenshot. Accepted portrait sizes include **1179 × 2556** and **1206 × 2622**. A large Dynamic Island set can additionally use **1260 × 2736**, **1290 × 2796**, or **1320 × 2868**. Screenshots must be RGB with no alpha; upload 1–10 per device size. There is no iPad screenshot requirement for this iPhone-only target. Confirm the actual slots App Store Connect presents, as requirements can change. [Apple: screenshot specifications](https://developer.apple.com/help/app-store-connect/reference/app-information/screenshot-specifications/).

Recommended order: real live map; journey planning; arrival-time selection; active journey/GO (only if captured successfully); personalisation. If a capture is missing, omit it rather than substituting an unrelated screen.

An App Preview is an optional **video**, not a still screenshot. It is not required for this first release. A video should show genuine app interaction, without fake bus motion or an unverified live-activity claim. [Apple: App Previews](https://developer.apple.com/app-store/app-previews/).

## Step 7 — Archive, validate and upload

1. Connect your iPhone and run a Release build for the device to check signing and the real app.
2. Choose the Busmap scheme and **Any iOS Device (arm64)** / generic iOS destination, not a simulator.
3. Product → Archive.
4. Organizer → select archive → Validate App. Resolve any privacy-manifest, icon, signing, entitlement or bundle-version warnings that block validation.
5. Distribute App → App Store Connect → Upload. Use automatic signing unless your team requires manual signing. Keep symbol upload enabled for useful crash reports.
6. Wait for processing and read any email from App Store Connect. Do not assume a successful Xcode upload means the build is ready for review.

The icon is already a 1024 × 1024 RGB image. The build contains the GO widget extension. You do not upload that extension as a second App Store app.

## Step 8 — Test the uploaded build through TestFlight

App Store Connect → your app → TestFlight → select 1.7.1 (78). Resolve export-compliance questions if shown. Create an internal tester group, add yourself, select the build and install it through TestFlight on your iPhone. Internal testing is separate from public review. External testers may require Beta App Review.

Run a real trip and verify background GO and Live Activities from the TestFlight build, not just Xcode. Test on iOS 27 and any earlier supported versions you can cover; the deployment target remains iOS 16.0, with Live Activities guarded for supported iOS versions. An untested older OS should not be described as verified. [Apple: internal testers](https://developer.apple.com/help/app-store-connect/test-a-beta-version/add-internal-testers/).

## Step 9 — Fill the product page and compliance sections

Choose the iOS app's App Store version **1.7.1**, adding that version record if it does not exist.

Copy the files in `en-GB/` into the matching fields. Use the support/privacy URLs only after they are live and correct. Suggested primary category: Navigation; secondary: Travel. Copyright: the current year plus your legal copyright owner. Leave optional marketing URL empty or use the live app home page.

Complete:

- App information: subtitle, categories, third-party content rights.
- Age rating questionnaire: answer for actual functionality; do not claim an age rating until Apple calculates it. No chat, user-generated content, gambling or unrestricted embedded web browsing is implemented, but review every question yourself.
- App Privacy: owner-approved data declarations, including relevant providers.
- Export compliance: current OS-only HTTPS use is declared exempt from non-exempt-encryption documentation.
- Accessibility Nutrition Labels: claim only features verified on device. A WCAG aspiration or CSS support is not proof of full VoiceOver / larger-text / reduced-motion support.
- App Review Information: real contact name, phone and email; sign-in required **No**; copy `review-notes.txt` and add any reviewer-specific information.

Do not mark the app "Made for Kids" unless you intend to meet those additional rules. Do not add App Tracking Transparency prompts unless the final implementation actually performs tracking.

## Step 10 — Select the build and release method

Select the processed **1.7.1 (78)** build on the App Store version page. Resolve missing compliance answers. Choose **Manually release this version** so approval will not unexpectedly launch it. First public launches should not rely on phased release, which is intended for updates.

Before submission, recheck: UK only; correct build; support and privacy URLs; screenshot set; no account required; no placeholder copy; working live endpoint; accurate data/privacy/content-rights answers. Save every section.

## Step 11 — Submit for review

Click **Add for Review**, then open the submission and click **Submit to App Review**. "Ready for Review" alone is not the same as submitting. Watch the App Review conversation and respond with specific steps, screenshots or a physical-device recording if requested. If rejected, fix the actual issue; native utility should be demonstrated honestly rather than described as fully native UI.

[Apple: submit an app](https://developer.apple.com/help/app-store-connect/manage-submissions-to-app-review/submit-an-app/).

## Step 12 — Release and verify the UK listing

When the status becomes **Pending Developer Release**, select **Release This Version**. Allow time for storefront propagation; approval does not mean instantaneous availability. Open the UK product page from an account with the United Kingdom storefront, install the App Store build, and verify map loading, search, planning and GO. Confirm other storefronts are not enabled. Monitor App Store Connect crashes, support mail and Worker/Carbon errors after launch.

Future native changes require another signed upload. Hosted web changes should stay compatible with the released native bridge and remain within the functionality reviewed by Apple. Continue using versioned, reversible deployments.

Release update: 1.7.1 fixes scheduled-departure journey loading and falls back to timetable routes when live information is unavailable. The initial 1.7.0 screenshot test captured Map and Plan, then failed to find an iOS accessibility toggle; those captures require visual review and are not proof of a complete passing UI test. The corrected screenshot workflow is version-aware.
