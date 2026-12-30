// UIKit and MapKit use the arm64 Objective-C ABI. All UI callbacks run on the main thread.
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    ffi::{c_char, c_void, CString},
    ptr::null_mut,
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};
type Id = *mut c_void;
#[repr(C)]
#[derive(Clone,Copy)]
struct Affine {a:f64,b:f64,c:f64,d:f64,tx:f64,ty:f64}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Coord {
    lat: f64,
    lng: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Region {
    center: Coord,
    span: Coord,
}
extern "C" {
    static UIFontTextStyleLargeTitle: Id;
    fn UIAccessibilityIsReduceMotionEnabled() -> bool;
    fn objc_getClass(s: *const c_char) -> Id;
    fn objc_getProtocol(s: *const c_char) -> Id;
    fn class_addProtocol(cls:Id,protocol:Id)->bool;
    fn sel_registerName(s: *const c_char) -> Id;
    fn objc_msgSend();
    fn objc_allocateClassPair(base: Id, name: *const c_char, size: usize) -> Id;
    fn objc_registerClassPair(class: Id);
    fn class_addMethod(class: Id, selector: Id, imp: *const c_void, types: *const c_char) -> bool;
    fn UIApplicationMain(argc: i32, argv: *mut *mut c_char, principal: Id, delegate: Id) -> i32;
    fn objc_autoreleasePoolPush() -> Id;
    fn objc_autoreleasePoolPop(p: Id);
}
unsafe fn class(s: &str) -> Id {
    objc_getClass(CString::new(s).unwrap().as_ptr())
}
unsafe fn sel(s: &str) -> Id {
    sel_registerName(CString::new(s).unwrap().as_ptr())
}
macro_rules! msg {
 ($obj:expr,$name:expr => $ret:ty $(,$arg:expr => $ty:ty)*) => {{
 let send=std::mem::transmute::<unsafe extern "C" fn(),unsafe extern "C" fn(Id,Id,$($ty),*)->$ret>(objc_msgSend);
 send($obj,sel($name),$($arg),*)
 }}
}
unsafe fn ns(s: &str) -> Id {
    let c = CString::new(s.replace('\0', "")).unwrap();
    msg!(class("NSString"),"stringWithUTF8String:"=>Id,c.as_ptr()=>*const c_char)
}
unsafe fn new(s: &str) -> Id {
    msg!(class(s),"new"=>Id)
}
unsafe fn release(obj: Id) {
    msg!(obj,"release"=>())
}
// Apply a subtle fade transition when the user has not enabled Reduce Motion.
unsafe fn subtle_fade(view: Id, duration: f64) {
    if view.is_null() || UIAccessibilityIsReduceMotionEnabled() {
        return;
    }
    let layer = msg!(view,"layer"=>Id);
    if layer.is_null() {
        return;
    }
    let transition = msg!(class("CATransition"),"animation"=>Id);
    if transition.is_null() {
        return;
    }
    msg!(transition,"setType:"=>(),ns("fade")=>Id);
    msg!(transition,"setDuration:"=>(),duration=>f64);
    msg!(layer,"addAnimation:forKey:"=>(),transition=>Id,ns("busmapFade")=>Id);
}
unsafe fn get(path: &str) -> Option<Vec<u8>> {
    download(&format!("https://busapp.benjs.uk/api/{path}"))
}
unsafe fn download(url: &str) -> Option<Vec<u8>> {
    let url = msg!(class("NSURL"),"URLWithString:"=>Id,ns(url)=>Id);
    let request = msg!(class("NSURLRequest"),"requestWithURL:cachePolicy:timeoutInterval:"=>Id,url=>Id,1=>usize,12.0=>f64);
    let mut response: Id = null_mut();
    let mut error: Id = null_mut();
    let data = msg!(class("NSURLConnection"),"sendSynchronousRequest:returningResponse:error:"=>Id,request=>Id,&mut response as *mut Id=>*mut Id,&mut error as *mut Id=>*mut Id);
    if !error.is_null() || data.is_null() {
        return None;
    }
    if msg!(response,"respondsToSelector:"=>bool,sel("statusCode")=>Id)
        && !(200..300).contains(&msg!(response,"statusCode"=>isize))
    {
        return None;
    }
    let len = msg!(data,"length"=>usize);
    if len == 0 || len > 12_000_000 {
        return None;
    }
    Some(std::slice::from_raw_parts(msg!(data,"bytes"=>*const u8), len).to_vec())
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Size {
    w: f64,
    h: f64,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Range {
    start: usize,
    length: usize,
}
#[cfg(target_os="ios")]
unsafe fn update_board_card(board:Id,data:&Value)->f64 {
    let text=CString::new(data.to_string()).unwrap();
    let tint=msg!(board,"tintColor"=>Id);
    let current=msg!(board,"viewWithTag:"=>Id,88005=>isize);
    if !current.is_null(){
        busmap_native_update(current,text.as_ptr(),tint);
        return msg!(current,"frame"=>Rect).h;
    }
    let card=busmap_native_card(text.as_ptr(),tint);
    msg!(card,"setTag:"=>(),88005=>isize);
    msg!(board,"addSubview:"=>(),card=>Id);
    let h=msg!(card,"frame"=>Rect).h;
    release(card);
    h
}
unsafe fn board(s: &mut State, p: &Value) {
    let vehicles: Vec<_> = s
        .markers
        .values()
        .filter(|m| !m["trip"].is_null() && m["stale"] != true)
        .map(|m| &m["trip"])
        .collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let visible = crate::board::visible(
        &json!({"id":p["id"],"departures":p["departures"],"vehicles":vehicles,"now":now}),
    );
    let mut board_pin = p.clone();
    board_pin["rows"] = visible["rows"].clone();
    board_pin["departures"] = visible["departures"].clone();
    let p = &board_pin;
    if s.timeline_key.is_null() && s.origin["rows"] == p["rows"] && s.origin["id"] == p["id"] && !msg!(s.board,"isHidden"=>bool)
    {
        s.origin = p.clone();
        return;
    }
    #[cfg(not(target_os="ios"))]
    {
        let old = msg!(s.board,"subviews"=>Id);
        for i in (0..msg!(old,"count"=>usize)).rev() {
            let view = msg!(old,"objectAtIndex:"=>Id,i=>usize);
            msg!(view,"removeFromSuperview"=>());
        }
    }
    s.origin = p.clone();
    let width = msg!(s.board,"bounds"=>Rect).w;
    #[cfg(target_os="ios")]
    {
        let mut rows=p["departures"].as_array().cloned().unwrap_or_default();
        for row in &mut rows {
            let line=row["line"].as_str().unwrap_or("");
            let operator=row["operator"].as_str().unwrap_or("");
            let colour=crate::appearance::operator_colour(operator,line);
            let foreground=crate::appearance::operator_foreground(operator,line);
            row["colour"]=json!(colour);row["foreground"]=json!(foreground);
        }
        let data=json!({"kind":"departures","rows":rows,"width":width});
        let h=update_board_card(s.board,&data);
        msg!(s.board,"setContentSize:"=>(),Size{w:width,h}=>Size);
        msg!(s.board,"setHidden:"=>(),false=>bool);
        msg!(s.panel,"setHidden:"=>(),true=>bool);
        return;
    }
    #[cfg(not(target_os="ios"))]
    {
    let mut y = 54.;
    for (i, row) in p["departures"].as_array().into_iter().flatten().enumerate() {
        let b = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
        let title = format!(
            "{}  ·  {}",
            row["line"].as_str().unwrap_or(""),
            row["destination"].as_str().unwrap_or("Bus service")
        );
        let subtitle = if let Some(status) = row["status"].as_str() {
            format!("{status} · {}", row["time"].as_str().unwrap_or(""))
        } else {
            row["time"].as_str().unwrap_or("").to_owned()
        };
        let subtitle = if row["operator"] == "Ember" {
            format!("Ember · {subtitle}")
        } else if row["operator"] == "Highland Council" {
            format!("Highland Council · Timetable estimate · {subtitle}")
        } else {
            subtitle
        };
        let config = msg!(class("UIButtonConfiguration"),"plainButtonConfiguration"=>Id);
        msg!(config,"setTitle:"=>(),ns(&title)=>Id);
        msg!(config,"setSubtitle:"=>(),ns(&subtitle)=>Id);
        let icon = msg!(class("UIImage"),"systemImageNamed:"=>Id,ns("bus.fill")=>Id);
        let icon = msg!(icon,"imageWithTintColor:renderingMode:"=>Id,service_ink(row["line"].as_str().unwrap_or(""))=>Id,1=>isize);
        msg!(config,"setImage:"=>(),icon=>Id);
        msg!(config,"setImagePadding:"=>(),10.=>f64);

        msg!(config,"setTitleAlignment:"=>(),1=>isize);
        msg!(config,"setTitlePadding:"=>(),4.=>f64);
        msg!(config,"setBaseForegroundColor:"=>(),msg!(class("UIColor"),"labelColor"=>Id)=>Id);
        msg!(b,"setConfiguration:"=>(),config=>Id);
        msg!(b,"setContentHorizontalAlignment:"=>(),1=>isize);
        msg!(b,"setBackgroundColor:"=>(),msg!(class("UIColor"),"secondarySystemGroupedBackgroundColor"=>Id)=>Id);
        msg!(msg!(b,"layer"=>Id),"setCornerRadius:"=>(),14.=>f64);
        msg!(b,"setAccessibilityLabel:"=>(),ns(&format!("{title}, {subtitle}"))=>Id);
        msg!(b,"setTag:"=>(),i=>usize);
        let size = msg!(b,"sizeThatFits:"=>Size,Size{w:width-12.,h:10000.}=>Size);
        let height = size.h.ceil().max(68.);
        msg!(b,"setFrame:"=>(),Rect{x:6.,y,w:width-12.,h:height}=>Rect);
        msg!(b,"addTarget:action:forControlEvents:"=>(),s.delegate=>Id,sel("departure:")=>Id,64=>usize);
        msg!(s.board,"addSubview:"=>(),b=>Id);
        y += height + 8.;
    }
    if p["departures"]
        .as_array()
        .is_none_or(|rows| rows.is_empty())
    {
        let empty = new("UILabel");
        msg!(empty,"setText:"=>(),ns("No upcoming departures")=>Id);
        msg!(empty,"setTextColor:"=>(),msg!(class("UIColor"),"secondaryLabelColor"=>Id)=>Id);
        app::dynamic(empty, "UICTFontTextStyleBody");
        msg!(empty,"setNumberOfLines:"=>(),0=>isize);
        let height = app::height(empty, width - 24., 54.);
        msg!(empty,"setFrame:"=>(),Rect{x:12.,y,w:width-24.,h:height}=>Rect);
        msg!(s.board,"addSubview:"=>(),empty=>Id);
        release(empty);
        y += height;
    }
    msg!(s.board,"setContentSize:"=>(),Size{w:width,h:y}=>Size);
    msg!(s.board,"setHidden:"=>(),false=>bool);
    msg!(s.panel,"setHidden:"=>(),true=>bool);
    }
}
unsafe extern "C" fn departure(_: Id, _: Id, b: Id) {
    state(|s| {
        let d = s.origin["departures"][msg!(b,"tag"=>usize)].clone();
        if d.is_null() {
            return;
        }
        let matches =
            |p: &&Value| p["trip"]["serviceId"] == d["serviceId"] && !d["serviceId"].is_null();
        let live = s
            .markers
            .iter()
            .find(|(_, p)| matches(p) && p["trip"]["tripId"] == d["tripId"])
            .map(|(k, v)| (*k, v.clone()));
        s.departure = d.clone();
        s.last_shape.clear();
        clear_route(s);
        s.focus = true;
        if let Some((ptr, p)) = live {
            s.selected = p["id"].as_str().unwrap_or("").to_string();
            let pos = msg!(ptr as Id,"coordinate"=>Coord);
            msg!(s.map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool);
            msg!(s.map,"selectAnnotation:animated:"=>(),ptr as Id=>Id,true=>bool);
            show(s, &p)
        } else {
            s.selected = "scheduled".into();
            let pattern = s.markers.values().filter(matches).find(|p| {
                let dest = d["destination"].as_str().unwrap_or("").to_lowercase();
                !dest.is_empty()
                    && p["trip"]["finalStopName"]
                        .as_str()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&dest)
            });
            let path =
                if let Some(trip) = d["tripId"].as_str().filter(|id| id.starts_with("ember-")) {
                    json!(format!("{trip}.kml"))
                } else if d["routeRef"].is_string() {
                    d["routeRef"].clone()
                } else {
                    pattern
                        .map(|v| v["trip"]["kmlUrl"].clone())
                        .unwrap_or_default()
                };
            let label = if path.is_null() {
                "Route unavailable"
            } else {
                "Typical route · no live position"
            };
            let p = json!({"line":d["line"],"title":d["destination"],"rows":[d["time"],label],"trip":{"kmlUrl":path,"fallbackKml":pattern.map(|v| v["trip"]["kmlUrl"].clone())}});
            show(s, &p);
        }
    })
}

mod app;
mod sheet;
struct State {
    sheet: sheet::Sheet,
    app: app::App,
    locating: bool,
    manual_locate: bool,
    location_manager: Id,
    timetable: Arc<Value>,
    departure: Value,
    focused_update: Option<Value>,
    active_route: Value,
    active_route_id: String,
    timeline_key:Value,
    follow_bus: String,
    map_status:Id,
    map_filter:Id,
    map_toolbar:Id,
    map_nearby:Id,
    map_locate:Id,
    filter_buttons:[Id;2],
    show_kinds:[bool;2],
    last_map_ui:Value,
    last_follow:Option<Coord>,
    last_shape: String,
    route_version: u64,
    route_line: String,
    route_stops: Vec<usize>,
    route_stop_key: String,
    route_cache: VecDeque<(String, Arc<str>)>,
    board: Id,
    #[cfg_attr(target_os="ios",allow(dead_code))]
    delegate: Id,
    origin: Value,
    focus: bool,
    map: Id,
    panel: Id,
    markers: HashMap<usize, Value>,
    selected: String,
    centers: [Coord; 2],
    last: [Instant; 2],
    loading: [bool; 2],
    tx: mpsc::Sender<Value>,
    rx: mpsc::Receiver<Value>,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};static SCENE_WINDOW:Cell<Id>=const{Cell::new(null_mut())}; static ROUTE_FOCUSED:Cell<bool>=const{Cell::new(false)}; static ROUTE_PREVIEW_LINES:RefCell<Option<std::collections::HashSet<String>>>=const{RefCell::new(None)}; static ROUTE_STOP_LINES:RefCell<HashMap<usize,String>>=RefCell::new(HashMap::new());}
fn state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        if let Ok(mut slot) = s.try_borrow_mut() {
            if let Some(s) = slot.as_mut() {
                f(s)
            }
        }
    })
}
unsafe fn set_route_focus(s: &State, focused: bool) {
    let changed = ROUTE_FOCUSED.with(|flag| flag.replace(focused) != focused);
    if !changed {
        return;
    }
    for (&ptr, p) in &s.markers {
        if p["trip"].is_null() {
            let view = msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);
            msg!(view,"setHidden:"=>(),focused=>bool);
        }
    }
}
fn route_preview_hides_bus(line: &str) -> bool {
    ROUTE_PREVIEW_LINES.with(|services| services.borrow().as_ref().is_some_and(|lines| !lines.contains(&line.trim().to_lowercase())))
}
unsafe fn refresh_route_preview_buses(s: &State) {
    for (&ptr, p) in &s.markers {
        if p["trip"].is_null() { continue; }
        let hidden=route_preview_hides_bus(p["line"].as_str().unwrap_or("")) || p["stale"]==true&&!s.app.stale()&&p["id"]!=s.selected;
        let view=msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);
        if !view.is_null() && msg!(view,"isHidden"=>bool)!=hidden { msg!(view,"setHidden:"=>(),hidden=>bool); }
    }
}
unsafe fn clear_route_geometry(s: &mut State) {
    let lines = msg!(s.map,"overlays"=>Id);
    msg!(s.map,"removeOverlays:"=>(),lines=>Id);
    for ptr in s.route_stops.drain(..) {
        msg!(s.map,"removeAnnotation:"=>(),ptr as Id=>Id);
        ROUTE_STOP_LINES.with(|lines| lines.borrow_mut().remove(&ptr));
    }
    s.route_stop_key.clear();
}
unsafe fn clear_route(s: &mut State) {
    clear_route_geometry(s);
    s.follow_bus.clear();s.active_route=Value::Null;s.timeline_key=Value::Null;
    ROUTE_PREVIEW_LINES.with(|lines| *lines.borrow_mut() = None);
    refresh_route_preview_buses(s);
    s.sheet.set_bus_actions(false);
    set_route_focus(s, false);
}
unsafe fn route_stops(s: &mut State, stops: Vec<Value>) {
    let mut seen = std::collections::HashSet::new();
    let stops = stops
        .into_iter()
        .filter(|p| {
            let Some(a) = p["point"][0].as_f64() else {
                return false;
            };
            let Some(b) = p["point"][1].as_f64() else {
                return false;
            };
            seen.insert(((a * 100000.).round() as i64, (b * 100000.).round() as i64))
        })
        .collect::<Vec<_>>();
    let key = json!(stops).to_string();
    if key == s.route_stop_key {
        return;
    }
    for ptr in s.route_stops.drain(..) {
        msg!(s.map,"removeAnnotation:"=>(),ptr as Id=>Id);
        ROUTE_STOP_LINES.with(|lines| lines.borrow_mut().remove(&ptr));
    }
    s.route_stop_key = key;
    for stop in stops {
        let pin = new("MKPointAnnotation");
        let coord = Coord {
            lat: stop["point"][0].as_f64().unwrap_or_default(),
            lng: stop["point"][1].as_f64().unwrap_or_default(),
        };
        msg!(pin,"setCoordinate:"=>(),coord=>Coord);
        msg!(pin,"setTitle:"=>(),ns(stop["name"].as_str().unwrap_or("Stop"))=>Id);
        ROUTE_STOP_LINES.with(|lines| {
            lines
                .borrow_mut()
                .insert(pin as usize, stop["line"].as_str().unwrap_or("").to_owned())
        });
        msg!(s.map,"addAnnotation:"=>(),pin=>Id);
        s.route_stops.push(pin as usize);
        release(pin);
    }
}
unsafe fn service_ink(line: &str) -> Id {
    colour_ink(if line=="council-route"{"#000000"}else{crate::appearance::service_colour(line)})
}
unsafe fn colour_ink(hex: &str) -> Id {
    let value = u32::from_str_radix(&hex[1..], 16).unwrap_or(0x195aab);
    msg!(class("UIColor"),"colorWithRed:green:blue:alpha:"=>Id,((value>>16)&255) as f64/255.=>f64,((value>>8)&255) as f64/255.=>f64,(value&255) as f64/255.=>f64,1.=>f64)
}
unsafe fn show(s: &mut State, p: &Value) {
    if msg!(s.sheet.view,"isHidden"=>bool) {
        subtle_fade(s.sheet.view, 0.18);
        s.sheet.layout(s.panel, s.board, false);
        msg!(s.sheet.view,"setHidden:"=>(),false=>bool);
    }
    s.sheet
        .set_back(!p["trip"].is_null() && !s.departure.is_null() && !s.origin.is_null());
    let is_stop=p["trip"].is_null();
    if is_stop && !s.timeline_key.is_null(){msg!(s.board,"setHidden:"=>(),true=>bool);s.timeline_key=Value::Null;}
    let name=if is_stop{p["title"].as_str().unwrap_or("Bus stop").to_string()}else{format!("{}  {}",p["line"].as_str().unwrap_or(""),p["title"].as_str().unwrap_or(""))};
    if is_stop || s.active_route_id!=s.selected || s.timeline_key.is_null(){s.sheet.set_heading(&name,"",is_stop);}
    s.sheet.set_bus_actions(!is_stop && s.selected!="scheduled");
    let full=s.sheet.full;s.sheet.layout(s.panel,s.board,full);
    if p["trip"].is_null() {
        set_route_focus(s, false);
        board(s, p);
        return;
    }
    set_route_focus(s, true);
    s.route_line = if p["trip"]["operator"]=="Highland Council" || s.departure["operator"]=="Highland Council" {"council-route".to_owned()}else{p["line"].as_str().unwrap_or("").to_owned()};
    if s.active_route_id!=s.selected || s.timeline_key.is_null(){msg!(s.board,"setHidden:"=>(),true=>bool);s.timeline_key=Value::Null;}
    let title = format!(
        "{}  {}\n{}",
        p["line"].as_str().unwrap_or(""),
        p["title"].as_str().unwrap_or(""),
        p["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    );
    let title = if p["stale"] == true {
        title.replacen("\nLive", "\nEstimate · No Live Location", 1)
    } else {
        title
    };
    if s.focus || p["trip"]["kmlUrl"].is_null() {
        msg!(s.panel,"setText:"=>(),ns(&title)=>Id);
    }
    msg!(s.panel,"setHidden:"=>(),s.active_route_id==s.selected&&!s.timeline_key.is_null()=>bool);
    s.route_version += 1;
    let planned = s.selected == "scheduled";
    let preview = json!({"calls":s.departure["calls"],"origin":[s.origin["lat"],s.origin["lng"]],"scheduled":s.departure["scheduled"]});
    let Some(url) = p["trip"]["kmlUrl"].as_str() else {
        if planned {
            receive(
                s,
                json!({"selection":s.selected,"version":s.route_version,"title":title,"route":crate::journey::scheduled(&preview)}),
            );
        } else {
            s.last_shape.clear();
            clear_route_geometry(s);
        }
        return;
    };
    let Some(key) = url.rsplit('/').next().and_then(|v| v.strip_suffix(".kml")) else {
        return;
    };
    if !(key.len() == 36 && key.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        && !(key.starts_with("ember-")
            && key.len() <= 100
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        && !(key.starts_with("sc-")
            && key.len() <= 360
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_~".contains(&b)))
    {
        return;
    }
    let path = format!("journey/{key}");
    let key = key.to_owned();
    let cached = s
        .route_cache
        .iter()
        .position(|(k, _)| !key.starts_with("sc-") && *k == key)
        .and_then(|i| s.route_cache.remove(i))
        .map(|entry| {
            let xml = entry.1.clone();
            s.route_cache.push_back(entry);
            xml
        });
    let version = s.route_version;
    let tx = s.tx.clone();
    let id = s.selected.clone();
    let trip = p["trip"].clone();
    let timetable = s.timetable.clone();
    thread::spawn(move || {
        let pool = objc_autoreleasePoolPush();
        let fetched = cached.is_none();
        let xml = cached.or_else(|| {
            get(&path)
                .and_then(|b| String::from_utf8(b).ok())
                .map(Arc::from)
        });
        let fetched = fetched && xml.is_some() && !key.starts_with("sc-");
        let xml = xml.or_else(|| {
            if !planned {
                return None;
            }
            let fallback = trip["fallbackKml"]
                .as_str()?
                .rsplit('/')
                .next()?
                .strip_suffix(".kml")?;
            if fallback.len() != 36 || !fallback.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
            {
                return None;
            }
            get(&format!("journey/{fallback}"))
                .and_then(|b| String::from_utf8(b).ok())
                .map(Arc::from)
        });
        if let Some(xml) = xml {
            let mut plan = crate::journey::route(
                &json!({"trip":trip,"xml":xml.as_ref(),"timetable":timetable.as_ref()}),
            );
            if planned {
                let mut preview = preview.clone();
                preview["route"] = plan;
                plan = crate::journey::scheduled(&preview);
            }
            let mut result = json!({"selection":id,"route":plan,"title":title,"version":version});
            if fetched {
                result["geometryKey"] = json!(key);
                result["xml"] = json!(xml.as_ref());
            }
            let _ = tx.send(result);
        } else if planned {
            let _ = tx.send(json!({"selection":id,"version":version,"title":title,"route":crate::journey::scheduled(&preview)}));
        }
        objc_autoreleasePoolPop(pool);
    });
}
unsafe extern "C" fn select(_: Id, _: Id, _: Id, view: Id) {
    let pin = msg!(view,"annotation"=>Id);
    state(|s| {
        if let Some(p) = s.markers.get(&(pin as usize)).cloned() {
            app::dismiss_cluster(s);
            if p["id"] == s.selected && !s.departure.is_null() {
                return;
            }
            // MapKit selects one annotation even when several overlap. Offer
            // the exact items covered by the same screen target.
            let candidates: Vec<Value> = s.markers.iter().filter_map(|(&ptr, pin)| {
                let annotation = ptr as Id;
                let v = msg!(s.map,"viewForAnnotation:"=>Id,annotation=>Id);
                if v.is_null() || msg!(v,"isHidden"=>bool) { return None; }
                let coordinate = msg!(annotation,"coordinate"=>Coord);
                let center = msg!(s.map,"convertCoordinate:toPointToView:"=>Size,coordinate=>Coord,s.map=>Id);
                let bounds=msg!(v,"bounds"=>Rect);
                Some(json!({"id":pin["id"],"x":center.w,"y":center.h,"w":bounds.w,"h":bounds.h,"shape":if pin["trip"].is_null(){"circle"}else{"rect"}}))
            }).collect();
            let ids = crate::cluster::members(&json!({"selected":p["id"],"items":candidates}));
            let items: Vec<Value> = ids
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| s.markers.values().find(|p| p["id"] == *id).cloned())
                .collect();
            if items.len() > 1 {
                msg!(s.map,"deselectAnnotation:animated:"=>(),pin=>Id,false=>bool);
                app::choose_cluster(s, items);
                return;
            }
            s.last_shape.clear();
            clear_route(s);
            s.departure = Value::Null;
            s.origin = Value::Null;
            s.focus = true;
            s.selected = p["id"].as_str().unwrap_or("").into();
            show(s, &p)
        }
    });
}
unsafe extern "C" fn back(_: Id, _: Id, _: Id) {
    state(|s| {
        let origin = s.origin.clone();
        let Some(id) = origin["id"].as_str() else {
            return;
        };
        let pin = s
            .markers
            .values()
            .find(|p| p["id"] == id)
            .cloned()
            .unwrap_or(origin.clone());
        s.selected = id.to_string();
        s.departure = Value::Null;
        s.last_shape.clear();
        clear_route(s);
        s.focus = true;
        show(s, &pin);
        let pos = Coord {
            lat: pin["lat"].as_f64().unwrap_or_default(),
            lng: pin["lng"].as_f64().unwrap_or_default(),
        };
        msg!(s.map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool);
    });
}
unsafe extern "C" fn close(_: Id, _: Id, _: Id) {
    state(|s| {
        s.departure = Value::Null;
        s.origin = Value::Null;
        s.selected.clear();
        s.sheet.layout(s.panel, s.board, false);
        msg!(s.sheet.view,"setHidden:"=>(),true=>bool);
        msg!(s.board,"setHidden:"=>(),true=>bool);
        s.last_shape.clear();
        clear_route(s);
        msg!(s.panel,"setHidden:"=>(),true=>bool);
        let selected=msg!(s.map,"selectedAnnotations"=>Id);
        for i in (0..msg!(selected,"count"=>usize)).rev(){let annotation=msg!(selected,"objectAtIndex:"=>Id,i=>usize);msg!(s.map,"deselectAnnotation:animated:"=>(),annotation=>Id,false=>bool);}
    });
}
unsafe extern "C" fn renderer(_: Id, _: Id, _: Id, line: Id) -> Id {
    let obj = msg!(class("MKPolylineRenderer"),"alloc"=>Id);
    let obj = msg!(obj,"initWithPolyline:"=>Id,line=>Id);
    let title = msg!(line,"title"=>Id);
    let label = if title.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(msg!(title,"UTF8String"=>*const c_char))
            .to_string_lossy()
            .into_owned()
    };
    let color = if label == "outline" {
        colour_ink(crate::appearance::AMBER_OUTLINE)
    } else if label == "passed" {
        msg!(class("UIColor"),"systemGray2Color"=>Id)
    } else if label == "approach" {
        msg!(colour_ink("#526b80"),"colorWithAlphaComponent:"=>Id,0.30=>f64)
    } else if label == "walk" {
        colour_ink(crate::appearance::WALK)
    } else {
        service_ink(label.strip_prefix("bus:").unwrap_or(""))
    };
    msg!(obj,"setStrokeColor:"=>(),color=>Id);
    msg!(obj,"setLineJoin:"=>(),1=>isize);
    msg!(obj,"setLineCap:"=>(),1=>isize);
    msg!(obj,"setLineWidth:"=>(),if label=="outline"{8.0}else{5.0}=>f64);
    msg!(obj,"autorelease"=>Id)
}
unsafe fn add_route_line(map: Id, coords: &[Coord], style: &str) {
    if coords.len() < 2 {
        return;
    }
    let add = |title: &str| {
        let line = msg!(class("MKPolyline"),"polylineWithCoordinates:count:"=>Id,coords.as_ptr()=>*const Coord,coords.len()=>usize);
        msg!(line,"setTitle:"=>(),ns(title)=>Id);
        msg!(map,"addOverlay:"=>(),line=>Id);
    };
    if style
        .strip_prefix("bus:")
        .is_some_and(|line| crate::appearance::service_colour(line) == crate::appearance::LOCAL)
    {
        add("outline");
    }
    add(style);
}
unsafe extern "C" fn marker(_: Id, _: Id, _: Id, pin: Id) -> Id {
    if !msg!(pin,"isKindOfClass:"=>bool,class("MKPointAnnotation")=>Id) {
        return null_mut();
    }
    let glyph = msg!(pin,"subtitle"=>Id);
    let text = if glyph.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(msg!(glyph,"UTF8String"=>*const c_char))
            .to_string_lossy()
            .into_owned()
    };
    let route_line = ROUTE_STOP_LINES.with(|lines| lines.borrow().get(&(pin as usize)).cloned());
    if let Some(line) = route_line.as_deref() {
        let obj = msg!(class("MKAnnotationView"),"alloc"=>Id);
        let obj = msg!(obj,"initWithAnnotation:reuseIdentifier:"=>Id,pin=>Id,null_mut()=>Id);
        msg!(obj,"setBounds:"=>(),Rect{x:0.,y:0.,w:10.,h:10.}=>Rect);
        msg!(obj,"setBackgroundColor:"=>(),colour_ink("#ffffff")=>Id);
        let layer=msg!(obj,"layer"=>Id);msg!(layer,"setCornerRadius:"=>(),5.=>f64);msg!(layer,"setBorderWidth:"=>(),2.=>f64);
        msg!(layer,"setBorderColor:"=>(),msg!(service_ink(line),"CGColor"=>Id)=>Id);
        msg!(obj,"setCanShowCallout:"=>(),true=>bool);
        return msg!(obj,"autorelease"=>Id);
    }
    let obj = msg!(class("BusmapMarkerView"),"alloc"=>Id);
    let obj = msg!(obj,"initWithAnnotation:reuseIdentifier:"=>Id,pin=>Id,null_mut()=>Id);
    if !text.is_empty() {
        style_bus(obj, &text)
    } else {
        style_bus(obj, "");
        if ROUTE_FOCUSED.with(Cell::get) {
            msg!(obj,"setHidden:"=>(),true=>bool);
        }
    }
    if !text.is_empty() && route_preview_hides_bus(text.trim_start_matches(['·','≈']).trim_end_matches(|c| ['↑','↗','→','↘','↓','↙','←','↖'].contains(&c))) {
        msg!(obj,"setHidden:"=>(),true=>bool);
    }
    msg!(obj,"autorelease"=>Id)
}
unsafe fn timeline_text(panel: Id, text: &str) {
    let value = msg!(class("NSMutableAttributedString"),"alloc"=>Id);
    let value = msg!(value,"initWithString:"=>Id,ns(text)=>Id);
    let font = |style: &str| msg!(class("UIFont"),"preferredFontForTextStyle:"=>Id,ns(style)=>Id);
    let color = |name: &str| msg!(class("UIColor"),name=>Id);
    let full = Range {
        start: 0,
        length: text.encode_utf16().count(),
    };
    msg!(value,"addAttribute:value:range:"=>(),ns("NSFont")=>Id,font("UICTFontTextStyleBody")=>Id,full=>Range);
    msg!(value,"addAttribute:value:range:"=>(),ns("NSColor")=>Id,color("labelColor")=>Id,full=>Range);
    let mut start = 0;
    for (index, line) in text.split('\n').enumerate() {
        let length = line.encode_utf16().count();
        let range = Range { start, length };
        let style = if index == 0 {
            Some(("UICTFontTextStyleTitle2", "labelColor"))
        } else if line.starts_with("Selected ·") || line.starts_with("Next ·") {
            Some(("UICTFontTextStyleHeadline", "systemBlueColor"))
        } else if line.starts_with("Passed ·") {
            Some(("UICTFontTextStyleSubhead", "secondaryLabelColor"))
        } else if line.starts_with("•") {
            Some(("UICTFontTextStyleHeadline", "labelColor"))
        } else {
            None
        };
        if let Some((size, ink)) = style {
            if length > 0 {
                msg!(value,"addAttribute:value:range:"=>(),ns("NSFont")=>Id,font(size)=>Id,range=>Range);
                msg!(value,"addAttribute:value:range:"=>(),ns("NSColor")=>Id,color(ink)=>Id,range=>Range);
            }
        }
        start += length + 1;
    }
    msg!(panel,"setAttributedText:"=>(),value=>Id);
    release(value);
}
unsafe fn start_itinerary(s: &mut State, segments: Value) {
    s.selected = "plan-preview".into();
    s.origin = Value::Null;
    s.departure = Value::Null;
    s.locating = false;
    s.route_version += 1;
    s.last_shape.clear();
    clear_route(s);
    let preview_lines=segments.as_array().into_iter().flatten().filter(|seg|seg["mode"]=="bus").filter_map(|seg|seg["line"].as_str().map(|line|line.trim().to_lowercase())).collect();
    ROUTE_PREVIEW_LINES.with(|lines| *lines.borrow_mut() = Some(preview_lines));
    refresh_route_preview_buses(s);
    set_route_focus(s, true);
    s.sheet.set_heading("Journey preview","",false);
    s.sheet.layout(s.panel, s.board, false);
    s.sheet.set_back(false);
    msg!(s.sheet.view,"setHidden:"=>(),false=>bool);
    msg!(s.board,"setHidden:"=>(),true=>bool);
    msg!(s.panel,"setHidden:"=>(),false=>bool);
    timeline_text(s.panel, "Loading journey…");
    let mut south = 90_f64;
    let mut north = -90_f64;
    let mut west = 180_f64;
    let mut east = -180_f64;
    for segment in segments.as_array().into_iter().flatten() {
        for key in ["from", "to"] {
            if let (Some(lat), Some(lng)) =
                (segment[key]["lat"].as_f64(), segment[key]["lng"].as_f64())
            {
                south = south.min(lat);
                north = north.max(lat);
                west = west.min(lng);
                east = east.max(lng);
            }
        }
    }
    if south <= north && west <= east {
        let region = Region {
            center: Coord {
                lat: (south + north) / 2.,
                lng: (west + east) / 2.,
            },
            span: Coord {
                lat: ((north - south) * 1.6).max(0.005),
                lng: ((east - west) * 1.6).max(0.005),
            },
        };
        msg!(s.map,"setRegion:animated:"=>(),region=>Region,true=>bool);
    }
    let tx = s.tx.clone();
    let version = s.route_version;
    thread::spawn(move || {
        let pool = objc_autoreleasePoolPush();
        let mut paths = Vec::new();
        let mut missed = 0;
        let mut last_walk = Instant::now() - Duration::from_secs(1);
        for seg in segments.as_array().into_iter().flatten() {
            let path = if seg["mode"] == "walk" {
                thread::sleep(Duration::from_secs(1).saturating_sub(last_walk.elapsed()));
                last_walk = Instant::now();
                seg["url"]
                    .as_str()
                    .and_then(|url| download(url))
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .map(|data| {
                        crate::planner::segment_preview(&json!({"segment":seg,"data":data}))
                    })
            } else {
                seg["key"]
                    .as_str()
                    .and_then(|key| get(&format!("journey/{key}")))
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .map(|xml| crate::planner::segment_preview(&json!({"segment":seg,"xml":xml})))
            };
            if let Some(path) = path.filter(|p| p["line"].as_array().is_some_and(|a| a.len() > 1)) {
                paths.push(json!({"mode":seg["mode"],"service":if seg["operator"]=="Highland Council"{json!("council-route")}else{seg["line"].clone()},"line":path["line"],"stops":path["stops"],"approach":path["approach"]}));
            } else {
                missed += 1;
            }
        }
        let _ = tx.send(json!({"itineraryPreview":version,"paths":paths,"missing":missed}));
        objc_autoreleasePoolPop(pool);
    });
}
unsafe fn receive(s: &mut State, data: Value) {
    if let Some(version) = data["itineraryPreview"].as_u64() {
        if s.selected != "plan-preview" || s.route_version != version {
            return;
        }
        clear_route_geometry(s);
        let mut walking = false;
        let mut stops = Vec::new();
        for segment in data["paths"].as_array().into_iter().flatten() {
            let coords: Vec<Coord> = segment["line"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| {
                    Some(Coord {
                        lat: p[0].as_f64()?,
                        lng: p[1].as_f64()?,
                    })
                })
                .collect();
            if coords.len() < 2 {
                continue;
            }
            let is_walk = segment["mode"] == "walk";
            walking |= is_walk;
            let style = if is_walk {
                "walk".to_owned()
            } else {
                format!("bus:{}", segment["service"].as_str().unwrap_or(""))
            };
            let approach:Vec<Coord>=segment["approach"].as_array().into_iter().flatten().filter_map(|p|Some(Coord{lat:p[0].as_f64()?,lng:p[1].as_f64()?})).collect();
            add_route_line(s.map,&approach,"approach");
            add_route_line(s.map, &coords, &style);
            for stop in segment["stops"].as_array().into_iter().flatten() {
                stops.push(
                    json!({"name":stop["name"],"point":stop["point"],"line":segment["service"]}),
                );
            }
        }
        route_stops(s, stops);
        let mut title = if data["missing"].as_u64().unwrap_or_default() > 0 {
            "Journey · Some route segments unavailable".to_string()
        } else {
            "Journey".to_string()
        };
        if walking {
            title.push_str(
                "\nWalking: OSRM · © OpenStreetMap contributors\nhttps://www.openstreetmap.org/",
            );
        }
        timeline_text(s.panel, &title);
        return;
    }
    if data.get("request").is_some() {
        app::receive(s, &data);
        return;
    }
    if let Some(id) = data["selection"].as_str() {
        if let (Some(key), Some(xml)) = (data["geometryKey"].as_str(), data["xml"].as_str()) {
            s.route_cache.retain(|(k, _)| k != key);
            s.route_cache.push_back((key.to_string(), Arc::from(xml)));
            while s.route_cache.len() > 12 {
                s.route_cache.pop_front();
            }
        }
        if s.selected != id || data["version"].as_u64() != Some(s.route_version) {
            return;
        }
        let r = &data["route"];
        s.active_route=r.clone();s.active_route_id=id.to_owned();
        if let Some(angle) = r["bearing"].as_f64() {
            if let Some((&ptr, pin)) = s
                .markers
                .iter_mut()
                .find(|(_, p)| p["id"] == id && !p["trip"].is_null())
            {
                pin["bearing"] = json!(angle);
                let glyph = bus_glyph(pin);
                let annotation = ptr as Id;
                msg!(annotation,"setSubtitle:"=>(),ns(&glyph)=>Id);
                style_bus(msg!(s.map,"viewForAnnotation:"=>Id,annotation=>Id), &glyph);
            }
        }
        let mut text = data["title"].as_str().unwrap_or("").to_owned();
        if let Some(summary) = r["summary"].as_str() {
            text.push_str("\n");
            text.push_str(summary);
        }
        let mut focus_at = 0;
        let target = r["rows"]
            .as_array()
            .and_then(|rows| {
                rows.iter().position(|row| {
                    match (
                        row["point"][0].as_f64(),
                        row["point"][1].as_f64(),
                        s.origin["lat"].as_f64(),
                        s.origin["lng"].as_f64(),
                    ) {
                        (Some(a), Some(b), Some(x), Some(y)) => {
                            (a - x).abs() < 0.00010 && (b - y).abs() < 0.00015
                        }
                        _ => false,
                    }
                })
            })
            .unwrap_or_else(|| r["next"].as_u64().unwrap_or_default() as usize);
        for (i, row) in r["rows"].as_array().into_iter().flatten().enumerate() {
            let n = r["next"].as_u64().unwrap_or_default() as usize;
            if i == target {
                focus_at = text.encode_utf16().count() + 2
            }
            text.push_str(&format!(
                "\n\n{} {}\n{}",
                if i == target && !s.origin.is_null() {
                    "Selected ·"
                } else if id == "scheduled" {
                    "•"
                } else if i < n {
                    "Passed ·"
                } else if i == n {
                    "Next ·"
                } else {
                    "•"
                },
                row["name"].as_str().unwrap_or(""),
                row["time"].as_str().unwrap_or("")
            ));
        }
        let offset = msg!(s.panel,"contentOffset"=>Size);
        if !msg!(msg!(s.panel,"text"=>Id),"isEqualToString:"=>bool,ns(&text)=>Id) {
            timeline_text(s.panel, &text);
            if !s.focus {
                msg!(s.panel,"setContentOffset:"=>(),offset=>Size)
            }
        }
        let _should_focus=s.focus;
        if s.focus && focus_at > 0 {
            msg!(s.panel,"scrollRangeToVisible:"=>(),Range{start:focus_at,length:1}=>Range);
            s.focus = false;
        }
        #[cfg(target_os="ios")]
        {
            let title=data["title"].as_str().unwrap_or("").lines().next().unwrap_or("Journey");
            let summary=r["delaySummary"].as_str().or_else(||r["summary"].as_str()).unwrap_or("");
            s.sheet.set_heading(title,summary,false);
            let full=s.sheet.full;s.sheet.layout(s.panel,s.board,full);
            let colour=if s.route_line=="council-route"{"#000000"}else{crate::appearance::service_colour(&s.route_line)};
            let rows=r["rows"].clone();
            let key=json!({"rows":rows,"focus":target,"next":r["next"],"colour":colour});
            if s.timeline_key!=key || msg!(s.board,"isHidden"=>bool) {
                let old_offset=msg!(s.board,"contentOffset"=>Size);
                let width=msg!(s.board,"bounds"=>Rect).w;
                let data=json!({"kind":"timeline","rows":rows,"focus":target,"next":r["next"],"colour":colour,"width":width});
                let h=update_board_card(s.board,&data);
                msg!(s.board,"setContentSize:"=>(),Size{w:width,h}=>Size);
                let offset=if _should_focus||s.timeline_key.is_null(){(target as f64*56.-56.).max(0.)}else{old_offset.h};
                let viewport=msg!(s.board,"bounds"=>Rect).h;
                msg!(s.board,"setContentOffset:"=>(),Size{w:0.,h:offset.min((h-viewport).max(0.))}=>Size);
                s.timeline_key=key;
            }
            msg!(s.board,"setHidden:"=>(),false=>bool);msg!(s.panel,"setHidden:"=>(),true=>bool);
        }
        let stops = r["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| json!({"name":row["name"],"point":row["point"],"line":s.route_line}))
            .collect();
        route_stops(s, stops);
        let geometry = &r["line"];
        let coords: Vec<Coord> = geometry
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                Some(Coord {
                    lat: p[0].as_f64()?,
                    lng: p[1].as_f64()?,
                })
            })
            .collect();
        let split = r["progress"].as_u64().unwrap_or_default() as usize;
        let split = split.min(coords.len().saturating_sub(1));
        let shape = format!("{split}:{}", geometry);
        if shape == s.last_shape {
            return;
        }
        s.last_shape = shape;
        let previous = msg!(s.map,"overlays"=>Id);
        let upcoming = format!("bus:{}", s.route_line);
        for (part, title) in [
            (&coords[..(split + 1).min(coords.len())], "passed"),
            (&coords[split..], upcoming.as_str()),
        ] {
            add_route_line(s.map, part, title);
        }
        msg!(s.map,"removeOverlays:"=>(),previous=>Id);
        return;
    }
    let Some(feed) = data["feed"].as_u64().filter(|n| *n < 2).map(|n| n as usize) else {
        return;
    };
    s.loading[feed] = false;
    let buses = feed == 0;
    if !buses && data["timetable"].is_object() {
        s.timetable = Arc::new(data["timetable"].clone());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let index: HashMap<String, usize> = s
        .markers
        .iter()
        .filter_map(|(&ptr, p)| Some((p["id"].as_str()?.to_owned(), ptr)))
        .collect();
    for p in data["pins"].as_array().into_iter().flatten() {
        let existing = p["id"].as_str().and_then(|key| index.get(key)).copied();
        let pt = existing
            .map(|ptr| ptr as Id)
            .unwrap_or_else(|| new("MKPointAnnotation"));
        let mut p = p.clone();
        let prev = s.markers.get(&(pt as usize));
        if buses {
            if let Some(old) = prev {
                if crate::direction::older(&old["trip"], &p["trip"]) {
                    p = old.clone();
                } else if old["trip"]["tripId"] == p["trip"]["tripId"] {
                    if let Some(a) = crate::direction::movement(&old["trip"], &p["trip"]) {
                        p["bearing"] = json!(a);
                    } else if p["bearing"].is_null() {
                        p["bearing"] = old["bearing"].clone();
                    }
                }
            }
            p["stale"] = json!(crate::direction::stamp(&p["trip"])
                .is_some_and(|stamp| now.saturating_sub(stamp) >= 30000));
        }
        p["seen"] = json!(now);
        let xy = Coord {
            lat: p["lat"].as_f64().unwrap_or_default(),
            lng: p["lng"].as_f64().unwrap_or_default(),
        };
        if prev.is_none_or(|old| old["lat"] != p["lat"] || old["lng"] != p["lng"]) {
            msg!(pt,"setCoordinate:"=>(),xy=>Coord)
        }
        if prev.is_none_or(|old| old["title"] != p["title"]) {
            msg!(pt,"setTitle:"=>(),ns(p["title"].as_str().unwrap_or(""))=>Id);
        }
        if buses && existing.is_none() {
            msg!(pt,"setSubtitle:"=>(),ns(&bus_glyph(&p))=>Id);
        }
        s.markers.insert(pt as usize, p);
        if existing.is_none() {
            msg!(s.map,"addAnnotation:"=>(),pt=>Id);
            release(pt)
        }
    }
    s.last_map_ui=Value::Null;
    let mut remove = vec![];
    for (&ptr, p) in &mut s.markers {
        let seen = p["seen"].as_u64().unwrap_or_default();
        let bus = !p["trip"].is_null();
        if bus && now.saturating_sub(seen) > 1800000 && p["id"] != s.selected {
            remove.push(ptr);
            continue;
        }
        if bus && buses {
            let stamp = p["trip"]["lastSeenAtTelemetrySource"]
                .as_u64()
                .or_else(|| {
                    p["trip"]["lastSeenAtTelemetrySource"]
                        .as_str()?
                        .parse()
                        .ok()
                })
                .or_else(|| p["trip"]["updateTime"].as_u64())
                .or_else(|| p["trip"]["updateTime"].as_str()?.parse().ok())
                .unwrap_or(seen);
            let stale = now.saturating_sub(stamp) >= 30000;
            p["stale"] = json!(stale);
            let glyph = bus_glyph(p);
            let annotation = ptr as Id;
            if !msg!(msg!(annotation,"subtitle"=>Id),"isEqualToString:"=>bool,ns(&glyph)=>Id) {
                msg!(annotation,"setSubtitle:"=>(),ns(&glyph)=>Id);
                let view = msg!(s.map,"viewForAnnotation:"=>Id,annotation=>Id);
                style_bus(view, &glyph);
            }
            let view = msg!(s.map,"viewForAnnotation:"=>Id,annotation=>Id);
            let irrelevant=route_preview_hides_bus(p["line"].as_str().unwrap_or(""));
            msg!(view,"setHidden:"=>(),irrelevant||stale&&!s.app.stale()&&p["id"]!=s.selected=>bool);
        }
        if p["id"] == s.selected && (!bus || buses) {
            s.focused_update = Some(p.clone());
        }
    }
    // Bound the retained vehicle and stop caches without trimming the selected stop.
    for (bus, limit) in [(true, 750), (false, 3000)] {
        let mut retained: Vec<_> = s
            .markers
            .iter()
            .filter(|(ptr, p)| (!p["trip"].is_null()) == bus && !remove.contains(ptr))
            .collect();
        if retained.len() > limit {
            let excess = retained.len() - limit;
            retained.sort_by_key(|(_, p)| p["seen"].as_u64().unwrap_or_default());
            remove.extend(
                retained
                    .into_iter()
                    .filter(|(_, p)| p["id"] != s.selected && p["id"] != s.origin["id"])
                    .take(excess)
                    .map(|(ptr, _)| *ptr),
            );
        }
    }
    for ptr in remove {
        msg!(s.map,"removeAnnotation:"=>(),ptr as Id=>Id);
        s.markers.remove(&ptr);
    }
    if buses && s.selected == "scheduled" && !s.departure.is_null() {
        if let Some(pin) = s
            .markers
            .values()
            .find(|p| {
                !p["trip"].is_null()
                    && p["trip"]["tripId"] == s.departure["tripId"]
                    && p["trip"]["serviceId"] == s.departure["serviceId"]
                    && !s.departure["tripId"].is_null()
                    && !s.departure["serviceId"].is_null()
            })
            .cloned()
        {
            s.selected = pin["id"].as_str().unwrap_or_default().to_owned();
            s.focused_update = Some(pin);
        }
    }
    if let Some(p) = s.focused_update.take() {
        show(s, &p)
    }
}
fn bus_glyph(p: &Value) -> String {
    let arrow = p["bearing"]
        .as_f64()
        .map(|a| ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][(a / 45.).round() as usize % 8])
        .unwrap_or("");
    format!(
        "{}{}{arrow}",
        if p["estimated"] == true && p["stale"]==true {"·≈"}else if p["estimated"] == true { "≈" } else if p["stale"] == true { "·" } else { "" },
        p["line"].as_str().unwrap_or("")
    )
}
unsafe fn style_bus(view: Id, label: &str) {
    if view.is_null(){return}
    let stale=label.starts_with('·');let estimated=label.contains('≈');
    let arrows=['↑','↗','→','↘','↓','↙','←','↖'];
    let bearing=label.chars().last().and_then(|c|arrows.iter().position(|a|*a==c)).map(|i|i as f64*45.);
    let line=label.trim_start_matches(['·','≈']).trim_end_matches(|c|arrows.contains(&c));
    let data=json!({"line":line,"colour":if stale{crate::appearance::STALE}else if estimated{"#ffffff"}else{crate::appearance::service_colour(line)},"text":if estimated{"#000000"}else{crate::appearance::service_foreground(line)},"bearing":bearing,"estimated":estimated,"stale":stale});
    #[cfg(target_os="ios")]
    {let text=CString::new(data.to_string()).unwrap();busmap_marker_style(view,text.as_ptr());}
    #[cfg(not(target_os="ios"))]
    let _=data;
}

unsafe extern "C" fn low_memory(_: Id, _: Id, _: Id) {
    state(|s| {
        let drop: Vec<_> = s
            .markers
            .iter()
            .filter(|(_, p)| {
                p["id"] != s.selected
                    && p["id"] != s.origin["id"]
                    && (p["stale"] == true || p["trip"].is_null())
            })
            .map(|(&ptr, _)| ptr)
            .collect();
        for ptr in drop {
            msg!(s.map,"removeAnnotation:"=>(),ptr as Id=>Id);
            s.markers.remove(&ptr);
        }
        s.centers = [Coord::default(); 2];
        s.route_cache.clear();
    });
}
unsafe extern "C" fn located(_: Id, _: Id, map: Id, user: Id) {
    state(|s| {
        if !s.locating || (!s.manual_locate && !s.selected.is_empty()) {
            return;
        }
        let location = msg!(user,"location"=>Id);
        if location.is_null() {
            return;
        }
        let pos = msg!(location,"coordinate"=>Coord);
        let c = msg!(map,"centerCoordinate"=>Coord);
        s.locating = false;
        let manual = std::mem::take(&mut s.manual_locate);
        if !manual && ((c.lat - 57.479).abs() > 0.0002 || (c.lng + 4.224).abs() > 0.0002) {
            return;
        }
        if (49.0..61.0).contains(&pos.lat) && (-9.0..2.0).contains(&pos.lng) {
            msg!(map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool)
        }
    });
}
unsafe extern "C" fn locate_button(_: Id, _: Id, _: Id) {
    state(|s| {
        msg!(s.location_manager,"requestWhenInUseAuthorization"=>());
        msg!(s.map,"setShowsUserLocation:"=>(),true=>bool);
        let user = msg!(s.map,"userLocation"=>Id);
        let location = msg!(user,"location"=>Id);
        if !location.is_null() {
            let pos = msg!(location,"coordinate"=>Coord);
            if (49.0..61.0).contains(&pos.lat) && (-9.0..2.0).contains(&pos.lng) {
                msg!(s.map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool);
                return;
            }
        }
        s.locating = true;
        s.manual_locate = true;
    });
}
unsafe extern "C" fn tick(_: Id, _: Id, _: Id) {
    state(|s| {
        app::poll_search(s);
        while let Ok(v) = s.rx.try_recv() {
            receive(s, v)
        }
        let application = msg!(class("UIApplication"),"sharedApplication"=>Id);
        if msg!(application,"applicationState"=>isize) != 0 {
            return;
        }
        if !s.follow_bus.is_empty(){if let Some(p)=s.markers.values().find(|p|p["id"]==s.follow_bus){let pos=Coord{lat:p["lat"].as_f64().unwrap_or_default(),lng:p["lng"].as_f64().unwrap_or_default()};let c=msg!(s.map,"centerCoordinate"=>Coord);if s.last_follow.is_none_or(|last|(pos.lat-last.lat).abs()+(pos.lng-last.lng).abs()>0.0003){s.last_follow=Some(pos);if (pos.lat-c.lat).abs()+(pos.lng-c.lng).abs()>0.0003{msg!(s.map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool);}}}}
        let c = msg!(s.map,"centerCoordinate"=>Coord);
        let compact=!msg!(s.sheet.view,"isHidden"=>bool);
        let raw=msg!(s.map_filter,"text"=>Id);
        let query=if raw.is_null(){String::new()}else{std::ffi::CStr::from_ptr(msg!(raw,"UTF8String"=>*const c_char)).to_string_lossy().to_lowercase()};
        let key=json!({"compact":compact,"query":query,"kinds":s.show_kinds,"count":s.markers.len(),"lat":(c.lat*10000.).round(),"lng":(c.lng*10000.).round(),"route":ROUTE_FOCUSED.with(Cell::get)});
        if key!=s.last_map_ui {
            let old=std::mem::replace(&mut s.last_map_ui,key);
            if old["compact"]!=compact || old.is_null(){
                let toolbar=msg!(s.map_toolbar,"frame"=>Rect);
                let safe=msg!(msg!(s.map_toolbar,"superview"=>Id),"safeAreaInsets"=>Rect).x;
                let wide=msg!(msg!(s.map_toolbar,"superview"=>Id),"bounds"=>Rect).w-24.;
                let width=if compact{196.}else{wide};
                msg!(s.map_toolbar,"setFrame:"=>(),Rect{x:toolbar.x,y:safe+12.,w:width,h:if compact{56.}else{142.}}=>Rect);
                msg!(s.map_nearby,"setHidden:"=>(),compact=>bool);
                msg!(s.map_nearby,"setFrame:"=>(),Rect{x:wide-144.,y:6.,w:82.,h:44.}=>Rect);
                msg!(s.map_locate,"setFrame:"=>(),Rect{x:width-52.,y:6.,w:44.,h:44.}=>Rect);
                for v in [s.map_status,s.map_filter,s.filter_buttons[0],s.filter_buttons[1]]{msg!(v,"setHidden:"=>(),compact=>bool);}
            }
            let matches=|p:&Value|query.is_empty()||format!("{} {}",p["line"],p["title"]).to_lowercase().contains(&query);
            let mut stops:Vec<_>=s.markers.iter().filter(|(_,p)|p["trip"].is_null()&&matches(p)).collect();
            let cos=c.lat.to_radians().cos();
            let score=|p:&Value|{let lat=p["lat"].as_f64().unwrap_or(0.);let lng=p["lng"].as_f64().unwrap_or(0.);(lat-c.lat).powi(2)+((lng-c.lng)*cos).powi(2)};
            stops.sort_by(|(_,a),(_,b)|score(a).total_cmp(&score(b)));
            let shown:std::collections::HashSet<_>=stops.iter().take(140).map(|(ptr,_)|**ptr).collect();
            let bus_count=s.markers.values().filter(|p|!p["trip"].is_null()).count();
            let status=format!("●  {} stops · {bus_count} buses",s.markers.len()-bus_count);
            if !msg!(msg!(s.map_status,"text"=>Id),"isEqualToString:"=>bool,ns(&status)=>Id){msg!(s.map_status,"setText:"=>(),ns(&status)=>Id);}
            for (&ptr,p) in &s.markers {
                let bus=!p["trip"].is_null();
                if bus {continue}
                let view=msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);
                let hidden=!shown.contains(&ptr)||ROUTE_FOCUSED.with(Cell::get)||!s.show_kinds[1];
                if msg!(view,"isHidden"=>bool)!=hidden{msg!(view,"setHidden:"=>(),hidden=>bool);}
            }
            for (i,b) in s.filter_buttons.iter().enumerate(){msg!(*b,"setBackgroundColor:"=>(),colour_ink(if !s.show_kinds[i]{"#69798a"}else if i==0{"#192d43"}else{"#307575"})=>Id);}
        }

        for (feed, k, interval) in [(0, "buses", 15), (1, "stops", 30)] {
            let center = s.centers[feed];
            if s.loading[feed]
                || (s.last[feed].elapsed() < Duration::from_secs(interval)
                    && (c.lat - center.lat).abs() < 0.001
                    && (c.lng - center.lng).abs() < 0.002)
            {
                continue;
            }
            s.centers[feed] = c;
            s.last[feed] = Instant::now();
            s.loading[feed] = true;
            let tx = s.tx.clone();
            thread::spawn(move || {
                let pool = objc_autoreleasePoolPush();
                let data = get(&format!("{k}?lat={:.4}&lng={:.4}", c.lat, c.lng))
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .unwrap_or_default();
                let pins = crate::feed_model(&data, feed == 0)["pins"].take();
                let timetable = if feed == 1 { data } else { Value::Null };
                let _ = tx.send(json!({"feed":feed,"pins":pins,"timetable":timetable}));
                objc_autoreleasePoolPop(pool);
            });
        }
    })
}
unsafe extern "C" fn launch(_:Id,_:Id,_:Id,_:Id)->bool {true}
unsafe extern "C" fn scene_configuration(_:Id,_:Id,_:Id,session:Id,_:Id)->Id {
    let config=msg!(class("UISceneConfiguration"),"alloc"=>Id);
    let config=msg!(config,"initWithName:sessionRole:"=>Id,ns("Busmap")=>Id,msg!(session,"role"=>Id)=>Id);
    msg!(config,"setDelegateClass:"=>(),class("BusAppDelegate")=>Id);
    msg!(config,"setSceneClass:"=>(),class("UIWindowScene")=>Id);
    msg!(config,"autorelease"=>Id)
}
unsafe extern "C" fn scene_connect(delegate:Id,_:Id,scene:Id,_:Id,_:Id) {
    if !msg!(scene,"isKindOfClass:"=>bool,class("UIWindowScene")=>Id){return}
    let existing=SCENE_WINDOW.with(Cell::get);
    if !existing.is_null(){msg!(existing,"setWindowScene:"=>(),scene=>Id);msg!(existing,"makeKeyAndVisible"=>());return}
    let bounds=msg!(msg!(scene,"coordinateSpace"=>Id),"bounds"=>Rect);
    let window=msg!(class("UIWindow"),"alloc"=>Id);
    let window=msg!(window,"initWithWindowScene:"=>Id,scene=>Id);
    SCENE_WINDOW.with(|saved|saved.set(window));
    msg!(window,"setFrame:"=>(),bounds=>Rect);
    #[cfg(target_os="ios")]
    {
        let web=busmap_web_controller();
        if !web.is_null() {
            msg!(window,"setRootViewController:"=>(),web=>Id);
            msg!(window,"makeKeyAndVisible"=>());
            release(web);
            return;
        }
    }
    let controller = new("UIViewController");
    let root = msg!(controller,"view"=>Id);
    let map = new("MKMapView");
    msg!(map,"setFrame:"=>(),bounds=>Rect);
    msg!(map,"setAutoresizingMask:"=>(),18=>usize);
    msg!(map,"setShowsBuildings:"=>(),true=>bool);
    msg!(map,"setPointOfInterestFilter:"=>(),msg!(class("MKPointOfInterestFilter"),"filterExcludingAllCategories"=>Id)=>Id);
    msg!(map,"setDelegate:"=>(),delegate=>Id);
    let region = Region {
        center: Coord {
            lat: 57.479,
            lng: -4.224,
        },
        span: Coord {
            lat: 0.012,
            lng: 0.024,
        },
    };
    msg!(map,"setRegion:animated:"=>(),region=>Region,false=>bool);
    let panel = new("UITextView");
    msg!(panel,"setFrame:"=>(),Rect{x:12.,y:bounds.h*0.65-100.,w:bounds.w-24.,h:bounds.h*0.35}=>Rect);
    msg!(panel,"setAutoresizingMask:"=>(),10=>usize);
    app::dynamic(panel, "UICTFontTextStyleBody");
    msg!(panel,"setAccessibilityLabel:"=>(),ns("Bus journey details")=>Id);
    msg!(panel,"setEditable:"=>(),false=>bool);
    msg!(panel,"setHidden:"=>(),true=>bool);
    let board = new("UIScrollView");
    msg!(board,"setFrame:"=>(),msg!(panel,"frame"=>Rect)=>Rect);
    msg!(board,"setHidden:"=>(),true=>bool);
    msg!(board,"setBackgroundColor:"=>(),msg!(class("UIColor"),"systemBackgroundColor"=>Id)=>Id);
    let button = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
    msg!(button,"setFrame:"=>(),Rect{x:16.,y:60.,w:120.,h:44.}=>Rect);
    msg!(button,"setBackgroundColor:"=>(),msg!(class("UIColor"),"systemBackgroundColor"=>Id)=>Id);
    msg!(button,"setTitle:forState:"=>(),ns("Close")=>Id,0=>usize);
    msg!(button,"addTarget:action:forControlEvents:"=>(),delegate=>Id,sel("close:")=>Id,64=>usize);
    let toolbar = new("UIView");
    msg!(toolbar,"setFrame:"=>(),Rect{x:12.,y:76.,w:bounds.w-24.,h:142.}=>Rect);
    msg!(toolbar,"setBackgroundColor:"=>(),msg!(class("UIColor"),"systemBackgroundColor"=>Id)=>Id);
    let layer = msg!(toolbar,"layer"=>Id);
    msg!(layer,"setCornerRadius:"=>(),18.=>f64);
    msg!(layer,"setShadowOpacity:"=>(),0.12f32=>f32);
    msg!(layer,"setShadowRadius:"=>(),10.=>f64);
    msg!(layer,"setShadowOffset:"=>(),Size{w:0.,h:4.}=>Size);
    let title = new("UILabel");
    msg!(title,"setText:"=>(),ns("Busmap")=>Id);
    app::dynamic(title, "UICTFontTextStyleHeadline");
    msg!(title,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:weight:"=>Id,21.=>f64,0.5=>f64)=>Id);
    msg!(title,"setTextColor:"=>(),colour_ink("#192d43")=>Id);
    msg!(title,"setFrame:"=>(),Rect{x:53.,y:0.,w:bounds.w-200.,h:56.}=>Rect);
    let logo=new("UIImageView");
    msg!(logo,"setImage:"=>(),msg!(class("UIImage"),"systemImageNamed:"=>Id,ns("bus.fill")=>Id)=>Id);
    msg!(logo,"setTintColor:"=>(),colour_ink("#ffffff")=>Id);
    msg!(logo,"setContentMode:"=>(),4=>isize);
    msg!(logo,"setBackgroundColor:"=>(),colour_ink("#ef8057")=>Id);
    msg!(msg!(logo,"layer"=>Id),"setCornerRadius:"=>(),10.=>f64);
    msg!(logo,"setFrame:"=>(),Rect{x:12.,y:12.,w:34.,h:34.}=>Rect);
    msg!(toolbar,"addSubview:"=>(),logo=>Id);release(logo);
    msg!(toolbar,"addSubview:"=>(),title=>Id);
    release(title);
    let nearby = app::button(delegate, "List", 8);
    let config = msg!(class("UIButtonConfiguration"),"tintedButtonConfiguration"=>Id);
    msg!(config,"setTitle:"=>(),ns("List")=>Id);
    msg!(config,"setImage:"=>(),msg!(class("UIImage"),"systemImageNamed:"=>Id,ns("list.bullet")=>Id)=>Id);
    msg!(config,"setImagePadding:"=>(),5.=>f64);
    msg!(nearby,"setConfiguration:"=>(),config=>Id);
    msg!(nearby,"setFrame:"=>(),Rect{x:bounds.w-176.,y:6.,w:82.,h:44.}=>Rect);
    msg!(toolbar,"addSubview:"=>(),nearby=>Id);
    let locate = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
    let config = msg!(class("UIButtonConfiguration"),"tintedButtonConfiguration"=>Id);
    msg!(config,"setImage:"=>(),msg!(class("UIImage"),"systemImageNamed:"=>Id,ns("location")=>Id)=>Id);
    msg!(locate,"setConfiguration:"=>(),config=>Id);
    msg!(locate,"setAccessibilityLabel:"=>(),ns("Find my location")=>Id);
    msg!(locate,"setFrame:"=>(),Rect{x:bounds.w-84.,y:6.,w:44.,h:44.}=>Rect);
    msg!(locate,"addTarget:action:forControlEvents:"=>(),delegate=>Id,sel("locate:")=>Id,64=>usize);
    msg!(toolbar,"addSubview:"=>(),locate=>Id);
    let status=new("UILabel");msg!(status,"setText:"=>(),ns("Loading nearby buses and stops…")=>Id);
    msg!(status,"setTextColor:"=>(),colour_ink("#526478")=>Id);
    msg!(status,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:weight:"=>Id,13.=>f64,0.3=>f64)=>Id);
    msg!(status,"setFrame:"=>(),Rect{x:14.,y:54.,w:bounds.w-52.,h:26.}=>Rect);
    msg!(toolbar,"addSubview:"=>(),status=>Id);
    let filter_buttons=[app::button(delegate,"Buses",200003),app::button(delegate,"Stops",200004)];
    for (i,b) in filter_buttons.iter().enumerate(){
        msg!(*b,"setFrame:"=>(),Rect{x:12.+i as f64*76.,y:87.,w:70.,h:42.}=>Rect);
        msg!(*b,"setTitleColor:forState:"=>(),colour_ink("#ffffff")=>Id,0=>usize);
        msg!(msg!(*b,"layer"=>Id),"setCornerRadius:"=>(),12.=>f64);msg!(toolbar,"addSubview:"=>(),*b=>Id);
    }
    let filter=new("UITextField");
    msg!(filter,"setFrame:"=>(),Rect{x:164.,y:87.,w:(bounds.w-200.).max(80.),h:42.}=>Rect);
    msg!(filter,"setBorderStyle:"=>(),3=>isize);
    msg!(filter,"setPlaceholder:"=>(),ns("Filter route or stop")=>Id);
    msg!(filter,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:"=>Id,14.=>f64)=>Id);
    msg!(filter,"setAccessibilityLabel:"=>(),ns("Filter route or stop")=>Id);
    msg!(filter,"setReturnKeyType:"=>(),9=>isize);
    msg!(filter,"addTarget:action:forControlEvents:"=>(),filter=>Id,sel("resignFirstResponder")=>Id,1usize<<19=>usize);
    msg!(toolbar,"addSubview:"=>(),filter=>Id);
    for v in [map, toolbar] {
        msg!(root,"addSubview:"=>(),v=>Id)
    }
    msg!(window,"setRootViewController:"=>(),controller=>Id);
    msg!(window,"makeKeyAndVisible"=>());
    let sheet = sheet::Sheet::new(root, delegate, bounds, panel, board, button);
    let app = app::App::new(root, delegate, bounds);
    app.apply(map);
    let auto = app.auto();
    let (tx, rx) = mpsc::channel();
    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            map,
            sheet,
            panel,
            board,
            app,
            locating: auto,
            manual_locate: false,
            location_manager: new("CLLocationManager"),
            timetable: Arc::new(Value::Null),
            departure: Value::Null,
            focused_update: None,
            active_route: Value::Null,
            active_route_id: String::new(),
            timeline_key:Value::Null,
            follow_bus: String::new(),
            map_status:status,map_filter:filter,map_toolbar:toolbar,map_nearby:nearby,map_locate:locate,filter_buttons,show_kinds:[true,true],last_map_ui:Value::Null,last_follow:None,
            last_shape: String::new(),
            route_version: 0,
            route_line: String::new(),
            route_stops: Vec::new(),
            route_stop_key: String::new(),
            route_cache: VecDeque::new(),
            delegate,
            origin: Value::Null,
            focus: true,
            markers: HashMap::new(),
            selected: String::new(),
            centers: [Coord::default(); 2],
            last: [Instant::now(); 2],
            loading: [false; 2],
            tx,
            rx,
        })
    });
    state(|s|{s.app.restore_guide();app::render(s);});
    if auto {
        state(|s| msg!(s.location_manager,"requestWhenInUseAuthorization"=>()));
        msg!(map,"setShowsUserLocation:"=>(),true=>bool);
    }
    msg!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:"=>Id,0.5=>f64,delegate=>Id,sel("tick:")=>Id,null_mut()=>Id,true=>bool);
}

