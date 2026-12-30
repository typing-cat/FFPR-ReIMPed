//! How a fight is made: who stands in it, where, and how it opens.
use super::*;
use crate::draw::dye;
use crate::note;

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
        st: Stats {
            atk: g("attack"),
            acc: g("accuracy_rate"),
            hits: g("attack_count").max(1),
            def: g("defense"),
            eva: g("evasion_rate"),
            meva: g("magic_evasion_rate"),
            crit: g("critical_rate"),
        },
        six: Six {
            vig: 0,
            bp: g("attack"),
            mag: g("ability_attack"),
            mdef: g("ability_defense"),
            eva: g("evasion_rate"),
            hit: g("accuracy_rate"),
            ..Six::default()
        },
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
            c if d.ways.battle == Rules::One => vec![(c, 0)],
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
    // (FFVI: a weapon may be in the left hand alone)
    let arm = c.gear[..if d.ways.relics { 2 } else { 1 }].iter().find(|&&g| matches!(d.kind(g), Kind::Weapon(_))).copied().unwrap_or(0);
    if let Kind::Weapon(w) = d.kind(arm) {
        u.hit_weak = d.attributes(d.i("weapon", w, "weak_attribute")).iter().map(|a| a.0).collect();
        u.hit_species = d.species(d.i("weapon", w, "effective_species"));
        u.armed = true;
    }
    if d.ways.battle == Rules::Five {
        five::gear(d, c, &mut u);
    }
    if d.ways.battle == Rules::Six {
        six_sums::gear(d, c, &mut u);
    }
    // Lasting conditions worn gear puts on (`wear_condition_group_id`:
    // FFVI's Protect Ring and Angel Wings' Float, FFV's Hermes' Sandals'
    // Haste, Reflect Ring, Cursed Ring's Doom …).
    if d.ways.gauges {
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
        u.worn = u
            .cond
            .iter()
            .map(|k| k.0)
            .filter(|&k| k != DOOM[usize::from(d.ways.battle == Rules::Five)] && (k == TRANCE_LASTING || !c.cond.contains(&k)))
            .collect();
    }
    u
}

