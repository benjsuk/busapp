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
    let controller:UIHostingController<NativeActionCard>
    init(title:String,icon:String,primary:Bool,index:UInt,width:CGFloat,tint:UIColor) {
        controller=UIHostingController(rootView:NativeActionCard(title:title,icon:icon,primary:primary,index:index,tint:Color(tint)))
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
    let view=NativeCardHost(title:object["title"] as? String ?? "",icon:object["icon"] as? String ?? "",primary:object["primary"] as? Bool ?? false,index:UInt(object["index"] as? Int ?? 0),width:object["width"] as? Double ?? 350,tint:tint)
    view.tag=10+(object["index"] as? Int ?? 0)
    return Unmanaged.passRetained(view).toOpaque()
}
