//! What a fight looks like: figures, shadows, numbers, effects and windows.
use super::blows::FLASH_LASTS;
use super::*;
use crate::draw::dye;

/// `monster_flag_id` of what belongs to another foe.
const PART: i32 = 3;
/// Such a part stands 10 nearer than the others, who stand 0.05 nearer for
/// every dot further down (anim log of the original: Ymir's shell at height
/// -10 has depth -0.5, his head at -6 has -10.3): drawn over the rest of it.
const PART_NEARER: i32 = 200;

pub(super) struct Pop {
    /// The word for a blow that went wide.
    pub(super) miss: bool,
    pub(super) text: String,
    pub(super) color: u32,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) t: f32,
}

/// The battle's own digits (0..9, then green copies for healing) and the
/// words "HIT" and "HITS", from the original's damage display.
#[derive(Default)]
pub(super) struct Digits {
    white: Vec<Img>,
    green: Vec<Img>,
    hit: Option<Img>,
    hits: Option<Img>,
    /// The word "MISS", which hops like a number.
    pub(super) miss: Option<Img>,
}

impl Digits {
    pub(super) fn load(root: &std::path::Path) -> Digits {
        let get = |n: &str| Img::load(&root.join("effect").join(format!("battle_common_damagenumber_{n}.png")));
        let white: Vec<Img> = (0..10).filter_map(|k| get(&k.to_string())).collect();
        if white.len() != 10 {
            return Digits::default();
        }
        // Healing shows the same digits in green (colour estimated).
        let green = white
            .iter()
            .map(|im| {
                let mut g = im.clone();
                for c in &mut g.px {
                    if *c >> 24 != 0 && (*c & 0xff) > 0x80 {
                        *c = (*c & 0xff000000) | 0x58f070;
                    }
                }
                g
            })
            .collect();
        Digits { white, green, hit: get("hit_2"), hits: get("hits_2"), miss: get("miss_2") }
    }
    fn ready(&self) -> bool {
        self.white.len() == 10
    }
    /// Width on the 640x480 screen of a picture `w` dots wide: the original
    /// draws these at 5/6 of the size of everything else.
    fn size(w: i32) -> i32 {
        (w * 5 + 1) / 3
    }
    fn width(&self, n: &str) -> i32 {
        n.bytes().map(|b| Self::size(self.white[(b - b'0') as usize].w)).sum()
    }
    /// Draws a number with its left edge at `x` and top at `y`; `lift` gives
    /// each digit's rise (in screen dots) from its place in the number.
    fn draw(&self, hi: &mut Img, n: &str, x: i32, y: i32, green: bool, lift: &dyn Fn(usize) -> i32) {
        let set = if green { &self.green } else { &self.white };
        let mut at = x;
        for (k, b) in n.bytes().enumerate() {
            let im = &set[(b - b'0') as usize];
            let (w, h) = (Self::size(im.w), Self::size(im.h));
            hi.stretch(im, (0, 0, im.w, im.h), (at, y - lift(k), w, h), O);
            at += w;
        }
    }
}

/// The monsters' shadow on the ground (reference pictures of the original):
/// the figure upside down, squashed to an eighth of its height, dark and see-
/// through, lying across the line of its feet (two thirds above it, behind
/// the figure) and 3 dots to the right (**estimated** sizes).
const SHADOW_SQUASH: i32 = 8;
const SHADOW_SHIFT: i32 = 3;
const SHADOW_COLOUR: u32 = 0x60000000;

pub(super) fn ground_shadow(p: &Img) -> (Img, i32) {
    let solid = |x: i32, y: i32| p.px[(y * p.w + x) as usize] >> 24 > 127;
    let foot = (0..p.h).rev().find(|&y| (0..p.w).any(|x| solid(x, y))).unwrap_or(p.h - 1);
    let h = ((foot + 1) / SHADOW_SQUASH).max(1);
    let mut s = Img::new(p.w, h);
    for y in 0..h {
        let from = foot - y * SHADOW_SQUASH;
        for x in 0..p.w {
            if (0..SHADOW_SQUASH).any(|k| from - k >= 0 && solid(x, from - k)) {
                s.px[(y * p.w + x) as usize] = SHADOW_COLOUR;
            }
        }
    }
    (s, foot - h * 2 / 3)
}

/// How high (in the original's dots) a damage digit stands above its place,
/// `t` seconds after it starts: a hop of 13 dots, then one of 3, still by
/// 0.3 s (anim logs of the original, FF5_DamageFont).
fn hop(t: f32) -> f32 {
    let arc = |c: f32, w: f32, h: f32| {
        let u = (t - c) / w;
        if u.abs() < 1.0 {
            h * (1.0 - u * u)
        } else {
            0.0
        }
    };
    arc(0.075, 0.09, 13.3).max(arc(0.213, 0.06, 3.2))
}

