//! Commands for the people of a scene.
use super::*;

impl Game {
    pub(super) fn show_player(&mut self) {
        if let Some(e) = self.f.ent(LEADER) {
            (e.alpha, e.alpha_to) = (1.0, 1.0);
        }
    }
    /// Someone set walking a route of the map's: who, which, and
    /// 1 to go round it again and again.
    pub(super) fn assign_route(&mut self, op: &Op) {
        let i = &op.i;
        self.f.routes.retain(|r| r.0.pups.first().is_none_or(|p| p.who != i[0]));
        if let Some(e) = self.f.ent(i[0]) {
            (e.routed, e.home, e.push) = (true, None, 0.0);
            e.way.clear();
        }
        if let Some(c) = route_code(self, i[1]) {
            let pups = vec![Pup::new(i[0], 0)];
            self.f.routes.push((Job { code: Rc::new(c), pups, route: true }, i[2] == 1));
        }
    }
    pub(super) fn exec_puppets(&mut self, run: &mut Run, op: &Op) {
        let i = &op.i;
        let mut pups: Vec<Pup> = run.queue.drain(..).map(|(_, who, pc)| Pup::new(who, pc)).collect();
        let were: Vec<_> = pups.iter().map(|p| self.f.ent(p.who).filter(|e| e.alpha > 0.0).map(|e| (e.x, e.y))).collect();
        // Story actors (-N: character asset N) are made when first used.
        for p in &pups {
            if (-99..=-1).contains(&p.who) && self.f.ent(p.who).is_none() {
                self.spawn_actor(p.who);
            }
            // Whoever gets a part is there from its first line on, hidden
            // before or not (`PuppetCore.Ready`, all six games).
            appear(self, p.who);
        }
        // (a part that runs beside the script keeps its time)
        if i[0] == 0 {
            puppets::from_outside(self, &run.code, &mut pups, &were);
        }
        let mut job = Job { code: run.code.clone(), pups, route: false };
        if i[0] != 0 {
            self.f.jobs.push(job);
        } else {
            let mut first = true;
            while job.step(self) {
                first = false;
                self.field_frame();
                self.end_frame();
            }
            let _ = first;
        }
    }
    pub(super) fn finish_puppets(&mut self) {
        while !self.f.jobs.is_empty() && !self.skipping {
            self.field_frame();
            self.end_frame();
        }
    }
    pub(super) fn hide_player(&mut self) {
        if let Some(e) = self.f.ent(LEADER) {
            (e.alpha, e.alpha_to) = (0.0, 0.0);
        }
    }
    /// `HideMob` turns everyone and everything black but up to five who are named (0 names
    /// nobody, -1001 and -1010 the leader); `RestoreMob` brings them back.
    pub(super) fn hide_others(&mut self, op: &Op) {
        let to = if op.name == "HideMob" { 1.0 } else { 0.0 };
        let pace = 1.0 / op.r[0].max(0.001);
        let named: Vec<i32> =
            op.i[..5].iter().map(|&n| if n == -1010 { LEADER } else { self.f.actors.iter().find(|a| a.0 == n).map_or(n, |a| LEADER - a.1 as i32) }).collect();
        // (fires and other things that move too: `Entity.HideMob` leaves out
        // nothing but still tiles; case `scene-wake`)
        for e in self.f.ents.iter_mut().chain(&mut self.f.men).filter(|e| e.id == 0 || to == 0.0 || !named.contains(&e.id)) {
            (e.dark.1, e.dark.2) = (to, pace);
        }
    }
}
