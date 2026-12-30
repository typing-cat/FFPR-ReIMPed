//! FFVI's Throw (`ThrowFF6ActFunction`).
use super::*;

/// How long a thrown blade is on its way (`throwWeaponTime`), how long it
/// rests in the hand before (`throwWeaponDelayTime`; measured: `throw-stars`)
/// and how long after one another stars fly.
const FLIGHT: f32 = 0.36;
const HELD: f32 = 0.05;
const APART: f32 = 0.03;
/// It has faded by then at the latest.
const FADED: f32 = 2.0;

/// The picture of a thrown blade: named one by one (`thorw_weapon_effect_asset`),
/// else by its kind.
fn blade(g: &Game, weapon: i32) -> i32 {
    // (a table in `ThrowFF6ActFunction` comes first)
    match weapon {
        26 => return 1051,
        75 | 77 => return 1054,
        71 | 74 => return 1055,
        73 | 78 => return 1056,
        67 => return 1057,
        68 => return 1058,
        69 => return 1059,
        _ => {}
    }
    let named = g.d.misc["thorw_weapon_effect_asset"]
        .as_array()
        .and_then(|l| l.iter().find(|v| v["weapon_id"] == weapon))
        .and_then(|v| v["battle_effect_asset_id"].as_i64());
    named.unwrap_or(match g.d.i("weapon", weapon, "category_type") {
        1 => 1049,
        3 => 1051,
        4 => 1050,
        5 => 1048,
        6 => 1052,
        11 => 1053,
        _ => 0,
    }) as i32
}

impl Battle {
    pub(super) fn throw(&mut self, g: &mut Game, i: usize, content: i32, target: usize) -> Option<Outcome> {
        if !g.s.take(content, 1) {
            return None;
        }
        if let Kind::Weapon(w) = g.d.kind(content) {
            // A thrown blade: a sure blow with its battle power,
            // twice as hard as wielding it.
            let mut a = self.units[i].clone();
            (a.six.bp, a.six.own, a.six.arm, a.six.bp2, a.six.four, a.six.sure, a.six.raw, a.six.grip) =
                (g.d.i("weapon", w, "attack"), 0, w, 0, false, true, true, false);
            self.step_out(g, i, true);
            self.banner = g.d.plain_name(content);
            self.pause(g, 0.3);
            let next = if self.units[target].up() { Some(target) } else { self.foes_open().first().copied() };
            let Some(t) = next else {
                self.banner.clear();
                self.step_out(g, i, false);
                return None;
            };
            let fx = blade(g, w);
            self.fly(g, fx, i, t);
            self.banner.clear();
            let h = physical(&g.d, &mut g.rng, &a, &self.units[t]);
            if h.crit {
                self.critical(g, fx, i);
            }
            self.six_struck(g, t, &h);
            self.land(g, t, h.hits, h.dmg * 2);
            self.step_out(g, i, false);
        } else {
            self.use_thing(g, i, content, target, true);
        }
        None
    }
    /// From the hand to the middle of the target. Of stars three fly, one
    /// shortly after the other, each to a spot of its own near it. They stick
    /// there; the damage shows when they have faded.
    fn fly(&mut self, g: &mut Game, fx: i32, by: usize, to: usize) {
        let Some(e) = g.effect(fx) else { return };
        self.se_at(g, g.d.i("battle_effect_asset", fx, "se_asset_id"), by);
        let (a, b) = (self.spot(&g.d, by), self.spot(&g.d, to));
        let way = (b.x - a.x).signum();
        let from = (a.x + way * 8.0, a.y + 16.0);
        let copies = match fx {
            1057..=1059 => g.effect(fx + 101).map_or(vec![], |c| vec![c.clone(), c]),
            _ => vec![],
        };
        let many = !copies.is_empty();
        let mut off = |size: f32| {
            let n = g.rng.range(0, (size / 4.0) as i32) as f32;
            if g.rng.range(1, 2) == 1 {
                -n
            } else {
                n
            }
        };
        let ends: Vec<(f32, f32)> = (0..=copies.len())
            .map(|_| match many {
                true => (b.x + off(b.w) + way * 8.0, b.y + b.h / 2.0 + off(b.h)),
                false => (b.x, b.y + b.h / 2.0),
            })
            .collect();
        let at = |n: usize, k: f32| fx::Spot { x: from.0 + (ends[n].0 - from.0) * k, y: from.1 + (ends[n].1 - from.1) * k, ..Default::default() };
        let start = |e, n: usize, frame| {
            let end = fx::Spot { x: ends[n].0, y: ends[n].1, ..Default::default() };
            let mut s = fx::Show::new(e, (by, a), &[(to, end)], way > 0.0, frame);
            s.carry(at(n, 0.0));
            s
        };
        self.show = Some(start(e.clone(), 0, g.frame as u32 + 1));
        // (stars sound as they leave and as they strike, from the middle: `throw-stars`; both stand in the copy's row)
        let sounds = ["se_asset_id", "se_asset_id_2"].map(|k| if many { g.d.i("battle_effect_asset", fx + 101, k) } else { 0 });
        for (k, c) in copies.into_iter().enumerate() {
            self.echoes.push(start(c, k + 1, g.frame as u32 + 1));
            g.se_side(sounds[0], 0.0);
        }
        let (mut t, mut struck) = (0.0, 0);
        while struck < ends.len() {
            // (the copies are the last of the echoes)
            let first = self.echoes.len().saturating_sub(ends.len() - 1);
            for (n, s) in self.show.iter_mut().chain(&mut self.echoes[first..]).enumerate() {
                s.carry(at(n, ((t - HELD - APART * n as f32) / FLIGHT).clamp(0.0, 1.0)));
            }
            if t >= HELD + APART * struck as f32 + FLIGHT {
                struck += 1;
                g.se_side(sounds[1], 0.0);
                continue;
            }
            self.pause(g, 0.001);
            t += self.effect_time(g);
        }
        // (what bursts where it strikes goes on)
        self.echoes.extend(self.show.take());
        while t < FADED && self.echoes.iter().any(|s| s.plays(&e)) {
            self.pause(g, 0.001);
            t += self.effect_time(g);
        }
    }
}
