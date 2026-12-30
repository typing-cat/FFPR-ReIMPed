//! Maps (tiles, walls, terrain, things placed on them) and sprite sheets.
mod layers;

pub use super::sheets::*;
use super::tones;
use crate::base::names::Names;
use crate::data::Data;
use crate::draw::gfx::Img;
use crate::draw::glow::Glow;
use crate::draw::water::{Look, Pool, Sea};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Something placed on a map.
#[derive(Clone, Debug, Default)]
pub struct Obj {
    pub id: i32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// How many dots it lies beside its tile; only effects do.
    pub off: (f32, f32),
    /// 0 bottom, 1 ground, 2 upper.
    pub layer: u8,
    /// The corners of a drawn line (a route people walk), in tiles.
    pub path: Vec<(i32, i32)>,
    /// The line closes (a polygon): its walkers go round and round.
    pub ring: bool,
    /// What it is (`object_type`, asked more often than all the rest).
    kind: i32,
    num: Names<String, i32>,
    txt: HashMap<String, String>,
}
impl Obj {
    /// A person made by the program: its kind, what it does when met and
    /// the script it plays.
    pub fn person(action: i32, script: i32) -> Obj {
        let num = [("object_type", 6), ("action_id", action), ("script_id", script), ("accept_action_direction", 15)];
        Obj { layer: 2, kind: 6, num: num.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Obj::default() }
    }
    pub fn i(&self, k: &str) -> i32 {
        self.num.get(k).copied().unwrap_or(0)
    }
    /// Whether it takes on the colours of its map (sepia, `ColorFade`), as
    /// the data says; chests, of which it says nothing, do.
    pub fn affected(&self) -> bool {
        self.i("affected") != 0 || self.kind() == 7
    }
    /// Whether the data says no; saying nothing isn't no.
    pub fn no(&self, k: &str) -> bool {
        self.num.get(k) == Some(&0)
    }
    /// The tiles a drawn line leads over, one after another.
    pub fn tiles(&self) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = Vec::new();
        let back = self.path.first().filter(|_| self.ring && self.path.first() != self.path.last());
        for &(x, y) in self.path.iter().chain(back) {
            let Some(&(a, b)) = out.last() else {
                out.push((x, y));
                continue;
            };
            let n = (x - a).abs().max((y - b).abs());
            out.extend((1..=n).map(|k| (a + (x - a) * k / n, b + (y - b) * k / n)));
        }
        if back.is_some() {
            out.pop();
        }
        out
    }
    pub fn s(&self, k: &str) -> &str {
        self.txt.get(k).map_or("", |s| s.as_str())
    }
    /// The number that opens a door-like area; some have only their own.
    pub fn region(&self) -> i32 {
        match self.i("object_id") {
            0 => -self.i("entity_id"),
            n => n,
        }
    }
    pub fn kind(&self) -> i32 {
        self.kind
    }
    /// The same thing on another layer.
    pub fn on(&self, layer: u8) -> Obj {
        Obj { layer, ..self.clone() }
    }
    pub fn covers(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w.max(1) && y >= self.y && y < self.y + self.h.max(1)
    }
}

