//! FFVI's worlds: seen through a tilted camera on foot, and from the deck of
//! an airship that turns, climbs and banks.
//!
//! The original films the flat map with a camera that turns with the ship and
//! lays that picture on eleven strips, each bent a degree or more further
//! down, which a second camera looks at.  All numbers here were written down
//! from the running game (driver orders `bird` and `birdlog`, 2026-12-25).
//! Its units are half map dots; here everything is in map dots of the view
//! from the air. On foot the ground is laid wider (`WIDE_AFOOT`).
use crate::draw::gfx::{blend, Img, Opt};
use crate::world::bird::Sky;
use crate::world::map::{Map, Moment};

/// The camera's distance from its point.
const DISTANCE: f32 = 155.885;
/// How much wider the ground is laid on foot: 1280 units show 467.2 dots of the
/// map (2.74 each); from the air 1560 show 780, whatever the height.
const WIDE_AFOOT: f32 = 1280.0 / (480.0 * 0.9734) / 2.0;
/// See `Lens::film`: on foot, and from the ship (some scenes film 540).
const FILM: (f32, f32) = (270.0, 360.0);
/// Looking down on foot, and from the ship.
const PITCH_WALK: f32 = 70.0;
const PITCH_AIR: f32 = 35.0;
/// Degrees of view on the ground and high up.
const FOV: (f32, f32) = (35.0, 60.0);
/// Length and slope (in steps of `Lens::bend`) of the strips ahead of the camera's point;
/// behind it the ground is level.
const STRIPS: [(f32, f32); 10] =
    [(45.0, 1.0), (45.0, 2.0), (22.5, 3.0), (22.5, 4.0), (11.25, 5.0), (11.25, 6.0), (5.625, 7.0), (5.625, 8.0), (5.625, 9.0), (5.625, 10.0)];
/// On foot the camera's point lies a tile ahead of the party (map dots), whose
/// feet stand in the middle of its tile (logged: 43.836 units, 2.74 to a dot).
pub const AFOOT: f32 = 16.0;
/// The ship's spot on the ground lies so far behind the camera's point, and
/// the ship hangs above it by the first number, and so much more high up.
pub const BEHIND: f32 = 16.0;
/// A chocobo runs so far behind the point (logged: 96 units).
pub const BIRD_BEHIND: f32 = 48.0;
const HANGS: (f32, f32) = (12.0, 24.0);
/// Banking: degrees and degrees a second.  Looking up while climbing and down
/// while sinking: degrees a second and how far (the last two as seen).
const BANK: f32 = 5.0;
const LOOK_PACE: f32 = 20.0;
const LOOK_UP: f32 = 20.0;
const LOOK_DOWN: f32 = 16.0;

/// Where the ship heads and how high it is, and what a scene has it do.
#[derive(Clone, Default)]
pub struct Flight {
    /// Degrees; 0 is north, 90 west.
    pub heading: f32,
    /// 0 low, 1 high.
    pub alt: f32,
    /// The camera's own rise, in map dots.
    pub rise: f32,
    pub bank: f32,
    pub look: f32,
    /// 0 on foot, 1 from the ship, and where that is going.
    pub up: f32,
    pub up_to: f32,
    /// A change under way: seconds gone, seconds in all, from, to.
    pub turn: Option<(f32, f32, f32, f32)>,
    pub climb: Option<(f32, f32, f32, f32)>,
    pub lift: Option<(f32, f32, f32, f32)>,
    /// Flying on: seconds left, right and ahead in tiles a second.
    pub go: Option<(f32, f32, f32)>,
    /// Flown by hand: how fast it turns (degrees) and climbs, each sixtieth
    /// of a second.
    pub spin: f32,
    pub rising: f32,
    /// A chocobo's stride under way: tiles a second right and down, seconds left.
    pub hop: (f32, f32, f32),
    /// Landing and taking off: 1 when the view has swung overhead.
    pub tip: f32,
}

