mod address;
mod appearance;
mod board;
mod cluster;
mod direction;
mod feed;
mod guide;
#[cfg(any(target_os = "ios", feature = "ios-check"))]
mod ios;
mod journey;
mod planner;
mod shared;
use serde_json::{json, Value};

pub fn model(input: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(input) else {
        return "{}".into();
    };
    model_value(v["kind"].as_str().unwrap_or(""), &v["data"]).to_string()
}

pub fn model_value(kind: &str, d: &Value) -> Value {
    if kind == "sharedJourneyVehicles" {return shared::vehicles(d);}
    if kind == "sharedJourney" {return shared::normalise(d);}
    if kind == "sharedJourneyStatus" {return shared::status(d);}
    if kind == "guideBus" {return guide::tracked_bus(d).cloned().unwrap_or(Value::Null);}
    if kind == "guideTimeline" {
        return guide::timeline(d);
    }
    if kind == "guideStatus" {return guide::status(d);}
    if kind == "guideSteps" { return guide::steps(d); }
    if kind == "version" {
        return json!(env!("CARGO_PKG_VERSION"));
    }
    if kind == "lookup" {
        return address::lookup(d["q"].as_str().unwrap_or(""));
    }
    if kind == "rankPredictions" {
        return address::rank_predictions(d);
    }
    if kind == "placeMatches" {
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
        return json!(items);
    }
    if kind == "serviceColour" {
        return json!(appearance::service_colour(d.as_str().unwrap_or("")));
    }
    if kind == "serviceForeground" {
        return json!(appearance::service_foreground(d.as_str().unwrap_or("")));
    }
    if kind == "routePalette" {
        return json!({"walk":appearance::WALK,"stale":appearance::STALE,"local":appearance::LOCAL,"localText":appearance::DARK_TEXT,"outline":appearance::AMBER_OUTLINE,"citylink":appearance::CITYLINK,"firstBus":appearance::FIRST_BUS,"flixbus":appearance::FLIXBUS,"lothian":appearance::LOTHIAN});
    }
    if kind == "segmentPreview" {
        return planner::segment_preview(d);
    }
    if kind == "screenCluster" {
        return cluster::members(d);
    }
    if kind == "board" {
        return board::visible(d);
    }
    if kind == "mapSegments" {
        return planner::map_segments(d);
    }
    if kind == "segmentGeometry" {
        return planner::segment_geometry(d);
    }
    if kind == "walkRequest" {
        return json!(planner::walk_request(&d["from"], &d["to"]));
    }
    if kind == "interchanges" {
        return planner::interchanges(&d["from"], &d["to"]);
    }
    if kind == "planningLimits" {
        return json!({"maxWalkMetres":planner::MAX_ACCESS_WALK_METRES});
    }
    if kind == "plan" {
        return planner::search(d);
    }
    if kind == "departureLabel" {
        return json!(planner::departure_label(d.as_i64().unwrap_or_default()));
    }
    if kind == "departureWindow" {
        let now = d["now"].as_i64().unwrap_or_default();
        let at = d["at"].as_i64();
        return json!({"min":now,"max":now.saturating_add(planner::DEPARTURE_LIMIT),
            "valid":at.is_some_and(|at|planner::valid_departure(at,now))});
    }
    if kind == "london" {
        return json!(planner::london(d.as_str().unwrap_or("")));
    }
    if kind == "journey" {
        return journey::route(d);
    }
    if kind == "scheduledJourney" {
        return journey::scheduled(d);
    }
    if kind == "bearing" {
        return json!({"bearing":direction::movement(&d["from"],&d["to"])});
    }
    feed_model(d, kind == "buses")
}

pub(crate) fn feed_model(data: &Value, bus: bool) -> Value {
    let result = feed::parse(data, bus);
    let label = if bus { "buses" } else { "stops" };
    let Ok(items) = result else {
        return json!({"message":format!("{label} unavailable"),"pins":[]});
    };
    let mut pins = Vec::with_capacity(items.len());
    for p in items {
        pins.push(
            json!({"id":p.id,"lat":p.lat,"lng":p.lng,"line":p.line,"title":p.title,"rows":p.rows,"bearing":direction::reported(&p.trip),"estimated":p.trip["positionEstimate"]==true,"trip":p.trip,"departures":p.departures}),
        );
    }
    json!({"message":format!("{} {label}",pins.len()),"pins":pins})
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
