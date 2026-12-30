# Busmap Supporter on iOS

The native iOS shell exposes **Settings → Busmap Supporter**. An active StoreKit subscription unlocks the Red, Green, Pink, Pride and Nyan Bus Home Screen icons and custom colours for each supported bus operator. Colours are stored on the iPhone and are applied to the map, route badges and GO Live Activity while the subscription is active. Reset bus colours restores the original palette. The selected icon is local to the device. The subscription is restored from the Apple Account, and Busmap returns to its default icon when it detects that access has ended in the foreground.

## Product setup

1. In App Store Connect, confirm the **Paid Apps Agreement** is active under **Business** and complete banking and tax setup.
2. Open **Apps → Busmap → Monetization → Subscriptions**. Create one group named **Busmap Supporter** and set its English (UK) display name.
3. Add these two auto-renewable subscriptions at the same service level in that group.

   | Reference name | Product ID | Duration | UK price |
   | --- | --- | --- | --- |
   | Busmap Supporter Monthly | `uk.benjs.busapp.supporter.monthly` | 1 month | £0.99 |
   | Busmap Supporter Annual | `uk.benjs.busapp.supporter.annual` | 1 year | Around £12. Select £11.99 if offered |

4. Set the products to UK availability and add English (UK) localizations for both. Suggested display names are **Busmap Supporter Monthly** and **Busmap Supporter Annual**. Describe the actual benefit, **Unlock alternate Busmap app icons and customise bus operator colours while subscribed**. StoreKit supplies the displayed price from the storefront. At £0.99 per month, twelve months cost £11.88, so don't advertise the annual option as a discount at £11.99.
5. Capture the subscription screen on an iPhone for each product's review screenshot. In review notes, give the path **Settings → Busmap Supporter → Monthly or Annual → App icon → Red** and explain Restore Purchases.

## Test locally with Xcode

1. Pull the source, run `cd ios && xcodegen generate`, then open `Busmap.xcodeproj` in Xcode. Select your development team on the app and GO extension if needed.
2. Use **File → New → File from Template → StoreKit Configuration File**. Create a local configuration and add the two auto-renewable products with the exact IDs, prices and durations above in one group. If App Store Connect products already exist, you can instead create a synced configuration.
3. In **Product → Scheme → Edit Scheme → Run → Options**, select the StoreKit configuration. Run on an iPhone. The shell loads the hosted interface and requires network access.
4. Open **Settings → Busmap Supporter** and confirm both prices. Cancel a checkout and verify that the alternate icons stay locked. Complete a test purchase, try the alternate icons, then check the Home Screen. Switch back with **Default**. Relaunch, use **Restore Purchases**, and verify that access persists. Use **Debug → StoreKit → Manage Transactions** to test refund or renewal expiry, then reopen the app and check that it returns to the default icon and operator colours. Before testing expiry, set two different operator colours, check their markers and route previews, and use Reset bus colours to clear the overrides. Test the annual plan using a clean test transaction history.
5. Run the PWA or an older iOS build and verify that the Supporter section is absent. If the icon doesn't switch, inspect the built app's `Info.plist` for `CFBundleIcons → CFBundleAlternateIcons → BusappRed` (and the other alternate icon names) and regenerate the project if it is missing.

## Sandbox, TestFlight and submission

1. Set the scheme's StoreKit configuration to **None** and use an App Store Connect sandbox tester for a signed development build, or archive/upload to **internal TestFlight**. TestFlight purchases automatically use Apple's sandbox. Run purchase and restore again using the App Store Connect products and confirm the UK prices.
2. Create or select app version **1.9.0** in App Store Connect. Choose the tested build, attach both products under **In-App Purchases and Subscriptions**, and submit them with the app version. Apple requires first subscriptions to be reviewed with a new app version. The app's privacy policy and Apple's standard EULA are linked in the purchase sheet.
3. Apple's auto-renewable subscription rules require ongoing value. The paid benefits are currently cosmetic, so approval as a recurring subscription is uncertain. Do not promise any paid benefits that are absent from the build.

Apple references: [StoreKit testing](https://developer.apple.com/documentation/storekit/setting-up-storekit-testing-in-xcode), [subscription pricing](https://developer.apple.com/help/app-store-connect/manage-subscriptions/manage-pricing-for-auto-renewable-subscriptions/), [first IAP submission](https://developer.apple.com/help/app-store-connect/manage-submissions-to-app-review/submit-an-in-app-purchase/), and [App Review Guidelines §3.1.2](https://developer.apple.com/app-store/review/guidelines/#subscriptions).

## Internal build with Supporter access pre-unlocked

The **1.9.0-internal** Xcode scheme uses the **Internal** configuration for Run and Archive. It enables the icon picker and custom bus colours immediately, without product lookup, purchases, receipts or restore. The normal **Busmap** scheme archives with **Release** and uses real StoreKit entitlements.

Regenerate the project with `cd ios && xcodegen generate`. To distribute this variant, select **1.9.0-internal**, archive, then choose **Distribute App → TestFlight Internal Only**. TestFlight lists this archive as **1.9.0 (127)**, and Busmap Settings displays **1.9.0-internal (build 127)**. If build 127 has already been used, raise the Internal build number for both the app and the GO Activity extension. This build is for exercising Supporter features without a purchase flow. Use the normal scheme with the sandbox to test purchases and restores.