pub fn monster_picture(d: &crate::data::Data, id: i32) -> Option<Img> {
    monster_asset(d, d.i("monster", id, "monster_asset_id"))
}
/// A fight's painted ground, its middle down to the very bottom (the painted
/// part sits inside a black rim).
pub fn ground(lo: &mut Img, b: &Img) {
    let w = lo.w.min(b.w - 40);
    let h = 232.min(b.h - 24);
    let x = (lo.w - w) / 2;
    lo.part(b, ((b.w - w) / 2, 12, w, h), x, 0, O);
    // The last rows are mirrored to reach the edge of a 4:3 screen.
    for k in 0..lo.h - h {
        lo.part(b, ((b.w - w) / 2, 12 + h - 1 - k, w, 1), x, h + k, O);
    }
}
/// A picture by its row of monster_asset.csv.
pub fn monster_asset(d: &crate::data::Data, a: i32) -> Option<Img> {
    Img::load(&d.root.join("monster").join(format!("{}_{}.png", d.s("monster_asset", a, "group_name"), d.s("monster_asset", a, "asset_name"))))
}

/// How the effects playing change the look of a fighter.
struct Looks {
    dye: Option<dye::Dye>,
    melt: Option<(std::sync::Arc<crate::fx::paint::Tex>, f32)>,
    sway: (f32, f32),
    bend: crate::fx::bend::Bend,
}

