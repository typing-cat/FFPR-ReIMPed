//! Walking about: what a field is made of, and its loop. The rest by
//! subject: `enter`, `people`, `cast`, `walk`, `ride`, `touch`, `meet`,
//! `draw`, `ending`, and FFVI's own in `six`.
mod cast;
mod draw;
mod ending;
mod enter;
mod filmed;
mod meet;
mod people;
mod ride;
pub mod shake;
mod six;
mod six_bird;
mod touch;
mod walk;
pub mod wash;
mod watching;
mod way;

use crate::audio::{OTHER, PLACE};
use crate::data::Kind;
use crate::fx::{self, Effect, Scene, Show};
use crate::game::Game;
use crate::gfx::{self, Opt, O};
use crate::map::{draw_frame, draw_frame_in_trees, read_objs, Map, Obj, Sheet};
use crate::platform as pad;
use crate::rules::{Place, POISON, STONE};
pub use cast::*;
pub use ending::*;
pub use people::*;
use ride::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
pub use walk::*;

/// Kinds of world-map ground that count as forest (MECHANICS.md, "Movement").
const FOREST: [i32; 2] = [7, 9];

/// Seconds per tile (MECHANICS.md, "Movement").
/// Every speed moves the map by whole dots each frame (1, 2 or 4), so that it
/// glides without stuttering.
pub const WALK: f32 = 16.0 / 60.0;

/// How far a map effect reaches from its spot when its files don't say: its
/// own camera's orthographic size, mostly 64 (FFVI's Narshe smoke 128).
const FX_REACH: f32 = 64.0;
/// How high a ship hangs over its shadow at `air` 1, in dots.
const RISE: f32 = 24.0;
pub const FAST: f32 = WALK / 2.0;
pub const SHIP: f32 = WALK / 2.0;
pub const AIRSHIP: f32 = WALK / 4.0;

/// Directions are numbered 0 up, 1 right, 2 down, 3 left.
pub const DX: [i32; 4] = [0, 1, 0, -1];
pub const DY: [i32; 4] = [-1, 0, 1, 0];

