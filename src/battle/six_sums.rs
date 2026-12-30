//! FFVI's own sums for blows and magic (MECHANICS.md, "FFVI's moves").
use super::*;

/// FFVI's blow, step by step from the original's code
/// (`CalcExecuteFF6.PhysicalExecution`; MECHANICS.md, "FFVI's blows").
pub(super) fn six_physical(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit) -> Hit {
    let mut out = Hit::default();
    let is = |u: &Unit, types: &[i32]| u.cond.iter().any(|c| types.contains(&d.i("condition", c.0, "condition_type")));
    let hero = a.hero.is_some();
    let two = a.six.bp2 > 0;
    let lv = a.lv.max(1);
    if six_states::no_blow_lands(d, t) {
        return out;
    }
    let sure = a.six.four || a.six.sure || is(t, &[7, 11, 17, 603]);
    // A plain attack is a blow at a time (`six_attack`).
    let hands = if hero && a.six.plain { a.six.hand..a.six.hand + 1 } else { 0..1 + two as usize };
    for hand in hands {
        let (bp, arm) = if hand == 0 { (a.six.bp, a.six.arm) } else { (a.six.bp2, a.six.arm2) };
        // To an imp every weapon but its own is worth 1, and that to others.
        let bp = if arm > 0 && !a.six.raw && a.has(IMP) != (arm == IMP_SPEAR) { 1 } else { bp };
        let bp = bp + a.six.own;
        let bp = if a.six.grip { bp * 2 } else { bp };
        let prog = if arm > 0 { d.s("weapon", arm, "process_prog") } else { "" };
        let reach = arm > 0 && d.i("weapon", arm, "back_flag") == 1;
        let dice = match prog {
            "DICE" => 2,
            "CHEAT_DICE" => 3,
            _ => 0,
        };
        if dice > 0 {
            // The pips multiplied; alike they count once more. They never
            // miss, and nothing but Berserk changes them.
            let pips: Vec<i32> = (0..dice).map(|_| rng.range(1, 6)).collect();
            let alike = if pips.iter().all(|p| *p == pips[0]) { pips[0] } else { 1 };
            let dmg = 2 * lv * pips.iter().product::<i32>() * alike;
            out.dmg += if is(a, &[410]) { dmg * 3 / 2 } else { dmg }.min(9999);
            out.hits += 1;
            out.pips = pips;
            continue;
        }
        let mut dmg = if hero { bp + (lv * lv * (bp + (a.six.vig * 2).min(255)) / 256 * 3 / 2) % 65536 } else { lv * lv * (bp * 4 + rng.range(56, 63)) / 256 };
        if a.six.back && !reach && !a.six.raw && !a.six.front && a.six.jump == 0 {
            dmg /= 2;
        }
        if a.six.four && a.six.plain {
            dmg /= 2;
        }
        if a.six.genji && two && a.six.plain {
            dmg = dmg * 3 / 4;
        }
        dmg = dmg * (100 + a.six.phys_up) / 100;
        if prog == "HAWK_EYE" && rng.range(0, 100) < 50 {
            dmg = if t.afloat(d) { dmg * 3 } else { dmg * 3 / 2 };
        }
        if a.six.jump > 0 {
            dmg = dmg * a.six.jump / 2;
        }
        // The Ultima Weapon goes by the HP, the Valiant Knife by those
        // lost; nothing guards against either.
        let (ultima, valiant) = (hero && arm == ULTIMA, hero && arm == VALIANT);
        if a.has(TRANCE) && !ultima {
            dmg *= 2;
        }
        if is(a, &[410]) && !ultima {
            // Berserk
            dmg = dmg * 3 / 2;
        }
        // Whether it hits.
        let mut rate = if arm > 0 { d.i("weapon", arm, "accuracy_rate") } else { a.six.hit }.max(1);
        if a.has(DARK()) {
            rate /= 2;
        }
        if is(t, &[12, 630, 34, 9, 602, 16]) {
            rate = rate * 5 / 4;
        }
        if is(t, &[407, 4, 10, 15]) {
            rate = rate * 3 / 4;
        }
        rate = rate.min(255);
        if !sure && rate < 255 && rng.range(0, 255) * 100 / 256 >= rate * 2 * (128 - t.six.eva).max(0) / 256 {
            continue;
        }
        dmg = dmg * rng.range(224, 255) / 256;
        if !a.six.raw && !a.six.pierce && !ultima && !valiant {
            if PROTECT.iter().any(|&k| t.has(k)) {
                // Protect
                dmg = dmg * 170 / 256;
            }
            dmg = dmg * (255 - if t.has(IMP) && t.hero.is_some() { t.six.imp_def } else { t.defence(d) }.clamp(0, 255)) / 256 + 1;
            if t.six.back && !reach {
                dmg /= 2;
            }
            if t.defending {
                dmg /= 2;
            }
            if hero && t.hero.is_some() {
                dmg /= 2;
            }
        }
        let el = if arm > 0 { d.i("weapon", arm, "attribute_id") } else { a.six.element };
        // (a hero's technique has the weapon's element too, for this alone)
        out.fire |= el == six_states::FIRE || a.six.odds_of > 0 && d.i("weapon", a.six.odds_of, "attribute_id") == six_states::FIRE;
        let sp = if arm > 0 && t.hero.is_none() { d.i("weapon", arm, "effective_species") } else { 0 };
        let mut sign = 1;
        if el > 0 && t.absorb.contains(&el) {
            sign = -1;
        } else if el > 0 && t.null.contains(&el) {
            dmg = 0;
        } else if el > 0 && t.wards(d).contains(&el) && !t.weak.contains(&el) {
            dmg /= 2;
        } else if el > 0 && t.weak.contains(&el) || sp > 0 && t.species.contains(&sp) {
            dmg *= 2;
        }
        if arm == HEALING_ROD && a.six.plain {
            sign = -1;
        }
        if ultima {
            let f = ((a.hp / 256 + 1) as f32 * lv as f32 / (a.mhp / 256 + 1) as f32) % 256.0;
            let low = ((dmg % 256) as f32 * f) as i32;
            let high = ((dmg / 256) as f32 * f) as i32 + low / 256;
            dmg = (low % 256 + high * 256) / 64 + 1;
        }
        // Some blades strike hard as long as there is MP for it.
        let cost = if hero && a.six.plain && !a.six.four && MP_BLADES.contains(&arm) { rng.range(10, 20) } else { 0 };
        let deep = cost > 0 && a.six.mp >= out.mp + cost;
        if deep {
            out.mp += cost;
        }
        let odds = if hero {
            if arm.max(a.six.odds_of) > 0 {
                d.i("weapon", arm.max(a.six.odds_of), "critical_rate")
            } else {
                3
            }
        } else {
            d.i("monster", a.monster, "critical_rate")
        };
        if deep || a.six.hard || !a.six.four && rng.range(0, 99) < odds {
            dmg *= 2;
            out.crit = true;
        }
        if valiant {
            dmg += (a.mhp - a.hp).max(0) * 6 / 5;
        }
        dmg = dmg.min(9999);
        out.dmg += sign * dmg;
        out.hits += 1;
    }
    if out.hits > 0 && out.dmg >= 0 {
        out.dmg = out.dmg.clamp(i32::from(!t.has(STONE())), 9999);
    }
    out.dmg = out.dmg.max(-9999);
    if out.hits > 0 && a.adds > 0 && !t.safe.contains(&a.adds) && !t.has(a.adds) {
        out.added = rng.range(0, 200) <= (100 - t.st.meva).max(1);
    }
    out
}

