use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
#[derive(Clone, PartialEq, Debug)]
pub struct Pin {
    pub id: String,
    pub lat: f64,
    pub lng: f64,
    pub title: String,
    pub line: String,
    pub rows: Vec<String>,
    pub trip: Value,
    pub departures: Vec<Value>,
}
fn field(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .filter_map(|k| v.pointer(k))
        .find_map(|n| {
            let n = n.get("value").unwrap_or(n);
            match n {
                Value::String(s) if !s.is_empty() => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            }
        })
        .unwrap_or_default()
}
pub(crate) fn route_reference(
    trip: &Value,
    stop: &str,
    at: i64,
    hint: Option<(&str, i64)>,
) -> Option<String> {
    let code = trip["TripId"].as_str()?;
    if code.starts_with("ember-") || matches!(trip["Operator"].as_str(), Some("Highland Council" | "Scottish Citylink" | "First Bus" | "FlixBus" | "Lothian Buses")) {
        return Some(format!("{code}.kml"));
    }
    let service = trip["Service"]["ServiceNumber"].as_str()?;
    let direction = match trip["Service"]["Direction"].as_str() {
        Some("inbound") => "I",
        Some("outbound") => "O",
        _ => "U",
    };
    let safe = |v: &str| {
        !v.is_empty()
            && v.len() <= 40
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let hint_key = hint
        .filter(|(id, _)| safe(id))
        .map(|(id, t)| format!("~{id}~{t}"))
        .unwrap_or_default();
    let dest = trip["DestinationBoard"]
        .as_str()
        .unwrap_or("")
        .as_bytes()
        .iter()
        .take(64)
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    (at > 0 && safe(code) && safe(service) && safe(stop))
        .then(|| format!("sc-{service}~{code}~{stop}~{at}~{direction}~{dest}{hint_key}.kml"))
}
fn coords(v: &Value) -> Option<(f64, f64)> {
    let a = field(v, &["/latitude", "/Latitude", "/lat"])
        .parse::<f64>()
        .ok();
    let b = field(v, &["/longitude", "/Longitude", "/lng"])
        .parse::<f64>()
        .ok();
    if let (Some(a), Some(b)) = (a, b) {
        if (49.0..61.0).contains(&a) && (-9.0..2.0).contains(&b) {
            return Some((a, b));
        }
    }
    v.as_object()?.values().find_map(coords)
}
pub(crate) fn ember_expected(scheduled: i64, expected: i64) -> Option<i64> {
    const DAY: i64 = 86_400_000;
    let delta = expected.checked_sub(scheduled)?;
    if delta.unsigned_abs() > (DAY + DAY / 2) as u64 {
        return None;
    }
    if delta.unsigned_abs() <= (DAY / 2) as u64 {
        return Some(expected);
    }
    Some(expected - ((delta + DAY / 2).div_euclid(DAY)) * DAY)
}
pub(crate) fn expected_for_trip(
    trip: &Value,
    scheduled: Option<i64>,
    expected: Option<i64>,
) -> Option<i64> {
    match (
        trip["Operator"]
            .as_str()
            .or_else(|| trip["operator"].as_str()),
        scheduled,
        expected,
    ) {
        (Some("Ember"), Some(a), Some(b)) => ember_expected(a, b),
        (_, _, value) => value,
    }
}
pub fn delay(m: i64) -> String {
    match m {
        0 => "On time".into(),
        1.. => format!("{m} min late"),
        _ => format!("{} min early", m.unsigned_abs()),
    }
}
fn time(s: &str) -> Option<DateTime<Utc>> {
    s.parse().ok()
}
fn departure(e: &Value) -> String {
    let due = field(
        e,
        &[
            "/Departure/TimetabledTime",
            "/Departure/ScheduledTime",
            "/Departure/TargetDepartureTime",
            "/Departure/Time",
            "/DepartureTime",
            "/ScheduledDepartureTime",
            "/Departure",
        ],
    );
    let eta = field(
        e,
        &[
            "/Departure/EstimatedTime",
            "/Departure/ExpectedTime",
            "/Departure/EstimatedDepartureTime",
            "/EstimatedDepartureTime",
            "/ExpectedDepartureTime",
            "/RealTimeDepartureTime",
        ],
    );
    let fmt = |t: DateTime<Utc>| {
        t.with_timezone(&chrono_tz::Europe::London)
            .format("%H:%M")
            .to_string()
    };
    let scheduled = time(&due);
    let expected = expected_for_trip(
        &e["Trip"],
        scheduled.map(|t| t.timestamp_millis()),
        time(&eta).map(|t| t.timestamp_millis()),
    )
    .and_then(DateTime::from_timestamp_millis);
    match (scheduled, expected) {
        (Some(a), Some(b)) => format!(
            "{} · {} · scheduled {}",
            fmt(b),
            delay((b - a).num_minutes()),
            fmt(a)
        ),
        (Some(a), _) => format!("{} scheduled", fmt(a)),
        (_, Some(b)) => format!("{} expected", fmt(b)),
        _ if !due.is_empty() => due,
        _ => "Time unavailable".into(),
    }
}
pub fn parse(data: &Value, bus: bool) -> Result<Vec<Pin>, String> {
    let mut pins: Vec<Pin> = vec![];
    if !bus {
        if data
            .pointer("/ResponseMessages/ResponseMessage/0/NoResultsFound")
            .is_some()
        {
            return Ok(vec![]);
        }
        if let Some(stops) = data.pointer("/Stops/Stop").and_then(Value::as_array) {
            // Index the board once. A trip's calls are shared across its departures,
            // and each stop's coordinates and departure text are parsed only once.
            let mut locations = HashMap::new();
            for stop in stops {
                if let Some(point) = coords(stop) {
                    locations
                        .entry(field(stop, &["/StopLabel"]))
                        .or_insert((stop, point));
                }
            }
            struct EventInfo<'a> {
                event: &'a Value,
                text: String,
                trip_key: Option<(&'a str, &'a str)>,
            }
            let mut events_by_stop: HashMap<&str, Vec<EventInfo<'_>>> = HashMap::new();
            let mut calls_by_trip: HashMap<(&str, &str), Vec<Value>> = HashMap::new();
            for event in data["Events"]["Event"].as_array().into_iter().flatten() {
                let Some(id) = event["StopLabel"].as_str() else {
                    continue;
                };
                let trip = &event["Trip"];
                let key = trip["Service"]["ServiceId"]
                    .as_str()
                    .zip(trip["TripId"].as_str());
                let text = departure(event);
                if let (Some(key), Some((stop, (lat, lng)))) = (key, locations.get(id)) {
                    calls_by_trip
                        .entry(key)
                        .or_default()
                        .push(serde_json::json!({
                            "name":stop["Name"],"point":[lat,lng],"time":text,"stopId":id,"scheduled":time(&field(event, &["/ScheduledDepartureTime", "/ScheduledArrivalTime"])).map(|t| t.timestamp_millis())
                        }));
                }
                events_by_stop.entry(id).or_default().push(EventInfo {
                    event,
                    text,
                    trip_key: key,
                });
            }
            // A stop-event board can contain duplicate records and run the same
            // trip identifier more than once. Never repeat identical calls.
            for calls in calls_by_trip.values_mut() {
                calls.sort_by_key(|call| call["scheduled"].as_i64().unwrap_or(i64::MAX));
                let mut seen = HashSet::new();
                calls.retain(|call| {
                    seen.insert((call["stopId"].to_string(), call["scheduled"].as_i64()))
                });
            }
            let mut seen_stops = HashSet::new();
            for stop in stops {
                let id = field(stop, &["/StopLabel"]);
                if !seen_stops.insert(id.clone()) {
                    continue;
                }
                let Some((_, (lat, lng))) = locations.get(&id) else {
                    continue;
                };
                let mut rows = vec![];
                let mut departures = vec![];
                let mut seen_departures = HashSet::new();
                for info in events_by_stop.get(id.as_str()).into_iter().flatten() {
                    let e = info.event;
                    if e["ScheduledDepartureTime"]["StopActivity"] == "setDownOnly" {
                        continue;
                    }
                    let trip = &e["Trip"];
                    let calls = info
                        .trip_key
                        .and_then(|key| calls_by_trip.get(&key))
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let scheduled = time(&field(
                        e,
                        &[
                            "/ScheduledDepartureTime",
                            "/Departure/TimetabledTime",
                            "/DepartureTime",
                        ],
                    ))
                    .map(|t| t.timestamp_millis());
                    let expected = time(&field(
                        e,
                        &[
                            "/EstimatedDepartureTime",
                            "/ExpectedDepartureTime",
                            "/RealTimeDepartureTime",
                            "/Departure/EstimatedTime",
                        ],
                    ))
                    .map(|t| t.timestamp_millis());
                    let expected = expected_for_trip(trip, scheduled, expected);
                    if !seen_departures.insert((info.trip_key, scheduled))
                        && info.trip_key.is_some()
                    {
                        continue;
                    }
                    let route_ref = scheduled.and_then(|at| {
                        let hint = calls
                            .iter()
                            .filter_map(|call| {
                                let other = call["stopId"].as_str()?;
                                let t = call["scheduled"].as_i64()?;
                                (other != id && (t - at).abs() <= 3_600_000).then_some((other, t))
                            })
                            .min_by_key(|(_, t)| (t - at).abs());
                        route_reference(trip, &id, at, hint)
                    });
                    departures.push(serde_json::json!({"routeRef":route_ref,"scheduled":scheduled,"expected":expected,"tripId":trip["TripId"],"serviceId":trip["Service"]["ServiceId"],"line":trip["Service"]["ServiceNumber"],"operator":trip["Operator"].as_str().unwrap_or("Stagecoach"),"destination":trip["DestinationBoard"],"time":info.text,"calls":calls}));
                    rows.push(format!(
                        "{}   {}   ·   {}",
                        field(e, &["/Trip/Service/ServiceNumber"]),
                        field(e, &["/Trip/DestinationBoard", "/Trip/Service/Description"]),
                        info.text
                    ));
                }
                if rows.is_empty() {
                    rows.push("No departures returned for this stop".into())
                }
                pins.push(Pin {
                    id: format!("stop-{id}"),
                    lat: *lat,
                    lng: *lng,
                    title: field(stop, &["/Name"]),
                    line: String::new(),
                    rows,
                    trip: Value::Null,
                    departures,
                });
            }
            return Ok(pins);
        }
    }
    let items = if bus {
        &data["services"]
    } else {
        &data["Events"]["Event"]
    };
    let items = items.as_array().ok_or("Unexpected feed format")?;
    for e in items {
        let place = if bus {
            e
        } else {
            ["Stop", "StopPoint", "DepartureStop", "Location"]
                .iter()
                .find_map(|k| e.get(*k))
                .unwrap_or(e)
        };
        let Some((lat, lng)) = coords(place).or_else(|| coords(e)) else {
            continue;
        };
        if bus {
            let line = field(e, &["/serviceNumber"]);
            let title = field(
                e,
                &[
                    "/finalStopName",
                    "/destinationDisplay",
                    "/destination",
                    "/destinationName",
                    "/serviceDescription",
                ],
            );
            let id = field(
                e,
                &["/vehicleId", "/vehicleNumber", "/fleetNumber", "/journeyId"],
            );
            if e["cancelled"] == "True" || e["outOfService"] == "True" {
                continue;
            }
            let rows = crate::journey::summary(e);
            pins.push(Pin {
                id: format!(
                    "bus-{line}-{}",
                    if id.is_empty() {
                        format!("{lat}-{lng}")
                    } else {
                        id
                    }
                ),
                line,
                title,
                lat,
                lng,
                rows,
                trip: e.clone(),
                departures: vec![],
            });
        } else {
            let title = field(
                place,
                &[
                    "/Name",
                    "/StopName",
                    "/CommonName",
                    "/Descriptor/CommonName",
                    "/StopPointName",
                    "/LocalityName",
                ],
            );
            let line = field(e, &["/Trip/Service/ServiceNumber", "/ServiceNumber"]);
            let dest = field(e, &["/Trip/DestinationBoard", "/Trip/Service/Description"]);
            let row = format!("{line}   {dest}   ·   {}", departure(e));
            let id = format!("stop-{lat}-{lng}");
            if let Some(p) = pins.iter_mut().find(|p| p.id == id) {
                if !p.rows.contains(&row) {
                    p.rows.push(row)
                }
            } else {
                pins.push(Pin {
                    id,
                    line: String::new(),
                    title: if title.is_empty() {
                        "Bus stop".into()
                    } else {
                        title
                    },
                    lat,
                    lng,
                    rows: vec![row],
                    trip: Value::Null,
                    departures: vec![],
                })
            }
        }
    }
    if pins.is_empty() && !items.is_empty() {
        return Err("No usable coordinates".into());
    }
    Ok(pins)
}
#[test]
fn timetable() {
    let v = serde_json::json!({"Departure":{"TimetabledTime":{"value":"2026-07-01T10:00:00Z"},"EstimatedTime":"2026-07-01T10:04:00Z"}});
    assert_eq!(departure(&v), "11:04 · 4 min late · scheduled 11:00");
}
