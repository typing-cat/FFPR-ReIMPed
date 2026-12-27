//! FFVI's own commands, as they are asked for and carried out.
use super::*;

impl Battle {
    /// A hero's FFVI commands (`character_status.command_id1-6`), each with
    /// its name and whether it can be chosen.  `command.release_type` 3
    /// shows one only in a state (53: riding Magitek armour, 56: Trance),
    /// 5 hides one in the states named; in the armour only Magitek and
    /// Items are offered (the original, Narshe).
    pub(super) fn six_commands(&self, g: &Game, k: usize) -> Vec<(i32, String, bool)> {
        if g.d.ways.battle == Rules::Five {
            return self.five_commands(g, k);
        }
        let c = &g.s.party[k];
        let me = &self.units[self.hero_at(k)];
        let mut states: Vec<i32> = if self.mech.is_some() { vec![53] } else { vec![] };
        states.extend([TRANCE, TOWER].into_iter().filter(|&k| me.has(k)));
        let mut out = Vec::new();
        let mut own: Vec<i32> = (1..=6).map(|n| g.d.i("character_status", c.cid, &format!("command_id{n}"))).collect();
        // Once Terra has learnt it, Trance stands where Revert will.
        if let Some(at) = own.iter().position(|&k| k == 9).filter(|_| g.s.trance) {
            own.insert(at, 8);
        }
        for id in own {
            if id <= 0 {
                continue;
            }
            // Relics that change a command (function 61: Dragoon Boots make
            // Attack Jump, Brigand's Glove Steal Mug, Soul of Thamasa Magic
            // Dualcast …).
            let id = c.gear.iter().filter_map(|&gc| match g.d.kind(gc) {
                Kind::Armor(a) => g.d.functions(g.d.i("armor", a, "wear_function_group_id")).into_iter().find(|f| f[0] == 61 && f[1] == id).map(|f| f[2]),
                _ => None,
            }).next().unwrap_or(id);
            let (rt, v1, v2) = (g.d.i("command", id, "release_type"), g.d.i("command", id, "release_value1"), g.d.i("command", id, "release_value2"));
            let shown = match rt {
                3 => states.contains(&v1),
                5 => !states.contains(&v1) && !(v2 > 0 && states.contains(&v2)),
                _ => true,
            } && (self.mech.is_none() || matches!(id, 3 | 26));
            if !shown {
                continue;
            }
            let group = g.d.i("command", id, "ability_group_id");
            let usable = match id {
                1 | 2 | 5 | 10 | 11 | 19 | 26 | 27 | 29 => true,
                // (grey with nothing in the bag: do-rage, gau-commands)
                3 => !Self::things(g, k).is_empty(),
                23 => c.known.iter().any(|&a| g.d.i("ability", a, "type_id") == 625),
                // Leap: on the Veldt, and not by the last one there.
                24 => g.on_veldt() && g.s.party.len() > 1,
                7 | 31 => (c.known.iter().any(|&a| g.d.i("ability", a, "ability_group_id") == 1) || self.summon_of(g, k) > 0) && !me.has(SILENCE()),
                12 if !self.six_bushido(g, k) => false,
                12 | 15 | 17 | 22 => c.known.iter().any(|&a| g.d.i("ability", a, "ability_group_id") == group),
                13 => !self.throwables(g).is_empty(),
                14 => !self.tools(g).is_empty(),
                21 => g.s.gil > 0,
                25 => self.last_hero.is_some(),
                8 => g.s.trance_ap >= 8,
                16 => self.six_runes(g, k),
                9 | 18 | 20 | 28 | 30 => true,
                _ => false,
            };
            // In the Fanatics' Tower only magic (and items) will do.
            let usable = usable && (!me.has(TOWER) || matches!(id, 3 | 7 | 31)) && (!me.has(IMP) || matches!(id, 1 | 2 | 3 | 5 | 7 | 31));
            out.push((id, g.d.msg(g.d.s("command", id, "mes_id_name")).to_string(), usable));
        }
        // Maduin has no orders of his own and never fights in the story.
        if out.is_empty() {
            out.push((1, g.d.msg(g.d.s("command", 1, "mes_id_name")).to_string(), true));
        }
        out
    }
    /// What a chosen FFVI command asks for next.
    pub(super) fn six_order(&mut self, g: &mut Game, k: usize, id: i32) -> Option<Act> {
        if g.d.ways.battle == Rules::Five {
            return self.five_order(g, k, id);
        }
        let me = self.hero_at(k);
        match id {
            // Row: the hero steps to the other row at once; Defend guards.
            5 => {
                self.six_row(g, me);
                Some(Act::Nothing)
            }
            2 => Some(Act::Defend),
            1 => self.pick_blow(g).map(Act::Attack),
            3 => self.pick_item(g, k),
            10 | 11 => self.pick_target(g, 3, None).map(|t| Act::Steal { target: t, mug: id == 11 }),
            26 => self.pick_tek(g, k),
            7 => self.pick_mp_spell(g, k),
            // Dualcast: two spells, one after the other in the same turn.
            31 => {
                let first = self.pick_mp_spell(g, k)?;
                let second = self.pick_mp_spell(g, k)?;
                self.twin.retain(|t| t.0 != me);
                self.twin.push((me, me, second));
                Some(first)
            }
            // Possess: the hero and a monster (not a boss) are both gone.
            29 => self.pick_target(g, 3, None).map(|t| Act::Cast { ab: g.d.i("command", 29, "ability_id"), target: t, level: CMD_CAST }),
            // Control: a monster is won over (`six_control`) and makes one of its own moves (its `command_group`) at whom
            // the player points, right after.  Ours controls it for that one
            // move; the original keeps it until the hero is hurt.
            19 => {
                let t = self.pick_target(g, 3, None)?;
                let ty = g.d.i("monster", self.units[t].monster, "command_group_type");
                let cg = g.d.t("command_group");
                let moves: Vec<i32> = cg.ids.iter().filter(|&&r| cg.i(r, "group_type") == ty).map(|&r| g.d.i("command", cg.i(r, "command_id"), "ability_id")).filter(|&a| a > 0).collect();
                let won = !moves.is_empty() && self.six_control(g, k, t);
                if !won {
                    self.banner = g.d.sys(17).to_string();
                    self.pause(g, 0.8);
                    self.banner.clear();
                    return Some(Act::Nothing);
                }
                let names: Vec<String> = moves.iter().map(|&a| if a == 1 { g.d.msg(g.d.s("command", 1, "mes_id_name")).to_string() } else { g.d.ability_name(a) }).collect();
                let pick = self.pick_names(g, &names)?;
                let ab = moves[pick];
                let at = if ab == 1 { self.pick_blow(g)? } else { self.pick_ability(g, ab, me)? };
                let a = if ab == 1 { Act::Attack(at) } else { Act::Cast { ab, target: at, level: CMD_CAST } };
                self.twin.push((me, t, a));
                Some(Act::Nothing)
            }
            // Rage: Gau takes up a monster's ways, learned by Leap, and
            // fights alone with its moves (`rage_ability_random_group_id`)
            // to the end of the fight.
            23 => {
                let list: Vec<i32> = g.s.party[k].known.iter().filter(|&&a| g.d.i("ability", a, "type_id") == 625).map(|&a| g.d.i("ability", a, "data_a")).collect();
                let names: Vec<String> = list.iter().map(|&m| crate::data::strip(g.d.msg(g.d.s("monster", m, "mes_id_name")))).collect();
                let pick = self.pick_names(g, &names)?;
                Some(self.rage(g, me, list[pick]))
            }
            // Dance: Mog dances on by himself, each turn a step of the
            // dance chosen (ability_random_group 1-8 for dances 164-171).
            22 => {
                let list: Vec<i32> = g.s.party[k].known.iter().copied().filter(|&a| g.d.i("ability", a, "ability_group_id") == 6).collect();
                let names: Vec<String> = list.iter().map(|&a| g.d.ability_name(a)).collect();
                let pick = self.pick_names(g, &names)?;
                Some(self.dance(g, me, list[pick]))
            }
            13 => {
                let list = self.throwables(g);
                let c = self.pick_from_bag(g, &list)?;
                self.pick_target(g, 3, None).map(|t| Act::Throw { content: c, target: t })
            }
            14 => {
                let list = self.tools(g);
                let c = self.pick_from_bag(g, &list)?;
                let t = match g.d.kind(c) {
                    Kind::Item(v) => self.pick_for_item(g, v, me),
                    _ => self.pick_target(g, 3, None),
                };
                t.map(|t| Act::Tool { content: c, target: t })
            }
            18 => self.pick_target(g, 3, None).map(Act::Sketch),
            30 => self.pick_target(g, 3, None).map(Act::Jump),
            // Slot: three reels, each stopped with OK; three alike win.
            20 => {
                let ab = self.slot_reels(g)?;
                Some(self.at_whom(g, me, ab))
            }
            // Mimic (Gogo): the last order any hero gave, again.
            25 => self.last_hero.map(|a| if matches!(a, Act::Cast { ab: 6 | 7, .. }) { Act::Nothing } else { a }),
            // Gil Toss, Shock, Runic, Trance, Revert: the command's own
            // ability (`command.ability_id`).
            8 | 9 | 16 | 21 | 24 | 28 => {
                let ab = g.d.i("command", id, "ability_id");
                let t = if g.d.i("ability", ab, "battle_renge_id") == 5 { me } else { self.pick_ability(g, ab, me)? };
                Some(Act::Cast { ab, target: t, level: CMD_CAST })
            }
            // Pray: the command's own ability, on everyone.
            27 => {
                let ab = g.d.i("command", id, "ability_id");
                Some(Act::Cast { ab, target: me, level: CMD_CAST })
            }
            id => {
                let group = g.d.i("command", id, "ability_group_id");
                let costs = g.d.i("command", id, "consume_type") == 1;
                let list: Vec<i32> = g.s.party[k].known.iter().copied().filter(|&a| g.d.i("ability", a, "ability_group_id") == group).collect();
                if costs {
                    self.pick_list(g, k, Some((list, true)))
                } else {
                    self.pick_list(g, k, Some((list, false)))
                }
            }
        }
    }
}
