//! What is never right in a fight, looked for on every picture (`base/watch.rs`).
use super::*;
use crate::base::watch::odd;

/// How it stood when nobody was doing anything, and a picture ago.
#[derive(Default)]
struct Seen {
    fight: (i32, usize),
    /// Seconds in which nothing went on.
    quiet: f32,
    /// Each one's place, way and row then.
    home: Vec<(i32, i32, bool, bool)>,
    gauges: Vec<f32>,
    clocks: (f32, f32),
    /// Seconds without a gauge moving though nothing holds them.
    stuck: f32,
    /// The effect last looked at.
    show: (usize, f32),
    /// Where everyone was a picture ago.
    was: Vec<(i32, i32, i32)>,
}

thread_local! {
    static SEEN: std::cell::RefCell<Seen> = std::cell::RefCell::new(Seen::default());
}

impl Battle {
    /// The side of its foe someone looks to: right, or left.
    fn looks_right(&self, i: usize) -> bool {
        let u = &self.units[i];
        if u.hero.is_some() {
            u.flip != u.turn
        } else {
            u.flip == u.turn
        }
    }
    fn called(&self, i: usize) -> String {
        let u = &self.units[i];
        format!("{}{}", if u.hero.is_some() { "" } else { "foe " }, u.name)
    }
    /// Someone strikes or fires: is the other where they look, and did they
    /// not walk past?
    pub(super) fn watch_deed(&self, i: usize, t: usize, what: &str) {
        if !crate::base::watch::on() || i == t || i >= self.units.len() || t >= self.units.len() || self.units[i].hero.is_some() == self.units[t].hero.is_some()
        {
            return;
        }
        let (a, b) = (&self.units[i], &self.units[t]);
        let now = a.x + a.shift as i32;
        let way = |from: i32| (b.x - from).signum();
        let form = if self.clad(i) { " in armor" } else { "" };
        if (b.x - a.x).abs() > 12 && way(now) != way(a.x) {
            odd("passed", format!("{}{form} at {now}, {} at {} ({what}, opening {})", self.called(i), self.called(t), b.x, self.opening));
        }
        if (b.x - now).abs() > 12 && a.up() && self.looks_right(i) != (b.x > now) {
            odd(
                "away",
                format!(
                    "{}{form} at {}+{} looks away from {} at {} ({what}, opening {})",
                    self.called(i),
                    a.x,
                    a.shift as i32,
                    self.called(t),
                    b.x,
                    self.opening
                ),
            );
        }
    }
    /// The picture a hero is drawn with: does it say how they are?
    pub(super) fn watch_pose(&self, i: usize, pose: &str, there: bool) {
        if !crate::base::watch::on() {
            return;
        }
        let u = &self.units[i];
        let form = if self.clad(i) { " in armor" } else { "" };
        // (asked for by some effects, and on no sheet of FFVI's: they rest)
        if !there && pose != "SkillActivate_00" {
            odd("no picture", format!("{pose} of {}{form}", u.name));
        }
        let lies = pose.starts_with("Down");
        if lies != (u.hp == 0 || u.has(KO())) && !self.story.staged && u.blink <= 0.0 {
            odd("pose", format!("{}{form} with {} HP shows {pose}", u.name, u.hp));
        }
    }
    pub(super) fn watch(&self, g: &Game) {
        if !crate::base::watch::on() {
            return;
        }
        SEEN.with(|s| self.look(g, &mut s.borrow_mut()));
    }
    fn look(&self, g: &Game, s: &mut Seen) {
        let n = self.units.len();
        if s.fight != (self.formation, n) || s.gauges.len() != self.atb.len() {
            *s = Seen { fight: (self.formation, n), gauges: self.atb.clone(), clocks: (self.clock, self.script_clock), ..Seen::default() };
        }
        self.look_words();
        self.look_clocks(g, s);
        if let Some(show) = &self.show {
            let id = (show.from, show.t);
            if show.t < s.show.1 || show.from != s.show.0 {
                // (several may stand on both sides)
                if let [t] = show.targets[..] {
                    self.watch_deed(show.from, t, "effect");
                }
            }
            if show.t > 20.0 && s.show.1 <= 20.0 {
                odd("lasts", format!("an effect by {} for 20 s", show.from));
            }
            s.show = id;
        } else {
            s.show = (usize::MAX, 0.0);
        }
        let still = self.show.is_none()
            && self.echoes.is_empty()
            && self.busy.is_empty()
            && self.pops.is_empty()
            && self.veil.is_none()
            && self.won.is_none()
            && !self.story.staged
            && !self.story.held
            && self.story.plays.is_empty()
            && self.light.is_none()
            && self.leaps.is_none()
            && self.drawn.0.is_none()
            && self.units.iter().all(|u| u.coming.is_none());
        let spots: Vec<_> = self.units.iter().map(|u| (u.x, u.shift as i32, u.y)).collect();
        let still = still && s.was == spots;
        s.was = spots;
        s.quiet = if still { s.quiet + g.dt } else { 0.0 };
        if s.quiet < 1.5 {
            return;
        }
        if s.home.len() != n {
            s.home = self.units.iter().map(|u| (u.x, u.y, u.turn, u.six.back)).collect();
        }
        for (i, u) in self.units.iter().enumerate() {
            if !u.up() || u.hidden || u.away || u.lost || self.aloft(i) || u.held() {
                continue;
            }
            let was = s.home[i];
            if u.shift != 0.0 || (u.x, u.y) != (was.0, was.1) && u.six.back == was.3 {
                odd("not home", format!("{} at {}+{},{} rests; before {},{}", self.called(i), u.x, u.shift, u.y, was.0, was.1));
            }
            // (those in the middle keep the way they last turned: `six_turn_to`)
            let middle = self.opening == if u.hero.is_some() { six_places::PINCER } else { six_places::SIDE };
            if u.turn != was.2 && !middle {
                odd("turned", format!("{} now looks the other way", self.called(i)));
            }
            if u.six.back != was.3 {
                s.home[i] = (u.x, u.y, u.turn, u.six.back);
            }
            if u.x < 0 || u.x > 320 || u.y < 20 || u.y > 200 {
                odd("off the screen", format!("{} at {},{}", self.called(i), u.x, u.y));
            }
            let picked: Vec<i32> = if u.hero.is_some() { self.foes_up() } else { self.heroes_up() }.iter().map(|&k| self.units[k].x).collect();
            if self.rules == Rules::Six
                && u.hero.is_some()
                && !middle
                && !picked.is_empty()
                && picked.iter().all(|&x| (x > u.x) != self.looks_right(i))
                && !six_states::looks_away(&g.d, u)
            {
                odd("away", format!("{} rests with their back to every foe (opening {})", self.called(i), self.opening));
            }
        }
    }
    /// A number and "Miss", or two words, over one head at once.
    fn look_words(&self) {
        for (k, a) in self.pops.iter().enumerate() {
            let word = |p: &draw::Pop| p.miss || !p.text.chars().any(|c| c.is_ascii_digit());
            for b in &self.pops[k + 1..] {
                if (a.x, a.y) == (b.x, b.y) && (a.t - b.t).abs() < 0.2 && (word(a) || word(b)) {
                    let last = self.last_ab();
                    odd("two words", format!("\"{}\" and \"{}\" after move {last}", a.text, b.text));
                }
            }
        }
    }
    /// A foe of several parts: its part lies over the rest, and its name stands
    /// once in the list (`names`: monster, name, how many).
    pub(super) fn watch_parts(&self, d: &Data, order: &[usize]) {
        if !crate::base::watch::on() || self.rules != Rules::Six {
            return;
        }
        for (k, &i) in order.iter().enumerate().filter(|(_, i)| self.part_of(d, **i)) {
            let a = &self.units[i];
            for &j in order[k + 1..].iter().filter(|&&j| self.units[j].hero.is_none() && self.units[j].name == a.name) {
                let b = &self.units[j];
                if a.up() && b.up() && !a.hidden && (a.x - b.x).abs() * 2 < a.w + b.w && (a.y - b.y).abs() < a.h.max(b.h) {
                    odd("hidden part", format!("{} {} is covered by {} (formation {})", a.name, a.monster, b.monster, self.formation));
                }
            }
        }
    }
    pub(super) fn watch_list(&self, d: &Data, names: &[(i32, String, i32)]) {
        if !crate::base::watch::on() || self.rules != Rules::Six {
            return;
        }
        for i in self.foes_up().into_iter().filter(|&i| self.part_of(d, i)) {
            if names.iter().filter(|n| n.1 == self.units[i].name).count() > 1 {
                odd("two lines", format!("for {} (formation {})", self.units[i].name, self.formation));
            }
        }
    }
    fn part_of(&self, d: &Data, i: usize) -> bool {
        let u = &self.units[i];
        u.hero.is_none() && d.group("monster_flag_group", d.i("monster", u.monster, "monster_flag_group_id"), "monster_flag_id").contains(&3)
    }
    fn last_ab(&self) -> String {
        self.busy.first().map_or_else(|| "?".into(), |&i| format!("of {}", self.called(i)))
    }
    /// Clocks that run while something holds the fight; gauges that stand for
    /// no reason.
    fn look_clocks(&self, g: &Game, s: &mut Seen) {
        let ran = self.atb.iter().zip(&s.gauges).any(|(a, b)| a > b);
        let now = (self.clock, self.script_clock);
        let holds = if self.story.held {
            "a talk"
        } else if self.paused {
            "the pause"
        } else {
            ""
        };
        if !holds.is_empty() {
            for (is, what) in [(ran, "a gauge"), (now.0 > s.clocks.0, "the fight's clock"), (now.1 > s.clocks.1, "the scripts' clock")] {
                if is {
                    odd("clock", format!("{what} runs during {holds} (formation {})", self.formation));
                }
            }
        }
        let waits = !self.atb.is_empty()
            && !ran
            && holds.is_empty()
            && self.screen == "battle"
            && self.show.is_none()
            && self.won.is_none()
            && self.pops.is_empty()
            && !self.foes_up().is_empty()
            && !self.heroes_up().is_empty()
            && !self.spoils;
        s.stuck = if waits { s.stuck + g.dt } else { 0.0 };
        if s.stuck > 12.0 {
            odd("stands still", format!("nobody's gauge moved for 12 s (formation {}, busy {:?})", self.formation, self.busy));
        }
        s.gauges.clone_from(&self.atb);
        s.clocks = now;
    }
}