/// The weapons that take 10 to 20 MP for a sure critical hit
/// (`CalcExecuteCorrection.IsUseMpCriticalOccurrence`): Rune Blade, Organyx,
/// Lightbringer, Ragnarok, Punisher, for who can use magic. And the rod that heals whom it strikes.
const MP_BLADES: [i32; 5] = [14, 25, 28, 29, 61];
const HEALING_ROD: i32 = 53;
pub(super) const ULTIMA: i32 = 30;
const VALIANT: i32 = 11;
pub(super) const BLOOD_SWORD: i32 = 20;

pub(super) fn six_magic(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit, ab: i32, power: i32, harm: bool, many: bool) -> i32 {
    // Read from the original's code: `CalcExecuteFF6.MagicExecution`, step by
    // step. Takedown (function 78) goes by the vigor in place of the magic.
    let flags = move_flags(d, ab);
    let machine = ab < 0 && d.i("item", -ab, "machine_flag") != 0;
    // Stone: eight times the power between equals (`GetMagicStatus`).
    let power = if ab > 0 && d.s("ability", ab, "process_prog") == "STONE" && a.lv == t.lv { power * 8 } else { power };
    let by_vigor = d.functions(move_i(d, ab, "battle_function_group_id")).iter().any(|f| f[0] == 78);
    let stat = if by_vigor { a.six.vig } else { a.six.mag };
    let grown = a.lv.max(1) * stat * power * if a.hero.is_some() { 2 } else { 3 } / 64;
    let mut dmg = (power * 4 + grown).min(0xffff);
    dmg = dmg * (100 + a.six.mag_up) / 100;
    if a.has(TRANCE) {
        dmg *= 2;
    }
    dmg = dmg * rng.range(224, 255) / 256 + 1;
    if harm && !flags.contains(&PIERCES) {
        dmg = dmg * (255 - t.six.mdef.clamp(0, 255)) / 256 + 1;
        if SHELL.iter().any(|&k| t.has(k)) {
            // Shell
            dmg = dmg * 170 / 256 + 1;
        }
    }
    if harm && a.hero.is_some() && t.hero.is_some() {
        dmg /= 2;
    }
    if t.has(TRANCE) {
        dmg /= 2;
    }
    if harm {
        let el = move_i(d, ab, "attribute_id");
        if el > 0 && t.weak.contains(&el) {
            dmg *= 2;
        } else if el > 0 && t.wards(d).contains(&el) {
            dmg /= 2;
        }
    }
    dmg = dmg.min(0xffff);
    if many && !machine && !flags.contains(&UNDIVIDED) {
        dmg /= 2;
    }
    dmg.clamp(1, 9999)
}

