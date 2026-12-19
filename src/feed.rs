use chrono::{DateTime, Utc};
use serde_json::Value;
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
    match (time(&due), time(&eta)) {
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
            for stop in stops {
                let Some((lat, lng)) = coords(stop) else {
                    continue;
                };
                let id = field(stop, &["/StopLabel"]);
                let mut rows = vec![];
                let mut departures = vec![];
                if let Some(events) = data.pointer("/Events/Event").and_then(Value::as_array) {
                    for e in events.iter().filter(|e| e["StopLabel"] == id) {
                        let trip = &e["Trip"];
                        let calls:Vec<_>=events.iter().filter(|other|other["Trip"]["TripId"]==trip["TripId"]&&other["Trip"]["Service"]["ServiceId"]==trip["Service"]["ServiceId"]).filter_map(|other|{
                           let s=stops.iter().find(|s|s["StopLabel"]==other["StopLabel"])?;
                           let (a,b)=coords(s)?;
                           Some(serde_json::json!({"name":s["Name"],"point":[a,b],"time":departure(other)}))
                        }).collect();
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
                        departures.push(serde_json::json!({"scheduled":scheduled,"expected":expected,"tripId":trip["TripId"],"serviceId":trip["Service"]["ServiceId"],"line":trip["Service"]["ServiceNumber"],"destination":trip["DestinationBoard"],"time":departure(e),"calls":calls}));
                        rows.push(format!(
                            "{}   {}   ·   {}",
                            field(e, &["/Trip/Service/ServiceNumber"]),
                            field(e, &["/Trip/DestinationBoard", "/Trip/Service/Description"]),
                            departure(e)
                        ));
                    }
                }
                if rows.is_empty() {
                    rows.push("No departures returned for this stop".into())
                }
                pins.push(Pin {
                    id: format!("stop-{id}"),
                    lat,
                    lng,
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
