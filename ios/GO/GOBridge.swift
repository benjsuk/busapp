import Foundation
import UIKit
import ActivityKit
import CoreLocation
import UserNotifications
@_silgen_name("busapp_go_evaluate") private func evaluate(_ input: UnsafePointer<CChar>) -> UnsafePointer<CChar>

@MainActor final class GOPlatform: NSObject, CLLocationManagerDelegate {
    static let shared = GOPlatform()
    let location = CLLocationManager()
    var steps = [[String: Any]](), index = 0
    var buses = [[String: Any]](), position: [String: Any] = [:]
    var activity: Any?, timer: Timer?, lastFetch = Date.distantPast
    var fetching = false, alertStep = -1, generation = 0
    override init() { super.init(); location.delegate = self }
    func start(_ payload: String) {
        guard let data = payload.data(using: .utf8), let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let list = object["steps"] as? [[String: Any]] else { return }
        generation += 1; steps = list; index = object["index"] as? Int ?? 0
        guard steps.indices.contains(index) else { end(); return }
        UserDefaults.standard.set(payload, forKey: "busmap-go-platform")
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
        location.desiredAccuracy = kCLLocationAccuracyNearestTenMeters
        location.distanceFilter = 30
        location.requestWhenInUseAuthorization()
        if location.authorizationStatus == .authorizedWhenInUse || location.authorizationStatus == .authorizedAlways {
            location.allowsBackgroundLocationUpdates = true
            location.showsBackgroundLocationIndicator = true
            location.startUpdatingLocation()
        }
        timer?.invalidate(); timer = Timer.scheduledTimer(withTimeInterval: 20, repeats: true) { _ in Task { @MainActor in self.refresh() } }
        scheduleReminders(); refresh()
    }
    func scheduleReminders() {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: (0..<100).map { "go-\($0)" })
        for (i, step) in steps.enumerated() where i >= index {
            guard step["mode"] as? String != "walk", let ms = step["at"] as? Double else { continue }
            let seconds = ms / 1000 - Date().timeIntervalSince1970 - (step["mode"] as? String == "ride" ? 60 : 0)
            guard seconds > 1 else { continue }
            let content = UNMutableNotificationContent()
            content.title = "Busmap GO · Scheduled reminder"
            content.body = "\(step["title"] as? String ?? "Journey step") · Check live conditions in Busmap"
            content.sound = .default
            center.add(UNNotificationRequest(identifier: "go-\(i)", content: content, trigger: UNTimeIntervalNotificationTrigger(timeInterval: seconds, repeats: false)))
        }
    }
    func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        if let p = locations.last, p.horizontalAccuracy >= 0 { position = ["lat": p.coordinate.latitude, "lng": p.coordinate.longitude, "accuracy": p.horizontalAccuracy, "time": p.timestamp.timeIntervalSince1970 * 1000] }
        refresh()
    }
    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        if !steps.isEmpty && (manager.authorizationStatus == .authorizedAlways || manager.authorizationStatus == .authorizedWhenInUse) {
            manager.allowsBackgroundLocationUpdates = true; manager.startUpdatingLocation()
        }
    }
    func refresh() {
        guard steps.indices.contains(index) else { return }
        render()
        let step = steps[index]
        let matched = buses.first { ($0["tripId"] as? String) != nil && ($0["tripId"] as? String) == (step["tripId"] as? String) }
        func number(_ value: Any?) -> Double? { if let n = value as? Double { return n }; if let s = value as? String { return Double(s) }; return nil }
        let point = step["boardingPoint"] as? [String: Any] ?? step["point"] as? [String: Any] ?? [:]
        guard !fetching, Date().timeIntervalSince(lastFetch) > 20,
              let lat = number(matched?["latitude"]) ?? number(point["lat"]), let lng = number(matched?["longitude"]) ?? number(point["lng"]),
              let url = URL(string: "https://busapp.benjs.uk/api/buses?lat=\(lat)&lng=\(lng)") else { return }
        fetching = true; lastFetch = Date(); let ticket = generation
        URLSession.shared.dataTask(with: url) { data, _, _ in
            Task { @MainActor in
                self.fetching = false
                guard ticket == self.generation else { return }
                if let data, let body = try? JSONSerialization.jsonObject(with: data) as? [String: Any] { self.buses = body["services"] as? [[String: Any]] ?? [] }
                self.render()
            }
        }.resume()
    }
    func render() {
        guard steps.indices.contains(index) else { return }
        let step = steps[index], input: [String: Any] = ["step": step, "buses": buses, "position": position, "now": Date().timeIntervalSince1970 * 1000]
        guard let data = try? JSONSerialization.data(withJSONObject: input), let json = String(data: data, encoding: .utf8) else { return }
        let output = json.withCString { String(cString: evaluate($0)) }
        let status = (try? JSONSerialization.jsonObject(with: Data(output.utf8))) as? [String: Any] ?? [:]
        let title = step["title"] as? String ?? "Journey", detail = status["hint"] as? String ?? "Open Busmap for guidance"
        UserDefaults.standard.set(detail, forKey: "busmap-go-hint")
        if status["alert"] as? Bool == true && alertStep != index {
            alertStep = index
            let content = UNMutableNotificationContent(); content.title = "Your stop is close"; content.body = title; content.sound = .default
            UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "go-near-\(index)", content: content, trigger: nil))
        }
        if #available(iOS 16.2, *) {
            let content = ActivityContent(state: GOAttributes.ContentState(title: title, detail: detail, source: status["source"] as? String ?? "Schedule", step: index + 1, total: steps.count), staleDate: Date().addingTimeInterval(90))
            Task { @MainActor in
                if let current = activity as? Activity<GOAttributes> { await current.update(content) }
                else if UIApplication.shared.applicationState == .active && ActivityAuthorizationInfo().areActivitiesEnabled {
                    activity = try? Activity.request(attributes: GOAttributes(journey: "Busmap GO"), content: content, pushType: nil)
                }
            }
        }
    }
    func end() {
        generation += 1; steps = []; timer?.invalidate(); timer = nil
        location.stopUpdatingLocation(); location.allowsBackgroundLocationUpdates = false
        UserDefaults.standard.removeObject(forKey: "busmap-go-platform")
        let center = UNUserNotificationCenter.current(); center.removePendingNotificationRequests(withIdentifiers: (0..<100).map { "go-\($0)" })
        if #available(iOS 16.2, *), let current = activity as? Activity<GOAttributes> { Task { await current.end(nil, dismissalPolicy: .immediate) } }
        activity = nil
    }
}
@_cdecl("busmap_go_sync") func goSync(_ value: UnsafePointer<CChar>) {
    let payload = String(cString: value)
    Task { @MainActor in if payload == "null" { GOPlatform.shared.end() } else { GOPlatform.shared.start(payload) } }
}
