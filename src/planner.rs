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
pub const MAX_ACCESS_WALK_METRES: i64 = 2000;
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

fn walking_option(data: &Value, at: i64, arrive_by: bool) -> Option<Value> {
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
    let (start, end) = if arrive_by {
        (at.checked_sub(duration * 60000)?, at)
    } else {
        (at, at.checked_add(duration * 60000)?)
    };
    Some(
        json!({"mode":"walk","leave":clock(start),"finish":clock(end),"at":start,"end":end,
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
    trip: Value,
    scheduled: Option<i64>,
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
 if !walk.is_finite() || !(0.0..=MAX_ACCESS_WALK_METRES as f64).contains(&walk) { return None; }
 Some(Call{key,stop:json!({"id":stop["StopLabel"],"title":stop["Name"],"lat":stop["Geocode"]["Latitude"].as_f64()?,"lng":stop["Geocode"]["Longitude"].as_f64()?}),depart:if drop{None}else{crate::feed::expected_for_trip(t,ms(b),ms(&e["EstimatedDepartureTime"])).or_else(||ms(b))},arrive:if pickup{None}else{crate::feed::expected_for_trip(t,ms(a).or_else(||ms(b)),ms(&e["EstimatedArrivalTime"])).or_else(||ms(a)).or_else(||ms(b))},walk:(walk/75.).ceil() as i64,line:s["ServiceNumber"].as_str()?.into(),dest:t["DestinationBoard"].as_str().unwrap_or("").into(),operator:t["Operator"].as_str().unwrap_or("Stagecoach").into(),trip:t.clone(),scheduled:ms(b).or_else(||ms(a))})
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
        let reference = self.a.scheduled.and_then(|at| {
            let hint = self.b.stop["id"].as_str().zip(self.b.scheduled);
            crate::feed::route_reference(&self.a.trip, self.a.stop["id"].as_str()?, at, hint)
        });
        json!({"tripId":self.a.trip["TripId"],"serviceId":self.a.trip["Service"]["ServiceId"],"routeRef":reference,"line":self.a.line,"operator":self.a.operator,"destination":self.a.dest,"from":self.a.stop,"to":self.b.stop,"start":self.start,"end":self.end,"depart":clock(self.start),"arrive":clock(self.end)})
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
        // Useful if it sits near the journey corridor, or close to an
        // endpoint where a local service can join the intercity network
        // (e.g. a village bus into Inverness before an Ember service).
        let near = a < 20000. || b < 20000.;
        (a > 300. && b > 300. && (near || detour < (direct * 0.7 + 12000.).min(80000.)))
            .then_some((near, detour, hub))
    })
    .collect::<Vec<_>>();
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.total_cmp(&b.1)));
    json!(candidates
        .into_iter()
        .take(5)
        .map(|(_, _, hub)| hub)
        .collect::<Vec<_>>())
}
pub fn search(d: &Value) -> Value {
    let at = d["at"].as_i64().unwrap_or_default();
    let arrive_by = d["arriveBy"] == true;
    let now = d["now"].as_i64().unwrap_or_default();
    let from = calls(&d["from"]);
    let to = calls(&d["to"]);
    let mut hub = calls(&d["hub"]);
    for feed in d["hubs"].as_array().into_iter().flatten() {
        hub.extend(calls(feed));
    }
    if d["direct"] == false {
        hub.extend(from.iter().cloned());
        hub.extend(to.iter().cloned());
    }
    type OptionRow<'a> = (i64, i64, String, i64, Vec<i64>, Vec<Leg<'a>>);
    let mut options = vec![];
    fn transfer(first: Leg<'_>, next: Leg<'_>) -> Option<i64> {
        let change = (next.start - first.end) / 60000;
        if next.a.key == first.a.key || !(4..=90).contains(&change) {
            return None;
        }
        let metres = distance(&first.b.stop, &next.a.stop);
        let allowance = if first.b.stop["id"] == next.a.stop["id"] {
            0
        } else {
            (metres / 75.).ceil() as i64
        };
        (metres <= 550. && change >= allowance + 4).then_some(change)
    }
    fn window<'a, 'b>(from: Leg<'a>, onward: &'b [Leg<'a>]) -> &'b [Leg<'a>] {
        let start = onward.partition_point(|leg| leg.start < from.end + 240000);
        let end = onward.partition_point(|leg| leg.start <= from.end + 5400000);
        &onward[start..end]
    }
    fn add<'a>(
        options: &mut Vec<OptionRow<'a>>,
        legs: &[Leg<'a>],
        changes: Vec<i64>,
        at: i64,
        now: i64,
        arrive_by: bool,
    ) {
        let first = legs[0];
        let last = *legs.last().unwrap();
        let leave = first.start - first.a.walk * 60000;
        let reach = last.end + last.b.walk * 60000;
        if (arrive_by && (reach > at || leave < now)) || (!arrive_by && leave < at) {
            return;
        }
        let score = reach + (first.a.walk + last.b.walk) * 30000 + changes.len() as i64 * 600000;
        let key = legs
            .iter()
            .map(|leg| leg.a.key.as_str())
            .collect::<Vec<_>>()
            .join("/");
        options.push((reach, score, key, leave, changes, legs.to_vec()));
    }
    for leg in legs(&from, &to) {
        add(&mut options, &[leg], vec![], at, now, arrive_by);
    }
    let mut onward = legs(&hub, &to);
    onward.sort_by_key(|leg| leg.start);
    let firsts = legs(&from, &hub);
    for &first in &firsts {
        for &second in window(first, &onward) {
            if let Some(change) = transfer(first, second) {
                add(
                    &mut options,
                    &[first, second],
                    vec![change],
                    at,
                    now,
                    arrive_by,
                );
            }
        }
    }
    // Search a second interchange if no direct or single-transfer itinerary exists.
    if options.is_empty() && d["direct"] != true {
        let mut middle = legs(&hub, &hub);
        middle.sort_by_key(|leg| leg.start);
        for &first in &firsts {
            if first.start - first.a.walk * 60000 < if arrive_by { now } else { at } {
                continue;
            }
            for &second in window(first, &middle) {
                let Some(change) = transfer(first, second) else {
                    continue;
                };
                for &third in window(second, &onward) {
                    if third.a.key == first.a.key {
                        continue;
                    }
                    if let Some(change2) = transfer(second, third) {
                        add(
                            &mut options,
                            &[first, second, third],
                            vec![change, change2],
                            at,
                            now,
                            arrive_by,
                        );
                    }
                }
            }
        }
    }
    let sort = d["sort"].as_str().unwrap_or("arrival");
    let walking_minutes = |legs: &[Leg<'_>]| {
        legs[0].a.walk
            + legs.last().unwrap().b.walk
            + legs
                .windows(2)
                .map(|pair| (distance(&pair[0].b.stop, &pair[1].a.stop) / 75.).ceil() as i64)
                .sum::<i64>()
    };
    options.sort_by_key(|x| {
        let primary = match sort {
            "walking" => walking_minutes(&x.5),
            "duration" => x.0 - x.3,
            "changes" => x.4.len() as i64,
            _ => {
                if arrive_by {
                    -x.3
                } else {
                    x.0
                }
            }
        };
        (primary, if arrive_by { -x.3 } else { x.0 }, x.1)
    });
    let mut seen = HashSet::new();
    let mut routes:Vec<Value>=options.into_iter().filter(|x|seen.insert(x.2.clone())).take(12)
        .map(|(reach,_,_,leave,changes,legs)| {
            let first=legs[0];let last=*legs.last().unwrap();
            json!({"leave":clock(leave),"finish":clock(reach),"at":leave,"end":reach,
                "walkingMinutes":walking_minutes(&legs),"walkIn":first.a.walk,"walkOut":last.b.walk,"duration":(reach-leave+59999)/60000,
                "change":changes.first().copied().unwrap_or_default(),"changes":changes,"legs":legs.iter().map(Leg::data).collect::<Vec<_>>()})
        }).collect();
    let walk = walking_option(&d["walking"], at, arrive_by)
        .filter(|w| !arrive_by || w["at"].as_i64().unwrap_or_default() >= now);
    let walking_available = walk.is_some();
    if let Some(mut walking) = walk {
        let end = walking["end"].as_i64().unwrap_or(i64::MAX);
        let index = if arrive_by {
            routes
                .iter()
                .position(|r| {
                    r["at"].as_i64().unwrap_or_default()
                        < walking["at"].as_i64().unwrap_or_default()
                })
                .unwrap_or(routes.len())
        } else {
            routes
                .iter()
                .position(|r| r["end"].as_i64().unwrap_or(i64::MAX) > end)
                .unwrap_or(routes.len())
        };
        if !arrive_by && index == 0 && !routes.is_empty() {
            walking["fastest"] = json!(true);
        }
        routes.insert(index, walking);
    }
    match sort {
        "walking" => routes.sort_by_key(|r| {
            (
                r["mode"] == "walk",
                r["walkingMinutes"].as_i64().unwrap_or_default(),
            )
        }),
        "duration" => routes.sort_by_key(|r| r["duration"].as_i64().unwrap_or(i64::MAX)),
        "changes" => routes.sort_by_key(|r| {
            r["legs"]
                .as_array()
                .map_or(0, |legs| legs.len().saturating_sub(1))
        }),
        _ => {}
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
    #[test]
    fn arrive_by_rejects_late_and_past_departures() {
        let deadline = london("2026-12-21T09:30").unwrap();
        let query = json!({
            "at": deadline,
            "now": london("2026-12-21T08:00"),
            "arriveBy": true,
            "from": feed("a", 5, "1"),
            "to": feed("b", 25, "1")
        });
        let routes = search(&query)["routes"].as_array().unwrap().clone();
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0]["leave"], "09:03");
        assert!(routes[0]["end"].as_i64().unwrap() <= deadline);

        let late = json!({"at":london("2026-12-21T09:25"),"now":london("2026-12-21T09:00"),"arriveBy":true,
            "from":feed("a",5,"1"),"to":feed("b",25,"1")});
        assert_eq!(search(&late)["routes"], json!([]));
    }
    #[test]
    fn three_bus_connections() {
        let mut first_hub = feed("hub-a", 10, "1");
        first_hub["Events"]["Event"]
            .as_array_mut()
            .unwrap()
            .push(feed("hub-a", 17, "2")["Events"]["Event"][0].clone());
        let mut second_hub = feed("hub-b", 27, "2");
        second_hub["Events"]["Event"]
            .as_array_mut()
            .unwrap()
            .push(feed("hub-b", 35, "3")["Events"]["Event"][0].clone());
        // The interchanges are too far apart to walk between.
        second_hub["Stops"]["Stop"][0]["Geocode"]["Longitude"] = json!(-4.30);
        let query = json!({
            "at":london("2026-12-21T09:00"),
            "from":feed("a",5,"1"),"to":feed("b",50,"3"),
            "hubs":[first_hub,second_hub]
        });
        let route = &search(&query)["routes"][0];
        assert_eq!(route["legs"].as_array().unwrap().len(), 3);
        assert_eq!(route["changes"], json!([7, 8]));
    }
    #[test]
    fn interchanges_keep_endpoint_hubs() {
        // Culloden to Haymarket: Inverness is the only transfer point but sits
        // just behind the origin, so pure detour ranking drops it.
        let from = json!({"lat":57.485,"lng":-4.130});
        let to = json!({"lat":55.9458,"lng":-3.2183});
        let hubs = interchanges(&from, &to);
        let titles: Vec<&str> = hubs
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["title"].as_str().unwrap())
            .collect();
        assert!(
            titles.contains(&"Inverness"),
            "Inverness should be offered as a hub: {titles:?}"
        );
    }
}

