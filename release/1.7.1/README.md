# Busmap 1.7.1 release pack

Public brand: **BenJS.uk**
Support/privacy: **dev@benjs.uk**

Start with [RELEASE-GUIDE.md](RELEASE-GUIDE.md). The current release configuration is marketing version **1.7.1**, iOS build **78**, iPhone device family only. Select **United Kingdom only** in App Store Connect; that setting cannot be enforced by the source project.

- `en-GB/`: ready-to-paste listing text, URLs and App Review notes.
- `screenshots/browser-preview-contact-sheet.jpg`: browser design previews, clearly labelled. Do not upload as native iPhone screenshots.
- `screenshots/raw/`: actual simulator screenshots when produced by XCTest. Generated captures are excluded from git.
- `screenshots/app-store/`: optional captioned artwork rendered from genuine iPhone captures. Generated images are excluded from git.
- `PRIVACY-REVIEW.md`: privacy inventory and the owner checks still needed before completing the App Store privacy questionnaire.
- `PRIVACY-POLICY-DRAFT.md`: internal policy audit notes, not the public page. The deployed factual notice is https://busapp.benjs.uk/privacy.html.

The web support and privacy pages are public and linked in both clients' Settings. The release has **not** been signed, uploaded to App Store Connect, submitted for review or released to the App Store by this preparation work.

On the Mac, after pulling main:

```sh
scripts/capture-ios-app-store.sh
```

This creates a temporary iPhone 16 Pro simulator, captures real app screens and deletes only that temporary simulator. For optional artwork, follow `screenshots/README.md`. The GitHub Actions screenshot workflow performs the same capture and uploads a workflow artifact. If a matching GitHub release exists, it also attaches the raw capture ZIP there; this is not an App Store upload.

Before submission: review the privacy inventory and provider-content rights; verify every screenshot; run GO, lock-screen Live Activity, notification, background-location and End-GO tests on a physical iPhone; then use the manual-release steps in the guide.

Two genuine iPhone Map/Plan captures and captioned stills are included in the downloadable ZIP. Their source is build 77, before the 1.7.1 fix; the pictured screens are unchanged. See `screenshots/README.md` for provenance and `VERIFICATION.md` for checks and remaining device tests.
