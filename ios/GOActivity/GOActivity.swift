import ActivityKit
import WidgetKit
import SwiftUI
@main
struct BusmapGOActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: GOAttributes.self) { context in
            VStack(alignment: .leading, spacing: 8) {
                Text("BUSMAP GO · \(context.state.step)/\(context.state.total)").font(.caption.bold()).foregroundStyle(.secondary)
                Text(context.state.title).font(.headline)
                Text(context.isStale ? "Open Busmap to refresh your journey" : context.state.detail).font(.subheadline)
                Text(context.state.source).font(.caption).foregroundStyle(.secondary)
            }.padding().foregroundStyle(.black).activityBackgroundTint(.white).activitySystemActionForegroundColor(.black)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) { Text("GO").bold() }
                DynamicIslandExpandedRegion(.trailing) { Text("\(context.state.step)/\(context.state.total)") }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading) { Text(context.state.title).bold(); Text(context.isStale ? "Open Busmap to refresh" : context.state.detail).font(.caption) }
                }
            } compactLeading: { Text("GO") } compactTrailing: { Image(systemName: "bus.fill") }
              minimal: { Image(systemName: "bus.fill") }
        }
    }
}
