# iPhone screenshot pack

Use the **raw native simulator screenshots** as the authoritative app captures. Browser previews, if present, are design previews only and are not a substitute for checking the signed iPhone build.

Capture is automated by `.github/workflows/app-store-screenshots.yml` using `XCUIDevice.shared.screenshot()` in `AppStoreScreenshotTests`. The simulator has a public Inverness location, 09:41 status time and a full battery. It uses the actual app and live feeds, without a demo bus or fabricated results. Do not use a loading/error screen.

The CI workflow uploads `Busmap-1.7.0-AppStore-iPhone` as an artifact and, on success, appends `Busmap-1.7.0-AppStore-iPhone.zip` to the existing GitHub v1.7.0 release. The workflow does not submit the app to Apple. If simulator startup fails, run `scripts/capture-ios-app-store.sh` on the Mac instead.

Required medium Dynamic Island portrait sizes: 1179 × 2556 or 1206 × 2622. The capture target is iPhone 16 Pro. Do not stretch a different device image to fit these dimensions. Export opaque RGB PNG/JPEG. Apple currently permits 1–10 screenshots per size; the app is iPhone-only so no iPad set is needed.

Suggested copy for optional promotional compositions:

| Capture | Heading | Supporting line |
|---|---|---|
| 01-map | Your next bus. In view. | Live positions and nearby departures around Inverness. |
| 02-plan | A better way there. | Compare buses, connections and walking. |
| 03-arrive-by | Be there when it matters. | Choose when to arrive, not just when to leave. |
| Actual GO capture | Every stop. Less guesswork. | Follow your bus and see what comes next. |
| 04-personalise | Make it your Busmap. | Choose your map style and accent colour. |

Do not advertise GO / Dynamic Island in an image unless it contains a genuine successfully captured GO / Live Activity screen. Do not remove Google, OpenStreetMap or other required map attribution from captures. Optional App Preview video should be captured from genuine app interactions; still artwork is not a video preview.

Apple's current specification: https://developer.apple.com/help/app-store-connect/reference/app-information/screenshot-specifications/

## Render optional marketing stills

After collecting actual iPhone captures into `raw/`, run:

```sh
npm install --prefix release/1.7.0/.tools playwright
release/1.7.0/.tools/node_modules/.bin/playwright install chromium
node scripts/render-store-previews.mjs
```

This preserves the full capture (including map attribution) and places it below a caption at 1206 × 2622. Results go to `app-store/`. Inspect every image before uploading; missing source images are skipped, never invented. `--web` produces visibly labelled browser-only drafts in `web-marketing-drafts/`, which must not be submitted as native iPhone screenshots. PNGs must be checked for RGB/no alpha before upload. The initial browser GO capture showed an end-of-route state and was intentionally excluded from promotional artwork.
