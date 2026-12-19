#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod map;
mod network;

use eframe::egui::{
    self, Color32, ColorImage, FontId, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions,
};
use map::{MapView, Tile};
use network::{Network, Place, now};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::mpsc,
    time::{Duration, Instant},
};

const INK: Color32 = Color32::from_rgb(21, 47, 70);
const ACCENT: Color32 = Color32::from_rgb(20, 86, 172);
const GREEN: Color32 = Color32::from_rgb(0, 113, 91);
const BACKGROUND: Color32 = Color32::from_rgb(244, 247, 250);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Map,
    Plan,
    Saved,
    Settings,
}
impl Tab {
    fn label(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Plan => "Plan",
            Self::Saved => "Saved",
            Self::Settings => "Settings",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    From,
    To,
    Save,
}
#[derive(Clone, Serialize, Deserialize)]
struct SavedJourney {
    from: Place,
    to: Place,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    auto_location: bool,
    show_stale: bool,
    direct: bool,
    calm: bool,
    style: String,
    accent: [u8; 3],
    places: Vec<Place>,
    journeys: Vec<SavedJourney>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            auto_location: true,
            show_stale: true,
            direct: false,
            calm: true,
            style: "roadmap".into(),
            accent: [20, 86, 172],
            places: vec![],
            journeys: vec![],
        }
    }
}
#[derive(Clone)]
struct Pin {
    data: Value,
    seen: i64,
    stale: bool,
}
struct Texture {
    handle: TextureHandle,
    used: u64,
}
enum Message {
    Session(u64, Result<String, String>),
    Attribution(u64, Vec<Tile>, Result<String, String>),
    Tile(u64, Tile, Result<ColorImage, String>),
    Feed(usize, Result<Value, String>),
    Route(u64, Result<Value, String>),
    Places(u64, Result<Value, String>),
    Place(u64, Result<Place, String>),
    Plan(u64, Value),
    Location(bool, Option<Place>),
}
struct Busmap {
    network: Network,
    tx: mpsc::Sender<Message>,
    rx: mpsc::Receiver<Message>,
    ctx: egui::Context,
    prefs: Preferences,
    tab: Tab,
    view: MapView,
    center_change: Instant,
    last_centers: [(f64, f64); 2],
    poll: [Instant; 2],
    feed_pending: [bool; 2],
    pins: HashMap<String, Pin>,
    feed_status: [String; 2],
    timetable: Value,
    map_generation: u64,
    session_pending: bool,
    session: Option<String>,
    osm: bool,
    attribution: String,
    attribution_pending: bool,
    attributed_tiles: Vec<Tile>,
    textures: HashMap<Tile, Texture>,
    pending_tiles: HashSet<Tile>,
    failed_tiles: HashMap<Tile, Instant>,
    frame: u64,
    selected: Option<String>,
    route: Value,
    route_trip: Option<Value>,
    route_generation: u64,
    route_pending: bool,
    route_title: String,
    planned: bool,
    filter: String,
    show_buses: bool,
    show_stops: bool,
    status: String,
    location: Option<Place>,
    from: Option<Place>,
    to: Option<Place>,
    later: bool,
    day_offset: i64,
    hour: i32,
    minute: i32,
    plan: Value,
    plan_generation: u64,
    planning: bool,
    picker: Option<Pick>,
    map_pick: bool,
    query: String,
    query_at: Instant,
    query_generation: u64,
    search_pending: bool,
    search_result: Value,
    search_session: String,
    save_name: String,
    presets: Vec<Place>,
    smoke: bool,
    screenshot_requested: bool,
}