/// Looking down on landing, in degrees (logged; the swing takes a second).
const OVERHEAD: f32 = 82.8;
/// Sinking to land, in heights a second (0.02 a frame).
pub const SINK: f32 = 1.2;

/// The pace flown by hand, in tiles a second (logged: 533 dots a second).
pub const BY_HAND: f32 = 33.3;
impl Flight {
    /// One frame flown by hand: -1 to 1 for turning left and for climbing,
    /// and whether it goes ahead.  The original counts in frames: the turn
    /// builds up by 0.2 degrees to 2 and fades by 0.1, the climb by 0.005 to
    /// 0.02 and fades by 0.00125.  Returns the way gone in tiles.
    pub fn steer(&mut self, left: f32, higher: f32, ahead: bool, dt: f32) -> (f32, f32) {
        let k = dt * 60.0;
        self.turn(left, k);
        drive(&mut self.rising, higher, (0.005, 0.02, 0.00125), k);
        let was = self.alt;
        self.alt = (self.alt + self.rising * k).clamp(0.0, 1.0);
        if self.alt == was {
            self.rising = 0.0;
        }
        self.lean(ahead, left, self.alt - was, dt);
        if !ahead {
            return (0.0, 0.0);
        }
        let (s, c) = self.heading.to_radians().sin_cos();
        (-s * BY_HAND * dt, -c * BY_HAND * dt)
    }
}

/// Something that builds up while a button is held and fades after: how fast
/// and how far, by sixtieths of a second.
fn drive(v: &mut f32, to: f32, (add, most, fade): (f32, f32, f32), k: f32) {
    if to != 0.0 {
        *v = (*v + to * add * k).clamp(-most, most);
    } else {
        *v = v.signum() * (v.abs() - fade * k).max(0.0);
    }
}

/// A chocobo's pace, in tiles a second (logged: about 120 dots a second).
const ON_A_BIRD: f32 = 7.5;
impl Flight {
    fn turn(&mut self, left: f32, k: f32) {
        drive(&mut self.spin, left, (0.2, 2.0, 0.1), k);
        self.heading = (self.heading + self.spin * k).rem_euclid(360.0);
    }
    /// One frame on a chocobo: it turns like the ship, without banking, and
    /// runs in strides of a tile, each straight to its end
    /// (`FieldPlayerKeyGroundBirdController`). Returns the way gone in tiles.
    pub fn run(&mut self, left: f32, ahead: bool, dt: f32) -> (f32, f32) {
        self.turn(left, dt * 60.0);
        if self.hop.2 <= 0.0 && ahead {
            let (x, y) = self.ahead();
            self.hop = (x * ON_A_BIRD, y * ON_A_BIRD, 1.0 / ON_A_BIRD);
        }
        let t = dt.min(self.hop.2);
        self.hop.2 -= t;
        (self.hop.0 * t, self.hop.1 * t)
    }
}

fn run(job: &mut Option<(f32, f32, f32, f32)>, v: &mut f32, dt: f32) -> f32 {
    let Some((t, secs, from, to)) = job else { return 0.0 };
    *t += dt;
    let k = if *secs > 0.0 { (*t / *secs).min(1.0) } else { 1.0 };
    *v = *from + (*to - *from) * k;
    let way = *to - *from;
    if k >= 1.0 {
        *job = None;
    }
    way
}

