import SwiftUI
import MapKit

private struct MarkerDesign: View {
    var line: String
    var ink: Color
    var foreground: Color
    var bearing: Double?
    var estimated: Bool
    var stale: Bool
    var width: CGFloat
    var body: some View {
        Group {
            if line.isEmpty {
                Circle().fill(.white).overlay(Circle().strokeBorder(Color(red:0.025,green:0.47,blue:0.47),lineWidth:3))
            } else {
                HStack(spacing:4) {
                    Image(systemName:"bus.fill").font(.system(size:12,weight:.semibold))
                    Text(line).font(.system(size:14,weight:.bold,design:.rounded)).lineLimit(1).minimumScaleFactor(0.8)
                }.foregroundStyle(foreground).frame(width:width,height:31)
                 .background(ink,in:RoundedRectangle(cornerRadius:10))
                 .overlay(RoundedRectangle(cornerRadius:10).strokeBorder(estimated ? Color.black : Color.white,style:StrokeStyle(lineWidth:estimated ? 1.5 : 2,dash:estimated ? [3,2] : [])))
                 .overlay {
                     if let bearing {
                         GeometryReader { proxy in
                             Image(systemName:"arrowtriangle.up.fill").font(.system(size:12,weight:.bold)).foregroundStyle(ink)
                              .shadow(color:.white,radius:1.2).shadow(color:.white,radius:1.2)
                              .position(x:proxy.size.width/2,y:-5)
                              .rotationEffect(.degrees(bearing),anchor:.center)
                         }.allowsHitTesting(false)
                     }
                 }
                 .opacity(stale ? 0.65 : estimated ? 0.78 : 1)
            }
        }.shadow(color:.black.opacity(0.22),radius:3,x:0,y:2)
    }
}

@objc(BusmapMarkerView)
final class BusmapMarkerView: MKAnnotationView {
    private var host: UIHostingController<MarkerDesign>?
    private let selectionRing = CAShapeLayer()
    override init(annotation: MKAnnotation?, reuseIdentifier: String?) {
        super.init(annotation:annotation,reuseIdentifier:reuseIdentifier)
        backgroundColor = .clear; clipsToBounds = false; centerOffset = .zero
        canShowCallout = false; collisionMode = .rectangle
    }
    required init?(coder:NSCoder) { fatalError("init(coder:) has not been implemented") }
    func configure(_ data:[String:Any]) {
        let line=data["line"] as? String ?? ""
        let width:CGFloat=line.isEmpty ? 19 : max(48,CGFloat(line.count)*9+27)
        let height:CGFloat=line.isEmpty ? 19 : 31
        let design=MarkerDesign(line:line,ink:Color(UIColor(hex:data["colour"] as? String ?? "#067877")),foreground:Color(UIColor(hex:data["text"] as? String ?? "#ffffff")),bearing:data["bearing"] as? Double,estimated:data["estimated"] as? Bool ?? false,stale:data["stale"] as? Bool ?? false,width:width)
        bounds=CGRect(x:0,y:0,width:width,height:height)
        if let host { host.rootView=design }
        else {let controller=UIHostingController(rootView:design);controller.view.backgroundColor = .clear;if #available(iOS 16.4, *) {controller.safeAreaRegions=[]};controller.view.isUserInteractionEnabled=false;addSubview(controller.view);host=controller}
        host?.view.frame=bounds
        updateSelectionRing()
        accessibilityLabel=line.isEmpty ? annotation?.title ?? "Bus stop" : "Bus \(line), \(annotation?.title ?? "")"
        isAccessibilityElement=true
    }
    override func setSelected(_ selected: Bool, animated: Bool) {
        super.setSelected(selected,animated:animated)
        updateSelectionRing()
    }
    private func updateSelectionRing() {
        selectionRing.removeFromSuperlayer()
        guard isSelected else { return }
        let rect=bounds.insetBy(dx:-4,dy:-4)
        selectionRing.path=UIBezierPath(roundedRect:rect,cornerRadius:bounds.height<24 ? rect.height/2 : 13).cgPath
        selectionRing.fillColor=UIColor.clear.cgColor
        selectionRing.strokeColor=UIColor(red:0.31,green:0.46,blue:0.66,alpha:0.60).cgColor
        selectionRing.lineWidth=3
        layer.addSublayer(selectionRing)
    }
    override func point(inside point:CGPoint,with event:UIEvent?)->Bool {
        bounds.insetBy(dx:-max(0,(44-bounds.width)/2),dy:-max(0,(44-bounds.height)/2)).contains(point)
    }
}
private extension UIColor {
    convenience init(hex:String) {
        let n=UInt32(hex.trimmingCharacters(in:CharacterSet(charactersIn:"#")),radix:16) ?? 0
        self.init(red:CGFloat((n>>16)&255)/255,green:CGFloat((n>>8)&255)/255,blue:CGFloat(n&255)/255,alpha:1)
    }
}
@MainActor
@_cdecl("busmap_marker_style")
func markerStyle(_ pointer:UnsafeMutableRawPointer,_ json:UnsafePointer<CChar>) {
    let view=Unmanaged<BusmapMarkerView>.fromOpaque(pointer).takeUnretainedValue()
    let payload=Data(String(cString:json).utf8)
    guard let data=try? JSONSerialization.jsonObject(with:payload) as? [String:Any] else {return}
    view.configure(data)
}
