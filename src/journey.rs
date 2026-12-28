use crate::feed::delay;
use chrono::DateTime;
use serde_json::{json, Value};

fn num(v: &Value, k: &str) -> Option<i64> {
    v[k].as_str()
        .and_then(|x| x.parse().ok())
        .or_else(|| v[k].as_i64())
}
fn clock(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|t| {
            t.with_timezone(&chrono_tz::Europe::London)
                .format("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
pub(crate) fn offset(v: &Value) -> Option<(i64, &'static str)> {
    for (actual, planned) in [
        ("expectedNextStopArrivalTime", "aimedNextStopArrivalTime"),
        (
            "expectedNextStopDepartureTime",
            "aimedNextStopDepartureTime",
        ),
        ("expectedFinalStopArrivalTime", "aimedFinalStopArrivalTime"),
    ] {
        if let (Some(a), Some(p)) = (num(v, actual), num(v, planned)) {
            if let Some(expected) = crate::feed::expected_for_trip(v, Some(p), Some(a)) {
                return Some((expected - p, "Live prediction"));
            }
        }
    }
    if let Some(s) = num(v, "delaySeconds").or_else(|| num(v, "delayInSeconds")) {
        if let Some(delay) = s
            .checked_mul(1000)
            .and_then(|ms| crate::feed::expected_for_trip(v, Some(0), Some(ms)))
        {
            return Some((delay, "Reported"));
        }
    }
    if let Some(ms)=num(v,"positionDelayMs"){return Some((ms,"Position estimate"));}
    let now = num(v, "lastSeenAtTelemetrySource")?;
    let due =
        num(v, "aimedNextStopDepartureTime").or_else(|| num(v, "aimedNextStopArrivalTime"))?;
    let now = crate::feed::expected_for_trip(v, Some(due), Some(now))?;
    if now - due >= 60000 {
        Some((now - due, "At least"))
    } else {
        None
    }
}
pub fn summary(v: &Value) -> Vec<String> {
    let mut rows = vec![];
    if v["positionEstimate"] == true {
        rows.push(v["positionEstimateSource"].as_str().filter(|_| v["operator"] == "Scottish Citylink")
            .unwrap_or("Estimated from published timetable").into());
    } else if let Some((ms, label)) = offset(v) {
        rows.push(format!("{label} · {}", delay(ms / 60000)))
    } else {
        rows.push("Delay not confirmed".into())
    }
    for (label, name, key) in [
        ("From", "originStopName", "aimedOriginStopDepartureTime"),
        (
            if v["operator"] == "Ember"
                && !v["currentStopOnRoute"].is_null()
                && v["currentStopOnRoute"] == v["nextStopReference"]
            {
                "At stop"
            } else {
                "Next"
            },
            "nextStopName",
            "aimedNextStopArrivalTime",
        ),
        ("To", "finalStopName", "aimedFinalStopArrivalTime"),
    ] {
        if let (Some(s), Some(t)) = (v[name].as_str(), num(v, key)) {
            rows.push(format!("{label} · {s} · {} scheduled", clock(t)))
        }
    }
    if let Some(t) = num(v, "lastSeenAtTelemetrySource") {
        rows.push(format!(
            "Last reported {} · Bus {}",
            clock(t),
            v["fleetNumber"].as_str().unwrap_or("")
        ))
    }
    rows
}
fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + ((a.1 - b.1) * a.0.to_radians().cos()).powi(2)).sqrt()
}
fn xy(v: &Value) -> (f64, f64) {
    (
        v[0].as_f64().unwrap_or_default(),
        v[1].as_f64().unwrap_or_default(),
    )
}
pub fn plan(data: &Value) -> Value {
    let v = &data["trip"];
    let Some(stops) = data["stops"].as_array().filter(|s| s.len() > 1) else {
        return json!({});
    };
    let position = (
        v["latitude"]
            .as_f64()
            .or_else(|| v["latitude"].as_str()?.parse().ok())
            .unwrap_or_default(),
        v["longitude"]
            .as_f64()
            .or_else(|| v["longitude"].as_str()?.parse().ok())
            .unwrap_or_default(),
    );
    let last = stops.len() - 1;
    let name = v["nextStopName"].as_str().unwrap_or("").to_lowercase();
    let name = name.rsplit(':').next().unwrap_or("").trim();
    let score = |s: &Value| {
        let text = s["name"].as_str().unwrap_or("").to_lowercase();
        let short = text.rsplit(',').next().unwrap_or("").trim();
        let matched =
            !name.is_empty() && !short.is_empty() && (name.contains(short) || short.contains(name));
        distance(position, xy(&s["point"])) + if matched { 0.0 } else { 0.12 }
    };
    let next = v["nextStopIndex"]
        .as_u64()
        .filter(|i| {
            v["operator"] == "Ember"
                && (*i as usize) < stops.len()
                && v["emberCalls"]
                    .as_array()
                    .is_some_and(|calls| calls.len() == stops.len())
        })
        .map(|i| i as usize)
        .unwrap_or_else(|| {
            stops
                .iter()
                .enumerate()
                .min_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                .unwrap()
                .0
        });
    let mut dist = vec![0.0];
    for pair in stops.windows(2) {
        dist.push(dist.last().unwrap() + distance(xy(&pair[0]["point"]), xy(&pair[1]["point"])))
    }
    let mut anchors = vec![None; stops.len()];
    anchors[0] = num(v, "aimedOriginStopDepartureTime");
    anchors[last] = num(v, "aimedFinalStopArrivalTime");
    anchors[next] = num(v, "aimedNextStopArrivalTime").or(anchors[next]);
    // Join actual timetable events only when both trip and service match.
    let feed = &data["timetable"];
    if let (Some(events), Some(places)) = (
        feed.pointer("/Events/Event").and_then(Value::as_array),
        feed.pointer("/Stops/Stop").and_then(Value::as_array),
    ) {
        for e in events {
            if v["tripId"].is_null()
                || e["Trip"]["TripId"] != v["tripId"]
                || e["Trip"]["Service"]["ServiceId"] != v["serviceId"]
            {
                continue;
            }
            let Some(place) = places.iter().find(|p| p["StopLabel"] == e["StopLabel"]) else {
                continue;
            };
            let Some(t) = e
                .pointer("/ScheduledDepartureTime/value")
                .and_then(Value::as_str)
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            else {
                continue;
            };
            let Some(lat) = place["Geocode"]["Latitude"].as_f64() else {
                continue;
            };
            let Some(lng) = place["Geocode"]["Longitude"].as_f64() else {
                continue;
            };
            let dist_to = |s: &Value| distance((lat, lng), xy(&s["point"]));
            if let Some((i, stop)) = stops
                .iter()
                .enumerate()
                .min_by(|a, b| dist_to(a.1).total_cmp(&dist_to(b.1)))
            {
                if dist_to(stop) < 0.00008 && anchors[i].is_none() {
                    anchors[i] = Some(t.timestamp_millis())
                }
            }
        }
    }
    for (i, stop) in stops.iter().enumerate() {
        if let Some(scheduled) = stop["scheduled"].as_i64() {
            anchors[i] = Some(scheduled);
        }
    }
    let ember_calls = v["emberCalls"]
        .as_array()
        .filter(|calls| calls.len() == stops.len());
    if let Some(calls) = ember_calls {
        for (i, call) in calls.iter().enumerate() {
            anchors[i] = call["scheduled"].as_i64().or(anchors[i]);
        }
    }
    let delta = offset(v);
    let mut rows = vec![];
    let mut due_idx = None;
    for (i, s) in stops.iter().enumerate() {
        let l = (0..i).rev().find(|&k| anchors[k].is_some()).unwrap_or(0);
        let r = (i + 1..=last)
            .find(|&k| anchors[k].is_some())
            .unwrap_or(last);
        let t = anchors[i].or_else(|| {
            let a = anchors[l]?;
            let b = anchors[r]?;
            if b < a || dist[r] <= dist[l] {
                return None;
            }
            Some(a + ((b - a) as f64 * (dist[i] - dist[l]) / (dist[r] - dist[l])) as i64)
        });
        let mut label = String::new();
        if let Some(time) = t {
            let approximate = anchors[i].is_none();
            label = if approximate { format!("~{}", clock(time)) } else { clock(time) };
            if Some(time) <= num(v, "lastSeenAtTelemetrySource") {
                due_idx = Some(i)
            }
            if i >= next {
                let ember_expected = ember_calls
                    .and_then(|calls| calls[i]["expected"].as_i64())
                    .and_then(|expected| crate::feed::ember_expected(time, expected));
                let (expected, prefix) = if let Some(expected) = ember_expected {
                    (Some(expected), "")
                } else if let Some((ms, kind)) = delta {
                    (Some(time + ms), if i == next && kind == "At least" { "At least " } else { "" })
                } else {
                    (None, "")
                };
                if let Some(expected) = expected {
                    label = format!("~{} · {prefix}{}", clock(expected), delay((expected - time) / 60000));
                } else {
                    label.push_str(" · Delay unknown")
                }
            }
        }
        let predicted=t.and_then(|time|ember_calls.and_then(|calls|calls[i]["expected"].as_i64()).and_then(|v|crate::feed::ember_expected(time,v)).or_else(||delta.map(|(ms,_)|time+ms)));
        rows.push(json!({"name":s["name"],"time":label,"point":s["point"],"scheduled":t,"expected":predicted}));
    }
    json!({"rows":rows,"next":next,"due":due_idx})
}

fn tag<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    Some(
        s.split_once(&format!("<{key}>"))?
            .1
            .split_once(&format!("</{key}>"))?
            .0,
    )
}
fn point(s: &str) -> Option<[f64; 2]> {
    let mut parts = s.split(',');
    let lng = parts.next()?.parse::<f64>().ok()?;
    let lat = parts.next()?.parse::<f64>().ok()?;
    Some([lat, lng])
}
pub fn route(data: &Value) -> Value {
    let mut stops = vec![];
    let mut line = vec![];
    for placemark in data["xml"]
        .as_str()
        .unwrap_or("")
        .split("<Placemark>")
        .skip(1)
    {
        let Some(coords) = tag(placemark, "coordinates") else {
            continue;
        };
        if placemark.contains("<LineString>") {
            line.extend(coords.split_whitespace().filter_map(point))
        } else if let Some(pt) = point(coords.trim()) {
            stops.push(json!({"point":pt,"name":tag(placemark,"name").unwrap_or("Stop").replace("&amp;","&").replace("&apos;","'"),"scheduled":tag(placemark,"description").and_then(|s|s.parse::<i64>().ok())}));
        }
    }
    let exact_schedule = !stops.is_empty() && stops.iter().all(|stop| stop["scheduled"].is_i64());
    let mut trip=data["trip"].clone();
    if trip["positionEstimate"]!=true {if let Some(ms)=position_delay(&trip,&stops,&line){trip["positionDelayMs"]=json!(ms);}}
    let mut result = plan(&json!({"trip":trip,"stops":stops,"timetable":data["timetable"]}));
    if trip["positionEstimate"]!=true && trip["positionDelayMs"].is_null(){
        if let Some(rows)=result["rows"].as_array(){if let Some(ms)=position_delay(&trip,rows,&line){trip["positionDelayMs"]=json!(ms);result=plan(&json!({"trip":trip,"stops":stops,"timetable":data["timetable"]}));}}
    }
    result["delaySummary"]=json!(summary(&trip).first().cloned());
    let number = |key: &str| {
        data["trip"][key]
            .as_f64()
            .or_else(|| data["trip"][key].as_str()?.parse().ok())
    };
    if let (Some(lat), Some(lng)) = (number("latitude"), number("longitude")) {
        result["progress"] = json!(line
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| distance((lat, lng), (a[0], a[1]))
                .total_cmp(&distance((lat, lng), (b[0], b[1]))))
            .map(|(i, _)| i));
        if let Some((snapped,error))=snap(lat,lng,&line){result["snapped"]=json!(snapped);result["snapError"]=json!(error);}
    }
    result["bearing"] = json!(crate::direction::route(&data["trip"], &line));
    result["line"] = json!(line);
    result["exactSchedule"] = json!(exact_schedule);
    result
}