impl Flight {
    /// The way ahead on the map (x right, y down), one tile long.
    pub fn ahead(&self) -> (f32, f32) {
        let (s, c) = self.heading.to_radians().sin_cos();
        (-s, -c)
    }
    /// One frame on; how far the ship moves, in tiles.
    pub fn step(&mut self, dt: f32) -> (f32, f32) {
        let pace = dt;
        self.up += (self.up_to - self.up).clamp(-pace, pace);
        let turning = run(&mut self.turn, &mut self.heading, dt);
        let climbing = run(&mut self.climb, &mut self.alt, dt);
        run(&mut self.lift, &mut self.rise, dt);
        let mut moved = (0.0, 0.0);
        if let Some((left, right, ahead)) = &mut self.go {
            let t = dt.min(*left);
            let (ax, ay) = {
                let (s, c) = self.heading.to_radians().sin_cos();
                (-s, -c)
            };
            // Right of the way ahead.
            moved = ((ax * *ahead - ay * *right) * t, (ay * *ahead + ax * *right) * t);
            *left -= dt;
            if *left <= 0.0 {
                self.go = None;
            }
        }
        self.lean(moved != (0.0, 0.0), turning, climbing, dt);
        moved
    }
    /// Banks into a turn and looks along a climb, but only under way.
    pub fn lean(&mut self, under_way: bool, turning: f32, climbing: f32, dt: f32) {
        let sign = |v: f32| {
            if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            }
        };
        let bank = if under_way { sign(turning) * BANK } else { 0.0 };
        self.bank += (bank - self.bank).clamp(-BANK * dt, BANK * dt);
        let look = if !under_way || climbing == 0.0 {
            0.0
        } else if climbing > 0.0 {
            -LOOK_UP
        } else {
            LOOK_DOWN
        };
        self.look += (look - self.look).clamp(-LOOK_PACE * dt, LOOK_PACE * dt);
    }
    pub fn lens(&self) -> Lens {
        let up = self.up * self.up * (3.0 - 2.0 * self.up);
        let mix = |a: f32, b: f32| a + (b - a) * up;
        let (pitch, fov) = (mix(PITCH_WALK, PITCH_AIR) + self.look, mix(FOV.1, FOV.0 + (FOV.1 - FOV.0) * self.alt));
        let film = mix(FILM.0, FILM.1);
        Lens {
            film,
            ..Lens::new(pitch + (OVERHEAD - pitch) * self.tip, fov + (FOV.1 - fov) * self.tip, self.rise, self.bank, self.heading * up, mix(WIDE_AFOOT, 1.0))
        }
    }
    /// How high the ship hangs, in map dots.
    pub fn hangs(&self) -> f32 {
        (HANGS.0 + HANGS.1 * self.alt) * self.up
    }
}

/// A flight as the original flies it: seconds, place in tiles, heading,
/// height and the camera's rise, at the times where they bend. A ride (Serpent
/// Trench, mine cart) also has how far its camera tilts from the usual.
pub struct Path(pub &'static [(f32, f32, f32, f32, f32, f32)], pub &'static [(f32, f32)]);
impl Path {
    /// A ride's tilt so many seconds in; none for the airship, which leans
    /// into its turns and climbs instead.
    pub fn look(&self, t: f32) -> Option<f32> {
        let i = self.1.iter().position(|k| k.0 > t).unwrap_or(self.1.len());
        let (a, b) = (self.1.get(i.max(1) - 1)?, self.1.get(i).or(self.1.last())?);
        Some(a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0))
    }
    pub fn secs(&self) -> f32 {
        self.0.last().map_or(0.0, |k| k.0)
    }
    /// Place, heading, height and rise so many seconds in.
    pub fn at(&self, t: f32) -> (f32, f32, f32, f32, f32) {
        let i = self.0.iter().position(|k| k.0 > t).unwrap_or(self.0.len() - 1).max(1);
        let (a, b) = (self.0[i - 1], self.0[i]);
        let k = ((t - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0);
        let m = |x: f32, y: f32| x + (y - x) * k;
        (m(a.1, b.1), m(a.2, b.2), m(a.3, b.3), m(a.4, b.4), m(a.5, b.5))
    }
}

