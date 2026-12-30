#if !BUSMAP_INTERNAL
import StoreKit
#endif
import SwiftUI
import UIKit

@MainActor
final class SupporterStore: ObservableObject {
    #if !BUSMAP_INTERNAL
    static let monthlyID = "uk.benjs.busapp.supporter.monthly"
    static let annualID = "uk.benjs.busapp.supporter.annual"
    private static let productIDs = [monthlyID, annualID]
    #endif

    enum AppIcon: String, CaseIterable, Identifiable {
        case standard
        case red = "BusappRed"
        case green = "BusappGreen"
        case pink = "BusappPink"
        case pride = "BusappPride"
        case nyanBus = "BusappNyanBus"

        var id: Self { self }
        var alternateName: String? { self == .standard ? nil : rawValue }

        var title: String {
            switch self {
            case .standard: return BusmapLocale.text("Default")
            case .red: return BusmapLocale.text("Red")
            case .green: return BusmapLocale.text("Green")
            case .pink: return BusmapLocale.text("Pink")
            case .pride: return BusmapLocale.text("Pride")
            case .nyanBus: return "Nyan Bus"
            }
        }
    }

    static let operators = [
        ("Stagecoach", "#ffae00"), ("Ember", "#007f78"), ("Highland Council", "#ffffff"),
        ("Scottish Citylink", "#87cefa"), ("First Bus", "#7838aa"), ("FlixBus", "#a9e83b"),
        ("Lothian Buses", "#8b1828")
    ]
    private static let coloursKey = "busmap-supporter-operator-colours"

    @Published private(set) var colours = UserDefaults.standard.dictionary(forKey: SupporterStore.coloursKey) as? [String: String] ?? [:]
    #if BUSMAP_INTERNAL
    @Published private(set) var subscribed = true
    #else
    @Published private(set) var products: [Product] = []
    @Published private(set) var subscribed = false
    @Published private(set) var loading = true
    #endif
    @Published private(set) var selectedIconName = UIApplication.shared.alternateIconName
    @Published private(set) var busy = false
    @Published private(set) var message: String?

    #if !BUSMAP_INTERNAL
    private var updates: Task<Void, Never>?
    private var entitlementRefresh = 0

    init() {
        updates = Task { [weak self] in
            for await result in StoreKit.Transaction.updates {
                guard let self else { return }
                guard case .verified(let transaction) = result,
                      Self.productIDs.contains(transaction.productID) else { continue }
                await self.refreshEntitlement()
                await transaction.finish()
            }
        }
    }

    deinit { updates?.cancel() }

    func refreshEntitlement() async {
        entitlementRefresh += 1
        let request = entitlementRefresh
        var active = false
        for await result in StoreKit.Transaction.currentEntitlements {
            guard case .verified(let transaction) = result,
                  Self.productIDs.contains(transaction.productID),
                  transaction.revocationDate == nil, !transaction.isUpgraded else { continue }
            active = true
            break
        }

        guard request == entitlementRefresh, !Task.isCancelled else { return }
        subscribed = active
        if !active, UIApplication.shared.applicationState == .active,
           UIApplication.shared.alternateIconName != nil {
            await setIcon(nil)
        }
    }

    func load() async {
        loading = true
        defer { loading = false }
        await refreshEntitlement()
        do {
            let available = try await Product.products(for: Self.productIDs)
            products = Self.productIDs.compactMap { id in
                available.first { $0.id == id && $0.type == .autoRenewable }
            }
        } catch {
            if !Task.isCancelled { products = [] }
        }
    }

    func purchase(_ product: Product) async {
        guard !busy, !subscribed, Self.productIDs.contains(product.id) else { return }
        busy = true
        message = nil
        defer { busy = false }

        do {
            switch try await product.purchase() {
            case .success(.verified(let transaction)):
                await refreshEntitlement()
                await transaction.finish()
                message = subscribed ? BusmapLocale.text("Subscription active. You can now customise your app icon and bus colours.") : BusmapLocale.text("Apple is still updating your subscription. Try Restore Purchases if it doesn’t appear.")
            case .success(.unverified):
                message = BusmapLocale.text("Apple couldn’t verify this purchase. Try Restore Purchases.")
            case .pending:
                message = BusmapLocale.text("Your purchase is awaiting approval.")
            case .userCancelled:
                break
            @unknown default:
                message = BusmapLocale.text("Apple hasn’t completed this purchase.")
            }
        } catch {
            message = BusmapLocale.text("The purchase couldn’t be completed. Please try again.")
        }
    }

    func restore() async {
        guard !busy else { return }
        busy = true
        message = nil
        defer { busy = false }

        do {
            try await AppStore.sync()
            await refreshEntitlement()
            message = subscribed ? BusmapLocale.text("Subscription restored.") : BusmapLocale.text("No active Busmap Supporter subscription was found for this Apple Account.")
        } catch {
            message = BusmapLocale.text("Purchases couldn’t be restored. Please try again.")
        }
    }

    #endif

    func setColour(_ colour: Color, for operatorName: String) {
        guard subscribed, Self.operators.contains(where: { $0.0 == operatorName }) else { return }
        var red: CGFloat = 0, green: CGFloat = 0, blue: CGFloat = 0, alpha: CGFloat = 0
        guard UIColor(colour).getRed(&red, green: &green, blue: &blue, alpha: &alpha) else { return }
        let byte: (CGFloat) -> Int = { Int((min(1, max(0, $0)) * 255).rounded()) }
        let hex = String(format: "#%02x%02x%02x", byte(red), byte(green), byte(blue))
        guard colours[operatorName] != hex else { return }
        colours[operatorName] = hex
        UserDefaults.standard.set(colours, forKey: Self.coloursKey)
    }

