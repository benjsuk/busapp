import UIKit
import MapKit

@objc(BusmapMarkerView)
final class BusmapMarkerView: MKAnnotationView {
    private let badge = CAShapeLayer()
    private let arrow = CAShapeLayer()
    private let selectionRing = CAShapeLayer()
    private let numberLabel = UILabel()
    private let vehicleIcon = UIImageView(image: UIImage(systemName:"bus.fill",withConfiguration:UIImage.SymbolConfiguration(pointSize:12,weight:.semibold)))

    override init(annotation: MKAnnotation?, reuseIdentifier: String?) {
        super.init(annotation:annotation,reuseIdentifier:reuseIdentifier)
        backgroundColor = .clear
        clipsToBounds = false
        canShowCallout = false
        collisionMode = .rectangle
        layer.addSublayer(badge)
        layer.addSublayer(arrow)
        layer.addSublayer(selectionRing)
        vehicleIcon.contentMode = .center
        vehicleIcon.isUserInteractionEnabled=false
        numberLabel.font = UIFont.systemFont(ofSize:14,weight:.bold)
        numberLabel.textAlignment = .center
        numberLabel.adjustsFontSizeToFitWidth = true
        numberLabel.minimumScaleFactor = 0.8
        numberLabel.isUserInteractionEnabled=false
        addSubview(vehicleIcon)
        addSubview(numberLabel)
    }
    required init?(coder:NSCoder) { fatalError("init(coder:) has not been implemented") }

    func configure(_ data:[String:Any]) {
        let line=data["line"] as? String ?? ""
        let stop=line.isEmpty
        let width:CGFloat=stop ? 19 : max(48,CGFloat(line.count)*9+27)
        let height:CGFloat=stop ? 19 : 31
        let ink=UIColor(hex:data["colour"] as? String ?? "#067877")
        let foreground=UIColor(hex:data["text"] as? String ?? "#ffffff")
        let estimated=data["estimated"] as? Bool ?? false
        let stale=data["stale"] as? Bool ?? false
        bounds=CGRect(x:0,y:0,width:width,height:height)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let path=UIBezierPath(roundedRect:bounds.insetBy(dx:1,dy:1),cornerRadius:stop ? height/2 : 9)
        badge.path=path.cgPath
        badge.fillColor=(stop ? UIColor.white : ink).cgColor
        badge.strokeColor=(stop ? UIColor(hex:"#307575") : estimated ? UIColor.black : UIColor.white).cgColor
        badge.lineWidth=stop ? 3 : estimated ? 1.5 : 2
        badge.lineDashPattern=estimated ? [3,2] : nil
        badge.shadowPath=path.cgPath
        badge.shadowColor=UIColor.black.cgColor
        badge.shadowOpacity=0.22
        badge.shadowRadius=3
        badge.shadowOffset=CGSize(width:0,height:2)
        vehicleIcon.isHidden=stop
        numberLabel.isHidden=stop
        vehicleIcon.frame=CGRect(x:6,y:0,width:14,height:height)
        numberLabel.frame=CGRect(x:23,y:0,width:width-28,height:height)
        vehicleIcon.tintColor=foreground
        numberLabel.textColor=foreground
        numberLabel.text=line
        arrow.isHidden=stop || data["bearing"] == nil || data["bearing"] is NSNull
        if let bearing=data["bearing"] as? Double {
            let theta=CGFloat(bearing) * .pi / 180
            let radius=min(width/2/max(abs(sin(theta)),0.0001),height/2/max(abs(cos(theta)),0.0001))
            let center=CGPoint(x:width/2,y:height/2)
            let tip=CGPoint(x:center.x+sin(theta)*(radius+8),y:center.y-cos(theta)*(radius+8))
            let base=CGPoint(x:center.x+sin(theta)*(radius-2),y:center.y-cos(theta)*(radius-2))
            let p=UIBezierPath()
            p.move(to:tip);p.addLine(to:CGPoint(x:base.x+cos(theta)*6,y:base.y+sin(theta)*6));p.addLine(to:CGPoint(x:base.x-cos(theta)*6,y:base.y-sin(theta)*6));p.close()
            arrow.path=p.cgPath
            arrow.fillColor=ink.cgColor
            arrow.strokeColor=UIColor.white.cgColor
            arrow.lineWidth=1.4
        }
        alpha=stale ? 0.65 : estimated ? 0.78 : 1
        updateSelectionRing()
        CATransaction.commit()
        let destination=(annotation?.title ?? nil) ?? ""
        accessibilityLabel=stop ? (destination.isEmpty ? "Bus stop" : destination) : "Bus \(line), \(destination)"
        isAccessibilityElement=true
        accessibilityTraits = .button
    }
    override func setSelected(_ selected: Bool, animated: Bool) {
        super.setSelected(selected,animated:animated)
        updateSelectionRing()
    }
    private func updateSelectionRing() {
        selectionRing.isHidden = !isSelected
        let rect=bounds.insetBy(dx:-4,dy:-4)
        selectionRing.path=UIBezierPath(roundedRect:rect,cornerRadius:bounds.height<24 ? rect.height/2 : 13).cgPath
        selectionRing.fillColor=UIColor.clear.cgColor
        selectionRing.strokeColor=UIColor(red:0.31,green:0.46,blue:0.66,alpha:0.60).cgColor
        selectionRing.lineWidth=3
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
