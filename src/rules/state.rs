//! What a game in play keeps: the party, the bag, flags, places.
use crate::data::{Data, Kind};
use crate::rules::{fits, gear_slots, relic, slot_of, Char};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug, Default)]
pub struct Place {
    pub map: i32,
    pub x: i32,
    pub y: i32,
    pub layer: u8,
    pub dir: u8,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Options {
    /// 0 to 100.
    pub master: i32,
    pub bgm: i32,
    pub se: i32,
    /// 0 walk by default, 1 run by default.
    pub run: bool,
    /// Walking twice as fast, everywhere.
    pub fast: bool,
    pub encounters: bool,
    /// Boosts in halves: 0, 1, 2, 4 and 8 stand for 0, 0.5, 1, 2 and 4 times.
    pub exp: i32,
    pub gil: i32,
    /// What jobs (V) and magicite (VI) earn.
    pub ap: i32,
    /// 0 to 100, 50 the usual; and the "Classic" picture (`game/last_look.rs`).
    pub brightness: i32,
    pub classic: bool,
    /// "BGM Type": the first games' own tunes, where there are any.
    pub first_tunes: bool,
    pub battle_speed: i32,
    /// How fast the gauges fill in FFV and FFVI (0 to 4, 2 the usual), and
    /// whether time goes on while a target, a spell or an item is chosen.
    pub atb_speed: i32,
    pub atb_active: bool,
    /// How long the fights' speeches stand (0 to 4, 2 the usual; FFIV to
    /// FFVI).
    pub battle_words: i32,
    /// Fights remember where the hand was; off, it starts at the top.
    pub cursor_memory: bool,
    /// Auto-battle stays on for the next fight.
    pub keep_auto: bool,
    /// FFVI: changing a relic that goes with the gear (`RE_EQUIPS`) takes all
    /// gear off instead of putting on the best.
    pub re_equip_none: bool,
    /// FFVI's worlds in the original's own bright colours.
    pub first_tones: bool,
    /// The 2nd display tells of a foe only what Libra has told.
    pub foes_kept: bool,
    /// The small map in the corner while walking.
    pub minimap: bool,
    /// Which button does what (`screens/buttons.rs`).
    pub binds: crate::device::binds::Binds,
    /// Which scale the volumes are on: 1 is the original's (5 and 5 by
    /// default, measured to sound as loud); files from before had none.
    pub levels: u8,
}
impl Default for Options {
    fn default() -> Self {
        Options {
            master: 100,
            ap: 2,
            brightness: 50,
            classic: false,
            first_tunes: false,
            bgm: 5,
            se: 5,
            run: false,
            fast: false,
            encounters: true,
            exp: 2,
            gil: 2,
            battle_speed: 1,
            atb_speed: 2,
            atb_active: false,
            battle_words: 2,
            cursor_memory: false,
            keep_auto: false,
            re_equip_none: false,
            first_tones: false,
            foes_kept: false,
            minimap: true,
            binds: Default::default(),
            levels: 1,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct State {
    pub party: Vec<Char>,
    /// FFIV: front (1) or back (2) for each of the five places
    /// (`Last.Defaine.User.CorpsId`); empty until set, the game's
    /// `INIT_CORPS_n` then.
    pub corps: Vec<i32>,
    /// The scripts' ScenarioVariable values, kept with the game (FFIII's
    /// opening counts its scenes with the first).
    pub svars: Vec<i32>,
    /// Members who have left for now; they come back as they were.
    pub reserve: Vec<Char>,
    /// FFVI: who has gone their own way (left by the story); the rest of
    /// the reserve waits to be chosen when a party is formed.
    pub away: BTreeSet<i32>,
    /// FFVI: the magicite owned, by esper number.
    pub espers: BTreeSet<i32>,
    /// FFVI: the parties when the story splits the heroes (two or three:
    /// the Narshe defence, the Phoenix Cave, Kefka's Tower): who is in each
    /// (character numbers) and where each was left.
    pub slots: Vec<(Vec<i32>, Option<Place>)>,
    /// Which of them is being played (1, 2 or 3); 0 with one party.
    pub slot: usize,
    /// A countdown some scenes run: seconds left and the script to play at zero.
    /// It goes on from map to map and is kept in a save, as in the original.
    pub timer: Option<(f32, String)>,
    /// The countdown runs unseen (FFVI's short ones, SetTimer i0 1).
    pub timer_hidden: bool,
    /// The countdown holds still ("pause the timer", during scenes).
    pub timer_held: bool,
    /// It stands still in fights; it runs on in scenes (SetTimer).
    pub timer_ways: (bool, bool),
    /// FFV: the jobs the crystals have given (the Freelancer is always
    /// there), and the spells the party knows.
    pub jobs: BTreeSet<i32>,
    pub magic: BTreeSet<i32>,
    /// FFV: the monster the Beastmaster caught (0 none).
    #[serde(default)]
    pub caught: i32,
    /// FFV: the party kept over the ending's credits.
    pub kept_party: Vec<i32>,
    pub gil: i32,
    pub items: Vec<(i32, i32)>,
    pub flags: BTreeSet<(u8, i32)>,
    pub at: Place,
    /// 1 on foot, 2 canoe, 3 airship, 4 ship, 5 a chocobo (FFV).
    pub ride: i32,
    /// The game's own transportation id of the chocobo (FFV: 3, Boko).
    pub mount: i32,
    /// Where the chocobo waits while the party walks.
    pub chocobo: Option<(i32, i32)>,
    /// The machine the party walks in on any map (FFVI's Magitek armor,
    /// transportation 6); 0 on foot.
    pub armor: i32,
    /// The last vehicle a scene set out (SetVehicle).
    #[serde(skip)]
    pub set_vehicle: i32,
    pub ship: Option<(i32, i32)>,
    pub airship: Option<(i32, i32)>,
    /// The worlds they wait on (0: whichever the party is on).
    pub airship_map: i32,
    pub chocobo_map: i32,
    /// FFVI: which airship waits or flies (transportation 4 Blackjack,
    /// 5 Falcon), and whether it is put out of sight (SwitchVehicleActive 0).
    pub airship_kind: i32,
    /// Flown in a scene without the airship: 7 esper Terra, 8 the bird with
    /// the letter; 0 otherwise.
    #[serde(default)]
    pub flown: i32,
    /// Where the airship hangs while the party is inside it: map, place in
    /// tiles, heading and height.
    #[serde(default)]
    pub hangs: Option<(i32, f32, f32, f32, f32)>,
    pub airship_hidden: bool,
    /// The world's picture a scene chose (ChangeGpsData: a row of gps.csv).
    pub gps: i32,
    /// The world the party was last on, and where it left it: map and tile.
    #[serde(default)]
    pub world_at: Option<(i32, i32, i32)>,
    pub canoe: bool,
    /// Event people present on the current map.
    pub events: Vec<String>,
    /// Trigger tiles a scene has hidden (map, entity): one-time events such
    /// as Narshe's ambushes hide their own trigger when done (sc_e_0002_1:
    /// Hide on entity 177), and stay spent until a scene lays that event
    /// layer out again.
    #[serde(default)]
    pub spent: Vec<(i32, i32)>,
    /// Ways back used by Teleport and Exit: leave map/point, entered map/point.
    pub telepo: Vec<[i32; 4]>,
    /// FFVI: Terra has learnt what she is (the command Trance).
    pub trance: bool,
    /// and the points saved up for it, 0-128 (`MagicLearningValue`).
    #[serde(default)]
    pub trance_ap: i32,
    pub secs: f64,
    pub steps: i32,
    pub seen: BTreeSet<i32>,
    pub kills: std::collections::BTreeMap<i32, i32>,
    /// FFVI: the formations met so far, by their Veldt number, and the group
    /// the Veldt drew from last.
    #[serde(default)]
    pub veldt: BTreeSet<i32>,
    #[serde(default)]
    pub veldt_at: i32,
    /// FFVI: fights won with the Cursed Shield on.
    #[serde(default)]
    pub shield_wins: i32,
    pub opt: Options,
}

impl State {
    pub fn new(d: &Data, party: Vec<Char>) -> State {
        State {
            party,
            corps: vec![],
            svars: vec![],
            reserve: Vec::new(),
            away: BTreeSet::new(),
            espers: BTreeSet::new(),
            slots: Vec::new(),
            slot: 0,
            gil: d.init("INIT_GIL").0,
            items: Vec::new(),
            flags: BTreeSet::new(),
            at: Place { map: 1, x: 145, y: 157, layer: 2, dir: 1 },
            ride: 1,
            ship: None,
            airship: None,
            airship_map: 0,
            chocobo_map: 0,
            mount: 0,
            chocobo: None,
            armor: 0,
            set_vehicle: 0,
            airship_kind: 0,
            flown: 0,
            hangs: None,
            airship_hidden: false,
            gps: 0,
            world_at: None,
            timer: None,
            timer_hidden: false,
            timer_held: false,
            timer_ways: (false, false),
            jobs: BTreeSet::new(),
            magic: BTreeSet::new(),
            caught: 0,
            kept_party: vec![],
            canoe: false,
            events: Vec::new(),
            spent: Vec::new(),
            telepo: Vec::new(),
            trance: false,
            trance_ap: 0,
            secs: 0.0,
            steps: 0,
            seen: BTreeSet::new(),
            kills: Default::default(),
            veldt: Default::default(),
            veldt_at: 0,
            shield_wins: 0,
            opt: Options::default(),
        }
    }
    /// Someone new, as they first come. FFVI brings them (`in_type_id` 2) to
    /// the average level of those with us, the reserve included, those who
    /// left and guests not, plus a bonus of their own (the original's list
    /// `correctLevelAtFirstTime`, 2026-12-25).
    pub fn fresh(&self, d: &Data, cid: i32) -> Char {
        let mut c = Char::from_status(d, cid, &Char::default_name(d, cid));
        if !d.ways.waiting || d.i("character_status", cid, "in_type_id") != 2 || cid >= 30 {
            return c;
        }
        let with: Vec<i32> = self.party.iter().chain(&self.reserve).filter(|c| c.cid <= 14 && !self.away.contains(&c.cid)).map(|c| c.lv).collect();
        if with.is_empty() {
            return c;
        }
        let more = match cid {
            2 | 3 | 5 | 6 | 8 | 12 | 13 | 17 | 19 | 24 | 25 | 28 => 2,
            11 | 16 | 29 => 5,
            15 | 18 | 22 => -3,
            _ => 0,
        };
        let lv = (with.iter().sum::<i32>() / with.len() as i32 + more).clamp(1, 99);
        c.raise_to(d, lv, &mut crate::base::rng::Rng::new(cid as u64));
        c
    }
    /// Someone joins: as they were when they left, or fresh from the table.
    pub fn join(&mut self, d: &Data, cid: i32) {
        self.away.remove(&cid);
        if self.party.iter().any(|c| c.cid == cid) {
            return;
        }
        let mut c = match self.reserve.iter().position(|c| c.cid == cid) {
            Some(k) => self.reserve.remove(k),
            None => {
                let mut c = self.fresh(d, cid);
                // FFV: Krile takes up Galuf's jobs, ABP and abilities.
                if d.ways.jobs && cid == 5 {
                    if let Some(g) = self.party.iter().chain(&self.reserve).find(|c| c.cid == 3) {
                        (c.abp, c.learned, c.set) = (g.abp.clone(), g.learned.clone(), g.set.clone());
                        let job = g.job;
                        c.set_job(d, job);
                    }
                }
                c
            }
        };
        if d.ways.jobs {
            for &a in &self.magic {
                if !c.known.contains(&a) {
                    c.known.push(a);
                }
            }
        }
        // FFVI's party is four at most; whoever else joins waits to be
        // chosen when a party is formed.
        if d.ways.waiting && self.party.len() >= 4 {
            self.reserve.push(c);
            return;
        }
        self.party.push(c);
    }
    /// FFVI: makes exactly these characters the party, in this order, from
    /// the party, the reserve or (guests such as the Narshe moogles) fresh.
    pub fn take_party(&mut self, d: &Data, cids: &[i32]) {
        let mut new: Vec<Char> =
            cids.iter().filter(|&&c| c > 0 && !self.party.iter().chain(&self.reserve).any(|k| k.cid == c)).map(|&c| self.fresh(d, c)).collect();
        let mut pool: Vec<Char> = std::mem::take(&mut self.party);
        pool.append(&mut self.reserve);
        for &cid in cids.iter().filter(|&&c| c > 0) {
            let c = match pool.iter().position(|c| c.cid == cid) {
                Some(k) => pool.remove(k),
                None => match new.iter().position(|c| c.cid == cid) {
                    Some(k) => new.remove(k),
                    None => continue,
                },
            };
            self.party.push(c);
        }
        if self.party.is_empty() && !pool.is_empty() {
            self.party.push(pool.remove(0));
        }
        self.reserve = pool;
    }
    /// Whom a scene's command means: 0 the party, -1 everyone with us, or
    /// one character by number.
    pub fn meant(&mut self, who: i32) -> Vec<&mut Char> {
        let away = &self.away;
        match who {
            0 => self.party.iter_mut().collect(),
            -1 => self.party.iter_mut().chain(self.reserve.iter_mut().filter(|c| !away.contains(&c.cid))).collect(),
            n => self.party.iter_mut().chain(&mut self.reserve).filter(|c| c.cid == n).collect(),
        }
    }
    /// FFVI: keeps who the party now is, and where it stands, in its slot.
    pub fn store_slot(&mut self) {
        if self.slot > 0 {
            while self.slots.len() < self.slot {
                self.slots.push((vec![], None));
            }
            self.slots[self.slot - 1] = (self.party.iter().map(|c| c.cid).collect(), Some(self.at));
        }
    }
    /// The next party with anyone in it, after the one being played.
    pub fn next_slot(&self) -> Option<usize> {
        let n = self.slots.len();
        (1..=n).map(|k| (self.slot.max(1) - 1 + k) % n + 1).find(|&k| k != self.slot && !self.slots[k - 1].0.is_empty())
    }
    /// Someone leaves the party for now.
    pub fn leave(&mut self, cid: i32) {
        self.away.insert(cid);
        if let Some(k) = self.party.iter().position(|c| c.cid == cid) {
            if self.party.len() > 1 {
                let c = self.party.remove(k);
                self.reserve.push(c);
            }
        }
    }
    /// FFVI: Gau learns the ways of these monsters (Rage abilities, type 625,
    /// name their monster).
    pub fn learn_rages(&mut self, d: &Data, monsters: &[i32]) {
        let t = d.t("ability");
        let new: Vec<i32> = t.ids.iter().copied().filter(|&a| t.i(a, "type_id") == 625 && monsters.contains(&t.i(a, "data_a"))).collect();
        if let Some(c) = self.party.iter_mut().chain(&mut self.reserve).find(|c| c.cid == 12) {
            for a in new {
                if !c.known.contains(&a) {
                    c.known.push(a);
                }
            }
            c.known.sort();
        }
    }
    /// The name a character goes by now (party, reserve or their usual name).
    pub fn name_of(&self, d: &Data, cid: i32) -> String {
        self.party.iter().chain(&self.reserve).find(|c| c.cid == cid).map_or_else(|| Char::default_name(d, cid), |c| c.name.clone())
    }
    /// The vehicles left standing on a map: their `ride`, and where.
    pub fn waiting(&self, map: i32) -> Vec<(i32, (i32, i32))> {
        let here = |w: i32| w == 0 || w == map;
        let airship = self.airship.filter(|_| !self.airship_hidden && here(self.airship_map));
        let chocobo = self.chocobo.filter(|_| here(self.chocobo_map));
        [(4, self.ship), (3, airship), (5, chocobo)].into_iter().filter_map(|(r, p)| Some((r, p?))).collect()
    }
    pub fn flag(&self, cat: u8, i: i32) -> bool {
        self.flags.contains(&(cat, i))
    }
    pub fn count(&self, content: i32) -> i32 {
        self.items.iter().find(|i| i.0 == content).map_or(0, |i| i.1)
    }
    /// Adds things (or gil); false when nothing more fits.
    pub fn give(&mut self, d: &Data, content: i32, n: i32) -> bool {
        if content == 1 {
            self.gil = (self.gil + n).min(d.most_gil);
            return true;
        }
        match self.items.iter_mut().find(|i| i.0 == content) {
            Some(i) if i.1 >= 99 => false,
            Some(i) => {
                i.1 = (i.1 + n).min(99);
                true
            }
            None => {
                self.items.push((content, n.min(99)));
                true
            }
        }
    }
    pub fn take(&mut self, content: i32, n: i32) -> bool {
        let Some(p) = self.items.iter().position(|i| i.0 == content && i.1 >= n) else { return false };
        self.items[p].1 -= n;
        if self.items[p].1 == 0 {
            self.items.remove(p);
        }
        true
    }
    pub fn average_level(&self) -> i32 {
        self.party.iter().map(|c| c.lv).sum::<i32>() / self.party.len().max(1) as i32
    }
    /// Puts a piece of equipment on, taking it from the bag.
    /// Some of it cures as it goes on (FFVI's ribbons and rings,
    /// `EquipUtility.RecoveryConditionsFromEquipment`).
    pub fn equip(&mut self, d: &Data, who: usize, slot: usize, content: i32) {
        let old = self.party[who].gear[slot];
        if content != 0 {
            self.take(content, 1);
        }
        if old != 0 {
            self.give(d, old, 1);
        }
        let other = self.party[who].hold(d, slot, content);
        if other != 0 {
            self.give(d, other, 1);
        }
        for row in d.misc["equipment_recovery_conditions"].as_array().into_iter().flatten().filter(|r| r["equipment_content_id"] == content) {
            self.party[who].cond.retain(|&c| !row["recovery_condition_ids"].as_array().is_some_and(|l| l.iter().any(|v| *v == c)));
        }
    }
    /// The strongest usable equipment for every slot.
    pub fn equip_best(&mut self, d: &Data, who: usize) {
        // (FFVI leaves the relics alone: case `gear-words`)
        let slots = if d.ways.relics { 4 } else { gear_slots(d) };
        // FFVI takes everything off first; the Genji Glove puts the best two
        // weapons in both hands, the Gauntlet leaves the left empty (case
        // `re-equip`).
        let was = self.party[who].gear;
        let (genji, gauntlet) = (self.party[who].relic_fn(d, relic::GENJI_GLOVE), self.party[who].relic_fn(d, relic::GAUNTLET));
        if d.ways.relics {
            for (slot, &worn) in was.iter().enumerate().take(slots) {
                // (never one that would be lost to a full bag)
                if self.count(worn) < 99 {
                    self.equip(d, who, slot, 0);
                }
            }
        }
        for slot in 0..slots {
            let score = |c: i32| match d.kind(c) {
                Kind::Weapon(w) => d.i("weapon", w, "attack") * 10 + d.i("weapon", w, "accuracy_rate") / 4,
                Kind::Armor(a) => d.i("armor", a, "defense") * 10 + d.i("armor", a, "ability_evasion_rate") - d.i("armor", a, "weight") / 4,
                _ => -1,
            };
            let now = self.party[who].gear[slot];
            let best = self
                .items
                .iter()
                .map(|i| i.0)
                .filter(|&c| self.party[who].can_equip(d, c))
                .filter(|&c| {
                    if d.ways.relics && slot == 1 && (genji || gauntlet) {
                        genji && matches!(d.kind(c), Kind::Weapon(_))
                    } else {
                        fits(d, slot, c) && (!d.ways.relics || slot > 1 || slot_of(d, c) == Some(slot))
                    }
                })
                // FFIV: the favoured hand takes a weapon, the other a shield.
                .filter(|&c| !d.ways.either_hand || slot > 1 || matches!(d.kind(c), Kind::Weapon(_)) == (slot == self.party[who].favored_slot(d)))
                .max_by_key(|&c| score(c));
            if d.ways.either_hand {
                if let Some(b) = best.filter(|&b| score(b) > score(now)) {
                    self.equip(d, who, slot, b);
                }
                continue;
            }
            // Setzer's Bandana: what only the story could put on stays, if
            // nothing better is there (estimated).
            if d.ways.relics && best.is_none() && was[slot] != 0 && now == 0 && !self.party[who].can_equip(d, was[slot]) {
                self.equip(d, who, slot, was[slot]);
            }
            if let Some(b) = best {
                // Bare hands can beat a weapon for high-level monks.
                let mut t = self.party[who].clone();
                let before = t.stats(d);
                t.gear[slot] = b;
                let after = t.stats(d);
                let better = if d.ways.battle == crate::data::ways::Rules::Six {
                    score(b) > score(now)
                } else if slot == 0 {
                    after.atk * after.hits > before.atk * before.hits
                } else {
                    after.def > before.def || (after.def == before.def && score(b) > score(now))
                };
                if better {
                    self.equip(d, who, slot, b);
                }
            }
        }
    }
}