/// FFVI: Terra in her other shape (condition type 621, `TranceConditions`).
pub(super) const TRANCE: i32 = 56;

/// Laid on Terra by a scene (type 684, Phunbaba): Trance that doesn't end.
pub(super) const TRANCE_LASTING: i32 = 108;
pub(super) const IMP: i32 = 13;

/// What imps wear and wield well, and nobody else (`ParameterProvider`):
/// the Impartisan; Tortoise Shield, Saucer, Reed Cloak.
pub(crate) const IMP_SPEAR: i32 = 38;
pub(crate) const IMP_ARMOR: [i32; 3] = [16, 46, 71];

/// Attack, defences and evasion: the member's own and what the gear adds
/// (`PlayerCharacterParameter.GetArmConfirmedAttack`, `ConfirmedDefense`).
pub(super) fn gear(d: &Data, c: &Char, u: &mut Unit) {
    let [vig, agi, _, mag] = c.six_worn(d);
    u.agi = agi;
    let mut six = Six {
        vig,
        mag,
        eva: c.eva,
        own: d.i("character_status", c.cid, "attack"),
        hit: 100,
        mdef: d.i("character_status", c.cid, "ability_defense"),
        ..Six::default()
    };
    let mut def = d.i("character_status", c.cid, "defense");
    six.imp_def = def;
    let mut meva = d.i("character_status", c.cid, "magic_evasion_rate") + c.six_ward(d);
    let mut weapons = 0;
    for g in c.gear {
        match d.kind(g) {
            Kind::Weapon(w) => {
                six.eva += d.i("weapon", w, "evasion_rate");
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
                meva += d.i("armor", a, "ability_evasion_rate");
            }
            _ => {}
        }
    }
    // Both hands empty: 10 more (`ParameterProvider.GetOffensivePower`).
    if c.gear[..2].iter().all(|&g| !matches!(d.kind(g), Kind::Weapon(_) | Kind::Armor(_))) {
        six.own += if u.has(IMP) { 1 } else { 10 };
    }
    (u.st.def, u.st.meva) = (def.min(255), meva);
    // Relics (rules::relic; MECHANICS.md, Relics).
    use crate::rules::relic::*;
    let earrings = c.wears(d, EARRING) as i32;
    six.mag_up = earrings * 25 + c.wears(d, HEROS_RING) as i32 * 25;
    six.phys_up = i32::from(c.wears(d, GIGAS_GLOVE) + c.wears(d, HEROS_RING) > 0) * 25;
    six.genji = c.relic_fn(d, GENJI_GLOVE);
    six.four = c.relic_fn(d, MASTERS_SCROLL);
    six.grip = weapons == 1 && c.six_grips(d);
    six.sure = c.wears(d, SNIPER_EYE) > 0;
    six.back = c.back;
    u.six = six;
    // Umaro's own mind (59).
    for k in d.cond_group(d.i("character_status", c.cid, "initial_condition_group")) {
        if matches!(k, OWN_WAY | DOG) && !u.has(k) {
            u.cond.push((k, 0));
        }
    }
    if u.has(TRANCE_LASTING) && !u.has(TRANCE) {
        u.cond.push((TRANCE, 0));
    }
}
