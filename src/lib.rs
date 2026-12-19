mod address;
mod board;
mod direction;
mod feed;
#[cfg(any(target_os = "ios", feature = "ios-check"))]
mod ios;
mod journey;
mod planner;
use serde_json::{json, Value};

pub fn model(input: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(input) else {
        return "{}".into();
    };
    let d = &v["data"];
    if v["kind"] == "lookup" {
        return address::lookup(d["q"].as_str().unwrap_or("")).to_string();
    }
    if v["kind"] == "rankPredictions" {
        return address::rank_predictions(d).to_string();
    }
    if v["kind"] == "placeMatches" {
        let query = d["q"].as_str().unwrap_or("");
        let items = d["items"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter(|p| address::matches(p["title"].as_str().unwrap_or(""), query))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        return json!(items).to_string();
    }
    if v["kind"] == "board" {
        return board::visible(&v["data"]).to_string();
    }
    if v["kind"] == "walkRequest" {
        return json!(planner::walk_request(&d["from"], &d["to"])).to_string();
    }
    if v["kind"] == "plan" {
        return planner::search(&v["data"]).to_string();
    }
    if v["kind"] == "departureLabel" {
        return json!(planner::departure_label(d.as_i64().unwrap_or_default())).to_string();
    }
    if v["kind"] == "departureWindow" {
        let now = d["now"].as_i64().unwrap_or_default();
        let at = d["at"].as_i64();
        return json!({"min":now,"max":now.saturating_add(planner::DEPARTURE_LIMIT),
            "valid":at.is_some_and(|at|planner::valid_departure(at,now))})
        .to_string();
    }
    if v["kind"] == "london" {
        return json!(planner::london(v["data"].as_str().unwrap_or(""))).to_string();
    }
    if v["kind"] == "journey" {
        return journey::route(&v["data"]).to_string();
    }
    if v["kind"] == "bearing" {
        return json!({"bearing":direction::movement(&v["data"]["from"],&v["data"]["to"])})
            .to_string();
    }
    let bus = v["kind"] == "buses";
    let result = feed::parse(&v["data"], bus);
    let label = if bus { "buses" } else { "stops" };
    let Ok(items) = result else {
        return json!({"message":format!("{label} unavailable"),"pins":[]}).to_string();
    };
    let mut pins = Vec::new();
    for p in items {
        pins.push(
            json!({"id":p.id,"lat":p.lat,"lng":p.lng,"line":p.line,"title":p.title,"rows":p.rows,"bearing":direction::reported(&p.trip),"trip":p.trip,"departures":p.departures}),
        );
    }
    json!({"message":format!("{} {label}",pins.len()),"pins":pins}).to_string()
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::cell::RefCell;
    thread_local! {static BUFFER:RefCell<Vec<u8>>=RefCell::new(Vec::new());}
    #[no_mangle]
    pub extern "C" fn input(len: usize) -> *mut u8 {
        BUFFER.with(|buf| {
            let mut b = buf.borrow_mut();
            b.resize(len, 0);
            b.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn process() -> usize {
        BUFFER.with(|buf| {
            let mut b = buf.borrow_mut();
            *b = super::model(std::str::from_utf8(&b).unwrap_or("")).into_bytes();
            b.len()
        })
    }
    #[no_mangle]
    pub extern "C" fn output() -> *const u8 {
        BUFFER.with(|buf| buf.borrow().as_ptr())
    }
}
