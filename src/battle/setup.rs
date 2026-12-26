//! How a fight is made: who stands in it, where, and how it opens.
use super::*;

/// The scripts' comparisons: ≦ ≧ ＝ ≠ ＜ ＞.
pub(super) fn compare(a: i32, op: &str, b: i32) -> bool {
    match op {
        "≦" | "<=" => a <= b,
        "≧" | ">=" => a >= b,
        "≠" | "!=" => a != b,
        "＜" | "<" => a < b,
        "＞" | ">" => a > b,
        _ => a == b,
    }
}

/// Where FFVI puts a monster: one of nine places and the formation's offset.
pub(super) fn foe_spot(d: &Data, party: i32, slot: i32) -> (i32, i32) {
    let (col, row) = ((slot - 1) / 3, (slot - 1) % 3);
    let (bx, by) = (-40 - 35 * col - 8 * (row - 1), 35 * (1 - row));
    let ox = d.i("monster_party", party, &format!("monster{slot}_x_position"));
    let oy = d.i("monster_party", party, &format!("monster{slot}_y_position"));
    (fx::MIDDLE.0 as i32 + bx + ox, fx::MIDDLE.1 as i32 - (by + oy))
}

pub(super) fn monster_unit(d: &Data, id: i32) -> Unit {
    let g = |c: &str| d.i("monster", id, c);
    let attrs = d.attributes(g("resistance_attribute"));
    Unit {
        monster: id,
        name: d.msg(d.s("monster", id, "mes_id_name")).to_string(),
        hp: g("hp"),
        mhp: g("hp"),
        mp: g("mp"),
        lv: g("lv"),
        st: Stats { atk: g("attack"), acc: g("accuracy_rate"), hits: g("attack_count").max(1), def: g("defense"), eva: g("evasion_rate"), meva: g("magic_evasion_rate"), crit: g("critical_rate") },
        six: Six { vig: 0, bp: g("attack"), mag: g("ability_attack"), mdef: g("ability_defense"), eva: g("evasion_rate"), hit: g("accuracy_rate"), ..Six::default() },
        int: g("intelligence"),
        luck: g("luck"),
        agi: g("agility"),
        resist: attrs.iter().filter(|a| a.1 == 2).map(|a| a.0).collect(),
        weak: attrs.iter().filter(|a| a.1 == 1).map(|a| a.0).collect(),
        null: attrs.iter().filter(|a| a.1 == 3).map(|a| a.0).collect(),
        absorb: attrs.iter().filter(|a| a.1 == 4).map(|a| a.0).collect(),
        safe: d.cond_group(g("resistance_condition")),
        species: d.species(g("species")),
        adds: g("attack_plus"),
        adds_el: d.attributes(g("attack_attribute")).first().map_or(0, |a| a.0),
        // What it is born with: FFI names the condition, the others a group.
        cond: match g("initial_condition") {
            0 => vec![],
            c if d.game == 1 => vec![(c, 0)],
            c => d.cond_group(c).into_iter().map(|k| (k, 0)).collect(),
        },
        boss: g("boss") != 0,
        fall: fall::Fall::of(d, id),
        ends: false,
        fade: 1.0,
        armed: true,
        ..Unit::default()
    }
}

