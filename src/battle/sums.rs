//! What a blow or a spell does in numbers (MECHANICS.md, "Battle").
use super::*;

#[derive(Default)]
pub struct Hit {
    pub dmg: i32,
    pub hits: i32,
    pub crit: bool,
    pub added: bool,
    /// MP the blow takes from who strikes.
    pub mp: i32,
    /// What dice show.
    pub pips: Vec<i32>,
    /// It struck with fire (FFVI).
    pub fire: bool,
}

/// How many times a fighter swings for a number of blows.
pub fn swing_count(hits: i32) -> usize {
    SWING_STEPS.iter().position(|&s| hits <= s).unwrap_or(SWING_STEPS.len()) + 1
}

/// One whole physical attack.
pub fn physical(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit) -> Hit {
    if d.ways.battle == Rules::Six {
        return six_physical(d, rng, a, t);
    }
    if d.ways.battle == Rules::Five {
        return five_physical(d, rng, a, t);
    }
    let mut hit = 205;
    let mut eva = t.evasion(d);
    let mut atk = a.attack(d);
    if a.has(DARK()) {
        hit -= 40;
        eva += 40;
    }
    if t.has(DARK()) {
        hit += 40;
        eva -= 40;
    }
    if a.hit_weak.iter().any(|e| t.weak.contains(e)) || a.hit_species.iter().any(|s| t.species.contains(s)) {
        hit += 40;
        atk += 4;
    }
    if t.has(SLEEP()) || t.has(PARALYSIS()) {
        atk = atk * 5 / 4;
    } else {
        hit += a.accuracy(d) - eva.max(0);
    }
    let hit = hit.clamp(1, 255);
    let crit_at = a.st.crit.min(hit);
    let speed = a.bonus(d, 22);
    let mut hits = a.st.hits;
    if speed > 0 {
        hits *= 2;
    } else if speed < 0 {
        hits /= 2;
    }
    let hits = hits.max(1);
    let def = t.defence(d);
    let mut out = Hit::default();
    for _ in 0..hits {
        let r = rng.range(0, 200);
        if r > hit {
            continue;
        }
        let power = (atk + rng.range(0, atk)).min(255);
        let mut dmg = (power - def).max(1);
        if r <= crit_at {
            dmg += power;
            out.crit = true;
        }
        out.dmg += dmg;
        out.hits += 1;
        if out.hits == 1 && a.adds > 0 && !t.safe.contains(&a.adds) && !t.has(a.adds) {
            let base = if a.adds_el > 0 && t.wards(d).contains(&a.adds_el) { 0 } else { 100 };
            out.added = rng.range(0, 200) <= (base - t.st.meva).max(1);
        }
    }
    if t.defending && out.dmg > 0 {
        out.dmg = (out.dmg / 2).max(1);
    }
    out.dmg = out.dmg.min(9999);
    out
}

/// FFV's blow (the SNES formulas, docs/ff5/BATTLE.md): attack is the
/// weapon's plus up to an eighth more; heroes multiply (attack - defence)
/// by 2 + level × strength / 128 (knives add level × agility / 128),
/// monsters by their own multiplier (`monster.attack_count`).  A hit
/// lands when 0-99 falls under the weapon's hit rate less the target's
/// evasion; one blow in 32 is critical (double, defence ignored).
fn five_physical(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit) -> Hit {
    let mut out = Hit::default();
    let hero = a.hero.is_some();
    let (bp, rate) = if hero { (a.six.bp, a.six.hit) } else { (a.st.atk, a.st.acc.max(1)) };
    let eva = if t.hero.is_some() { t.six.eva } else { t.st.eva };
    let sure = t.has(SLEEP()) || t.has(PARALYSIS());
    let rate = if a.has(DARK()) { rate / 2 } else { rate };
    if !sure && rng.range(0, 99) >= (rate - eva).clamp(1, 100) {
        return out;
    }
    let lv = a.lv.max(1);
    let mut atk = bp + rng.range(0, (bp / 8).max(0));
    if a.six.bp2 > 0 {
        atk += a.six.bp2;
    }
    let crit = rng.range(0, 31) == 0;
    let def = if crit { 0 } else { t.defence(d) };
    let m = if hero { 2 + lv * a.six.vig / 128 } else { a.st.hits.max(1) };
    let mut dmg = (atk - def).max(0) * m;
    if a.six.grip {
        dmg *= 2;
    }
    if crit {
        dmg *= 2;
        out.crit = true;
    }
    if t.defending {
        dmg /= 2;
    }
    // Rows: a blow from the back row, or at someone in it, does half,
    // unless the weapon reaches (bows, spears' back_flag).
    if (a.six.back && !a.six.reach) || t.six.back {
        dmg /= 2;
    }
    out.dmg = dmg.clamp(1, 9999);
    out.hits = 1;
    if a.adds > 0 && !t.safe.contains(&a.adds) && !t.has(a.adds) {
        out.added = rng.range(0, 200) <= (100 - t.st.meva).max(1);
    }
    out
}