pub fn dir_of_bits(b: i32) -> u8 {
    match b {
        1 => 0,
        2 => 1,
        8 => 3,
        _ => 2,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mv {
    pub dx: f32,
    pub dy: f32,
    pub left: f32,
    pub secs: f32,
    /// A step of the player's own, not a scene's.
    pub keyed: bool,
}

/// A glide of a scene's: over how long, how many dots it rises half way, and
/// the layer it ends on (Puppet.Lerp, MoveLerpInstruction.Update).
#[derive(Clone, Copy)]
pub struct Hop {
    pub t: f32,
    pub secs: f32,
    pub high: f32,
    pub layer: u8,
}

/// Anything with a place and a picture.
#[derive(Clone)]
pub struct Ent {
    pub hop: Option<Hop>,
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub layer: u8,
    pub dir: u8,
    pub sheet: Option<Rc<Sheet>>,
    /// An effect in place of a picture: "lasting" ones always play, "spark"
    /// ones when the story calls for them.
    pub fx: &'static str,
    pub film: Option<Arc<Effect>>,
    pub show: Option<Rc<RefCell<Show>>>,
    pub anim: String,
    /// Extra walking picture set by a script instead of the direction.
    pub forced: bool,
    pub t: f32,
    /// How fast the picture moves: more than 1 when hurrying.
    pub pace: f32,
    pub repeat: i32,
    pub cycle: f32,
    /// Held so far into its animation (CueAnim's number, 0 to 1).
    pub cue: Option<f32>,
    pub mv: Option<Mv>,
    pub alpha: f32,
    pub alpha_to: f32,
    pub alpha_step: f32,
    pub alpha_wait: f32,
    /// How black it is (`HideMob`), what it goes to and how much a second.
    pub dark: (f32, f32, f32),
    pub obj: Obj,
    /// Dots right and down of its tile: some are put between two tiles, and
    /// stay so until a scene places them anew.
    pub nudge: (f32, f32),
    pub solid: bool,
    pub idle: f32,
    /// How long the hero has leaned on them, and the frame of the last time.
    pub push: f32,
    pub pushed_at: u64,
    /// The steps of the way they are on, and seconds a tile.
    pub way: std::collections::VecDeque<way::Leg>,
    pub way_secs: f32,
    /// Where they go back to after making way.
    pub home: Option<(i32, i32)>,
    /// On a route of the map's.
    pub routed: bool,
    pub over: bool,
    /// Placed by a scene where the original's narrower view can't see it:
    /// kept out of ours too until it moves or comes into that view.
    pub offstage: bool,
    /// Just placed: whether it is out of view is decided on the next frame.
    pub fresh: bool,
    /// Tiles walked so far: the walking picture follows the step.
    pub dist: f32,
    /// Seconds spent walking so far (FFVI's walking pictures follow time),
    /// and since the last step ended (one move straight after another
    /// keeps the walking picture).
    pub walk_t: f32,
    pub still: f32,
    /// The pose of a `Move`: it ends with the move, on its last picture.
    pub arrives: bool,
    /// A scene has moved this one: no stepping in place till it is over.
    pub led: bool,
    /// The machine this one sits in (FFVI's RideVehicleNPC: 6 is Magitek
    /// armor); 0 or 1 on foot.
    pub ride: i32,
    /// Which corner of its route this one walks to (move type 3).
    /// On a set route: on the way back.
    pub back: bool,
    /// How long this person waits before the next step by themselves.
    pub pause: f32,
}

impl Ent {
    pub fn blank(id: i32) -> Ent {
        Ent {
            id,
            x: 0.0,
            y: 0.0,
            layer: 2,
            dir: 2,
            sheet: None,
            fx: "",
            film: None,
            show: None,
            anim: String::new(),
            forced: false,
            t: 0.0,
            pace: 1.0,
            repeat: 0,
            cycle: 0.0,
            cue: None,
            mv: None,
            alpha: 1.0,
            alpha_to: 1.0,
            alpha_step: 1000.0,
            alpha_wait: 0.0,
            dark: (0.0, 0.0, 0.0),
            nudge: (0.0, 0.0),
            obj: Obj::default(),
            solid: false,
            idle: 0.0,
            push: 0.0,
            pushed_at: 0,
            way: Default::default(),
            way_secs: 0.24,
            home: None,
            routed: false,
            over: false,
            offstage: false,
            fresh: false,
            dist: 0.0,
            walk_t: 0.0,
            still: 1.0,
            led: false,
            arrives: false,
            ride: 0,
            back: false,
            pause: 0.0,
            hop: None,
        }
    }
    fn clone_place(&self) -> (f32, f32, u8, u8) {
        (self.x, self.y, self.layer, self.dir)
    }
    /// Whether a trigger, exit, lock or wall lies on a tile: where a scene has
    /// put it by now (FFVI's castle of Figaro surfaces elsewhere).
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.obj.covers(x - self.tx() + self.obj.x, y - self.ty() + self.obj.y)
    }
    pub fn tx(&self) -> i32 {
        self.x.round() as i32
    }
    pub fn ty(&self) -> i32 {
        self.y.round() as i32
    }
    pub fn at(&self, x: i32, y: i32) -> bool {
        if self.alpha_to <= 0.0 {
            return false;
        }
        match self.mv {
            // While walking both tiles are taken.
            Some(m) => (self.tx() == x && self.ty() == y) || ((self.x + m.dx * m.left).round() as i32 == x && (self.y + m.dy * m.left).round() as i32 == y),
            None => self.tx() == x && self.ty() == y,
        }
    }
    pub fn go(&mut self, dir: usize, tiles: f32, secs: f32) {
        self.mv = Some(Mv { dx: DX[dir] as f32, dy: DY[dir] as f32, left: tiles, secs, keyed: false });
    }
    /// A slanting step: one tile sideways and one up or down together, in the
    /// time of a straight one, which keeps both ways on whole dots.
    pub fn go_slant(&mut self, side: usize, rise: usize, secs: f32) {
        self.mv = Some(Mv { dx: DX[side] as f32, dy: DY[rise] as f32, left: 1.0, secs, keyed: false });
    }
    /// The next step of a way.
    fn step_on(&mut self) {
        while let Some((dx, dy, layer)) = self.way.pop_front() {
            self.layer = layer;
            if (dx, dy) != (0, 0) {
                self.step_to(dx, dy);
                break;
            }
        }
    }
    /// One step of a way.
    fn step_to(&mut self, dx: i32, dy: i32) {
        self.dir = if dx > 0 {
            1
        } else if dx < 0 {
            3
        } else if dy > 0 {
            2
        } else {
            0
        };
        self.forced = false;
        self.mv = Some(Mv { dx: dx as f32, dy: dy as f32, left: 1.0, secs: self.way_secs, keyed: false });
    }
    /// Dots above the ground, in a hop.
    pub fn lift(&self) -> f32 {
        self.hop.map_or(0.0, |h| {
            let t = (h.t / h.secs).min(1.0);
            4.0 * h.high * (t - t * t)
        })
    }
    fn update(&mut self, dt: f32) {
        self.t += dt * self.pace;
        if let Some(h) = &mut self.hop {
            h.t += dt;
            if h.t >= h.secs {
                self.layer = h.layer;
                self.hop = None;
            }
        }
        let d = &mut self.dark;
        d.0 += (d.1 - d.0).clamp(-d.2 * dt, d.2 * dt);
        if self.alpha_wait > 0.0 {
            self.alpha_wait -= dt;
            if self.alpha_wait <= 0.0 {
                self.start_fade();
            }
        } else if self.alpha != self.alpha_to {
            let d = (self.alpha_to - self.alpha).clamp(-self.alpha_step * dt, self.alpha_step * dt);
            self.alpha += d;
        }
        if self.mv.is_some() && self.still > 0.05 {
            self.walk_t = 0.0; // (setting off again, a walk starts from its first picture)
        }
        self.still = if self.mv.is_some() { 0.0 } else { self.still + dt };
        if let Some(m) = &mut self.mv {
            let d = (dt / m.secs).min(m.left);
            self.x += m.dx * d;
            self.y += m.dy * d;
            self.dist += d;
            // Slower than 0.48 s a tile the pictures slow down too (`PlayMovingAnim`).
            // The party's own pictures go with its pace, one every half tile
            // (tests/cases/ff6/stride).
            self.walk_t += if m.keyed { dt * 0.3 / m.secs } else { dt / (m.secs / 0.48).max(1.0) };
            m.left -= d;
            if m.left <= 0.0001 {
                self.x = self.x.round();
                self.y = self.y.round();
                self.dist = self.dist.round();
                self.mv = None;
                if self.arrives && self.forced && self.repeat < 0 {
                    // The run he is in still ends (`PlayMovingAnim`).
                    let own = self.anim_secs();
                    self.repeat = if own > 0.0 { (self.t / own) as i32 + 1 } else { 1 };
                }
            }
        }
    }
    /// A fade in starts from nothing and a fade out from a full picture, however
    /// far another one had come (`FieldEntity.Show`, `Hide`); who is hidden
    /// already stays so.
    pub fn start_fade(&mut self) {
        if self.alpha_step < 1000.0 && (self.alpha_to > 0.0 || self.alpha > 0.0) {
            self.alpha = 1.0 - self.alpha_to;
        }
    }
    pub fn set_anim(&mut self, name: &str, repeat: i32, cycle: f32) {
        self.anim = name.trim().to_string();
        self.forced = !name.is_empty();
        self.t = 0.0;
        self.repeat = repeat;
        self.arrives = false;
        self.cycle = cycle;
        self.cue = None;
    }
    /// The picture of an animation showing now.
    pub fn pick<'a>(&self, a: &'a crate::map::Anim, t: f32) -> &'a crate::map::Frame {
        match self.cue {
            Some(part) if self.forced && !a.frames.is_empty() => &a.frames[((a.frames.len() as f32 * part) as usize).min(a.frames.len() - 1)],
            _ => a.frame(t, if self.forced { self.repeat } else { -1 }),
        }
    }
    pub fn anim_secs(&self) -> f32 {
        if self.cycle > 0.0 {
            return self.cycle;
        }
        self.sheet.as_ref().and_then(|s| s.anims.get(&self.anim)).map_or(0.0, |a| a.cycle)
    }
    /// An effect that belongs to the screen, not to a place on the map.
    fn on_screen(&self) -> bool {
        self.film.is_some() && self.obj.i("screen") != 0
    }
    /// The walk a scene has named for this one, which need not be the way it goes.
    fn told_walk(&self) -> Option<usize> {
        ["WalkB", "WalkR", "Default", "WalkL"].iter().position(|w| self.forced && self.anim == *w)
    }
    /// Which way a mount under this one looks: as a scene says, or as its rider.
    fn mounted(&self) -> usize {
        self.told_walk().unwrap_or(self.dir as usize & 3)
    }
    /// Picture name for the way this one faces.
    fn facing(&self) -> &'static str {
        ["WalkB", "WalkR", "Default", "WalkL"][self.dir as usize & 3]
    }
}

