//! Choose nearby overlapping map targets in screen points (CSS pixels / UIKit points).
use serde_json::{json, Value};

pub fn members(data: &Value) -> Value {
    let Some(items) = data["items"].as_array() else {
        return json!([]);
    };
    let Some(selected) = items.iter().find(|p| p["id"] == data["selected"]) else {
        return json!([]);
    };
    let rect = |p: &Value| {
        Some((
            p["x"].as_f64()?,
            p["y"].as_f64()?,
            p["w"].as_f64().or_else(||p["hitW"].as_f64()).unwrap_or(19.).max(1.),
            p["h"].as_f64().or_else(||p["hitH"].as_f64()).unwrap_or(19.).max(1.),
        ))
    };
    let Some((x, y, w, h)) = rect(selected) else {
        return json!([]);
    };
    let mut hits = items
        .iter()
        .filter_map(|p| {
            let (px, py, pw, ph) = rect(p)?;
            let dx = (px - x).abs();
            let dy = (py - y).abs();
            let circle = selected["shape"]=="circle";
            let other_circle = p["shape"]=="circle";
            let overlap=if circle && other_circle {
                dx.hypot(dy)<(w.min(h)+pw.min(ph))/2.
            }else if circle {
                (dx-pw/2.).max(0.).hypot((dy-ph/2.).max(0.))<w.min(h)/2.
            }else if other_circle {
                (dx-w/2.).max(0.).hypot((dy-h/2.).max(0.))<pw.min(ph)/2.
            }else{dx<(w+pw)/2.&&dy<(h+ph)/2.};
            overlap
                .then_some((dx.hypot(dy), p["id"].as_str()?))
        })
        .collect::<Vec<_>>();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    json!(hits.into_iter().map(|(_, id)| id).collect::<Vec<_>>())
}