/// FFV's spell: (power + up to an eighth - magic defence) × (4 + level ×
/// magic / 256); double on a weakness, half when warded.
pub(super) fn five_magic(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit, ab: i32, power: i32, harm: bool) -> i32 {
    let m = 4 + a.lv.max(1) * a.six.mag.max(a.int) / 256;
    let p = power + rng.range(0, (power / 8).max(0));
    let mdef = if harm { t.six.mdef.max(0) } else { 0 };
    let mut dmg = (p - mdef).max(0) * m;
    if harm {
        let el = d.i("ability", ab, "attribute_id");
        if el > 0 && t.weak.contains(&el) {
            dmg *= 2;
        } else if el > 0 && t.wards(d).contains(&el) {
            dmg /= 2;
        }
    }
    dmg.clamp(1, 9999)
}

/// FFVI's spell: power times 4 and the caster's level times magic power
/// (half again for foes), a little chance, double on a weakness, half when
/// warded, then magic defence takes its share out of 255.
/// A move's number in its table. FFVI's items and machines act as moves too:
/// they come as their number below zero.
pub(super) fn move_i(d: &Data, ab: i32, col: &str) -> i32 {
    if ab < 0 {
        d.i("item", -ab, col)
    } else {
        d.i("ability", ab, col)
    }
}

pub(super) fn move_flags(d: &Data, ab: i32) -> Vec<i32> {
    if ab <= 0 {
        return vec![];
    }
    d.group("content_flag_group", d.i("ability", ab, "content_flag_group_id"), "content_flag_id")
}

/// Damage of an attack spell.
pub fn magic(d: &Data, rng: &mut crate::base::rng::Rng, a: &Unit, t: &Unit, ab: i32, power: i32) -> i32 {
    if d.ways.battle == Rules::Six {
        return six_magic(d, rng, a, t, ab, power, true, false);
    }
    if d.ways.battle == Rules::Five {
        return five_magic(d, rng, a, t, ab, power, true);
    }
    let mult = (if a.int < 50 { a.int / 10 } else { (a.int - 50) / 16 + 5 }).max(1);
    let el = d.i("ability", ab, "attribute_id");
    let warded = el > 0 && t.wards(d).contains(&el);
    let weak = el > 0 && t.weak.contains(&el);
    let mut dmg = mult * power + (a.luck + a.int) / 2 + rng.range(0, a.luck) / 2;
    let mut hit = 148 + d.i("ability", ab, "adding_hit_rate") - t.st.meva;
    if warded {
        hit = hit.min(d.i("ability", ab, "valid_hit_rate"));
    }
    if weak {
        hit += d.i("ability", ab, "weak_hit_rate");
    }
    if rng.range(0, 200) < hit {
        dmg += a.int / 5;
    }
    if warded {
        dmg /= 2;
    }
    if weak {
        dmg = dmg * 3 / 2;
    }
    if t.hero.is_some() {
        dmg -= if t.st.meva < 100 {
            dmg / 8
        } else if t.st.meva < 200 {
            dmg / 4
        } else {
            dmg / 2
        };
    }
    dmg.clamp(1, 9999)
}

pub fn heal_amount(rng: &mut crate::base::rng::Rng, int: i32, power: i32, rank: i32, luck: i32) -> i32 {
    if power >= 999 {
        return power;
    }
    ((int + power) * rank.max(1) + rng.range(0, luck) / 2 - 1).max(1)
}

/// Whether a spell's condition takes hold.
pub fn afflicts(d: &Data, rng: &mut crate::base::rng::Rng, t: &Unit, ab: i32, cond: i32) -> bool {
    if t.safe.contains(&cond) || (t.boss && cond == KO() && d.i("ability", ab, "invalid_boss") != 0) {
        return false;
    }
    if d.ways.battle == Rules::Six {
        return six_moves::hits(d, rng, t, ab);
    }
    let el = d.i("ability", ab, "attribute_id");
    let base = if el > 0 && t.wards(d).contains(&el) {
        0
    } else if el > 0 && t.weak.contains(&el) {
        188
    } else {
        148
    };
    let v = base + d.i("ability", ab, "adding_hit_rate") - t.st.meva;
    rng.range(0, 200) <= v
}

pub(super) fn helpful(d: &Data, ab: i32) -> bool {
    d.i("ability", ab, "battle_renge_id") != 3 && d.i("ability", ab, "battle_renge_id") != 4
}
