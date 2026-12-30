import UIKit
import SwiftUI
import Combine
import WebKit
import CoreLocation

// The experiment reuses the deployed Rust/WASM interface. Native services are
// exposed only to the top-level, first-party Busmap document.
@MainActor
final class WebShell: UIViewController, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler, UITabBarDelegate, @preconcurrency CLLocationManagerDelegate {
    private let home = URL(string:"https://busapp.benjs.uk/")!
    private let supporterStore = SupporterStore()
    private var supporterColours: AnyCancellable?
    private var routePalette: [String: [String: String]] = [:]
    private let location = CLLocationManager()
    private var webView:WKWebView!
    private var locationRequests:[Int:Bool] = [:]
    private var lastPosition:CLLocation?
    private let journeyKey = "busmap-shell-journey"
    private var loadingError = false
    private let tabBar = UITabBar()
    private let bottomBlur = UIVisualEffectView(effect: nil)
    private var bottomBlurStyle: UIBlurEffect.Style?
    private let blurMask = CAGradientLayer()
    private let tabNames = ["Map", "Plan", "Saved", "Settings"]

    override var preferredStatusBarStyle: UIStatusBarStyle {
        traitCollection.userInterfaceStyle == .dark ? .lightContent : .darkContent
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        location.delegate = self
        location.desiredAccuracy = kCLLocationAccuracyBest
        location.distanceFilter = kCLDistanceFilterNone
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .default()
        configuration.allowsInlineMediaPlayback = true
        let bundleVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "Unknown"
        #if BUSMAP_INTERNAL
        let appVersion = bundleVersion + "-internal"
        #else
        let appVersion = bundleVersion
        #endif
        let appInfo=["version":appVersion,
                     "build":Bundle.main.object(forInfoDictionaryKey:"CFBundleVersion") as? String ?? "Unknown"]
        if let data=try? JSONSerialization.data(withJSONObject:appInfo),let json=String(data:data,encoding:.utf8){
            configuration.userContentController.addUserScript(WKUserScript(source:"window.busmapNativeApp="+json,injectionTime:.atDocumentStart,forMainFrameOnly:true))
        }
        if BusmapLocale.usesGaelic {
            configuration.userContentController.addUserScript(WKUserScript(
                source: "if(location.origin==='https://busapp.benjs.uk')window.busmapNativeLanguage='gd'",
                injectionTime: .atDocumentStart, forMainFrameOnly: true))
        }
        configuration.userContentController.add(self, name:"busmapGO")
        configuration.userContentController.addUserScript(WKUserScript(source:"window.busmapNativeShare=true;window.busmapNativeEdgeToEdge=true",injectionTime:.atDocumentStart,forMainFrameOnly:true))
        configuration.userContentController.add(self, name:"busmapLocation")
        configuration.userContentController.add(self, name: "busmapTabs")
        configuration.userContentController.add(self, name: "busmapSupporter")
        configuration.userContentController.addUserScript(WKUserScript(source:Self.locationScript,injectionTime:.atDocumentStart,forMainFrameOnly:true))
        webView = WKWebView(frame:.zero,configuration:configuration)
        supporterColours = supporterStore.$subscribed.combineLatest(supporterStore.$colours)
            .debounce(for: .milliseconds(100), scheduler: RunLoop.main)
            .sink { [weak self] subscribed, colours in
                guard let self else { return }
                let palette = subscribed ? SupporterStore.routePalette(colours) : [:]
                guard palette != self.routePalette else { return }
                self.routePalette = palette
                GOPlatform.shared.personalRoutePalette = palette
                GOPlatform.shared.render()
                self.sendRoutePalette()
            }
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.allowsBackForwardNavigationGestures = false
        webView.scrollView.bounces = false
        webView.scrollView.contentInsetAdjustmentBehavior = .never
        webView.scrollView.pinchGestureRecognizer?.isEnabled = false
        webView.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(webView)
        NSLayoutConstraint.activate([
            webView.leadingAnchor.constraint(equalTo:view.leadingAnchor),
            webView.trailingAnchor.constraint(equalTo:view.trailingAnchor),
            webView.topAnchor.constraint(equalTo:view.topAnchor),
            webView.bottomAnchor.constraint(equalTo:view.bottomAnchor)
        ])
        installNativeTabs()
        NotificationCenter.default.addObserver(self,selector:#selector(foreground),name:UIApplication.didBecomeActiveNotification,object:nil)
        NotificationCenter.default.addObserver(self,selector:#selector(background),name:UIApplication.willResignActiveNotification,object:nil)
        NotificationCenter.default.addObserver(self,selector:#selector(foreground),name:UIScene.didActivateNotification,object:nil)
        NotificationCenter.default.addObserver(self,selector:#selector(background),name:UIScene.willDeactivateNotification,object:nil)
        let go=GOPlatform.shared
        go.webShellOwnsProgress=true
        if UserDefaults.standard.string(forKey:journeyKey) != nil,
           let saved=UserDefaults.standard.string(forKey:"busmap-go-platform") {
            go.start(saved)
        }
        loadHome()
        #if !BUSMAP_INTERNAL
        Task { await supporterStore.refreshEntitlement() }
        #endif
    }

    private func installNativeTabs() {
        updateBottomBlur()
        tabBar.delegate = self
        tabBar.items = zip(tabNames, ["map", "point.topleft.down.to.point.bottomright.curvepath", "heart", "slider.horizontal.3"])
            .enumerated().map { index, item in
                UITabBarItem(title: BusmapLocale.text(item.0), image: UIImage(systemName: item.1), tag: index)
            }
        if #unavailable(iOS 26) {
            let appearance = UITabBarAppearance()
            appearance.configureWithTransparentBackground()
            tabBar.standardAppearance = appearance
            tabBar.scrollEdgeAppearance = appearance
        }
        blurMask.colors = [UIColor.clear.cgColor, UIColor.black.cgColor, UIColor.black.cgColor]
        blurMask.locations = [0, 0.65, 1]
        bottomBlur.layer.mask = blurMask
        bottomBlur.isUserInteractionEnabled = false
        for overlay in [bottomBlur as UIView, tabBar as UIView] {
            overlay.isHidden = true
            overlay.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(overlay)
            NSLayoutConstraint.activate([
                overlay.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                overlay.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                overlay.bottomAnchor.constraint(equalTo: view.bottomAnchor)
            ])
        }
        NSLayoutConstraint.activate([
            tabBar.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -72),
            bottomBlur.topAnchor.constraint(equalTo: tabBar.topAnchor, constant: -24)
        ])
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        blurMask.frame = bottomBlur.bounds
    }

    override func traitCollectionDidChange(_ previousTraitCollection: UITraitCollection?) {
        super.traitCollectionDidChange(previousTraitCollection)
        if previousTraitCollection?.userInterfaceStyle != traitCollection.userInterfaceStyle {
            updateBottomBlur()
            setNeedsStatusBarAppearanceUpdate()
        }
    }

    private func updateBottomBlur() {
        // Resolve the material from the shell's appearance so the full-width
        // home indicator backdrop cannot inherit a light tint in Dark mode.
        let style: UIBlurEffect.Style = traitCollection.userInterfaceStyle == .dark
            ? .systemUltraThinMaterialDark : .systemUltraThinMaterialLight
        guard bottomBlurStyle != style else { return }
        bottomBlurStyle = style
        bottomBlur.effect = UIBlurEffect(style: style)
    }

    func tabBar(_ tabBar: UITabBar, didSelect item: UITabBarItem) {
        guard tabNames.indices.contains(item.tag) else { return }
        send("window.dispatchEvent(new CustomEvent('busmap-native-tab',{detail:",
             ["tab": tabNames[item.tag]], "}))")
    }

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        tabBar.isHidden = true
        bottomBlur.isHidden = true
    }

    private func loadHome(){
        loadingError=false
        let url=ProcessInfo.processInfo.arguments.contains("--demo") ? URL(string:"https://busapp.benjs.uk/?demo")! : home
        webView.load(URLRequest(url:url,cachePolicy:.reloadRevalidatingCacheData,timeoutInterval:25))
    }

    private func trusted(_ url:URL?) -> Bool {
        url?.scheme=="https" && url?.host==home.host
    }

    func webView(_ webView:WKWebView, decidePolicyFor navigationAction:WKNavigationAction, decisionHandler:@escaping (WKNavigationActionPolicy)->Void){
        let url=navigationAction.request.url
        if trusted(url){decisionHandler(.allow);return}
        if navigationAction.targetFrame?.isMainFrame==false && url?.scheme=="https" {decisionHandler(.allow);return}
        if navigationAction.targetFrame?.isMainFrame != false, let url, ["https","http","mailto","tel"].contains(url.scheme ?? "") {
            UIApplication.shared.open(url)
        }
        decisionHandler(.cancel)
    }

    func webView(_ webView:WKWebView, createWebViewWith configuration:WKWebViewConfiguration, for action:WKNavigationAction, windowFeatures:WKWindowFeatures)->WKWebView? {
        if let url=action.request.url {
            if trusted(url){webView.load(action.request)}
            else if ["http","https","mailto","tel"].contains(url.scheme ?? "") {UIApplication.shared.open(url)}
        }
        return nil
    }

    func webView(_ webView:WKWebView, didFinish navigation:WKNavigation!){loadingError=false;sendProgress();sendRoutePalette()}
    func webView(_ webView:WKWebView, didFailProvisionalNavigation navigation:WKNavigation!, withError error:Error){showError(error)}
    func webView(_ webView:WKWebView, didFail navigation:WKNavigation!, withError error:Error){showError(error)}
    func webViewWebContentProcessDidTerminate(_ webView:WKWebView){loadHome()}

    private func showError(_ error:Error){
        if (error as NSError).code == NSURLErrorCancelled || loadingError{return}
        loadingError=true
        let alert=UIAlertController(title:BusmapLocale.text("Busmap couldn’t load"),message:BusmapLocale.text("Check your internet connection and try again."),preferredStyle:.alert)
        alert.addAction(UIAlertAction(title:BusmapLocale.text("Retry"),style:.default){[weak self] _ in self?.loadHome()})
        present(alert,animated:true)
    }

    func webView(_ webView:WKWebView,runJavaScriptAlertPanelWithMessage message:String,initiatedByFrame frame:WKFrameInfo,completionHandler:@escaping ()->Void){
        let alert=UIAlertController(title:"Busmap",message:message,preferredStyle:.alert)
        alert.addAction(UIAlertAction(title:BusmapLocale.text("OK"),style:.default){_ in completionHandler()})
        present(alert,animated:true)
    }

    func webView(_ webView:WKWebView,runJavaScriptConfirmPanelWithMessage message:String,initiatedByFrame frame:WKFrameInfo,completionHandler:@escaping (Bool)->Void){
        let alert=UIAlertController(title:"Busmap",message:message,preferredStyle:.alert)
        alert.addAction(UIAlertAction(title:BusmapLocale.text("Cancel"),style:.cancel){_ in completionHandler(false)})
        alert.addAction(UIAlertAction(title:BusmapLocale.text("Confirm"),style:.default){_ in completionHandler(true)})
        present(alert,animated:true)
    }

    func webView(_ webView:WKWebView,runJavaScriptTextInputPanelWithPrompt prompt:String,defaultText:String?,initiatedByFrame frame:WKFrameInfo,completionHandler:@escaping (String?)->Void){
        let alert=UIAlertController(title:"Busmap",message:prompt,preferredStyle:.alert)
        alert.addTextField{$0.text=defaultText}
        alert.addAction(UIAlertAction(title:BusmapLocale.text("Cancel"),style:.cancel){_ in completionHandler(nil)})
        alert.addAction(UIAlertAction(title:BusmapLocale.text("OK"),style:.default){_ in completionHandler(alert.textFields?.first?.text)})
        present(alert,animated:true)
    }

    @objc private func foreground(){
        #if !BUSMAP_INTERNAL
        Task { await supporterStore.refreshEntitlement() }
        #endif
        GOPlatform.shared.webShellOwnsProgress=true
        if !locationRequests.isEmpty{enableLocation()}
        sendProgress()
    }
    @objc private func background(){
        GOPlatform.shared.webShellOwnsProgress=false
        location.stopUpdatingLocation()
    }

    private func sendRoutePalette() {
        send("window.busmapPersonalRoutePalette=", routePalette,
             ";document.dispatchEvent(new Event('busmap-route-palette'))")
    }

    private func sendProgress(){
        let defaults=UserDefaults.standard
        guard let id=defaults.string(forKey:journeyKey) else{return}
        let index=defaults.integer(forKey:"busmap-go-index")
        send("window.dispatchEvent(new CustomEvent('busmap-native-go',{detail:", ["id":id,"index":index],"}))")
    }

    private func send(_ prefix:String,_ value:Any,_ suffix:String){
        guard trusted(webView.url),let data=try? JSONSerialization.data(withJSONObject:value),let text=String(data:data,encoding:.utf8) else{return}
        webView.evaluateJavaScript(prefix+text+suffix,completionHandler:nil)
    }

    func userContentController(_ userContentController:WKUserContentController,didReceive message:WKScriptMessage){
        guard message.frameInfo.isMainFrame, trusted(message.frameInfo.request.url),
              let body=message.body as? [String:Any],let kind=body["kind"] as? String else{return}
        if message.name == "busmapSupporter" {
            guard kind == "open", trusted(webView.url), presentedViewController == nil else { return }
            let sheet = UIHostingController(rootView: SupporterView(store: supporterStore))
            sheet.modalPresentationStyle = .pageSheet
            present(sheet, animated: true)
            return
        }
        if message.name == "busmapTabs" {
            if kind == "appearance", let appearance = body["value"] as? String {
                switch appearance {
                case "light": overrideUserInterfaceStyle = .light
                case "dark": overrideUserInterfaceStyle = .dark
                case "system": overrideUserInterfaceStyle = .unspecified
                default: return
                }
                updateBottomBlur()
                if let accent = body["accent"] as? String, accent.count == 7, accent.hasPrefix("#"),
                   let rgb = UInt32(accent.dropFirst(), radix: 16) {
                    tabBar.tintColor = UIColor(
                        red: CGFloat((rgb >> 16) & 255) / 255,
                        green: CGFloat((rgb >> 8) & 255) / 255,
                        blue: CGFloat(rgb & 255) / 255, alpha: 1)
                }
                setNeedsStatusBarAppearanceUpdate()
                return
            }
            guard kind == "state", let tab = body["tab"] as? String,
                  let index = tabNames.firstIndex(of: tab), let visible = body["visible"] as? Bool else { return }
            tabBar.selectedItem = tabBar.items?[index]
            tabBar.isHidden = !visible
            bottomBlur.isHidden = !visible
            return
        }
        if message.name=="busmapLocation" {
            guard let id=body["id"] as? Int else{return}
            if kind=="clear"{locationRequests.removeValue(forKey:id);if locationRequests.isEmpty{location.stopUpdatingLocation()};return}
            guard kind=="get" || kind=="watch",locationRequests.count<100 else{return}
            locationRequests[id]=kind=="watch"
            if let cached=lastPosition,Date().timeIntervalSince(cached.timestamp)<5 {deliver(cached,to:id)}
            if !locationRequests.isEmpty{enableLocation()}
            return
        }
        guard message.name=="busmapGO" else{return}
        if kind=="share" {
            guard let value=body["url"] as? String,value.utf8.count<40000,
                  let url=URL(string:value),trusted(url),url.fragment?.hasPrefix("journey=")==true,
                  presentedViewController == nil else{return}
            let sheet=UIActivityViewController(activityItems:[url],applicationActivities:nil)
            sheet.popoverPresentationController?.sourceView=view
            sheet.popoverPresentationController?.sourceRect=CGRect(x:view.bounds.midX,y:view.bounds.midY,width:1,height:1)
            present(sheet,animated:true)
            return
        }
        let defaults=UserDefaults.standard
        let go=GOPlatform.shared
        if kind=="ready" {
            if body["empty"] as? Bool == true && defaults.string(forKey:journeyKey) != nil {
                defaults.removeObject(forKey:journeyKey);go.end()
                UIApplication.shared.isIdleTimerDisabled=false
            } else {sendProgress()}
            return
        }
        guard let id=body["id"] as? String,id.count<=100 else{return}
        if kind=="telemetry" {
            guard defaults.string(forKey:journeyKey)==id,let buses=body["buses"] as? [[String:Any]],buses.count<=750 else{return}
            go.buses=buses;go.lastFetch=Date();go.render();return
        }
        if kind=="end" {
            guard defaults.string(forKey:journeyKey)==id else{return}
            defaults.removeObject(forKey:journeyKey);go.end()
            UIApplication.shared.isIdleTimerDisabled=false
            return
        }
        guard kind=="sync",let steps=body["steps"] as? [[String:Any]],!steps.isEmpty,steps.count<=100,
              let index=body["index"] as? Int,steps.indices.contains(index) else{return}
        let previous=defaults.string(forKey:journeyKey)
        let nativeIndex=defaults.integer(forKey:"busmap-go-index")
        if previous==id,body["restore"] as? Bool==true,nativeIndex>index {
            sendProgress();return
        }
        defaults.set(id,forKey:journeyKey)
        defaults.set(body["voice"] as? Bool ?? false,forKey:"busmap-go-voice")
        let same=previous==id&&go.index==index&&NSArray(array:go.steps).isEqual(to:steps)
        if !same {
            guard let data=try? JSONSerialization.data(withJSONObject:["steps":steps,"index":index]), let text=String(data:data,encoding:.utf8) else{return}
            go.start(text)
            UISelectionFeedbackGenerator().selectionChanged()
        }
        UIApplication.shared.isIdleTimerDisabled=true
    }

    private func enableLocation(){
        switch location.authorizationStatus {
        case .notDetermined: location.requestWhenInUseAuthorization()
        case .authorizedAlways,.authorizedWhenInUse: location.startUpdatingLocation()
        case .restricted,.denied:
            for id in Array(locationRequests.keys){sendLocationError(id,1,"Location access denied")}
        @unknown default:break
        }
    }
    func locationManagerDidChangeAuthorization(_ manager:CLLocationManager){if !locationRequests.isEmpty{enableLocation()}}
    func locationManager(_ manager:CLLocationManager,didUpdateLocations locations:[CLLocation]){
        guard let latest=locations.last,latest.horizontalAccuracy>=0 else{return}
        lastPosition=latest
        for id in Array(locationRequests.keys){deliver(latest,to:id)}
        if locationRequests.isEmpty{location.stopUpdatingLocation()}
    }
    func locationManager(_ manager:CLLocationManager,didFailWithError error:Error){
        if (error as? CLError)?.code == .locationUnknown{return}
        for id in Array(locationRequests.keys){sendLocationError(id,2,"Location unavailable")}
        location.stopUpdatingLocation()
    }
    private func deliver(_ p:CLLocation,to id:Int){
        let position:[String:Any]=["coords":["latitude":p.coordinate.latitude,"longitude":p.coordinate.longitude,"accuracy":p.horizontalAccuracy,"altitude":p.altitude,"altitudeAccuracy":p.verticalAccuracy,"heading":p.course<0 ? NSNull() as Any : p.course as Any,"speed":p.speed<0 ? NSNull() as Any : p.speed as Any],"timestamp":p.timestamp.timeIntervalSince1970*1000]
        send("window.__busmapLocation(",["id":id,"position":position],")")
        if locationRequests[id]==false{locationRequests.removeValue(forKey:id)}
    }
    private func sendLocationError(_ id:Int,_ code:Int,_ message:String){
        send("window.__busmapLocation(",["id":id,"error":["code":code,"message":message]],")")
        locationRequests.removeValue(forKey:id)
    }

    private static let locationScript = """
    (()=> {
      if(location.hostname!=='busapp.benjs.uk')return;
      const handler=window.webkit.messageHandlers.busmapLocation;
      let next=1;
      const requests=new Map();
      const cancel=id=>{const request=requests.get(id);if(!request)return;clearTimeout(request.timer);requests.delete(id);handler.postMessage({kind:'clear',id});};
      const ask=(watch,success,error,options={})=>{
        const id=next++;
        const request={watch,success,error};
        requests.set(id,request);
        if(Number.isFinite(options.timeout))request.timer=setTimeout(()=>{if(!requests.has(id))return;if(!watch)cancel(id);error?.({code:3,message:'Location request timed out'});},Math.max(0,options.timeout));
        handler.postMessage({kind:watch?'watch':'get',id});
        return id;
      };
      window.__busmapLocation=({id,position,error})=>{
        const request=requests.get(id);if(!request)return;clearTimeout(request.timer);
        if(error||!request.watch)cancel(id);
        if(error)request.error?.(error);else request.success(position);
      };
      const api={getCurrentPosition:(success,error,options)=>{ask(false,success,error,options);},watchPosition:(success,error,options)=>ask(true,success,error,options),clearWatch:cancel};
      try{Object.defineProperty(navigator,'geolocation',{value:api,configurable:false})}catch{}
    })();
    """
}

@MainActor
@_cdecl("busmap_web_controller")
func webController()->UnsafeMutableRawPointer? {
    if ProcessInfo.processInfo.arguments.contains("--native-ui"){return nil}
    return Unmanaged.passRetained(WebShell()).toOpaque()
}
