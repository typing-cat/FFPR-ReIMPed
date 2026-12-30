//! FFVI: Strago learns the Lores he watches (MECHANICS.md, Lore).
use super::*;

/// Strago's row of `character_status`.
const STRAGO: i32 = 8;
/// The kind of move a Lore is, whoever makes it.
const LORE: i32 = 504;
/// The states (`condition_type`) in which he doesn't take it in: fallen,
/// petrified, blind, asleep, stopped, a zombie, confused, berserk and the
/// like (`BattleActExectionSerial`'s own list).
const DULL: [i32; 9] = [5, 11, 9, 7, 17, 34, 12, 630, 410];

/// The Lore a move teaches who watches it, if it is one.
pub(super) fn teaches(d: &crate::data::Data, ab: i32) -> Option<i32> {
    if d.i("ability", ab, "type_id") != LORE {
        return None;
    }
    let row = |r: &&serde_json::Value| r["before_ability_id"].as_i64() == Some(ab as i64);
    Some(d.misc_rows("exchange_learning_ability").find(row).and_then(|r| r["after_ability_id"].as_i64()).map_or(ab, |v| v as i32))
}

impl Battle {
    /// Those of these Lores that Strago, once met, doesn't know yet.
    pub(super) fn new_lores(&self, g: &Game, lores: &[i32]) -> Vec<i32> {
        let Some(him) = g.s.party.iter().chain(&g.s.reserve).find(|c| c.cid == STRAGO) else { return Vec::new() };
        lores.iter().copied().filter(|l| !him.known.contains(l) && !self.lores.contains(l)).collect()
    }
    /// A move is made: a Lore he sees and doesn't know is kept for the end
    /// (`BattleActExectionSerial.CheckAndSetLearningAbility`). A monster's
    /// own version teaches the Lore `exchange_learning_ability` names.
    pub(super) fn six_watched(&mut self, g: &Game, ab: i32) {
        let Some(taught) = teaches(&g.d, ab) else { return };
        let Some(u) = self.units.iter().find(|u| u.hero.is_some_and(|h| g.s.party[h].cid == STRAGO)) else { return };
        if u.hidden || six_states::has_any(&g.d, u, &DULL) {
            return;
        }
        if !u.hero.is_some_and(|h| g.s.party[h].known.contains(&taught)) && !self.lores.contains(&taught) {
            self.lores.push(taught);
        }
    }
    /// The Lores of a fight that was won, even if he has fallen since (case
    /// `learn-fallen-strago`): where he stands in the party, and which.
    pub(super) fn lores_learnt(&mut self, g: &mut Game) -> Option<(usize, Vec<i32>)> {
        let h = g.s.party.iter().position(|c| c.cid == STRAGO)?;
        let new = std::mem::take(&mut self.lores);
        g.s.party[h].known.extend(&new);
        Some((h, new))
    }
}