#[no_mangle]
pub unsafe extern "C" fn busapp_main(argc: i32, argv: *mut *mut c_char) -> i32 {
    let pool = objc_autoreleasePoolPush();
    let delegate = objc_allocateClassPair(class("UIResponder"), c"BusAppDelegate".as_ptr(), 0);
    class_addProtocol(delegate,objc_getProtocol(c"UIApplicationDelegate".as_ptr()));
    class_addProtocol(delegate,objc_getProtocol(c"UIWindowSceneDelegate".as_ptr()));
    for (name, imp, types) in [
        ("application:configurationForConnectingSceneSession:options:",scene_configuration as *const c_void,"@@:@@@"),
        ("scene:willConnectToSession:options:",scene_connect as *const c_void,"v@:@@@"),
        (
            "mapView:didUpdateUserLocation:",
            located as *const c_void,
            "v@:@@",
        ),
        (
            "applicationDidReceiveMemoryWarning:",
            low_memory as *const c_void,
            "v@:@",
        ),
        ("resizeCard:", sheet::resize as *const c_void, "v@:@"),
        ("panCard:", sheet::pan as *const c_void, "v@:@"),
        ("appAction:", app::action as *const c_void, "v@:@"),
        ("departure:", departure as *const c_void, "v@:@"),
        (
            "application:didFinishLaunchingWithOptions:",
            launch as *const c_void,
            "B@:@@",
        ),
        (
            "mapView:didSelectAnnotationView:",
            select as *const c_void,
            "v@:@@",
        ),
        (
            "mapView:rendererForOverlay:",
            renderer as *const c_void,
            "@@:@@",
        ),
        (
            "mapView:viewForAnnotation:",
            marker as *const c_void,
            "@@:@@",
        ),
        ("tick:", tick as *const c_void, "v@:@"),
        ("locate:", locate_button as *const c_void, "v@:@"),
        ("close:", close as *const c_void, "v@:@"),
        ("back:", back as *const c_void, "v@:@"),
    ] {
        class_addMethod(
            delegate,
            sel(name),
            imp,
            CString::new(types).unwrap().as_ptr(),
        );
    }
    objc_registerClassPair(delegate);
    let code = UIApplicationMain(argc, argv, null_mut(), ns("BusAppDelegate"));
    objc_autoreleasePoolPop(pool);
    code
}