/// Snap a GPS fix onto the published track when it is within plausible jitter.
pub(crate) fn snap(lat:f64,lng:f64,line:&[[f64;2]])->Option<([f64;2],f64)>{
 let cos=lat.to_radians().cos();
 let mut best:(f64,[f64;2])=(f64::INFINITY,[lat,lng]);
 for pair in line.windows(2){
  let x=(pair[1][1]-pair[0][1])*cos*111195.;let y=(pair[1][0]-pair[0][0])*111195.;let length=x.hypot(y);
  if length<0.1{continue}
  let px=(lng-pair[0][1])*cos*111195.;let py=(lat-pair[0][0])*111195.;
  let f=((px*x+py*y)/(length*length)).clamp(0.,1.);
  let error=(px-f*x).hypot(py-f*y);
  if error<best.0{best=(error,[pair[0][0]+f*(pair[1][0]-pair[0][0]),pair[0][1]+f*(pair[1][1]-pair[0][1])]);}
 }
 (best.0<50.).then_some((best.1,best.0))
}

/// Metres along the line from its start to the nearest point to (lat,lng).
pub fn along(line:&[[f64;2]],lat:f64,lng:f64)->f64{
 let cos=lat.to_radians().cos();
 let mut travelled=0.;let mut at=0.;let mut best=f64::INFINITY;
 for pair in line.windows(2){
  let x=(pair[1][1]-pair[0][1])*cos*111195.;let y=(pair[1][0]-pair[0][0])*111195.;let length=x.hypot(y);
  if length<0.1{travelled+=length;continue}
  let px=(lng-pair[0][1])*cos*111195.;let py=(lat-pair[0][0])*111195.;
  let f=((px*x+py*y)/(length*length)).clamp(0.,1.);
  let error=(px-f*x).hypot(py-f*y);
  if error<best{best=error;at=travelled+length*f;}
  travelled+=length;
 }
 at
}

