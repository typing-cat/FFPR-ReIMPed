//! Commands that choose which line comes next, and the variables they ask.
use super::*;

impl Game {
    pub(super) fn branch(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let v = match op.s[0].as_str() {
            "MessageSelection" => run.answer,
            "MapLocalVariable" => self.f.vars[(i[0] & 31) as usize],
            "AreaLocalVariable" => self.f.area_vars[(i[0] & 31) as usize],
            "ScriptLocalVariable" => run.local[(i[0] & 31) as usize],
            "ScenarioVariable" => self.s.svars.get(i[0] as usize).copied().unwrap_or(0),
            c => i32::from(self.s.flag(category(c), i[0])),
        };
        let w = match op.s[2].as_str() {
            "imm" | "" => i[1],
            "MapLocalVariable" => self.f.vars[(i[1] & 31) as usize],
            "AreaLocalVariable" => self.f.area_vars[(i[1] & 31) as usize],
            "ScriptLocalVariable" => run.local[(i[1] & 31) as usize],
            "ScenarioVariable" => self.s.svars.get(i[1] as usize).copied().unwrap_or(0),
            c => i32::from(self.s.flag(category(c), i[1])),
        };
        let yes = match op.s[1].as_str() {
            "≠" | "!=" => v != w,
            "＞" | ">" => v > w,
            "＜" | "<" => v < w,
            "≧" | ">=" => v >= w,
            "≦" | "<=" => v <= w,
            _ => v == w,
        };
        if yes {
            run.pc = i[2] as usize;
        }
    }
    /// Sets a variable, adds to it or takes from it: a number or
    /// what another variable holds.
    pub(super) fn calc(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let w = match op.s[2].as_str() {
            "MapLocalVariable" => self.f.vars[(i[1] & 31) as usize],
            "AreaLocalVariable" => self.f.area_vars[(i[1] & 31) as usize],
            "ScriptLocalVariable" => run.local[(i[1] & 31) as usize],
            "ScenarioVariable" => self.s.svars.get(i[1] as usize).copied().unwrap_or(0),
            _ => i[1],
        };
        let to = match op.s[0].as_str() {
            "MapLocalVariable" => &mut self.f.vars[(i[0] & 31) as usize],
            "AreaLocalVariable" => &mut self.f.area_vars[(i[0] & 31) as usize],
            "ScenarioVariable" => {
                let k = (i[0] & 255) as usize;
                if self.s.svars.len() <= k {
                    self.s.svars.resize(k + 1, 0);
                }
                &mut self.s.svars[k]
            }
            _ => &mut run.local[(i[0] & 31) as usize],
        };
        match op.s[1].as_str() {
            "＋" => *to += w,
            "－" => *to -= w,
            _ => *to = w,
        }
    }
    /// A number from 0 up to (not including) the second value.
    pub(super) fn random_value(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let v = self.rng.range(0, (i[1] - 1).max(0));
        match op.s[0].as_str() {
            "MapLocalVariable" => self.f.vars[(i[0] & 31) as usize] = v,
            "AreaLocalVariable" => self.f.area_vars[(i[0] & 31) as usize] = v,
            _ => run.local[(i[0] & 31) as usize] = v,
        }
    }
    /// Jump by the way the leader faces: up, right, down, left.
    pub(super) fn branch_by_facing(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let d = self.f.men.first().map_or(2, |e| e.dir as usize & 3);
        run.pc = i[d] as usize;
    }
    /// Jump when a certain person leads the party.
    pub(super) fn branch_by_leader(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        if self.s.party.first().is_some_and(|c| c.cid == i[0]) {
            run.pc = i[1] as usize;
        }
    }
    /// Jump when a certain person is (1) or isn't (0) in the party.
    pub(super) fn branch_by_character(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        // 1: jump if they are not there; the third number asks for
        // anyone recruited, not just the party on the map
        // (External.Branch.BranchByCharacter).
        let here = self.s.party.iter().chain(self.s.reserve.iter().filter(|c| i[2] == 1 && !self.s.away.contains(&c.cid))).any(|c| c.cid == i[0]);
        if here != (i[1] == 1) {
            run.pc = i[3] as usize;
        }
    }
    pub(super) fn branch_by_number(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let n = self.s.party.len() as i32;
        let yes = match op.s[0].as_str() {
            "≠" | "!=" => n != i[1],
            "＞" | ">" => n > i[1],
            "＜" | "<" => n < i[1],
            "≧" | ">=" => n >= i[1],
            "≦" | "<=" => n <= i[1],
            _ => n == i[1],
        };
        if yes {
            run.pc = i[2] as usize;
        }
    }
    pub(super) fn branch_by_presence(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let on = self.f.ent(i[0]).is_some_and(|e| e.alpha_to > 0.0);
        if on == (i[1] == 1) {
            run.pc = i[2] as usize;
        }
    }
    pub(super) fn change_script(&mut self, op: &Op) -> Option<End> {
        let i = &op.i;
        // Plays another script; 1: and comes back.
        if let Some(c) = Code::load(self, &op.s[0], self.s.at.map) {
            match self.run_code(Rc::new(c)) {
                End::Done => {}
                e => return Some(e),
            }
        }
        // 0: in place of this one.
        if i[0] == 0 {
            return Some(End::Done);
        }
        None
    }
}
