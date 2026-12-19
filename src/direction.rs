// Compass bearings, clockwise from north. Ignore GPS jitter and stationary reports.
use serde_json::Value;
fn coord(v: &Value) -> Option<(f64, f64)> {
    let read = |k: &str| v[k].as_f64().or_else(|| v[k].as_str()?.parse().ok());
    Some((read("latitude")?, read("longitude")?))
}
fn delta(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (
        (b.1 - a.1) * a.0.to_radians().cos() * 111_195.,
        (b.0 - a.0) * 111_195.,
    )
}
fn degrees(x: f64, y: f64) -> f64 {
    x.atan2(y).to_degrees().rem_euclid(360.)
}
pub fn reported(v: &Value) -> Option<f64> {
    ["calculatedHeading", "heading"].into_iter().find_map(|k| {
        v[k].as_f64()
            .or_else(|| v[k].as_str()?.parse().ok())
            .filter(|h| (0.0..=360.).contains(h))
    })
}
pub fn stamp(v: &Value) -> Option<u64> {
    ["lastSeenAtTelemetrySource", "updateTime"]
        .into_iter()
        .find_map(|key| v[key].as_u64().or_else(|| v[key].as_str()?.parse().ok()))
}
pub fn older(previous: &Value, incoming: &Value) -> bool {
    matches!((stamp(previous), stamp(incoming)), (Some(a), Some(b)) if b < a)
}
pub fn movement(a: &Value, b: &Value) -> Option<f64> {
    if older(a, b) {
        return None;
    }
    let (x, y) = delta(coord(a)?, coord(b)?);
    (10.0..1500.0).contains(&x.hypot(y)).then(|| degrees(x, y))
}
pub fn route(v: &Value, line: &[[f64; 2]]) -> Option<f64> {
    let pos = coord(v)?;
    let mut best = 90.;
    let mut heading = None;
    for points in line.windows(2) {
        let (x, y) = delta(pos, (points[0][0], points[0][1]));
        let (u, w) = delta((points[0][0], points[0][1]), (points[1][0], points[1][1]));
        let len = u.hypot(w);
        if len < 1.0 {
            continue;
        }
        let t = (-(x * u + y * w) / (len * len)).clamp(0., 1.);
        let angle = degrees(u, w);
        let penalty = reported(v)
            .map(|h| 12. * (1. - (h - angle).to_radians().cos()))
            .unwrap_or_default();
        let score = (x + t * u).hypot(y + t * w) + penalty;
        if score < best {
            best = score;
            heading = Some(angle)
        }
    }
    heading
}
#[test]
fn bearings() {
    let v = serde_json::json!({"latitude":"57.48","longitude":"-4.22"});
    assert_eq!(route(&v, &[[57.48, -4.23], [57.48, -4.21]]), Some(90.));
    assert_eq!(route(&v, &[[57.48, -4.21], [57.48, -4.23]]), Some(270.));
    assert_eq!(movement(&v, &v), None);
    assert_eq!(reported(&v), None);
}