impl Busmap {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let network = Network::new();
        let prefs = fs::read(network.directory.join("preferences.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let current = chrono::Utc::now().with_timezone(&chrono_tz::Europe::London);
        use chrono::Timelike;
        let mut app = Self {
            network,
            tx,
            rx,
            ctx,
            prefs,
            tab: Tab::Map,
            view: MapView::default(),
            center_change: Instant::now() - Duration::from_secs(2),
            last_centers: [(0., 0.); 2],
            poll: [Instant::now() - Duration::from_secs(60); 2],
            feed_pending: [false; 2],
            pins: HashMap::new(),
            feed_status: ["Loading vehicles…".into(), "Loading stops…".into()],
            timetable: Value::Null,
            map_generation: 0,
            session_pending: false,
            session: None,
            osm: false,
            attribution: String::new(),
            attribution_pending: false,
            attributed_tiles: vec![],
            textures: HashMap::new(),
            pending_tiles: HashSet::new(),
            failed_tiles: HashMap::new(),
            frame: 0,
            selected: None,
            route: Value::Null,
            route_trip: None,
            route_generation: 0,
            route_pending: false,
            route_title: String::new(),
            planned: false,
            filter: String::new(),
            show_buses: true,
            show_stops: true,
            status: String::new(),
            location: None,
            from: None,
            to: None,
            later: false,
            day_offset: 0,
            hour: current.hour() as i32,
            minute: current.minute() as i32,
            plan: Value::Null,
            plan_generation: 0,
            planning: false,
            picker: None,
            map_pick: false,
            query: String::new(),
            query_at: Instant::now(),
            query_generation: 0,
            search_pending: false,
            search_result: Value::Null,
            search_session: uuid::Uuid::new_v4().to_string(),
            save_name: String::new(),
            presets: serde_json::from_str(include_str!("../../web/places.json"))
                .unwrap_or_default(),
            smoke: std::env::var_os("BUSMAP_SMOKE_TEST").is_some(),
            screenshot_requested: false,
        };
        app.style();
        if app.smoke {
            app.feed_status = ["CI fixture · 2 buses".into(), "3 demo stops".into()];
            for (i, lat, lng, bus) in [
                (0, 57.479, -4.224, true),
                (1, 57.481, -4.222, true),
                (2, 57.480, -4.226, false),
                (3, 57.478, -4.221, false),
                (4, 57.481, -4.224, false),
            ] {
                let id = format!("fixture-{i}");
                let pin = json!({"id":id,"title":format!("Demo {}",if bus{"bus"}else{"stop"}),"line":if bus{"3"}else{""},"lat":lat,"lng":lng,"rows":[],"departures":[],"bearing":90,"trip":if bus{json!({"tripId":id})}else{Value::Null}});
                app.pins.insert(
                    id,
                    Pin {
                        data: pin,
                        seen: now(),
                        stale: false,
                    },
                );
            }
        } else {
            app.change_provider();
            if app.prefs.auto_location {
                app.locate(false);
            }
        }
        app
    }
    fn style(&self) {
        let mut style = (*self.ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.selection.bg_fill = self.accent();
        style.visuals.hyperlink_color = self.accent();
        style.visuals.override_text_color = Some(INK);
        style.spacing.item_spacing = egui::vec2(8., 8.);
        style.spacing.button_padding = egui::vec2(12., 8.);
        style.spacing.interact_size.y = 34.;
        self.ctx.set_style(style);
    }
    fn accent(&self) -> Color32 {
        Color32::from_rgb(
            self.prefs.accent[0],
            self.prefs.accent[1],
            self.prefs.accent[2],
        )
    }
    fn persist(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.prefs) {
            let _ = fs::write(self.network.directory.join("preferences.json"), bytes);
        }
    }
    fn work(&self, job: impl FnOnce(Network) -> Message + Send + 'static) {
        let net = self.network.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job(net));
            ctx.request_repaint();
        });
    }
    fn locate(&mut self, explicit: bool) {
        self.status = "Finding your location…".into();
        self.work(move |_| Message::Location(explicit, network::location()));
    }
    fn change_provider(&mut self) {
        self.map_generation += 1;
        self.session = None;
        self.textures.clear();
        self.pending_tiles.clear();
        self.failed_tiles.clear();
        self.attributed_tiles.clear();
        self.attribution.clear();
        self.attribution_pending = false;
        self.osm = self.prefs.style == "osm";
        self.session_pending = !self.osm;
        if self.osm {
            self.attribution = "© OpenStreetMap contributors".into();
            return;
        }
        let generation = self.map_generation;
        let style = self.prefs.style.clone();
        self.work(move |n| Message::Session(generation, n.session(&style)));
    }
    fn map_changed(&mut self) {
        self.center_change = Instant::now();
        self.ctx.request_repaint();
    }
    fn focus(&mut self, p: &Place) {
        self.view.lat = p.lat;
        self.view.lng = p.lng;
        self.view.zoom = 16;
        self.map_changed();
    }
    fn poll(&mut self, force: bool) {
        if self.smoke {
            return;
        }
        if !force && self.center_change.elapsed() < Duration::from_millis(250) {
            return;
        }
        for (i, kind, seconds) in [(0, "buses", 15), (1, "stops", 30)] {
            let c = self.last_centers[i];
            let far = (c.0 - self.view.lat).abs() > 0.001 || (c.1 - self.view.lng).abs() > 0.002;
            if self.feed_pending[i]
                || (!force && !far && self.poll[i].elapsed() < Duration::from_secs(seconds))
            {
                continue;
            }
            self.feed_pending[i] = true;
            self.poll[i] = Instant::now();
            self.last_centers[i] = (self.view.lat, self.view.lng);
            let (lat, lng) = (self.view.lat, self.view.lng);
            self.work(move |n| Message::Feed(i, n.feed(kind, lat, lng, None)));
        }
    }
    fn merge_feed(&mut self, index: usize, data: Value) {
        let bus = index == 0;
        let time = now();
        if !bus {
            self.timetable = data.clone()
        }
        let parsed = busapp::model_value(if bus { "buses" } else { "stops" }, &data);
        self.feed_status[index] = parsed["message"]
            .as_str()
            .unwrap_or("Feed unavailable")
            .into();
        if bus {
            for p in self.pins.values_mut().filter(|p| !p.data["trip"].is_null()) {
                p.stale = true;
            }
        }
        for value in parsed["pins"].as_array().into_iter().flatten() {
            let Some(id) = value["id"].as_str() else {
                continue;
            };
            let mut data = value.clone();
            let stamp = stamp(&data["trip"]).unwrap_or(time);
            if let Some(old) = self.pins.get(id) {
                if bus && stamp < stamp_value(&old.data["trip"]) {
                    continue;
                }
                if bus && old.data["trip"]["tripId"] == data["trip"]["tripId"] {
                    let bearing = busapp::model_value(
                        "bearing",
                        &json!({"from":old.data["trip"],"to":data["trip"]}),
                    );
                    if bearing["bearing"].is_number() {
                        data["bearing"] = bearing["bearing"].clone()
                    }
                }
            }
            self.pins.insert(
                id.to_owned(),
                Pin {
                    data,
                    seen: time,
                    stale: bus && time - stamp > 90000,
                },
            );
        }
        self.pins.retain(|id, p| {
            self.selected.as_ref() == Some(id)
                || p.data["trip"].is_null()
                || time - p.seen < 1800000
        });
        for (is_bus, limit) in [(true, 750), (false, 3000)] {
            let mut items: Vec<_> = self
                .pins
                .iter()
                .filter(|(_, p)| !p.data["trip"].is_null() == is_bus)
                .map(|(k, p)| (k.clone(), p.seen))
                .collect();
            if items.len() > limit {
                let count = items.len() - limit;
                items.sort_by_key(|p| p.1);
                for (id, _) in items
                    .into_iter()
                    .filter(|(id, _)| self.selected.as_ref() != Some(id))
                    .take(count)
                {
                    self.pins.remove(&id);
                }
            }
        }
        if bus && !self.route_pending {
            if let Some(pin) = self
                .selected
                .as_ref()
                .and_then(|id| self.pins.get(id))
                .filter(|p| !p.data["trip"].is_null())
            {
                self.route_trip = Some(pin.data["trip"].clone());
                self.load_route();
            }
        }
    }
    fn load_route(&mut self) {
        let Some(trip) = self.route_trip.clone() else {
            return;
        };
        if !trip["kmlUrl"].is_string() {
            return;
        }
        self.route_generation += 1;
        let generation = self.route_generation;
        self.route_pending = true;
        let timetable = self.timetable.clone();
        self.work(move |n| Message::Route(generation, n.route(&trip, &timetable)));
    }
    fn select_pin(&mut self, id: String) {
        let Some(pin) = self.pins.get(&id) else {
            return;
        };
        self.selected = Some(id);
        self.route_generation += 1;
        self.route_pending = false;
        self.route = Value::Null;
        self.route_title = pin.data["title"].as_str().unwrap_or("").into();
        self.route_trip = (!pin.data["trip"].is_null()).then(|| pin.data["trip"].clone());
        self.planned = false;
        if self.route_trip.is_some() {
            self.load_route();
        }
        self.tab = Tab::Map;
    }
    fn select_departure(&mut self, d: Value) {
        let matches =
            |p: &&Pin| p.data["trip"]["serviceId"] == d["serviceId"] && !d["serviceId"].is_null();
        let live = self
            .pins
            .iter()
            .find(|(_, p)| matches(p) && p.data["trip"]["tripId"] == d["tripId"]);
        if let Some((id, p)) = live {
            let id = id.clone();
            let place = Place::from_value(&p.data);
            self.select_pin(id);
            if let Some(place) = place {
                self.focus(&place)
            }
            return;
        }
        self.selected = None;
        self.route_generation += 1;
        self.route_pending = false;
        self.planned = true;
        self.route_title = d["destination"]
            .as_str()
            .unwrap_or("Scheduled service")
            .into();
        self.route = json!({"rows":d["calls"],"line":d["calls"].as_array().into_iter().flatten().map(|c|c["point"].clone()).collect::<Vec<_>>()});
        self.route_trip = self
            .pins
            .values()
            .find(matches)
            .map(|p| p.data["trip"].clone());
        if let Some(trip) = &mut self.route_trip {
            trip["tripId"] = d["tripId"].clone();
        }
        self.load_route();
    }
    fn open_picker(&mut self, pick: Pick) {
        self.picker = Some(pick);
        self.query.clear();
        self.query_generation += 1;
        self.search_pending = false;
        self.search_result = Value::Null;
        self.search_session = uuid::Uuid::new_v4().to_string();
        self.map_pick = false;
    }
    fn choose_place(&mut self, mut p: Place) {
        match self.picker.take() {
            Some(Pick::From) => {
                self.from = Some(p);
                self.tab = Tab::Plan;
                self.invalidate_plan()
            }
            Some(Pick::To) => {
                self.to = Some(p);
                self.tab = Tab::Plan;
                self.invalidate_plan()
            }
            Some(Pick::Save) => {
                if !self.save_name.trim().is_empty() {
                    p.title = self.save_name.trim().to_owned();
                }
                self.save_name.clear();
                self.prefs.places.push(p);
                self.tab = Tab::Saved;
                self.persist()
            }
            None => {}
        }
        self.query_generation += 1;
        self.search_pending = false;
        self.search_result = Value::Null;
        self.map_pick = false;
    }
    fn invalidate_plan(&mut self) {
        self.plan_generation += 1;
        self.planning = false;
        self.plan = Value::Null;
    }
    fn start_plan(&mut self) {
        let Some(from) = self.from.clone().or(self.location.clone()) else {
            self.status = "Choose a starting point or allow location in Windows.".into();
            self.open_picker(Pick::From);
            return;
        };
        let Some(to) = self.to.clone() else {
            self.open_picker(Pick::To);
            return;
        };
        if (from.lat - to.lat).abs() < 0.000001 && (from.lng - to.lng).abs() < 0.000001 {
            self.status = "Choose two different places.".into();
            return;
        }
        let time = if self.later {
            let date = chrono::Utc::now()
                .with_timezone(&chrono_tz::Europe::London)
                .date_naive()
                + chrono::Duration::days(self.day_offset);
            busapp::model_value(
                "london",
                &json!(format!("{date}T{:02}:{:02}", self.hour, self.minute)),
            )
            .as_i64()
        } else {
            Some(now())
        };
        let Some(at) = time.filter(|at| {
            busapp::model_value("departureWindow", &json!({"at":at,"now":now()}))["valid"] == true
        }) else {
            self.status = "Choose a valid UK departure time.".into();
            return;
        };
        self.plan_generation += 1;
        let generation = self.plan_generation;
        self.planning = true;
        self.plan = Value::Null;
        self.status.clear();
        let direct = self.prefs.direct;
        self.work(move |n| Message::Plan(generation, n.plan(&from, &to, at, direct)));
    }
    fn process_messages(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                Message::Session(generation, result) if generation == self.map_generation => {
                    self.session_pending = false;
                    match result {
                        Ok(session) => self.session = Some(session),
                        Err(_) => {
                            self.osm = true;
                            self.attribution = "© OpenStreetMap contributors".into();
                            self.status = "Google map unavailable · using OpenStreetMap".into()
                        }
                    }
                }
                Message::Attribution(generation, tiles, result)
                    if generation == self.map_generation =>
                {
                    self.attribution_pending = false;
                    if let Ok(text) = result {
                        self.attribution = text;
                        self.attributed_tiles = tiles;
                    } else {
                        self.status = "Google map attribution unavailable".into();
                    }
                }
                Message::Tile(generation, tile, result) if generation == self.map_generation => {
                    self.pending_tiles.remove(&tile);
                    match result {
                        Ok(img) => {
                            let handle = self.ctx.load_texture(
                                format!("{generation}-{}-{}-{}", tile.z, tile.x, tile.y),
                                img,
                                TextureOptions::LINEAR,
                            );
                            self.textures.insert(
                                tile,
                                Texture {
                                    handle,
                                    used: self.frame,
                                },
                            );
                        }
                        Err(_) => {
                            self.failed_tiles.insert(tile, Instant::now());
                        }
                    }
                }
                Message::Feed(i, result) => {
                    self.feed_pending[i] = false;
                    match result {
                        Ok(data) => self.merge_feed(i, data),
                        Err(_) => {
                            self.feed_status[i] = if i == 0 {
                                "Live feed unavailable".into()
                            } else {
                                "Timetables unavailable".into()
                            };
                            if i == 0 {
                                for p in
                                    self.pins.values_mut().filter(|p| !p.data["trip"].is_null())
                                {
                                    p.stale = true;
                                }
                            }
                        }
                    }
                }
                Message::Route(generation, result) if generation == self.route_generation => {
                    self.route_pending = false;
                    if let Ok(data) = result {
                        if data["rows"].as_array().is_some_and(|r| !r.is_empty()) {
                            self.route = data;
                        }
                    }
                }
                Message::Places(generation, result) if generation == self.query_generation => {
                    self.search_pending = false;
                    self.search_result=result.unwrap_or_else(|_|json!({"error":"Address search unavailable. Try a postcode or choose on the map."}));
                }
                Message::Place(generation, result) if generation == self.query_generation => {
                    self.search_pending = false;
                    match result {
                        Ok(p) => self.choose_place(p),
                        Err(_) => self.status = "Address details unavailable.".into(),
                    }
                }
                Message::Plan(generation, result) if generation == self.plan_generation => {
                    self.planning = false;
                    self.plan = result;
                }
                Message::Location(explicit, place) => {
                    if let Some(p) = place {
                        if explicit
                            || (self.location.is_none() && self.view.lat == MapView::default().lat)
                        {
                            self.focus(&p)
                        }
                        self.location = Some(p);
                        self.status.clear()
                    } else {
                        self.status =
                            "Location unavailable · use the map or choose an address".into()
                    }
                }
                _ => {}
            }
        }
        if self.picker.is_some()
            && !self.search_pending
            && !self.query.is_empty()
            && self.query_at.elapsed() >= Duration::from_millis(450)
            && self.search_result.is_null()
        {
            if busapp::model_value("lookup", &json!({"q":self.query})).is_null() {
                return;
            }
            self.search_pending = true;
            let q = self.query.clone();
            let generation = self.query_generation;
            let (lat, lng) = self
                .location
                .as_ref()
                .map(|p| (p.lat, p.lng))
                .unwrap_or((self.view.lat, self.view.lng));
            let s = self.search_session.clone();
            self.work(move |n| Message::Places(generation, n.places(&q, lat, lng, &s)));
        }
    }
    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Busmap")
                    .size(23.)
                    .strong()
                    .color(self.accent()),
            );
            ui.add_space(18.);
            for tab in [Tab::Map, Tab::Plan, Tab::Saved, Tab::Settings] {
                if ui
                    .selectable_label(self.tab == tab, RichText::new(tab.label()).size(16.))
                    .clicked()
                {
                    self.tab = tab;
                    self.picker = None;
                    self.query_generation += 1;
                    self.search_pending = false;
                    self.map_pick = false;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    self.poll(true)
                }
                if ui.button("My location").clicked() {
                    self.locate(true)
                }
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {}",
                        self.feed_status[0], self.feed_status[1]
                    ))
                    .small(),
                );
            });
        });
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        if let Some(pick) = self.picker {
            self.picker_ui(ui, pick);
            return;
        }
        match self.tab {
            Tab::Map => self.tracking(ui),
            Tab::Plan => self.planner(ui),
            Tab::Saved => self.saved(ui),
            Tab::Settings => self.settings(ui),
        }
    }
    fn tracking(&mut self, ui: &mut egui::Ui) {
        ui.heading("Live tracking");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_buses, "Buses");
            ui.checkbox(&mut self.show_stops, "Stops");
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.filter)
                .hint_text("Filter service or stop")
                .desired_width(f32::INFINITY),
        );
        if let Some(pin) = self
            .selected
            .as_ref()
            .and_then(|id| self.pins.get(id))
            .cloned()
        {
            ui.separator();
            ui.heading(pin.data["title"].as_str().unwrap_or(""));
            if ui.button("Close details").clicked() {
                self.selected = None;
                self.route = Value::Null;
                self.route_trip = None;
                self.route_generation += 1;
                self.planned = false;
                return;
            }
            if pin.data["trip"].is_null() {
                if let Some(place) = Place::from_value(&pin.data) {
                    ui.horizontal(|ui| {
                        if ui.button("From here").clicked() {
                            self.from = Some(place.clone());
                            self.tab = Tab::Plan;
                            self.invalidate_plan()
                        }
                        if ui.button("To here").clicked() {
                            self.to = Some(place.clone());
                            self.tab = Tab::Plan;
                            self.invalidate_plan()
                        }
                        if ui.button("Save").clicked() {
                            self.prefs.places.push(place.clone());
                            self.persist();
                            self.status = "Place saved".into()
                        }
                    });
                }
                let vehicles: Vec<_> = self
                    .pins
                    .values()
                    .filter(|p| !p.stale && !p.data["trip"].is_null())
                    .map(|p| &p.data["trip"])
                    .collect();
                let board = busapp::model_value(
                    "board",
                    &json!({"id":pin.data["id"],"departures":pin.data["departures"],"vehicles":vehicles,"now":now()}),
                );
                for d in board["departures"].as_array().into_iter().flatten() {
                    let name = format!(
                        "{}   {}\n{}",
                        d["line"].as_str().unwrap_or(""),
                        d["destination"].as_str().unwrap_or(""),
                        d["status"].as_str().or(d["time"].as_str()).unwrap_or("")
                    );
                    if ui
                        .add_sized([ui.available_width(), 52.], egui::Button::new(name))
                        .clicked()
                    {
                        self.select_departure(d.clone());
                    }
                }
                if board["departures"].as_array().is_none_or(|d| d.is_empty()) {
                    ui.label("No upcoming departures.");
                }
                return;
            }
            if pin.stale {
                ui.label(RichText::new("Last known position").color(Color32::GRAY));
            }
            for row in pin.data["rows"].as_array().into_iter().flatten() {
                ui.label(row.as_str().unwrap_or(""));
            }
        }
        if self.planned {
            ui.heading(&self.route_title);
            ui.label("Scheduled service · live position unavailable");
            if ui.button("Close route").clicked() {
                self.planned = false;
                self.route = Value::Null;
                self.route_trip = None;
                self.route_generation += 1;
                return;
            }
        }
        if self.route_pending && self.route.is_null() {
            ui.spinner();
            ui.label("Loading journey…");
        }
        if let Some(rows) = self.route["rows"].as_array().cloned() {
            let next = self.route["next"].as_u64().unwrap_or(0) as usize;
            for (i, row) in rows.iter().enumerate() {
                let prefix = if self.planned {
                    "•"
                } else if i < next {
                    "✓"
                } else if i == next {
                    "Next"
                } else {
                    "•"
                };
                if ui
                    .add_sized(
                        [ui.available_width(), 44.],
                        egui::Button::new(format!(
                            "{prefix}  {}\n{}",
                            row["name"].as_str().unwrap_or(""),
                            row["time"].as_str().unwrap_or("")
                        )),
                    )
                    .clicked()
                {
                    if let (Some(lat), Some(lng)) =
                        (row["point"][0].as_f64(), row["point"][1].as_f64())
                    {
                        self.focus(&Place::new("Route stop", lat, lng))
                    }
                }
            }
            return;
        }
        ui.separator();
        ui.label(RichText::new("Nearby").strong());
        let mut pins: Vec<_> = self
            .pins
            .iter()
            .filter_map(|(id, p)| {
                let title = p.data["title"].as_str()?;
                let bus = !p.data["trip"].is_null();
                let line = p.data["line"].as_str().unwrap_or("");
                if (bus && !self.show_buses)
                    || (!bus && !self.show_stops)
                    || (bus && p.stale && !self.prefs.show_stale)
                    || !format!("{line} {title}")
                        .to_lowercase()
                        .contains(&self.filter.to_lowercase())
                {
                    return None;
                }
                let lat = p.data["lat"].as_f64()?;
                let lng = p.data["lng"].as_f64()?;
                let metres =
                    ((lat - self.view.lat).hypot((lng - self.view.lng) * 0.54) * 111000.) as i64;
                Some((id.clone(), format!("{line}  {title}"), metres, p.stale))
            })
            .collect();
        pins.sort_by_key(|p| p.2);
        for (id, title, metres, stale) in pins.into_iter().take(50) {
            if ui
                .add_sized(
                    [ui.available_width(), 42.],
                    egui::Button::new(format!(
                        "{title}\n{metres} m{}",
                        if stale { " · last seen" } else { "" }
                    )),
                )
                .clicked()
            {
                let place = self.pins.get(&id).and_then(|p| Place::from_value(&p.data));
                self.select_pin(id);
                if let Some(p) = place {
                    self.focus(&p);
                }
            }
        }
    }
    fn planner(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plan a journey");
        if ui
            .add_sized(
                [ui.available_width(), 48.],
                egui::Button::new(format!(
                    "From\n{}",
                    self.from
                        .as_ref()
                        .map(|p| p.title.as_str())
                        .unwrap_or("Current location")
                )),
            )
            .clicked()
        {
            self.open_picker(Pick::From)
        }
        if ui
            .add_sized(
                [ui.available_width(), 48.],
                egui::Button::new(format!(
                    "To\n{}",
                    self.to
                        .as_ref()
                        .map(|p| p.title.as_str())
                        .unwrap_or("Where to?")
                )),
            )
            .clicked()
        {
            self.open_picker(Pick::To)
        }
        ui.horizontal(|ui| {
            if ui.button("Swap").clicked() {
                if self.from.is_none() {
                    self.from = self.location.clone()
                }
                std::mem::swap(&mut self.from, &mut self.to);
                self.invalidate_plan()
            }
            if ui.selectable_label(!self.later, "Now").clicked() {
                self.later = false;
                self.invalidate_plan()
            }
            if ui.selectable_label(self.later, "Leave later").clicked() {
                self.later = true;
                self.invalidate_plan()
            }
        });
        if self.later {
            let today = chrono::Utc::now()
                .with_timezone(&chrono_tz::Europe::London)
                .date_naive();
            let previous = (self.day_offset, self.hour, self.minute);
            egui::ComboBox::from_id_salt("date")
                .selected_text(
                    (today + chrono::Duration::days(self.day_offset))
                        .format("%a %-d %b")
                        .to_string(),
                )
                .show_ui(ui, |ui| {
                    for day in 0..=28 {
                        ui.selectable_value(
                            &mut self.day_offset,
                            day,
                            (today + chrono::Duration::days(day))
                                .format("%a %-d %b")
                                .to_string(),
                        );
                    }
                });
            ui.horizontal(|ui| {
                ui.label("UK time");
                ui.add(egui::DragValue::new(&mut self.hour).range(0..=23));
                ui.label(":");
                ui.add(egui::DragValue::new(&mut self.minute).range(0..=59));
            });
            if previous != (self.day_offset, self.hour, self.minute) {
                self.invalidate_plan()
            }
        }
        if ui
            .add_enabled_ui(!self.planning, |ui| {
                ui.add_sized(
                    [ui.available_width(), 44.],
                    egui::Button::new(RichText::new("Find journeys").color(Color32::WHITE))
                        .fill(self.accent()),
                )
            })
            .inner
            .clicked()
        {
            self.start_plan()
        }
        if self.planning {
            ui.spinner();
            ui.label("Checking buses and walking routes…");
        }
        if let (Some(from), Some(to)) =
            (self.from.clone().or(self.location.clone()), self.to.clone())
        {
            if ui.button("Save journey").clicked() {
                self.prefs.journeys.push(SavedJourney { from, to });
                self.persist();
                self.status = "Journey saved".into();
            }
        }
        if let Some(routes) = self.plan["routes"].as_array() {
            if routes.is_empty() {
                ui.label("No matching journeys.");
            }
            for (i, route) in routes.iter().enumerate() {
                let walk = route["mode"] == "walk";
                let text = format!(
                    "{} → {}   ·   {} min {}",
                    route["leave"].as_str().unwrap_or(""),
                    route["finish"].as_str().unwrap_or(""),
                    route["duration"],
                    if walk {
                        if route["fastest"] == true {
                            "· Walk · Fastest"
                        } else {
                            "· Walk"
                        }
                    } else {
                        "· Bus"
                    }
                );
                egui::CollapsingHeader::new(RichText::new(text).strong())
                    .id_salt(("journey", i))
                    .default_open(i == 0)
                    .show(ui, |ui| {
                        if walk {
                            ui.label(format!(
                                "Walk about {:.1} km",
                                route["distanceMetres"].as_f64().unwrap_or_default() / 1000.
                            ));
                        } else {
                            ui.label(format!("Walk {} min to the stop", route["walkIn"]));
                            for leg in route["legs"].as_array().into_iter().flatten() {
                                ui.label(format!(
                                    "{}   {} → {}\n{} to {}\nTowards {}",
                                    leg["line"].as_str().unwrap_or(""),
                                    leg["depart"].as_str().unwrap_or(""),
                                    leg["arrive"].as_str().unwrap_or(""),
                                    leg["from"]["title"].as_str().unwrap_or(""),
                                    leg["to"]["title"].as_str().unwrap_or(""),
                                    leg["destination"].as_str().unwrap_or("")
                                ));
                            }
                            ui.label(format!("Walk {} min at destination", route["walkOut"]));
                        }
                    });
            }
            if self.plan["busAvailable"] == false {
                ui.label("Bus timetable unavailable.");
            }
            if self.plan["walkingAvailable"] == false {
                ui.label("Walking route unavailable.");
            }
            if routes.iter().any(|r| r["mode"] == "walk") {
                ui.hyperlink_to(
                    "Walking routes · OSRM · © OpenStreetMap contributors",
                    "https://www.openstreetmap.org/copyright",
                );
            }
        }
    }
    fn picker_ui(&mut self, ui: &mut egui::Ui, pick: Pick) {
        ui.horizontal(|ui| {
            if ui.button("Back").clicked() {
                self.picker = None;
                self.query_generation += 1;
                self.search_pending = false;
                self.map_pick = false;
            }
            ui.heading(match pick {
                Pick::From => "Start from",
                Pick::To => "Travel to",
                Pick::Save => "Save a place",
            });
        });
        if pick == Pick::Save {
            ui.add(
                egui::TextEdit::singleline(&mut self.save_name)
                    .hint_text("Name (optional)")
                    .desired_width(f32::INFINITY),
            );
        }
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Address, postcode or stop")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            self.query_generation += 1;
            self.query_at = Instant::now();
            self.search_pending = false;
            self.search_result = Value::Null;
        }
        if ui.button("Choose on map").clicked() {
            self.map_pick = true;
            self.status = "Click a point on the map".into()
        }
        if let Some(place) = self.location.clone() {
            if ui.button("Current location").clicked() {
                self.choose_place(place);
                return;
            }
        }
        if ui.button("Map centre").clicked() {
            self.choose_place(Place::new("Map centre", self.view.lat, self.view.lng));
            return;
        }
        let local: Vec<_> = self
            .prefs
            .places
            .iter()
            .chain(self.presets.iter())
            .filter(|p| {
                self.query
                    .to_lowercase()
                    .split_whitespace()
                    .all(|q| p.title.to_lowercase().contains(q.trim_matches(',')))
            })
            .take(15)
            .cloned()
            .collect();
        let mut local = local;
        if !self.query.trim().is_empty() {
            let query = self.query.to_lowercase();
            local.extend(
                self.pins
                    .values()
                    .filter(|p| p.data["trip"].is_null())
                    .filter_map(|pin| Place::from_value(&pin.data))
                    .filter(|p| p.title.to_lowercase().contains(&query))
                    .take(12),
            );
        }
        for p in local {
            if ui
                .add_sized([ui.available_width(), 34.], egui::Button::new(&p.title))
                .clicked()
            {
                self.choose_place(p);
                return;
            }
        }
        if self.search_pending {
            ui.spinner();
        }
        if let Some(message) = self.search_result["error"].as_str() {
            ui.label(message);
        }
        if let Some(p) = Place::from_value(&self.search_result["postcode"]) {
            if ui.button(&p.title).clicked() {
                self.choose_place(p);
                return;
            }
        }
        let suggestions = self.search_result["suggestions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut predictions: Vec<_> = suggestions
            .into_iter()
            .filter_map(|s| {
                let p = s["placePrediction"].clone();
                p["placeId"].as_str()?;
                Some(p)
            })
            .collect();
        predictions.sort_by_key(|p| {
            let distance = p["distanceMeters"].as_i64().unwrap_or(i64::MAX);
            if distance < 15000 {
                0
            } else if distance < 50000 {
                1
            } else {
                2
            }
        });
        for p in predictions {
            let title = p["text"]["text"].as_str().unwrap_or("");
            if ui
                .add_sized([ui.available_width(), 42.], egui::Button::new(title))
                .clicked()
            {
                let id = p["placeId"].as_str().unwrap_or("").to_owned();
                let title = title.to_owned();
                let session = self.search_session.clone();
                self.search_pending = true;
                let generation = self.query_generation;
                self.work(move |n| Message::Place(generation, n.place(&id, &session, title)));
            }
        }
        if self.search_result["suggestions"].is_array() {
            ui.label(RichText::new("Google Maps").small());
        }
    }
    fn saved(&mut self, ui: &mut egui::Ui) {
        ui.heading("Saved");
        if ui.button("+ Add a place").clicked() {
            self.open_picker(Pick::Save);
            return;
        }
        for (i, p) in self.prefs.places.clone().into_iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button(&p.title).clicked() {
                    self.to = Some(p.clone());
                    self.tab = Tab::Plan;
                    self.invalidate_plan()
                }
                if ui.small_button("Remove").clicked() {
                    self.prefs.places.remove(i);
                    self.persist();
                }
            });
        }
        ui.separator();
        ui.heading("Journeys");
        for (i, j) in self.prefs.journeys.clone().into_iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .button(format!("{} → {}", j.from.title, j.to.title))
                    .clicked()
                {
                    self.from = Some(j.from);
                    self.to = Some(j.to);
                    self.tab = Tab::Plan;
                    self.later = false;
                    self.start_plan()
                }
                if ui.small_button("Remove").clicked() {
                    self.prefs.journeys.remove(i);
                    self.persist();
                }
            });
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Settings");
        ui.label("Map style");
        let old = self.prefs.style.clone();
        for (style, label) in [
            ("roadmap", "Google Maps"),
            ("satellite", "Satellite"),
            ("terrain", "Terrain"),
            ("osm", "OpenStreetMap"),
        ] {
            ui.radio_value(&mut self.prefs.style, style.to_owned(), label);
        }
        if old != self.prefs.style {
            self.change_provider();
            self.persist();
        }
        let mut changed = ui
            .checkbox(&mut self.prefs.calm, "Calm map colours")
            .changed();
        changed |= ui
            .checkbox(&mut self.prefs.auto_location, "Find my location on launch")
            .changed();
        changed |= ui
            .checkbox(&mut self.prefs.show_stale, "Show last known buses")
            .changed();
        changed |= ui
            .checkbox(&mut self.prefs.direct, "Direct journeys only")
            .changed();
        ui.label("Accent colour");
        ui.horizontal(|ui| {
            for (color, label) in [
                ([20, 86, 172], "Ocean"),
                ([129, 58, 135], "Plum"),
                ([0, 115, 99], "Forest"),
            ] {
                if ui
                    .radio_value(&mut self.prefs.accent, color, label)
                    .changed()
                {
                    changed = true
                }
            }
        });
        if changed {
            self.persist();
            self.style();
        }
        ui.separator();
        ui.label(format!(
            "Busmap {} · Native Rust / wgpu",
            env!("CARGO_PKG_VERSION")
        ));
        ui.hyperlink_to(
            "Source & releases",
            "https://github.com/benjsuk/busapp/releases",
        );
    }
    fn map(&mut self, ui: &mut egui::Ui) {
        self.frame += 1;
        let (rect, response) = ui.allocate_exact_size(
            ui.available_size().max(egui::vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0., Color32::from_rgb(224, 233, 233));
        if response.dragged() {
            let delta = ui.input(|i| i.pointer.delta());
            self.view.pan(delta);
            self.map_changed();
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 12. {
                let pointer = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                self.view
                    .zoom_at(if scroll > 0. { 1 } else { -1 }, rect, pointer);
                self.map_changed();
            }
        }
        if response.double_clicked() {
            let p = response.interact_pointer_pos().unwrap_or(rect.center());
            self.view.zoom_at(1, rect, p);
            self.map_changed();
        }
        let tiles = self.view.tiles(rect);
        let visible: Vec<_> = tiles.iter().map(|(tile, _)| *tile).collect();
        let settled = self.center_change.elapsed() > Duration::from_millis(180);
        let attributed = self.osm || !self.attribution.is_empty();
        if !self.smoke && settled {
            if let Some(session) = self
                .session
                .clone()
                .filter(|_| self.attributed_tiles != visible && !self.attribution_pending)
            {
                let bounds = self.view.bounds(rect);
                let generation = self.map_generation;
                let z = self.view.zoom;
                let keys = visible.clone();
                self.attribution_pending = true;
                self.work(move |n| {
                    Message::Attribution(generation, keys, n.attribution(&session, z, bounds))
                });
            }
            if self.osm || (self.session.is_some() && self.attributed_tiles == visible) {
                for (tile, _) in &tiles {
                    if self.pending_tiles.len() >= 6 {
                        break;
                    }
                    if self.textures.contains_key(tile)
                        || self.pending_tiles.contains(tile)
                        || self
                            .failed_tiles
                            .get(tile)
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(20))
                    {
                        continue;
                    }
                    let tile = *tile;
                    let generation = self.map_generation;
                    let session = self.session.clone();
                    self.pending_tiles.insert(tile);
                    self.work(move |n| {
                        Message::Tile(generation, tile, n.tile(tile, session.as_deref()))
                    });
                }
            }
        }
        if attributed {
            for (tile, bounds) in &tiles {
                if let Some(texture) = self.textures.get_mut(tile) {
                    map::tile_image(
                        &painter,
                        *bounds,
                        &texture.handle,
                        self.prefs.calm && self.osm,
                    );
                    texture.used = self.frame;
                }
            }
        }
        if self.osm {
            if self.textures.len() > 96 {
                let mut old: Vec<_> = self
                    .textures
                    .iter()
                    .filter(|(k, _)| !visible.contains(k))
                    .map(|(k, v)| (*k, v.used))
                    .collect();
                old.sort_by_key(|p| p.1);
                for (k, _) in old.into_iter().take(self.textures.len() - 96) {
                    self.textures.remove(&k);
                }
            }
        } else {
            self.textures.retain(|k, _| visible.contains(k));
        }
        self.failed_tiles
            .retain(|_, t| t.elapsed() < Duration::from_secs(20));
        if self.session_pending || self.attribution_pending || self.pending_tiles.len() > 0 {
            painter.text(
                rect.left_top() + egui::vec2(14., 12.),
                egui::Align2::LEFT_TOP,
                "Loading map…",
                FontId::proportional(14.),
                INK,
            );
        }
        if !self.route.is_null() {
            let path: Vec<_> = self.route["line"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some(self.view.screen(rect, p[0].as_f64()?, p[1].as_f64()?)))
                .collect();
            if path.len() > 1 {
                painter.add(egui::Shape::line(path, Stroke::new(4_f32, self.accent())));
            }
            for row in self.route["rows"].as_array().into_iter().flatten() {
                if let (Some(lat), Some(lng)) = (row["point"][0].as_f64(), row["point"][1].as_f64())
                {
                    let p = self.view.screen(rect, lat, lng);
                    if rect.contains(p) {
                        painter.circle(p, 4., Color32::WHITE, Stroke::new(2_f32, self.accent()));
                    }
                }
            }
        }
        let pointer = response.interact_pointer_pos();
        let mut picked = None;
        let mut best = f32::INFINITY;
        let filter = self.filter.to_lowercase();
        let [north, south, east, west] = self.view.bounds(rect.expand(36.));
        let current_time = now();
        for (id, pin) in &self.pins {
            let p = &pin.data;
            let bus = !p["trip"].is_null();
            let stale =
                pin.stale || bus && current_time - stamp(&p["trip"]).unwrap_or(pin.seen) > 90000;
            if (bus && !self.show_buses)
                || (!bus && !self.show_stops)
                || (bus && stale && !self.prefs.show_stale && self.selected.as_ref() != Some(id))
            {
                continue;
            }
            let (Some(lat), Some(lng)) = (p["lat"].as_f64(), p["lng"].as_f64()) else {
                continue;
            };
            if lat > north || lat < south || lng > east || lng < west {
                continue;
            }
            if !filter.is_empty()
                && !format!(
                    "{} {}",
                    p["line"].as_str().unwrap_or(""),
                    p["title"].as_str().unwrap_or("")
                )
                .to_lowercase()
                .contains(&filter)
            {
                continue;
            }
            let center = self.view.screen(rect, lat, lng);
            if !rect.expand(32.).contains(center) {
                continue;
            }
            let chosen = self.selected.as_ref() == Some(id);
            if bus {
                let line = p["line"].as_str().unwrap_or("Bus");
                let width = (line.len() as f32 * 8. + 22.).max(42.);
                let marker = Rect::from_center_size(center, egui::vec2(width, 28.));
                let color = if stale {
                    Color32::GRAY
                } else {
                    route_color(line)
                };
                painter.rect_filled(marker, 9., color);
                painter.rect_stroke(
                    marker,
                    9.,
                    Stroke::new(
                        if chosen { 3_f32 } else { 1.5_f32 },
                        if chosen {
                            Color32::from_rgb(255, 128, 62)
                        } else {
                            Color32::WHITE
                        },
                    ),
                    egui::StrokeKind::Outside,
                );
                painter.text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    line,
                    FontId::proportional(15.),
                    Color32::WHITE,
                );
                if let Some(bearing) = p["bearing"].as_f64() {
                    let a = bearing.to_radians() as f32;
                    let d = egui::vec2(a.sin(), -a.cos());
                    let right = egui::vec2(-d.y, d.x);
                    let edge = (width / 2.0 / (d.x.abs().max(0.01))).min(14. / d.y.abs().max(0.01));
                    let tip = center + d * (edge + 10.);
                    let base = center + d * (edge + 2.);
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip, base + right * 5., base - right * 5.],
                        color,
                        Stroke::new(1_f32, Color32::WHITE),
                    ));
                }
            } else {
                painter.circle(
                    center,
                    if chosen { 9. } else { 6. },
                    Color32::WHITE,
                    Stroke::new(if chosen { 3_f32 } else { 2_f32 }, GREEN),
                );
            }
            if let Some(pos) = pointer {
                let distance = center.distance(pos);
                if distance < if bus { 25. } else { 12. } && distance < best {
                    best = distance;
                    picked = Some(id.clone());
                }
            }
        }
        if let Some(p) = self.location.as_ref() {
            let point = self.view.screen(rect, p.lat, p.lng);
            painter.circle(
                point,
                7.,
                Color32::from_rgb(42, 135, 245),
                Stroke::new(2_f32, Color32::WHITE),
            );
        }
        if response.clicked() && !response.double_clicked() {
            if self.map_pick {
                if let Some(pos) = pointer {
                    let (lat, lng) = self.view.coordinate(rect, pos);
                    self.choose_place(Place::new("Map point", lat, lng));
                }
            } else if let Some(id) = picked {
                self.select_pin(id);
            }
        }
        let controls = Rect::from_min_size(
            rect.right_top() + egui::vec2(-100., 12.),
            egui::vec2(90., 38.),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(controls), |ui| {
            ui.horizontal(|ui| {
                if ui.button("−").clicked() {
                    self.view.zoom_at(-1, rect, rect.center());
                    self.map_changed();
                }
                if ui.button("+").clicked() {
                    self.view.zoom_at(1, rect, rect.center());
                    self.map_changed();
                }
            })
        });
        let text = if self.osm {
            "© OpenStreetMap contributors".to_owned()
        } else if self.attribution.is_empty() {
            "Google Maps".into()
        } else {
            format!("Google Maps · {}", self.attribution)
        };
        let attr = Rect::from_min_max(
            rect.left_bottom() - egui::vec2(0., 27.),
            rect.right_bottom(),
        );
        painter.rect_filled(attr, 0., Color32::from_white_alpha(235));
        ui.scope_builder(egui::UiBuilder::new().max_rect(attr.shrink(4.)), |ui| {
            ui.horizontal(|ui| {
                ui.hyperlink_to(
                    text,
                    if self.osm {
                        "https://www.openstreetmap.org/copyright"
                    } else {
                        "https://maps.google.com"
                    },
                );
                if self.osm {
                    ui.hyperlink_to("Fix the map", "https://www.openstreetmap.org/fixthemap");
                }
            });
        });
    }
}