impl Battle {
    /// A part of another foe (FFVI: Ymir's head, the Blades, Rahu and Ketu).
    fn is_part(&self, d: &crate::data::Data, i: usize) -> bool {
        let u = &self.units[i];
        self.rules == Rules::Six
            && u.hero.is_none()
            && d.group("monster_flag_group", d.i("monster", u.monster, "monster_flag_group_id"), "monster_flag_id").contains(&PART)
    }
    // ---- picture --------------------------------------------------------
    pub fn draw(&mut self, g: &mut Game) {
        if g.hit(pad::HALT) && !self.spoils && !g.hush {
            self.halt(g);
        }
        g.screen = self.screen;
        if g.second_on() {
            self.below(g);
        }
        self.lived += g.dt * self.speed;
        self.six_fill(g);
        g.probe.insert("foe_hp", self.foes().map(|i| self.units[i].hp.max(0)).sum());
        self.draw_backdrop(g);
        g.lo.ox = (g.lo.w - 320).max(0) / 2;
        self.play_effects(g);
        let rest: Vec<&'static str> = (0..self.units.len()).map(|i| self.six_rest(g, i)).collect();
        let cheer = self.six_cheer(g);
        let lo = &mut g.lo;
        for d in self.show.iter().chain(self.story.plays.iter().filter_map(|p| p.show.as_ref())).map(|s| s.backdrop()).chain(self.story.dim) {
            crate::draw::dye::dye(&mut lo.px, &d);
        }
        for b in self.show.iter().chain(self.story.plays.iter().filter_map(|p| p.show.as_ref())).map(|s| s.bend(None)).filter(|b| !b.still()) {
            let to = b.of(lo, true).0;
            lo.px.copy_from_slice(&to.px);
        }
        // Filmed on planes of their own, two behind everyone and two before
        // (FxQuad3, 1, 0, 2 by depth); 4 is among the fighters.
        for layer in [3, 1, 4] {
            for e in self.show.iter().chain(&self.echoes).chain(self.story.plays.iter().filter_map(|p| p.show.as_ref())) {
                Self::paint_layer(Some(e), &mut self.scene, &mut self.sheet, layer, lo);
            }
        }
        let mut order: Vec<usize> = (0..self.units.len()).collect();
        order.sort_by_key(|&i| (-self.show.as_ref().map_or(0, |s| s.deep(i)), self.units[i].y + if self.is_part(&g.d, i) { PART_NEARER } else { 0 }));
        self.watch_parts(&g.d, &order);
        for a in self.arms.iter().filter(|a| a.behind) {
            a.draw(&mut g.lo);
        }
        for i in order {
            self.draw_unit(g, i, rest[i], cheer);
        }
        for a in self.arms.iter().filter(|a| !a.behind) {
            a.draw(&mut g.lo);
        }
        for m in self.marks.iter().filter(|m| !self.room.away || self.units[m.0].hero.is_none()) {
            Self::paint_layer(Some(&m.2), &mut self.scene, &mut self.sheet, 0, &mut g.lo);
        }
        // Layer 5: those layer-4 parts that cover their targets (fx::Cast::front).
        for layer in [5, 0, 2] {
            Self::paint_layer(self.show.as_ref(), &mut self.scene, &mut self.sheet, layer, &mut g.lo);
            for e in self.echoes.iter().chain(self.story.plays.iter().filter_map(|p| p.show.as_ref())) {
                Self::paint_layer(Some(e), &mut self.scene, &mut self.sheet, layer, &mut g.lo);
            }
        }
        if let Some((x, y)) = self.show.as_ref().map(|s| s.shake()).filter(|s| *s != (0, 0)) {
            let was = g.lo.clone();
            g.lo.blit(&was, x, y);
        }
        if self.story.memory {
            gfx::yellow(&mut g.lo);
        }
        let mut bare = false;
        if let Some((s, figure)) = &self.veil {
            s.scene(0, &mut self.scene);
            crate::fx::paint::paint(&self.scene, &mut g.lo, None);
            if *figure && s.figure() {
                let mut lo = std::mem::take(&mut g.lo);
                g.draw_leader(&mut lo);
                g.lo = lo;
            }
            bare = s.cover() > 0.5;
        }
        g.enlarge();
        g.lo.ox = 0;
        if bare {
            return;
        }
        if let Some(a) = self.active {
            let u = &self.units[a];
            let (x, y) = ((u.x + u.shift as i32) * 2, (u.y - u.h) * 2 - 14 + ((g.time * 6.0).sin() * 2.0) as i32);
            g.hi.tri(x, y + 1, 11, 2, 0xff303840);
            g.hi.tri(x, y, 9, 2, WHITE);
        }
        if self.flash > 0.0 {
            if self.flash <= FLASH_LASTS {
                let (color, alpha) = g.d.critical_flash();
                g.hi.fade(color, alpha);
            }
            // (real time, whatever the battle speed: `Task.Delay`)
            self.flash -= g.dt;
        }
        self.draw_numbers(g);
        // Doom's count over the head.
        for u in self.units.iter().filter(|u| u.up() && !u.hidden) {
            if let Some(n) = u.clock.doom {
                g.hi.text_c(u.x * 2, (u.y - u.h.max(24)) * 2 - 16, &n.to_string(), WHITE);
            }
        }
        self.draw_hits(g);
        if !self.banner.is_empty() {
            let timed = g.d.ways.gauges && !g.s.timer_hidden && g.s.timer.is_some();
            name_window(g, &self.banner, timed);
        }
        // The scene's countdown, where the field shows it.
        if let Some((t, _)) = g.s.timer.as_ref().filter(|_| g.d.ways.gauges && !g.s.timer_hidden) {
            let s = t.max(0.0) as i32;
            let txt = format!("{:02}:{:02}", s / 60, s % 60);
            g.hi.window(W - 120, 12, 108, 36);
            g.hi.text_c(W - 66, 22, &txt, WHITE);
        }
        self.panel(g);
        self.watch(g);
        if self.story.shade.1 > 0.0 {
            g.hi.fade(0xff000000, self.story.shade.1);
        }
    }
    /// What lies behind everyone, and the whole of it closer or paler while a
    /// fight opens.
    fn draw_backdrop(&mut self, g: &mut Game) {
        // (Chadarnook's field has two more pictures, put up by its effects)
        if let Some(n) =
            self.show.iter().chain(self.story.plays.iter().filter_map(|p| p.show.as_ref())).find_map(|s| s.ground()).filter(|n| *n != self.painted.1)
        {
            let more = if n > 0 { format!("_{}", n + 1) } else { String::new() };
            if let Some(b) = Img::load(&g.d.root.join("monster").join(format!("{}{more}.png", self.painted.0))) {
                self.backdrop = Some(b);
            }
            self.painted.1 = n;
        }
        if let Some(f) = &mut self.field {
            f.step(g.dt);
        }
        let lo = &mut g.lo;
        // Everyone stands in the middle 320 columns; on a wider screen only
        // the backdrop reaches the sides.
        lo.ox = 0;
        lo.clear(0xff000000);
        if let (Some(b), Some(f)) = (&self.backdrop, self.field.as_ref().filter(|f| f.runs())) {
            f.paint(lo, b);
        } else if let Some(b) = &self.backdrop {
            let w = lo.w.min(b.w - 40);
            let x = (lo.w - w) / 2;
            // A tall one (the last fight's tower) begins at its foot and is
            // climbed by the battle script: its own rows, no rim. The
            // original's screen starts 8 rows below ours.
            if b.h > 300 {
                let top = *self.story.view.get_or_insert((b.h - 216) as f32) as i32 - 8;
                let jolt = if self.story.trembles { ((g.time * 30.0) as i32 * 7919 % 5) - 2 } else { 0 };
                let rows = lo.h.min(b.h - top);
                lo.part(b, ((b.w - w) / 2, top, w, rows), x + jolt, 0, O);
                for k in rows..lo.h {
                    lo.part(b, ((b.w - w) / 2, 2 * b.h - 1 - top - k, w, 1), x + jolt, k, O);
                }
            } else {
                ground(lo, b);
            }
        }
        if let Some(f) = &self.field {
            f.finish(lo, &mut self.scene);
        }
        let (size, clear, behind) = self.back;
        if size > 1.0 || clear < 1.0 {
            let all = lo.clone();
            let (w, h) = ((all.w as f32 / size) as i32, (all.h as f32 / size) as i32);
            lo.clear(behind);
            if clear > 0.0 {
                lo.stretch(&all, ((all.w - w) / 2, (all.h - h) / 2, w, h), (0, 0, all.w, all.h), Opt { alpha: (clear.min(1.0) * 256.0) as u32, ..O });
            }
        }
    }
    /// One fighter, as the effects playing colour, move and dissolve them.
    fn draw_unit(&mut self, g: &mut Game, i: usize, rest: &'static str, cheer: Option<&'static str>) {
        let dye = self
            .show
            .iter()
            // (a weapon's effects play beside: Thunder Blade's gold, `strikes-1`)
            .chain(&self.echoes)
            .map(|s| s.dye(i))
            .chain(self.story.plays.iter().filter_map(|p| p.show.as_ref()).map(|s| s.dye(i)))
            .chain(self.marks.iter().filter(|m| m.0 == i).map(|m| m.2.dye(i)))
            // What a scene's effect left on them.
            .chain(self.story.worn.iter().filter(|w| w.0 == i).map(|w| dye::Dye { mul: w.1, ..dye::PLAIN }))
            .find(|d| *d != dye::PLAIN);
        let shows = || self.show.iter().chain(&self.echoes).chain(self.story.plays.iter().filter_map(|p| p.show.as_ref()));
        let melt = shows().find_map(|s| s.melt(i));
        let sway = shows().map(|s| s.sway(i)).find(|w| *w != (0.0, 0.0)).unwrap_or_default();
        let clear = self.story.party.map_or(1.0, |p| p.0);
        let bend = shows().map(|s| s.bend(Some(i))).find(|b| !b.still()).unwrap_or_default();
        let trail = shows().find_map(|s| s.trail(i));
        let aside = shows().map(|s| s.aside(i)).find(|a| *a != (0.0, 0.0)).unwrap_or_default();
        self.leave_copies(g, i, trail);
        let white = if self.units[i].hero.is_some() { self.room.white } else { 0.0 };
        let dye = if white > 0.0 { Some(dye::Dye { run: ([1.0; 3], [1.0; 3], 0.0, white), ..dye.unwrap_or(dye::PLAIN) }) } else { dye };
        let looks = Looks { dye, melt, sway, bend };
        let aloft = self.aloft(i);
        let gone = g.time < self.vanished.1 && self.vanished.0.contains(&i);
        let u = &mut self.units[i];
        if u.away || u.lost || aloft || gone || u.hero.is_some() && (clear <= 0.0 || self.room.away) {
            return;
        }
        if self.rules == Rules::Six && (self.mech.is_none() || u.hero.is_none()) {
            // (its fighters don't flicker when they are hit)
            u.blink = 0.0;
        }
        if u.blink > 0.0 {
            u.blink -= g.dt * self.speed;
        }
        let flicker = u.up() && u.blink > 0.0 && (u.blink * 24.0) as i32 % 2 == 0;
        let stood = (u.x, u.y);
        (u.x, u.y) = (u.x + aside.0.round() as i32, u.y - aside.1.round() as i32);
        if u.hero.is_none() {
            self.draw_foe(g, i, looks, flicker);
        } else {
            // (carried off by an effect)
            let n = self.units[..i].iter().filter(|u| u.hero.is_some()).count();
            let foot = self.spot(&g.d, i);
            let (dx, dy) = self.show.as_ref().map_or((0.0, 0.0), |s| s.rides(n, (foot.x, foot.y)));
            let u = &mut self.units[i];
            let was = (u.x, u.y);
            (u.x, u.y) = (u.x + dx.round() as i32, u.y - dy.round() as i32);
            self.draw_hero(g, i, looks, clear, rest, cheer);
            (self.units[i].x, self.units[i].y) = was;
        }
        (self.units[i].x, self.units[i].y) = stood;
    }
    fn draw_foe(&mut self, g: &mut Game, i: usize, looks: Looks, flicker: bool) {
        let Looks { dye, melt, sway, bend } = looks;
        let above = self.story.above as i32;
        let lo = &mut g.lo;
        let turned = self.units[i].turn != six_states::looks_away(&g.d, &self.units[i]);
        let u = &mut self.units[i];
        let to = if u.up() && !u.hidden { 1.0 } else { 0.0 };
        if !u.ends && (u.up() || u.hidden || u.gone) {
            u.fade += (to - u.fade).clamp(-g.dt * 2.5 * self.speed, g.dt * 2.5);
        }
        if u.fade <= 0.0 || flicker {
            return;
        }
        let sprite = u.guises.iter().find(|q| q.0 == u.pose).map_or(u.sprite, |q| q.1);
        let p = &self.pics[sprite];
        let going = u.fall.going(p.h);
        let x = u.x - p.w / 2 + u.shift as i32 + going.as_ref().map_or(0, |k| k.aside as i32);
        let down = going.as_ref().map_or(0, |k| k.down as i32);
        // Nothing under one that hangs in the air (Kefka at the last).
        let grows = u.coming.filter(|c| c.0.grows());
        let above = above + u.coming.map_or(0, |(way, t)| way.away(t).1 as i32);
        if grows.is_none_or(|c| c.0 != come::Way::Boss) && !u.ends && !story::last_kefka(g.d.ways.battle, u) {
            let (sh, foot) = &self.shadows[sprite];
            let thin = match (grows, going.as_ref()) {
                (Some((way, t)), _) => Some(self.growth.show(sh, way, t, &self.dots)),
                (_, Some(k)) => {
                    let mut im = sh.clone();
                    fall::crumble(&mut im, &self.dots, k.left);
                    Some(im)
                }
                _ => None,
            };
            lo.part(
                thin.as_ref().unwrap_or(sh),
                (0, 0, sh.w, sh.h),
                x + SHADOW_SHIFT,
                u.y - p.h + foot - u.coming.map_or(0, |(way, t)| way.away(t).1 as i32),
                Opt { flip: turned, alpha: (u.fade.clamp(0.0, 1.0) * 256.0) as u32, ..O },
            );
        }
        if u.glow > 0.0 {
            u.glow -= g.dt * self.speed / 1.5;
        }
        // Lit for the first half of every flash.
        let dye = if u.glow > 0.0 && (u.glow / FLASH_SECS).fract() > 0.5 {
            Some(dye::ACTING)
        } else if let Some(d) = going.as_ref().and_then(|k| k.dye) {
            Some(d)
        } else if u.fade < 1.0 && !u.ends {
            Some(fall::DYE)
        } else {
            dye
        };
        if let Some((way, t)) = grows {
            lo.part(&self.growth.show(p, way, t, &self.dots), (0, 0, p.w, p.h), x, u.y - p.h, Opt { flip: turned, ..O });
            crate::base::trace::body("foe", i, if u.guises.is_empty() { &u.name } else { u.pose }, (x, u.y - p.h, p.w, p.h), t.min(1.0), false);
            return;
        }
        let mut dyed = dye.or(melt.as_ref().map(|_| dye::PLAIN)).map(|d| p.dyed(0, 0, p.w, p.h, &d));
        if let (Some(im), Some((by, left))) = (dyed.as_mut(), &melt) {
            crate::fx::paint::melt(im, by, *left);
        } else if let Some(im) = dyed.as_mut() {
            fall::crumble(im, &self.dots, going.as_ref().map_or(u.fade, |k| k.left));
        }
        let hollow = u.ghost.then(|| six_states::outline(dyed.as_ref().unwrap_or(p)));
        let (im, at) = (hollow.as_ref().or(dyed.as_ref()).unwrap_or(p), (x + sway.0.round() as i32, u.y - p.h + down - above - sway.1.round() as i32));
        if bend.still() {
            lo.part(im, (0, 0, p.w, p.h), at.0, at.1, Opt { flip: turned, ..O });
        } else {
            let (im, px, py) = bend.of(im, false);
            lo.part(&im, (0, 0, im.w, im.h), at.0 - px, at.1 - py, Opt { flip: turned, ..O });
        }
        crate::base::trace::body(
            "foe",
            i,
            if u.guises.is_empty() { &u.name } else { u.pose },
            (x, u.y - p.h + down, p.w, p.h),
            going.map_or(u.fade, |k| k.left),
            false,
        );
    }
    /// The picture that shows how a hero is, and whether it is a walk.
    fn hero_pose(&self, g: &Game, u: &Unit, s: &Sheet, rest: &'static str, cheer: Option<&'static str>) -> (&'static str, bool) {
        let mech = self.mech.as_ref();
        let pose = if self.story.staged {
            u.pose
        } else if u.has(KO()) || u.hp == 0 {
            "Down_00"
        } else if u.blink > 0.0 {
            "Damage_00"
        } else if u.pose == "Win_00" && cheer.is_some() {
            cheer.unwrap_or(u.pose)
        } else if u.pose != "Default_00" {
            u.pose
        } else if u.has(STONE()) || u.has(SLEEP()) || u.has(PARALYSIS()) || u.has(POISON()) || g.d.near_death(u.hp, u.mhp) {
            "Dying_00"
        } else if u.defending {
            "Ready_00"
        } else if self.story.runs {
            // Running from the Phantom Train all the while.
            ["WalkL_00", "WalkL_01", "WalkL_00", "WalkL_02"][(g.frame / 8 % 4) as usize]
        } else if self.rules == Rules::Six && mech.is_none() {
            rest
        } else {
            "Default_00"
        };
        // In the armour the machine is drawn first and the rider over
        // it, only its top 24 rows, their foot 24 dots above the
        // machine's (anim logs of the original at Narshe: the rider's
        // picture is shifted a quarter down in its frame and cut off;
        // Idle_00 standing, its walking pictures while the machine
        // walks; the machine WalkL_01 standing). Near death the rider sits
        // bowed, knocked out they lie across it (tests/cases/ff6/armor-fallen).
        let walking = pose.starts_with("WalkL_");
        let pose = match mech {
            Some(_) if walking => pose,
            Some(_) if s.rects.contains_key("Idle_00") && matches!(pose, "Default_00" | "Ready_00") => "Idle_00",
            _ => pose,
        };
        (pose, walking)
    }
    fn draw_hero(&mut self, g: &mut Game, i: usize, looks: Looks, clear: f32, rest: &'static str, cheer: Option<&'static str>) {
        let dye = looks.dye;
        let u = &self.units[i];
        let Some(s) = form(&self.forms, u).or(self.sheets.get(u.hero.unwrap()).and_then(|s| s.as_ref())) else { return };
        let (pose, walking) = self.hero_pose(g, u, s, rest, cheer);
        self.watch_pose(i, pose, s.rects.contains_key(pose));
        let lo = &mut g.lo;
        if let Some(&(sx, sy, w, h)) = s.rects.get(pose).or_else(|| s.rects.get("Default_00")) {
            let x = u.x - w / 2 + u.shift as i32;
            if let Some(l) = self.light.as_ref().filter(|l| l.who == i) {
                let (x, y) = (x + l.off.0, u.y + l.off.1);
                lo.fill(x + 8, y - 3, 16, 3, 0x50000000);
                lo.part(&l.of(s.img.dyed(sx, sy, w, h, &dye::PLAIN)), (0, 0, w, h), x, y - h, Opt { add: true, ..O });
                crate::base::trace::body("hero", i, pose, (x, y - h, w, h), 1.0, false);
                return;
            }
            let o = Opt {
                flip: self.story.turned && matches!(pose, "Default_00" | "Idle_00") || u.flip != u.turn,
                alpha: (clear * if u.ghost { 90.0 } else { 256.0 }) as u32,
                ..O
            };
            // (behind the one who paints it)
            if let Some((by, left, clear)) = self.show.as_ref().and_then(|s| s.paints()).filter(|_| self.drawn.0 == Some(i)) {
                let mut im = self.pics[self.drawn.1].clone();
                crate::fx::paint::melt(&mut im, &by, left);
                lo.part(
                    &im,
                    (0, 0, im.w, im.h),
                    u.x + u.shift as i32 + six_moves::PAINTED.0 - im.w / 2,
                    u.y + six_moves::PAINTED.1 - im.h,
                    Opt { flip: true, alpha: (clear.clamp(0.0, 1.0) * 256.0) as u32, ..O },
                );
            }
            if let Some(m) = self.mech.as_ref().filter(|_| self.clad(i)) {
                let k = if walking && m.rects.contains_key(pose) { pose } else { "WalkL_01" };
                if let Some(&(mx, my, mw, mh)) = m.rects.get(k) {
                    let x = u.x - mw / 2 + u.shift as i32;
                    match dye {
                        Some(d) => lo.part(&m.img.dyed(mx, my, mw, mh, &d), (0, 0, mw, mh), x, u.y - mh, o),
                        None => lo.part(&m.img, (mx, my, mw, mh), x, u.y - mh, o),
                    }
                    crate::base::trace::body("armor", i, k, (x, u.y - mh, mw, mh), 1.0, false);
                }
                // (who lies is seen whole, 4 dots lower)
                let (rows, up) = if pose == "Down_00" { (h, 20) } else { ((h - 8).max(0), 24) };
                let top = u.y - up - rows;
                match dye {
                    Some(d) => lo.part(&s.img.dyed(sx, sy, w, rows, &d), (0, 0, w, rows), x, top, o),
                    None => lo.part(&s.img, (sx, sy, w, rows), x, top, o),
                }
                crate::base::trace::body("rider", i, pose, (x, top, w, rows), 1.0, false);
            } else {
                if clear >= 1.0 {
                    lo.fill(x + 8, u.y - 3, 16, 3, 0x50000000);
                }
                match dye {
                    _ if !looks.bend.still() => {
                        let (im, px, py) = looks.bend.of(&s.img.dyed(sx, sy, w, h, &dye.unwrap_or(dye::PLAIN)), false);
                        lo.part(&im, (0, 0, im.w, im.h), x - px, u.y - h - py, o);
                    }
                    Some(d) => lo.part(&s.img.dyed(sx, sy, w, h, &d), (0, 0, w, h), x, u.y - h, o),
                    None => lo.part(&s.img, (sx, sy, w, h), x, u.y - h, o),
                }
                crate::base::trace::body("hero", i, pose, (x, u.y - h, w, h), 1.0, false);
            }
        }
    }
    /// The numbers that hop up, and the words in their place.
    fn draw_numbers(&mut self, g: &mut Game) {
        let digits = &self.digits;
        for p in &mut self.pops {
            // Real seconds at the usual battle speed.
            p.t += g.dt * self.speed / 1.5;
            let number = digits.ready() && !p.text.is_empty() && p.text.bytes().all(|b| b.is_ascii_digit());
            if number {
                // Each digit starts its hop a moment after the one to its left.
                let w = digits.width(&p.text);
                let t = p.t;
                digits.draw(&mut g.hi, &p.text, p.x * 2 - w / 2, p.y * 2 - 8, p.color == GREEN, &|k| (hop(t - DIGIT_LAG * k as f32) * 2.0).round() as i32);
            } else if let (true, Some(im)) = (p.miss, &digits.miss) {
                let (w, h) = (Digits::size(im.w), Digits::size(im.h));
                g.hi.stretch(im, (0, 0, im.w, im.h), (p.x * 2 - w / 2, p.y * 2 - 8 - (hop(p.t) * 2.0).round() as i32, w, h), O);
            } else {
                let up = ((p.t * 7.5).min(1.0) * std::f32::consts::PI).sin() * 16.0;
                g.hi.text_c(p.x * 2, p.y * 2 - 7 - up as i32, &p.text, p.color);
            }
        }
        self.pops.retain(|p| p.t < POP_SECS);
    }
    /// How often the blow under way struck.
    fn draw_hits(&self, g: &mut Game) {
        let digits = &self.digits;
        if let Some((i, n)) = self.struck {
            let u = &self.units[i];
            let n = n.to_string();
            // Above where the damage will show, a little toward the middle.
            let toward = if u.hero.is_some() { -16 } else { 16 };
            let (x, y) = (u.x * 2 + toward, (u.y - u.h / 2) * 2 - 8 - 28);
            let word = if n == "1" { digits.hit.as_ref() } else { digits.hits.as_ref() };
            if let (true, Some(word)) = (digits.ready(), word) {
                let (ww, wh) = (Digits::size(word.w), Digits::size(word.h));
                let nw = digits.width(&n);
                let left = x - (nw + 2 + ww) / 2;
                digits.draw(&mut g.hi, &n, left, y, false, &|_| 0);
                g.hi.stretch(word, (0, 0, word.w, word.h), (left + nw + 2, y + Digits::size(10) - wh - 2, ww, wh), O);
            } else {
                let t = g.d.sys(if n == "1" { 41 } else { 288 }).to_string();
                let w = gfx::text_w(&n);
                g.hi.text_on(x, y, &n, WHITE, 2, 0x01000000);
                g.hi.text_on(x + w + 6, y, &t, WHITE, 2, 0x01000000);
            }
        }
    }
    fn paint_layer(show: Option<&fx::Show>, scene: &mut fx::Scene, sheet: &mut Vec<u32>, layer: usize, lo: &mut Img) {
        let Some(s) = show.filter(|s| s.has(layer)) else { return };
        s.scene(layer, scene);
        // (4 and 5 are among the fighters, straight onto the picture: Tiger's
        // sphere turns the fight itself into its negative, tests/cases/ff6/tiger)
        crate::fx::paint::paint(scene, lo, (0..=3).contains(&layer).then_some(sheet));
    }
    /// How far this picture moves effects on, and what flies with them. At the
    /// usual battle speed they run at the original's own pace.
    pub(super) fn effect_time(&self, g: &Game) -> f32 {
        g.dt * if g.auto_battle { 2.0 } else { self.speed / 1.5 }
    }
    /// Moves the effects on and keeps the signs of lasting conditions in step
    /// with who has them.
    fn play_effects(&mut self, g: &mut Game) {
        let dt = self.effect_time(g);
        self.falls(g, dt);
        // `frail` in a tour: any blow fells a monster, to get on with a scene.
        if g.probe.contains_key("frail") {
            for i in self.foes_up() {
                self.units[i].hp = self.units[i].hp.min(1);
            }
        }
        // `fell N`: the foe at place N falls (0: all of them).
        if let Some(n) = g.probe.remove("fell") {
            for i in self.foes().filter(|&i| n == 0 || self.units[i].place == n - 1).collect::<Vec<_>>() {
                if self.units[i].up() {
                    self.units[i].hp = 0;
                    self.units[i].cond = vec![(KO(), 0)];
                }
            }
        }
        // `undying`: the party's HP come back at once, to see a fight to its end.
        // (`undying 2`: the foes' as well, for what comes with time.)
        if let Some(n) = g.probe.get("undying").copied() {
            // (but one whom `cond` knocked out stays down)
            let down = g.probe.get("down").copied().unwrap_or(0);
            for (_, u) in self.units.iter_mut().enumerate().filter(|(i, u)| *i as i32 + 1 != down && (u.hero.is_some() || n == 2 && u.hp > 0)) {
                u.fell |= u.has(KO());
                u.cond.retain(|c| c.0 != KO() && c.0 != STONE());
                u.hp = u.mhp;
                u.lost = false;
            }
        }
        // `cond WHO N`: a condition (its row) comes over someone.
        if let Some(v) = g.probe.remove("do_cond") {
            let (who, c) = (v as usize / 10_000, v % 10_000);
            let of: Vec<usize> = if who < 10 { self.heroes().collect() } else { self.foes().collect() };
            if let Some(&i) = of.get((who % 10).max(1) - 1) {
                self.inflict(&g.d, i, c);
                if c == KO() {
                    g.probe.insert("down", i as i32 + 1);
                }
            }
        }
        // `herohp N`: the party is down to N.
        if let Some(n) = g.probe.remove("set_hero_hp") {
            for u in self.units.iter_mut().filter(|u| u.hero.is_some() && u.hp > 0) {
                u.hp = n.clamp(1, u.mhp);
            }
        }
        // `foehp N`: the foes are down to N, to reach a boss's next stage.
        if let Some(n) = g.probe.remove("set_foe_hp") {
            let one = g.probe.remove("set_foe_one").unwrap_or(0) as usize;
            let foes = self.foes_up();
            for (_, i) in foes.into_iter().enumerate().filter(|(k, _)| one == 0 || k + 1 == one) {
                let u = &mut self.units[i];
                u.hp = u.hp.min(if n < 0 { (u.mhp as f32 * -n as f32 / 100.0).ceil() as i32 } else { n });
            }
        }
        // The tour can ask for any effect, to look at it.
        if let Some(v) = g.probe.remove("show_fx") {
            let (id, how) = (v / 10, v % 10);
            let (heroes, foes) = (self.heroes_up(), self.foes_up());
            let (by, at) = match how {
                0 => (heroes[0], vec![foes[0]]),
                1 => (heroes[0], foes),
                2 => (foes[0], vec![heroes[0]]),
                3 => (heroes[0], vec![heroes[1]]),
                _ => (foes[0], heroes),
            };
            let spots: Vec<(usize, fx::Spot)> = at.iter().map(|&i| (i, self.spot(&g.d, i))).collect();
            self.show = g.effect(id).map(|e| fx::Show::new(e, (by, self.spot(&g.d, by)), &spots, how == 2 || how == 4, 77));
        }
        g.probe.insert("fx_on", self.show.is_some() as i32);
        if let Some(mut s) = self.show.take() {
            self.show_stands(g, &mut s);
            self.show = Some(s);
        }
        if self.show.as_mut().is_some_and(|s| !s.step(dt)) {
            let done = self.show.take();
            // (the burning ground in Terra's memory: `ff6/scene-flashback-end`)
            self.story.dim = done.as_ref().and_then(fx::Show::leaves_field).or(self.story.dim);
            if let Some(s) = done.filter(|_| g.time < self.vanished.1) {
                self.vanished.0 = (0..self.units.len()).filter(|&i| s.vanished(i)).collect();
            }
        }
        self.echoes.retain_mut(|s| s.step(dt));
        self.play_story(g, g.dt);
        if let Some(v) = g.probe.remove("mark") {
            let c = &mut self.units[(v / 1000) as usize].cond;
            c.retain(|c| c.0 == six_jump::ALOFT);
            c.push((v % 1000, 9));
        }
        let mut want: Vec<(usize, i32)> = vec![];
        for (i, u) in self.units.iter().enumerate().filter(|(_, u)| u.up() || (u.hero.is_some() && u.has(STONE()))) {
            // One sign at a time, the one that came last.
            if let Some(id) = u.cond.iter().rev().map(|c| g.d.i("condition", c.0, "battle_effect_asset_id")).find(|id| *id > 0) {
                want.push((i, id));
            }
        }
        self.marks.retain(|m| want.contains(&(m.0, m.1)));
        for (i, id) in want {
            let spot = self.spot(&g.d, i);
            match self.marks.iter_mut().find(|m| m.0 == i) {
                Some(m) => {
                    m.2.move_to(spot);
                    m.2.step(dt);
                }
                None => {
                    if let Some(e) = g.effect(id) {
                        self.marks.push((i, id, fx::Show::new(e, (i, spot), &[(i, spot)], false, g.frame as u32 * 7 + i as u32)));
                    }
                }
            }
        }
    }
    /// Where someone stands, in the effects' own measure.
    /// Tells a playing effect where its figures stand by now.
    pub(super) fn show_stands(&self, g: &Game, s: &mut fx::Show) {
        let cid = self.units.get(s.from).and_then(|u| u.hero).map_or(0, |h| g.s.party[h].cid);
        s.stand(cid, self.spot(&g.d, s.from), s.targets.iter().map(|&t| self.spot(&g.d, t)).collect());
    }
    pub(super) fn spot(&self, d: &Data, i: usize) -> fx::Spot {
        let u = &self.units[i];
        let (mut face, mut mouth) = ([0.0; 2], [0.0; 2]);
        if u.hero.is_none() {
            let a = d.i("monster", u.monster, "monster_asset_id");
            let f = |k: &str| d.i("monster_asset", a, k) as f32;
            (face, mouth) = ([f("face_x_position") * u.way(), f("face_y_position")], [f("mouth_x_position") * u.way(), f("mouth_y_position")]);
        }
        // In Magitek armor the figure is its rider, 32 dots wide and 24 above
        // the machine's foot, both when it acts and when it is met (the
        // original's Fire Beam at Narshe: its root at the foot + (-16, +24),
        // the beam itself 5 further right and 10 down; its Slime at Ymir).
        let (up, w) = if u.hero.is_some() && self.mech.is_some() { (RIDER_UP, 32.0) } else { (0.0, u.w as f32) };
        fx::Spot { x: u.x as f32 + u.shift - fx::MIDDLE.0, y: fx::MIDDLE.1 - u.y as f32 + up, w, h: u.h as f32, face, mouth }
    }
}