/// Schedule-only preview. A typical service geometry is useful only if it
/// actually passes the boarding stop; otherwise show the available calls.
pub fn scheduled(data: &Value) -> Value {
    let mut calls = data["calls"].as_array().cloned().unwrap_or_default();
    // Nearby boards can repeat the same stop for different instances of a trip.
    // The full KML keeps real loop stops; the fallback displays each location once.
    let selected_time = data["scheduled"].as_i64().unwrap_or_default();
    calls.sort_by_key(|call| {
        (call["scheduled"].as_i64().unwrap_or(selected_time) - selected_time).abs()
    });
    let mut seen = std::collections::HashSet::new();
    calls.retain(|call| {
        let point = xy(&call["point"]);
        seen.insert((
            (point.0 * 100000.).round() as i64,
            (point.1 * 100000.).round() as i64,
        ))
    });
    calls.sort_by_key(|call| call["scheduled"].as_i64().unwrap_or_default());
    let origin = xy(&data["origin"]);
    let route = &data["route"];
    if route["rows"].as_array().is_some_and(|rows| {
        !rows.is_empty()
            && (data["exactRoute"] == true
                || route["exactSchedule"] == true
                || rows.iter().any(|row| {
                    let point = xy(&row["point"]);
                    distance(origin, point) < 0.001
                        || calls
                            .iter()
                            .any(|call| distance(xy(&call["point"]), point) < 0.00054)
                }))
    }) {
        let mut result = route.clone();
        if let Some(rows) = result["rows"].as_array_mut() {
            rows.dedup_by(|a, b| {
                a["name"] == b["name"] && distance(xy(&a["point"]), xy(&b["point"])) < 0.00001
            });
            for row in rows {
                row["time"] = calls
                    .iter()
                    .find(|call| distance(xy(&row["point"]), xy(&call["point"])) < 0.000108)
                    .map(|call| call["time"].clone())
                    .unwrap_or_else(|| {
                        if route["exactSchedule"] == true {
                            row["time"].clone()
                        } else {
                            json!("")
                        }
                    });
            }
        }
        // Timetable-only previews must not inherit a live delay claim.
        if let Some(route) = result.as_object_mut() {
            route.remove("delaySummary");
        }
        result["next"] = Value::Null;
        result["due"] = Value::Null;
        result["progress"] = Value::Null;
        result["summary"] = json!(
            if data["exactRoute"] == true || route["exactSchedule"] == true {
                "Scheduled route · No live position"
            } else {
                "Typical route · No live position"
            }
        );
        result
    } else {
        let summary = if calls.len() > 1 {
            "Scheduled stops · Route preview"
        } else {
            "Scheduled departure"
        };
        json!({"rows":calls,"line":[],"summary":summary})
    }
}