fn stamp(v: &Value) -> Option<i64> {
    v["lastSeenAtTelemetrySource"]
        .as_i64()
        .or_else(|| v["lastSeenAtTelemetrySource"].as_str()?.parse().ok())
        .or_else(|| v["updateTime"].as_i64())
        .or_else(|| v["updateTime"].as_str()?.parse().ok())
}
fn stamp_value(v: &Value) -> i64 {
    stamp(v).unwrap_or(0)
}
fn route_color(line: &str) -> Color32 {
    let colors = [
        [9, 95, 159],
        [160, 62, 128],
        [4, 119, 111],
        [107, 74, 177],
        [190, 72, 24],
        [37, 86, 182],
    ];
    let hash = line
        .bytes()
        .fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
    let c = colors[hash % colors.len()];
    Color32::from_rgb(c[0], c[1], c[2])
}

impl eframe::App for Busmap {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.process_messages();
        self.poll(false);
        egui::TopBottomPanel::top("navigation")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(12.))
            .show(ctx, |ui| self.nav(ui));
        if !self.status.is_empty() {
            egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&self.status);
                    if ui.button("Dismiss").clicked() {
                        self.status.clear();
                    }
                });
            });
        }
        egui::SidePanel::left("sidebar")
            .default_width(345.)
            .min_width(290.)
            .max_width(470.)
            .resizable(true)
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(14.))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.sidebar(ui));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ctx, |ui| self.map(ui));
        if self.smoke {
            if let Some(path) = std::env::var_os("BUSMAP_SMOKE_SCREENSHOT") {
                if !self.screenshot_requested && self.frame >= 2 {
                    self.screenshot_requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                }
                ctx.input(|input| {
                    for event in &input.events {
                        if let egui::Event::Screenshot { image, .. } = event {
                            let bytes: Vec<u8> =
                                image.pixels.iter().flat_map(|p| p.to_array()).collect();
                            let _ = image::save_buffer(
                                &path,
                                &bytes,
                                image.size[0] as u32,
                                image.size[1] as u32,
                                image::ColorType::Rgba8,
                            );
                        }
                    }
                });
            }
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.picker.is_some() || self.center_change.elapsed() < Duration::from_secs(1) {
                150
            } else {
                1000
            },
        ));
    }
}
fn main() -> eframe::Result {
    let log = std::env::var_os("BUSMAP_STARTUP_LOG")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|p| {
                std::path::PathBuf::from(p)
                    .join("Busmap")
                    .join("startup.log")
            })
        });
    if let Some(path) = log.clone() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        std::panic::set_hook(Box::new(move |info| {
            let _ = fs::write(
                &path,
                format!("{info}\n{}", std::backtrace::Backtrace::force_capture()),
            );
        }));
    }
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280., 820.])
            .with_min_inner_size([700., 500.]),
        ..Default::default()
    };
    if let Ok(image) = image::load_from_memory(include_bytes!("../../web/192.png")) {
        let rgba = image.to_rgba8();
        options.viewport = options.viewport.with_icon(egui::IconData {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        });
    }
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
        setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
            adapters
                .iter()
                .filter(|adapter| surface.is_none_or(|s| adapter.is_surface_supported(s)))
                .min_by_key(|adapter| match adapter.get_info().device_type {
                    wgpu::DeviceType::DiscreteGpu => 0,
                    wgpu::DeviceType::IntegratedGpu => 1,
                    wgpu::DeviceType::VirtualGpu => 2,
                    wgpu::DeviceType::Other => 3,
                    wgpu::DeviceType::Cpu => 4,
                })
                .cloned()
                .ok_or_else(|| {
                    "No compatible DirectX 12 or Vulkan graphics adapter was found.".to_owned()
                })
        }));
    }
    let result = eframe::run_native(
        "Busmap",
        options,
        Box::new(|cc| Ok(Box::new(Busmap::new(cc)))),
    );
    if let (Err(error), Some(path)) = (&result, log) {
        let _ = fs::write(path, error.to_string());
    }
    result
}