#[derive(Default, Clone)]
pub struct Blanks {
    pub gil: i32,
    pub who: String,
    pub item: String,
    pub num: i32,
}

pub type Searchlights = Rc<RefCell<Show>>;
/// One page of the staff roll: its lines with their colours.
pub type Card = Vec<(String, u32)>;
/// The size now, the size wanted (across, down), and the change a second.
pub type Zoom = ((f32, f32), (f32, f32), f32);

/// The map now being walked and everything showing on it.
#[derive(Default)]
pub struct Field {
    pub map: Option<Rc<Map>>,
    pub ents: Vec<Ent>,
    /// The party; the first is the one that walks.
    pub men: Vec<Ent>,
    pub cam: Option<(f32, f32)>,
    /// Screen colour and strength, and where it is heading.
    pub fade: (u32, f32),
    pub fade_to: (f32, f32),
    pub wash: wash::Wash,
    pub flash: (u32, f32),
    pub open: HashSet<i32>,
    pub region_of: HashMap<(i32, i32), i32>,
    /// Areas whose pictures run from last to first: shut is the last one.
    pub backward: HashSet<i32>,
    /// When an area began to change, if it was seen doing so.
    pub opened_at: HashMap<i32, f32>,
    /// Regions held part of the way through their animation (`CueAnim` 0.5:
    /// the floors that come and go in the Cave to the Sealed Gate).
    pub cued: HashMap<i32, f32>,
    pub show_roof: Option<bool>,
    pub roof: f32,
    pub vars: [i32; 32],
    /// Numbers kept for a whole area (several maps), used by FFV and FFVI.
    pub area_vars: [i32; 32],
    /// FFVI's split parties: the script of a foe that met someone and whom
    /// (a party's number less one; 3 is the end of its route), and the party
    /// played before that fight.
    pub met: Option<(i32, i32)>,
    pub before_fight: usize,
    /// Members whose places in `men` other parties' people hold while a scene
    /// moves those: the place, and the figure's number among the people.
    pub casts: Vec<(usize, i32)>,
    /// The story actors (-N) whose hero is in the party: they are that
    /// member's own figure, at this place in `men`.
    pub actors: Vec<(i32, usize)>,
    /// The party `actors` was made for.
    pub actors_of: Vec<i32>,
    /// What the map does by itself every few seconds: script, seconds left,
    /// seconds in all.
    pub gimmicks: Vec<(&'static str, f32, f32)>,
    /// The floor switch the party stood on before its last step.
    pub on_switch: Option<i32>,
    pub picked: i32,
    pub blanks: Blanks,
    pub title: Option<(String, f32)>,
    pub last_page: Option<(Option<String>, Vec<String>)>,
    /// A message left up while the scene goes on (a script's `Msg` with no
    /// wait), until `MsgClose`: speaker, lines, bare (no window), letters shown.
    pub open_msg: Option<(Option<String>, Vec<String>, bool, f32)>,
    /// Seconds until that message goes by itself, past its scene's end
    /// (0: it goes with the scene).
    pub msg_left: f32,
    /// Steps still to walk before the next fight.
    pub need: i32,
    pub walked: i32,
    pub encounters_wait: bool,
    pub church: Option<usize>,
    pub jobs: Vec<crate::script::Job>,
    /// People walking the map's set routes (AssignMoveRoute), round and
    /// round or once; they never hold a scene up.
    pub routes: Vec<(crate::script::Job, bool)>,
    /// Those who follow the map's drawn lines stand still.
    pub lines_held: bool,
    pub cam_mv: Option<Mv>,
    pub jobs_cam_moving: bool,
    /// Flights queued for the view from the air (FFV's meteor): seconds and
    /// speed of each move, seconds of each turn.
    pub event: bool,
    /// The player may walk and act right now.
    pub free: bool,
    pub air: f32,
    pub busy_steps: i32,
    /// The last picture of a step has just been shown.
    pub fresh: bool,
    /// Buttons pressed during a step, answered when it ends.
    pub asked: u32,
    pub leaving: bool,
    pub pending_box: i32,
    /// Dark, quick waves, and sand blowing over the picture (opening scene).
    pub rough: bool,
    pub storm: f32,
    pub storm_to: f32,
    pub chart: Option<crate::minimap::Chart>,
    /// The whole of it for the 2nd display.
    pub whole: Option<crate::minimap::Chart>,
    /// The view from the air (ChangeView 1), with the map's sky.
    pub bird: bool,
    /// FFVI's chocobo seen from above, not from behind.
    pub from_above: bool,
    /// How far the camera has tilted from the air towards the flat map, and
    /// where it is heading (ChangeView with its second number 1).
    pub tilt: f32,
    pub tilt_to: f32,
    /// FFVI's camera over the worlds, and its airship's flight.
    pub fly: crate::flight::Flight,
    /// Changes a scene has lined up for the ship, begun together.
    pub flights: crate::flight::Flight,
    /// A flight along a path of the original's, and seconds into it.
    pub path: Option<(&'static crate::flight::Path, f32)>,
    /// At a fork of the Serpent Trench: whether right is chosen, seconds asked.
    pub fork: Option<(bool, f32)>,
    /// Its arrows: the row left alone, the chosen row, and the lit head.
    pub arrows: Vec<gfx::Img>,
    /// The flight towards the imperial capital: seconds since it began to
    /// rise (none before), and its searchlights.
    pub capital: Option<(Option<f32>, Option<Searchlights>)>,
    pub sky: Option<Rc<crate::bird::Sky>>,
    pub sky_dark: bool,
    /// FFVI's march on Narshe: the low camera over a snowfield that goes on,
    /// the skybox picture behind (SysCall スカイボックススクロール：OP).
    pub march: bool,
    /// The opening's staff names over the march: each card's lines with
    /// their colours, and when the scene's fade-in began.
    pub staff: Option<(Vec<Card>, f32)>,
    /// The map drawn in sepia (ScreenEffect 1).
    pub sepia: bool,
    /// Everything in grey (FFVI's monochrome filter: memories and dreams).
    pub mono: bool,
    /// How many times faster the darkening and flickers of an attack in the
    /// sepia memory play, and its waits; 0 or 1 is the usual pace.
    pub brisk: f32,
    /// FFVI's layer scrolls (SysCall レイヤースクロール：*): the far picture
    /// slides by this many pixels a second, and how far it has gone.
    pub far_speed: (f32, f32),
    /// Layers of the map a scene slides (FFVI), and speeds still to come:
    /// in how many seconds, which layer.
    pub slides: [Slide; 4],
    pub slide_plan: Vec<(f32, usize, (f32, f32))>,
    pub far_shift: (f32, f32),
    /// The far picture taken away (背景変更：黒 and the like).
    pub far_hidden: bool,
    /// The effects that fill near pictures, and the sheets they are filmed on.
    pub films: Vec<Option<(Show, gfx::Img)>>,
    /// The map's lasting effects, one film a kind.
    filmed: Vec<filmed::Filmed>,
    /// The one far picture a scene has chosen (遠景２のみ表示).
    pub far_only: Option<u8>,
    /// How wide the mask round the party is opened, where it heads, and how
    /// fast (帝国軍陣地マスク).
    pub hole: (f32, f32, f32),
    /// Near pictures a scene has shown or taken away, in the map's order.
    pub near: [Option<bool>; 3],
    /// Battle windows over the scene (FFVI's frozen esper).
    pub fight_windows: bool,
    /// The corner map and hint hidden during a scene (UI非表示).
    pub no_ui: bool,
    /// A scene shows the small map while it runs (ミニマップ表示).
    pub mini_on: bool,
    /// The picture sways row by row (セピア中めまい: Terra's dizzy spell).
    pub dizzy: bool,
    /// The command ScreenEffect's four kinds, each 0 to 1: now, going to, by
    /// how much a second. 0 a faint ripple of the rows, 1 sepia, 2 a wave from
    /// one place, 3 a strong ripple with a blur (the game's own presets).
    pub looks: [(f32, f32, f32); 4],
    /// Water settings scenes change over time: layer (-1 all), name, from, to,
    /// seconds, seconds gone.
    pub waters: Vec<(i32, String, f32, f32, f32, f32)>,
    /// The map picture stretched (ChangeMapRenderArea [w, h, seconds]):
    /// the size now, the size it heads for, and how much it moves a second.
    /// Read as a scale about the point zoom_at (estimated).
    pub zoom: Option<Zoom>,
    pub zoom_at: (f32, f32),
    /// The ending's name over each hero's scene (ED名前*): what it does, whose
    /// it is, and for how long.
    pub ed_name: Option<(EdStep, i32, f32)>,
    /// A hero's face shown in the ending (顔グラ表示).
    pub face: Option<i32>,
    /// The ending's staff roll: this piece's lines and when it began.
    pub roll: Option<(Vec<(String, u32)>, f32)>,
}

pub const LEADER: i32 = -1001;

/// Where a layer of the map stands off its place and how fast it slides:
/// to the left and downwards, in dots and dots a second.
#[derive(Clone, Copy, Default)]
pub struct Slide {
    pub at: (f32, f32),
    pub v: (f32, f32),
}

/// One step of a layer's move. Ease 0 even, 1 gathering speed, 2 slowing
/// down (cubes).
pub struct Leg {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub secs: f32,
    pub ease: u8,
}

impl Leg {
    pub fn at(&self, t: f32) -> (f32, f32) {
        let k = (t / self.secs).clamp(0.0, 1.0);
        let k = match self.ease {
            1 => k * k * k,
            2 => 1.0 - (1.0 - k).powi(3),
            _ => k,
        };
        (self.from.0 + (self.to.0 - self.from.0) * k, self.from.1 + (self.to.1 - self.from.1) * k)
    }
}

pub fn gw() -> i32 {
    crate::game::W
}

impl Field {
    fn regions(&self, now: f32) -> Regions<'_> {
        Regions { of: &self.region_of, open: &self.open, backward: &self.backward, opened_at: &self.opened_at, cued: &self.cued, now }
    }
    pub fn start_gimmick(&mut self, script: &'static str, secs: f32) {
        if !self.gimmicks.iter().any(|g| g.0 == script) {
            self.gimmicks.push((script, secs, secs));
        }
    }
    pub fn ent(&mut self, id: i32) -> Option<&mut Ent> {
        // (-1010 is whoever leads, too: `FieldController.GetFieldEntity`)
        let id = if id == -1010 { LEADER } else { id };
        if (-99..0).contains(&id) {
            if let Some(&(_, k)) = self.actors.iter().find(|a| a.0 == id) {
                // (someone of another party may hold the place)
                return if self.casts.iter().any(|c| c.0 == k) { self.ents.iter_mut().find(|e| e.id == cast::CAST - k as i32) } else { self.men.get_mut(k) };
            }
        }
        if id < -1000 {
            return self.men.get_mut((-1001 - id) as usize);
        }
        self.ents.iter_mut().find(|e| e.id == id)
    }
}

impl Game {
    pub fn map(&self) -> Rc<Map> {
        self.f.map.clone().expect("a map is loaded")
    }
    pub fn man(&self) -> &Ent {
        &self.f.men[0]
    }
    // ---- showing ------------------------------------------------------
    /// Moves everything on for one frame and draws the map into `hi`.
    pub fn field_frame(&mut self) {
        self.show_parties();
        self.field_update();
        self.show_field();
    }
    pub fn field_update(&mut self) {
        let dt = self.dt;
        // A countdown that runs on through scenes; its script waits for
        // the party to be free again.
        if self.f.event && self.s.timer_ways.1 && !self.s.timer_held {
            if let Some((t, _)) = self.s.timer.as_mut() {
                *t = (*t - dt).max(0.0);
            }
        }
        crate::script::run_jobs(self);
        self.walk_ways();
        self.fly_on(dt);
        for e in self.f.ents.iter_mut().chain(self.f.men.iter_mut()) {
            e.update(dt);
        }
        // A party member placed (SetPos) is drawn as offstage_y says until
        // it stands where offstage_y changes nothing, or unless the
        // original's view saw it where it was placed (decided once the
        // scene's camera has been placed too).
        // In a scene, whoever walks out past the original's view and stops
        // there is out of sight again (FFVI's party leaving the cliff: their
        // heads would stay in our taller view's lowest rows).
        if self.f.event {
            let cy = self.camera().1 - self.shake.at.1;
            let h = self.lo.h as f32;
            let spare = (h - 180.0) / 2.0;
            for e in self.f.men.iter_mut().filter(|e| !e.offstage && e.mv.is_none() && e.alpha > 0.0) {
                let y = e.y * 16.0 - cy as f32;
                if y - 24.0 >= h - spare || y + 16.0 <= spare {
                    e.offstage = true;
                }
            }
        }
        if self.f.men.iter().any(|e| e.offstage) {
            let cy = self.camera().1 - self.shake.at.1;
            let h = self.lo.h as f32;
            let spare = (h - 180.0) / 2.0;
            for e in self.f.men.iter_mut().filter(|e| e.offstage) {
                let y = e.y * 16.0 - cy as f32;
                let seen = y - 24.0 < h - spare && y + 16.0 > spare;
                if (offstage_y(y, self.lo.h) - y).abs() < 0.01 || seen && e.fresh {
                    e.offstage = false;
                }
                e.fresh = false;
            }
        }
        self.play_effects();
        if let Some(e) = &mut self.f.ed_name {
            e.2 += self.dt;
        }
        if self.f.roll.as_ref().is_some_and(|r| self.time - r.1 > roll_secs(r.0.len())) {
            self.f.roll = None;
        }
        let toward = |v: &mut (u32, f32), to: (f32, f32)| {
            let d = (to.0 - v.1).clamp(-to.1 * dt, to.1 * dt);
            v.1 += d;
        };
        let to = self.f.fade_to;
        toward(&mut self.f.fade, to);
        self.f.wash.step(dt);
        self.f.storm += (self.f.storm_to - self.f.storm).clamp(-dt * 2.0, dt * 2.0);
        let h = &mut self.f.hole;
        h.0 += (h.1 - h.0).clamp(-h.2 * dt, h.2 * dt);
        for s in &mut self.f.slides {
            (s.at.0, s.at.1) = (s.at.0 + s.v.0 * dt, s.at.1 + s.v.1 * dt);
        }
        for (left, n, v) in &mut self.f.slide_plan {
            *left -= dt;
            if *left <= 0.0 {
                self.f.slides[*n].v = *v;
            }
        }
        self.f.slide_plan.retain(|p| p.0 > 0.0);
        self.f.far_shift.0 += self.f.far_speed.0 * dt;
        self.f.far_shift.1 += self.f.far_speed.1 * dt;
        for l in &mut self.f.looks {
            let step = l.2 * self.dt;
            l.0 += (l.1 - l.0).clamp(-step, step);
        }
        self.tune_water();
        if let Some((now, to, rate)) = &mut self.f.zoom {
            let step = |v: &mut f32, t: f32| *v += (t - *v).clamp(-*rate * dt, *rate * dt);
            step(&mut now.0, to.0);
            step(&mut now.1, to.1);
            if *now == (1.0, 1.0) && *to == (1.0, 1.0) {
                self.f.zoom = None;
            }
        }
        let step = dt / crate::bird::TILT_SECS;
        self.f.tilt += (self.f.tilt_to - self.f.tilt).clamp(-step, step);
        // Tilted all the way down the map is the flat one again.
        if self.f.bird && self.f.tilt_to >= 1.0 && self.f.tilt >= 1.0 {
            (self.f.bird, self.f.tilt, self.f.tilt_to) = (false, 0.0, 0.0);
        }
        self.f.flash.1 = (self.f.flash.1 - dt * 4.0).max(0.0);
        let inside = self.d.ways.roofs && self.f.show_roof.map_or(self.f.men.first().is_some_and(|m| m.layer == 0), |r| !r);
        let to = if inside { 0.0 } else { 1.0 };
        self.f.roof += (to - self.f.roof).clamp(-dt * 6.0, dt * 6.0);
        if let Some(t) = &mut self.f.title {
            t.1 += dt;
            if t.1 > 2.2 {
                self.f.title = None;
            }
        }
        if !self.f.event {
            self.go_home();
            self.wander();
        }
    }
    /// Draws the people of one layer from back to front; 9 = those above all.
    /// Who stands on a layer, in drawing order, and where in the picture.
    fn placed(&self, lo: &gfx::Img, cx: i32, cy: i32, layer: u8) -> Vec<(&Ent, bool, f32, f32)> {
        let m = self.f.map.as_ref().unwrap();
        // Effects in rooms one can't see into stay below the roof.
        let below = self.f.men.first().is_some_and(|m| m.layer == 0);
        let hidden = |e: &Ent| e.layer == 0 && self.f.roof >= 1.0 && (self.d.ways.roofs || !below);
        let v: Vec<(&Ent, bool)> = self
            .f
            .ents
            .iter()
            .map(|e| (e, false))
            .chain(self.f.men.iter().rev().map(|e| (e, true)))
            .filter(|(e, _)| {
                e.alpha > 0.0 && !e.on_screen() && if e.over && !(e.film.is_some() && hidden(e)) { layer == 9 } else { e.layer == layer && layer != 9 }
            })
            .collect();
        // On the same row, later pieces of one figure go below earlier ones
        // (FFV's wind drake: head over body over shadow).
        // Pieces of one figure (effects sharing a picture, side by side)
        // sort together, half a row behind the highest piece: FFV's king
        // climbs onto the wind drake's back and rides it in front.
        let piece = |e: &Ent| e.obj.kind() == 10 && e.sheet.is_some();
        let row = |e: &Ent, man: bool| {
            if man || !piece(e) {
                return e.y;
            }
            let id = e.obj.i("asset_id");
            v.iter()
                .filter(|(o, m)| !m && piece(o) && o.obj.i("asset_id") == id && (o.x - e.x).abs() < 1.0 && (o.y - e.y).abs() <= 2.0)
                .map(|(o, _)| o.y)
                .fold(e.y, f32::min)
                - 0.5
        };
        let mut v: Vec<(usize, f32, (&Ent, bool))> = v.iter().enumerate().map(|(i, &(e, m))| (i, row(e, m), (e, m))).collect();
        v.sort_by(|(i, ya, a), (j, yb, b)| ya.total_cmp(yb).then(a.1.cmp(&b.1)).then(if a.1 { i.cmp(j) } else { j.cmp(i) }));
        let mut out = Vec::with_capacity(v.len());
        for (_, _, (e, man)) in v {
            if !man && parked(m, e) {
                continue;
            }
            let (mut x, mut y) = (e.x * 16.0 - cx as f32, e.y * 16.0 - cy as f32);
            if e.obj.w > 1 && e.sheet.is_some() {
                // Castles and the like stand in the middle of the ground they cover.
                x += (e.obj.w - 1) as f32 * 8.0;
            }
            (x, y) = (x + e.nudge.0, y + e.nudge.1);
            if man || e.id < 0 || matches!(e.obj.kind(), 6 | 17) {
                y -= self.d.ways.feet;
            }
            if m.wrap {
                let (w, h) = ((m.w * 16) as f32, (m.h * 16) as f32);
                x = (x + w / 2.0).rem_euclid(w) - w / 2.0;
                y = (y + h / 2.0).rem_euclid(h) - h / 2.0;
            }
            // Pictures stand on their lower edge and can be as tall as the view.
            let far = if e.id > 0 && e.sheet.is_some() { 256.0 } else { 64.0 };
            if x < -far || y < -64.0 || x > lo.w as f32 + far || y > lo.h as f32 + far {
                continue;
            }
            out.push((e, man, x, y));
        }
        out
    }
    /// One step of the field loop.  Returns false when the title is wanted.
    pub fn field_loop(&mut self) -> crate::script::Flow {
        use crate::script::Flow;
        loop {
            self.f.event = false;
            if self.sounded != self.s.ride {
                // (`FieldController.ChangeTransportation`)
                self.field_sounds();
            }
            self.screen = "walk";
            if std::mem::take(&mut self.f.fresh) {
                self.p.hit |= std::mem::take(&mut self.f.asked);
            } else {
                self.f.free = true;
                self.field_frame();
                self.f.free = false;
                self.end_frame();
            }
            match self.field_events() {
                None => {}
                Some(Flow::Go) => continue,
                Some(f) => return f,
            }
            match self.field_buttons() {
                None => {}
                Some(Flow::Go) => continue,
                Some(f) => return f,
            }
            if self.among_lights() {
                self.f.men[0].t = 0.0;
                continue;
            }
            let pick = |a: (u32, usize), b: (u32, usize)| [a, b].into_iter().find(|w| self.held(w.0)).map(|w| w.1);
            let rise = pick((pad::UP, 0), (pad::DOWN, 2));
            let side = pick((pad::RIGHT, 1), (pad::LEFT, 3));
            let (dir, slant) = match (side, rise) {
                (Some(s), Some(r)) if self.can_slant(s, r) => (s, Some(r)),
                (Some(s), Some(r)) => (self.along(s, r), None),
                (Some(d), None) | (None, Some(d)) => (d, None),
                (None, None) => {
                    self.f.men[0].t = 0.0;
                    continue;
                }
            };
            match self.walk(dir, slant) {
                Flow::Go => {}
                f => return f,
            }
        }
    }
    /// What happens by itself: scenes asked for, countdowns, traps, people met.
    /// None when there was nothing.
    fn field_events(&mut self) -> Option<crate::script::Flow> {
        use crate::script::Flow;
        if let Some(s) = self.loading.take() {
            self.s = *s;
            return Some(Flow::Reload);
        }
        // A scene asked for by a self-test plays now.
        if self.jump.is_some() {
            let map = self.s.at.map;
            return Some(self.run_script("", map));
        }
        // A scene's countdown: at zero its script plays.
        if let Some((t, s)) = self.s.timer.as_mut().filter(|_| !self.s.timer_held) {
            *t -= self.dt;
            if *t <= 0.0 {
                let s = s.clone();
                self.s.timer = None;
                let map = self.s.at.map;
                if s.is_empty() {
                    return Some(Flow::Go);
                }
                return Some(self.run_script(&s, map));
            }
        }
        for g in &mut self.f.gimmicks {
            g.1 -= self.dt;
        }
        if self.f.men[0].mv.is_some() {
            return Some(Flow::Go);
        }
        if let Some(g) = self.f.gimmicks.iter_mut().find(|g| g.1 <= 0.0) {
            g.1 += g.2;
            let name = g.0;
            return Some(self.gimmick(name));
        }
        if let Some((script, whom)) = self.f.met.take() {
            self.f.vars[0] = whom;
            let name = self.d.s("script", script, "script_name").to_string();
            let map = self.s.at.map;
            return Some(self.run_script(&name, map));
        }
        // Shortcuts used only when pictures of a screen are wanted.
        if let Some(n) = self.probe.remove("go_parties") {
            self.form(crate::six_party::Forming::Parties(n as usize), &[]);
            self.rebuild_men();
            return Some(Flow::Go);
        }
        if let Some(n) = self.probe.remove("go_shop") {
            self.shop(n / 1000, "", "");
            return Some(Flow::Go);
        }
        if let Some(n) = self.probe.remove("go_fight") {
            let boss = self.probe.remove("go_boss").is_some();
            if self.fight(n / 1000, n % 1000, false, boss) == crate::battle::Outcome::Lost {
                return Some(Flow::Title);
            }
            if let Some(s) = self.after_fight.take() {
                let map = self.s.at.map;
                match self.run_script(&s, map) {
                    Flow::Go => {}
                    f => return Some(f),
                }
            }
            self.f.fade_to = (0.0, 4.0);
            return Some(Flow::Go);
        }
        if let Some(n) = self.probe.remove("go_map") {
            return Some(self.travel(n / 1000, n % 1000, 0));
        }
        None
    }
    /// The buttons other than the directions. None when none was pressed.
    fn field_buttons(&mut self) -> Option<crate::script::Flow> {
        use crate::script::Flow;
        if self.hit(pad::MINI) {
            self.settings.minimap = !self.settings.minimap;
            self.move_sound();
        }
        // Hurrying is for towns and dungeons only.
        if self.hit(pad::WALKRUN) && !self.d.is_world(self.s.at.map) {
            self.settings.run = !self.settings.run;
            let n = if self.settings.run { 21 } else { 22 };
            self.tell(&format!("MSG_SYSTEM_CS_0_{n:03}"));
        }
        if self.hit(pad::FIGHTS) {
            self.settings.encounters = !self.settings.encounters;
            let n = if self.settings.encounters { 19 } else { 20 };
            self.tell(&format!("MSG_SYSTEM_CS_0_{n:03}"));
        }
        if self.hit(pad::PAUSE) {
            // The original opens its menus with the same "choice" sound as
            // any other selection.
            self.move_sound();
            return Some(self.pause_menu());
        }
        if self.hit(pad::MENU) && self.s.ride == 3 && self.s.flown == 0 && self.six_view() {
            return Some(self.go_aboard());
        }
        if self.hit(pad::MENU) {
            self.move_sound();
            return Some(self.main_menu());
        }
        if self.hit(pad::MAP) {
            self.map_page();
            return Some(Flow::Go);
        }
        // (LT or Z, `FieldMap.UpdatePlayerStatePlay`; X always opens the map)
        if self.many_parties() && self.s.next_slot().is_some() && self.hit(pad::PGUP) {
            return Some(self.next_party());
        }
        if self.s.ride == 5 && self.d.ways.birds_seat && self.six_view() {
            return self.ride_bird();
        }
        if self.hit(pad::PGUP) || self.hit(pad::PGDN) {
            // Another member takes the lead.
            let n = self.s.party.len();
            if self.hit(pad::PGUP) {
                self.s.party.rotate_left(1);
            } else {
                self.s.party.rotate_right(1);
            }
            for i in 0..n {
                self.f.men[i].sheet = self.leader_sheet(i);
            }
            self.move_sound();
            return Some(Flow::Go);
        }
        if self.s.ride == 3 && self.six_view() {
            return Some(self.fly_by_hand());
        }
        if self.hit(pad::OK) {
            return Some(self.act());
        }
        None
    }
    /// Shows the name of a quick setting in the place of the map's title.
    fn tell(&mut self, key: &str) {
        self.move_sound();
        self.f.title = Some((self.d.msg(key).to_string(), 0.0));
    }
    pub fn field_music(&self) -> i32 {
        match self.s.ride {
            r @ 3..=5 if self.d.is_world(self.s.at.map) && self.d.i("transportation", self.transport(r), "bgm_id") > 0 => {
                self.d.i("transportation", self.transport(r), "bgm_id")
            }
            _ => self.d.i("map", self.s.at.map, "bgm_id"),
        }
    }
}
