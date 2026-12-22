// UIKit navigation and planning. Only serialisable data crosses the background queues.
use super::*;
use crate::planner;
const KEY: &str = "Busmap.preferences.v1";
unsafe fn string(obj: Id) -> String {
    if obj.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(msg!(obj,"UTF8String"=>*const c_char))
        .to_string_lossy()
        .into_owned()
}
unsafe fn defaults() -> Id {
    msg!(class("NSUserDefaults"),"standardUserDefaults"=>Id)
}
unsafe fn color(name: &str) -> Id {
    msg!(class("UIColor"),name=>Id)
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn name(p: &Value) -> &str {
    p["title"].as_str().unwrap_or("Choose a place")
}
fn compact(p: &Value) -> Value {
    json!({"title":p["title"],"lat":p["lat"],"lng":p["lng"]})
}
fn pos(p: &Value) -> Coord {
    Coord {
        lat: p["lat"].as_f64().unwrap_or_default(),
        lng: p["lng"].as_f64().unwrap_or_default(),
    }
}
pub(super) unsafe fn dynamic(v: Id, style: &str) {
    let text_style=if style=="UICTFontTextStyleLargeTitle"{UIFontTextStyleLargeTitle}else{ns(style)};
    msg!(v,"setFont:"=>(),msg!(class("UIFont"),"preferredFontForTextStyle:"=>Id,text_style=>Id)=>Id);
    msg!(v,"setAdjustsFontForContentSizeCategory:"=>(),true=>bool);
}
pub(super) unsafe fn height(v: Id, w: f64, min: f64) -> f64 {
    let size = msg!(v,"sizeThatFits:"=>Size,Size{w,h:10000.}=>Size);
    min.max(size.h.ceil() + 16.)
}
pub(super) unsafe fn button(target: Id, label: &str, tag: usize) -> Id {
    let b = msg!(class("UIButton"),"buttonWithType:"=>Id,1=>isize);
    msg!(b,"setTag:"=>(),tag=>usize);
    msg!(b,"setTitle:forState:"=>(),ns(label)=>Id,0=>usize);
    msg!(b,"addTarget:action:forControlEvents:"=>(),target=>Id,sel("appAction:")=>Id,64=>usize);
    let l = msg!(b,"titleLabel"=>Id);
    dynamic(l, "UICTFontTextStyleBody");
    msg!(l,"setNumberOfLines:"=>(),0=>isize);
    b
}
pub(super) struct App {
    view: Id,
    root: Id,
    #[cfg_attr(target_os="ios",allow(dead_code))]
    delegate: Id,
    buttons: Vec<Id>,
    actions: Vec<Value>,
    field: Id,
    date: Id,
    w: f64,
    y: f64,
    filter: String,
    addresses: Vec<Value>,
    cluster: Vec<Value>,
    search_due: Option<Instant>,
    next_walk: Instant,
    search_task: Id,
    screen: usize,
    last_screen: usize,
    request: u64,
    prefs: Value,
    points: [Value; 3],
    at: i64,
    arrive_by: bool,
    draft_at: i64,
    results: Value,
    guide: Value,
    guide_index: usize,
    guide_expanded: bool,
    note: String,
}
impl App {
    pub(super) unsafe fn new(root: Id, delegate: Id, b: Rect) -> Self {
        let prefs=serde_json::from_str(&string(msg!(defaults(),"stringForKey:"=>Id,ns(KEY)=>Id))).unwrap_or_else(|_|json!({"places":[],"trips":[],"auto":true,"stale":true,"style":0,"accent":0,"direct":false}));
        let view = new("UIScrollView");
        msg!(view,"setContentInsetAdjustmentBehavior:"=>(),2=>isize);
        msg!(view,"setFrame:"=>(),Rect{x:0.,y:0.,w:b.w,h:b.h-92.}=>Rect);
        msg!(view,"setBackgroundColor:"=>(),colour_ink("#f1f3f8")=>Id);
        msg!(view,"setHidden:"=>(),true=>bool);
        msg!(root,"addSubview:"=>(),view=>Id);
        let bar = new("UIView");
        msg!(bar,"setFrame:"=>(),Rect{x:0.,y:b.h-92.,w:b.w,h:92.}=>Rect);
        msg!(bar,"setBackgroundColor:"=>(),color("systemBackgroundColor")=>Id);
        msg!(root,"addSubview:"=>(),bar=>Id);
        let mut buttons = vec![];
        for (i, (text, icon)) in [
            ("Map", "map"),
            ("Plan", "point.topleft.down.to.point.bottomright.curvepath"),
            ("Saved", "heart"),
            ("Settings", "slider.horizontal.3"),
        ]
        .iter()
        .enumerate()
        {
            let btn = button(delegate, text, i);
            let image = msg!(class("UIImage"),"systemImageNamed:"=>Id,ns(icon)=>Id);
            let config = msg!(class("UIButtonConfiguration"),"plainButtonConfiguration"=>Id);
            let attributes=msg!(class("NSDictionary"),"dictionaryWithObject:forKey:"=>Id,msg!(class("UIFont"),"preferredFontForTextStyle:"=>Id,ns("UICTFontTextStyleCaption2")=>Id)=>Id,ns("NSFont")=>Id);
            let caption=msg!(class("NSAttributedString"),"alloc"=>Id);let caption=msg!(caption,"initWithString:attributes:"=>Id,ns(text)=>Id,attributes=>Id);
            msg!(config,"setAttributedTitle:"=>(),caption=>Id);release(caption);
            msg!(config,"setImage:"=>(),image=>Id);
            msg!(config,"setImagePlacement:"=>(),1=>usize);
            msg!(config,"setImagePadding:"=>(),4.=>f64);
            msg!(btn,"setConfiguration:"=>(),config=>Id);
            msg!(btn,"setFrame:"=>(),Rect{x:i as f64*b.w/4.+6.,y:6.,w:b.w/4.-12.,h:56.}=>Rect);
            msg!(bar,"addSubview:"=>(),btn=>Id);
            buttons.push(btn);
        }
        let saved_go:Value=serde_json::from_str(&string(msg!(defaults(),"stringForKey:"=>Id,ns("busmap-go-platform")=>Id))).unwrap_or(Value::Null);
        Self {
            view,
            root,
            delegate,
            buttons,
            actions: vec![],
            field: null_mut(),
            date: null_mut(),
            w: b.w,
            y: 0.,
            filter: String::new(),
            addresses: Vec::new(),
            cluster: Vec::new(),
            search_due: None,
            next_walk: Instant::now(),
            search_task: null_mut(),
            screen: 0,
            last_screen: 0,
            request: 0,
            prefs,
            points: [Value::Null, Value::Null, Value::Null],
            at: 0,
            arrive_by: false,
            draft_at: 0,
            results: Value::Null,
            guide: saved_go["steps"].clone(),
            guide_expanded: false,
            guide_index: saved_go["index"].as_u64().unwrap_or_default() as usize,
            note: String::new(),
        }
    }
    pub(super) unsafe fn restore_guide(&mut self) {
        if self.guide.as_array().is_some_and(|steps|self.guide_index<steps.len()) {
            self.screen=11;
            super::sync_go(&json!({"steps":self.guide,"index":self.guide_index}));
        }
    }
    pub(super) fn auto(&self) -> bool {
        self.prefs["auto"] == true
    }
    pub(super) fn stale(&self) -> bool {
        self.prefs["stale"] == true
    }
    unsafe fn persist(&self) {
        msg!(defaults(),"setObject:forKey:"=>(),ns(&self.prefs.to_string())=>Id,ns(KEY)=>Id)
    }
    pub(super) unsafe fn apply(&self, map: Id) {
        let accent=colour_ink(match self.prefs["accent"].as_u64(){
            Some(1)=>"#813a87",Some(2)=>"#007363",Some(3)=>"#e87513",Some(4)=>"#45566d",_=>"#1456ac"
        });
        msg!(self.root,"setOverrideUserInterfaceStyle:"=>(),1=>isize);
        msg!(self.root,"setTintColor:"=>(),accent=>Id);
        let mode = self.prefs["style"].as_u64().unwrap_or_default();
        msg!(map,"setMapType:"=>(),if mode==2{2}else{0}=>usize);
        let filter = if mode == 0 {
            msg!(class("MKPointOfInterestFilter"),"filterExcludingAllCategories"=>Id)
        } else {
            null_mut()
        };
        msg!(map,"setPointOfInterestFilter:"=>(),filter=>Id);
        for (i, &b) in self.buttons.iter().enumerate() {
            let selected = match self.screen {
                4 | 5 | 9 => 1,
                6 | 7 => 2,
                8 | 10 | 12 => 0,
                n => n,
            };
            msg!(b,"setTintColor:"=>(),if i==selected{accent}else{color("secondaryLabelColor")}=>Id);
            msg!(b,"setSelected:"=>(),false=>bool);
            msg!(b,"setAccessibilityTraits:"=>(),if i==selected{1u64| (1u64<<3)}else{1u64}=>u64);
            msg!(b,"setBackgroundColor:"=>(),if i==selected{msg!(accent,"colorWithAlphaComponent:"=>Id,0.10=>f64)}else{color("clearColor")}=>Id);
            msg!(msg!(b,"layer"=>Id),"setCornerRadius:"=>(),18.=>f64);
        }
    }
    unsafe fn add(&mut self, v: Id, h: f64) {
        msg!(v,"setFrame:"=>(),Rect{x:16.,y:self.y,w:self.w-32.,h}=>Rect);
        msg!(self.view,"addSubview:"=>(),v=>Id);
        self.y += h + 8.;
    }
    unsafe fn label(&mut self, text: &str, size: f64, h: f64) {
        let v = new("UILabel");
        msg!(v,"setText:"=>(),ns(text)=>Id);
        msg!(v,"setNumberOfLines:"=>(),0=>isize);
        dynamic(
            v,
            if size >= 26. { "UICTFontTextStyleLargeTitle" }
            else if size >= 19. { "UICTFontTextStyleTitle2" }
            else if size <= 14. { "UICTFontTextStyleFootnote" }
            else { "UICTFontTextStyleBody" },
        );
        msg!(v,"setTextColor:"=>(),colour_ink("#192d43")=>Id);
        if size >= 26. {msg!(v,"setFont:"=>(),msg!(class("UIFont"),"systemFontOfSize:weight:"=>Id,27.=>f64,0.56=>f64)=>Id);}
        if size > 18. {
            msg!(v,"setAccessibilityTraits:"=>(),65536=>u64)
        }
        let h = height(v, self.w - 32., h);
        self.add(v, h);
        release(v);
    }
    unsafe fn row(&mut self, title: &str, action: Value) {
        #[cfg(target_os="ios")]
        {
            let index=self.actions.len();
            let kind=action[0].as_str().unwrap_or("");
            let icon=match kind {
                "search"=>"magnifyingglass","goStart"|"goNext"=>"location.fill","goEnd"=>"xmark.circle","goBack"=>"arrow.left",
                "journeyMap"|"map"=>"map","departureDone"=>"checkmark","saveTrip"|"savePlace"=>"heart","departurePicker"=>"clock","swap"=>"arrow.up.arrow.down",
                "screen"=>match action[1].as_u64(){Some(4)=>"circle.circle",Some(5)=>"mappin.circle.fill",Some(11)=>"location.fill",_=>"chevron.right.circle"},
                "set"=>if title.starts_with('✓'){"checkmark.circle.fill"}else{"circle"},"toggle"=>"slider.horizontal.3",_=>""
            };
            let primary=matches!(kind,"search"|"goStart"|"goNext"|"journeyMap"|"departureDone"|"savePlace");
            let data=json!({"title":title,"icon":icon,"index":index,"primary":primary,"kind":kind,"width":self.w-32.});
            self.actions.push(action);
            let text=CString::new(data.to_string()).unwrap();let tint=msg!(self.root,"tintColor"=>Id);
            let view=busmap_native_card(text.as_ptr(),tint);
            let h=msg!(view,"frame"=>Rect).h;self.add(view,h);release(view);return;
        }

        #[cfg(not(target_os="ios"))]
        {
        let b = button(self.delegate, title, 10 + self.actions.len());
        let primary = matches!(
            action[0].as_str(),
            Some("search" | "journeyMap" | "departureDone" | "savePlace")
        );
        let symbol = match action[0].as_str() {
            Some("search") => Some("magnifyingglass"),
            Some("journeyMap") => Some("map"),
            Some("departureDone") => Some("checkmark"),
            Some("saveTrip") => Some("heart"),
            Some("departurePicker") => Some("clock"),
            Some("swap") => Some("arrow.up.arrow.down"),
            _ => None,
        };
        self.actions.push(action);
        let accent = msg!(self.root,"tintColor"=>Id);
        if let Some(symbol) = symbol {
            let config = msg!(class("UIButtonConfiguration"),if primary{"filledButtonConfiguration"}else{"plainButtonConfiguration"}=>Id);
            msg!(config,"setTitle:"=>(),ns(title)=>Id);
            msg!(config,"setImage:"=>(),msg!(class("UIImage"),"systemImageNamed:"=>Id,ns(symbol)=>Id)=>Id);
            msg!(config,"setImagePadding:"=>(),9.=>f64);
            msg!(config,"setContentInsets:"=>(),Rect{x:10.,y:14.,w:10.,h:14.}=>Rect);
            msg!(config,"setBaseForegroundColor:"=>(),if primary{color("whiteColor")}else{accent}=>Id);
            if primary {
                msg!(config,"setBaseBackgroundColor:"=>(),accent=>Id);
            }
            msg!(b,"setConfiguration:"=>(),config=>Id);
        }
        if symbol.is_none() {
            msg!(b,"setContentEdgeInsets:"=>(),Rect{x:10.,y:14.,w:10.,h:14.}=>Rect);
        }
        msg!(b,"setBackgroundColor:"=>(),if primary{accent}else{color("secondarySystemGroupedBackgroundColor")}=>Id);
        msg!(msg!(b,"layer"=>Id),"setCornerRadius:"=>(),16.=>f64);
        self.add(b, height(msg!(b,"titleLabel"=>Id), self.w - 60., 54.));
        }
    }
    unsafe fn input(&mut self, hint: &str, text: &str) {
        if !self.field.is_null() {
            self.add(self.field, 48.);
            return;
        }
        let f = new("UITextField");
        msg!(f,"setBorderStyle:"=>(),3=>isize);
        dynamic(f, "UICTFontTextStyleBody");
        msg!(f,"setAccessibilityLabel:"=>(),ns(hint)=>Id);
        msg!(f,"setPlaceholder:"=>(),ns(hint)=>Id);
        msg!(f,"setText:"=>(),ns(text)=>Id);
        self.add(f, 48.);
        self.field = f;
        release(f);
    }
    unsafe fn capture(&mut self) {
        if !self.date.is_null() {
            let dt = msg!(self.date,"date"=>Id);
            self.draft_at = (msg!(dt,"timeIntervalSince1970"=>f64) * 1000.) as i64
        }
    }
}
pub(super) unsafe fn render(s: &mut State) {
    render_inner(s, false)
}
unsafe fn render_inner(s: &mut State, preserve_field: bool) {
    let a = &mut s.app;
    let screen_changed = a.last_screen != a.screen;
    let old_offset = msg!(a.view,"contentOffset"=>Size);
    a.last_screen = a.screen;
    if a.screen != 0 {
        if s.sheet.full {
            s.sheet.layout(s.panel, s.board, false)
        }
        msg!(a.root,"bringSubviewToFront:"=>(),a.view=>Id);
    }
    let bounds=msg!(a.root,"bounds"=>Rect);
    let go=a.screen==11;
    msg!(s.map_toolbar,"setHidden:"=>(),go=>bool);
    let go_top=if a.guide_expanded{bounds.h*0.10}else{bounds.h*0.46};
    msg!(a.view,"setFrame:"=>(),Rect{x:0.,y:if go{go_top}else{0.},w:bounds.w,h:if go{bounds.h-go_top}else{bounds.h-92.}}=>Rect);
    msg!(s.map,"setFrame:"=>(),Rect{x:0.,y:0.,w:bounds.w,h:if go{go_top}else{bounds.h}}=>Rect);
    if let Some(button)=a.buttons.first(){let bar=msg!(*button,"superview"=>Id);msg!(bar,"setHidden:"=>(),go=>bool);}
    msg!(s.map,"setAccessibilityElementsHidden:"=>(),a.screen!=0&&!go=>bool);
    msg!(s.sheet.view,"setAccessibilityElementsHidden:"=>(),a.screen!=0=>bool);
    a.apply(s.map);
    msg!(a.view,"setHidden:"=>(),a.screen==0=>bool);
    if screen_changed && a.screen != 0 {
        subtle_fade(a.view, 0.24);
    }
    a.actions.clear();
    if !preserve_field {
        a.field = null_mut();
    }
    a.date = null_mut();
    let views = msg!(a.view,"subviews"=>Id);
    for i in (0..msg!(views,"count"=>usize)).rev() {
        let v = msg!(views,"objectAtIndex:"=>Id,i=>usize);
        if preserve_field && v == a.field {
            continue;
        }
        if msg!(v,"tag"=>isize) >= 10
            || msg!(v,"isKindOfClass:"=>bool,class("UILabel")=>Id)
            || msg!(v,"isKindOfClass:"=>bool,class("UITextField")=>Id)
            || msg!(v,"isKindOfClass:"=>bool,class("UIDatePicker")=>Id)
        {
            msg!(v,"removeFromSuperview"=>())
        }
    }
    if a.screen == 0 {
        return;
    }
    if a.screen!=11 {
    a.y = msg!(a.root,"safeAreaInsets"=>Rect).x+16.;
    a.label(
        [
            "Map",
            "Plan a journey",
            "Saved",
            "Settings",
            "Start from",
            "Travel to",
            "Add a place",
            "Name this place",
            "Nearby buses and stops",
            if a.arrive_by {
                "Arrival deadline"
            } else {
                "Departure time"
            },
            "Choose a bus or stop",
            "GO journey",
            "Where are you getting off?",
        ][a.screen],
        27.,
        42.,
    );
    }else{a.y=8.;}
    if !a.note.is_empty() && a.screen!=11 && !(4..=6).contains(&a.screen) {
        a.label(&a.note.clone(), 15., 50.)
    }
    match a.screen {
        12 => {
            let rows=if s.active_route_id==s.selected{s.active_route["rows"].as_array().cloned().unwrap_or_default()}else{vec![]};
            let next=s.active_route["next"].as_u64().unwrap_or(0) as usize;
            if rows.is_empty(){a.label("Route still loading. Return to the map and try again.",17.,80.);}
            for row in rows.iter().skip(next){
                a.row(row["name"].as_str().unwrap_or("Stop"),json!(["goBus",row]));
            }
            a.row("Back to map",json!(["screen",0]));
        }
        11 => {
            #[cfg(target_os="ios")]
            {
                let index=a.actions.len();
                let voice=msg!(defaults(),"boolForKey:"=>bool,ns("busmap-go-voice")=>Id);
                let step=a.guide[a.guide_index].clone();
                let resume=!step.is_null();
                let next_action=if resume{json!(["goNext"])}else{json!(["goEnd"])};
                a.actions.extend([json!(["goExpand"]),json!(["goVoice"]),json!(["goEnd"]),next_action,json!(["goBack"])]);
                let mut later=Vec::new();
                if step["mode"]=="board"||step["mode"]=="walk" {
                    let id=step["point"]["id"].as_str().unwrap_or("").trim_start_matches("stop-");
                    later=s.timetable["Events"]["Event"].as_array().into_iter().flatten().filter_map(|event|{
                        if event["StopLabel"]!=id||event["Trip"]["Service"]["ServiceNumber"]!=step["line"]||event["Trip"]["TripId"]==step["tripId"]||event["Trip"]["DestinationBoard"]!=step["destination"]{return None;}
                        let time=chrono::DateTime::parse_from_rfc3339(event["ScheduledDepartureTime"]["value"].as_str()?).ok()?;
                        (time.timestamp_millis()>now()).then_some(time.timestamp_millis())
                    }).collect();
                    later.sort();later.dedup();later.truncate(3);
                }
                let later:Vec<_>=later.into_iter().map(planner::clock).collect();
                let data=json!({"kind":"goDashboard","index":index,"width":a.w-32.,"step":step,"steps":a.guide,"current":a.guide_index,"expanded":a.guide_expanded,"voice":voice,"later":later});
                let text=CString::new(data.to_string()).unwrap();
                let card=busmap_native_card(text.as_ptr(),msg!(a.root,"tintColor"=>Id));
                a.add(card,msg!(card,"frame"=>Rect).h);
                release(card);
            }
            #[cfg(not(target_os="ios"))]
            {
            a.row(if a.guide_expanded {"Collapse journey"} else {"Expand journey"},json!(["goExpand"]));
            let steps=a.guide.as_array().cloned().unwrap_or_default();
            if let Some(step)=steps.get(a.guide_index){
                a.label(&format!("GO · Step {} of {}",a.guide_index+1,steps.len()),17.,32.);
                a.label(step["title"].as_str().unwrap_or("Journey"),26.,70.);
                let labels=msg!(a.view,"subviews"=>Id);let title=msg!(labels,"lastObject"=>Id);msg!(title,"setTag:"=>(),88002=>isize);
                a.label(step["detail"].as_str().unwrap_or(""),17.,60.);
                #[cfg(target_os="ios")]
                {
                    let data=json!({"kind":"goStats","index":a.actions.len(),"width":a.w-32.});
                    let text=CString::new(data.to_string()).unwrap();
                    let card=busmap_native_card(text.as_ptr(),msg!(a.root,"tintColor"=>Id));
                    a.add(card,msg!(card,"frame"=>Rect).h);release(card);
                }
                #[cfg(not(target_os="ios"))]
                a.label("Tracking your journey…",14.,120.);
                a.label("Starting Live Activity…",14.,42.);
                let labels=msg!(a.view,"subviews"=>Id);let activity=msg!(labels,"lastObject"=>Id);msg!(activity,"setTag:"=>(),88003=>isize);
                let voice=msg!(defaults(),"boolForKey:"=>bool,ns("busmap-go-voice")=>Id);
                a.row(if voice{"Sound on"}else{"Sound off"},json!(["goVoice"]));
                if step["mode"]=="board"||step["mode"]=="walk" {
                    let id=step["point"]["id"].as_str().unwrap_or("").trim_start_matches("stop-");
                    let mut later:Vec<_>=s.timetable["Events"]["Event"].as_array().into_iter().flatten().filter_map(|e|{
                        if e["StopLabel"]!=id||e["Trip"]["Service"]["ServiceNumber"]!=step["line"]||e["Trip"]["TripId"]==step["tripId"]||e["Trip"]["DestinationBoard"]!=step["destination"]{return None}
                        let time=chrono::DateTime::parse_from_rfc3339(e["ScheduledDepartureTime"]["value"].as_str()?).ok()?;
                        (time.timestamp_millis()>now()).then_some(time)
                    }).collect();later.sort();later.dedup();
                    for time in later.iter().take(3){a.label(&format!("Later departure · {}",time.with_timezone(&chrono_tz::Europe::London).format("%H:%M")),17.,34.);}
                }
                for onward in steps.iter().skip(a.guide_index+1).filter(|v|v["mode"]=="board").take(2){a.label(&format!("Then · {}",onward["title"].as_str().unwrap_or("Change buses")),17.,38.);}
                a.row(step["action"].as_str().unwrap_or("Continue"),json!(["goNext"]));
                a.row("View this stop on map",json!(["map",step["point"]]));
                if a.guide_index>0{a.row("Previous step",json!(["goBack"]));}
            }else{a.label("You've arrived",26.,80.);}
            if a.guide_expanded {
                a.label("Journey timeline",19.,36.);
                for (i, step) in steps.iter().enumerate(){
                    let status=if i<a.guide_index{"✓ Completed"}else if i==a.guide_index{"● Current step"}else{"○ Upcoming"};
                    a.label(&format!("{status}  ·  {}\n{}",step["title"].as_str().unwrap_or(""),step["detail"].as_str().unwrap_or("")),17.,56.);
                }
            }
            a.row("End journey",json!(["goEnd"]));
            }
        }
        1 => {
            if !a.guide.is_null(){a.row("Resume GO journey",json!(["screen",11]));}
            let from = if a.points[0].is_null() {
                "Current location"
            } else {
                name(&a.points[0])
            };
            #[cfg(target_os="ios")]
            {
                let from=from.to_owned();
                let to=if a.points[1].is_null(){"Where to?".to_owned()}else{name(&a.points[1]).to_owned()};
                let index=a.actions.len();
                let places=a.prefs["places"].as_array().cloned().unwrap_or_default();
                a.actions.extend([json!(["screen",4]),json!(["screen",5]),json!(["swap"]),json!(["timeMode",false]),json!(["timeMode",true]),json!(["departureNow"]),json!(["departurePicker"]),json!(["search"]),json!(["saveTrip"])]);
                for place in &places {a.actions.push(json!(["to",place]));}
                let data=json!({"kind":"planner","index":index,"width":a.w-32.,"from":from,"to":to,"arriveBy":a.arrive_by,"now":a.at==0,"time":planner::departure_label(a.at),"places":places});
                let text=CString::new(data.to_string()).unwrap();
                let view=busmap_native_card(text.as_ptr(),msg!(a.root,"tintColor"=>Id));
                a.add(view,msg!(view,"frame"=>Rect).h);
                release(view);
            }
            #[cfg(not(target_os="ios"))]
            {
            a.row(&format!("From   {from}"), json!(["screen", 4]));
            a.row(
                &format!("To   {}", name(&a.points[1])),
                json!(["screen", 5]),
            );
            a.row("⇅   Swap places", json!(["swap"]));
            a.row(
                if a.arrive_by {
                    "Leave after"
                } else {
                    "✓   Leave after"
                },
                json!(["timeMode", false]),
            );
            a.row(
                if a.arrive_by {
                    "✓   Arrive by"
                } else {
                    "Arrive by"
                },
                json!(["timeMode", true]),
            );
            a.row(
                &format!(
                    "{}  ·  {}   ›",
                    if a.arrive_by { "Arrive" } else { "Leave" },
                    planner::departure_label(a.at)
                ),
                json!(["departurePicker"]),
            );
            a.row("Find journeys", json!(["search"]));
            a.row("♡   Save this journey", json!(["saveTrip"]));
            }
            for r in a.results["routes"].as_array().cloned().unwrap_or_default() {
                a.label(
                    &format!(
                        "{} → {}   ·   {} min",
                        r["leave"].as_str().unwrap_or(""),
                        r["finish"].as_str().unwrap_or(""),
                        r["duration"]
                    ),
                    19.,
                    36.,
                );
                a.row("GO · Start journey", json!(["goStart", r]));
                a.row("Show journey on map", json!(["journeyMap", r]));
                if r["mode"] == "walk" {
                    let metres = r["distanceMetres"].as_f64().unwrap_or_default();
                    let distance = if metres < 1000. {
                        format!("{metres:.0} m")
                    } else {
                        format!("{:.1} km", metres / 1000.)
                    };
                    let heading = if r["fastest"] == true {
                        "Walk · Fastest"
                    } else {
                        "Walk"
                    };
                    a.label(&format!("{heading} · {distance}"), 17., 34.);
                    a.row(
                        &format!("Walk to {}", name(&a.points[1])),
                        json!(["map", a.points[1]]),
                    );
                    continue;
                }
                a.label(
                    &format!(
                        "Walk {} min to the bus · {} min at the end",
                        r["walkIn"], r["walkOut"]
                    ),
                    14.,
                    32.,
                );
                for (i, l) in r["legs"].as_array().into_iter().flatten().enumerate() {
                    if i > 0 {
                        a.label(
                            &format!(
                                "{} min to change",
                                r["changes"][i - 1]
                                    .as_i64()
                                    .unwrap_or_else(|| r["change"].as_i64().unwrap_or_default())
                            ),
                            14.,
                            24.,
                        )
                    }
                    a.row(
                        &format!(
                            "{}  ·  {}  ·  {}",
                            l["depart"].as_str().unwrap_or(""),
                            l["line"].as_str().unwrap_or(""),
                            name(&l["from"])
                        ),
                        json!(["map", l["from"]]),
                    );
                    a.row(
                        &format!(
                            "{}  ·  {}",
                            l["arrive"].as_str().unwrap_or(""),
                            name(&l["to"])
                        ),
                        json!(["map", l["to"]]),
                    );
                }
            }
            if a.results["walkingAvailable"] == true {
                a.label(
                    "Walking routes · OSRM · © OpenStreetMap contributors",
                    13.,
                    38.,
                );
                a.row("Fix the map", json!(["fixMap"]));
            }
        }
        2 => {
            a.row("+   Add a place", json!(["screen", 6]));
            for key in ["places", "trips"] {
                a.label(
                    if key == "places" {
                        "Places"
                    } else {
                        "Journeys"
                    },
                    19.,
                    32.,
                );
                for (i, p) in a.prefs[key]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
                    if key == "places" {
                        a.row(name(p), json!(["map", p]));
                        a.row("Plan to here", json!(["to", p]))
                    } else {
                        a.row(
                            &format!("{} → {}", name(&p[0]), name(&p[1])),
                            json!(["trip", p]),
                        )
                    }
                    a.row("Remove", json!(["remove", key, i]));
                }
            }
        }
        3 => {
            #[cfg(target_os="ios")]
            {
                let index=a.actions.len();
                for i in 0..3 {a.actions.push(json!(["set","style",i]));}
                for i in 0..5 {a.actions.push(json!(["set","accent",i]));}
                for key in ["auto","stale","direct"] {a.actions.push(json!(["set",key,a.prefs[key]!=true]));}
                let data=json!({"kind":"settings","index":index,"prefs":a.prefs,"width":a.w-32.,"version":env!("CARGO_PKG_VERSION")});
                let text=CString::new(data.to_string()).unwrap();
                let card=busmap_native_card(text.as_ptr(),msg!(a.root,"tintColor"=>Id));
                a.add(card,msg!(card,"frame"=>Rect).h);release(card);
            }
            #[cfg(not(target_os="ios"))]
            {
            for (key, options) in [
                ("style", &["Calm", "Detailed", "Satellite"][..]),
                ("accent", &["Ocean", "Plum", "Forest", "Trump", "Slate"][..]),
            ] {
                a.label(
                    if key == "style" {
                        "Apple Maps"
                    } else {
                        "Accent colour"
                    },
                    19.,
                    32.,
                );
                for (i, label) in options.iter().enumerate() {
                    a.row(
                        &format!("{} {label}", if a.prefs[key] == i { "✓" } else { "" }),
                        json!(["set", key, i]),
                    )
                }
            }
            for (k, t) in [
                ("auto", "Location on launch"),
                ("stale", "Last known buses"),
                ("direct", "Direct journeys only"),
            ] {
                a.row(
                    &format!("{} · {t}", if a.prefs[k] == true { "On" } else { "Off" }),
                    json!(["set", k, a.prefs[k] != true]),
                )
            }
            a.label(concat!("Busmap ", env!("CARGO_PKG_VERSION")), 14., 36.);
            }
        }
        4..=6 => {
            a.input("Address, postcode or stop", &a.filter.clone());
            if !a.note.is_empty() {
                a.label(&a.note.clone(), 15., 36.);
            }
            if !a.addresses.is_empty() {
                for p in a.addresses.clone() {
                    a.row(name(&p), json!(["choose", p]))
                }
            }
            a.row("Current location", json!(["current"]));
            a.row("Use map centre", json!(["centre"]));
            let mut places = a.prefs["places"].as_array().cloned().unwrap_or_default();
            places.extend(
                serde_json::from_str::<Vec<Value>>(include_str!("../../web/places.json"))
                    .unwrap_or_default(),
            );
            let mut stops: Vec<_> = s
                .markers
                .values()
                .filter(|p| p["trip"].is_null())
                .map(compact)
                .collect();
            stops.sort_by(|x, y| name(x).cmp(name(y)));
            places.extend(stops);
            if let Some(p) = s
                .markers
                .values()
                .find(|p| p["id"] == s.selected && p["trip"].is_null())
            {
                places.insert(0, compact(p))
            }
            let filter = a.filter.clone();
            for p in places
                .into_iter()
                .filter(|p| crate::address::matches(name(p), &filter))
                .take(65)
            {
                a.row(name(&p), json!(["choose", p]))
            }
        }
        8 => {
            let c = msg!(s.map,"centerCoordinate"=>Coord);
            let mut items: Vec<_> = s
                .markers
                .values()
                .filter(|p| a.stale() || p["stale"] != true)
                .map(|p| {
                    let point = pos(p);
                    let metres = ((point.lat - c.lat)
                        .hypot((point.lng - c.lng) * c.lat.to_radians().cos())
                        * 111195.) as i64;
                    (metres, p)
                })
                .collect();
            items.retain(|(m, _)| *m <= 20_000);
            items.sort_by_key(|(m, p)| (p["trip"].is_null(), *m));
            for (metres, p) in items.into_iter().take(80) {
                a.row(
                    &format!(
                        "{} {} · {} m{}",
                        p["line"].as_str().unwrap_or(""),
                        name(p),
                        metres,
                        if p["stale"] == true {
                            " · Last known"
                        } else {
                            ""
                        }
                    ),
                    json!(["nearby", p["id"]]),
                );
            }
        }
        10 => {
            a.row("Back to map", json!(["screen", 0]));
            for p in a.cluster.clone() {
                let line = p["line"].as_str().unwrap_or("");
                let title = if line.is_empty() {
                    format!("Stop · {}", name(&p))
                } else {
                    format!(
                        "{} · {}{}",
                        line,
                        name(&p),
                        if p["stale"] == true {
                            " · Last known"
                        } else {
                            ""
                        }
                    )
                };
                a.row(&title, json!(["nearby", p["id"]]));
            }
        }
        7 => {
            a.input("Home, work or another name", name(&a.points[2].clone()));
            a.row("Save place", json!(["savePlace"]))
        }
        9 => {
            if !a.arrive_by {
                a.row("Leave now", json!(["departureNow"]));
            }
            a.label(
                if a.arrive_by {
                    "Set your arrival deadline · UK time"
                } else {
                    "Choose a departure date and time · UK time"
                },
                16.,
                28.,
            );
            let picker = new("UIDatePicker");
            msg!(picker,"setDatePickerMode:"=>(),2=>isize);
            msg!(picker,"setPreferredDatePickerStyle:"=>(),1=>isize);
            let locale = msg!(msg!(class("NSLocale"),"alloc"=>Id),"initWithLocaleIdentifier:"=>Id,ns("en_GB")=>Id);
            msg!(picker,"setLocale:"=>(),locale=>Id);
            release(locale);
            msg!(picker,"setTimeZone:"=>(),msg!(class("NSTimeZone"),"timeZoneWithName:"=>Id,ns("Europe/London")=>Id)=>Id);
            msg!(picker,"setAccessibilityLabel:"=>(),ns(if a.arrive_by { "Arrival deadline, UK time" } else { "Departure date and time, UK time" })=>Id);
            let t = now();
            let maximum = t + planner::DEPARTURE_LIMIT;
            for (key, value) in [
                ("setMinimumDate:", t),
                ("setMaximumDate:", maximum),
                ("setDate:", a.draft_at.clamp(t, maximum)),
            ] {
                let date = msg!(class("NSDate"),"dateWithTimeIntervalSince1970:"=>Id,value as f64/1000.=>f64);
                msg!(picker,key=>(),date=>Id);
            }
            let size = msg!(picker,"sizeThatFits:"=>Size,Size{w:a.w-32.,h:420.}=>Size);
            a.add(picker, size.h.max(216.));
            a.date = picker;
            release(picker);
            a.row(
                if a.arrive_by {
                    "Confirm arrival deadline"
                } else {
                    "Confirm departure"
                },
                json!(["departureDone"]),
            );
            a.row("Cancel", json!(["departureCancel"]));
        }
        _ => {}
    }
    msg!(a.view,"setContentSize:"=>(),Size{w:a.w,h:a.y+30.}=>Size);
    let offset = if screen_changed {
        Size { w: 0., h: 0. }
    } else {
        let height = msg!(a.view,"bounds"=>Rect).h;
        Size {
            w: 0.,
            h: old_offset.h.max(0.).min((a.y + 30. - height).max(0.)),
        }
    };
    msg!(a.view,"setContentOffset:"=>(),offset=>Size);
}
unsafe fn location(s: &State) -> Option<Value> {
    msg!(s.map,"setShowsUserLocation:"=>(),true=>bool);
    last_location(s.map)
}
unsafe fn last_location(map: Id) -> Option<Value> {
    let user = msg!(map,"userLocation"=>Id);
    let loc = msg!(user,"location"=>Id);
    if loc.is_null() {
        return None;
    }
    let p = msg!(loc,"coordinate"=>Coord);
    Some(json!({"title":"Current location","lat":p.lat,"lng":p.lng}))
}
fn choose(a: &mut App, p: Value) {
    a.points[a.screen - 4] = compact(&p);
    a.results = Value::Null;
    a.screen = if a.screen == 6 { 7 } else { 1 };
}
unsafe fn fetch(p: &Value, at: i64, wide: bool) -> Option<Value> {
    let c = pos(p);
    let b = get(&format!(
        "stops?lat={:.5}&lng={:.5}&at={}&walk={}",
        c.lat,
        c.lng,
        at / 60000 * 60000,
        if wide { planner::MAX_ACCESS_WALK_METRES } else { 670 }
    ))?;
    let v: Value = serde_json::from_slice(&b).ok()?;
    v.get("error").is_none().then_some(v)
}
unsafe fn fetch_with_pool(p: &Value, at: i64, wide: bool) -> Option<Value> {
    let pool = objc_autoreleasePoolPush();
    let result = fetch(p, at, wide);
    objc_autoreleasePoolPop(pool);
    result
}
unsafe fn search(s: &mut State) {
    if s.app.points[1].is_null() {
        s.app.screen = 5;
        return;
    }
    if name(&s.app.points[1]) == "Current location" {
        if let Some(p) = location(s) {
            s.app.points[1] = p
        }
    }
    if s.app.points[0].is_null() || name(&s.app.points[0]) == "Current location" {
        let Some(loc) = location(s) else {
            s.app.note = "Choose a starting point or allow location access.".into();
            return;
        };
        s.app.points[0] = loc;
    }
    let a = &mut s.app;
    let from = a.points[0].clone();
    let to = a.points[1].clone();
    let t = now();
    if a.at != 0 && !planner::valid_departure(a.at, t) {
        a.note = "Choose a departure time within the next 28 days.".into();
        a.results = Value::Null;
        return;
    }
    let at = if a.at == 0 { t } else { a.at.max(t) };
    let a_arrive_by = a.arrive_by;
    let feed_at = if a_arrive_by {
        at.saturating_sub(8 * 3600000).max(t - 45 * 60000)
    } else {
        at
    };
    let direct = a.prefs["direct"] == true;
    let request = a.request;
    let delay = a.next_walk.saturating_duration_since(Instant::now());
    a.next_walk = Instant::now() + delay + Duration::from_secs(1);
    a.note = "Checking timetables and walking routes…".into();
    a.results = Value::Null;
    let tx = s.tx.clone();
    thread::spawn(move || {
        let pool = objc_autoreleasePoolPush();
        let hubs = if direct {
            json!([])
        } else {
            planner::interchanges(&from, &to)
        };
        let walk = planner::walk_request(&from, &to).map(|url| {
            thread::spawn(move || {
                thread::sleep(delay);
                let pool = objc_autoreleasePoolPush();
                let result =
                    download(&url).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                objc_autoreleasePoolPop(pool);
                result
            })
        });
        let (start, end, changes) = thread::scope(|scope| {
            let start = scope.spawn(|| fetch_with_pool(&from, feed_at, true));
            let end = scope.spawn(|| fetch_with_pool(&to, feed_at, true));
            let change_jobs = hubs
                .as_array()
                .into_iter()
                .flatten()
                .map(|hub| scope.spawn(|| fetch_with_pool(hub, feed_at, false)))
                .collect::<Vec<_>>();
            let start = start.join().unwrap_or(None);
            let end = end.join().unwrap_or(None);
            let changes = change_jobs
                .into_iter()
                .filter_map(|job| job.join().ok().flatten())
                .collect::<Vec<_>>();
            (start, end, changes)
        });
        let bus_available = start.is_some() && end.is_some();
        let walking = walk.and_then(|job| job.join().ok()).flatten();
        let answer = planner::search(
            &json!({"from":if bus_available{start}else{None},"to":if bus_available{end}else{None},"at":at,"now":t,"arriveBy":a_arrive_by,"hubs":changes,"direct":direct,"walking":walking,"busAvailable":bus_available}),
        );
        let _ = tx.send(json!({"request":request,"plan":answer}));
        objc_autoreleasePoolPop(pool);
    });
}
pub(super) unsafe fn receive(s: &mut State, data: &Value) {
    let a = &mut s.app;
    if data["request"] != a.request {
        return;
    }
    if let Some(items) = data.get("addresses") {
        a.addresses = items.as_array().cloned().unwrap_or_default();
        a.note = if items.is_null() {
            "Address lookup unavailable. Try again."
        } else if a.addresses.is_empty() {
            "No address found. Try a street and town or postcode."
        } else {
            "Check the house number and town before choosing."
        }
        .into();
    } else if let Some(p) = data.get("postcode") {
        a.note.clear();
        if p.is_null() {
            a.note = "Postcode not found.".into()
        } else {
            a.addresses = vec![p.clone()]
        }
    } else {
        a.results = data["plan"].clone();
        a.note = if a.results.is_null() {
            "Timetable unavailable. Try again."
        } else if a.results["routes"] == json!([]) {
            "No matching journeys. Try another stop or time."
        } else if a.results["busAvailable"] == false {
            "Bus timetables unavailable · Walking times are approximate."
        } else if a.results["walkingAvailable"] == false {
            "Walking route unavailable · Scheduled UK times."
        } else {
            "Scheduled UK times · Walking times are approximate."
        }
        .into();
    }
    render_inner(s, (4..=6).contains(&s.app.screen));
}
pub(super) unsafe extern "C" fn action(_: Id, _: Id, b: Id) {
    let tag = msg!(b,"tag"=>usize);
    state(|s| {
        if tag==200003||tag==200004 {let i=tag-200003;s.show_kinds[i]=!s.show_kinds[i];return;}
        if tag==200001 {s.follow_bus=s.selected.clone();s.last_follow=None;return;}
        if tag==200002 {s.follow_bus.clear();s.app.screen=12;render(s);return;}
        let a = &mut s.app;
        a.capture();
        a.note.clear();
        a.request += 1;
        a.filter.clear();
        a.addresses.clear();
        a.search_due = None;
        if !a.search_task.is_null() {
            msg!(a.search_task,"cancel"=>());
            release(a.search_task);
            a.search_task = null_mut();
        }
        if (4..=6).contains(&tag) {
            a.screen = tag;
            choose(a, s.origin.clone());
            render(s);
            return;
        }
        let action = if tag < 4 || tag == 8 {
            json!(["screen", tag])
        } else {
            a.actions
                .get(tag.saturating_sub(10))
                .cloned()
                .unwrap_or_default()
        };
        let text = if a.field.is_null() {
            String::new()
        } else {
            string(msg!(a.field,"text"=>Id)).trim().to_string()
        };
        match action[0].as_str().unwrap_or("") {
            "nearby" => {
                if let Some(p) = s.markers.values().find(|p| p["id"] == action[1]).cloned() {
                    a.screen = 0;
                    s.selected = action[1].as_str().unwrap_or("").into();
                    s.origin = Value::Null;
                    s.departure = Value::Null;
                    s.focus = true;
                    s.last_shape.clear();
                    clear_route(s);
                    msg!(s.map,"setCenterCoordinate:animated:"=>(),pos(&p)=>Coord,true=>bool);
                    show(s, &p);
                }
            }
            "screen" => {a.screen = action[1].as_u64().unwrap_or_default() as usize;if a.screen==11&&!a.guide.is_null(){super::sync_go(&json!({"steps":a.guide,"index":a.guide_index}));}},
            "swap" => {
                if a.points[0].is_null() {
                    if let Some(p) = location(s) {
                        s.app.points[0] = p
                    }
                }
                let a = &mut s.app;
                a.points.swap(0, 1);
                a.results = Value::Null
            }
            "choose" => choose(a, action[1].clone()),
            "current" => {
                if let Some(p) = location(s) {
                    choose(&mut s.app, p)
                } else {
                    s.app.note = "Waiting for location. Try again or select a stop.".into()
                }
            }
            "centre" => {
                let p = msg!(s.map,"centerCoordinate"=>Coord);
                choose(a, json!({"title":"Map centre","lat":p.lat,"lng":p.lng}))
            }
            "to" => {
                a.points[1] = action[1].clone();
                a.points[0] = Value::Null;
                a.results = Value::Null;
                a.screen = 1
            }
            "fixMap" => {
                let url = msg!(class("NSURL"),"URLWithString:"=>Id,ns("https://www.openstreetmap.org/")=>Id);
                let application = msg!(class("UIApplication"),"sharedApplication"=>Id);
                let options = msg!(class("NSDictionary"),"dictionary"=>Id);
                msg!(application,"openURL:options:completionHandler:"=>(),url=>Id,options=>Id,null_mut()=>Id);
            }
            "goVoice" => {let enabled=msg!(defaults(),"boolForKey:"=>bool,ns("busmap-go-voice")=>Id);msg!(defaults(),"setBool:forKey:"=>(),!enabled=>bool,ns("busmap-go-voice")=>Id);}
            "goBus" => {
                if let Some(bus)=s.markers.values().find(|p|p["id"]==s.selected).cloned(){
                    let row=&action[1];
                    let to=json!({"title":row["name"],"lat":row["point"][0],"lng":row["point"][1]});
                    let from=json!({"title":"Current bus location","lat":bus["lat"],"lng":bus["lng"]});
                    let route=json!({"legs":[{"line":bus["line"],"tripId":bus["trip"]["tripId"],"operator":bus["trip"]["operator"],"destination":bus["title"],"from":from,"to":to,"start":now(),"end":row["scheduled"],"depart":"Now","arrive":row["time"],"routeRef":bus["trip"]["kmlUrl"].as_str().and_then(|v|v.rsplit('/').next())}]});
                    let steps=crate::guide::steps(&json!({"route":route,"to":to}));
                    a.guide=json!(steps.as_array().into_iter().flatten().skip(2).take(1).cloned().collect::<Vec<_>>());
                    a.guide_index=0;a.guide_expanded=false;a.screen=11;
                    super::sync_go(&json!({"steps":a.guide,"index":0}));
                    super::start_itinerary(s,planner::map_segments(&json!({"route":route,"from":from,"to":to,"go":true})));
                }
            }
            "goExpand" => {a.guide_expanded=!a.guide_expanded;}
            "goStart" => {a.guide_expanded=false;
                a.guide=crate::guide::steps(&json!({"route":action[1],"from":a.points[0],"to":a.points[1]}));
                a.guide_index=0;a.screen=11;
                super::sync_go(&json!({"steps":a.guide,"index":a.guide_index}));
                let segments=planner::map_segments(&json!({"route":action[1],"from":a.points[0],"to":a.points[1],"go":true}));
                super::start_itinerary(s,segments);
            }
            "goNext" => {a.guide_index+=1;a.screen=11;super::sync_go(&json!({"steps":a.guide,"index":a.guide_index}));}
            "goBack" => {a.guide_index=a.guide_index.saturating_sub(1);a.screen=11;super::sync_go(&json!({"steps":a.guide,"index":a.guide_index}));}
            "goEnd" => {super::sync_go(&Value::Null);a.guide=Value::Null;a.guide_index=0;a.guide_expanded=false;a.screen=1;
                s.route_version+=1;s.selected.clear();s.departure=Value::Null;s.origin=Value::Null;s.last_shape.clear();super::clear_route(s);
                msg!(s.panel,"setHidden:"=>(),true=>bool);msg!(s.sheet.view,"setHidden:"=>(),true=>bool);
            }
            "journeyMap" => {
                let segments = planner::map_segments(
                    &json!({"route":action[1],"from":a.points[0],"to":a.points[1]}),
                );
                a.screen = 0;
                super::start_itinerary(s, segments);
            }
            "map" => {
                a.screen = 0;
                s.locating = false;
                msg!(s.map,"setCenterCoordinate:animated:"=>(),pos(&action[1])=>Coord,true=>bool);
                s.selected.clear();
                msg!(s.sheet.view,"setHidden:"=>(),true=>bool);
                s.last_shape.clear();
                clear_route(s);
                msg!(s.board,"setHidden:"=>(),true=>bool);
                msg!(s.panel,"setHidden:"=>(),true=>bool)
            }
            "savePlace" => {
                if !text.is_empty() {
                    let mut p = a.points[2].clone();
                    p["title"] = json!(text);
                    let list = a.prefs["places"].as_array_mut().unwrap();
                    if !list.contains(&p) {
                        list.push(p)
                    }
                    a.persist();
                    a.screen = 2
                }
            }
            "saveTrip" => {
                if a.points[0].is_null() || a.points[1].is_null() {
                    a.note = "Choose both places or find journeys first.".into()
                } else {
                    let trip = json!([a.points[0], a.points[1]]);
                    let list = a.prefs["trips"].as_array_mut().unwrap();
                    if !list.contains(&trip) {
                        list.push(trip)
                    }
                    a.persist();
                    a.note = "Journey saved.".into()
                }
            }
            "trip" => {
                a.points[0] = action[1][0].clone();
                a.points[1] = action[1][1].clone();
                a.at = 0;
                a.arrive_by = false;
                a.screen = 1;
                search(s)
            }
            "remove" => {
                let key = action[1].as_str().unwrap();
                let i = action[2].as_u64().unwrap() as usize;
                if let Some(list) = a.prefs[key].as_array_mut() {
                    if i < list.len() {
                        list.remove(i);
                    }
                }
                a.persist()
            }
            "set" => {
                let key = action[1].as_str().unwrap();
                a.prefs[key] = action[2].clone();
                a.persist();
                a.results = Value::Null;
                if key == "stale" {
                    for (&ptr, p) in &s.markers {
                        if p["stale"] == true {
                            let v = msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);
                            msg!(v,"setHidden:"=>(),!a.stale()=>bool)
                        }
                    }
                }
            }
            "timeMode" => {
                a.arrive_by = action[1] == true;
                if a.arrive_by && a.at == 0 {
                    a.at = ((now() + 3600000 + 899999) / 900000) * 900000;
                }
                a.results = Value::Null;
                a.note.clear();
            }
            "departurePicker" => {
                let t = now();
                a.draft_at = if a.at != 0 && planner::valid_departure(a.at, t) {
                    a.at
                } else {
                    ((t + 899999) / 900000) * 900000
                };
                a.screen = 9;
            }
            "departureNow" => {
                a.arrive_by = false;
                a.at = 0;
                a.results = Value::Null;
                a.screen = 1;
            }
            "departureDone" => {
                if planner::valid_departure(a.draft_at, now()) {
                    a.at = a.draft_at;
                    a.results = Value::Null;
                    a.screen = 1;
                } else {
                    a.note = "Choose a valid future time.".into();
                }
            }
            "departureCancel" => a.screen = 1,
            "search" => search(s),
            _ => {}
        }
        render(s);
    });
}

