use crate::map::Tile;
use eframe::egui::ColorImage;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const BASE: &str = "https://busapp.benjs.uk";
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Place {
    pub title: String,
    pub lat: f64,
    pub lng: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<String>,
}
impl Place {
    pub fn new(title: impl Into<String>, lat: f64, lng: f64) -> Self {
        Self {
            title: title.into(),
            lat,
            lng,
            place_id: None,
        }
    }
    pub fn from_value(p: &Value) -> Option<Self> {
        Some(Self::new(
            p["title"].as_str()?,
            p["lat"].as_f64()?,
            p["lng"].as_f64()?,
        ))
    }
}

#[derive(Clone)]
pub struct Network {
    client: Client,
    pub directory: PathBuf,
    routes: Arc<Mutex<VecDeque<(String, Arc<str>)>>>,
}
impl Network {
    pub fn new() -> Self {
        let directory = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Busmap");
        let _ = fs::create_dir_all(&directory);
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(12))
                .connect_timeout(Duration::from_secs(6))
                .user_agent(concat!(
                    "Busmap/",
                    env!("CARGO_PKG_VERSION"),
                    " (+https://busapp.benjs.uk)"
                ))
                .build()
                .expect("HTTP client"),
            directory,
            routes: Default::default(),
        }
    }

    pub fn get(&self, url: &str) -> Result<Value, String> {
        self.client
            .get(url)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|e| e.to_string())
    }
    fn post(&self, path: &str, payload: &Value) -> Result<Value, String> {
        self.client
            .post(format!("{BASE}/api/desktop/{path}"))
            .json(payload)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|e| e.to_string())
    }
    pub fn feed(&self, kind: &str, lat: f64, lng: f64, at: Option<i64>) -> Result<Value, String> {
        let time = at
            .map(|v| format!("&at={}", v / 60000 * 60000))
            .unwrap_or_default();
        self.get(&format!(
            "{BASE}/api/{kind}?lat={lat:.5}&lng={lng:.5}{time}"
        ))
    }
    pub fn session(&self, style: &str) -> Result<String, String> {
        self.post("session", &json!({"style":style}))?["session"]
            .as_str()
            .map(str::to_owned)
            .ok_or("Map session unavailable".into())
    }
    pub fn attribution(&self, session: &str, z: u8, bounds: [f64; 4]) -> Result<String, String> {
        let r = self
            .client
            .get(format!("{BASE}/api/desktop/viewport"))
            .query(&[
                ("session", session.to_owned()),
                ("zoom", z.to_string()),
                ("north", bounds[0].to_string()),
                ("south", bounds[1].to_string()),
                ("east", bounds[2].to_string()),
                ("west", bounds[3].to_string()),
            ])
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json::<Value>())
            .map_err(|e| e.to_string())?;
        r["copyright"]
            .as_str()
            .map(str::to_owned)
            .ok_or("Map attribution unavailable".into())
    }
    pub fn tile(&self, tile: Tile, session: Option<&str>) -> Result<ColorImage, String> {
        let bytes = if let Some(session) = session {
            self.client
                .get(format!(
                    "{BASE}/api/desktop/tile/{}/{}/{}",
                    tile.z, tile.x, tile.y
                ))
                .query(&[("session", session)])
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes())
                .map_err(|e| e.to_string())?
                .to_vec()
        } else {
            self.osm_tile(tile)?
        };
        let img = image::load_from_memory(&bytes)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        if img.width() > 1024 || img.height() > 1024 {
            return Err("Invalid tile size".into());
        }
        Ok(ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ))
    }
    fn osm_tile(&self, tile: Tile) -> Result<Vec<u8>, String> {
        let dir = self.directory.join("tiles");
        let _ = fs::create_dir_all(&dir);
        let name = format!("{}-{}-{}", tile.z, tile.x, tile.y);
        let path = dir.join(format!("{name}.png"));
        let metadata = dir.join(format!("{name}.json"));
        let info = fs::read(&metadata)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or_default();
        let cached = fs::read(&path).ok();
        if let Some(bytes) = cached
            .as_ref()
            .filter(|_| info["expires"].as_i64().unwrap_or(0) > now())
        {
            return Ok(bytes.clone());
        }
        let mut request = self.client.get(format!(
            "https://tile.openstreetmap.org/{}/{}/{}.png",
            tile.z, tile.x, tile.y
        ));
        if cached.is_some() {
            if let Some(tag) = info["etag"].as_str() {
                request = request.header("If-None-Match", tag);
            }
            if let Some(date) = info["modified"].as_str() {
                request = request.header("If-Modified-Since", date);
            }
        }
        let response = request.send().map_err(|e| e.to_string())?;
        let seconds = response
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| {
                v.split(',')
                    .find_map(|p| p.trim().strip_prefix("max-age=")?.parse::<i64>().ok())
            })
            .unwrap_or(604800);
        let tag = response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .or_else(|| info["etag"].as_str().map(str::to_owned));
        let modified = response
            .headers()
            .get("last-modified")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .or_else(|| info["modified"].as_str().map(str::to_owned));
        let bytes = if response.status().as_u16() == 304 {
            cached.ok_or("Tile cache unavailable")?
        } else {
            response
                .error_for_status()
                .and_then(|r| r.bytes())
                .map_err(|e| e.to_string())?
                .to_vec()
        };
        if image::guess_format(&bytes).is_ok() {
            let _ = fs::write(&path, &bytes);
            let _ = fs::write(
                metadata,
                json!({"expires":now()+seconds.max(0)*1000,"etag":tag,"modified":modified})
                    .to_string(),
            );
        }
        Ok(bytes)
    }
    pub fn route(&self, trip: &Value, timetable: &Value) -> Result<Value, String> {
        let url = trip["kmlUrl"].as_str().ok_or("No route geometry")?;
        let key = url
            .rsplit('/')
            .next()
            .and_then(|v| v.strip_suffix(".kml"))
            .filter(|s| s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
            .ok_or("Invalid route")?;
        let cached = {
            let mut cache = self.routes.lock().map_err(|_| "Route cache unavailable")?;
            cache
                .iter()
                .position(|(k, _)| k == key)
                .and_then(|i| cache.remove(i))
                .map(|e| {
                    let xml = e.1.clone();
                    cache.push_back(e);
                    xml
                })
        };
        let xml = if let Some(xml) = cached {
            xml
        } else {
            let xml: Arc<str> = self
                .client
                .get(format!("{BASE}/api/journey/{key}"))
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.text())
                .map_err(|e| e.to_string())?
                .into();
            if let Ok(mut cache) = self.routes.lock() {
                cache.push_back((key.to_owned(), xml.clone()));
                while cache.len() > 12 {
                    cache.pop_front();
                }
            }
            xml
        };
        Ok(busapp::model_value(
            "journey",
            &json!({"trip":trip,"xml":xml.as_ref(),"timetable":timetable}),
        ))
    }
    pub fn places(&self, query: &str, lat: f64, lng: f64, session: &str) -> Result<Value, String> {
        let lookup = busapp::model_value("lookup", &json!({"q":query}));
        if lookup["postcode"] == true {
            return self
                .get(&format!(
                    "{BASE}/api/{}",
                    lookup["path"].as_str().unwrap_or_default()
                ))
                .map(|v| json!({"postcode":v}));
        }
        self.post(
            "places",
            &json!({"input":query,"lat":lat,"lng":lng,"sessionToken":session}),
        )
    }
    pub fn place(&self, id: &str, session: &str, title: String) -> Result<Place, String> {
        let result = self.post("place", &json!({"id":id,"sessionToken":session}))?;
        Ok(Place {
            title,
            lat: result["location"]["latitude"]
                .as_f64()
                .ok_or("No coordinates")?,
            lng: result["location"]["longitude"]
                .as_f64()
                .ok_or("No coordinates")?,
            place_id: Some(id.to_owned()),
        })
    }
    pub fn plan(&self, from: &Place, to: &Place, at: i64, direct: bool) -> Value {
        let via = !direct
            && [from, to].iter().all(|p| {
                let km = (p.lat - 57.4796).hypot((p.lng + 4.2243) * 0.54) * 111.;
                km > 0.65 && km < 85.
            });
        let url = busapp::model_value("walkRequest", &json!({"from":from,"to":to}));
        let (a, b, c, w) = std::thread::scope(|s| {
            let a = s.spawn(|| self.feed("stops", from.lat, from.lng, Some(at)).ok());
            let b = s.spawn(|| self.feed("stops", to.lat, to.lng, Some(at)).ok());
            let c = s.spawn(|| {
                if via {
                    self.feed("stops", 57.4796, -4.2243, Some(at)).ok()
                } else {
                    None
                }
            });
            let w = s.spawn(|| url.as_str().and_then(|url| self.get(url).ok()));
            (
                a.join().ok().flatten(),
                b.join().ok().flatten(),
                c.join().ok().flatten(),
                w.join().ok().flatten(),
            )
        });
        let available = a.is_some() && b.is_some();
        busapp::model_value(
            "plan",
            &json!({"from":if available{a}else{None},"to":if available{b}else{None},"hub":c,"at":at,"walking":w,"busAvailable":available}),
        )
    }
}

#[cfg(windows)]
pub fn location() -> Option<Place> {
    use windows::Devices::Geolocation::Geolocator;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
    }
    let result = (|| {
        let pos = Geolocator::new()
            .ok()?
            .GetGeopositionAsyncWithAgeAndTimeout(
                windows::Foundation::TimeSpan {
                    Duration: 60 * 10_000_000,
                },
                windows::Foundation::TimeSpan {
                    Duration: 10 * 10_000_000,
                },
            )
            .ok()?
            .get()
            .ok()?
            .Coordinate()
            .ok()?
            .Point()
            .ok()?
            .Position()
            .ok()?;
        Some(Place::new("Current location", pos.Latitude, pos.Longitude))
    })();
    unsafe {
        CoUninitialize();
    }
    result
}
#[cfg(not(windows))]
pub fn location() -> Option<Place> {
    None
}
