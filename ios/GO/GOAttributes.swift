import ActivityKit
@available(iOS 16.1, *)
struct GOAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var title: String
        var detail: String
        var source: String
        var step: Int
        var total: Int
    }
    var journey: String
}