impl Game {
    pub fn effect(&self, id: i32) -> Option<std::sync::Arc<fx::Effect>> {
        if id <= 0 {
            return None;
        }
        let n = self.d.s("battle_effect_asset", id, "asset_name").to_lowercase();
        self.fx.lock().unwrap().get(&n)
    }
    /// Reads the effects this fight is sure to need while it opens.
    pub(super) fn expect_effects(&self, units: &[Unit]) {
        let d = &self.d;
        let mut ids: Vec<i32> = vec![];
        for u in units {
            match u.hero {
                Some(k) => ids.push(match d.kind(self.s.party[k].gear[0]) {
                    Kind::Weapon(w) => d.i("weapon", w, "battle_effect_asset_id"),
                    _ => d.i("weapon", 1, "battle_effect_asset_id"),
                }),
                None => ids.push(d.i("monster", u.monster, "battle_effect_asset_id")),
            }
        }
        ids.extend([1, 2]);
        ids.sort();
        ids.dedup();
        let names: Vec<String> = ids.into_iter().filter(|i| *i > 0).map(|i| d.s("battle_effect_asset", i, "asset_name").to_lowercase()).collect();
        let store = self.fx.clone();
        std::thread::spawn(move || {
            for n in names {
                if let Ok(mut s) = store.lock() {
                    s.get(&n);
                }
            }
        });
    }
}
/// The window at the top that names a move: as wide for
/// a short name as for a long one, 888 of the 1145 that the windows below take
/// (FFVI's `fx-1`, `throw-stars`; estimated for the other games). Beside the
/// scene's countdown (`timed`) it leaves that its corner (estimated).
fn name_window(g: &mut Game, text: &str, timed: bool) {
    let w = (gfx::text_w(text) + 60).max(if timed { 390 } else { 490 });
    g.hi.window((W - w) / 2, 8, w, 40);
    g.hi.text_c(W / 2, 21, text, WHITE);
}