pub struct TileAnim {
    pub frames: Vec<(u16, u32)>,
    pub total: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Cover {
    Clear,
    Solid,
    Mixed,
}

/// See `field::Regions::ms`.
pub const HELD: i32 = -100;

/// Directions are numbered 0 up, 1 right, 2 down, 3 left.
pub const DX: [i32; 4] = [0, 1, 0, -1];
pub const DY: [i32; 4] = [-1, 0, 1, 0];
/// Where a layer of the map stands off its place and how fast it slides:
/// to the left and downwards, in dots and dots a second.
#[derive(Clone, Copy, Default)]
pub struct Slide {
    pub at: (f32, f32),
    pub v: (f32, f32),
}

/// When a picture is painted, for what moves by itself: the clock of the changing tiles in
/// milliseconds, the seconds since the start, and whether the sea is rough.
#[derive(Clone, Copy)]
pub struct Moment {
    pub ms: u32,
    pub time: f32,
    pub rough: bool,
}

pub struct Map {
    pub id: i32,
    pub dir: PathBuf,
    pub w: i32,
    pub h: i32,
    pub wrap: bool,
    /// One of the worlds, walked in small (`Data::is_world`).
    pub world: bool,
    sheet: Img,
    /// The sheet in the original's colours while others are shown (`tone`).
    first: Option<Img>,
    glow: Option<Glow>,
    cols: i32,
    cover: Vec<Cover>,
    /// bottom, ground, upper, ceiling; tile number + 1.
    pub layers: [Vec<u16>; 4],
    water: [Vec<u16>; 4],
    pub anims: HashMap<u16, TileAnim>,
    pub walls: [Vec<u8>; 3],
    pub terrain: Vec<u8>,
    damage: Vec<u8>,
    pub blocked_for: Vec<Vec<u8>>,
    pub encounter_cells: Vec<i32>,
    pub objs: Vec<Obj>,
    pub far: Vec<Pane>,
    pub near: Vec<Pane>,
    /// The part of the sheet that is this place (FFVI's MapRange), in tiles:
    /// left, top, width, height. Nothing shows beyond it.
    pub range: (i32, i32, i32, i32),
    sea: Option<Sea>,
    pool: Option<Pool>,
    /// How the water of the lowest layer and of the others looks.
    looks: Option<[Look; 2]>,
    /// What scenes made of it (command Water), layer by layer: its look and
    /// how many dots higher it stands.
    tuned: std::sync::RwLock<[(Option<Look>, i32); 3]>,
    /// Each tile's colour on average, with how much of it is solid as its
    /// alpha: seen from far off in the view from the air.
    means: Vec<u32>,
    /// What shows where there is no map (the tile group's `backdrop`).
    /// Scripts may change it (BackdropColor).
    pub backdrop: std::sync::atomic::AtomicU32,
    /// How many of a figure's lowest rows count as its body here (the tile
    /// group's `body_threshold`; only some of FFVI's maps set it).
    body: Option<i32>,
    /// Hidden passages (`hidden_passage.json`): which passage each place
    /// belongs to (0 none), the two-picture tiles that draw them (first
    /// picture hidden, second see-through), and the passage the party is in.
    passage: Vec<u16>,
    passage_tiles: std::collections::HashSet<u16>,
    pub reveal: std::sync::atomic::AtomicU16,
}
/// Which tiles of a layer to draw: all; all but those over the hidden
/// passage the party is in; only those; only those over other passages.
#[derive(Clone, Copy)]
enum Pick {
    All,
    Shut,
    Open,
    Cover,
}
/// A picture behind or over the whole map (FarBGLayer, NearBGLayer): skies and
/// hills; clouds, their shadows, rain, the dark round a lamp.
pub struct Pane {
    /// 1 and up, as scenes call them (遠景１, 近景１).
    pub n: u8,
    img: Img,
    /// The sheet's size, and how the picture fills it: a left and a right (top
    /// and bottom) edge used once, the middle repeated between them.
    size: (i32, i32),
    across: (i32, i32, i32),
    down: (i32, i32, i32),
    /// It goes round without end (auto_scroll).
    auto: bool,
    speed: (f32, f32),
    /// How fast it follows the view, across and down (0 stays put).
    follow: (f32, f32),
    /// Where the layer is put (its offset).
    at: (f32, f32),
    /// Which of nine points of the view it hangs from, row by row, where it
    /// doesn't follow the view.
    pivot: i32,
    /// It darkens by its colour, whatever its alpha (blend_type 2).
    dark: bool,
    /// How solid it is round the party; solid beyond this picture's edge.
    mask: Option<Img>,
    /// The effect that fills the sheet instead of a picture (its map object):
    /// mist, sparks, filmed on 512 by 512 dots.
    pub film: i32,
    /// Whether it shows before any scene says so.
    pub on: bool,
}

impl Pane {
    fn read(dir: &Path, l: &Value, name: &str) -> Option<Pane> {
        let props = |k: &str| l["properties"].as_array().into_iter().flatten().find(|q| q["name"] == k).map(|q| &q["value"]);
        let num = |k: &str| props(k).map_or(0.0, |v| v.as_f64().unwrap_or(f64::from(u8::from(v.as_bool().unwrap_or(false)))) as f32);
        let word = |k: &str| props(k).and_then(|v| v.as_str()).unwrap_or("");
        let file = |p: &str| p.rsplit('/').next().unwrap_or("").to_lowercase();
        let first = word("textures").split(',').next().unwrap_or("");
        let film = if num("screen_effect") > 0.0 { num("asset_id") as i32 } else { 0 };
        let img =
            if film > 0 { Img::new(512, 512) } else { Img::load(&dir.join(file(if first.is_empty() { l["image"].as_str().unwrap_or("") } else { first })))? };
        let mask = Some(word("mask_asset")).filter(|m| !m.is_empty()).and_then(|m| Img::load(&dir.join(format!("{}.png", m.to_lowercase()))));
        let when = |k: &str, on: &str| if num(on) > 0.0 { num(k) } else { 0.0 };
        let n = |k: &str| num(k) as i32;
        let or = |a: i32, b: i32| if a > 0 { a } else { b };
        Some(Pane {
            n: name.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(1),
            size: (or(n("width"), img.w), or(n("height"), img.h)),
            across: (n("h_left_width"), or(n("h_center_width"), img.w), n("h_right_width")),
            down: (n("v_top_height"), or(n("v_center_height"), img.h), n("v_bottom_height")),
            auto: num("auto_scroll") > 0.0,
            speed: (when("h_speed", "auto_scroll"), when("v_speed", "auto_scroll")),
            follow: (when("h_manual_speed_scale", "h_manual_scroll"), when("v_manual_speed_scale", "v_manual_scroll")),
            // Filmed ones start at the map's corner whatever their offset says
            // (FFII maps 184 and 187: no seam where it would put one).
            at: if film > 0 { (0.0, 0.0) } else { (l["offsetx"].as_f64().unwrap_or(0.0) as f32, l["offsety"].as_f64().unwrap_or(0.0) as f32) },
            pivot: n("pivot_type"),
            dark: num("blend_type") == 2.0,
            mask,
            film,
            on: props("active").and_then(|v| v.as_bool()).unwrap_or(true),
            img,
        })
    }
    /// The picture's column for one of the sheet's; -1 beyond its edges.
    fn column(&self, k: i32) -> i32 {
        let (l, c, r) = self.across;
        let w = self.size.0;
        let u = if l + r == 0 {
            k.rem_euclid(c)
        } else if k < 0 || k >= w {
            return -1;
        } else if k < l {
            k
        } else if k >= w - r {
            l + c + k - (w - r)
        } else {
            l + (k - l) % c
        };
        u % self.img.w
    }
    /// Whether it repeats up and down without end.
    fn round(&self) -> bool {
        self.auto && self.speed.1 != 0.0 || self.down.0 + self.down.2 == 0 && self.size.1 > self.img.h
    }
    /// The same for rows; the middle repeats from the lower edge up. A picture
    /// behind the map goes on with its edge where our taller view passes it.
    fn row(&self, k: i32, near: bool) -> i32 {
        let (t, c, b) = self.down;
        let h = self.size.1;
        let round = self.round();
        let k = if round {
            k
        } else if near && !(0..h).contains(&k) {
            return -1;
        } else {
            k.clamp(0, h - 1)
        };
        let u = if k < t && !round {
            k
        } else if k >= h - b && !round {
            t + c + k - (h - b)
        } else {
            t + c - 1 - (h - b - 1 - k).rem_euclid(c)
        };
        u.rem_euclid(self.img.h)
    }
}
fn data16(l: &Value) -> Vec<u16> {
    l["data"].as_array().map_or(Vec::new(), |a| a.iter().map(|v| v.as_i64().unwrap_or(0) as u16).collect())
}
fn read(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(crate::base::games::resolve(p)).ok()?).ok()
}