pub(super) fn hero_unit(d: &Data, c: &Char, i: usize) -> Unit {
    let mut u = Unit {
        hero: Some(i),
        name: c.name.clone(),
        hp: c.hp,
        mhp: c.mhp,
        lv: c.lv,
        st: c.stats(d),
        int: c.int,
        luck: c.luck,
        agi: c.agi,
        cond: c.cond.iter().map(|&k| (k, 0)).collect(),
        resist: c.resists(d),
        weak: c.elements(d, 1),
        null: c.elements(d, 3),
        absorb: c.elements(d, 4),
        safe: c.resists_cond(d),
        pose: "Default_00",
        fade: 1.0,
        ..Unit::default()
    };
    if let Kind::Weapon(w) = d.kind(c.gear[0]) {
        u.hit_weak = d.attributes(d.i("weapon", w, "weak_attribute")).iter().map(|a| a.0).collect();
        u.hit_species = d.species(d.i("weapon", w, "effective_species"));
        u.armed = true;
    }
    if d.game == 5 {
        // FFV: the weapon's attack and hit rate, strength, magic, and the
        // armour's defences (docs/ff5/BATTLE.md, formulas).
        use crate::jobs::sup;
        let mut six = Six { vig: c.str_, mag: c.magic, eva: c.eva, bp: 0, hit: 100, mdef: 0, back: c.back, ..Six::default() };
        let (mut def, mut weapons, mut shield) = (0, 0, false);
        for g in c.gear {
            match d.kind(g) {
                Kind::Weapon(w) => {
                    weapons += 1;
                    if weapons == 2 {
                        six.bp2 = d.i("weapon", w, "attack");
                        continue;
                    }
                    six.bp = d.i("weapon", w, "attack");
                    six.hit = d.i("weapon", w, "accuracy_rate").max(1);
                    six.reach = d.i("weapon", w, "back_flag") == 1;
                }
                Kind::Armor(a) => {
                    shield |= d.i("armor", a, "parts_group_id") == 2;
                    def += d.i("armor", a, "defense");
                    six.mdef += d.i("armor", a, "ability_defense");
                    six.eva += d.i("armor", a, "evasion_rate");
                }
                _ => {}
            }
        }
        // Bare hands: a monk's fists grow with level (Barehanded), anyone
        // else's do little (SNES rules, estimated).
        if weapons == 0 {
            six.bp = if c.has_support(d, sup::BAREHANDED) { c.lv * 2 + 3 } else { 1 };
            six.hit = 100;
        }
        // Two-Handed: one weapon, no shield, twice the power.
        six.grip = weapons == 1 && !shield && c.has_support(d, sup::TWO_HANDED);
        u.st.def = def;
        let hp_up = [(sup::HP30, 30), (sup::HP20, 20), (sup::HP10, 10)].iter().find(|(a, _)| c.has_support(d, *a)).map_or(0, |x| x.1);
        if hp_up > 0 {
            u.mhp = (u.mhp * (100 + hp_up) / 100).min(9999);
            u.hp = u.hp.min(u.mhp);
        }
        if c.has_support(d, sup::BERSERK) && !u.cond.iter().any(|x| x.0 == 18) {
            u.cond.push((18, 0));
        }
        u.six = six;
    }
    if d.game == 6 {
        // Battle power and hit rate from the weapon (bare hands: the
        // member's own), defences and evasion from the armour.
        let mut six = Six { vig: c.str_, mag: c.magic, eva: c.eva, bp: d.i("character_status", c.cid, "attack"), hit: 100, mdef: 0, ..Six::default() };
        let mut def = 0;
        let mut weapons = 0;
        for g in c.gear {
            match d.kind(g) {
                Kind::Weapon(w) => {
                    weapons += 1;
                    if weapons == 2 {
                        (six.bp2, six.arm2) = (d.i("weapon", w, "attack"), w);
                        continue;
                    }
                    (six.bp, six.arm) = (d.i("weapon", w, "attack"), w);
                    six.hit = d.i("weapon", w, "accuracy_rate").max(1);
                    six.reach = d.i("weapon", w, "back_flag") == 1;
                }
                Kind::Armor(a) => {
                    let own = d.i("armor", a, "defense");
                    let imps = IMP_ARMOR.contains(&a);
                    def += if imps { own.min(1) } else { own };
                    six.mdef += d.i("armor", a, "ability_defense");
                    six.imp_def += if imps { own } else { own.min(1) };
                    six.eva += d.i("armor", a, "evasion_rate");
                }
                _ => {}
            }
        }
        u.st.def = def;
        // Relics (rules::relic; the amounts follow the SNES game, estimated).
        use crate::rules::relic::*;
        let earrings = c.wears(d, EARRING) as i32;
        six.mag_up = earrings * 25 + c.wears(d, HEROS_RING) as i32 * 25;
        six.phys_up = i32::from(c.wears(d, GIGAS_GLOVE) + c.wears(d, HEROS_RING) > 0) * 25;
        six.genji = c.relic_fn(d, GENJI_GLOVE);
        if c.wears(d, HYPER_WRIST) > 0 {
            six.vig = six.vig * 3 / 2;
        }
        six.four = c.relic_fn(d, MASTERS_SCROLL);
        six.grip = c.relic_fn(d, GAUNTLET) && weapons == 1 && c.gear[1] == 0;
        six.sure = c.wears(d, SNIPER_EYE) > 0;
        six.back = c.back;
        u.six = six;
        // Umaro's own mind (59).
        for k in d.cond_group(d.i("character_status", c.cid, "initial_condition_group")) {
            if matches!(k, OWN_WAY | DOG) {
                u.cond.push((k, 0));
            }
        }
        if u.has(TRANCE_LASTING) {
            u.cond.push((TRANCE, 0));
        }
    }
    // Lasting conditions worn gear puts on (`wear_condition_group_id`:
    // FFVI's Protect Ring and Angel Wings' Float, FFV's Hermes' Sandals'
    // Haste, Reflect Ring, Cursed Ring's Doom …).
    if matches!(d.game, 5 | 6) {
        for &g in &c.gear {
            if let Kind::Armor(a) = d.kind(g) {
                for k in d.cond_group(d.i("armor", a, "wear_condition_group_id")) {
                    if !u.has(k) {
                        u.cond.push((k, 0));
                    }
                }
            }
        }
        // (Doom from a ring comes once.)
        u.worn = u.cond.iter().map(|k| k.0).filter(|&k| k != DOOM[usize::from(d.game == 5)] && (k == TRANCE_LASTING || !c.cond.contains(&k))).collect();
    }
    u
}

