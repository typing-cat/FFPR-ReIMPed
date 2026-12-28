//! The party makes room for what it calls (`SummonActFunction`): it goes white
//! within a second, is gone while the summoned one acts, and comes back.
use super::*;

/// How long either way takes.
const SECS: f32 = 1.0;
/// What kind of move summons are (`ability.type_id`).
const SUMMON: i32 = 9;

/// How white the party is, and whether it is out of sight.
#[derive(Default)]
pub(super) struct Room {
    pub(super) white: f32,
    pub(super) away: bool,
}

impl Battle {
    /// Whether the party goes for this move of one of its own: not for those
    /// that act on it (`summon_chara_view`).
    pub(super) fn makes_room(&self, g: &Game, ab: i32) -> bool {
        // (V has no such list; whether its party goes isn't read)
        let Some(l) = g.d.misc["summon_chara_view"].as_array() else { return false };
        let stays = l.iter().any(|v| v["ability_id"].as_str().and_then(|s| s.parse().ok()) == Some(ab));
        g.d.i("ability", ab, "type_id") == SUMMON && !stays
    }
    pub(super) fn make_room(&mut self, g: &mut Game, gone: bool) {
        if g.hush || self.room.away == gone {
            return;
        }
        self.room.away = false;
        let mut t = 0.0;
        while t < SECS {
            self.room.white = if gone { t / SECS } else { 1.0 - t / SECS };
            self.pause(g, 0.001);
            t += g.dt * self.speed / 1.5;
        }
        self.room = Room { white: 0.0, away: gone };
    }
}
