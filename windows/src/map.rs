use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct MapView {
    pub lat: f64,
    pub lng: f64,
    pub zoom: u8,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            lat: 57.479,
            lng: -4.224,
            zoom: 16,
        }
    }
}

impl MapView {
    fn world(&self, lat: f64, lng: f64) -> (f64, f64) {
        let size = 256.0 * 2f64.powi(self.zoom as i32);
        let sin = lat.clamp(-85.0511, 85.0511).to_radians().sin();
        (
            (lng + 180.0) / 360.0 * size,
            (0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * std::f64::consts::PI)) * size,
        )
    }

    fn inverse(&self, x: f64, y: f64) -> (f64, f64) {
        let size = 256.0 * 2f64.powi(self.zoom as i32);
        let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / size))
            .sinh()
            .atan()
            .to_degrees();
        (lat, x / size * 360.0 - 180.0)
    }

    pub fn screen(&self, rect: Rect, lat: f64, lng: f64) -> Pos2 {
        let (cx, cy) = self.world(self.lat, self.lng);
        let (x, y) = self.world(lat, lng);
        rect.center() + egui::vec2((x - cx) as f32, (y - cy) as f32)
    }

    pub fn coordinate(&self, rect: Rect, pos: Pos2) -> (f64, f64) {
        let (cx, cy) = self.world(self.lat, self.lng);
        let d = pos - rect.center();
        self.inverse(cx + d.x as f64, cy + d.y as f64)
    }

    pub fn pan(&mut self, delta: Vec2) {
        let (cx, cy) = self.world(self.lat, self.lng);
        let (lat, lng) = self.inverse(cx - delta.x as f64, cy - delta.y as f64);
        self.lat = lat.clamp(49.0, 61.0);
        self.lng = lng.clamp(-9.0, 2.0);
    }

    pub fn zoom_at(&mut self, change: i32, rect: Rect, anchor: Pos2) {
        let point = self.coordinate(rect, anchor);
        self.zoom = (self.zoom as i32 + change).clamp(9, 19) as u8;
        let after = self.screen(rect, point.0, point.1);
        self.pan(anchor - after);
    }

    pub fn tiles(&self, rect: Rect) -> Vec<(Tile, Rect)> {
        let (cx, cy) = self.world(self.lat, self.lng);
        let x0 = cx - rect.width() as f64 / 2.0;
        let y0 = cy - rect.height() as f64 / 2.0;
        let count = 1_i64 << self.zoom;
        let mut result = Vec::new();
        for y in (y0 / 256.0).floor() as i64..=((y0 + rect.height() as f64) / 256.0).floor() as i64
        {
            if !(0..count).contains(&y) {
                continue;
            }
            for x in
                (x0 / 256.0).floor() as i64..=((x0 + rect.width() as f64) / 256.0).floor() as i64
            {
                let tile = Tile {
                    z: self.zoom,
                    x: x.rem_euclid(count) as u32,
                    y: y as u32,
                };
                let top = rect.min
                    + egui::vec2(
                        (x as f64 * 256.0 - x0) as f32,
                        (y as f64 * 256.0 - y0) as f32,
                    );
                result.push((tile, Rect::from_min_size(top, egui::vec2(256.0, 256.0))));
            }
        }
        result
    }

    pub fn bounds(&self, rect: Rect) -> [f64; 4] {
        let (north, west) = self.coordinate(rect, rect.min);
        let (south, east) = self.coordinate(rect, rect.max);
        [north, south, east, west]
    }
}

pub fn tile_image(painter: &egui::Painter, rect: Rect, texture: &TextureHandle, calm: bool) {
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        if calm {
            Color32::from_white_alpha(225)
        } else {
            Color32::WHITE
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_and_zoom() {
        let mut map = MapView::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0));
        let pos = Pos2::new(620.0, 220.0);
        let (lat, lng) = map.coordinate(rect, pos);
        assert!(map.screen(rect, lat, lng).distance(pos) < 0.01);
        map.zoom_at(1, rect, pos);
        assert!(map.screen(rect, lat, lng).distance(pos) < 0.01);
        assert!(map.tiles(rect).len() < 30);
    }
}
