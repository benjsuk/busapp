import ActivityKit
import WidgetKit
import SwiftUI

private struct JourneySummary: View {
    let state: GOAttributes.ContentState
    let stale: Bool
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(state.title).font(.headline).lineLimit(2)
            if stale {
                Text("Open Busmap to refresh").font(.caption).foregroundStyle(.secondary)
            } else if let next = state.nextStop {
                Text("Next · " + next).font(.subheadline).lineLimit(2)
            } else {
                Text(state.detail).font(.caption).lineLimit(2)
            }
            HStack(spacing: 12) {
                if let left = state.stopsLeft { Label("\(left) stops", systemImage: "mappin.circle") }
                if let eta = state.etaMinutes { Label("\(eta) min" + (state.etaSource == "Scheduled" ? " sched." : ""), systemImage: "clock") }
                if let delay = state.delayMinutes {
                    Text(delay == 0 ? "On time" : "\(abs(delay)) min \(delay > 0 ? "late" : "early")")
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
                    Spacer()
                    Text("\(context.state.step)/\(context.state.total)").font(.caption.monospacedDigit())
                }
                JourneySummary(state: context.state, stale: context.isStale)
                ProgressView(value: Double(context.state.step), total: Double(max(1,context.state.total))).tint(.blue)
            }.padding(16).foregroundStyle(Color(red:0.10,green:0.18,blue:0.26))
                .activityBackgroundTint(.white).activitySystemActionForegroundColor(.black)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { Label("GO",systemImage:"location.fill").font(.caption.bold()) }
                DynamicIslandExpandedRegion(.trailing) { Text("\(context.state.step)/\(context.state.total)").font(.caption.monospacedDigit()) }
                DynamicIslandExpandedRegion(.bottom) { JourneySummary(state: context.state, stale: context.isStale) }
            } compactLeading: { Image(systemName: "bus.fill") }
              compactTrailing: { if let eta = context.state.etaMinutes { Text("\(eta)m").monospacedDigit() } else { Text("GO") } }
              minimal: { Image(systemName: "bus.fill") }
        }
    }
}