impl Game {
    /// A whole fight, from the first flash to the spoils.
    /// `boss`: opens the way the story's great fights do.
    pub fn fight(&mut self, party: i32, bg: i32, scripted: bool, boss: bool) -> Outcome {
        let m = self.mixer();
        if self.d.game == 6 {
            self.met(party);
        }
        let mut b = Battle::new(self, party, bg);
        b.flags = self.d.battle_flags(party);
        let bgm = self.d.i("monster_party", party, "battle_bgm_asset_id");
        let bgm = if bgm > 0 { bgm } else if self.d.game == 1 { 77 } else { 0 };
        // Without a tune of its own the fight keeps whatever is playing.
        b.keep_music = bgm == 0 && m.lock().unwrap().music_id != 0;
        if std::env::var_os("FF1_TRACE").is_some() {
            eprintln!("fight {party}: tune {bgm}, playing {}, keeps it {}", m.lock().unwrap().music_id, b.keep_music);
        }
        if !b.keep_music {
            m.lock().unwrap().push();
        }
        self.se(13);
        if self.d.game == 6 {
            b.side_start(self);
        }
        if self.d.game == 6 {
            b.six_line_up(self, scripted);
            b.story.home = b.units.iter().map(|u| (u.x, u.y)).collect();
        }
        b.open(self, bgm, boss);
        let no_escape = self.d.i("monster_party", party, "not_escape") != 0;
        let out = match (b.flags.contains(&AUTO) && self.d.game != 6).then(|| b.event_code(self, party)).flatten() {
            Some(code) => b.run_event(self, &code).unwrap_or_else(|| b.run(self, no_escape, scripted)),
            None => b.run(self, no_escape, scripted),
        };
        // Back to the party's own records, but for a story fight that leaves
        // no trace and whoever only came for the fight.
        let own = self.s.party.len() - b.story.guests.len();
        b.keep(self);
        let guests = self.s.party.split_off(own);
        for (cid, way) in b.story.leaves.iter().map(|&c| (c, "離脱")).chain(b.story.joins.iter().map(|&c| (c, "加入"))) {
            let who = if cid == 4 { "シャドウ" } else { "ガウ" };
            self.call(&format!("メンバー{way}：{who}"));
        }
        if !b.story.joins.is_empty() {
            let prey = std::mem::take(&mut b.story.prey);
            let d = &self.d;
            self.s.learn_rages(d, &prey);
        }
        if out == Outcome::Lost && !self.may_lose && !b.flags.contains(&1) && !b.flags.contains(&23) {
            // The end of the game still shows them.
            self.s.party.extend(guests);
        }
        if out == Outcome::Lost && (b.flags.contains(&1) || b.flags.contains(&23)) {
            // A fight the story means to be lost: everyone gets up and it goes on.
            // FFII's party wakes in Altair fully healed (original, after the
            // Black Knights).
            let full = self.d.game == 2;
            for c in &mut self.s.party {
                c.cond.remove(&KO());
                c.hp = if full { c.mhp } else { c.hp.max(1) };
                if full {
                    c.mp = c.mmp;
                    c.cond.clear();
                }
            }
            b.leave(self);
            if !b.keep_music {
                let back = m.lock().unwrap().pop();
                if !back {
                    m.lock().unwrap().stop_music(0.0);
                }
            }
            return Outcome::Fled;
        }
        if out == Outcome::Lost && !self.may_lose {
            self.game_over(&mut b);
            return out;
        }
        b.leave(self);
        if !b.keep_music {
            let back = m.lock().unwrap().pop();
            if !back {
                m.lock().unwrap().stop_music(0.0);
            }
        }
        out
    }
    fn game_over(&mut self, b: &mut Battle) {
        match self.d.bgm_constant("BGM_BATTLE_LOSE") {
            0 => self.mixer().lock().unwrap().stop_music(0.5),
            n => self.music(n),
        }
        b.banner = self.d.sys(22).to_string();
        crate::defeat::told(self, &mut |g| b.draw(g));
        self.lost = true;
        self.mixer().lock().unwrap().stop_music(0.5);
        self.f = Default::default();
    }
}