// MKLocalSearch's completion block captures only plain values; MapKit copies it
// for the lifetime of its asynchronous request.
#[repr(C)]
struct SearchBlock {
    isa: Id,
    flags: i32,
    reserved: i32,
    invoke: unsafe extern "C" fn(*const SearchBlock, Id, Id),
    descriptor: *const BlockDescriptor,
    request: u64,
    lat: f64,
    lng: f64,
}
#[repr(C)]
struct BlockDescriptor {
    reserved: usize,
    size: usize,
}
static SEARCH_DESCRIPTOR: BlockDescriptor = BlockDescriptor {
    reserved: 0,
    size: std::mem::size_of::<SearchBlock>(),
};
extern "C" {
    static _NSConcreteStackBlock: c_void;
}
unsafe extern "C" fn search_finished(block: *const SearchBlock, response: Id, error: Id) {
    let block = &*block;
    state(|s| {
        if s.app.request != block.request || !(4..=6).contains(&s.app.screen) {
            return;
        }
        let actual = string(msg!(s.app.field,"text"=>Id)).trim().to_owned();
        if actual != s.app.filter {
            return;
        }
        let mut items = Vec::new();
        if error.is_null() && !response.is_null() {
            let results = msg!(response,"mapItems"=>Id);
            for i in 0..msg!(results,"count"=>usize) {
                let item = msg!(results,"objectAtIndex:"=>Id,i=>usize);
                let placemark = msg!(item,"placemark"=>Id);
                if string(msg!(placemark,"ISOcountryCode"=>Id)) != "GB" {
                    continue;
                }
                let pos = msg!(placemark,"coordinate"=>Coord);
                let name = string(msg!(item,"name"=>Id));
                let address = string(msg!(placemark,"title"=>Id));
                let title = if address.starts_with(&name) || name.is_empty() {
                    address
                } else if address.is_empty() {
                    name
                } else {
                    format!("{name}, {address}")
                };
                if !title.is_empty() {
                    items.push(json!({"title":title,"lat":pos.lat,"lng":pos.lng}));
                }
            }
            crate::address::nearby_first(&mut items, block.lat, block.lng);
        }
        let result = if error.is_null() {
            json!(items)
        } else {
            Value::Null
        };
        receive(s, &json!({"request":block.request,"addresses":result}));
    });
}
pub(super) unsafe fn poll_search(s: &mut State) {
    let query=string(msg!(s.map_filter,"text"=>Id)).trim().to_lowercase();
    for (&ptr,p) in &s.markers {
        if p["trip"].is_null(){continue}
        let active=s.app.screen==11&&s.app.guide[s.app.guide_index]["tripId"].is_string()&&p["trip"]["tripId"]==s.app.guide[s.app.guide_index]["tripId"];
        let selected=p["id"]==s.selected;
        let view=msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);
        if view.is_null(){continue}
        let scale=if active{1.20}else{1.0};
        let current=msg!(view,"transform"=>Affine);
        if current.a!=scale||current.d!=scale{msg!(view,"setTransform:"=>(),Affine{a:scale,b:0.,c:0.,d:scale,tx:0.,ty:0.}=>Affine);}
        let filtered=!s.show_kinds[0]||(!query.is_empty()&&!format!("{} {}",p["line"],p["title"]).to_lowercase().contains(&query));
        let hidden=(s.app.screen==11&&!active)||(p["stale"]==true&&!s.app.stale()&&!active&&!selected)||(filtered&&!active&&!selected);
        if msg!(view,"isHidden"=>bool)!=hidden{msg!(view,"setHidden:"=>(),hidden=>bool);}
    }
    if !s.app.guide.is_null(){
        let index=msg!(defaults(),"integerForKey:"=>usize,ns("busmap-go-index")=>Id);
        if index!=s.app.guide_index && index<=s.app.guide.as_array().map_or(0,Vec::len){s.app.guide_index=index;if s.app.screen==11{render_inner(s,false);}}
    }
    if s.app.screen!=11&&s.follow_bus.is_empty(){s.last_follow=None;}
    if s.app.screen==11 {
        let step=&s.app.guide[s.app.guide_index];
        if let Some((&ptr,p))=s.markers.iter().find(|(_,p)|step["tripId"].is_string()&&p["trip"]["tripId"]==step["tripId"]){
            let pos=Coord{lat:p["lat"].as_f64().unwrap_or(0.),lng:p["lng"].as_f64().unwrap_or(0.)};
            if s.last_follow.is_none_or(|last|(last.lat-pos.lat).abs()+(last.lng-pos.lng).abs()>0.0003){s.last_follow=Some(pos);msg!(s.map,"setCenterCoordinate:animated:"=>(),pos=>Coord,true=>bool);}
            let annotation=msg!(s.map,"viewForAnnotation:"=>Id,ptr as Id=>Id);msg!(annotation,"setDisplayPriority:"=>(),1000.0=>f32);
        }
        let activity=msg!(s.app.view,"viewWithTag:"=>Id,88003=>isize);
        let activity_status=msg!(defaults(),"stringForKey:"=>Id,ns("busmap-go-activity-status")=>Id);
        if !activity.is_null()&&!activity_status.is_null()&&!msg!(msg!(activity,"text"=>Id),"isEqualToString:"=>bool,activity_status=>Id){msg!(activity,"setText:"=>(),activity_status=>Id);}
        let title=msg!(s.app.view,"viewWithTag:"=>Id,88002=>isize);
        let heading=msg!(defaults(),"stringForKey:"=>Id,ns("busmap-go-title")=>Id);
        if !title.is_null()&&!heading.is_null()&&!msg!(msg!(title,"text"=>Id),"isEqualToString:"=>bool,heading=>Id){msg!(title,"setText:"=>(),heading=>Id);}
        let hint=msg!(s.app.view,"viewWithTag:"=>Id,88001=>isize);
        let text=msg!(defaults(),"stringForKey:"=>Id,ns("busmap-go-hint")=>Id);
        if !hint.is_null()&&!text.is_null()&&!msg!(msg!(hint,"text"=>Id),"isEqualToString:"=>bool,text=>Id){msg!(hint,"setText:"=>(),text=>Id);}
    }
    let a = &mut s.app;
    if !(4..=6).contains(&a.screen) || a.field.is_null() {
        return;
    }
    let query = string(msg!(a.field,"text"=>Id)).trim().to_owned();
    if query != a.filter {
        a.filter = query;
        a.request += 1;
        a.addresses.clear();
        if !a.search_task.is_null() {
            msg!(a.search_task,"cancel"=>());
            release(a.search_task);
            a.search_task = null_mut();
        }
        a.note.clear();
        a.search_due = Some(Instant::now() + Duration::from_millis(400));
        return;
    }
    if !a.search_due.is_some_and(|due| due <= Instant::now()) {
        return;
    }
    a.search_due = None;
    let lookup = crate::address::lookup(&a.filter);
    if lookup.is_null() {
        return;
    }
    let request = a.request;
    a.note = "Searching…".into();
    if let Some(path) = lookup["path"].as_str() {
        let path = path.to_owned();
        let tx = s.tx.clone();
        thread::spawn(move || {
            let pool = objc_autoreleasePoolPush();
            let p = get(&path)
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .filter(|v| v["lat"].is_number());
            let _ = tx.send(json!({"request":request,"postcode":p}));
            objc_autoreleasePoolPop(pool);
        });
    } else {
        let center = msg!(s.map,"centerCoordinate"=>Coord);
        let location = last_location(s.map);
        let lat = location
            .as_ref()
            .and_then(|p| p["lat"].as_f64())
            .unwrap_or(center.lat);
        let lng = location
            .as_ref()
            .and_then(|p| p["lng"].as_f64())
            .unwrap_or(center.lng);
        let req = new("MKLocalSearchRequest");
        msg!(req,"setNaturalLanguageQuery:"=>(),ns(&a.filter)=>Id);
        msg!(req,"setRegion:"=>(),Region{center:Coord{lat,lng},span:Coord{lat:0.45,lng:0.7}}=>Region);
        let search = msg!(msg!(class("MKLocalSearch"),"alloc"=>Id),"initWithRequest:"=>Id,req=>Id);
        release(req);
        a.search_task = search;
        let block = SearchBlock {
            isa: std::ptr::addr_of!(_NSConcreteStackBlock) as Id,
            flags: 0,
            reserved: 0,
            invoke: search_finished,
            descriptor: &SEARCH_DESCRIPTOR,
            request,
            lat,
            lng,
        };
        msg!(search,"startWithCompletionHandler:"=>(),&block as *const SearchBlock=>*const SearchBlock);
    }
    render_inner(s, true);
}

pub(super) unsafe fn choose_cluster(s: &mut State, items: Vec<Value>) {
    s.app.cluster = items;
    s.app.screen = 10;
    s.app.note.clear();
    s.app.request += 1;
    render(s);
}

pub(super) unsafe fn dismiss_cluster(s: &mut State) {
    if s.app.screen == 10 {
        s.app.screen = 0;
        s.app.cluster.clear();
        render(s);
    }
}
