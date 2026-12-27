//! The world in small: the game's own pictures of it with their signs, in the
//! corner and on the large map (gps.csv, gps_point.csv; MECHANICS.md, "Screen").
use crate::data::Data;
use crate::gfx::Img;
use crate::rules::State;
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
    if d.i("gps", s.gps, "map_id") == map { s.gps } else { d.t("gps").find("map_id", map).unwrap_or(1) }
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
        World::load(d, dir, row, "gps_screen", side, SIGN * 2)
    }
    fn load(d: &Data, dir: &Path, row: i32, kind: &str, side: i32, sign: i32) -> Option<World> {
        let img = Img::load(&dir.join(format!("{}_{}.png", d.s("gps", row, "asset_name"), d.s("gps", row, kind))))?;
        let get = |n: i32| Some(Img::load(&dir.join(format!("ui_common_worldmapicon0{n}.png")))?.scaled(sign, sign));
        Some(World { row, img: img.scaled(side, side), signs: [get(1)?, get(2)?, get(3)?, get(4)?] })
    }
    pub fn side(&self) -> i32 {
        self.img.w
    }
    /// `party`: whether its arrow shows, and where it points.
    pub fn show(&self, to: &mut Img, d: &Data, s: &State, (x, y): (i32, i32), party: Option<u8>) {
        to.blit(&self.img, x, y);
        let mut put = |i: &Img, u: f32, v: f32| {
            let k = self.img.w as f32;
            to.blit(i, x + (u * k).round() as i32 - i.w / 2, y + (v * k).round() as i32 - i.h / 2);
        };
        // Places not seen yet lie under the others.
        let (group, map) = (d.i("gps", self.row, "gps_point_group_id"), d.i("gps", self.row, "map_id"));
        let from = d.i("gps_point_group", group, "base_id");
        let points: Vec<i32> = (from..from + d.i("gps_point_group", group, "point_max")).filter(|p| shows(d, s, *p)).collect();
        for seen in [false, true] {
            for &p in points.iter().filter(|p| flag(s, d.i("gps_point", **p, "map_flag")) == seen) {
                let at = |c: &str| d.i("gps_point", p, c) as f32 / FULL as f32;
                put(&self.signs[if seen { 1 } else { 2 }], at("pos_x"), at("pos_y"));
            }
        }
        let (w, h) = (d.i("gps", self.row, "width").max(1) as f32, d.i("gps", self.row, "height").max(1) as f32);
        for (tx, ty) in s.waiting(map).into_iter().filter(|v| v.0 != s.ride).map(|v| v.1) {
            put(&self.signs[3], (tx as f32 + 0.5) / w, (ty as f32 + 0.5) / h);
        }
        if let Some(dir) = party {
            put(&crate::minimap::turned(&self.signs[0], dir), (s.at.x as f32 + 0.5) / w, (s.at.y as f32 + 0.5) / h);
        }
    }
}

/// The story's flags as the tables count them: 256 to a list.
fn flag(s: &State, n: i32) -> bool {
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
