//! Where the story robot could go next: doors, people, chests, and the way there by air.
use super::robot::{tag, Aim, Robot, Spot, MEAT};
use crate::device::platform as pad;
use crate::game::Game;
use crate::testing::selftest::Test;
use crate::world::map::{DX, DY};
use std::collections::{HashMap, HashSet, VecDeque};

/// Who the story asks for: from one flag of FFVI's first set to the next,
/// nobody gets on without them (the Imperial Base's guards look for Terra).
/// They are fetched aboard the airship, where the party is formed anew.
const ASKED_FOR: [(i32, i32, i32); 1] = [(216, 217, 1)];
impl Robot {
    /// What the party could walk to from here, for a tour's `reach`.
    pub fn reach(g: &mut Game) -> String {
        let mut all: Vec<_> = Self::look_round(g, &HashMap::new()).into_iter().map(|a| (a.1, format!("{:?}", a.0))).collect();
        all.sort();
        all.iter().map(|(far, what)| format!(" {what}@{far}")).collect()
    }
    /// Everywhere the party can walk from here without setting anything off,
    /// and what it could try from there: steps to it, which way to look.
    /// It walks over what it has set off since the story moved on (`known`).
    pub(super) fn look_round(g: &mut Game, known: &HashMap<(i32, Aim), i32>) -> Vec<(Aim, i32, VecDeque<usize>, Option<usize>)> {
        let home = (g.s.at.x, g.s.at.y, g.f.men[0].layer);
        let m = g.map();
        let mut aims = Vec::new();
        let mut from: HashMap<Spot, (Spot, usize)> = HashMap::new();
        let mut dist: HashMap<Spot, i32> = HashMap::from([(home, 0)]);
        let mut done: HashSet<Aim> = HashSet::new();
        let mut line = VecDeque::from([home]);
        let way = |from: &HashMap<Spot, (Spot, usize)>, mut s: Spot| {
            let mut p = VecDeque::new();
            while let Some(&(b, d)) = from.get(&s) {
                p.push_front(d);
                s = b;
            }
            p
        };
        let many = m.walls.iter().filter(|w| !w.is_empty()).count() > 1;
        let map = g.s.at.map;
        let mut things: Vec<(Aim, i32, i32, Option<usize>)> =
            g.f.ents
                .iter()
                .filter(|e| matches!(e.obj.kind(), 5 | 6 | 7 | 10 | 11 | 17) && e.obj.i("action_id") >= 2 && e.obj.i("action_id") != 9 && e.alpha_to > 0.0)
                .map(|e| (Aim::Act(tag(e)), e.x.round() as i32, e.y.round() as i32, None))
                .collect();
        // Who walks a set route is met wherever it leads (the turtles).
        let people: HashMap<i32, usize> =
            g.f.ents.iter().enumerate().filter(|(_, e)| things.iter().any(|t| t.0 == Aim::Act(tag(e)))).map(|(i, e)| (tag(e), i)).collect();
        things.extend(g.f.routes.iter().flat_map(|r| r.0.stops()).filter_map(|(who, x, y)| Some((Aim::Act(who), x, y, Some(*people.get(&who)?)))));
        let foes: Vec<(i32, i32, i32)> =
            g.f.ents.iter().filter(|e| e.obj.i("action_id") == 9 && e.alpha_to > 0.0).map(|e| (tag(e), e.x.round() as i32, e.y.round() as i32)).collect();
        let mut sides = HashSet::new();
        let veldt = Self::wants_gau(g) && g.s.items.iter().any(|i| i.0 == MEAT);
        // Ways over tiles that play a scene come last: some push one back
        // (the hands of Kefka's Tower).
        let mut late: VecDeque<(Spot, i32, (Spot, usize))> = VecDeque::new();
        loop {
            if line.is_empty() {
                let Some((n, d, before)) = late.pop_front() else { break };
                if let std::collections::hash_map::Entry::Vacant(e) = dist.entry(n) {
                    e.insert(d);
                    from.insert(n, before);
                    line.push_back(n);
                }
                continue;
            }
            let Some(s) = line.pop_front() else { break };
            (g.s.at.x, g.s.at.y, g.f.men[0].layer) = s;
            let d0 = dist[&s];
            // Whom could it act on from here, looking each way?
            for (aim, x, y, walks) in &things {
                if (x - s.0).abs() + (y - s.1).abs() > 3 || (x != &s.0 && y != &s.1) {
                    continue;
                }
                let old = g.f.men[0].dir;
                let stood = walks.map(|i| {
                    let e = &mut g.f.ents[i];
                    let was = (e.x, e.y, e.mv.take());
                    (e.x, e.y) = (*x as f32, *y as f32);
                    (i, was)
                });
                for dir in 0..4 {
                    g.f.men[0].dir = dir as u8;
                    // (from each side once: some answer by where one stands)
                    if !sides.contains(&(*aim, dir)) && g.ahead().is_some_and(|i| Aim::Act(tag(&g.f.ents[i])) == *aim) {
                        sides.insert((*aim, dir));
                        aims.push((*aim, d0, way(&from, s), Some(dir)));
                        break;
                    }
                }
                g.f.men[0].dir = old;
                if let Some((i, was)) = stood {
                    let e = &mut g.f.ents[i];
                    (e.x, e.y, e.mv) = was;
                }
            }
            // Foes on the map are fought by walking into them (the opera's rats).
            for &(id, x, y) in &foes {
                if let Some(dir) = (0..4).find(|&k| (s.0 + DX[k], s.1 + DY[k]) == (x, y)).filter(|_| !done.contains(&Aim::Act(id))) {
                    done.insert(Aim::Act(id));
                    let mut p = way(&from, s);
                    p.push_back(dir);
                    aims.push((Aim::Act(id), d0 + 1, p, None));
                }
            }
            if veldt && d0 >= 5 && g.on_veldt() && done.insert(Aim::Veldt) {
                aims.push((Aim::Veldt, d0, way(&from, s), None));
            }
            for dir in 0..4 {
                let to = match g.up_stairs(dir) {
                    Some((a, b)) => (s.0 + DX[a], s.1 + DY[b]),
                    None if matches!(g.can_step(dir), crate::field::Step::Go) => (s.0 + DX[dir], s.1 + DY[dir]),
                    None => continue,
                };
                let Some((x, y)) = m.norm(to.0, to.1) else { continue };
                let mut layer = s.2;
                let mut stop = None;
                for e in &g.f.ents {
                    let k = e.obj.kind();
                    if e.alpha_to <= 0.0 || !matches!(k, 2..=4 | 30) || !e.covers(x, y) || many && e.layer != s.2 {
                        continue;
                    }
                    match k {
                        2 if e.alpha_to > 0.0 && !g.s.spent.contains(&(map, e.id)) => stop = Some(Aim::Event(e.obj.i("script_id"))),
                        30 => stop = Some(Aim::Event(e.obj.i("script_id"))),
                        3 if stop.is_none() => stop = Some(Aim::Exit(e.obj.i("map_id"), e.obj.i("point_id"))),
                        4 => layer = e.obj.i("layer").clamp(0, 2) as u8,
                        _ => {}
                    }
                }
                let next = (x, y, layer);
                if let Some(aim) = stop {
                    if done.insert(aim) {
                        let mut p = way(&from, s);
                        p.push_back(dir);
                        aims.push((aim, d0 + 1, p, None));
                    }
                    if !matches!(aim, Aim::Event(_)) || !known.contains_key(&(map, aim)) {
                        continue;
                    }
                }
                if stop.is_some() {
                    late.push_back((next, d0 + 1, (s, dir)));
                } else if let std::collections::hash_map::Entry::Vacant(e) = dist.entry(next) {
                    e.insert(d0 + 1);
                    from.insert(next, (s, dir));
                    line.push_back(next);
                }
            }
        }
        (g.s.at.x, g.s.at.y, g.f.men[0].layer) = home;
        let ship = g.s.airship.filter(|_| g.s.ride <= 1 && !g.s.airship_hidden && (g.s.airship_map == 0 || g.s.airship_map == map) && g.d.is_world(map));
        if let Some((s, d)) = ship.and_then(|(x, y)| dist.iter().find(|(s, _)| (s.0, s.1) == (x, y))) {
            aims.push((Aim::Board, *d, way(&from, *s), Some(2)));
        }
        if g.d.game == 6 && g.s.flag(3, 45) && g.s.next_slot().is_some() {
            aims.push((Aim::Swap, 0, VecDeque::new(), None));
        }
        aims
    }
    pub(super) fn lacks_someone(g: &Game) -> bool {
        g.d.game == 6
            && ASKED_FOR
                .iter()
                .any(|w| g.s.flag(1, w.0) && !g.s.flag(1, w.1) && !g.s.party.iter().any(|c| c.cid == w.2) && g.s.reserve.iter().any(|c| c.cid == w.2))
    }
    /// Between Mobliz and the Crescent Mountain, with a place free for Gau.
    pub(super) fn wants_gau(g: &Game) -> bool {
        g.d.game == 6 && g.s.flag(1, 125) && !g.s.flag(1, 126) && g.s.party.len() < 4
    }
    /// How much closer to where the story goes on that map is than this one.
    pub(super) fn closer(&mut self, g: &Game, map: i32) -> i32 {
        let c = self.compass.get_or_insert_with(|| crate::testing::compass::Compass::new(&g.d));
        // Nothing new the last times: the way on is another one.
        let known = self.seen.get(&map).copied().unwrap_or(0);
        if known > 2 && !(known < 12 && self.doors.get(&map).is_some_and(|d| d.iter().any(|d| !self.taken.contains_key(d)))) {
            return 0;
        }
        let on = |n: i32| g.s.flag(1 + (n / 256) as u8, n % 256);
        // (a side story's flag far ahead of the rest isn't where the story is)
        // (Locke's part of the three is played after the others' flags are set)
        let row =
            if g.d.game == 6 && g.s.flag(1, 50) && !g.s.flag(1, 64) && g.s.party.iter().any(|c| c.cid == 2) && g.s.party.len() < 3 { 50..64 } else { 0..512 };
        let top = row.clone().rev().find(|&n| on(n) && (n < 10 || row.start == 50 || (n - 10..n).filter(|&k| on(k)).count() >= 5)).unwrap_or(-1);
        match (c.far(top, map), c.far(top, g.s.at.map)) {
            (Some(a), Some(b)) => (b - a).clamp(-3, 3),
            (Some(_), None) => 1,
            _ => 0,
        }
    }
    /// In the air: picks an entrance or event of the world and sets the ship
    /// down where one can walk to it. The flight itself is skipped; whether
    /// it may land there and get there on foot is by the game's own rules.
    pub(super) fn fly(&mut self, g: &mut Game) {
        let map = g.s.at.map;
        let mut to: Vec<(i32, Aim, i32, i32)> = Vec::new();
        let ways: HashMap<i32, i32> =
            g.f.ents.iter().filter(|e| e.obj.kind() == 3).map(|e| e.obj.i("map_id")).collect::<Vec<_>>().into_iter().map(|m| (m, self.closer(g, m))).collect();
        for e in &g.f.ents {
            let aim = match e.obj.kind() {
                2 if !g.s.spent.contains(&(map, e.id)) => Aim::Event(e.obj.i("script_id")),
                3 => Aim::Exit(e.obj.i("map_id"), e.obj.i("point_id")),
                21 if g.lands_on(e.tx(), e.ty()).is_some() => Aim::Event(e.obj.i("script_id")),
                _ => continue,
            };
            if e.alpha_to <= 0.0 {
                continue;
            }
            let seen = if let Aim::Exit(m, _) = aim { self.seen.get(&m).copied().unwrap_or(0) } else { 0 };
            let (x, y) = (e.tx(), e.ty());
            let late = self.lately.get(&(map, Aim::Fly(x, y))).copied().unwrap_or(0);
            let way = if let Aim::Exit(m, _) = aim { ways.get(&m).copied().unwrap_or(0) } else { 0 };
            to.push((late * 400 - way * 100 + seen * 40 + self.rng.range(0, 60), aim, x, y));
        }
        to.sort_by_key(|t| t.0);
        self.dull += 1;
        let inside = self.lately.get(&(map, Aim::Inside)).copied().unwrap_or(0) * 200 + 50;
        if g.six_view() && (Self::lacks_someone(g) || to.first().is_none_or(|t| t.0 > inside)) {
            *self.lately.entry((map, Aim::Inside)).or_insert(0) += 1;
            Test::press(g, pad::MENU);
            return;
        }
        let home = (g.s.at.x, g.s.at.y, g.s.ride);
        for (_, aim, x, y) in to.into_iter().take(4) {
            *self.lately.entry((map, Aim::Fly(x, y))).or_insert(0) += 1;
            // (not into the Phoenix Cave: the ending doesn't need it, and its puzzle
            // for two parties is too much for this; tests/tours/ff6/phoenix-cave.txt)
            if g.d.game == 6 && g.lands_on(x, y).is_some_and(|n| n.starts_with("sc_e_0792")) {
                continue;
            }
            if let Some(name) = g.lands_on(x, y) {
                println!("[{}]     flies to {name} at {x},{y}", g.frame);
                g.put_ship(x as f32, y as f32);
                Test::press(g, if g.six_view() { pad::BACK } else { pad::OK });
                return;
            }
            let m = g.map();
            let mut near: Vec<(i32, i32, i32)> = (-7..=7)
                .flat_map(|a: i32| (-7..=7).map(move |b: i32| (a.abs() + b.abs(), a, b)))
                .filter_map(|(d, a, b)| m.norm(x + a, y + b).map(|(x, y)| (d, x, y)))
                .filter(|c| g.can_land(c.1, c.2))
                .collect();
            near.sort_unstable();
            for (_, cx, cy) in near.into_iter().step_by(5).take(5) {
                (g.s.at.x, g.s.at.y, g.s.ride) = (cx, cy, 1);
                let there = Self::look_round(g, &HashMap::new()).iter().any(|w| w.0 == aim);
                (g.s.at.x, g.s.at.y, g.s.ride) = home;
                if there {
                    println!("[{}]     flies to {aim:?} at {x},{y}, lands at {cx},{cy}", g.frame);
                    g.put_ship(cx as f32, cy as f32);
                    Test::press(g, if g.six_view() { pad::BACK } else { pad::OK });
                    return;
                }
            }
        }
    }
}
