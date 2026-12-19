// Shared timetable search. Use only published calls on the same service and trip.
use chrono::{DateTime, NaiveDateTime, TimeZone};
use chrono_tz::Europe::London;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub fn london(input: &str) -> Option<i64> {
    let local = NaiveDateTime::parse_from_str(input, "%Y-%m-%dT%H:%M").ok()?;
    London
        .from_local_datetime(&local)
        .earliest()
        .map(|d| d.timestamp_millis())
}
pub const DEPARTURE_LIMIT: i64 = 28 * 86_400_000;
pub fn valid_departure(at: i64, now: i64) -> bool {
    at >= now.saturating_sub(60_000) && at <= now.saturating_add(DEPARTURE_LIMIT)
}
pub fn departure_label(at: i64) -> String {
    if at == 0 {
        return "Now".into();
    }
    DateTime::from_timestamp_millis(at)
        .map(|t| {
            t.with_timezone(&London)
                .format("%a %-d %b · %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "Choose departure time".into())
}
pub fn clock(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|t| t.with_timezone(&London).format("%H:%M").to_string())
        .unwrap_or_default()
}
fn ms(v: &Value) -> Option<i64> {
    Some(
        DateTime::parse_from_rfc3339(v["value"].as_str()?)
            .ok()?
            .timestamp_millis(),
    )
}
fn distance(a: &Value, b: &Value) -> f64 {
    let lat = |v: &Value| v["lat"].as_f64().unwrap_or_default();
    let lng = |v: &Value| v["lng"].as_f64().unwrap_or_default();
    ((lat(a) - lat(b)).hypot((lng(a) - lng(b)) * lat(a).to_radians().cos())) * 111195.
}
// Request pedestrian routing only for a user-initiated journey search.
pub fn walk_request(from: &Value, to: &Value) -> Option<String> {
    let point = |p: &Value| {
        let lat = p["lat"].as_f64()?;
        let lng = p["lng"].as_f64()?;
        ((49.0..=61.0).contains(&lat) && (-9.0..=2.0).contains(&lng))
            .then(|| format!("{lng:.5},{lat:.5}"))
    };
    let a = point(from)?;
    let b = point(to)?;
    if a == b {
        return None;
    }
    Some(format!("https://routing.openstreetmap.de/routed-foot/route/v1/driving/{a};{b}?overview=false&steps=false&generate_hints=false"))
}

fn walking_option(data: &Value, at: i64) -> Option<Value> {
    if data["code"] != "Ok" {
        return None;
    }
    let route = &data["routes"][0];
    let seconds = route["duration"].as_f64()?;
    let metres = route["distance"].as_f64()?;
    if !(0.0..=604800.0).contains(&seconds) || !(0.0..=1_000_000.0).contains(&metres) {
        return None;
    }
    // Include time to reach the pedestrian network from each endpoint.
    let waypoints = data["waypoints"].as_array()?;
    if waypoints.len() != 2 {
        return None;
    }
    let mut extra = 0.0;
    for waypoint in waypoints {
        let gap = waypoint["distance"].as_f64()?;
        if !(0.0..=100.0).contains(&gap) {
            return None;
        }
        extra += gap;
    }
    let duration = ((seconds + extra / 1.25) / 60.0).ceil().max(1.0) as i64;
    let end = at.checked_add(duration * 60000)?;
    Some(
        json!({"mode":"walk","leave":clock(at),"finish":clock(end),"at":at,"end":end,
        "duration":duration,"distanceMetres":(metres+extra).round(),
        "walkIn":0,"walkOut":0,"change":0,"legs":[]}),
    )
}
#[derive(Clone)]
struct Call {
    key: String,
    stop: Value,
    depart: Option<i64>,
    arrive: Option<i64>,
    walk: i64,
    line: String,
    dest: String,
    operator: String,
}
fn calls(d: &Value) -> Vec<Call> {
    let stops: HashMap<_, _> = d["Stops"]["Stop"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some((s["StopLabel"].as_str()?, s)))
        .collect();
    d["Events"]["Event"].as_array().into_iter().flatten().filter_map(|e|{
 let stop=stops.get(e["StopLabel"].as_str()?)?;
 let t=&e["Trip"];let s=&t["Service"];
 let key=format!("{}:{}",s["ServiceId"].as_str()?,t["TripId"].as_str()?);
 let a=&e["ScheduledArrivalTime"];let b=&e["ScheduledDepartureTime"];
 let pickup=a["StopActivity"]=="pickUpOnly"||b["StopActivity"]=="pickUpOnly";
 let drop=a["StopActivity"]=="setDownOnly"||b["StopActivity"]=="setDownOnly";
 let walk=stop["WalkLeg"]["LegPath"]["TotalDistance"].as_f64()?;
 Some(Call{key,stop:json!({"id":stop["StopLabel"],"title":stop["Name"],"lat":stop["Geocode"]["Latitude"].as_f64()?,"lng":stop["Geocode"]["Longitude"].as_f64()?}),depart:if drop{None}else{ms(&e["EstimatedDepartureTime"]).or_else(||ms(b))},arrive:if pickup{None}else{ms(&e["EstimatedArrivalTime"]).or_else(||ms(a)).or_else(||ms(b))},walk:(walk/75.).ceil() as i64,line:s["ServiceNumber"].as_str()?.into(),dest:t["DestinationBoard"].as_str().unwrap_or("").into(),operator:t["Operator"].as_str().unwrap_or("Stagecoach").into()})
 }).collect()
}
#[derive(Clone, Copy)]
struct Leg<'a> {
    a: &'a Call,
    b: &'a Call,
    start: i64,
    end: i64,
}
impl Leg<'_> {
    fn data(&self) -> Value {
        json!({"line":self.a.line,"operator":self.a.operator,"destination":self.a.dest,"from":self.a.stop,"to":self.b.stop,"start":self.start,"end":self.end,"depart":clock(self.start),"arrive":clock(self.end)})
    }
}
fn legs<'a>(a: &'a [Call], b: &'a [Call]) -> Vec<Leg<'a>> {
    let mut index: HashMap<&str, Vec<&Call>> = HashMap::new();
    for c in b {
        index.entry(&c.key).or_default().push(c)
    }
    let mut out = vec![];
    for from in a {
        let Some(start) = from.depart else { continue };
        for &to in index.get(from.key.as_str()).into_iter().flatten() {
            let Some(end) = to.arrive else { continue };
            if to.stop["id"] != from.stop["id"] && end > start && end - start <= 8 * 3600000 {
                out.push(Leg {
                    a: from,
                    b: to,
                    start,
                    end,
                })
            }
        }
    }
    out
}
pub fn interchanges(from: &Value, to: &Value) -> Value {
    let direct = distance(from, to);
    let mut candidates = [
        ("Inverness", 57.48084, -4.22526),
        ("Nairn", 57.5848, -3.8709),
        ("Dingwall", 57.5953, -4.4268),
        ("Elgin", 57.6497, -3.3164),
        ("Aviemore", 57.194, -3.829),
        ("Aberdeen", 57.144, -2.097),
        ("Perth", 56.395, -3.438),
        ("Dundee", 56.462, -2.966),
        ("Fort William", 56.820, -5.106),
        ("Edinburgh", 55.956, -3.192),
        ("Glasgow", 55.865, -4.251),
    ]
    .into_iter()
    .map(|(title, lat, lng)| json!({"title":title,"lat":lat,"lng":lng}))
    .filter_map(|hub| {
        let a = distance(from, &hub);
        let b = distance(to, &hub);
        let detour = a + b - direct;
        (a > 300. && b > 300. && detour < (direct * 0.7 + 12000.).min(80000.))
            .then_some((detour, hub))
    })
    .collect::<Vec<_>>();
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    json!(candidates
        .into_iter()
        .take(3)
        .map(|(_, hub)| hub)
        .collect::<Vec<_>>())
}
pub fn search(d: &Value) -> Value {
    let at = d["at"].as_i64().unwrap_or_default();
    let from = calls(&d["from"]);
    let to = calls(&d["to"]);
    let mut hub = calls(&d["hub"]);
    for feed in d["hubs"].as_array().into_iter().flatten() {
        hub.extend(calls(feed));
    }
    type OptionRow<'a> = (i64, i64, String, i64, i64, Leg<'a>, Option<Leg<'a>>);
    let mut options = vec![];
    fn add<'a>(options: &mut Vec<OptionRow<'a>>, first: Leg<'a>, second: Option<Leg<'a>>, at: i64) {
        let last = second.unwrap_or(first);
        let leave = first.start - first.a.walk * 60000;
        if leave < at {
            return;
        }
        let reach = last.end + last.b.walk * 60000;
        let mut change = 0;
        if let Some(next) = second {
            change = (next.start - first.end) / 60000;
            if next.a.key == first.a.key || !(4..=90).contains(&change) {
                return;
            }
            // Walking via the interchange centre gives a conservative transfer allowance.
            let allowance = if first.b.stop["id"] == next.a.stop["id"] {
                0
            } else {
                first.b.walk + next.a.walk
            };
            if change < allowance + 4 || distance(&first.b.stop, &next.a.stop) > 550. {
                return;
            }
        }
        let key = format!("{}-{}", first.a.key, last.a.key);
        let score = reach
            + (first.a.walk + last.b.walk) * 30000
            + if second.is_some() { 600000 } else { 0 };
        options.push((reach, score, key, leave, change, first, second));
    }
    for leg in legs(&from, &to) {
        add(&mut options, leg, None, at)
    }
    let mut onward = legs(&hub, &to);
    onward.sort_by_key(|leg| leg.start);
    for first in legs(&from, &hub) {
        // Only visit onward vehicles within the permitted transfer window.
        let start = onward.partition_point(|leg| leg.start < first.end + 240000);
        let end = onward.partition_point(|leg| leg.start <= first.end + 5400000);
        for second in &onward[start..end] {
            add(&mut options, first, Some(*second), at)
        }
    }
    options.sort_by_key(|x| (x.0, x.1));
    let mut seen = HashSet::new();
    let mut routes: Vec<Value> = options
        .into_iter()
        .filter(|x| seen.insert(x.2.clone()))
        .take(12)
        // Format times and allocate itinerary JSON only for the displayed options.
        .map(|(reach, _, _, leave, change, first, second)| {
            let last = second.unwrap_or(first);
            let mut legs = vec![first.data()];
            if let Some(next) = second {
                legs.push(next.data())
            }
            json!({"leave":clock(leave),"finish":clock(reach),"at":leave,"end":reach,
                "walkIn":first.a.walk,"walkOut":last.b.walk,"duration":(reach-leave+59999)/60000,
                "change":change,"legs":legs})
        })
        .collect();
    let walk = walking_option(&d["walking"], at);
    let walking_available = walk.is_some();
    if let Some(mut walking) = walk {
        let end = walking["end"].as_i64().unwrap_or(i64::MAX);
        let index = routes
            .iter()
            .position(|r| r["end"].as_i64().unwrap_or(i64::MAX) > end)
            .unwrap_or(routes.len());
        if index == 0 && !routes.is_empty() {
            walking["fastest"] = json!(true);
        }
        routes.insert(index, walking);
    }
    json!({"routes":routes,"fromCount":from.len(),"toCount":to.len(),
        "walkingAvailable":walking_available,
        "busAvailable":d["busAvailable"].as_bool().unwrap_or(true)})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn feed(id: &str, min: u32, trip: &str) -> Value {
        let t = format!("2026-12-21T09:{min:02}:00Z");
        json!({"Stops":{"Stop":[{"Name":id,"StopLabel":id,"Geocode":{"Latitude":57.48,"Longitude":-4.22},"WalkLeg":{"LegPath":{"TotalDistance":150}}}]},"Events":{"Event":[{"StopLabel":id,"ScheduledArrivalTime":{"value":t},"ScheduledDepartureTime":{"value":t},"Trip":{"TripId":trip,"Service":{"ServiceId":"A","ServiceNumber":"3"}}}]}})
    }
    #[test]
    fn plan() {
        let mut d =
            json!({"at":london("2026-12-21T09:00"),"from":feed("a",5,"1"),"to":feed("b",25,"1")});
        assert_eq!(search(&d)["routes"][0]["leave"], "09:03");
        d["to"] = feed("b", 25, "2");
        assert_eq!(search(&d)["routes"], json!([]));
        let mut hub = feed("hub", 10, "1");
        hub["Events"]["Event"]
            .as_array_mut()
            .unwrap()
            .push(feed("hub", 17, "2")["Events"]["Event"][0].clone());
        d["hub"] = hub;
        assert_eq!(search(&d)["routes"][0]["change"], 7);
        d["at"] = json!(london("2026-12-21T09:04"));
        assert_eq!(search(&d)["routes"], json!([]));
        assert!(london("2026-03-29T01:30").is_none());
    }
}