impl Battle {
    /// The fight's marks on the party's own records.
    pub(super) fn keep(&self, g: &mut Game) {
        let own = g.s.party.len() - self.story.guests.len();
        let keep = if self.story.forced == 2 { 0 } else { own };
        for u in &self.units {
            if let Some(i) = u.hero.filter(|&i| i < keep) {
                let c = &mut g.s.party[i];
                c.hp = u.hp.clamp(0, c.mhp);
                // What a scene laid on them stays until a scene lifts it.
                let told: Vec<i32> = c.cond.iter().copied().filter(|&k| SCENE_GIVEN.contains(&g.d.i("condition", k, "condition_type"))).collect();
                c.cond = u.cond.iter().map(|k| k.0).filter(|k| [KO(), SILENCE(), DARK(), POISON(), STONE()].contains(k)).filter(|&k| k != SILENCE() && k != DARK()).collect();
                if g.d.game == 6 {
                    // (`condition.until_type` 3 of the common ones)
                    c.cond.extend(u.cond.iter().map(|k| k.0).filter(|&k| matches!(k, 9 | IMP | 15 | 17) && !u.worn.contains(&k)));
                }
                c.cond.extend(told);
                if c.hp == 0 && !c.cond.contains(&STONE()) {
                    c.cond.insert(KO());
                }
            }
        }
    }
    pub fn new(g: &mut Game, party: i32, bg: i32) -> Battle {
        let (mut units, pics) = Self::foe_units(g, party);
        let sheets = Self::hero_units(g, &mut units);
        let bg = if bg > 0 { bg } else { g.d.i("monster_party", party, "battle_background_asset_id").max(1) };
        let name = g.d.s("battle_background_asset", bg, "asset_name").to_string();
        let backdrop = Img::load(&g.d.root.join("monster").join(format!("{name}.png")));
        let n = g.s.party.len();
        g.expect_effects(&units);
        let shadows = pics.iter().map(ground_shadow).collect();
        // Gau among the foes goes by the name he was given.
        for u in units.iter_mut().filter(|u| u.name.contains('(')) {
            u.name = g.fill_text(&u.name);
        }
        Battle {
            units,
            backdrop,
            ground: (bg, bg),
            danced: vec![],
            drew_blow: false,
            flowing: false,
            paused: false,
            resume: None,
            due_at: f32::MAX,
            owed: 0.0,
            listed: 0.0,
            busy: vec![],
            waits: vec![],
            won: None,
            shadows,
            dots: fall::dots(&g.d),
            pics,
            sheets,
            // The machine's battle picture: the original names none in its
            // tables (bc_ff6_p022 is the only armour among the battle sheets).
            mech: if g.d.game == 6 && g.s.armor > 0 { g.sheets.get("bc_ff6_p022") } else { None },
            aim: None,
            walked: Vec::new(),
            pops: vec![],
            digits: Digits::load(&g.d.root),
            show: None,
            echoes: vec![],
            marks: vec![],
            scene: fx::Scene::default(),
            sheet: vec![],
            banner: String::new(),
            flash: 0.0,
            zoom: 1.0,
            weapon: None,
            arms: vec![],
            drawn: (None, 0),
            blow: (0, 1),
            active: None,
            last: vec![Act::Nothing; n],
            mem: vec![0; n],
            spoils: false,
            plain: false,
            landed: false,
            prizes: vec![],
            last_hero: None,
            screen: "battle",
            formation: party,
            summoned: Vec::new(),
            clock: 0.0,
            desperate: false,
            cast_at: Vec::new(),
            trance: 0.0,
            rings: Vec::new(),
            forms: if g.d.game == 6 { [g.sheets.get("bc_ff6_p001_tr"), g.sheets.get("bc_ff6_p016")] } else { [None, None] },
            dog: None,
            opening: 1,
            side: Vec::new(),
            side_pc: 0,
            side_vars: [0; 16],
            side_calls: Vec::new(),
            hide_ui: false,
            story: Default::default(),
            extra: Default::default(),
            twin: Vec::new(),
            golem: 0,
            six_game: g.d.game == 6,
            passed: 0.0,
            warded: Vec::new(),
            auto: Vec::new(),
            flags: Vec::new(),
            keep_music: false,
            death_at: (-1.0, 0),
            said: vec![String::new(); n],
            shared: false,
            struck: None,
            round: 0,
            speed: 1.0,
            veil: None,
            back: (1.0, 1.0),
            atb: Vec::new(),
        }
    }
    /// The foes of a formation where they stand, and their pictures.
    fn foe_units(g: &mut Game, party: i32) -> (Vec<Unit>, Vec<Img>) {
        let d = &g.d;
        let mut units: Vec<Unit> = Vec::new();
        let mut pics: Vec<Img> = Vec::new();
        let mut seen: HashMap<i32, usize> = HashMap::new();
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); 3];
        for slot in 1..=9 {
            let id = d.i("monster_party", party, &format!("monster{slot}"));
            if id == 0 {
                continue;
            }
            let mut u = monster_unit(d, id);
            // Some foes are people: their picture is a character's.
            let man = d.misc_rows("animation_enemy_params").find(|r| r["monster_id"].as_i64() == Some(id as i64)).map(|r| (r["character_status_id"].as_i64().unwrap_or(0) as i32, r["character_status_job_id"].as_i64().unwrap_or(0) as i32));
            if let Some(im) = man.filter(|_| !seen.contains_key(&id)).and_then(|(c, job)| d.char_asset(c, job)).and_then(|a| g.sheets.get(d.s("character_asset", a, "asset_name"))).and_then(|s| facing_foe(&s)) {
                pics.push(im);
                seen.insert(id, pics.len() - 1);
            }
            let pic = *seen.entry(id).or_insert_with(|| {
                pics.push(monster_picture(d, id).unwrap_or_else(|| Img::new(32, 32)));
                pics.len() - 1
            });
            u.sprite = pic;
            u.place = slot - 1;
            (u.w, u.h) = (pics[pic].w, pics[pic].h);
            columns[(slot as usize - 1) / 3].push(units.len());
            units.push(u);
        }
        // The last three places stand at the left, the first three nearest the
        // party; each row a little further left.  Measured on the wolves of the
        // reference pictures; the columns further in follow the same spacing.
        let mut left = 0;
        let filled = columns.iter().filter(|c| !c.is_empty()).count();
        for c in columns.iter().rev().filter(|c| !c.is_empty()) {
            let wide = c.iter().map(|&i| units[i].w).max().unwrap_or(32);
            let mid = if left > 0 { left + wide / 2 } else if filled == 1 { 73.max(wide / 2 + 24) } else { 56.max(wide / 2 + 22) };
            let tall = c.iter().map(|&i| units[i].h).max().unwrap_or(32);
            for (k, &i) in c.iter().enumerate() {
                let row = if c.len() == 1 { 1 } else { units[i].place % 3 };
                units[i].x = mid - row * 8;
                units[i].y = [68, 107, 146][row as usize].max(units[i].h + 14);
                if tall > 52 && c.len() > 1 {
                    // Bigger beasts share the height evenly.
                    units[i].y = 172 - (c.len() - 1 - k) as i32 * (150 - tall).clamp(20, 90) / (c.len() - 1) as i32;
                }
            }
            left = mid + wide / 2 + 14;
        }
        // Squeeze very wide groups onto the small screen.
        let right = units.iter().map(|u| u.x + u.w / 2).max().unwrap_or(0);
        if right > 218 && d.game != 6 {
            let from = units.iter().map(|u| u.x - u.w / 2).min().unwrap_or(0);
            let f = 214.0 / (right - from) as f32;
            for u in &mut units {
                u.x = 4 + u.w / 2 + ((u.x - u.w / 2 - from) as f32 * f) as i32;
            }
        }
        if d.game == 6 {
            // FFVI places each monster from its party's own numbers: one of
            // nine places, plus that monster's offset (x right, y up). The
            // places form three columns 35 dots apart going left from 40
            // dots left of the middle, rows 35 dots apart, each row 8 dots
            // further left than the one above (fitted exactly to the
            // original's anim logs of Narshe's guards and Silver Lobos:
            // places 2, 4, 5 and 9). The spot is the picture's foot, in the
            // original's battle measure (0,0 the middle, our 160,116).
            for u in units.iter_mut() {
                (u.x, u.y) = foe_spot(d, party, u.place as i32 + 1);
            }
        }
        (units, pics)
    }
    /// The party joins them; gives their sheets.
    fn hero_units(g: &mut Game, units: &mut Vec<Unit>) -> Vec<Option<Rc<Sheet>>> {
        let d = &g.d;
        let mut sheets = Vec::new();
        for (i, c) in g.s.party.iter().enumerate() {
            let mut u = hero_unit(d, c, i);
            if d.game == 6 {
                // The original's places (anim logs at Narshe: feet at 82,16,
                // 92,-3, 102,-22 and on, 10 right and 19 down each); the back
                // row a step further from the foes.
                u.x = 242 + i as i32 * 10 + if c.back { 11 } else { 0 };
                u.y = 100 + i as i32 * 19;
            } else {
                u.x = 246 + i as i32 * 8;
                u.y = 86 + i as i32 * 24;
            }
            (u.w, u.h) = (24, 30);
            units.push(u);
        }
        for c in &g.s.party {
            let mut n = g.d.char_asset(c.cid, c.job).map_or(String::new(), |i| g.d.s("character_asset", i, "asset_name").to_string());
            if let Some(p) = g.disguise(c.cid) {
                n = format!("bc_{p}");
            }
            sheets.push(g.sheets.get(&n));
        }
        sheets
    }
    // ---- the opening --------------------------------------------------------
    /// The field gives way to the battle, then the foes come in from the left
    /// and the party from the right. Numbers from the original: MECHANICS.md,
    /// "How a fight begins".
    fn open(&mut self, g: &mut Game, bgm: i32, boss: bool) {
        for u in &mut self.units {
            u.away = true;
        }
        let rises = |d: &Data, u: &Unit| u.hero.is_none() && d.i("monster", u.monster, "in_type_id") == 6;
        let world = g.d.is_world(g.s.at.map);
        // When the music starts and when a boss begins to show.
        let (name, starts, shows) = if boss { ("encount_bossec", 1.1333, 1.5667) } else if world { ("encount_screenscale", 0.8167, 9.0) } else { ("encount_dungeon", 0.7333, 9.0) };
        let film = g.fx.lock().unwrap().get(name);
        let mut played = false;
        // How long a boss has already been showing.
        let mut risen = 0.0;
        if let Some(film) = film.filter(|_| g.f.map.is_some()) {
            // Out in the world the picture first draws back beyond the edges.
            let far = if world && !boss { 1.5 } else { 1.0 };
            let field = g.field_shot((g.lo.w as f32 * far) as i32, (240.0 * far) as i32, !world || boss);
            let mut s = fx::Show::opening(film, &field, g.frame as u32 * 31 + 5);
            let end = s.secs();
            while s.t < end - 0.001 {
                s.step(g.dt);
                if s.t >= starts && !played {
                    g.music(bgm);
                    played = true;
                }
                let covered = s.cover() >= 1.0;
                self.back = (s.told("back.size").unwrap_or(1.0).max(1.0), s.told("back.cover").unwrap_or(if covered { 0.0 } else { 1.0 }).clamp(0.0, 1.0));
                if s.t >= shows {
                    risen = s.t - shows;
                    for u in self.units.iter_mut().filter(|u| rises(&g.d, u)) {
                        u.away = false;
                        u.rises = Some(risen);
                    }
                }
                self.veil = Some((s, world && !boss));
                self.draw(g);
                g.end_frame();
                let Some((back, _)) = self.veil.take() else { break };
                s = back;
            }
            self.back = (1.0, 1.0);
        }
        if !played {
            g.music(bgm);
        }
        let mut t = 0.0;
        // (FFVI: those with an entrance of their own come after the others)
        let own: Vec<bool> = self.heroes().map(|i| self.six_game && self.six_own_way(g, i).is_some()).collect();
        loop {
            let (foes, party) = ((t * 1.3 / 0.375_f32).min(1.0), (t * 0.8 / 0.375_f32).min(1.0));
            let mut busy = party < 1.0;
            for u in &mut self.units {
                if let Some(k) = u.hero {
                    // Those who have fallen lie where they are.
                    let from = 160.0 + u.w as f32 * 0.5 - 92.0 + 24.0;
                    u.shift = if u.up() { (1.0 - party) * from * u.way() } else { 0.0 };
                    // They walk in (FFVI) or run with one arm swinging, a
                    // picture for 0.1 or 0.19 s (anim logs of all six).
                    u.pose = match g.d.game {
                        _ if party >= 1.0 || !u.up() => "Default_00",
                        6 => Battle::six_walk(t),
                        _ if (t / 0.19) as i32 % 2 == 0 => "RightAttack_01",
                        _ => "Default_00",
                    };
                    if own[k] {
                        continue;
                    }
                } else if rises(&g.d, u) {
                    let s = risen + t;
                    u.rises = (s < (u.h as f32 / 128.0).max(1.0)).then_some(s);
                    busy |= u.rises.is_some();
                } else {
                    // (from the side, the foes are the ones in the middle)
                    u.shift = if self.opening == six_places::SIDE { 0.0 } else { -(1.0 - foes) * 160.0 * u.way() };
                }
                u.away = false;
            }
            self.draw(g);
            g.end_frame();
            if !busy {
                break;
            }
            t += g.dt;
        }
        if self.six_game {
            self.six_enter(g);
        }
    }
}