/// The camera that looks at the bent ground.
pub struct Lens {
    sin: f32,
    cos: f32,
    /// height and place (ahead of its point, so negative)
    y: f32,
    z: f32,
    focal: f32,
    /// The haze's height at the camera's point, and for each dot ahead.
    haze: (f32, f32),
    /// No sky to be seen: the ground fills the picture.
    on: bool,
    roll: (f32, f32),
    head: (f32, f32),
    /// For each row, two above the picture first: how far ahead the ground
    /// lies and how many map dots one dot across spans.
    rows: Vec<Option<(f32, f32)>>,
    /// Degrees each strip bends further than the last: 1 high up and on foot,
    /// 6 low down (`BirdViewController.UpdateBirdMeshes`, by the lens).
    bend: f32,
    /// How much wider than its figures the ground is laid.
    pub wide: f32,
    /// Map dots from top to bottom of the flat picture the original films first
    /// (it is 16:9): the sun on the sea has its place in that.
    film: f32,
    /// How many rows the picture has.
    tall: i32,
}
/// The farthest a row reaches, in map dots: while the camera tips a row can
/// look almost along the ground, and the sea is worked out as far as that.
const FAR: f32 = 2000.0;
/// Rows above and below the picture that a leaning camera also needs.
const SPARE: i32 = 24;
const ROWS: i32 = 240;

