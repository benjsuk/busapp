import Foundation
import UIKit
import ActivityKit
import CoreLocation
import UserNotifications
import AVFoundation
import os
@_silgen_name("busapp_go_evaluate") private func evaluate(_ input: UnsafePointer<CChar>) -> UnsafePointer<CChar>

@MainActor final class GOPlatform: NSObject, @preconcurrency CLLocationManagerDelegate {
    static let shared = GOPlatform()
    let location = CLLocationManager()
    var steps = [[String: Any]](), index = 0
    var webShellOwnsProgress=false
    var personalRoutePalette: [String: [String: String]] = [:]
    var buses = [[String: Any]](), position: [String: Any] = [:]
    private let logger = Logger(subsystem: "uk.benjs.busapp", category: "GO")
    private let speech = AVSpeechSynthesizer()
    private var activityUpdate: Task<Void, Never>?
    private var lastActivityState: Any?
    private var lastActivityWrite = Date.distantPast
    var activity: Any?, timer: Timer?, lastFetch = Date.distantPast
    var fetching = false, alertStep = -1, generation = 0
    private var rideTotal: Double = 0, rideIndex = -1
    var xml: [String: String] = [:], xmlLoading = Set<String>(), advanceSince: Date?
    override init() {
        super.init()
        location.delegate = self
        NotificationCenter.default.addObserver(self, selector: #selector(becameActive), name: UIApplication.didBecomeActiveNotification, object: nil)
        NotificationCenter.default.addObserver(self, selector: #selector(becameActive), name: UIScene.didActivateNotification, object: nil)
    }
    @objc private func becameActive() {
        if !steps.isEmpty { refresh() }
    }
    func activityStatus(_ message: String) {
        if UserDefaults.standard.string(forKey:"busmap-go-activity-status") != message { UserDefaults.standard.set(message, forKey: "busmap-go-activity-status") }
    }
    func start(_ payload: String) {
        guard let data = payload.data(using: .utf8), let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let list = object["steps"] as? [[String: Any]] else { return }
        generation += 1
        let changedJourney = !(NSArray(array: steps).isEqual(to: list))
        if changedJourney { rideTotal=0;rideIndex = -1; buses = []; position = [:]; lastFetch = .distantPast; alertStep = -1; UserDefaults.standard.removeObject(forKey: "busmap-go-status") }
        advanceSince = nil
        steps = list; index = object["index"] as? Int ?? 0
        UserDefaults.standard.set(index, forKey: "busmap-go-index")
        guard steps.indices.contains(index) else { end(); return }
        UserDefaults.standard.set(payload, forKey: "busmap-go-platform")
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
        location.desiredAccuracy = kCLLocationAccuracyBest
        location.distanceFilter = kCLDistanceFilterNone
        location.pausesLocationUpdatesAutomatically = false
        location.requestWhenInUseAuthorization()
        if location.authorizationStatus == .authorizedWhenInUse || location.authorizationStatus == .authorizedAlways {
            location.allowsBackgroundLocationUpdates = true
            location.showsBackgroundLocationIndicator = true
            location.startUpdatingLocation()
        }
        timer?.invalidate(); timer = Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in Task { @MainActor in self.refresh() } }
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
            content.title = BusmapLocale.text("Busmap GO · Scheduled reminder")
            content.body = BusmapLocale.text("%@ · Check live conditions in Busmap", BusmapLocale.guidance(step["title"] as? String ?? "Journey step"))
            content.sound = .default
            center.add(UNNotificationRequest(identifier: "go-\(i)", content: content, trigger: UNTimeIntervalNotificationTrigger(timeInterval: seconds, repeats: false)))
        }
    }
    func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        if let p = locations.last, p.horizontalAccuracy >= 0 { position = ["lat": p.coordinate.latitude, "lng": p.coordinate.longitude, "accuracy": p.horizontalAccuracy, "speed": p.speed, "time": p.timestamp.timeIntervalSince1970 * 1000] }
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
        if let reference = step["routeRef"] as? String, xml[reference] == nil, !xmlLoading.contains(reference) {
            let key = reference.components(separatedBy: "/").last!.replacingOccurrences(of: ".kml", with: "")
            if key.range(of: "^[A-Za-z0-9_~.-]+$", options: .regularExpression) != nil, let url = URL(string: "https://busapp.benjs.uk/api/journey/" + key) {
                xmlLoading.insert(reference); let ticket = generation
                URLSession.shared.dataTask(with: url) { data, response, _ in
                    Task { @MainActor in
                        self.xmlLoading.remove(reference)
                        guard ticket == self.generation, let data, (response as? HTTPURLResponse)?.statusCode == 200, let text = String(data: data, encoding: .utf8) else { return }
                        self.xml[reference] = text; self.render()
                    }
                }.resume()
            }
        }
        let matched = buses.first { ($0["tripId"] as? String) != nil && ($0["tripId"] as? String) == (step["tripId"] as? String) && ((step["serviceId"] as? String) == nil || ($0["serviceId"] as? String) == (step["serviceId"] as? String)) }
        func number(_ value: Any?) -> Double? { if let n = value as? Double { return n }; if let s = value as? String { return Double(s) }; return nil }
        let point = step["boardingPoint"] as? [String: Any] ?? step["point"] as? [String: Any] ?? [:]
        guard !fetching, Date().timeIntervalSince(lastFetch) >= 5,
              let lat = number(matched?["latitude"]) ?? number(point["lat"]), let lng = number(matched?["longitude"]) ?? number(point["lng"]),
              let url = URL(string: "https://busapp.benjs.uk/api/buses?lat=\(lat)&lng=\(lng)&go=1") else { return }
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
        let step = steps[index]
        if rideIndex != index {rideIndex=index;rideTotal=0}
        var input: [String: Any] = ["step": step, "steps": steps, "index": index, "rideTotal": rideTotal, "buses": buses, "position": position, "now": Date().timeIntervalSince1970 * 1000]
        if let reference = step["routeRef"] as? String, let text = xml[reference] { input["xml"] = text }
        guard let data = try? JSONSerialization.data(withJSONObject: input), let json = String(data: data, encoding: .utf8) else { return }
        let output = json.withCString { String(cString: evaluate($0)) }
        let status = (try? JSONSerialization.jsonObject(with: Data(output.utf8))) as? [String: Any] ?? [:]
        rideTotal=status["rideTotal"] as? Double ?? rideTotal
        let title = status["headline"] as? String ?? step["title"] as? String ?? "Journey"
        var detail = status["hint"] as? String ?? "Open Busmap for guidance"
        if let current = status["currentStop"] as? String { detail += "\nCurrent: " + current }
        if let next = status["nextStop"] as? String { detail += "\nNext: " + next }
        if let left = status["stopsLeft"] as? Int { detail += "\n\(left) stops left" }
        if let eta = status["etaMinutes"] as? Int { detail += " · ETA \(eta) min" + (status["etaSource"] as? String == "Scheduled" ? " scheduled" : "") }
        if let delay = status["delayMinutes"] as? Int { detail += delay == 0 ? " · On time" : " · \(abs(delay)) min \(delay > 0 ? "late" : "early")" }
        else { detail += " · Delay unknown" }
        if !webShellOwnsProgress && status["autoAdvance"] as? Bool == true {
            if advanceSince == nil { advanceSince = Date() }
            if Date().timeIntervalSince(advanceSince!) > 6 {
                advanceSince = nil; index += 1
                UserDefaults.standard.set(index, forKey: "busmap-go-index")
                if let payload = try? JSONSerialization.data(withJSONObject: ["steps": steps, "index": index]), let text = String(data: payload, encoding: .utf8) { UserDefaults.standard.set(text, forKey: "busmap-go-platform") }
                if index >= steps.count { end() } else { scheduleReminders(); refresh() }; return
            }
        } else { advanceSince = nil }
        if UserDefaults.standard.string(forKey:"busmap-go-hint") != detail {UserDefaults.standard.set(detail, forKey: "busmap-go-hint")}
        if let encoded = try? JSONSerialization.data(withJSONObject: status), let text = String(data: encoded, encoding: .utf8) { UserDefaults.standard.set(text, forKey: "busmap-go-status") }
        if UserDefaults.standard.string(forKey:"busmap-go-title") != title {UserDefaults.standard.set(title, forKey: "busmap-go-title")}
        let alertKey = index * 2 + (status["getOff"] as? Bool == true ? 1 : 0)
        if status["alert"] as? Bool == true && alertStep != alertKey {
            alertStep = alertKey
            let content = UNMutableNotificationContent(); content.title = status["getOff"] as? Bool == true ? "Get off now" : "Your stop is next"; content.body =  status["getOff"] as? Bool == true ? "You have arrived at your stop" : "Get off the bus soon"; content.sound = .default
            content.title = BusmapLocale.text(content.title)
            content.body = BusmapLocale.text(content.body)
            UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "go-near-\(index)", content: content, trigger: nil))
            if UserDefaults.standard.bool(forKey: "busmap-go-voice") { speech.speak(AVSpeechUtterance(string: content.title + ". " + BusmapLocale.guidance(title))) }
        }
        if #available(iOS 16.2, *) {
            let operatorName = (step["operator"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            // Stagecoach live trips may omit the operator, including GO started from a marker.
            let brand = operatorName.isEmpty || operatorName.lowercased().hasPrefix("stagecoach") ? "Stagecoach" : operatorName
            let routeBadge = personalRoutePalette[brand] ?? (status["routeBadge"] as? [String: String])
            let routeNumber = (step["line"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
            let content = ActivityContent(state: GOAttributes.ContentState(title: BusmapLocale.guidance(title), detail: BusmapLocale.usesGaelic ? BusmapLocale.guidance(status["hint"] as? String ?? "Open Busmap for guidance") : detail, source: status["source"] as? String ?? "Schedule", step: index + 1, total: steps.count, nextStop: status["nextStop"] as? String, stopsLeft: status["stopsLeft"] as? Int, etaMinutes: status["etaMinutes"] as? Int, leaveInMinutes: status["leaveInMinutes"] as? Int, etaSource: status["etaSource"] as? String, delayMinutes: status["delayMinutes"] as? Int, journeyProgress: status["journeyProgress"] as? Double, destinationArrival: status["destinationArrival"] as? String, routeNumber: routeNumber?.isEmpty == false ? routeNumber : nil, routeBadge: routeBadge), staleDate: Date().addingTimeInterval(90))
            publish(content)

        }
    }
    @available(iOS 16.2, *)
    private func publish(_ content: ActivityContent<GOAttributes.ContentState>) {
        let existing = Activity<GOAttributes>.activities.filter { $0.activityState == .active || $0.activityState == .stale }
        if let current = existing.first {
            activity = current
            activityStatus("Live Activity active")
            let previous=lastActivityState as? GOAttributes.ContentState
            let elapsed=Date().timeIntervalSince(lastActivityWrite)
            let important=previous?.step != content.state.step || previous?.title != content.state.title || previous?.nextStop != content.state.nextStop
                || previous?.routeBadge != content.state.routeBadge
            // Coalesce fluctuating GPS distance while keeping new stops and
            // get-off instructions immediate, and renew the stale deadline.
            guard important || (previous != content.state && elapsed >= 3) || elapsed >= 60 else {return}
            lastActivityState=content.state;lastActivityWrite=Date()
            activityUpdate?.cancel()
            activityUpdate = Task {
                guard !Task.isCancelled else { return }
                await current.update(content)
                for duplicate in existing.dropFirst() { await duplicate.end(nil, dismissalPolicy: .immediate) }
            }
            return
        }
        activity = nil
        guard ActivityAuthorizationInfo().areActivitiesEnabled else {
            activityStatus("Live Activities disabled in iOS Settings")
            return
        }
        let foreground = UIApplication.shared.applicationState == .active ||
          UIApplication.shared.connectedScenes.contains { $0.activationState == .foregroundActive }
        guard foreground else {
            activityStatus("Open Busmap to start the Live Activity")
            return
        }
        do {
            activity = try Activity.request(attributes: GOAttributes(journey: "Busmap GO"), content: content, pushType: nil)
            lastActivityState=content.state;lastActivityWrite=Date()
            activityStatus("Live Activity active")
        } catch {
            logger.error("Live Activity request failed: \(String(describing: error), privacy: .public)")
            activityStatus("Live Activity unavailable: " + error.localizedDescription)
        }
    }
    func end() {
        generation += 1; steps = []; timer?.invalidate(); timer = nil
        activityUpdate?.cancel(); activityUpdate = nil; lastActivityState=nil;lastActivityWrite = .distantPast; speech.stopSpeaking(at: .immediate)
        activityStatus("No active journey")
        location.stopUpdatingLocation(); location.allowsBackgroundLocationUpdates = false
        UserDefaults.standard.removeObject(forKey: "busmap-go-platform")
        let center = UNUserNotificationCenter.current(); center.removePendingNotificationRequests(withIdentifiers: (0..<100).map { "go-\($0)" })
        if #available(iOS 16.2, *) { let existing = Activity<GOAttributes>.activities; Task { for current in existing { await current.end(nil, dismissalPolicy: .immediate) } } }
        activity = nil
    }
}
@_cdecl("busmap_go_sync") func goSync(_ value: UnsafePointer<CChar>) {
    let payload = String(cString: value)
    Task { @MainActor in if payload == "null" { GOPlatform.shared.end() } else { GOPlatform.shared.start(payload) } }
}
