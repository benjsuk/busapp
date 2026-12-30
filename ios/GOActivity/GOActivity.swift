import ActivityKit
import WidgetKit
import SwiftUI

private struct RouteBadge: View {
    let number: String
    let palette: [String: String]?

    private func colour(_ key: String, fallback: Color) -> Color {
        guard let hex = palette?[key], hex.count == 7, hex.hasPrefix("#"),
              let rgb = UInt32(hex.dropFirst(), radix: 16) else { return fallback }
        return Color(
            red: Double((rgb >> 16) & 255) / 255,
            green: Double((rgb >> 8) & 255) / 255,
            blue: Double(rgb & 255) / 255
        )
    }

    var body: some View {
        Text(number)
            .font(.caption2.weight(.bold))
            .lineLimit(1)
            .minimumScaleFactor(0.75)
            .padding(.horizontal, 4)
            .frame(minWidth: 20, maxWidth: 46, minHeight: 20)
            .fixedSize(horizontal: true, vertical: false)
            .foregroundStyle(colour("foreground", fallback: .primary))
            .background(colour("background", fallback: Color.primary.opacity(0.16)), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Color.primary.opacity(0.18)))
            .accessibilityLabel(BusmapLocale.text("Bus route %@", number))
    }
}

private struct JourneyProgress: View {
    let state: GOAttributes.ContentState
    private var progress: Double { min(1, max(0, state.journeyProgress ?? Double(max(0,state.step-1))/Double(max(1,state.total)))) }
    var body: some View {
        ProgressView(value: progress, total: 1).tint(.blue)
            .accessibilityLabel("Journey progress")
            .accessibilityValue(BusmapLocale.text("%d percent", Int(progress*100)))
    }
}

private struct JourneySummary: View {
    let state: GOAttributes.ContentState
    let stale: Bool
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(state.title).font(.headline).lineLimit(2)
            if stale {
                Text("Open Busmap to refresh").font(.caption).foregroundStyle(.secondary)
            } else if let next = state.nextStop {
                Text(BusmapLocale.text("Next · %@", next)).font(.subheadline).lineLimit(2)
            } else {
                Text(state.detail).font(.caption).lineLimit(2)
            }
            if let arrival = state.destinationArrival {
                Text(BusmapLocale.text("Arriving around %@", arrival)).font(.caption).foregroundStyle(.secondary)
            }
            HStack(spacing: 12) {
                if let left = state.stopsLeft { Label(BusmapLocale.text("%d stops", left), systemImage: "mappin.circle") }
                if let leave = state.leaveInMinutes { Label(leave == 0 ? BusmapLocale.text("Leave now") : BusmapLocale.text("Leave in %d min", leave), systemImage: "figure.walk") }
                else if let eta = state.etaMinutes { Label(BusmapLocale.text(state.etaSource == "Scheduled" ? "%d min scheduled" : "%d min", eta), systemImage: "clock") }
                if let delay = state.delayMinutes {
                    Text(delay == 0 ? BusmapLocale.text("On time") : BusmapLocale.text(delay > 0 ? "%d min late" : "%d min early", abs(delay)))
                }
            }.font(.caption.weight(.semibold)).lineLimit(1)
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
}

@main
struct BusmapGOActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: GOAttributes.self) { context in
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Label("Busmap GO", systemImage: "location.fill").font(.caption.bold()).foregroundStyle(.blue)
                    if let number = context.state.routeNumber { RouteBadge(number: number, palette: context.state.routeBadge) }
                    Spacer()
                    Text("\(context.state.step)/\(context.state.total)").font(.caption.monospacedDigit())
                }
                JourneySummary(state: context.state, stale: context.isStale)
                JourneyProgress(state: context.state)
            }.padding(16).foregroundStyle(Color(red:0.10,green:0.18,blue:0.26))
                .activityBackgroundTint(.white).activitySystemActionForegroundColor(.black)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    HStack(spacing: 6) {
                        Label("GO", systemImage: "location.fill").font(.caption.bold())
                        if let number = context.state.routeNumber { RouteBadge(number: number, palette: context.state.routeBadge) }
                    }
                }
                DynamicIslandExpandedRegion(.trailing) { Text("\(context.state.step)/\(context.state.total)").font(.caption.monospacedDigit()) }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 8) {
                        JourneySummary(state: context.state, stale: context.isStale)
                        JourneyProgress(state: context.state)
                    }
                }
            } compactLeading: { if let number = context.state.routeNumber { RouteBadge(number: number, palette: context.state.routeBadge) }
                else { Image(systemName: context.state.leaveInMinutes != nil ? "figure.walk" : "bus.fill") } }
              compactTrailing: { if let minutes = context.state.leaveInMinutes ?? context.state.etaMinutes { Text("\(minutes)m").monospacedDigit().accessibilityLabel(context.state.leaveInMinutes != nil ? BusmapLocale.text("Leave in %d minutes", minutes) : BusmapLocale.text("ETA %d minutes", minutes)) } else { Text("GO") } }
              minimal: { if let number = context.state.routeNumber { RouteBadge(number: number, palette: context.state.routeBadge) }
                else { Image(systemName: context.state.leaveInMinutes != nil ? "figure.walk" : "bus.fill") } }
        }
    }
}