impl Lens {
    fn new(pitch: f32, fov: f32, rise: f32, bank: f32, heading: f32, wide: f32) -> Lens {
        let (sin, cos) = pitch.to_radians().sin_cos();
        let l = Lens {
            sin,
            cos,
            y: DISTANCE * sin + rise,
            z: -DISTANCE * cos,
            focal: 90.0 / (fov.to_radians() / 2.0).tan(),
            haze: {
                let k = ((pitch - PITCH_AIR) / (PITCH_WALK - PITCH_AIR)).clamp(0.0, 1.0);
                (0.5 + (60.0 - fov) * 0.0056 - 0.1667 * k, (1.0 / 360.0) * (1.0 - k) + (0.9734 / 270.0) * k)
            },
            on: pitch > 62.0,
            roll: bank.to_radians().sin_cos(),
            head: heading.to_radians().sin_cos(),
            rows: Vec::new(),
            bend: 6.0 - 5.0 * ((fov - FOV.0) / (FOV.1 - FOV.0)).clamp(0.0, 1.0),
            wide,
            film: 0.0,
            tall: 0,
        };
        l.sized(ROWS)
    }
    /// The same view on a picture of so many rows: more is seen above and below.
    pub fn sized(mut self, tall: i32) -> Lens {
        if self.tall != tall {
            self.tall = tall;
            self.rows = (-SPARE..tall + SPARE)
                .map(|r| {
                    self.meet((tall / 2) as f32 - (r as f32 + 0.5)).map(|(u, k)| {
                        let near = (FAR / u.max(1.0)).min(1.0) / self.wide;
                        (u * near, k * near)
                    })
                })
                .collect();
        }
        self
    }
    /// Where the ray through a row (counted up from the middle) meets the ground.
    fn meet(&self, up: f32) -> Option<(f32, f32)> {
        let a = up / self.focal;
        let (dy, dz) = (-self.sin + a * self.cos, self.cos + a * self.sin);
        if dy < 0.0 {
            let t = -self.y / dy;
            let z = self.z + t * dz;
            if z <= 0.0 {
                return Some((z, t / self.focal));
            }
        }
        let (mut y0, mut z0, mut u0) = (0.0f32, 0.0f32, 0.0f32);
        for (len, slope) in STRIPS {
            let (s, c) = (slope * self.bend).to_radians().sin_cos();
            // self + t (dy,dz) = (y0,z0) + w (-s,c)
            let det = -dy * c - dz * s;
            if det.abs() > 1e-9 {
                let (ry, rz) = (y0 - self.y, z0 - self.z);
                let t = (-ry * c - rz * s) / det;
                let w = (dy * rz - dz * ry) / -det;
                let w = if (z0 + w * c - self.z - t * dz).abs() < 0.01 { w } else { -w };
                // On foot the last strip goes on past the picture's top.
                let len = if slope == 10.0 && self.on { f32::MAX } else { len };
                if t > 0.0 && (0.0..=len).contains(&w) {
                    return Some((u0 + w, t / self.focal));
                }
            }
            y0 -= s * len;
            z0 += c * len;
            u0 += len;
        }
        None
    }
    /// The ground's height and place so far ahead.
    fn ground(&self, u: f32) -> (f32, f32) {
        if u <= 0.0 {
            return (0.0, u);
        }
        let (mut y, mut z, mut left) = (0.0, 0.0, u);
        for (len, slope) in STRIPS {
            let (s, c) = (slope * self.bend).to_radians().sin_cos();
            let w = left.min(len);
            y -= s * w;
            z += c * w;
            left -= w;
            if left <= 0.0 {
                break;
            }
            if slope == 10.0 {
                y -= s * left;
                z += c * left;
            }
        }
        (y, z)
    }
    /// The first row (of the level picture) that shows ground.
    pub fn horizon(&self) -> i32 {
        self.rows.iter().position(|r| r.is_some()).map_or(self.tall, |r| r as i32 - SPARE)
    }
    /// An offset on the map (x right, y down) as ahead and to the right.
    fn turned(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (s, c) = self.head;
        (-dx * s - dy * c, dx * c - dy * s)
    }
    /// Where a spot on the map shows, given from the camera's point in map
    /// dots, raised by `lift` along the picture; and its size there.
    pub fn project(&self, dx: f32, dy: f32, lift: f32, w: i32) -> Option<(f32, f32, f32)> {
        let (u, side) = self.turned(dx, dy);
        if u * self.wide > if self.on { 260.0 } else { 180.0 } {
            return None;
        }
        // Behind the ground's bend (`estimated`: hidden there).
        let (y, z) = self.ground(u * self.wide);
        let (ry, rz) = (y - self.y, z - self.z);
        let up = (ry * self.cos + rz * self.sin) * self.focal / (rz * self.cos - ry * self.sin).max(8.0);
        if u > 0.0 && self.meet(up).is_some_and(|m| m.0 + 12.0 < u * self.wide) {
            return None;
        }
        self.place(u, side, lift, w)
    }
    /// The same for a spot so far ahead and to the right.
    pub fn place(&self, u: f32, side: f32, lift: f32, w: i32) -> Option<(f32, f32, f32)> {
        let (y, z) = self.ground(u * self.wide);
        let (ry, rz) = (y - self.y, z - self.z);
        let depth = -ry * self.sin + rz * self.cos;
        if depth < 8.0 {
            return None;
        }
        let up = ry * self.cos + rz * self.sin + lift;
        let k = self.focal / depth;
        let (px, py) = (side * self.wide * k, up * k);
        // The camera leans, so the picture leans the other way.
        let (s, c) = self.roll;
        let (qx, qy) = (px * c + py * s, -px * s + py * c);
        Some((w as f32 / 2.0 + qx, (self.tall / 2) as f32 - qy, k))
    }
    /// What a dot of the picture shows: how far ahead and to the right the ground
    /// lies there; above it, the dot's place across the sky. And the row it is of.
    #[inline]
    fn seen(&self, x: i32, y: i32, (w, h): (i32, i32)) -> (Result<(f32, f32), f32>, usize) {
        let (vx, vy) = (x as f32 + 0.5 - w as f32 / 2.0, (h / 2) as f32 - (y as f32 + 0.5));
        let (rs, rc) = self.roll;
        let level = rs.abs() < 1e-4;
        let (px, py) = if level { (vx, vy) } else { (vx * rc - vy * rs, vx * rs + vy * rc) };
        let r = ((h / 2) as f32 - py - 0.5 + SPARE as f32).max(0.0);
        let i = (r as usize).min(self.rows.len() - 2);
        let f = if level { 0.0 } else { r - i as f32 };
        match (self.rows[i], self.rows[i + 1]) {
            (Some(a), Some(b)) => (Ok((a.0 + (b.0 - a.0) * f, px * (a.1 + (b.1 - a.1) * f))), i),
            _ => (Err(px), i),
        }
    }
    /// Lays a picture on the ground, the middle of its lower edge on that spot of
    /// the map: what isn't made to stand up in this view is filmed with the map.
    pub fn lay(&self, dst: &mut Img, s: &Img, (rx, ry, rw, rh): (i32, i32, i32, i32), (dx, dy): (f32, f32), o: Opt, sky: Option<&Sky>) {
        let half = rw as f32 / 2.0;
        let corners = [(-half, 0.0), (half, 0.0), (-half, -rh as f32), (half, -rh as f32)].map(|(x, y)| self.project(dx + x, dy + y, 0.0, dst.w));
        let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        if corners.iter().all(|c| c.is_none()) {
            return;
        }
        for c in corners {
            // (partly behind the bend or beside the camera: looked for everywhere)
            let (from, to) = c.map_or(((0.0, 0.0), (dst.w as f32, dst.h as f32)), |(x, y, _)| ((x, y), (x, y)));
            (a, b) = ((a.0.min(from.0), a.1.min(from.1)), (b.0.max(to.0), b.1.max(to.1)));
        }
        let (hs, hc) = self.head;
        for y in (a.1 as i32 - 2).max(0)..(b.1 as i32 + 3).min(dst.h) {
            for x in (a.0 as i32 - 2).max(0)..(b.0 as i32 + 3).min(dst.w) {
                let (Ok((u, side)), _) = self.seen(x, y, (dst.w, dst.h)) else { continue };
                let px = (side * hc - u * hs - dx + half).floor() as i32;
                let py = (rh as f32 - side * hs - u * hc - dy).floor() as i32;
                if px < 0 || py < 0 || px >= rw || py >= rh {
                    continue;
                }
                let dot = s.px[((ry + py) * s.w + rx + if o.flip { rw - 1 - px } else { px }) as usize];
                let a = ((dot >> 24) * o.alpha) >> 8;
                let fog = sky.map_or(0, |s| self.fog(s, u));
                let fa = fog >> 24;
                let at = &mut dst.px[(y * dst.w + x) as usize];
                *at = blend(*at, blend(dot, fog, fa + (fa >> 7)), a + (a >> 7));
            }
        }
    }
    fn fog(&self, sky: &Sky, u: f32) -> u32 {
        let (near, ahead) = sky.thick.unwrap_or(self.haze);
        sky.haze(near + ahead * u)
    }
    /// The haze over what stands so far ahead: its colour and how much of it.
    pub fn haze(&self, sky: &Sky, u: f32) -> (u32, u32) {
        let fog = self.fog(sky, u);
        (fog | 0xff000000, (fog >> 24) + (fog >> 31))
    }
    /// How far ahead a place on the map lies, to draw far ones first.
    pub fn depth(&self, dx: f32, dy: f32) -> f32 {
        self.turned(dx, dy).0
    }