#[cfg(target_os="ios")]
extern "C" { fn busmap_web_controller()->Id; fn busmap_go_sync(value:*const c_char); fn busmap_marker_style(view:Id,value:*const c_char); fn busmap_native_card(value:*const c_char,tint:Id)->Id; fn busmap_native_update(view:Id,value:*const c_char,tint:Id); }
unsafe fn sync_go(value:&Value){
 #[cfg(target_os="ios")]
 {let text=CString::new(value.to_string()).unwrap();busmap_go_sync(text.as_ptr());}
 #[cfg(not(target_os="ios"))]
 let _=value;
}
#[no_mangle]
pub unsafe extern "C" fn busapp_go_evaluate(input:*const c_char)->*const c_char {
 thread_local!{static OUTPUT:RefCell<CString>=RefCell::new(CString::new("{}").unwrap());}
 let result = if input.is_null() {
     json!({})
 } else {
     serde_json::from_str::<Value>(&std::ffi::CStr::from_ptr(input).to_string_lossy())
         .map(|input| {
             let mut status = crate::guide::status(&input);
             let step = &input["step"];
             if let Some(line) = step["line"].as_str().map(str::trim).filter(|line| !line.is_empty()) {
                 let operator = step["operator"].as_str().unwrap_or_default();
                 status["routeBadge"] = json!({
                     "background": crate::appearance::operator_colour(operator, line),
                     "foreground": crate::appearance::operator_foreground(operator, line),
                 });
             }
             status
         })
         .unwrap_or_else(|_| json!({}))
 };
 OUTPUT.with(|out|{*out.borrow_mut()=CString::new(result.to_string()).unwrap();out.borrow().as_ptr()})
}

#[no_mangle]
pub unsafe extern "C" fn busapp_native_action(index:usize){
 let sender=msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);msg!(sender,"setTag:"=>(),10+index=>usize);
 app::action(null_mut(),null_mut(),sender);
}

#[no_mangle]
pub unsafe extern "C" fn busapp_departure_action(index:usize){
 let sender=msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);msg!(sender,"setTag:"=>(),index=>usize);departure(null_mut(),null_mut(),sender);
}

#[no_mangle]
pub unsafe extern "C" fn busapp_route_stop_action(index:usize){
 state(|s|{if let Some(row)=s.active_route["rows"].as_array().and_then(|rows|rows.get(index)){if let (Some(lat),Some(lng))=(row["point"][0].as_f64(),row["point"][1].as_f64()){s.sheet.layout(s.panel,s.board,false);msg!(s.map,"setCenterCoordinate:animated:"=>(),Coord{lat,lng}=>Coord,true=>bool);}}});
}
