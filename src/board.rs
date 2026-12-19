// Re-evaluate against the latest vehicle reports every time a stop is displayed.
// Keep timestamps absolute so trips crossing midnight work in either UK time zone.
use serde_json::{json, Value};
fn millis(v: &Value, key: &str) -> Option<i64> {
    v[key].as_i64().or_else(|| v[key].as_str()?.parse().ok())
}
fn at(v: &Value, stop: &str, key: &str) -> bool {
    !stop.is_empty() && v[key].as_str() == Some(stop)
}
fn pending(d: &Value, stop: &str, v: Option<&Value>, now: i64) -> bool {
    let Some(due) = d["scheduled"].as_i64() else {
        return true;
    };
    if let Some(bus) = v {
        if at(bus, stop, "currentStopOnRoute") {
            return true;
        }
        if at(bus, stop, "previousStopOnRoute") {
            return false;
        }
        if at(bus, stop, "nextStopReference") || at(bus, stop, "nextStopOnRoute") {
            return true;
        }
        // The scheduled time of the next call locates the bus along this trip,
        // even if the selected stop is still several stops ahead.
        if let Some(next) = millis(bus, "aimedNextStopArrivalTime")
            .or_else(|| millis(bus, "aimedNextStopDepartureTime"))
        {
            if next != due {
                return next < due;
            }
        }
    }
    due >= now || d["expected"].as_i64().is_some_and(|t| t >= now)
}
pub fn visible(data: &Value) -> Value {
    let now = data["now"].as_i64().unwrap_or_default();
    let stop = data["id"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches("stop-");
    let vehicles: Vec<_> = data["vehicles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| {
            millis(v, "lastSeenAtTelemetrySource")
                .or_else(|| millis(v, "updateTime"))
                .is_some_and(|t| (-30000..=90000).contains(&(now - t)))
        })
        .collect();
    let mut departures = vec![];
    let mut rows = vec![];
    for event in data["departures"].as_array().into_iter().flatten() {
        let vehicle = vehicles.iter().copied().find(|v| {
            !event["tripId"].is_null()
                && !event["serviceId"].is_null()
                && event["tripId"] == v["tripId"]
                && event["serviceId"] == v["serviceId"]
        });
        if !pending(event, stop, vehicle, now) {
            continue;
        }
        let mut d = event.clone();
        let mut time = d["time"].as_str().unwrap_or("").to_owned();
        if let Some(due) = d["scheduled"].as_i64().filter(|t| *t < now) {
            let status = if vehicle.is_some_and(|v| at(v, stop, "currentStopOnRoute")) {
                "At stop".to_owned()
            } else if now - due < 60000 {
                "Due".to_owned()
            } else {
                format!("{} min overdue", (now - due) / 60000)
            };
            time = format!("{} · scheduled {}", status, crate::planner::clock(due));
            d["status"] = json!(status);
        }
        rows.push(format!(
            "{}   {}   ·   {}",
            d["line"].as_str().unwrap_or(""),
            d["destination"].as_str().unwrap_or(""),
            time
        ));
        departures.push(d);
    }
    if rows.is_empty() {
        rows.push("No upcoming departures".into())
    }
    json!({"rows":rows,"departures":departures})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_until_passed() {
        let mut d = json!({"now":360000,"id":"stop-A","departures":[{"tripId":"1","serviceId":"X","scheduled":300000}],"vehicles":[{"lastSeenAtTelemetrySource":"355000","tripId":"1","serviceId":"X","nextStopReference":"A"}]});
        let first = visible(&d);
        assert_eq!(first["departures"][0]["status"], "1 min overdue");
        d["vehicles"][0]["nextStopReference"] = json!("B");
        d["vehicles"][0]["aimedNextStopArrivalTime"] = json!("240000");
        assert_eq!(visible(&d)["departures"].as_array().unwrap().len(), 1);
        d["vehicles"][0]["currentStopOnRoute"] = json!("A");
        assert_eq!(visible(&d)["departures"][0]["status"], "At stop");
        d["vehicles"][0]["currentStopOnRoute"] = json!("");
        d["vehicles"][0]["previousStopOnRoute"] = json!("A");
        assert_eq!(visible(&d)["departures"], json!([]));
        d["vehicles"][0]["previousStopOnRoute"] = json!("");
        d["vehicles"][0]["aimedNextStopArrivalTime"] = json!("420000");
        assert_eq!(visible(&d)["departures"], json!([]));
        d["vehicles"][0]["nextStopReference"] = json!("A");
        d["vehicles"][0]["serviceId"] = json!("Y");
        assert_eq!(visible(&d)["departures"], json!([]));
        d["vehicles"][0]["serviceId"] = json!("X");
        d["now"] = json!(500000);
        assert_eq!(visible(&d)["departures"], json!([]));
        d["departures"][0]["expected"] = json!(550000);
        assert_eq!(visible(&d)["departures"].as_array().unwrap().len(), 1);
    }
}
