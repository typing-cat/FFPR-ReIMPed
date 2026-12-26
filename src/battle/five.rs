//! FFV's own commands.
use super::*;

impl Battle {
    /// FFV: the job's commands and the abilities set in its free places
    /// (jobs.rs); magic commands are greyed when no spell they cover is
    /// known, Steal-like ones never.
    pub(super) fn five_commands(&self, g: &Game, k: usize) -> Vec<(i32, String, bool)> {
        let c = &g.s.party[k];
        let me = &self.units[self.hero_at(k)];
        let mut out = Vec::new();
        for id in c.five_commands(&g.d) {
            let name = crate::data::strip(g.d.msg(g.d.s("command", id, "mes_id_name")));
            let group = g.d.i("command", id, "ability_group_id");
            let usable = if group > 0 {
                !self.five_spells(g, k, id).is_empty() && (group == 6 || !me.has(SILENCE()))
            } else {
                match id {
                    18 => !self.throwables(g).is_empty(),
                    20 => g.s.gil > 0,
                    44 => self.last_hero.is_some(),
                    31 => g.s.caught > 0,
                    _ => true,
                }
            };
            out.push((id, name, usable));
        }
        out
    }
    /// FFV: the spells a magic command covers that the party knows: those
    /// of its groups' types (`ability_group`) up to its level.
    fn five_spells(&self, g: &Game, k: usize, cmd: i32) -> Vec<i32> {
        let d = &g.d;
        let lv = d.i("command", cmd, "command_lv");
        let groups = crate::jobs::command_groups(d, cmd);
        let mut v: Vec<i32> = g.s.party[k].known.iter().copied().filter(|&a| groups.contains(&d.i("ability", a, "ability_group_id")) && (lv == 0 || d.i("ability", a, "ability_lv") <= lv)).collect();
        v.sort_by_key(|&a| (d.i("ability", a, "ability_lv"), d.i("ability", a, "sort_id")));
        v.dedup();
        v
    }
    /// What a chosen FFV command asks for next.
    pub(super) fn five_order(&mut self, g: &mut Game, k: usize, id: i32) -> Option<Act> {
        let me = self.hero_at(k);
        let group = g.d.i("command", id, "ability_group_id");
        match id {
            1 => self.pick_blow(g).map(Act::Attack),
            2 | 7 => Some(Act::Defend),
            3 => self.pick_item(g, k),
            // Row: as FFVI's (half harm from the back).
            5 => {
                self.six_row(g, me);
                Some(Act::Nothing)
            }
            12 | 13 => self.pick_target(g, 3, None).map(|t| Act::Steal { target: t, mug: id == 13 }),
            30 => self.pick_target(g, 3, None).map(Act::Catch),
            31 if g.s.caught > 0 => self.pick_target(g, 3, None).map(Act::Release),
            31 => None,
            14 => self.pick_target(g, 3, None).map(Act::Jump),
            18 => {
                let list = self.throwables(g);
                let c = self.pick_from_bag(g, &list)?;
                self.pick_target(g, 3, None).map(|t| Act::Throw { content: c, target: t })
            }
            // Mimic: the last order any hero gave.
            44 => self.last_hero,
            // Dualcast (Red Magic's and the others'): two spells in a turn.
            77 | 94..=99 => {
                let list = self.five_spells(g, k, id);
                let first = self.pick_list(g, k, Some((list.clone(), true)))?;
                let second = self.pick_list(g, k, Some((list, true)))?;
                self.twin.retain(|t| t.0 != me);
                self.twin.push((me, me, second));
                Some(first)
            }
            // White, Black, Time, Summon, Red and Blue Magic, Spellblade
            // (MP); Sing (free).
            _ if group > 0 => {
                let list = self.five_spells(g, k, id);
                let costs = g.d.i("command", id, "consume_type") == 1;
                self.pick_list(g, k, Some((list, costs)))
            }
            // The rest use the command's own ability (Kick, Focus, Chakra,
            // Scram, Smoke, Image, Gil Toss, Animals, Aim, Rapid Fire,
            // Check, Scan, Calm, Gaia, Flirt, Dance, Mix's simple form …).
            _ => {
                let ab = g.d.i("command", id, "ability_id");
                if ab <= 0 {
                    return None;
                }
                let t = if g.d.i("ability", ab, "battle_renge_id") == 5 { me } else { self.pick_ability(g, ab, me)? };
                Some(Act::Cast { ab, target: t, level: CMD_CAST })
            }
        }
    }
    /// FFV's Learn: a monster's Blue Magic (spell group 9) that reaches
    /// a hero with Learn (the Blue Mage's own, or set) and who can still
    /// act is learnt by the whole party, "Learned (MAGC_N)!"
    /// (MSG_SYSTEM_057).
    pub(super) fn blue_learn(&mut self, g: &mut Game, ab: i32, target: usize) {
        if g.d.i("ability", ab, "ability_group_id") != 9 || g.s.magic.contains(&ab) {
            return;
        }
        let wide_hit = g.d.i("ability", ab, "battle_renge_id");
        let reached: Vec<usize> = if matches!(wide_hit, 4 | 6 | 8) { self.heroes().collect() } else { vec![target] };
        let learner = reached.into_iter().find(|&k| self.units[k].up() && self.units[k].hero.is_some_and(|h| g.s.party[h].has_support(&g.d, crate::jobs::sup::LEARN)));
        if learner.is_some() {
            g.s.learn_magic(ab);
            let name = g.d.plain_name(g.d.content_of_ability(ab));
            self.banner = g.d.msg("MSG_SYSTEM_057").replace("(MAGC_N)", &name);
            self.wait(g, 1.2);
            self.banner.clear();
        }
    }
}
