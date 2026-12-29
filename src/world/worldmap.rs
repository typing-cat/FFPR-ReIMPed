//! The world in small: the game's own pictures of it with their signs, in the
//! corner and on the large map (gps.csv, gps_point.csv; MECHANICS.md, "Screen").
use crate::data::Data;
use crate::draw::gfx::Img;
use crate::rules::State;
use crate::world::map::Map;
use std::path::Path;

/// The pictures are 800 dots wide on the original's screen of 1920; the
/// signs' own dots are 1.5 of that screen's.
const FULL: i32 = 800;
/// The side of the corner's picture and of a sign there (a third of 1920).
pub const CORNER: i32 = 133;
const SIGN: i32 = 6;

pub struct World {
    /// The row of gps.csv it shows.
    pub row: i32,
    img: Img,
    /// The party, a place seen, one not seen yet, a vehicle.
    signs: [Img; 4],
}

/// The row for a map: the one a scene chose (ChangeGpsData), if it is this
/// map's, otherwise the map's first.
pub fn row(d: &Data, s: &State, map: i32) -> i32 {
    if d.i("gps", s.gps, "map_id") == map {
        s.gps
    } else {
        d.t("gps").find("map_id", map).unwrap_or(1)
    }
}

/// The row the large map shows inside a place: that of the world last walked
/// on, or of the picture a scene chose.
pub fn shown(d: &Data, s: &State, m: &Map) -> i32 {
    if m.world {
        return row(d, s, m.id);
    }
    match s.world_at {
        Some((w, ..)) => row(d, s, w),
        _ if s.gps > 0 => s.gps,
        _ => 1,
    }
}
/// Where a place's sign stands, from 0 to 1.
pub fn place(d: &Data, point: i32) -> (f32, f32) {
    let at = |c: &str| d.i("gps_point", point, c) as f32 / FULL as f32;
    (at("pos_x"), at("pos_y"))
}

impl World {
    /// The see-through picture of the corner.
    pub fn corner(d: &Data, dir: &Path, row: i32) -> Option<World> {
        let mut w = World::load(d, dir, row, "gps_overlay", CORNER, SIGN)?;
        // The original mixes it in a way that makes it denser than its alpha
        // says (measured: 0.702 covers 0.85).
        for p in &mut w.img.px {
            let a = ((*p >> 24) as f32 / 255.0).powf(1.0 / 2.2);
            *p = *p & 0xffffff | ((a * 255.0 + 0.5) as u32) << 24;
        }
        Some(w)
    }
    /// The large, coloured one.
    pub fn whole(d: &Data, dir: &Path, row: i32, side: i32) -> Option<World> {
        World::load(d, dir, row, "gps_screen", side, SIGN * 3 / 2)
    }
    fn load(d: &Data, dir: &Path, row: i32, kind: &str, side: i32, sign: i32) -> Option<World> {
        let img = Img::load(&dir.join(format!("{}_{}.png", d.s("gps", row, "asset_name"), d.s("gps", row, kind))))?;
        let get = |n: i32| Some(Img::load(&dir.join(format!("ui_common_worldmapicon0{n}.png")))?.scaled(sign, sign));
        Some(World { row, img: img.scaled(side, side), signs: [get(1)?, get(2)?, get(3)?, get(4)?] })
    }
    pub fn side(&self) -> i32 {
        self.img.w
    }
    /// The signs there are now: of places seen, or of those not seen yet.
    pub fn points(&self, d: &Data, s: &State, seen: bool) -> Vec<i32> {
        let group = d.i("gps", self.row, "gps_point_group_id");
        let from = d.i("gps_point_group", group, "base_id");
        let all = from..from + d.i("gps_point_group", group, "point_max");
        all.filter(|p| shows(d, s, *p) && flag(s, d.i("gps_point", *p, "map_flag")) == seen).collect()
    }
    /// A tile of this world, from 0 to 1.
    fn on(&self, d: &Data, (x, y): (i32, i32)) -> (f32, f32) {
        let (w, h) = (d.i("gps", self.row, "width").max(1) as f32, d.i("gps", self.row, "height").max(1) as f32);
        ((x as f32 + 0.5) / w, (y as f32 + 0.5) / h)
    }
    /// The vehicles that wait here: their `ride`, and where.
    pub fn vehicles(&self, d: &Data, s: &State) -> Vec<(i32, (f32, f32))> {
        let v = s.waiting(d.i("gps", self.row, "map_id"));
        v.into_iter().filter(|v| v.0 != s.ride).map(|v| (v.0, self.on(d, v.1))).collect()
    }
    /// The party's own place: inside a town or cave its sign's, otherwise
    /// where it left the world (`GpsPlayerMonitor.GetGpsPosition`).
    pub fn party(&self, d: &Data, s: &State, m: &Map, area: i32) -> Option<(f32, f32)> {
        if m.world {
            return Some(self.on(d, (s.at.x, s.at.y)));
        }
        let mut signs = self.points(d, s, true).into_iter().chain(self.points(d, s, false));
        let here = signs.find(|p| area > 0 && d.i("gps_point", *p, "area_id") == area && d.i("gps_point", *p, "parent_area_id") == 0);
        // Inside the airship the map follows the ship (`GPSの対象を…号に`).
        let aboard = d.s("area", area, "area_name") == d.s("transportation", s.airship_kind, "message_id");
        let ship = s.hangs.filter(|h| aboard && h.0 == d.i("gps", self.row, "map_id")).map(|h| (h.1 as i32, h.2 as i32));
        here.map(|p| place(d, p)).or(ship.or(s.world_at.map(|w| (w.1, w.2))).map(|at| self.on(d, at)))
    }
    /// `party`: where it is, and where its arrow points.
    pub fn show(&self, to: &mut Img, d: &Data, s: &State, (x, y): (i32, i32), party: Option<((f32, f32), u8)>) {
        to.blit(&self.img, x, y);
        let mut put = |i: &Img, (u, v): (f32, f32)| {
            let k = self.img.w as f32;
            to.blit(i, x + (u * k).round() as i32 - i.w / 2, y + (v * k).round() as i32 - i.h / 2);
        };
        // Places not seen yet lie under the others.
        for seen in [false, true] {
            for p in self.points(d, s, seen) {
                put(&self.signs[if seen { 1 } else { 2 }], place(d, p));
            }
        }
        for (_, at) in self.vehicles(d, s) {
            put(&self.signs[3], at);
        }
        if let Some((at, dir)) = party {
            put(&crate::world::minimap::turned(&self.signs[0], dir), at);
        }
    }
}

/// The story's flags as the tables count them: 256 to a list.
pub fn flag(s: &State, n: i32) -> bool {
    s.flag((n / 256 + 1) as u8, n % 256)
}
/// Whether a place is on the map now. A list of its own keeps some away until
/// one flag of the story is set, or from another on.
fn shows(d: &Data, s: &State, p: i32) -> bool {
    let limit = d.misc_rows("gps_point_extension_data_list").find(|v| v["gps_point_id"].as_i64() == Some(i64::from(p)));
    let n = |k: &str| limit.map_or(0, |v| v[k].as_i64().unwrap_or(0) as i32);
    let (start, end) = (n("start_flag"), n("end_flag"));
    d.i("gps_point", p, "display_flag") == 1 && (start <= 0 || flag(s, start)) && (end <= 0 || !flag(s, end))
}