impl Game {
    /// A whole fight, from the first flash to the spoils.
    /// `boss`: opens the way the story's great fights do.
    pub fn fight(&mut self, party: i32, bg: i32, scripted: bool, boss: bool) -> Outcome {
        self.second.fight = true;
        let out = self.fight_in(party, bg, scripted, boss);
        self.second.fight = false;
        out
    }
    fn fight_in(&mut self, party: i32, bg: i32, scripted: bool, boss: bool) -> Outcome {
        let m = self.mixer();
        let new = self.d.ways.battle == Rules::Six && self.met(party);
        let mut b = Battle::new(self, party, bg);
        b.new_here = new;
        b.flags = self.d.battle_flags(party);
        let bgm = self.d.i("monster_party", party, "battle_bgm_asset_id");
        let bgm = if bgm > 0 { bgm } else { self.d.ways.fight_tune };
        // Without a tune of its own the fight keeps whatever is playing.
        b.keep_music = bgm == 0 && m.lock().unwrap().tune(PLACE) != 0;
        note!(trace: "fight {party}: tune {bgm}, playing {}, keeps it {}", m.lock().unwrap().tune(PLACE), b.keep_music);
        crate::base::trace::sound(if b.keep_music { "Resume" } else { "Suspend" }, &[&"Primary", &0.2]);
        m.lock().unwrap().hold_all(!b.keep_music, 0.2);
        let opens = std::mem::take(&mut self.fight_opens);
        self.se(if opens > 0 { self.d.i("encount_effect", opens, "se_asset_id") } else { 13 });
        if self.d.ways.battle == Rules::Six {
            b.side_start(self);
        }
        if self.d.ways.battle == Rules::Six {
            b.six_line_up(self, scripted);
            b.story.home = b.units.iter().map(|u| (u.x, u.y)).collect();
        }
        for u in b.units.iter_mut().filter(|u| u.hero.is_none()) {
            u.born = (u.monster, u.cond.iter().map(|c| c.0).collect());
        }
        b.open(self, bgm, boss, opens);
        let no_escape = self.d.i("monster_party", party, "not_escape") != 0;
        // A fight that plays itself has no switch: the player's own waits.
        let own_auto = b.flags.contains(&AUTO) && std::mem::take(&mut self.auto_battle);
        let out = match (b.flags.contains(&AUTO) && self.d.ways.battle != Rules::Six).then(|| b.event_code(self, party)).flatten() {
            Some(code) => b.run_event(self, &code).unwrap_or_else(|| b.run(self, no_escape, scripted)),
            None => b.run(self, no_escape, scripted),
        };
        // However it ended (fled, lost), the switch stays only if wanted.
        self.auto_battle = (self.auto_battle || own_auto) && self.settings.keep_auto;
        self.shake.after_fight();
        // Back to the party's own records, but for a story fight that leaves
        // no trace and whoever only came for the fight.
        let own = self.s.party.len() - b.story.guests.len();
        b.keep(self);
        let guests = self.s.party.split_off(own);
        self.come_and_go(&mut b);
        if out == Outcome::Lost && !self.may_lose && !b.flags.contains(&MAY_LOSE) && !b.flags.contains(&NEVER_LOST) {
            // The end of the game still shows them.
            self.s.party.extend(guests);
        }
        if out == Outcome::Lost && (b.flags.contains(&MAY_LOSE) || b.flags.contains(&NEVER_LOST)) {
            // A fight the story means to be lost: everyone gets up and it goes on.
            // FFII's party wakes in Altair fully healed (original, after the
            // Black Knights).
            let full = self.d.ways.lost_heals;
            for c in &mut self.s.party {
                c.cond.remove(&KO());
                c.hp = if full { c.mhp } else { c.hp.max(1) };
                if full {
                    c.mp = c.mmp;
                    c.cond.clear();
                }
            }
            self.end_tune(OTHER, 0.5);
            b.leave(self);
            self.place_goes_on();
            return Outcome::Fled;
        }
        if out == Outcome::Lost && !self.may_lose {
            self.game_over(&mut b);
            return out;
        }
        self.end_tune(OTHER, 0.5);
        b.leave(self);
        self.place_goes_on();
        out
    }
    fn game_over(&mut self, b: &mut Battle) {
        self.shake = Default::default();
        match self.d.bgm_constant("BGM_BATTLE_LOSE") {
            0 => {
                self.end_tune(PLACE, 0.5);
                self.end_tune(OTHER, 0.5);
            }
            n => {
                self.mixer().lock().unwrap().hold_tune(PLACE, 0.0);
                self.music_at(OTHER, n, 0.0, 0.0);
            }
        }
        b.banner = self.d.sys(22).to_string();
        crate::screens::defeat::told(self, &mut |g| b.draw(g));
        self.lost = true;
        self.mixer().lock().unwrap().leave(0.5);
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
                c.cond = u
                    .cond
                    .iter()
                    .map(|k| k.0)
                    .filter(|k| [KO(), SILENCE(), DARK(), POISON(), STONE()].contains(k))
                    .filter(|&k| k != SILENCE() && k != DARK())
                    .collect();
                if g.d.ways.battle == Rules::Six {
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
            field: ground::Ground::of(&mut g.fx.lock().unwrap(), &name),
            painted: (name, 0),
            ground: (bg, bg),
            danced: vec![],
            begins: vec![],
            drew_blow: false,
            flowing: false,
            paused: false,
            resume: None,
            trail: Vec::new(),
            reels: None,
            first_of_two: None,
            rows_due: Vec::new(),
            fled: false,
            ready: Vec::new(),
            lived: 0.0,
            until: None,
            due_at: f32::MAX,
            owed: 0.0,
            listed: 0.0,
            busy: vec![],
            waits: vec![],
            won: None,
            shadows,
            dots: fall::dots(&g.d),
            growth: come::Growth::new(&g.d),
            pics,
            sheets,
            // The machine's battle picture: the original names none in its
            // tables (bc_ff6_p022 is the only armour among the battle sheets).
            mech: if g.d.ways.battle == Rules::Six
                && (g.s.armor > 0 || g.s.party.iter().any(|c| g.d.cond_of_type(super::IN_ARMOR).is_some_and(|k| c.cond.contains(&k))))
            {
                g.sheets.get("bc_ff6_p022")
            } else {
                None
            },
            aim: None,
            walked: Vec::new(),
            pops: vec![],
            digits: Digits::load(&g.d.root),
            show: None,
            echoes: vec![],
            marks: vec![],
            trails: vec![],
            room: Default::default(),
            later: vec![],
            began: 0.0,
            leaps: None,
            falls_with: None,
            sketches: false,
            coming: vec![],
            come: false,
            vanished: (vec![], 0.0),
            scene: fx::Scene::default(),
            sheet: vec![],
            banner: String::new(),
            flash: 0.0,
            zoom: 1.0,
            arms: vec![],
            drawn: (None, 0),
            light: None,
            blow: (0, 1),
            active: None,
            last: vec![Act::Nothing; n],
            spoils: false,
            plain: false,
            landed: false,
            prizes: vec![],
            last_hero: None,
            screen: "battle",
            formation: party,
            summoned: Vec::new(),
            lores: Vec::new(),
            facts: Vec::new(),
            elements: Vec::new(),
            new_here: false,
            clock: 0.0,
            cast_at: Vec::new(),
            trance: 0.0,
            tranced: 0.0,
            rings: Vec::new(),
            forms: if g.d.ways.battle == Rules::Six {
                [g.sheets.get("bc_ff6_p001_tr"), g.d.ways.forms.first().and_then(|f| g.sheets.get(f.1))]
            } else {
                [None, None]
            },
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
            asked: 0,
            low: Low::Row,
            offered: Default::default(),
            aimed: Vec::new(),
            took: Vec::new(),
            golem: 0,
            rules: g.d.ways.battle,
            passed: 0.0,
            script_clock: 0.0,
            script_clock_held: false,
            warded: Vec::new(),
            auto: Vec::new(),
            flags: Vec::new(),
            keep_music: false,
            death_at: (-1.0, 0),
            caption: Default::default(),
            said: vec![String::new(); n],
            shared: false,
            aims: 1,
            hurled: None,
            struck: None,
            round: 0,
            speed: 1.0,
            veil: None,
            back: (1.0, 1.0, 0),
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
            let staged = d.ways.battle == Rules::Six && u.has(ON_STAGE);
            // Some foes are people: their picture is a character's.
            let man = d
                .misc_rows("animation_enemy_params")
                .find(|r| r["monster_id"].as_i64() == Some(id as i64))
                .map(|r| (r["character_status_id"].as_i64().unwrap_or(0) as i32, r["character_status_job_id"].as_i64().unwrap_or(0) as i32));
            if let Some(im) = man
                .filter(|_| !seen.contains_key(&id))
                .and_then(|(c, job)| d.char_asset(c, job))
                .and_then(|a| g.sheets.get(d.s("character_asset", a, "asset_name")))
                .and_then(|s| {
                    if !staged {
                        return facing_foe(&s);
                    }
                    for (name, &(x, y, w, h)) in &s.rects {
                        u.guises.push((name.clone(), pics.len()));
                        pics.push(s.img.dyed(x, y, w, h, &dye::PLAIN));
                    }
                    u.pose = "Idle_00";
                    let &(x, y, w, h) = s.rects.get(u.pose)?;
                    Some(s.img.dyed(x, y, w, h, &dye::PLAIN))
                })
            {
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
            let mid = if left > 0 {
                left + wide / 2
            } else if filled == 1 {
                73.max(wide / 2 + 24)
            } else {
                56.max(wide / 2 + 22)
            };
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
        if right > 218 && d.ways.battle != Rules::Six {
            let from = units.iter().map(|u| u.x - u.w / 2).min().unwrap_or(0);
            let f = 214.0 / (right - from) as f32;
            for u in &mut units {
                u.x = 4 + u.w / 2 + ((u.x - u.w / 2 - from) as f32 * f) as i32;
            }
        }
        if d.ways.battle == Rules::Six {
            // FFVI places each monster from its party's own numbers: one of
            // nine places, plus that monster's offset (x right, y up). The
            // places form three columns 35 dots apart going left from 40
            // dots left of the middle, rows 35 dots apart, each row 8 dots
            // further left than the one above (fitted exactly to the
            // original's anim logs of Narshe's guards and Silver Lobos:
            // places 2, 4, 5 and 9). The spot is the picture's foot, in the
            // original's battle measure (0,0 the middle, our 160,116).
            for u in units.iter_mut() {
                (u.x, u.y) = foe_spot(d, party, u.place + 1);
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
            if d.ways.battle == Rules::Six {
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
    /// `encount_black`: the field darkens evenly, then the battlefield comes
    /// out of the dark, nobody on it yet (log of tests/cases/ff6/scene-flashback).
    fn open_black(&mut self, g: &mut Game) {
        const DARKENS: f32 = 1.25;
        const CLEARS: (f32, f32) = (1.67, 0.64);
        const OVER: f32 = 3.05;
        let soft = |k: f32| {
            let k = k.clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let field = g.field_shot(g.lo.w, 240, true);
        let mut t = 0.0;
        while t < OVER {
            if t < CLEARS.0 {
                g.lo.blit(&field, 0, 0);
                g.hi.clear(0);
                g.hi.fade(0xff000000, soft(t / DARKENS));
            } else {
                self.story.shade.1 = 1.0 - soft((t - CLEARS.0) / CLEARS.1);
                self.draw(g);
            }
            g.end_frame();
            t += g.dt;
        }
        self.story.shade.1 = 0.0;
    }
    /// The field gives way to the battle, then the foes come in from the left
    /// and the party from the right. Numbers from the original: MECHANICS.md,
    /// "How a fight begins".
    fn open(&mut self, g: &mut Game, bgm: i32, boss: bool, opens: i32) {
        for u in &mut self.units {
            u.away = true;
        }
        let ways: Vec<Option<come::Way>> = self.units.iter().map(|u| u.hero.is_none().then(|| come::Way::of(&g.d, u.monster, u.place))).collect();
        let world = g.d.is_world(g.s.at.map);
        // When the music starts and when a boss begins to show.
        let (name, starts, shows) = if boss {
            ("encount_bossec", 1.1333, 1.5667)
        } else if world {
            ("encount_screenscale", 0.8167, 9.0)
        } else {
            ("encount_dungeon", 0.7333, 9.0)
        };
        // (a script may ask for another: MECHANICS.md, "How a fight begins")
        let asked = g.d.s("encount_effect", opens, "asset_name").to_string();
        let film = match asked.as_str() {
            "encount_noeffect" => None,
            "encount_black" | "encount_edblack" => {
                self.open_black(g);
                None
            }
            "encount_dungeon" => g.fx.lock().unwrap().get(&asked),
            _ => g.fx.lock().unwrap().get(name),
        };
        let mut played = false;
        // How long a boss has already been showing.
        let mut risen = 0.0;
        if let Some(film) = film.filter(|_| g.f.map.is_some()) {
            // Out in the world the picture first draws back beyond the edges.
            let far = if world && !boss { 1.5 } else { 1.0 };
            // The world blinks white (case `opening-world`; same file in all games).
            let behind = if world && !boss { WHITE } else { 0xff000000 };
            let field = g.field_shot((g.lo.w as f32 * far) as i32, (240.0 * far) as i32, !world || boss);
            let mut s = fx::Show::opening(film, &field, g.frame as u32 * 31 + 5);
            let end = s.secs();
            while s.t < end - 0.001 {
                s.step(g.dt);
                if s.t >= starts && !played {
                    g.music_at(OTHER, bgm, 0.0, 0.0);
                    played = true;
                }
                let covered = s.cover() >= 1.0;
                self.back =
                    (s.told("back.size").unwrap_or(1.0).max(1.0), s.told("back.cover").unwrap_or(if covered { 0.0 } else { 1.0 }).clamp(0.0, 1.0), behind);
                // (some are seen as soon as the ground is)
                for (u, _) in self.units.iter_mut().zip(&ways).filter(|(_, w)| **w == Some(come::Way::There)) {
                    u.away = self.back.1 <= 0.0;
                }
                if s.t >= shows {
                    risen = s.t - shows;
                    for (u, way) in self.units.iter_mut().zip(&ways) {
                        if let Some(way) = way.filter(|w| w.grows()) {
                            u.away = false;
                            u.coming = Some((way, risen));
                        }
                    }
                }
                // (FFVI's tilted world shows nobody on it: case `opening-world`)
                self.veil = Some((s, world && !boss && !g.six_view()));
                self.draw(g);
                g.end_frame();
                let Some((back, _)) = self.veil.take() else { break };
                s = back;
            }
            self.back = (1.0, 1.0, 0);
        }
        if !played {
            g.music_at(OTHER, bgm, 0.0, 0.0);
        }
        let mut t = 0.0;
        // Foes that an effect of their own brings.
        let brought: Vec<(usize, i32)> =
            ways.iter().enumerate().filter_map(|(i, w)| if let Some(come::Way::Effect(e)) = w { Some((i, *e)) } else { None }).collect();
        for &(i, e) in &brought {
            self.play(g, i, e, None);
        }
        let home: Vec<(i32, i32)> = self.units.iter().map(|u| (u.x, u.y)).collect();
        // (FFVI: heroes with an entrance of their own make it, all at once, when
        // the others are in their places; nobody waits for the foes)
        let own: Vec<(usize, i32)> =
            if self.rules == Rules::Six { self.heroes().filter_map(|i| self.six_own_way(g, i).map(|e| (i, e))).collect() } else { vec![] };
        let mut entered = None;
        loop {
            let party = (t * 0.8 / 0.375_f32).min(1.0);
            if party >= 1.0 && entered.is_none() {
                entered = Some(t);
                for &(i, e) in &own {
                    self.play(g, i, e, None);
                }
            }
            // (none lasts two seconds)
            let mut busy = party < 1.0 || entered.is_some_and(|e| t < e + 4.0) && (self.plays_on(&own) || self.plays_on(&brought));
            for (i, (u, way)) in self.units.iter_mut().zip(&ways).enumerate() {
                if u.hero.is_some() {
                    if own.iter().any(|o| o.0 == i) {
                        continue;
                    }
                    // Those who have fallen lie where they are.
                    let from = 160.0 + u.w as f32 * 0.5 - 92.0 + 24.0;
                    u.shift = if u.up() { (1.0 - party) * from * u.way() } else { 0.0 };
                    // They walk in (FFVI) or run with one arm swinging, a
                    // picture for 0.1 or 0.19 s (anim logs of all six).
                    u.pose = match g.d.ways.battle {
                        _ if party >= 1.0 || !u.up() => "Default_00",
                        Rules::Six => Battle::six_walk(t),
                        _ if (t / 0.19) as i32 % 2 == 0 => "RightAttack_01",
                        _ => "Default_00",
                    };
                } else if *way == Some(come::Way::Unseen) {
                    u.fade = 0.0;
                    u.away = busy;
                    continue;
                } else if let Some(way) = *way {
                    let s = if way.grows() { risen + t } else { t };
                    u.coming = (s < way.secs()).then_some((way, s));
                    busy |= u.coming.is_some();
                    // (from the side, the foes are the ones in the middle)
                    u.shift = if self.opening == six_places::SIDE { 0.0 } else { -way.away(s).0 * u.way() };
                }
                u.away = false;
            }
            self.arrived(&brought, &home, !busy);
            if entered.is_some() {
                self.arrived(&own, &home, !busy);
            }
            self.draw(g);
            g.end_frame();
            if !busy {
                break;
            }
            t += g.dt;
        }
    }
}
