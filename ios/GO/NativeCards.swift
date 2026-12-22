import Foundation
import SwiftUI
import UIKit
@_silgen_name("busapp_native_action") private func nativeAction(_ index: UInt)

private struct NativeActionCard: View {
    let title:String
    let icon:String
    let primary:Bool
    let index:UInt
    let tint:Color
    var body:some View {
        Button { nativeAction(index) } label: {
            HStack(spacing:14) {
                if !icon.isEmpty {
                    Image(systemName:icon).font(.system(size:19,weight:.semibold)).frame(width:24)
                }
                let pieces=title.components(separatedBy:"   ")
                VStack(alignment:.leading,spacing:4) {
                    if pieces.count>1 {
                        Text(pieces[0].uppercased()).font(.caption2.weight(.bold)).foregroundStyle(primary ? Color.white.opacity(0.8) : Color.secondary)
                        Text(pieces.dropFirst().joined(separator:" ")).font(.body.weight(.medium)).foregroundStyle(primary ? Color.white : Color.primary)
                    } else {
                        Text(title).font(.body.weight(primary ? .semibold : .medium)).foregroundStyle(primary ? Color.white : Color.primary)
                    }
                }.frame(maxWidth:.infinity,alignment:.leading)
                if !primary {Image(systemName:"chevron.right").font(.system(size:11,weight:.bold)).foregroundStyle(.tertiary)}
            }.padding(.horizontal,16).padding(.vertical,16).frame(maxWidth:.infinity,minHeight:54,alignment:.leading)
             .foregroundStyle(primary ? Color.white : tint)
             .background(primary ? tint : Color(uiColor:.secondarySystemGroupedBackground),in:RoundedRectangle(cornerRadius:20,style:.continuous))
             .overlay(RoundedRectangle(cornerRadius:20).strokeBorder(Color.primary.opacity(primary ? 0 : 0.045),lineWidth:1))
             .contentShape(RoundedRectangle(cornerRadius:20))
        }.buttonStyle(.plain).accessibilityLabel(title)
    }
}
private final class NativeCardHost:UIView {
    let controller:UIHostingController<AnyView>
    init(content:AnyView,width:CGFloat) {
        controller=UIHostingController(rootView:content)
        super.init(frame:.zero)
        backgroundColor = .clear;controller.view.backgroundColor = .clear
        if #available(iOS 16.4, *) { controller.safeAreaRegions = [] }
        addSubview(controller.view)
        let size=controller.sizeThatFits(in:CGSize(width:width,height:10000))
        frame=CGRect(x:0,y:0,width:width,height:max(54,ceil(size.height)))
    }
    required init?(coder:NSCoder){fatalError("init(coder:) has not been implemented")}
    func update(content:AnyView,width:CGFloat) {
        controller.rootView=content
        let size=controller.sizeThatFits(in:CGSize(width:width,height:10000))
        frame.size=CGSize(width:width,height:max(54,ceil(size.height)))
        setNeedsLayout()
    }
    override func didMoveToSuperview() {
        super.didMoveToSuperview()
        if superview == nil {
            if controller.parent != nil {controller.willMove(toParent:nil);controller.removeFromParent()}
            return
        }
        var responder: UIResponder? = self
        while let next = responder?.next {
            if let parent=next as? UIViewController {
                if controller.parent !== parent {parent.addChild(controller);controller.didMove(toParent:parent)}
                break
            }
            responder=next
        }
    }
    override func layoutSubviews(){super.layoutSubviews();if controller.view.frame != bounds {controller.view.frame=bounds}}

}
@MainActor
private func cardContent(_ object:[String:Any],tint:UIColor)->AnyView {
    let index=UInt(object["index"] as? Int ?? 0)
    let content:AnyView
    if object["kind"] as? String == "planner" {
        content=AnyView(PlannerCard(data:object,index:index,tint:Color(tint)))
    } else if object["kind"] as? String == "settings" {
        content=AnyView(SettingsCard(data:object,index:index,tint:Color(tint)))
    } else if object["kind"] as? String == "departures" {
        content=AnyView(DepartureRows(data:object))
    } else if object["kind"] as? String == "timeline" {
        content=AnyView(RouteTimeline(data:object))
    } else if object["kind"] as? String == "goDashboard" {
        content=AnyView(GuideDashboard(data:object,index:index,tint:Color(tint)))
    } else if object["kind"] as? String == "goStats" {
        content=AnyView(GuideStatsCard(tint:Color(tint)))
    } else if object["kind"] as? String == "goExpand" {
        content=AnyView(Button { nativeAction(index) } label: {
            VStack(spacing:5) {
                Capsule().fill(Color.secondary.opacity(0.5)).frame(width:38,height:5)
                Text(object["title"] as? String ?? "").font(.caption.weight(.semibold))
            }.frame(maxWidth:.infinity,minHeight:36).contentShape(Rectangle())
        }.buttonStyle(.plain).gesture(DragGesture(minimumDistance:24).onEnded { value in
            let expanded=(object["title"] as? String) == "Collapse journey"
            if (value.translation.height < -24 && !expanded) || (value.translation.height > 24 && expanded) {nativeAction(index)}
        }))
    } else {
        content=AnyView(NativeActionCard(title:object["title"] as? String ?? "",icon:object["icon"] as? String ?? "",primary:object["primary"] as? Bool ?? false,index:index,tint:Color(tint)))
    }
    return content
}
@MainActor
@_cdecl("busmap_native_card")
func nativeCard(_ pointer:UnsafePointer<CChar>,_ tintPointer:UnsafeMutableRawPointer)->UnsafeMutableRawPointer {
    let object=(try? JSONSerialization.jsonObject(with:Data(String(cString:pointer).utf8))) as? [String:Any] ?? [:]
    let tint=Unmanaged<UIColor>.fromOpaque(tintPointer).takeUnretainedValue()
    let view=NativeCardHost(content:cardContent(object,tint:tint),width:object["width"] as? Double ?? 350)
    view.tag=10+(object["index"] as? Int ?? 0)
    return Unmanaged.passRetained(view).toOpaque()
}
@MainActor
@_cdecl("busmap_native_update")
func nativeUpdate(_ viewPointer:UnsafeMutableRawPointer,_ pointer:UnsafePointer<CChar>,_ tintPointer:UnsafeMutableRawPointer) {
    let view=Unmanaged<NativeCardHost>.fromOpaque(viewPointer).takeUnretainedValue()
    let object=(try? JSONSerialization.jsonObject(with:Data(String(cString:pointer).utf8))) as? [String:Any] ?? [:]
    let tint=Unmanaged<UIColor>.fromOpaque(tintPointer).takeUnretainedValue()
    view.update(content:cardContent(object,tint:tint),width:object["width"] as? Double ?? 350)
}