/// Wall numbers: 1 shut on all sides, 2 top, 3 right, 4 bottom, 5 left,
/// 6 top and bottom, 7 left and right.  Sides count 0 up, 1 right, 2 down, 3 left.
/// 8 to 11 line slanting stairs and are never stood on (`stair`).
pub fn edge(wall: u8, side: usize) -> bool {
    match wall {
        0 => false,
        1 => true,
        2..=5 => side == wall as usize - 2,
        6 => side.is_multiple_of(2),
        7 => side % 2 == 1,
        8..=11 => true,
        _ => false,
    }
}
/// The tiles along slanting stairs (FFVI only): a step towards one goes on
/// slantwise, over the stairs.  10 lies above and 8 below stairs that rise to
/// the right, 11 above and 9 below those that rise to the left; from its other
/// two sides each is a wall (all sixteen ways measured in the original).
/// Answers the sideways and the up or down half of the step.
pub fn stair(wall: u8, dir: usize) -> Option<(usize, usize)> {
    match (wall, dir) {
        (8, 1) | (10, 0) => Some((1, 0)),
        (8, 2) | (10, 3) => Some((3, 2)),
        (9, 2) | (11, 1) => Some((1, 2)),
        (9, 3) | (11, 0) => Some((3, 0)),
        _ => None,
    }
}