/// Build the map segments for a selected itinerary, including each transfer walk.
pub fn map_segments(d: &Value) -> Value {
    let mut segments = Vec::new();
    let mut walk = |from: &Value, to: &Value| {
        if let Some(url) = walk_request(from, to) {
            segments.push(json!({"mode":"walk","from":from,"to":to,"url":url.replace("overview=false","overview=full&geometries=geojson")}));
        }
    };
    let route = &d["route"];
    let legs = route["legs"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if legs.is_empty() {
        walk(&d["from"], &d["to"]);
        return json!(segments);
    }
    let mut previous = &d["from"];
    for leg in legs {
        if let Some(url) = walk_request(previous, &leg["from"]) {
            if distance(previous, &leg["from"]) > 10. {
                segments.push(json!({"mode":"walk","from":previous,"to":leg["from"],"url":url.replace("overview=false","overview=full&geometries=geojson")}));
            }
        }
        let reference = leg["routeRef"]
            .as_str()
            .and_then(|r| r.strip_suffix(".kml"));
        segments.push(json!({"mode":"bus","operator":leg["operator"],"line":leg["line"],"from":leg["from"],"to":leg["to"],"key":reference,"showApproach":d["go"]==true}));
        previous = &leg["to"];
    }
    if let Some(url) = walk_request(previous, &d["to"]) {
        if distance(previous, &d["to"]) > 10. {
            segments.push(json!({"mode":"walk","from":previous,"to":d["to"],"url":url.replace("overview=false","overview=full&geometries=geojson")}));
        }
    }
    json!(segments)
}
/// Convert geometry from the routing service or the operator's published track,
/// clipping each bus leg to its boarding and alighting points.
pub fn segment_geometry(d: &Value) -> Value {
    segment_preview(d)["line"].clone()
}
pub fn segment_preview(d: &Value) -> Value {
    let seg = &d["segment"];
    let unavailable = || json!({"line":[],"stops":[]});
    if seg["mode"] == "walk" {
        if d["data"]["code"] != "Ok" {
            return unavailable();
        }
        let line = d["data"]["routes"][0]["geometry"]["coordinates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some([p[1].as_f64()?, p[0].as_f64()?]))
            .collect::<Vec<_>>();
        return json!({"line":line,"stops":[]});
    }
    let route = crate::journey::route(&json!({"xml":d["xml"]}));
    let Some(points) = route["line"].as_array() else {
        return unavailable();
    };
    let nearest = |place: &Value, start: usize| {
        points
            .iter()
            .enumerate()
            .skip(start)
            .map(|(i, p)| (i, distance(place, &json!({"lat":p[0],"lng":p[1]}))))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let Some((start, a)) = nearest(&seg["from"], 0) else {
        return unavailable();
    };
    let Some((end, b)) = nearest(&seg["to"], start + 1) else {
        return unavailable();
    };
    if a > 150. || b > 150. {
        return unavailable();
    }
    let rows = route["rows"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let nearest_stop = |place: &Value, skip: usize| {
        rows.iter()
            .enumerate()
            .skip(skip)
            .map(|(i, r)| {
                (
                    i,
                    distance(place, &json!({"lat":r["point"][0],"lng":r["point"][1]})),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let stops = match nearest_stop(&seg["from"], 0).and_then(|(start, d)| {
        let (end, other) = nearest_stop(&seg["to"], start + 1)?;
        (d <= 150. && other <= 150.).then(|| rows[start..=end].to_vec())
    }) {
        Some(stops) => stops,
        None => [&seg["from"], &seg["to"]]
            .iter()
            .map(|p| json!({"name":p["title"],"point":[p["lat"],p["lng"]]}))
            .collect(),
    };
    json!({"line":points[start..=end],"stops":stops,"approach":if seg["showApproach"]==true{points[..=start].to_vec()}else{vec![]}})
}