private struct PlannerCard: View {
    let data: [String:Any]
    let index: UInt
    let tint: Color
    private let ink = Color(red:0.10,green:0.18,blue:0.26)
    private let border = Color(red:0.88,green:0.90,blue:0.93)
    private var arriveBy: Bool { data["arriveBy"] as? Bool ?? false }
    private var leaveNow: Bool { data["now"] as? Bool ?? true }
    private func text(_ key:String) -> String { data[key] as? String ?? "" }
    private func action(_ offset:UInt,_ title:String,_ icon:String? = nil,selected:Bool = false,primary:Bool = false) -> some View {
        Button { nativeAction(index+offset) } label: {
            HStack(spacing:9) {
                if let icon { Image(systemName:icon).font(.body.weight(.semibold)) }
                Text(title).font(.body.weight(.semibold)).multilineTextAlignment(.center)
            }.frame(maxWidth:.infinity,minHeight:46)
                .foregroundStyle(primary ? Color.white : selected ? tint : ink)
                .background(primary ? tint : selected ? tint.opacity(0.10) : Color.white,in:RoundedRectangle(cornerRadius:14))
        }.buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
    private func endpoint(_ title:String,_ value:String,_ offset:UInt) -> some View {
        Button { nativeAction(index+offset) } label: {
            VStack(alignment:.leading,spacing:4) {
                Text(title).font(.subheadline).foregroundStyle(.secondary)
                Text(value).font(.body.weight(.semibold)).foregroundStyle(ink)
            }.frame(maxWidth:.infinity,minHeight:60,alignment:.leading).contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityLabel(title+", "+value)
    }
    var body: some View {
        VStack(alignment:.leading,spacing:15) {
            HStack(spacing:16) {
                VStack(spacing:0) {
                    Circle().strokeBorder(tint,lineWidth:3).frame(width:10,height:10)
                    Rectangle().fill(border).frame(width:2,height:54)
                    RoundedRectangle(cornerRadius:3).strokeBorder(Color.orange,lineWidth:3).frame(width:10,height:10)
                }.accessibilityHidden(true)
                VStack(spacing:0) {
                    endpoint("From",text("from"),0)
                    Divider()
                    endpoint("To",text("to"),1)
                }
                Button { nativeAction(index+2) } label: {
                    Image(systemName:"arrow.up.arrow.down").font(.title3.weight(.semibold))
                        .foregroundStyle(ink).frame(width:44,height:44)
                        .background(border.opacity(0.5),in:Circle())
                }.buttonStyle(.plain).accessibilityLabel("Swap places")
            }.padding(15).background(.white,in:RoundedRectangle(cornerRadius:20))
                .overlay(RoundedRectangle(cornerRadius:20).strokeBorder(border,lineWidth:1))
            HStack(spacing:4) {
                action(3,"Leave after",selected:!arriveBy)
                action(4,"Arrive by",selected:arriveBy)
            }.padding(4).background(border,in:RoundedRectangle(cornerRadius:17))
            HStack(spacing:9) {
                if !arriveBy {action(5,"Leave now","clock",selected:leaveNow)}
                action(6,leaveNow ? "Leave later" : text("time"),"clock",selected:!leaveNow).accessibilityIdentifier("Journey time")
            }
            action(7,"Find journeys","magnifyingglass",primary:true)
            if let places=data["places"] as? [[String:Any]], !places.isEmpty {
                Text("Saved destinations").font(.headline).foregroundStyle(.secondary).padding(.top,5)
                VStack(spacing:0) {
                    ForEach(places.indices,id:\.self) { i in
                        if i>0 {Divider()}
                        Button {nativeAction(index+9+UInt(i))} label: {
                            HStack(spacing:14) {
                                Image(systemName:"heart").foregroundStyle(tint)
                                Text(places[i]["title"] as? String ?? "Saved place").foregroundStyle(ink)
                                Spacer()
                            }.font(.body.weight(.semibold)).padding(14).frame(minHeight:48)
                        }.buttonStyle(.plain)
                    }
                }.background(.white,in:RoundedRectangle(cornerRadius:20)).overlay(RoundedRectangle(cornerRadius:20).strokeBorder(border,lineWidth:1))
            }
            action(8,"Save this journey","heart")
        }.padding(.vertical,3)
    }
}


private struct GuideStatsCard: View {
    let tint: Color
    private func stat(_ label:String,_ value:String) -> some View {
        VStack(alignment:.leading,spacing:4) {
            Text(label).font(.caption).foregroundStyle(.secondary)
            Text(value).font(.subheadline.weight(.semibold)).foregroundStyle(Color(red:0.10,green:0.18,blue:0.26)).lineLimit(2)
        }.frame(maxWidth:.infinity,minHeight:44,alignment:.leading).padding(9)
         .background(Color(red:0.94,green:0.96,blue:0.98),in:RoundedRectangle(cornerRadius:12))
    }
    var body: some View {
        TimelineView(.periodic(from:.now,by:2)) { _ in
            let status = (UserDefaults.standard.string(forKey:"busmap-go-status").flatMap { try? JSONSerialization.jsonObject(with:Data($0.utf8)) } as? [String:Any]) ?? [:]
            let delay=status["delayMinutes"] as? Int
            VStack(alignment:.leading,spacing:8) {
                Text(status["hint"] as? String ?? "Tracking your journey…").font(.caption).foregroundStyle(.secondary).lineLimit(2)
                HStack(spacing:8) {
                    stat("Current",status["currentStop"] as? String ?? "—")
                    stat("Next",status["nextStop"] as? String ?? "—")
                }
                HStack(spacing:8) {
                    stat("Stops left",(status["stopsLeft"] as? Int).map(String.init) ?? "—")
                    stat(status["etaSource"] as? String == "Scheduled" ? "Scheduled ETA" : "ETA",(status["etaMinutes"] as? Int).map { "\($0) min" } ?? "—")
                    stat("Delay",delay.map { $0 == 0 ? "On time" : "\(abs($0)) min \($0 > 0 ? "late" : "early")" } ?? "Unknown")
                }
            }.padding(12).background(.white,in:RoundedRectangle(cornerRadius:16))
        }.frame(minHeight:170)
    }
}


private let busmapInk = Color(red:0.10,green:0.18,blue:0.26)
private let busmapBorder = Color(red:0.88,green:0.90,blue:0.93)
private struct SettingsCard: View {
    let data:[String:Any]
    let index:UInt
    let tint:Color
    @State private var serverVersion="Checking…"
    private var prefs:[String:Any] {data["prefs"] as? [String:Any] ?? [:]}
    private let accents:[Color] = [.init(red:0.08,green:0.34,blue:0.67),.init(red:0.51,green:0.23,blue:0.53),.init(red:0,green:0.45,blue:0.39),.init(red:0.91,green:0.459,blue:0.0745),.init(red:0.27,green:0.34,blue:0.43)]
    private func choice(_ name:String,_ offset:UInt,_ selected:Bool,_ dot:Color?=nil) -> some View {
        Button {nativeAction(index+offset)} label: {
            HStack(spacing:5) {
                if let dot {Circle().fill(dot).frame(width:12,height:12)}
                Text(name).font(.subheadline.weight(.semibold))
            }.foregroundStyle(selected ? tint : busmapInk).frame(maxWidth:.infinity,minHeight:46)
             .background(selected ? tint.opacity(0.10) : Color.white,in:RoundedRectangle(cornerRadius:14))
             .overlay(RoundedRectangle(cornerRadius:14).strokeBorder(selected ? tint : busmapBorder,lineWidth:selected ? 1.5 : 1))
        }.buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
    private func toggle(_ name:String,_ key:String,_ offset:UInt) -> some View {
        Toggle(name,isOn:Binding(get:{prefs[key] as? Bool ?? false},set:{_ in nativeAction(index+offset)}))
            .font(.body.weight(.medium)).foregroundStyle(busmapInk).tint(tint).padding(14)
    }
    var body: some View {
        VStack(alignment:.leading,spacing:20) {
            Text("Map style").font(.headline).foregroundStyle(.secondary)
            HStack(spacing:8) {ForEach(0..<3,id:\.self){i in choice(["Calm","Detailed","Satellite"][i],UInt(i),(prefs["style"] as? Int ?? 0)==i)}}
            Text("Accent colour").font(.headline).foregroundStyle(.secondary)
            LazyVGrid(columns:[GridItem(.flexible()),GridItem(.flexible()),GridItem(.flexible())],spacing:8) {
                ForEach(0..<5,id:\.self){i in choice(["Ocean","Plum","Forest","Trump","Slate"][i],UInt(i+3),(prefs["accent"] as? Int ?? 0)==i,accents[i])}
            }
            Text("Preferences").font(.headline).foregroundStyle(.secondary)
            VStack(spacing:0) {
                toggle("Find my location on launch","auto",8)
                Divider()
                toggle("Show last known buses","stale",9)
                Divider()
                toggle("Direct journeys only","direct",10)
            }.background(.white,in:RoundedRectangle(cornerRadius:20)).overlay(RoundedRectangle(cornerRadius:20).strokeBorder(busmapBorder,lineWidth:1))
            Text("Grey markers show last known positions. Times use the UK local time zone.").font(.footnote).foregroundStyle(.secondary)
            VStack(alignment:.leading,spacing:10) {
                Text("App version "+(Bundle.main.object(forInfoDictionaryKey:"CFBundleShortVersionString") as? String ?? "Unknown")+" (build "+(Bundle.main.object(forInfoDictionaryKey:"CFBundleVersion") as? String ?? "Unknown")+")")
                Text("Server version "+serverVersion)
            }.font(.footnote).foregroundStyle(.secondary)
            HStack(spacing:24) {
                Link("Support",destination:URL(string:"https://busapp.benjs.uk/support.html")!).frame(minHeight:44)
                Link("Privacy policy",destination:URL(string:"https://busapp.benjs.uk/privacy.html")!).frame(minHeight:44)
            }.font(.subheadline.weight(.semibold)).tint(tint)
            Text("By BenJS.uk · dev@benjs.uk").font(.footnote).foregroundStyle(.secondary)
        }.task {
            do {
                let request=URLRequest(url:URL(string:"https://busapp.benjs.uk/api/version")!,cachePolicy:.reloadIgnoringLocalCacheData,timeoutInterval:5)
                let (bytes,response)=try await URLSession.shared.data(for:request)
                guard (response as? HTTPURLResponse)?.statusCode==200,
                      let object=try JSONSerialization.jsonObject(with:bytes) as? [String:Any],let version=object["version"] as? String,
                      version.range(of:"^[0-9]+[.][0-9]+[.][0-9]+$",options:.regularExpression) != nil else{throw URLError(.badServerResponse)}
                serverVersion=version
            }catch{serverVersion="Unavailable · offline"}
        }
    }
}
@_silgen_name("busapp_departure_action") private func departureAction(_ index:UInt)
private func routeColour(_ raw:String) -> Color {
    let value = UInt32(raw.trimmingCharacters(in:CharacterSet(charactersIn:"#")),radix:16) ?? 0x1456ac
    return Color(red:Double((value >> 16)&255)/255,green:Double((value >> 8)&255)/255,blue:Double(value&255)/255)
}
private struct DepartureRows:View {
    let data:[String:Any]
    var body: some View {
        let rows=data["rows"] as? [[String:Any]] ?? []
        VStack(spacing:0) {
            if rows.isEmpty {Text("No upcoming departures").foregroundStyle(.secondary).padding()}
            ForEach(rows.indices,id:\.self) { i in
                let row=rows[i]
                let line=row["line"] as? String ?? ""
                let status=row["status"] as? String ?? "Scheduled"
                let time=row["time"] as? String ?? ""
                Button {departureAction(UInt(i))} label: {
                    HStack(spacing:12) {
                        Text(line).font(.headline.bold()).foregroundStyle(routeColour(row["foreground"] as? String ?? "#192d43")).frame(minWidth:42,minHeight:32)
                            .background(routeColour(row["colour"] as? String ?? "#ffae00"),in:RoundedRectangle(cornerRadius:10))
                        VStack(alignment:.leading,spacing:4) {
                            Text(row["destination"] as? String ?? "Bus service").font(.subheadline.weight(.semibold)).foregroundStyle(busmapInk)
                            Text(status).font(.caption).foregroundStyle(.secondary)
                        }.frame(maxWidth:.infinity,alignment:.leading)
                        Text(time).font(.subheadline.weight(.bold)).foregroundStyle(.secondary).multilineTextAlignment(.trailing)
                        Image(systemName:"chevron.right").font(.caption.weight(.bold)).foregroundStyle(.secondary)
                    }.padding(.vertical,8).padding(.horizontal,8).contentShape(Rectangle())
                }.buttonStyle(.plain)
                Divider()
            }
        }
    }
}
@_silgen_name("busapp_route_stop_action") private func routeStopAction(_ index:UInt)
private struct RouteTimeline:View {
    let data:[String:Any]
    var body: some View {
        let rows=data["rows"] as? [[String:Any]] ?? []
        let focus=data["focus"] as? Int ?? 0
        let next=data["next"] as? Int ?? 0
        let ink=routeColour(data["colour"] as? String ?? "#1456ac")
        VStack(spacing:0) {
            ForEach(rows.indices,id:\.self) { i in
                let row=rows[i]
                let highlighted=i==focus
                Button {routeStopAction(UInt(i))} label: {
                HStack(spacing:10) {
                    ZStack {
                        Rectangle().fill(i<next ? Color.gray.opacity(0.4) : ink).frame(width:3)
                        Circle().fill(highlighted ? ink : Color.white).overlay(Circle().strokeBorder(ink,lineWidth:2)).frame(width:12,height:12)
                    }.frame(width:20)
                    VStack(alignment:.leading,spacing:4) {
                        if highlighted {Text(i==next ? "Next stop" : "Selected stop").font(.caption.weight(.semibold)).foregroundStyle(ink)}
                        Text(row["name"] as? String ?? "").font(.subheadline.weight(.semibold)).foregroundStyle(busmapInk)
                    }.frame(maxWidth:.infinity,alignment:.leading)
                    let rawTime=row["time"] as? String ?? ""
                    let compact = !rawTime.contains(" interpolated") && !rawTime.contains(" scheduled") && !rawTime.contains("est.")
                    let parts=rawTime.replacingOccurrences(of:" interpolated",with:"").replacingOccurrences(of:" scheduled",with:"").components(separatedBy:" · ")
                    VStack(alignment:.trailing,spacing:3) {
                        let time=compact ? (parts.first ?? "") : (parts.count>1 && parts[1].hasPrefix("est. ") ? parts[1].replacingOccurrences(of:"est. ",with:"~") : (parts.first ?? ""))
                        let status=compact ? (parts.count>1 ? parts[1] : nil) : (parts.count>2 ? parts[2] : nil)
                        Text(time).font(.subheadline.weight(.bold)).foregroundStyle(busmapInk)
                        if let status {Text(status).font(.caption.weight(.semibold)).foregroundStyle(status.contains("late") ? Color(red:0.65,green:0.25,blue:0.12) : Color.secondary)}
                    }.multilineTextAlignment(.trailing).frame(minWidth:64,alignment:.trailing)
                }.frame(minHeight:44).padding(.horizontal,6)
                 .background(highlighted ? ink.opacity(0.10) : Color.clear,in:RoundedRectangle(cornerRadius:12))
                }.buttonStyle(.plain)
            }
        }
    }
}


private struct GuideDashboard: View {
    let data:[String:Any]
    let index:UInt
    let tint:Color
    private var expanded:Bool {data["expanded"] as? Bool ?? false}
    private var current:Int {data["current"] as? Int ?? 0}
    private var steps:[[String:Any]] {data["steps"] as? [[String:Any]] ?? []}
    private var step:[String:Any] {data["step"] as? [String:Any] ?? [:]}
    private func metric(_ label:String,_ value:String) -> some View {
        VStack(alignment:.leading,spacing:3) {
            Text(label).font(.caption).foregroundStyle(.secondary)
            Text(value).font(.system(.title3,design:.rounded).weight(.bold)).foregroundStyle(busmapInk).lineLimit(1).minimumScaleFactor(0.7)
        }.frame(maxWidth:.infinity,alignment:.leading).padding(9).background(tint.opacity(0.07),in:RoundedRectangle(cornerRadius:12))
    }
    private func control(_ icon:String,_ name:String,_ offset:UInt) -> some View {
        Button {nativeAction(index+offset)} label: {Image(systemName:icon).font(.body.weight(.semibold)).foregroundStyle(busmapInk).frame(width:44,height:44).background(Color(red:0.94,green:0.95,blue:0.97),in:Circle())}
            .buttonStyle(.plain).accessibilityLabel(name)
    }
    var body: some View {
        TimelineView(.periodic(from:.now,by:2)) { _ in
            let status=(UserDefaults.standard.string(forKey:"busmap-go-status").flatMap{try? JSONSerialization.jsonObject(with:Data($0.utf8))} as? [String:Any]) ?? [:]
            let delay=status["delayMinutes"] as? Int
            VStack(alignment:.leading,spacing:10) {
                VStack(spacing:5) {
                    Button {nativeAction(index)} label: {
                         Capsule().fill(busmapInk.opacity(0.45)).frame(width:42,height:5).frame(maxWidth:.infinity,minHeight:20).contentShape(Rectangle())
                    }.buttonStyle(.plain).accessibilityLabel(expanded ? "Collapse journey":"Expand journey")
                    HStack {
                        Text("GO").font(.caption.bold()).padding(.horizontal,10).padding(.vertical,5).foregroundStyle(.white).background(tint,in:Capsule())
                        Text("Step \(min(current+1,steps.count)) of \(steps.count)").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                        Spacer()
                        control((data["voice"] as? Bool ?? false) ? "speaker.wave.2.fill":"speaker.slash","Toggle sound",1)
                        control("xmark","End journey",2)
                    }
                }.contentShape(Rectangle()).gesture(DragGesture(minimumDistance:15).onEnded{v in
                    if (v.translation.height < -20 && !expanded)||(v.translation.height > 20 && expanded){nativeAction(index)}
                }).accessibilityAction(named:Text(expanded ? "Collapse journey":"Expand journey")){nativeAction(index)}
                if step.isEmpty {
                    Text("You've arrived").font(.title2.bold()).foregroundStyle(busmapInk)
                } else {
                    Text(status["headline"] as? String ?? step["title"] as? String ?? "Journey").font(.title2.weight(.bold)).foregroundStyle(busmapInk).lineLimit(expanded ? nil : 2)
                    Text(step["detail"] as? String ?? "").font(.subheadline).foregroundStyle(.secondary).lineLimit(2)
                    HStack(spacing:8) {
                        metric("Stops left",(status["stopsLeft"] as? Int).map(String.init) ?? "—")
                        metric(status["etaSource"] as? String == "Scheduled" ? "Scheduled ETA" : "ETA",(status["etaMinutes"] as? Int).map{"\($0)m"} ?? "—")
                        metric("Delay",delay.map{$0==0 ? "On time":"\(abs($0))m \($0>0 ? "late":"early")"} ?? "—")
                    }
                    VStack(alignment:.leading,spacing:5) {
                        Label(status["currentStop"] as? String ?? "Current stop —",systemImage:"circle").font(.caption).foregroundStyle(.secondary).lineLimit(1)
                        Label(status["nextStop"] as? String ?? ((step["point"] as? [String:Any])?["title"] as? String ?? "Next stop —"),systemImage:"arrow.down.circle.fill").font(.subheadline.weight(.semibold)).foregroundStyle(tint).lineLimit(1)
                    }.frame(minHeight:42,alignment:.leading)
                    Text(status["hint"] as? String ?? "Tracking your journey…").font(.caption).foregroundStyle(.secondary).lineLimit(expanded ? nil : 2)
                }
                Button {nativeAction(index+3)} label: {
                    Text(step["action"] as? String ?? "Finish journey").font(.body.weight(.semibold)).foregroundStyle(.white).frame(maxWidth:.infinity,minHeight:46).background(tint,in:RoundedRectangle(cornerRadius:15))
                }.buttonStyle(.plain)
                if let next=steps.dropFirst(current+1).first(where:{$0["mode"] as? String == "board"}) {
                    Label(next["title"] as? String ?? "Change buses",systemImage:"arrow.triangle.turn.up.right.circle").font(.caption.weight(.semibold)).foregroundStyle(tint).lineLimit(1)
                }
                if let departures=data["later"] as? [String],!departures.isEmpty {
                    HStack(spacing:6) {
                        Text("Later").font(.caption).foregroundStyle(.secondary)
                        ForEach(departures,id:\.self){time in Text(time).font(.caption.weight(.semibold)).foregroundStyle(tint).padding(6).background(tint.opacity(0.08),in:RoundedRectangle(cornerRadius:8))}
                    }
                }
                if expanded {
                    if current>0 {Button("Previous step"){nativeAction(index+4)}.font(.subheadline.weight(.semibold)).tint(tint)}
                    Divider()
                    Text("Journey timeline").font(.headline).foregroundStyle(busmapInk)
                    ForEach(steps.indices,id:\.self) { i in
                        HStack(alignment:.top,spacing:10) {
                            Image(systemName:i<current ? "checkmark.circle.fill":i==current ? "largecircle.fill.circle":"circle").foregroundStyle(i<=current ? tint : Color.secondary)
                            VStack(alignment:.leading,spacing:4) {
                                Text(steps[i]["title"] as? String ?? "").font(.subheadline.weight(.semibold))
                                Text(steps[i]["detail"] as? String ?? "").font(.caption).foregroundStyle(.secondary)
                            }
                        }.frame(maxWidth:.infinity,alignment:.leading).padding(8)
                         .background(i==current ? tint.opacity(0.08):Color.clear,in:RoundedRectangle(cornerRadius:10))
                    }
                    Text(UserDefaults.standard.string(forKey:"busmap-go-activity-status") ?? "").font(.caption).foregroundStyle(.secondary)
                }
            }.padding(4)
        }
    }
}