pub fn read_objs(p: &Path) -> Vec<Obj> {
    fn walk(l: &Value, out: &mut Vec<Obj>) {
        let name = l["name"].as_str().unwrap_or("");
        let layer = if name.starts_with("Bottom") {
            0
        } else if name.starts_with("Ground") {
            1
        } else {
            2
        };
        for o in l["objects"].as_array().into_iter().flatten() {
            let mut b = Obj { id: o["id"].as_i64().unwrap_or(0) as i32, name: o["name"].as_str().unwrap_or("").into(), layer, ..Obj::default() };
            let f = |k: &str| js(o, k);
            b.x = (f("x") / 16.0).floor() as i32;
            b.y = (f("y") / 16.0).floor() as i32 - i32::from(!o["gid"].is_null());
            b.off = (f("x").rem_euclid(16.0), f("y").rem_euclid(16.0));
            b.w = (f("width") / 16.0).round() as i32;
            b.h = (f("height") / 16.0).round() as i32;
            b.ring = o["polyline"].is_null() && !o["polygon"].is_null();
            b.path = o[if b.ring { "polygon" } else { "polyline" }]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| (((f("x") + js(p, "x")) / 16.0).floor() as i32, ((f("y") + js(p, "y")) / 16.0).floor() as i32))
                .collect();
            for q in o["properties"].as_array().into_iter().flatten() {
                let k = q["name"].as_str().unwrap_or("").to_string();
                match &q["value"] {
                    Value::Bool(v) => {
                        b.num.insert(k, *v as i32);
                    }
                    Value::Number(v) => {
                        b.num.insert(k, v.as_f64().unwrap_or(0.0) as i32);
                    }
                    Value::String(s) => {
                        b.txt.insert(k, s.clone());
                    }
                    _ => {}
                }
            }
            b.kind = b.i("object_type");
            out.push(b);
        }
        for x in l["layers"].as_array().into_iter().flatten() {
            walk(x, out);
        }
    }
    let mut out = Vec::new();
    if let Some(v) = read(p) {
        walk(&v, &mut out);
    }
    out
}

