import ActivityKit
@available(iOS 16.1, *)
struct GOAttributes: ActivityAttributes {
    struct ContentState: Codable, Hashable {
        var title: String
        var detail: String
        var source: String
        var step: Int
        var total: Int
        var nextStop: String? = nil
        var stopsLeft: Int? = nil
        var etaMinutes: Int? = nil
        var leaveInMinutes: Int? = nil
        var etaSource: String? = nil
        var delayMinutes: Int? = nil
        var journeyProgress: Double? = nil
        var destinationArrival: String? = nil
        var routeNumber: String? = nil
        var routeBadge: [String: String]? = nil
    }
    var journey: String
}