// Project telemetry and timetable anchors onto the same road track. Never turn
// off-route GPS or a missing timetable into a delay claim.
fn position_delay(trip:&Value,stops:&[Value],line:&[[f64;2]])->Option<i64>{
 let lat=trip["latitude"].as_f64().or_else(||trip["latitude"].as_str()?.parse().ok())?;
 let lng=trip["longitude"].as_f64().or_else(||trip["longitude"].as_str()?.parse().ok())?;
 let stamp=num(trip,"lastSeenAtTelemetrySource").or_else(||num(trip,"updateTime"))?;
 let cos=lat.to_radians().cos();
 let project=|a:f64,b:f64|->Option<(f64,f64)>{
  let mut total=0.;let mut best=(f64::INFINITY,0.);
  for pair in line.windows(2){let x=(pair[1][1]-pair[0][1])*cos*111195.;let y=(pair[1][0]-pair[0][0])*111195.;let length=x.hypot(y);if length<0.1{continue}
   let px=(b-pair[0][1])*cos*111195.;let py=(a-pair[0][0])*111195.;let f=((px*x+py*y)/(length*length)).clamp(0.,1.);let error=(px-f*x).hypot(py-f*y);
   if error<best.0{best=(error,total+length*f)}total+=length;
  }(best.0<100.).then_some(best)
 };
 let (_,progress)=project(lat,lng)?;
 let anchors:Vec<_>=stops.iter().filter_map(|s|Some((project(s["point"][0].as_f64()?,s["point"][1].as_f64()?)?.1,s["scheduled"].as_i64()?))).collect();
 for pair in anchors.windows(2){let (a,t)=pair[0];let (b,u)=pair[1];if b-a<30.||u<=t||progress<a||progress>b{continue}
  let scheduled=t+((u-t)as f64*((progress-a)/(b-a))).round()as i64;let delay=stamp-scheduled;
  if delay.abs()<=10800000{return Some(delay)}
 }None
}

