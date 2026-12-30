import Foundation

enum BusmapLocale {
    static var usesGaelic: Bool {
        Bundle.main.preferredLocalizations.first?.split(separator: "-").first == "gd"
    }

    static func text(_ key: String, _ arguments: CVarArg...) -> String {
        let localized = NSLocalizedString(key, comment: "")
        return arguments.isEmpty ? localized : String(format: localized, locale: Locale.current, arguments: arguments)
    }

    // Rust's journey messages are also used by the English web app. Localise
    // their presentation here without changing the shared journey contract.
    static func guidance(_ message: String) -> String {
        guard usesGaelic else { return message }
        for prefix in ["Walk to ", "Hop on the ", "On the way to ", "Last bit to ", "Arriving around "] {
            if message.hasPrefix(prefix) {
                return text(prefix + "%@", String(message.dropFirst(prefix.count)))
            }
        }
        for prefix in ["Leave in ", "Bus arrives in "] {
            if message.hasPrefix(prefix), message.hasSuffix(" min"),
               let count = Int(message.dropFirst(prefix.count).dropLast(4)) {
                return text(prefix + "%d min", count)
            }
        }
        if message.hasSuffix(" stops left"), let count = Int(message.dropLast(" stops left".count)) {
            return text("%d stops left", count)
        }
        return text(message)
    }
}
