//! What is never right on a map, looked for on every picture (`base/watch.rs`).
use super::*;
use crate::base::watch::odd;
use crate::world::map::{Frame, Sheet};

/// Someone drawn in this picture.
struct Fig {
    id: i32,
    sheet: usize,
    kind: i32,
    at: (i32, i32),
    ride: i32,
    /// Whether the sheet has pictures of a person walking, and how many
    /// pictures what it shows now has.
    person: bool,
    pictures: usize,
    held: bool,
    frame: usize,
    alpha: u32,
}

#[derive(Default)]
struct Seen {
    frame: u64,
    map: i32,
    drawn: Vec<Fig>,
    /// Pairs in one figure, and for how long.
    twice: std::collections::HashMap<(i32, i32), f32>,
    /// What each thing showed last, and for how long.
    shown: std::collections::HashMap<i32, (usize, f32)>,
    /// The leader's walk: their dots gone and pictures changed at one pace.
    walk: (f32, u32, usize),
    way: (i32, bool),
    dark: f32,
    gone: f32,
    shut: f32,
    over: f32,
    /// The picture before this one that was painted (the robot paints few).
    last: u64,
}

thread_local! {
    static SEEN: std::cell::RefCell<Seen> = std::cell::RefCell::new(Seen::default());
}

impl Game {
    pub(super) fn watch_figure(&self, e: &Ent, s: &Sheet, f: &Frame, at: (f32, f32), alpha: u32) {
        if !crate::base::watch::on() {
            return;
        }
        let key = if e.forced && s.anims.contains_key(&e.anim) { e.anim.as_str() } else { e.facing() };
        let pictures = s.anims.get(key).or_else(|| s.anims.get("Default")).map_or(1, |a| {
            let mut n: Vec<_> = a.frames.iter().map(|f| (f.rect, f.flip, f.ox as i32, f.oy as i32)).collect();
            n.sort();
            n.dedup();
            n.len()
        });
        let person = s.anims.contains_key("WalkD") || s.anims.contains_key("WalkL");
        let fig = Fig {
            id: e.id,
            sheet: s as *const Sheet as usize,
            kind: e.obj.kind(),
            at: (at.0 as i32, at.1 as i32),
            ride: if e.id < -1000 { self.s.armor } else { e.ride },
            person,
            pictures,
            held: e.cue.is_some() || e.forced && e.repeat >= 0,
            frame: f as *const Frame as usize,
            alpha: (alpha as f32 * f.alpha) as u32,
        };
        SEEN.with(|s| {
            let mut s = s.borrow_mut();
            if s.frame != self.frame {
                s.frame = self.frame;
                s.drawn.clear();
            }
            if !s.drawn.iter().any(|d| d.id == e.id) {
                s.drawn.push(fig);
            }
        });
    }
    /// A mount looks the way it runs, or the way a scene says.
    pub(super) fn watch_mount(&self, e: &Ent, key: &str) {
        // (someone spoken to in mid-step turns round and ends that step)
        let Some(m) = e.mv.as_ref().filter(|_| crate::base::watch::on() && (e.led || !self.f.event)) else { return };
        if (m.dx.abs() - m.dy.abs()).abs() < 0.2 {
            return;
        }
        let told = ["WalkB", "WalkR", "Default", "WalkL"].into_iter().find(|w| e.forced && e.anim == *w);
        let to = if let Some(w) = told {
            w
        } else if m.dx.abs() > m.dy.abs() {
            if m.dx > 0.0 {
                "WalkR"
            } else {
                "WalkL"
            }
        } else if m.dy > 0.0 {
            "Default"
        } else {
            "WalkB"
        };
        if key != to {
            odd("mount", format!("under {} it faces {key} instead of {to} (map {}, {})", e.id, self.s.at.map, self.trace_script));
        }
    }
    /// Which file a sheet is, for the report.
    fn sheet_name(&self, s: usize) -> String {
        self.sheets.all.iter().find(|a| a.1.as_ref().is_some_and(|r| std::rc::Rc::as_ptr(r) as usize == s)).map_or_else(|| "?".into(), |a| a.0.clone())
    }
    /// Called with each picture of a map, a scene's or a walk's.
    pub(crate) fn watch_field(&self) {
        if !crate::base::watch::on() || !matches!(self.screen, "walk" | "event") {
            return;
        }
        SEEN.with(|s| self.look_field(&mut s.borrow_mut()));
    }
    fn look_field(&self, s: &mut Seen) {
        if s.frame != self.frame {
            return;
        }
        let since = self.frame - std::mem::replace(&mut s.last, self.frame);
        let dt = self.dt * since.min(8) as f32;
        if s.map != self.s.at.map {
            (s.map, s.frame) = (self.s.at.map, self.frame);
            s.twice.clear();
            s.shown.clear();
            (s.dark, s.gone) = (0.0, 0.0);
        }
        let place = format!("map {}, {}", s.map, if self.trace_script.is_empty() || self.screen == "walk" { "walking" } else { &self.trace_script });
        let clear = self.f.fade.1 < 0.5;
        let shows = |d: &Fig| clear && d.alpha > 128 && d.at.0 > -8 && d.at.0 < self.lo.w - 8 && d.at.1 > -8 && d.at.1 < self.lo.h - 8;
        let seen: Vec<&Fig> = s.drawn.iter().filter(|d| shows(d)).collect();
        // One hero in two places. (Soldiers and Moogles are many.)
        let mut pairs = Vec::new();
        for (k, a) in seen.iter().enumerate() {
            for b in seen[k + 1..].iter().filter(|b| b.sheet == a.sheet && a.person && ((a.at.0 - b.at.0).abs() > 3 || (a.at.1 - b.at.1).abs() > 3)) {
                pairs.push((a.id.min(b.id), a.id.max(b.id), a.sheet));
            }
        }
        s.twice.retain(|k, _| pairs.iter().any(|p| (p.0, p.1) == *k));
        for (a, b, sheet) in pairs {
            let t = s.twice.entry((a, b)).or_default();
            *t += dt;
            if *t > 0.4 && *t - dt <= 0.4 {
                let name = self.sheet_name(sheet);
                if self.is_hero(&name) {
                    let at = |id| s.drawn.iter().find(|d| d.id == id).map_or((0, 0), |d| d.at);
                    odd("twice", format!("{name} as {a} at {:?} and {b} at {:?} ({place})", at(a), at(b)));
                }
            }
        }
        for d in &seen {
            if d.ride > 1 && !d.person {
                odd("rides", format!("{} of kind {} sits in {} ({place})", self.sheet_name(d.sheet), d.kind, d.ride));
            }
        }
        // Things with several pictures that keep to one.
        s.shown.retain(|k, _| s.drawn.iter().any(|d| d.id == *k));
        for d in s.drawn.iter().filter(|d| shows(d) && d.pictures > 1 && !d.held && !(d.person || matches!(d.kind, 6 | 17))) {
            let e = s.shown.entry(d.id).or_insert((d.frame, 0.0));
            if e.0 == d.frame {
                e.1 += dt;
                if e.1 > 4.0 && e.1 - dt <= 4.0 {
                    odd("stands", format!("{} of kind {} keeps one of its {} pictures ({place})", self.sheet_name(d.sheet), d.kind, d.pictures));
                }
            } else {
                *e = (d.frame, 0.0);
            }
        }
        self.look_at_leader(s, &place, clear, dt, since == 1);
    }
    fn look_at_leader(&self, s: &mut Seen, place: &str, clear: bool, dt: f32, each: bool) {
        let free = self.screen == "walk" && !self.f.event && self.f.jobs.is_empty();
        s.dark = if free && !clear { s.dark + dt } else { 0.0 };
        if s.dark > 3.0 {
            odd("dark", format!("the picture stays dark while the party may walk ({place})"));
        }
        let Some(e) = self.f.men.first() else { return };
        let here = s.drawn.iter().find(|d| d.id == e.id);
        s.gone = if free && clear && here.is_none_or(|d| d.alpha < 128) && self.s.ride <= 1 && !self.f.bird { s.gone + dt } else { 0.0 };
        if s.gone > 2.0 {
            odd("gone", format!("the leader isn't seen while the party may walk ({place})"));
        }
        if free && clear {
            let mut over = None;
            for d in s
                .drawn
                .iter()
                .filter(|d| d.id < 0 && d.id > -1000 && d.alpha > 128 && here.is_some_and(|h| (h.at.0 - d.at.0).abs() < 4 && (h.at.1 - d.at.1).abs() < 4))
            {
                over = Some((d.sheet, d.id));
            }
            s.over = if over.is_some() { s.over + dt } else { 0.0 };
            if let Some((sheet, id)) = over.filter(|_| s.over > 0.5) {
                odd("left over", format!("{} ({id}) stands where the leader is ({place})", self.sheet_name(sheet)));
            }
            let shut = (0..4).all(|k| matches!(self.can_step(k), Step::No) && self.up_stairs(k).is_none()) && self.s.ride <= 1 && e.mv.is_none();
            s.shut = if shut { s.shut + dt } else { 0.0 };
            if s.shut > 3.0 {
                odd("shut in", format!("no way off {},{} ({place})", self.s.at.x, self.s.at.y));
            }
        }
        // Two pictures to a tile, on foot and in armor, however fast.
        let run = e.mv.as_ref().map_or(0.0, |m| m.secs);
        let way = ((run * 1000.0) as i32, free);
        let Some(h) = here.filter(|_| each && run > 0.0 && free && self.s.ride <= 1) else {
            if e.still > 0.05 || !free {
                s.walk = (0.0, 0, 0);
            }
            return;
        };
        if s.way != way || s.walk.2 == 0 {
            (s.way, s.walk) = (way, (0.0, 0, h.frame));
            return;
        }
        s.walk.0 += self.dt / run;
        if h.frame != s.walk.2 {
            (s.walk.1, s.walk.2) = (s.walk.1 + 1, h.frame);
        }
        if s.walk.0 >= 6.0 {
            let each = s.walk.1 as f32 / s.walk.0;
            let usual = self.d.ways.step_pictures;
            if usual > 0.0 && (each - usual).abs() > 0.5 {
                odd("pace", format!("{each:.1} pictures a tile at {run:.3} s a tile ({place})"));
            }
            s.walk = (0.0, 0, h.frame);
        }
    }
    /// A sheet that is one of the playable characters'.
    fn is_hero(&self, name: &str) -> bool {
        let own = self.d.ways.hero_sheets;
        own == 0 && self.f.men.iter().filter_map(|m| m.sheet.as_ref()).any(|r| self.sheet_name(std::rc::Rc::as_ptr(r) as usize) == name)
            || (1..=own).any(|k| name.ends_with(&format!("_p{k:03}")))
    }
}
