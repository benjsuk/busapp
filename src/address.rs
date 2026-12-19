use serde_json::{json, Value};

pub fn lookup(q: &str) -> Value {
    let q = q.trim();
    let code = q.replace(' ', "").to_ascii_uppercase();
    let b = code.as_bytes();
    let area = b.iter().take_while(|c| c.is_ascii_uppercase()).count();
    let n = b.len();
    if (1..=2).contains(&area)
        && (area + 4..=area + 5).contains(&n)
        && b[area].is_ascii_digit()
        && b[n - 3].is_ascii_digit()
        && b[n - 2..].iter().all(u8::is_ascii_uppercase)
        && b.iter().all(u8::is_ascii_alphanumeric)
    {
        return json!({"postcode":true,"path":format!("postcode?q={code}")});
    }
    if !(3..=160).contains(&q.chars().count()) {
        return Value::Null;
    }
    json!({"query":q})
}

// Match words regardless of punctuation or order (e.g. "Cowan House Inverness").
pub fn matches(title: &str, query: &str) -> bool {
    let title = title.to_lowercase();
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .all(|word| title.contains(word))
}

fn distance_band(metres: f64) -> u8 {
    if metres <= 15000. {
        0
    } else if metres <= 50000. {
        1
    } else if metres <= 150000. {
        2
    } else {
        3
    }
}

#[cfg(any(target_os = "ios", feature = "ios-check"))]
pub fn nearby_first(items: &mut [Value], lat: f64, lng: f64) {
    items.sort_by_key(|p| {
        let dy = (p["lat"].as_f64().unwrap_or(lat) - lat) * 111000.0;
        let dx = (p["lng"].as_f64().unwrap_or(lng) - lng) * 111000.0 * lat.to_radians().cos();
        distance_band(dx.hypot(dy))
    });
}

// Retain provider relevance within each distance band.
pub fn rank_predictions(data: &Value) -> Value {
    let mut items = data.as_array().cloned().unwrap_or_default();
    items.sort_by_key(|p| distance_band(p["distance"].as_f64().unwrap_or(f64::INFINITY)));
    Value::Array(items)
}
