//! Portable, read-only journey sharing. No sender location or account state.
use serde_json::{json, Value};
fn point(v: &Value) -> Option<Value> {
    let lat = v["lat"].as_f64()?;
    let lng = v["lng"].as_f64()?;
    if !(49. ..=61.).contains(&lat) || !(-9. ..=2.).contains(&lng) {
        return None;
    }
    Some(
        json!({"lat":lat,"lng":lng,"title":v["title"].as_str().unwrap_or("Stop").chars().take(160).collect::<String>()}),
    )
}
fn reference(s: &str) -> Option<String> {
    if s.split('/').any(|p| p == "..") {
        return None;
    }
    let key = s.rsplit('/').next()?.strip_suffix(".kml")?;
    (key.len() <= 512
        && !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_~.".contains(&b))
        && !key.contains(".."))
    .then(|| format!("{key}.kml"))
}
pub fn normalise(d: &Value) -> Value {
    let invalid = || json!({"error":"This journey link is invalid or unsupported"});
    if d["v"] != 1 {
        return invalid();
    }
    let Some(input) = d["steps"]
        .as_array()
        .filter(|s| !s.is_empty() && s.len() <= 25)
    else {
        return invalid();
    };
    let mut steps = vec![];
    let mut segments = vec![];
    let mut previous = Value::Null;
    let mut last = 0;
    for (index, s) in input.iter().enumerate() {
        let Some(mode) = s["mode"]
            .as_str()
            .filter(|m| ["walk", "board", "ride"].contains(m))
        else {
            return invalid();
        };
        let Some(at) = s["at"]
            .as_i64()
            .filter(|t| (1_577_836_800_000..=4_102_444_800_000).contains(t))
        else {
            return invalid();
        };
        let duration = s["duration"].as_i64().unwrap_or(0);
        if !(0..=86_400_000).contains(&duration)
            || at < last
            || (last > 0 && at - last > 86_400_000)
        {
            return invalid();
        }
        last = at;
        let Some(p) = point(&s["point"]) else {
            return invalid();
        };
        let mut out = json!({"mode":mode,"point":p,"at":at,"duration":duration,"title":s["title"].as_str().unwrap_or("Journey step").chars().take(160).collect::<String>(),"action":s["action"].as_str().unwrap_or("Continue").chars().take(40).collect::<String>()});
        for k in [
            "line",
            "operator",
            "tripId",
            "serviceId",
            "destination",
            "detail",
        ] {
            if let Some(v) = s[k].as_str() {
                out[k] = json!(v
                    .chars()
                    .take(if k == "detail" { 240 } else { 160 })
                    .collect::<String>());
            }
        }
        if let Some(r) = s["routeRef"].as_str() {
            let Some(r) = reference(r) else {
                return invalid();
            };
            out["routeRef"] = json!(r);
        }
        for k in ["walkOrigin", "boardingPoint", "arrivalPoint"] {
            if !s[k].is_null() {
                let Some(p) = point(&s[k]) else {
                    return invalid();
                };
                out[k] = p;
            }
        }
        if let Some(t) = s["arrivalAt"]
            .as_i64()
            .filter(|t| *t >= at && *t - at <= 86_400_000)
        {
            out["arrivalAt"] = json!(t);
        }
        if mode == "walk" {
            out["walkMinutes"] = json!((duration + 59_999) / 60_000);
        }
        let from = if mode == "ride" {
            out["boardingPoint"].clone()
        } else {
            out.get("walkOrigin").cloned().unwrap_or(previous.clone())
        };
        if mode == "ride" {
            if point(&from).is_none() || out["tripId"].as_str().is_none_or(|s| s.is_empty()) {
                return invalid();
            }
            let key = out["routeRef"]
                .as_str()
                .and_then(|s| s.strip_suffix(".kml"));
            segments.push(json!({"mode":"bus","stepIndex":index,"from":from,"to":p,"key":key,"line":out["line"],"operator":out["operator"],"tripId":out["tripId"],"serviceId":out["serviceId"],"after":at-duration-28_800_000,"before":at+14_400_000}));
        } else if mode == "walk" && !from.is_null() {
            if let Some(url) = crate::planner::walk_request(&from, &p) {
                segments.push(json!({"mode":"walk","stepIndex":index,"from":from,"to":p,"url":url.replace("overview=false","overview=full&geometries=geojson")}));
            }
            out["walkOrigin"] = from;
        }
        previous = p;
        steps.push(out);
    }
    if steps.last().unwrap()["at"].as_i64().unwrap() - steps[0]["at"].as_i64().unwrap()
        > 172_800_000
    {
        return invalid();
    }
    json!({"v":1,"steps":steps,"segments":segments})
}
fn time(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}
fn shape(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
        .filter(|p| (49. ..=61.).contains(&p[0]) && (-9. ..=2.).contains(&p[1]))
        .take(20000)
        .collect()
}
fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    111195. * ((a[0] - b[0]).powi(2) + ((a[1] - b[1]) * a[0].to_radians().cos()).powi(2)).sqrt()
}
fn interpolate(line: &[[f64; 2]], f: f64) -> Option<[f64; 2]> {
    let total: f64 = line.windows(2).map(|p| distance(p[0], p[1])).sum();
    let mut remaining = total * f.clamp(0., 1.);
    for p in line.windows(2) {
        let len = distance(p[0], p[1]);
        if remaining <= len && len > 0. {
            let t = remaining / len;
            return Some([
                p[0][0] + (p[1][0] - p[0][0]) * t,
                p[0][1] + (p[1][1] - p[0][1]) * t,
            ]);
        }
        remaining -= len;
    }
    line.last().copied()
}
pub fn vehicles(d: &Value) -> Value {
    let mut buses = vec![];
    for step in d["journey"]["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["mode"] == "ride")
    {
        if let Some(bus) = crate::guide::tracked_for_step(step, &d["buses"]) {
            if !buses.contains(bus) {
                buses.push(bus.clone());
            }
        }
    }
    json!(buses)
}
pub fn status(d: &Value) -> Value {
    let share = normalise(&d["journey"]);
    let Some(steps) = share["steps"].as_array() else {
        return share;
    };
    let now = d["now"].as_i64().unwrap_or(0);
    let mut intervals = vec![];
    let mut previous = 0;
    let mut risk = false;
    let mut risk_at = None;
    let mut live_index = None;
    for (i, s) in steps.iter().enumerate() {
        let at = s["at"].as_i64().unwrap();
        let duration = s["duration"].as_i64().unwrap();
        let mut source = if s["mode"] == "walk" {
            "Walking estimate"
        } else {
            "Scheduled"
        }
        .to_owned();
        let mut stamp = None;
        let mut pos = None;
        let mut end = at;
        let mut start = at - duration;
        if s["mode"] == "ride" || s["mode"] == "board" {
            let fresh = crate::guide::tracked_for_step(s, &d["buses"])
                .map(|b| b.get("trip").unwrap_or(b))
                .filter(|b| {
                    time(&b["aimedOriginStopDepartureTime"])
                        .is_none_or(|origin| origin <= at - duration + 60_000)
                })
                .filter(|b| {
                    time(&b["lastSeenAtTelemetrySource"]).is_some_and(|t| {
                        (-10000..90000).contains(&(now - t))
                            && t >= at - duration - 28_800_000
                            && t <= at + 14_400_000
                    })
                });
            if let Some(bus) = fresh {
                let delta = crate::journey::offset(bus).map_or(0, |(ms, _)| ms);
                start += delta;
                end += delta;
                source = crate::journey::offset(bus)
                    .map_or("Scheduled", |(_, kind)| kind)
                    .into();
                if bus["positionEstimate"] == true {
                    source = "Timetable estimate".into();
                }
                stamp = time(&bus["lastSeenAtTelemetrySource"]);
                if s["mode"] == "ride" {
                    let status = crate::guide::status(
                        &json!({"step":s,"buses":d["buses"],"journey":d["routes"][s["routeRef"].as_str().unwrap_or("")],"now":now}),
                    );
                    if let Some(t) = status["arrivalAt"].as_i64() {
                        end = t;
                    }
                    if let Some(kind) = status["etaSource"].as_str() {
                        if source != "Timetable estimate" {
                            source = kind.into();
                        }
                    }
                    let lat = bus["latitude"]
                        .as_f64()
                        .or_else(|| bus["latitude"].as_str()?.parse().ok());
                    let lng = bus["longitude"]
                        .as_f64()
                        .or_else(|| bus["longitude"].as_str()?.parse().ok());
                    let line = shape(&d["geometry"][i.to_string()]);
                    if let (Some(lat), Some(lng)) = (lat, lng) {
                        if let Some((p, _)) = crate::journey::snap(lat, lng, &line) {
                            let along = crate::journey::along(&line, lat, lng);
                            let length: f64 = line.windows(2).map(|p| distance(p[0], p[1])).sum();
                            if now >= at - duration - 120_000
                                && length > 0.
                                && along >= 0.
                                && along < length - 30.
                                && distance([lat, lng], line[0]) > 35.
                            {
                                pos = Some(p);
                                live_index.get_or_insert(i);
                            }
                        }
                    }
                }
            }
            if s["mode"] == "board" && previous > start + 60_000 {
                risk = true;
                risk_at.get_or_insert(i);
            }
        } else if previous > 0 {
            start = previous;
            end = start + duration;
        }
        end = end.max(start);
        previous = end;
        intervals.push((start, end, source, stamp, pos));
    }
    let first = intervals[0].0;
    let last = intervals.last().unwrap().1;
    let index = live_index
        .unwrap_or_else(|| {
            intervals
                .iter()
                .position(|(_, end, _, _, _)| now < *end)
                .unwrap_or(steps.len() - 1)
        })
        .min(risk_at.unwrap_or(steps.len() - 1));
    let start = intervals[index].0;
    let step = &steps[index];
    let upcoming = now < first;
    let complete = now >= last && live_index.is_none() && !risk;
    // Waiting between a walk and the next bus belongs to the boarding step.
    let index = if !upcoming
        && now < start
        && index > 0
        && step["mode"] == "ride"
        && steps[index - 1]["mode"] == "board"
    {
        index - 1
    } else {
        index
    };
    let (start, end, source, stamp, live_pos) = &intervals[index];
    let step = &steps[index];
    let f = if end > start {
        ((now - start) as f64 / (end - start) as f64).clamp(0., 1.)
    } else {
        0.
    };
    let line = shape(&d["geometry"][index.to_string()]);
    let position = if complete {
        Some([
            step["point"]["lat"].as_f64().unwrap(),
            step["point"]["lng"].as_f64().unwrap(),
        ])
    } else {
        live_pos.or_else(|| interpolate(&line, f)).or_else(|| {
            if !upcoming && step["mode"] != "board" && f > 0. && f < 1. {
                return None;
            }
            let p = if step["mode"] == "ride" {
                &step["boardingPoint"]
            } else if step["mode"] == "walk" && f < 1. {
                &step["walkOrigin"]
            } else {
                &step["point"]
            };
            Some([p["lat"].as_f64()?, p["lng"].as_f64()?])
        })
    };
    let inferred_time = if let Some(p) = live_pos {
        let length: f64 = line.windows(2).map(|p| distance(p[0], p[1])).sum();
        if length > 0. {
            *start
                + ((*end - *start) as f64
                    * (crate::journey::along(&line, p[0], p[1]) / length).clamp(0., 1.))
                    as i64
        } else {
            now
        }
    } else {
        now
    };
    let inferred_time = if let Some(index) = risk_at {
        inferred_time.min(intervals[index].0)
    } else {
        inferred_time
    };
    let progress = if complete {
        1.
    } else if last > first {
        ((inferred_time - first) as f64 / (last - first) as f64).clamp(0., 1.)
    } else {
        0.
    };
    json!({"index":index,"step":step,"position":position,"positionSource":if live_pos.is_some(){if source=="Timetable estimate"{"Timetable estimate"}else{"Live bus position"}}else{"Estimated progress"},"source":source,"asOf":stamp,"upcoming":upcoming,"complete":complete,"connectionRisk":risk,"arrivalAt":if risk{None}else{Some(last)},"arrival":if risk{None}else{Some(crate::planner::clock(last))},"etaMinutes":if risk{None}else{Some(((last-now+59999)/60000).max(0))},"progress":progress,"steps":steps,"intervals":intervals.iter().map(|(a,b,source,_,_)|json!({"start":a,"end":b,"source":source})).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) const T: i64 = 1_798_000_000_000;
    fn p(lat: f64, lng: f64) -> Value {
        json!({"lat":lat,"lng":lng,"title":"Inverness"})
    }
    pub(super) fn journey() -> Value {
        json!({"v":1,"steps":[
         {"mode":"walk","point":p(57.48,-4.24),"walkOrigin":p(57.48,-4.25),"duration":600000,"at":T,"title":"Walk"},
         {"mode":"board","point":p(57.48,-4.24),"duration":0,"at":T,"tripId":"one","serviceId":"s"},
         {"mode":"ride","point":p(57.48,-4.22),"boardingPoint":p(57.48,-4.24),"duration":1200000,"at":T+1200000,"tripId":"one","serviceId":"s","routeRef":"sc-one.kml"},
         {"mode":"walk","point":p(57.48,-4.21),"duration":300000,"at":T+1500000}
        ]})
    }
    #[test]
    fn validates_links_and_excludes_private_state() {
        let mut j = journey();
        j["position"] = p(57.5, -4.3);
        j["steps"][0]["phoneLocation"] = p(57.5, -4.3);
        let clean = normalise(&j);
        assert!(clean["error"].is_null());
        assert!(clean["position"].is_null());
        assert!(clean["steps"][0]["phoneLocation"].is_null());
        assert_eq!(clean["segments"].as_array().unwrap().len(), 3);
        j["steps"][2]["routeRef"] = json!("../secret.kml");
        assert!(normalise(&j)["error"].is_string());
        j = journey();
        j["steps"][0]["point"]["lat"] = json!(999.);
        assert!(normalise(&j)["error"].is_string());
        j = journey();
        j["v"] = json!(2);
        assert!(normalise(&j)["error"].is_string());
    }
    #[test]
    fn follows_walk_geometry_and_then_bus_and_final_walk() {
        let j = journey();
        let geometry = json!({"0":[[57.48,-4.25],[57.481,-4.245],[57.48,-4.24]],"2":[[57.48,-4.24],[57.48,-4.23],[57.48,-4.22]]});
        let mut d = json!({"journey":j,"now":T-300000,"geometry":geometry});
        let s = status(&d);
        assert_eq!(s["index"], 0);
        assert!((s["position"][0].as_f64().unwrap() - 57.481).abs() < 0.00001);
        assert_eq!(s["arrivalAt"], T + 1500000);
        d["now"] = json!(T + 600000);
        assert_eq!(status(&d)["index"], 2);
        d["now"] = json!(T + 1300000);
        assert_eq!(status(&d)["index"], 3);
        d["now"] = json!(T + 1600000);
        assert_eq!(status(&d)["complete"], true);
    }
    #[test]
    fn live_delay_updates_destination_including_walk() {
        let d = json!({"journey":journey(),"now":T+600000,"buses":[{"tripId":"one","serviceId":"s","delaySeconds":180,"lastSeenAtTelemetrySource":T+599000,"latitude":57.48,"longitude":-4.23}]});
        let s = status(&d);
        assert_eq!(s["arrivalAt"], T + 1680000);
        assert_eq!(s["etaMinutes"], 18);
        assert_eq!(s["source"], "Reported");
        let mut stale = d.clone();
        stale["now"] = json!(T + 800000);
        assert_eq!(status(&stale)["source"], "Scheduled");
    }
    #[test]
    fn live_position_stays_on_the_shared_bus_leg() {
        let s = status(
            &json!({"journey":journey(),"now":T+700000,"geometry":{"2":[[57.48,-4.24],[57.48,-4.23],[57.48,-4.22]]},"buses":[{"tripId":"one","serviceId":"s","latitude":57.48001,"longitude":-4.23,"lastSeenAtTelemetrySource":T+699000}]}),
        );
        assert_eq!(s["index"], 2);
        assert_eq!(s["positionSource"], "Live bus position");
        assert!((s["position"][0].as_f64().unwrap() - 57.48).abs() < 0.000001);
    }
    #[test]
    fn a_reused_trip_id_on_another_day_does_not_reopen_a_completed_journey() {
        let s = status(
            &json!({"journey":journey(),"now":T+86400000,"buses":[{"tripId":"one","serviceId":"s","delaySeconds":300,"latitude":57.48,"longitude":-4.23,"lastSeenAtTelemetrySource":T+86400000}]}),
        );
        assert_eq!(s["complete"], true);
        assert_eq!(s["arrivalAt"], T + 1500000);
    }
    #[test]
    fn walking_only_has_real_duration_and_origin() {
        let steps = crate::guide::steps(
            &json!({"route":{"mode":"walk","at":T,"end":T+600000},"from":p(57.48,-4.24),"to":p(57.48,-4.22)}),
        );
        let s = status(
            &json!({"journey":{"v":1,"steps":steps},"now":T+300000,"geometry":{"0":[[57.48,-4.24],[57.48,-4.22]]}}),
        );
        assert_eq!(s["etaMinutes"], 5);
        assert_eq!(s["position"][1], -4.23);
    }
    #[test]
    fn missed_transfer_holds_at_the_interchange_and_withholds_eta() {
        let mut j = journey();
        let a = j["steps"].as_array_mut().unwrap();
        a.pop();
        a.push(json!({"mode":"walk","point":p(57.48,-4.219),"duration":60000,"at":T+1320000}));
        a.push(json!({"mode":"board","point":p(57.48,-4.219),"duration":0,"at":T+1320000,"tripId":"two","serviceId":"s"}));
        a.push(json!({"mode":"ride","point":p(57.48,-4.20),"boardingPoint":p(57.48,-4.219),"duration":600000,"at":T+1920000,"tripId":"two","serviceId":"s"}));
        let s = status(
            &json!({"journey":j,"now":T+1500000,"buses":[{"tripId":"one","serviceId":"s","delaySeconds":600,"lastSeenAtTelemetrySource":T+1500000}]}),
        );
        assert_eq!(s["connectionRisk"], true);
        assert!(s["arrivalAt"].is_null());
        assert!(s["index"].as_u64().unwrap() <= 4);
    }
}

#[test]
fn a_later_run_of_the_same_trip_id_does_not_reopen_the_shared_ride() {
    use tests::{journey, T};
    let result = status(&json!({"journey":journey(),"now":T+1800000,
        "geometry":{"2":[[57.48,-4.24],[57.48,-4.22]]},
        "buses":[{"tripId":"one","serviceId":"s","latitude":57.48,"longitude":-4.23,
            "lastSeenAtTelemetrySource":T+1800000,"aimedOriginStopDepartureTime":T+1800000}]}));
    assert_eq!(result["complete"], true);
}