impl Map {
    /// Folder of a map below `gamedata/map`.
    pub fn folder(d: &Data, id: i32) -> PathBuf {
        let a = d.s("map", id, "map_name").to_lowercase();
        let parts: Vec<&str> = a.split('_').collect();
        let group = parts[..parts.len().min(2)].join("_");
        d.root.join("map").join(group).join(a)
    }
    /// What each tile hides, and its mean colour.
    fn measure(&mut self) {
        (self.means, self.cover) = Default::default();
        for i in 0..self.cols * (self.sheet.h / 16) {
            let (sx, sy) = self.tile_at(i as u16);
            let (mut solid, mut seen, mut full) = (0, 0, 0);
            let mut sum = [0u32; 3];
            for y in 0..16 {
                for x in 0..16 {
                    let p = self.sheet.px[((sy + y) * self.sheet.w + sx + x) as usize];
                    seen += i32::from(p >> 24 > 0);
                    full += i32::from(p >> 24 >= 240);
                    if p >> 24 > 127 {
                        solid += 1;
                        for (k, v) in sum.iter_mut().enumerate() {
                            *v += p >> (16 - 8 * k) & 255;
                        }
                    }
                }
            }
            let n = (solid as u32).max(1);
            self.means.push(((solid as u32 * 255 / 256) << 24) | (sum[0] / n) << 16 | (sum[1] / n) << 8 | (sum[2] / n));
            self.cover.push(match (seen, full) {
                (0, _) => Cover::Clear,
                (_, 256) => Cover::Solid,
                _ => Cover::Mixed,
            });
        }
    }
    /// Shows a world in colours near the SNES game's, or in the original's.
    pub fn tone(&mut self, on: bool) {
        if !self.world || on == self.first.is_some() {
            return;
        }
        if on {
            self.first = Some(self.sheet.clone());
            self.sheet.px.iter_mut().for_each(|p| *p = tones::toned(*p));
        } else if let Some(first) = self.first.take() {
            self.sheet = first;
        }
        if let Some(sea) = &mut self.sea {
            sea.tone(on.then_some(tones::SEAS));
        }
        self.measure();
    }
    pub fn load(d: &Data, id: i32) -> Result<Map, String> {
        let dir = Map::folder(d, id);
        let t = read(&dir.join("tilemap.json")).ok_or(format!("map {id}: {} is missing", dir.display()))?;
        let ts = &t["tilesets"][0];
        let sheet = dir.parent().unwrap().join(ts["image"].as_str().unwrap_or("").to_lowercase());
        let file = sheet;
        let mut sheet = Img::load(&file).ok_or(format!("{} is missing", file.display()))?;
        // The tile sheets are stored bottom row first; turn them the right way up.
        sheet.flip_v();
        let glow = Glow::load(&file, &sheet);
        let (w, h) = (t["width"].as_i64().unwrap_or(1) as i32, t["height"].as_i64().unwrap_or(1) as i32);
        let cols = sheet.w / 16;
        let mut m = Map {
            id,
            dir: dir.clone(),
            w,
            h,
            wrap: d.i("map", id, "loop_type") == 3,
            world: d.is_world(id),
            cols,
            cover: Vec::new(),
            layers: Default::default(),
            water: Default::default(),
            anims: HashMap::new(),
            walls: Default::default(),
            terrain: Vec::new(),
            damage: Vec::new(),
            blocked_for: Vec::new(),
            encounter_cells: Vec::new(),
            objs: Vec::new(),
            far: Vec::new(),
            near: Vec::new(),
            range: (0, 0, w, h),
            sea: None,
            pool: None,
            looks: None,
            tuned: Default::default(),
            means: Vec::new(),
            backdrop: std::sync::atomic::AtomicU32::new(0xff000000),
            body: None,
            passage: Vec::new(),
            passage_tiles: Default::default(),
            reveal: Default::default(),
            sheet,
            first: None,
            glow,
        };
        m.measure();
        for x in ts["tiles"].as_array().into_iter().flatten() {
            let frames: Vec<(u16, u32)> = x["animation"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| (a["tileid"].as_i64().unwrap_or(0) as u16, a["duration"].as_i64().unwrap_or(1) as u32))
                .collect();
            if frames.len() > 1 {
                let total = frames.iter().map(|f| f.1).sum();
                m.anims.insert(x["id"].as_i64().unwrap_or(0) as u16, TileAnim { frames, total });
            }
        }
        m.walk_layers(d, &t, 1.0);
        // Tiles beyond the end of the sheet show nothing (FFV's map 492 has
        // water that names some).
        let known = m.cover.len();
        for t in m.layers.iter_mut().chain(m.water.iter_mut()).flatten() {
            if *t as usize > known {
                *t = 0;
            }
        }
        for i in 0..3 {
            if m.layers[i].is_empty() {
                m.layers[i] = vec![0; (w * h) as usize];
            }
        }
        if m.water.iter().any(|l| l.iter().any(|&t| t != 0)) {
            m.pool = Pool::load(&d.root.join("effect"));
        }
        if let Some(c) = read(&dir.join("collision.json")) {
            fn walls(l: &Value, m: &mut Map) {
                let n = l["name"].as_str().unwrap_or("");
                if let Some(i) = ["BottomCollision", "GroundCollision", "UpperCollision"].iter().position(|x| *x == n) {
                    m.walls[i] = data16(l).into_iter().map(|v| v as u8).collect();
                }
                for x in l["layers"].as_array().into_iter().flatten() {
                    walls(x, m);
                }
            }
            walls(&c, &mut m);
        }
        let bytes =
            |f: &str| -> Vec<Vec<u16>> { read(&dir.join(f)).map_or(Vec::new(), |v| v["layers"].as_array().into_iter().flatten().map(data16).collect()) };
        m.terrain = bytes("attribute.json").into_iter().next().unwrap_or_default().into_iter().map(|v| v as u8).collect();
        m.damage = bytes("damage.json").into_iter().next().unwrap_or_default().into_iter().map(|v| v as u8).collect();
        m.blocked_for = bytes("transportation.json").into_iter().map(|l| l.into_iter().map(|v| v as u8).collect()).collect();
        if let Some(v) = read(&dir.join("encount_grid.json")) {
            m.encounter_cells = v["cells"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| c.as_str().and_then(|s| s.parse().ok()).or(c.as_i64().map(|i| i as i32)).unwrap_or(0))
                .collect();
        }
        m.objs = read_objs(&dir.join("entity_default.json"));
        if let Some(o) = m.objs.iter().find(|o| o.kind() == 27 && o.w > 0 && o.h > 0) {
            m.range = (o.x.max(0), o.y.max(0), o.w.min(w - o.x.max(0)), o.h.min(h - o.y.max(0)));
            let (l, t, rw, rh) = m.range;
            for s in m.layers.iter_mut().chain(m.water.iter_mut()) {
                for (i, v) in s.iter_mut().enumerate() {
                    let (x, y) = (i as i32 % w, i as i32 / w);
                    if x < l || y < t || x >= l + rw || y >= t + rh {
                        *v = 0;
                    }
                }
            }
        }
        if let Some(v) = read(&dir.join("hidden_passage.json")) {
            m.read_passages(&v);
        }
        Ok(m)
    }
    fn walk_layers(&mut self, d: &Data, l: &Value, op: f32) {
        let name = l["name"].as_str().unwrap_or("");
        let op = op * l["opacity"].as_f64().unwrap_or(1.0) as f32;
        // "#aarrggbb", the colour around the map.
        for q in l["properties"].as_array().into_iter().flatten().filter(|q| q["name"] == "body_threshold") {
            self.body = q["value"].as_i64().map(|v| v as i32);
        }
        for q in l["properties"].as_array().into_iter().flatten().filter(|q| q["name"] == "backdrop") {
            if let Some(c) = q["value"].as_str().and_then(|v| u32::from_str_radix(v.trim_start_matches('#'), 16).ok()) {
                self.backdrop.store(c | 0xff000000, std::sync::atomic::Ordering::Relaxed);
            }
        }
        match l["type"].as_str().unwrap_or("") {
            "tilelayer" => {
                if let Some(i) = ["BottomLayer", "GroundLayer", "UpperLayer", "CeilLayer"].iter().position(|x| *x == name) {
                    self.layers[i] = data16(l);
                    let own = l["properties"].as_array().into_iter().flatten().find(|q| q["name"] == "pal_anim_speed");
                    if let (Some(g), Some(v)) = (&mut self.glow, own.and_then(|q| q["value"].as_f64())) {
                        g.speed[i] = v as f32;
                    }
                } else if let Some(i) = ["BottomWater", "GroundWater", "UpperWater"].iter().position(|x| *x == name) {
                    self.water[i] = data16(l);
                }
            }
            "group" if name == "WaterGroup" => self.looks = Some([true, false].map(|b| Look::read(&l["properties"], b, d.ways.dims_water))),
            // The worlds' sea: its light map and colours are the map's own.
            "imagelayer" if name.starts_with("FarBG") && l["image"].as_str().is_some_and(|i| i.to_lowercase().contains("water_controller")) => {
                self.sea = Sea::load(&d.root.join("map").join("far"), l["image"].as_str().unwrap_or(""), &l["properties"]);
            }
            "imagelayer" => {
                if let Some(p) = Pane::read(&d.root.join("map").join("far"), l, name) {
                    if name.starts_with("Near") { &mut self.near } else { &mut self.far }.push(p);
                }
            }
            _ => {}
        }
        for x in l["layers"].as_array().into_iter().flatten() {
            self.walk_layers(d, x, op);
        }
    }
    /// Marks the hidden passages: each run of joined places is one passage,
    /// and the passage tiles just beside one (the wall it goes through) go
    /// with it.
    fn read_passages(&mut self, v: &Value) {
        fn cells(l: &Value, out: &mut Vec<bool>) {
            if l["type"] == "tilelayer" {
                for (i, x) in data16(l).into_iter().enumerate() {
                    if x != 0 && i < out.len() {
                        out[i] = true;
                    }
                }
            }
            for x in l["layers"].as_array().into_iter().flatten() {
                cells(x, out);
            }
        }
        let n = (self.w * self.h) as usize;
        let mut hid = vec![false; n];
        cells(v, &mut hid);
        if !hid.contains(&true) {
            return;
        }
        // The two-picture tiles that lie in a passage draw it; ones that keep
        // changing quickly (water) are left alone.
        for l in &self.layers {
            for (i, &t) in l.iter().enumerate() {
                let Some(t) = t.checked_sub(1) else { continue };
                if hid.get(i) == Some(&true) && self.anims.get(&t).is_some_and(|a| a.frames.len() == 2 && a.frames[0].1 >= 100) {
                    self.passage_tiles.insert(t);
                }
            }
        }
        self.passage = vec![0; n];
        let mut next = 0u16;
        for s in 0..n {
            if !hid[s] || self.passage[s] != 0 {
                continue;
            }
            next += 1;
            let mut todo = vec![s];
            self.passage[s] = next;
            while let Some(i) = todo.pop() {
                let (x, y) = ((i as i32) % self.w, (i as i32) / self.w);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(j) = self.idx(x + dx, y + dy) {
                        if hid[j] && self.passage[j] == 0 {
                            self.passage[j] = next;
                            todo.push(j);
                        }
                    }
                }
            }
        }
        for i in 0..n {
            if hid[i] || !self.layers.iter().any(|l| l.get(i).and_then(|t| t.checked_sub(1)).is_some_and(|t| self.passage_tiles.contains(&t))) {
                continue;
            }
            let (x, y) = ((i as i32) % self.w, (i as i32) / self.w);
            let near = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)]
                .iter()
                .find_map(|(dx, dy)| self.idx(x + dx, y + dy).filter(|&j| hid[j]).map(|j| self.passage[j]));
            self.passage[i] = near.unwrap_or(0);
        }
    }
    /// Rows of a figure's picture that nearly solid tiles cover here; what is
    /// above them, the original draws after those tiles.
    pub fn body_rows(&self, low: bool, h: i32) -> i32 {
        self.body.unwrap_or(if low { h / 4 } else { body_rows(h) }).clamp(0, h)
    }
    /// Whether a layer is wholly solid at a dot of the map as it is drawn.
    /// Tiles meant to let heads show over them have a slightly lower alpha
    /// (mostly 252).
    pub fn solid_dot(&self, n: usize, x: i32, y: i32, ms: u32, open: &dyn Fn(i32, i32) -> i32, by: &Slide) -> bool {
        let (x, y) = (x + by.at.0.floor() as i32, y - by.at.1.floor() as i32);
        let x = if by.v.0 != 0.0 { x.rem_euclid(self.w * 16) } else { x };
        let y = if by.v.1 != 0.0 { y.rem_euclid(self.h * 16) } else { y };
        let (tx, ty) = (x.div_euclid(16), y.div_euclid(16));
        let Some(i) = self.idx(tx, ty) else { return false };
        let Some(&t) = self.layers[n].get(i) else { return false };
        if self.opened(t, i) {
            return false;
        }
        let Some(t) = self.shown(t, ms, tx, ty, open) else { return false };
        match self.cover.get(t as usize) {
            Some(Cover::Solid) => true,
            Some(Cover::Mixed) => {
                let (sx, sy) = self.tile_at(t);
                self.sheet.px[((sy + y.rem_euclid(16)) * self.sheet.w + sx + x.rem_euclid(16)) as usize] >> 24 == 255
            }
            _ => false,
        }
    }
    /// The hidden passage a place is in (0 none).
    pub fn passage_at(&self, x: i32, y: i32) -> u16 {
        self.idx(x, y).and_then(|i| self.passage.get(i)).copied().unwrap_or(0)
    }
    /// Where a tile is on the (upright) sheet: numbered left to right, top to bottom.
    fn tile_at(&self, t: u16) -> (i32, i32) {
        let t = t as i32;
        ((t % self.cols) * 16, (t / self.cols) * 16)
    }
    pub fn norm(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if self.wrap {
            Some((x.rem_euclid(self.w), y.rem_euclid(self.h)))
        } else {
            (x >= 0 && y >= 0 && x < self.w && y < self.h).then_some((x, y))
        }
    }
    pub fn idx(&self, x: i32, y: i32) -> Option<usize> {
        self.norm(x, y).map(|(x, y)| (y * self.w + x) as usize)
    }
    pub fn terrain_at(&self, x: i32, y: i32) -> i32 {
        self.idx(x, y).and_then(|i| self.terrain.get(i)).map_or(0, |&v| v as i32)
    }
    fn wall_kind(&self, x: i32, y: i32, layer: u8) -> u8 {
        let Some(i) = self.idx(x, y) else { return 1 };
        let w = &self.walls[layer as usize];
        if w.is_empty() {
            // Maps with a single wall layer use it for everybody.
            return match self.walls.iter().find(|w| !w.is_empty()) {
                Some(w) => w.get(i).copied().unwrap_or(1),
                None => 0,
            };
        }
        w.get(i).copied().unwrap_or(1)
    }
    pub fn wall(&self, x: i32, y: i32, layer: u8) -> bool {
        matches!(self.wall_kind(x, y, layer), 1 | 8..=11)
    }
    /// Whether a step runs onto slanting stairs, and which way they lead.
    pub fn stairs(&self, x: i32, y: i32, dir: usize, layer: u8) -> Option<(usize, usize)> {
        use crate::world::map::{DX, DY};
        stair(self.wall_kind(x + DX[dir], y + DY[dir], layer), dir)
    }
    /// Whether a step in a direction runs into a wall or a closed edge.
    pub fn step_blocked(&self, x: i32, y: i32, dir: usize, layer: u8) -> bool {
        use crate::world::map::{DX, DY};
        let to = self.wall_kind(x + DX[dir], y + DY[dir], layer);
        let from = self.wall_kind(x, y, layer);
        edge(to, (dir + 2) % 4) || (!matches!(from, 1 | 8..=11) && edge(from, dir))
    }
    pub fn hurts(&self, x: i32, y: i32) -> bool {
        self.idx(x, y).and_then(|i| self.damage.get(i)).is_some_and(|&v| v != 0)
    }
    pub fn blocked_for(&self, x: i32, y: i32, ride: i32) -> bool {
        let Some(i) = self.idx(x, y) else { return true };
        self.blocked_for.get(ride as usize - 1).and_then(|l| l.get(i)).copied().unwrap_or(0) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::{edge, stair};
    /// Measured in FFVI's original: each stair tile turns two of the four
    /// steps onto the stairs, and is a wall to the other two.
    #[test]
    fn stairs_turn_the_step() {
        let ways: Vec<_> = (8..=11).map(|w| [0, 1, 2, 3].map(|d| stair(w, d))).collect();
        let (ur, dl, dr, ul) = (Some((1, 0)), Some((3, 2)), Some((1, 2)), Some((3, 0)));
        assert_eq!(ways, [[None, ur, dl, None], [None, None, dr, ul], [ur, None, None, dl], [ul, dr, None, None]]);
        assert!((8..=11).all(|w| (0..4).all(|d| edge(w, d))));
        assert!((0..8).all(|w| (0..4).all(|d| stair(w, d).is_none())));
    }
}