#[test]
fn position_estimate_tracks_road_distance_and_rejects_off_route_gps(){
 let line=[[57.48,-4.24],[57.48,-4.23],[57.48,-4.22]];
 let stops=vec![json!({"point":line[0],"scheduled":1000000}),json!({"point":line[2],"scheduled":1600000})];
 let trip=json!({"latitude":57.48,"longitude":-4.23,"lastSeenAtTelemetrySource":1480000});
 assert_eq!(position_delay(&trip,&stops,&line),Some(180000));
 assert_eq!(position_delay(&json!({"latitude":57.49,"longitude":-4.23,"lastSeenAtTelemetrySource":1480000}),&stops,&line),None);
 let mut reported=trip.clone();reported["delaySeconds"]=json!(60);reported["positionDelayMs"]=json!(180000);assert_eq!(offset(&reported),Some((60000,"Reported")));
}

#[test]
fn snaps_close_gps_onto_route(){
 let line=[[57.48,-4.24],[57.48,-4.23],[57.48,-4.22]];
 let (point,error)=snap(57.4801,-4.23,&line).unwrap();
 assert!(error<50.);
 assert!((point[0]-57.48).abs()<1e-9);
 assert!((point[1]+4.23).abs()<1e-9);
 assert!(snap(57.49,-4.23,&line).is_none());
}