    func resetColours() {
        guard subscribed else { return }
        colours = [:]
        UserDefaults.standard.removeObject(forKey: Self.coloursKey)
    }

    static func routePalette(_ colours: [String: String]) -> [String: [String: String]] {
        var palette: [String: [String: String]] = [:]
        for (name, _) in operators {
            guard let hex = colours[name], let rgb = rgbValue(hex) else { continue }
            let luminance = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255]
                .map { component -> Double in
                    let value = Double(component) / 255
                    return value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
                }
            let light = luminance[0] * 0.2126 + luminance[1] * 0.7152 + luminance[2] * 0.0722
            palette[name] = ["background": hex, "foreground": light > 0.179 ? "#000000" : "#ffffff"]
        }
        return palette
    }

    private static func rgbValue(_ hex: String) -> UInt32? {
        guard hex.count == 7, hex.hasPrefix("#") else { return nil }
        return UInt32(hex.dropFirst(), radix: 16)
    }

    func colour(for name: String, defaultHex: String) -> Color {
        guard let rgb = Self.rgbValue(colours[name] ?? defaultHex) else { return .accentColor }
        return Color(red: Double((rgb >> 16) & 255) / 255, green: Double((rgb >> 8) & 255) / 255,
                     blue: Double(rgb & 255) / 255)
    }

    func chooseIcon(_ icon: AppIcon) async {
        guard !busy else { return }
        busy = true
        message = nil
        defer { busy = false }

        #if !BUSMAP_INTERNAL
        if icon.alternateName != nil {
            await refreshEntitlement()
            guard subscribed else {
                message = BusmapLocale.text("An active Busmap Supporter subscription is required.")
                return
            }
        }
        #endif
        await setIcon(icon.alternateName)
    }

    private func setIcon(_ name: String?) async {
        let app = UIApplication.shared
        guard app.alternateIconName != name else { return }
        guard app.supportsAlternateIcons else {
            message = BusmapLocale.text("This device doesn’t support changing the app icon.")
            return
        }
        do {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                app.setAlternateIconName(name) { error in
                    if let error { continuation.resume(throwing: error) }
                    else { continuation.resume() }
                }
            }
            selectedIconName = app.alternateIconName
        } catch {
            message = BusmapLocale.text("The app icon couldn’t be changed. Please try again.")
        }
    }
}

struct SupporterView: View {
    @ObservedObject var store: SupporterStore
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Label("Make Busmap yours", systemImage: "app.fill")
                        .foregroundStyle(.red).font(.headline)
                    #if BUSMAP_INTERNAL
                    Text("Internal build · Supporter features unlocked")
                    #else
                    Text("Support Busmap and unlock alternate app icons and custom bus colours.")
                    #endif
                }
                if store.subscribed {
                    Section("App icon") {
                        ForEach(SupporterStore.AppIcon.allCases) { icon in
                            iconButton(icon)
                        }
                    }
                    Section {
                        ForEach(SupporterStore.operators.indices, id: \.self) { index in
                            let (name, defaultHex) = SupporterStore.operators[index]
                            ColorPicker(name, selection: Binding(
                                get: { store.colour(for: name, defaultHex: defaultHex) },
                                set: { store.setColour($0, for: name) }
                            ), supportsOpacity: false)
                        }
                        Button("Reset bus colours") { store.resetColours() }
                            .disabled(store.colours.isEmpty)
                    } header: {
                        Text("Bus colours")
                    } footer: {
                        #if BUSMAP_INTERNAL
                        Text("Your colours apply on this iPhone.")
                        #else
                        Text("Your colours apply on this iPhone while subscribed.")
                        #endif
                    }
                }
                #if !BUSMAP_INTERNAL
                if !store.subscribed {
                    Section("Subscribe") {
                        if store.loading {
                            ProgressView("Loading subscriptions…")
                        } else if store.products.isEmpty {
                            Text("Subscriptions are currently unavailable.")
                            Button("Try again") { Task { await store.load() } }
                        } else {
                            ForEach(store.products) { product in
                                let monthly = product.id == SupporterStore.monthlyID
                                Button {
                                    Task { await store.purchase(product) }
                                } label: {
                                    HStack {
                                        Text(BusmapLocale.text(monthly ? "Monthly" : "Annual"))
                                        Spacer()
                                        Text(verbatim: product.displayPrice + BusmapLocale.text(monthly ? " / month" : " / year"))
                                    }
                                }
                                .disabled(store.busy)
                            }
                            Text("Renews automatically unless cancelled. Manage or cancel in your Apple Account.")
                                .font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                }
                Section {
                    Button("Restore Purchases") { Task { await store.restore() } }
                        .disabled(store.busy)
                    Link("Manage Subscriptions", destination: URL(string: "https://apps.apple.com/account/subscriptions")!)
                }
                #endif
                if let message = store.message {
                    Section { Text(message).foregroundStyle(.secondary) }
                }
                Section {
                    Link("Privacy Policy", destination: URL(string: "https://busapp.benjs.uk/privacy.html")!)
                    Link("Terms of Use", destination: URL(string: "https://www.apple.com/legal/internet-services/itunes/dev/stdeula/")!)
                }
            }
            .navigationTitle("Busmap Supporter")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        #if !BUSMAP_INTERNAL
        .task { await store.load() }
        #endif
    }

    private func iconButton(_ icon: SupporterStore.AppIcon) -> some View {
        let selected = store.selectedIconName == icon.alternateName
        return Button {
            Task { await store.chooseIcon(icon) }
        } label: {
            HStack {
                Text(icon.title)
                Spacer()
                if selected { Image(systemName: "checkmark").accessibilityHidden(true) }
            }
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
        .disabled(store.busy || selected)
    }
}
