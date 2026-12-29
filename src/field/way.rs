//! People who find their way over the map, make way for the hero and go back
//! to their place (`MapRouteSearcher`, `FieldNonPlayerController`; cases
//! `map-routes`, `push-aside`).
use super::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// How long one leans on somebody before they move (`hitMoveToWaitSec`).
const LEAN: f32 = 0.35;

/// One step of a way: sideways, down, and the level it is walked on.
pub type Leg = (i32, i32, u8);

impl Ent {
    /// Whether they walk about by themselves, or on a route of the map's.
    pub(super) fn walks(&self) -> bool {
        self.routed || matches!(self.obj.i("move_type"), 2 | 3)
    }
}

impl Game {
    /// Where a step one way from a tile leads, over slanting stairs too, as
    /// (sideways, down); nothing if a wall is there.
    fn step_from(m: &Map, (x, y): (i32, i32), d: usize, layer: u8) -> Option<(i32, i32)> {
        if let Some((s, r)) = m.stairs(x, y, d, layer) {
            return (!m.wall(x + DX[s], y + DY[r], layer)).then_some((DX[s], DY[r]));
        }
        (m.norm(x + DX[d], y + DY[d]).is_some() && !m.step_blocked(x, y, d, layer)).then_some((DX[d], DY[d]))
    }
    /// The shortest way from tile to tile, step by step; empty if there is none
    /// within 32 tiles. Counted from the far end (`MapRouteSearcher.Search`);
    /// of several equally short ones the first of up, right, down, left, then
    /// the slants right up, right down, left down, left up
    /// (`SearchShortestRoute`). Round people who only stand there, and round
    /// ways out of the map. Where the hero changes levels they do too: that is
    /// a step to nowhere with the new level. `to` may name the level to end on.
    pub(crate) fn find_way(&self, who: i32, from: (i32, i32, u8), to: (i32, i32, Option<u8>)) -> VecDeque<Leg> {
        const WAYS: [(i32, i32); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
        let m = self.map();
        let many = m.walls.iter().filter(|w| !w.is_empty()).count() > 1;
        let seen = |k: i32| self.f.ents.iter().filter(move |e| e.obj.kind() == k && e.alpha_to > 0.0);
        let exits: Vec<&Ent> = seen(3).filter(|e| !e.covers(from.0, from.1) && !e.covers(to.0, to.1)).collect();
        let stairs: Vec<(&Ent, u8)> = seen(4).map(|e| (e, e.obj.i("layer").clamp(0, 2) as u8)).collect();
        // (people who only stand there: move types 0 and 1)
        let stands = |e: &&Ent| e.id != who && e.solid && e.alpha_to > 0.0 && !(matches!(e.obj.kind(), 6 | 17) && e.walks());
        let taken: HashSet<(i32, i32)> = self.f.ents.iter().filter(stands).map(|e| (e.tx(), e.ty())).collect();
        let shut = |x: i32, y: i32| taken.contains(&(x, y)) || exits.iter().any(|e| e.covers(x, y));
        let opens = |at: (i32, i32, u8), w: (i32, i32)| (0..4).any(|d| Self::step_from(&m, (at.0, at.1), d, at.2) == Some(w));
        let climbs = |x: i32, y: i32, l: u8, to: u8| l != to && stairs.iter().any(|(e, up)| *up == to && (e.layer == l || !many) && e.covers(x, y));
        let end = (to.0, to.1, to.2.unwrap_or(from.2));
        let mut far: HashMap<(i32, i32, u8), i32> = HashMap::from([(end, 0)]);
        let mut line = VecDeque::from([end]);
        while let Some(at) = line.pop_front().filter(|&at| at != from) {
            let n = far[&at] + 1;
            for w in WAYS {
                let next = (at.0 - w.0, at.1 - w.1, at.2);
                let near = (next.0 - from.0).abs() <= 32 && (next.1 - from.1).abs() <= 32;
                if near && !far.contains_key(&next) && (next == from || !shut(next.0, next.1)) && opens(next, w) {
                    far.insert(next, n);
                    line.push_back(next);
                }
            }
            for l in 0..3 {
                let next = (at.0, at.1, l);
                if climbs(at.0, at.1, l, at.2) && !far.contains_key(&next) {
                    far.insert(next, n);
                    line.push_back(next);
                }
            }
        }
        let (mut way, mut at) = (VecDeque::new(), from);
        while let Some(&n) = far.get(&at).filter(|&&n| n > 0) {
            let next = |leg: &Leg| (at.0 + leg.0, at.1 + leg.1, leg.2);
            let walk = WAYS.into_iter().filter(|&w| opens(at, w)).map(|w| (w.0, w.1, at.2));
            let climb = (0..3).filter(|&l| climbs(at.0, at.1, at.2, l)).map(|l| (0, 0, l));
            let Some(leg) = walk.chain(climb).find(|leg| far.get(&next(leg)) == Some(&(n - 1))) else { break };
            at = next(&leg);
            way.push_back(leg);
        }
        way
    }
    /// Sends the next step of everybody who is on a way, one picture after the
    /// last (recorded). Whoever meets the hero or somebody else waits in front
    /// of them, for as long as it takes.
    pub(super) fn walk_ways(&mut self) {
        for i in 0..self.f.ents.len() {
            self.walk_way(i);
        }
        for e in self.f.men.iter_mut().filter(|e| e.mv.is_none() && e.still > 0.0) {
            e.step_on();
        }
    }
    fn walk_way(&mut self, i: usize) {
        let e = &self.f.ents[i];
        let Some(&(dx, dy, _)) = e.way.front().filter(|_| e.mv.is_none() && e.still > 0.0) else { return };
        let (x, y) = (e.tx() + dx, e.ty() + dy);
        if self.f.event || !e.solid || (dx, dy) == (0, 0) || !self.f.men[0].at(x, y) && !self.someone_at(x, y, i as i32) {
            self.f.ents[i].step_on();
        }
    }
    /// Who has made way goes back to where they belong as soon as they can.
    pub(super) fn go_home(&mut self) {
        for i in 0..self.f.ents.len() {
            let e = &mut self.f.ents[i];
            if e.push > 0.0 && self.frame > e.pushed_at + 1 {
                e.push = 0.0;
            }
            let Some(home) = e.home.filter(|_| e.mv.is_none()) else { continue };
            let (id, at) = (e.id, (e.tx(), e.ty(), e.layer));
            if (at.0, at.1) == home {
                (e.home, e.way) = (None, VecDeque::new());
            } else if e.way.is_empty() {
                let way = self.find_way(id, at, (home.0, home.1, None));
                let e = &mut self.f.ents[i];
                if way.is_empty() {
                    // (no way back: they stay)
                    e.home = None;
                    continue;
                }
                (e.way, e.way_secs) = (way, own_pace(e.obj.i("move_speed_id")));
                // (at once: the hero can't slip into the place meanwhile)
                e.still = e.still.max(0.001);
                self.walk_way(i);
            }
        }
    }
    /// Whether a tile is one where somebody walks about: in their area or on
    /// their line. Nobody on a set route has one but the route itself.
    fn within(&self, i: usize, x: i32, y: i32) -> bool {
        let e = &self.f.ents[i];
        let (kind, id) = (e.obj.i("move_type"), e.obj.i("link_object_id"));
        self.map().objs.iter().chain(self.f.ents.iter().map(|e| &e.obj)).any(|o| match kind {
            2 => o.kind() == 13 && o.i("object_id") == id && o.covers(x, y),
            3 => o.kind() == 14 && o.i("object_id") == id && o.tiles().contains(&(x, y)),
            _ => false,
        })
    }
    /// The hero leans on whoever stands on a tile. After a while they step
    /// aside, to the side rather than straight on and inside their own area if
    /// they can; true if there is no room and the two change places. Whoever
    /// only stands there never moves (`FieldNonPlayerWaitController.HitPlayer`
    /// does nothing).
    pub(super) fn push_aside(&mut self, x: i32, y: i32, dir: usize) -> bool {
        let (on, many) = (self.man().layer, self.map().walls.iter().filter(|w| !w.is_empty()).count() > 1);
        let Some(i) = self.f.ents.iter().position(|e| {
            e.solid && e.at(x, y) && matches!(e.obj.kind(), 6 | 17) && e.obj.i("pushed") != 0 && e.walks() && e.mv.is_none() && (e.layer == on || !many)
        }) else {
            return false;
        };
        let frame = self.frame;
        let e = &mut self.f.ents[i];
        e.push = if frame > e.pushed_at + 1 { self.dt } else { e.push + self.dt };
        e.pushed_at = frame;
        if e.push <= LEAN {
            return false;
        }
        e.push = 0.0;
        let me = (self.s.at.x, self.s.at.y);
        let (layer, home) = (e.layer, e.home);
        // On the way right through the hero they change places at once.
        let through = home.is_none() && e.way.front().is_some_and(|s| (x + s.0, y + s.1) == me);
        let m = self.map();
        if !through {
            // The lower the number the better; chance picks among equals.
            let ways: Vec<(i32, (i32, i32))> = (0..4)
                .filter_map(|d| Self::step_from(&m, (x, y), d, layer).map(|s| (d, s)))
                .filter(|&(_, s)| {
                    let to = (x + s.0, y + s.1);
                    to != me && !self.someone_at(to.0, to.1, i as i32) && !m.objs.iter().any(|o| matches!(o.kind(), 2 | 3 | 4) && o.covers(to.0, to.1))
                })
                .map(|(d, s)| (if d % 2 == dir % 2 { 2 } else { 0 } + if self.within(i, x + s.0, y + s.1) { 0 } else { 1 }, s))
                .collect();
            let best = ways.iter().map(|w| w.0).min();
            let ways: Vec<_> = ways.into_iter().filter(|w| Some(w.0) == best).collect();
            if !ways.is_empty() {
                let s = ways[self.rng.range(0, ways.len() as i32 - 1) as usize].1;
                let stays = self.within(i, x + s.0, y + s.1);
                let e = &mut self.f.ents[i];
                if !stays && home.is_none() {
                    e.home = Some((x, y));
                }
                (e.way, e.way_secs) = (VecDeque::new(), own_pace(e.obj.i("move_speed_id")));
                e.step_to(s.0, s.1);
                return false;
            }
        }
        let stays = through || self.within(i, me.0, me.1);
        let e = &mut self.f.ents[i];
        if through {
            e.way.pop_front();
        } else {
            (e.way, e.way_secs) = (VecDeque::new(), own_pace(e.obj.i("move_speed_id")));
        }
        if !stays && home.is_none() {
            e.home = Some((x, y));
        }
        e.step_to(me.0 - x, me.1 - y);
        true
    }
}
