//! What an effect file holds: particle systems, shapes, pictures, movements, and what they do to a figure.
use super::*;

pub(super) struct Burst {
    pub(super) time: f32,
    pub(super) count: Curve,
    pub(super) cycles: i32,
    pub(super) gap: f32,
    pub(super) chance: f32,
}
pub(super) struct Shape {
    pub(super) kind: i32,
    pub(super) angle: f32,
    pub(super) length: f32,
    pub(super) thick: f32,
    pub(super) donut: f32,
    pub(super) radius: f32,
    pub(super) pos: V3,
    pub(super) rot: Q,
    pub(super) scale: V3,
    pub(super) align: bool,
    pub(super) any: f32,
    pub(super) round: f32,
    pub(super) jitter: f32,
    pub(super) arc: f32,
    pub(super) arc_mode: i32,
    pub(super) arc_speed: Curve,
    pub(super) mesh: Option<Arc<Solid>>,
    pub(super) on: i32,
    /// Each dot takes the colour of the picture seen where it is born.
    pub(super) tint: bool,
}
pub(super) struct Tiles {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) row: bool,
    pub(super) any: bool,
    pub(super) index: i32,
    pub(super) frame: Curve,
    pub(super) start: Curve,
    pub(super) cycles: f32,
    pub(super) fps: Option<f32>,
    /// Single pictures instead of a sheet's squares.
    pub(super) cells: Vec<usize>,
}
pub(super) struct Move {
    pub(super) v: Vec<Curve>,
    pub(super) world: bool,
    pub(super) orbit: Vec<Curve>,
    pub(super) off: Vec<Curve>,
    pub(super) out: Curve,
    pub(super) times: Curve,
    pub(super) spins: bool,
}
pub(super) struct Limit {
    pub(super) to: Curve,
    pub(super) dampen: f32,
    pub(super) drag: Curve,
    pub(super) by_size: bool,
    pub(super) by_speed: bool,
}
pub(super) struct Noise {
    pub(super) by: Vec<Curve>,
    pub(super) freq: f32,
    pub(super) octaves: i32,
    pub(super) mul: f32,
    pub(super) scale: f32,
    pub(super) scroll: Curve,
    pub(super) amount: Curve,
}
pub(super) struct Trail {
    /// One band runs from dot to dot, instead of each drawing its own.
    pub(super) joined: bool,
    /// It stays where it was drawn, whatever its part does.
    pub(super) world: bool,
    pub(super) ratio: f32,
    pub(super) life: Curve,
    pub(super) gap: f32,
    pub(super) die: bool,
    pub(super) by_size: bool,
    pub(super) tint: bool,
    pub(super) cols: Colour,
    pub(super) along: Colour,
    pub(super) width: Curve,
}
/// One kind of moving dot.
pub(super) struct System {
    pub(super) len: f32,
    pub(super) speed: f32,
    pub(super) again: bool,
    pub(super) prewarm: bool,
    pub(super) delay: Curve,
    pub(super) world: bool,
    pub(super) own_scale: bool,
    pub(super) life: Curve,
    pub(super) vel: Curve,
    pub(super) size: Curve,
    pub(super) size3: Vec<Curve>,
    pub(super) rot: Curve,
    pub(super) rot3: Vec<Curve>,
    pub(super) turn: f32,
    pub(super) grav: Curve,
    pub(super) col: Colour,
    pub(super) max: usize,
    pub(super) rate: Curve,
    pub(super) dist: Curve,
    pub(super) bursts: Vec<Burst>,
    pub(super) emits: bool,
    pub(super) shape: Option<Shape>,
    pub(super) sizes: Vec<Curve>,
    pub(super) rots: Vec<Curve>,
    pub(super) cols: Option<Colour>,
    pub(super) tiles: Option<Tiles>,
    pub(super) moves: Option<Move>,
    pub(super) inherit: Option<Curve>,
    pub(super) force: Vec<Curve>,
    pub(super) force_world: bool,
    pub(super) limit: Option<Limit>,
    pub(super) noise: Option<Noise>,
    pub(super) trail: Option<Trail>,
    /// (which node, when: 0 at birth, 2 at the end, what it takes over, chance)
    pub(super) subs: Vec<(usize, i32, i32, f32)>,
}
#[cfg_attr(test, derive(Default))]
pub(super) struct Draw {
    pub(super) mode: i32,
    pub(super) mats: Vec<Option<usize>>,
    pub(super) order: i32,
    pub(super) fudge: f32,
    pub(super) sort: i32,
    pub(super) align: i32,
    pub(super) vscale: f32,
    pub(super) lscale: f32,
    pub(super) pivot: V3,
    pub(super) flip: [bool; 2],
    pub(super) max: f32,
    pub(super) meshes: Vec<Arc<Solid>>,
}
pub struct Solid {
    pub(super) v: Vec<V3>,
    pub(super) n: Vec<V3>,
    pub(super) uv: Vec<[f32; 2]>,
    /// How solid each point is.
    pub(super) a: Vec<f32>,
    /// Which bone each point hangs on, if it has any.
    pub(super) bone: Vec<usize>,
    pub(super) i: Vec<[u32; 3]>,
}
pub(super) struct Ribbon {
    pub(super) mat: Option<usize>,
    pub(super) order: i32,
    pub(super) life: f32,
    pub(super) gap: f32,
    pub(super) width: Curve,
    pub(super) cols: Colour,
}
pub(super) struct Place {
    pub(super) kind: i32,
    pub(super) layer: usize,
    pub(super) at: i32,
    pub(super) delay: f32,
    pub(super) once: bool,
    pub(super) big: bool,
}
/// A clip's curve at that time: pieces of a cube each, from when they begin.
pub(super) fn on_steps(c: &[[f32; 5]], t: f32) -> f32 {
    let i = c.partition_point(|p| p[0] <= t).saturating_sub(1);
    let Some(p) = c.get(i) else { return 0.0 };
    let d = if p[0] < -1e6 { 0.0 } else { t - p[0] };
    ((p[1] * d + p[2]) * d + p[3]) * d + p[4]
}
pub(super) struct Track {
    pub(super) node: usize,
    pub(super) what: String,
    pub(super) c: Vec<Vec<[f32; 5]>>,
}
pub(super) struct Clip {
    pub(super) end: f32,
    pub(super) again: bool,
    pub(super) tracks: Vec<Track>,
}
/// A picture standing by itself: the size it has, or the field as it was seen
/// when a fight began.
pub(super) struct Flat {
    pub(super) mat: usize,
    pub(super) order: i32,
    pub(super) col: [f32; 4],
    pub(super) size: Option<[f32; 2]>,
    /// A sprite cut from a larger picture instead, turned over or not.
    pub(super) cell: Option<usize>,
    pub(super) flip: [bool; 2],
}
/// Such a sprite: its picture, place in it, size and pivot.
pub(super) struct Cell {
    pub(super) name: String,
    pub(super) tex: Arc<Tex>,
    pub(super) at: [f32; 4],
    pub(super) size: [f32; 2],
    pub(super) pivot: [f32; 2],
}
pub(super) struct Node {
    pub(super) name: String,
    pub(super) up: i32,
    pub(super) on: bool,
    pub(super) pos: V3,
    pub(super) rot: Q,
    pub(super) scale: V3,
    pub(super) ps: Option<System>,
    pub(super) is_sub: bool,
    pub(super) draw: Option<Draw>,
    pub(super) solid: Option<(Arc<Solid>, usize, i32)>,
    /// The nodes that are the bones of `solid`.
    pub(super) bones: Vec<usize>,
    pub(super) ribbon: Option<Ribbon>,
    pub(super) place: Option<Place>,
    pub(super) clip: Option<Clip>,
    pub(super) flat: Option<Flat>,
    /// One past the last node below this one.
    pub(super) end: usize,
}
/// Something the effect does to those standing there or to the whole picture.
pub(super) struct React {
    pub(super) kind: i32,
    pub(super) delay: f32,
    pub(super) time: f32,
    pub(super) fade: Keys,
    pub(super) again: bool,
    pub(super) who: i32,
    pub(super) tint: Shades,
    pub(super) weight: f32,
    pub(super) c1: [f32; 4],
    pub(super) c2: [f32; 4],
    pub(super) cweight: f32,
    pub(super) cspeed: f32,
    pub(super) shake: i32,
    pub(super) each: f32,
    pub(super) fly: Option<Fly>,
    /// A story fight's: the pose taken (`MotionType`, turned over) or the way gone.
    pub(super) pose: Option<(usize, bool)>,
    pub(super) go: Option<Go>,
    /// What it did stays when its time is over (`isNotReset`).
    pub(super) keep: bool,
    /// Dissolve: the picture of what goes first, and how much is left.
    pub(super) melt: Option<(Arc<Tex>, Keys)>,
    /// Makes a part, or holds one to a figure.
    pub(super) make: Option<Make>,
    /// Away from its place along curves, so far at most.
    pub(super) sway: Option<(Keys, Keys, [f32; 2])>,
    /// Rows that swing, halves that slide apart (`_CuttingRange`, the height),
    /// a second picture over the first.
    pub(super) wave: Option<Wave>,
    /// How much farther away they stand meanwhile.
    pub(super) deep: Option<f32>,
    pub(super) cut: Option<(f32, f32)>,
    pub(super) film: Option<Film>,
    /// Copies left behind on the way: at most how many, dots between them, how
    /// long they are left, their fading and their life, and how clear they are.
    pub(super) trail: Option<[f32; 6]>,
    /// What it is called for (`uniqueName`).
    pub(super) name: String,
    /// Every hero's own way, with its delay and time.
    pub(super) dives: Vec<(f32, f32, Go)>,
    /// Which die this is, and the pictures of its sides.
    pub(super) dice: Option<(usize, Vec<Option<usize>>)>,
    /// The other picture of the field.
    pub(super) ground: Option<i32>,
    /// The part of the effect it is about, and how fast one goes round (turns
    /// in a second).
    pub(super) part: Option<usize>,
    /// The blades one can come down with (FFVI's Jump).
    pub(super) blades: Vec<Option<usize>>,
    pub(super) whirl: Option<f32>,
}
/// A part made at a figure's spot (`EffectReactionCreatePrefab`), or one that
/// stays with the figure as it moves (`EffectReactionFollow`).
pub(super) struct Make {
    pub(super) node: usize,
    /// Held: whether it is made for it or there already.
    pub(super) hold: Option<bool>,
    pub(super) seat: Seat,
    /// Other seats for some characters (Gogo).
    pub(super) own: Vec<(i32, Seat)>,
}
/// Where on the figure, how far from there, how turned and how large.
#[derive(Clone, Copy)]
pub(super) struct Seat {
    pub(super) at: i32,
    pub(super) pos: V3,
    pub(super) rot: V3,
    pub(super) scale: V3,
}
impl Make {
    pub(super) fn seat(&self, cid: i32) -> Seat {
        self.own.iter().find(|o| o.0 == cid).map_or(self.seat, |o| o.1)
    }
}
/// A way from one place to another along curves.  Places: 0 where it is,
/// 1 the target, 2 `a` and `b` themselves (from the middle, up), 3 its own
/// place in the line; `a2` and `b2` are added.
#[derive(Clone)]
pub struct Go {
    pub(super) x: Keys,
    pub(super) y: Keys,
    pub from: i32,
    pub to: i32,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub a2: [f32; 2],
    pub b2: [f32; 2],
    pub(super) high: f32,
    /// Which of the target's points is meant: 5 its middle, 6 its foot.
    pub spot: i32,
}
impl Go {
    /// Where one is a part of the time (0 to 1) along the way.
    pub fn at(&self, k: f32, a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
        let (x, y) = (on_keys(&self.x, k), on_keys(&self.y, k));
        (a.0 + (b.0 - a.0) * x, a.1 + (b.1 - a.1) * y + self.high * 4.0 * k * (1.0 - k))
    }
}
/// The reaction that moves those an effect plays on, not who plays it.
pub(super) const ASIDE: i32 = 28;
/// What an effect has its fighter do, and when.
#[derive(Clone)]
pub struct Deed {
    pub delay: f32,
    pub time: f32,
    pub pose: Option<(usize, bool)>,
    pub go: Option<Go>,
    /// The target crumbles away (`Dissolve`).
    pub dissolve: bool,
    /// Round and round the target, so many turns a second.
    pub whirl: Option<f32>,
    /// Whose it is: 3 (and every move) the one who acts, 0 the target.
    pub who: i32,
}
impl Deed {
    pub fn pose(delay: f32, motion: usize) -> Deed {
        Deed { delay, time: 0.0, pose: Some((motion, false)), go: None, dissolve: false, whirl: None, who: 3 }
    }
    /// Comes to their place from that far off (right, up), at an even pace.
    pub fn arrive(time: f32, off: [f32; 2]) -> Deed {
        let even: Keys = vec![[0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]];
        let go = Go { x: even.clone(), y: even, from: 0, to: 0, a: [0.0; 2], b: [0.0; 2], a2: off, b2: [0.0; 2], high: 0.0, spot: 0 };
        Deed { delay: 0.0, time, pose: None, go: Some(go), dissolve: false, whirl: None, who: 3 }
    }
}
impl Effect {
    /// Where the part's own clip has it at that time.
    pub(super) fn moved(&self, node: usize, t: f32) -> [f32; 2] {
        let c = self.nodes.iter().filter_map(|n| n.clip.as_ref()).flat_map(|c| &c.tracks).find(|k| k.node == node && k.what == "pos");
        c.map_or([0.0; 2], |k| [on_steps(&k.c[0], t), on_steps(&k.c[1], t)])
    }
    /// The poses and moves in it, in order.
    pub fn deeds(&self) -> Vec<Deed> {
        let mut v: Vec<Deed> = self
            .reacts
            .iter()
            .filter(|r| r.pose.is_some() || r.go.is_some() && r.kind != ASIDE || r.whirl.is_some() || r.kind == 36)
            .map(|r| Deed {
                delay: r.delay,
                time: r.time,
                pose: r.pose,
                go: r.go.clone(),
                dissolve: r.kind == 36,
                whirl: r.whirl,
                who: if r.go.is_some() || r.whirl.is_some() { 3 } else { r.who },
            })
            .collect();
        v.sort_by(|a, b| a.delay.total_cmp(&b.delay));
        v
    }
}
/// Something thrown from one figure to another (`EffectReactionCurve`).
pub(super) struct Fly {
    pub(super) x: Keys,
    pub(super) y: Keys,
    pub(super) from: i32,
    pub(super) to: i32,
    pub(super) node: usize,
    /// How far beside the figures it starts and ends.
    pub(super) off: [V3; 2],
    /// It turns with its way.
    pub(super) turns: bool,
}

/// An effect as it was read, ready to be played any number of times.
pub struct Effect {
    pub(super) nodes: Vec<Node>,
    pub(super) looks: Vec<Look>,
    pub(super) reacts: Vec<React>,
    pub(super) cells: Vec<Cell>,
    /// How far a map effect's own camera sees from its spot, in dots
    /// (its orthographic size; 0 when the copy of the files predates it).
    pub reach: f32,
    /// How deep the effect's own camera stands: parts well behind it aren't
    /// seen (FFV's meteor flies past it and out of the picture).
    pub(super) cam_z: Option<f32>,
}
