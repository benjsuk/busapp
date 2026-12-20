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
    override func layoutSubviews(){super.layoutSubviews();controller.view.frame=bounds}
}
@MainActor
@_cdecl("busmap_native_card")
func nativeCard(_ pointer:UnsafePointer<CChar>,_ tintPointer:UnsafeMutableRawPointer)->UnsafeMutableRawPointer {
    let data=Data(String(cString:pointer).utf8)
    let object=(try? JSONSerialization.jsonObject(with:data)) as? [String:Any] ?? [:]
    let tint=Unmanaged<UIColor>.fromOpaque(tintPointer).takeUnretainedValue()
    let index=UInt(object["index"] as? Int ?? 0)
    let content:AnyView
    if object["kind"] as? String == "planner" {
        content=AnyView(PlannerCard(data:object,index:index,tint:Color(tint)))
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
    let view=NativeCardHost(content:content,width:object["width"] as? Double ?? 350)
    view.tag=10+(object["index"] as? Int ?? 0)
    return Unmanaged.passRetained(view).toOpaque()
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
                action(6,leaveNow ? "Leave later" : text("time"),"clock",selected:!leaveNow)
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
                    stat("ETA",(status["etaMinutes"] as? Int).map { "\($0) min" } ?? "—")
                    stat("Delay",delay.map { $0 == 0 ? "On time" : "\(abs($0)) min \($0 > 0 ? "late" : "early")" } ?? "Unknown")
                }
            }.padding(12).background(.white,in:RoundedRectangle(cornerRadius:16))
        }.frame(minHeight:170)
    }
}
