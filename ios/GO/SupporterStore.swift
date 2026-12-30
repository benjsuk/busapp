import StoreKit
import SwiftUI
import UIKit

@MainActor
final class SupporterStore: ObservableObject {
    static let monthlyID = "uk.benjs.busapp.supporter.monthly"
    static let annualID = "uk.benjs.busapp.supporter.annual"
    private static let productIDs = [monthlyID, annualID]
    private static let redIcon = "BusappRed"

    @Published private(set) var products: [Product] = []
    @Published private(set) var subscribed = false
    @Published private(set) var redSelected = UIApplication.shared.alternateIconName == SupporterStore.redIcon
    @Published private(set) var busy = false
    @Published private(set) var loading = true
    @Published private(set) var message: String?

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
           UIApplication.shared.alternateIconName == Self.redIcon {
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
                message = subscribed ? "Subscription active. You can now choose the red icon." : "Apple is still updating your subscription. Try Restore Purchases if it doesn’t appear."
            case .success(.unverified):
                message = "Apple couldn’t verify this purchase. Try Restore Purchases."
            case .pending:
                message = "Your purchase is awaiting approval."
            case .userCancelled:
                break
            @unknown default:
                message = "Apple hasn’t completed this purchase."
            }
        } catch {
            message = "The purchase couldn’t be completed. Please try again."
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
            message = subscribed ? "Subscription restored." : "No active Busmap Supporter subscription was found for this Apple Account."
        } catch {
            message = "Purchases couldn’t be restored. Please try again."
        }
    }

    func chooseIcon(red: Bool) async {
        guard !busy else { return }
        busy = true
        message = nil
        defer { busy = false }

        if red {
            await refreshEntitlement()
            guard subscribed else {
                message = "An active Busmap Supporter subscription is required."
                return
            }
        }
        await setIcon(red ? Self.redIcon : nil)
    }

    private func setIcon(_ name: String?) async {
        let app = UIApplication.shared
        guard app.alternateIconName != name else { return }
        guard app.supportsAlternateIcons else {
            message = "This device doesn’t support changing the app icon."
            return
        }
        do {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                app.setAlternateIconName(name) { error in
                    if let error { continuation.resume(throwing: error) }
                    else { continuation.resume() }
                }
            }
            redSelected = app.alternateIconName == Self.redIcon
        } catch {
            message = "The app icon couldn’t be changed. Please try again."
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
                    Label("Red app icon", systemImage: "app.fill")
                        .foregroundStyle(.red).font(.headline)
                    Text("Support Busmap and unlock the red Home Screen icon with an active subscription.")
                }
                if store.subscribed {
                    Section("App icon") {
                        iconButton("Default", red: false)
                        iconButton("Red", red: true)
                    }
                } else {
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
                                        Text(monthly ? "Monthly" : "Annual")
                                        Spacer()
                                        Text(verbatim: product.displayPrice + (monthly ? " / month" : " / year"))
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
                    if let message = store.message {
                        Text(message).foregroundStyle(.secondary)
                    }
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
        .task { await store.load() }
    }

    private func iconButton(_ title: String, red: Bool) -> some View {
        let selected = store.redSelected == red
        return Button {
            Task { await store.chooseIcon(red: red) }
        } label: {
            HStack {
                Text(title)
                Spacer()
                if selected { Image(systemName: "checkmark").accessibilityHidden(true) }
            }
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
        .disabled(store.busy || selected)
    }
}