    /// Paints sky and ground.  `at` is the camera's point on the map in dots.
    pub fn paint(
        &self,
        dst: &mut Img,
        m: &Map,
        sky: Option<&Sky>,
        at: (f32, f32),
        Moment { ms, time, rough }: Moment,
        open: &(dyn Fn(i32, i32) -> i32 + Sync),
    ) {
        let (w, h) = (dst.w, dst.h);
        let half = w as f32 / 2.0 + SPARE as f32;
        let far = self.rows.iter().flatten().map(|(u, k)| u.hypot(k * half)).fold(0.0, f32::max);
        let sea = m.sea_round(at, far, time, rough);
        let sea = sea.as_ref();
        let (mw, mh) = ((m.w * 16).max(16), (m.h * 16).max(16));
        let nothing = m.backdrop.load(std::sync::atomic::Ordering::Relaxed);
        let horizon = self.horizon();
        let haze: Vec<u32> = (0..self.rows.len() as i32).map(|r| sky.zip(self.rows[r as usize]).map_or(0, |(s, (u, _))| self.fog(s, u))).collect();
        let (hs, hc) = self.head;
        let line = |y: i32, row: &mut [u32]| {
            let mut last = (i32::MIN, i32::MIN, [u16::MAX; 3]);
            for (x, p) in row.iter_mut().enumerate() {
                let (u, side, i) = match self.seen(x as i32, y, (w, h)) {
                    (Ok((u, side)), i) => (u, side, i),
                    (Err(px), i) => {
                        *p = sky.map_or(0xff0070c0, |s| s.above(px, i as i32 - SPARE - horizon));
                        continue;
                    }
                };
                let wx = (at.0 + side * hc - u * hs).floor() as i32;
                let wy = (at.1 - side * hs - u * hc).floor() as i32;
                let place = (wx, wy);
                let (wx, wy) = (wx.rem_euclid(mw), wy.rem_euclid(mh));
                let (tx, ty) = (wx >> 4, wy >> 4);
                if (tx, ty) != (last.0, last.1) {
                    last = (tx, ty, m.stack(tx, ty, ms, open));
                }
                let c = m.dot(&last.2, wx, wy, false, ms, || {
                    sea.map_or(nothing, |s| s.dot(place.0, place.1, s.sun(0.5 + side / (self.film * 16.0 / 9.0), 0.5 + u / self.film)))
                });
                let fog = haze[i];
                let fa = fog >> 24;
                *p = if fa > 0 { blend(c, fog, fa + (fa >> 7)) } else { c };
            }
        };
        crate::draw::water::strips(&mut dst.px, w as usize, |y0, part| {
            for (j, row) in part.chunks_mut(w as usize).enumerate() {
                line(y0 + j as i32, row);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The horizon and the ship's place against the original's own numbers:
    /// the ground ends on row 65 of 180 from high up with the camera raised
    /// 50 dots; the ship's middle hangs at height 29.5, 4.7 ahead.
    #[test]
    fn as_the_original() {
        let f = Flight { alt: 1.0, up: 1.0, up_to: 1.0, rise: 50.0, ..Flight::default() };
        let l = f.lens();
        assert!((l.horizon() - 30 - 65).abs() <= 1, "horizon {}", l.horizon() - 30);
        // On a chocobo or low down it ends on row 39 (case `chocobo-ride`).
        let ride = Flight { up: 1.0, up_to: 1.0, ..Flight::default() }.lens();
        assert!((ride.horizon() - 30 - 39).abs() <= 1, "horizon low down {}", ride.horizon() - 30);
        let low = Flight { alt: 1.0, up: 1.0, up_to: 1.0, ..Flight::default() }.lens();
        let (_, y, _) = low.place(-BEHIND, 0.0, f.hangs(), 320).unwrap();
        // The same worked out by hand from height 29.49, 4.66 ahead.
        let (ry, rz) = (29.49 - low.y, 4.66 - low.z);
        let k = low.focal / (-ry * low.sin + rz * low.cos);
        assert!((y - (120.0 - (ry * low.cos + rz * low.sin) * k)).abs() < 0.5, "ship at {y}");
        // No row reaches farther than the sea can be worked out, however the
        // camera tips on taking off.
        for tip in 0..=1000 {
            let l = Flight { up: 1.0, up_to: 1.0, tip: tip as f32 / 1000.0, ..Flight::default() }.lens();
            assert!(
                l.rows.iter().flatten().all(|r| r.0 < FAR + 1.0 && r.1 * 200.0 <= 2.0 * FAR),
                "tip {tip} {:?}",
                l.rows.iter().flatten().map(|r| r.0.max(r.1 * 200.0)).fold(0.0, f32::max)
            );
        }
        // A row's ground projects back onto that row.
        for r in [100, 130, 200] {
            let (u, _) = low.rows[(r + SPARE) as usize].unwrap();
            let (_, y, _) = low.place(u, 0.0, 0.0, 320).unwrap();
            assert!((y - r as f32 - 0.5).abs() < 0.1, "row {r} back at {y}");
        }
    }
}
