//! People, things and vehicles on a map: which picture shows now, and how.
use super::*;

impl Game {
    pub(super) fn draw_ents(&self, lo: &mut gfx::Img, cx: i32, cy: i32, layer: u8) {
        let m = self.f.map.as_ref().unwrap();
        for (e, man, x, y) in self.placed(lo, cx, cy, layer) {
            let o = Opt { alpha: (e.alpha * 256.0) as u32, ..O };
            if man && e.id == LEADER && self.s.ride != 1 && (m.world || self.s.ride == 5) {
                self.draw_ride(lo, e, x, y);
                continue;
            }
            self.draw_ent(lo, e, x, y, o);
        }
        if layer == 2 && m.world {
            // The ship and the airship wait where they were left.
            for (ride, (sx, sy)) in self.s.waiting(m.id) {
                if self.s.ride != ride {
                    let mut e = Ent::blank(0);
                    (e.x, e.y, e.dir) = (sx as f32, sy as f32, 3);
                    let (w, h) = (m.w * 16, m.h * 16);
                    let x = (sx * 16 - cx + w / 2).rem_euclid(w) - w / 2;
                    let y = (sy * 16 - cy + h / 2).rem_euclid(h) - h / 2;
                    self.draw_vehicle(lo, ride, &e, x as f32, y as f32, 0.0);
                }
            }
        }
    }
    /// The two halves of a chocobo with a rider: the bird, and what of it
    /// lies in front of the rider (FFVI's c01 and c02).
    pub(super) fn bird_sheets(&self, ride: i32) -> Option<(&Sheet, &Sheet)> {
        if self.d.i("transportation", ride, "type_id") != 9 {
            return None;
        }
        let asset = self.d.i("transportation", ride, "asset_id");
        let n = self.d.s("field_character_asset", asset, "asset_name").strip_suffix("_c00")?;
        Some((self.sheets.peek(&format!("{n}_c01"))?, self.sheets.peek(&format!("{n}_c02"))?))
    }
    pub(super) fn draw_ride(&self, lo: &mut gfx::Img, e: &Ent, x: f32, y: f32) {
        if self.s.ride == 5 && self.bird_sheets(self.s.mount).is_some() {
            return self.draw_ent(lo, e, x, y, O);
        }
        self.draw_vehicle(lo, self.s.ride, e, x, y, self.f.air);
    }
    pub(super) fn draw_vehicle(&self, lo: &mut gfx::Img, ride: i32, e: &Ent, x: f32, y: f32, air: f32) {
        let ride = self.transport(ride);
        let asset = self.d.i("transportation", ride, "asset_id");
        let name = self.d.s("field_character_asset", asset, "asset_name");
        let Some(s) = self.sheets.peek(name) else { return };
        let key = ["WalkB", "WalkR", "Default", "WalkL"][e.dir as usize & 3];
        let Some(a) = s.anims.get(key).or_else(|| s.anims.get("Default")) else { return };
        if air > 0.0 {
            if let Some(sh) = s.rects.get("Shadow_00") {
                lo.part(&s.img, (sh.0, sh.1, sh.2, sh.3), x as i32 + (16 - sh.2) / 2, y as i32 + 16 - sh.3, Opt { alpha: 140, ..O });
            } else {
                lo.fill(x as i32 + 2, y as i32 + 10, 12, 4, 0x60000000);
            }
        }
        draw_frame(lo, s, a.frame(self.time, -1), x, y - air * RISE, O);
    }
    /// What the map's colours are changed to now.
    pub(super) fn tone(&self) -> gfx::Tone {
        let brown = if self.f.sepia { 1.0 } else { self.f.looks[1].0 };
        gfx::Tone { brown: (brown.clamp(0.0, 1.0) * 255.0) as u32, wash: self.f.wash.seen().then_some(self.f.wash) }
    }
    pub(super) fn draw_ent(&self, lo: &mut gfx::Img, e: &Ent, x: f32, y: f32, o: Opt) {
        let o = if e.dark.0 > 0.0 { Opt { tint: (0xff000000, (e.dark.0 * 256.0) as u32), ..o } } else { o };
        match e.fx {
            "lasting" if e.shares() && !self.f.march => {
                return self.draw_filmed(lo, e, x + e.obj.off.0 + 8.0, y + e.obj.off.1 + 8.0);
            }
            "lasting" | "spark" => {
                let Some(show) = e.show.as_ref().filter(|_| e.alpha > 0.0) else { return };
                let mut scene = Scene::default();
                show.borrow().scene(0, &mut scene);
                let (dx, dy) = (x + e.obj.off.0 + 8.0 - fx::MIDDLE.0, y + e.obj.off.1 + 8.0 - fx::MIDDLE.1);
                let mut at = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for v in &mut scene.v {
                    v.x += dx;
                    v.y += dy;
                    v.c[3] *= e.alpha * (1.0 - e.dark.0);
                    at = [at[0].min(v.x), at[1].min(v.y), at[2].max(v.x), at[3].max(v.y)];
                }
                // Painted on a sheet of its own first, as parts of an effect can
                // wipe out others; only as large as it has to be. The original
                // films each map effect with a camera of its own onto a
                // 128x128 picture (ortho size 64), so nothing of it reaches
                // farther than 64 dots from its spot.
                let (cx, cy) = (x + e.obj.off.0 + 8.0, y + e.obj.off.1 + 8.0);
                let reach = e.film.as_ref().map_or(0.0, |f| f.reach);
                let reach = if reach > 0.0 { reach } else { FX_REACH };
                let at = [at[0].max(cx - reach), at[1].max(cy - reach), at[2].min(cx + reach), at[3].min(cy + reach)];
                let (x0, y0) = (at[0].max(0.0) as i32, at[1].max(0.0) as i32);
                let (x1, y1) = (at[2].min(lo.w as f32).ceil() as i32, at[3].min(lo.h as f32).ceil() as i32);
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                for v in &mut scene.v {
                    v.x -= x0 as f32;
                    v.y -= y0 as f32;
                }
                let mut spot = gfx::Img::new(x1 - x0, y1 - y0);
                let rows = |y: i32| ((y0 + y) * lo.w + x0) as usize..((y0 + y) * lo.w + x1) as usize;
                for (y, r) in spot.px.chunks_mut((x1 - x0) as usize).enumerate() {
                    r.copy_from_slice(&lo.px[rows(y as i32)]);
                }
                let bare = (self.tone().brown > 0 && e.obj.affected()).then(|| spot.px.clone());
                crate::fx::paint::paint(&scene, &mut spot, Some(&mut Vec::new()));
                // In brown memories flames burn brown too: what an effect
                // changes is toned. A wash leaves them as they are (FFII).
                if let Some(bare) = bare {
                    let tone = gfx::Tone { wash: None, ..self.tone() };
                    spot.px.iter_mut().zip(bare).filter(|(p, b)| **p != *b).for_each(|(p, b)| *p = gfx::shift(b, tone.of(b), tone.of(*p)));
                }
                for (y, r) in spot.px.chunks((x1 - x0) as usize).enumerate() {
                    let at = rows(y as i32);
                    lo.px[at].copy_from_slice(r);
                }
                return;
            }
            _ => {}
        }
        let Some(s) = &e.sheet else { return };
        let o = Opt { add: s.lights, tone: if e.obj.affected() { self.tone() } else { o.tone }, ..o };
        // In a hop the feet leave their shadow (the original's shadow_mo).
        let up = e.lift();
        if up.abs() >= 1.0 && (e.id < 0 || matches!(e.obj.kind(), 6 | 17)) {
            let (px, py) = (x.round() as i32, y.round() as i32);
            for (dx, w, dy) in [(5, 6, 14), (4, 8, 15)] {
                lo.fill(px + dx, py + dy, w, 1, 0x80000000);
            }
        }
        let y = y - up;
        // Placed out of the original's 320×180 view: our view is taller, so
        // what waits just below (or above) the original's edge would show.
        // Until first wholly in, such a figure is drawn as far out again as
        // our extra rows, coming in over the last tiles: it enters at our
        // edge as it enters at the original's (FFVI's riders below the cliff).
        if e.offstage {
            let y = offstage_y(y, lo.h);
            if y - 40.0 > lo.h as f32 || y + 16.0 < 0.0 {
                return;
            }
            self.draw_sheet(lo, e, s, x, y, o);
            return;
        }
        self.draw_sheet(lo, e, s, x, y, o);
    }
    /// The picture someone shows now.
    pub(super) fn frame_of<'a>(&self, e: &Ent, s: &'a Sheet) -> Option<&'a crate::world::map::Frame> {
        let key = if e.forced && s.anims.contains_key(&e.anim) { e.anim.as_str() } else { e.facing() };
        let a = s.anims.get(key).or_else(|| s.anims.get("Default")).or_else(|| s.any())?;
        let speed = if e.forced && e.cycle > 0.0 { a.cycle / e.cycle } else { 1.0 };
        let man = e.id < -1000;
        // Walkers change their picture with the step itself (anim logs of
        // the original): a stepping picture for the first half of each tile,
        // the standing one for the other half and while standing; FFVI
        // steps with the other foot on every second tile (its "-S"
        // animations), starting with that one. Who steps in place while
        // standing goes by the move type (`FactoryFieldNonPlayerController`):
        // 0 never, whatever `idling` says, 1 always, walkers as `idling` says.
        // Only people have such a controller: a story actor always stands.
        let stands = e.id < 0
            || matches!(e.obj.kind(), 6 | 17)
                && match e.obj.i("move_type") {
                    0 => true,
                    1 => e.led,
                    _ => e.led || e.obj.i("idling") == 0,
                };
        let stepper = !e.forced && (stands || e.mv.is_some());
        Some(match stepper.then(|| step_frame(s, key, e)).flatten() {
            Some(f) => f,
            None => {
                if stepper && !man && e.mv.is_none() {
                    // (no picture for that way: estimated, the usual one, still)
                    return a.frames.last();
                }
                let t = if man && e.mv.is_none() && !e.forced { 0.0 } else { e.t * speed };
                // Over and over: an animation that names a next one takes turns
                // with it (`SwitchNextAnimation`: FFVI's "WalkL" and "WalkL-S",
                // case `stands-or-steps`).
                let twin = s.anims.get(a.next.trim()).filter(|_| e.cue.is_none() && (!e.forced || e.repeat < 0));
                match twin.map(|b| (b, t % (a.cycle + b.cycle))) {
                    Some((b, t)) if t >= a.cycle => e.pick(b, t - a.cycle),
                    Some((_, t)) => e.pick(a, t),
                    None => e.pick(a, t),
                }
            }
        })
    }
    pub(super) fn draw_sheet(&self, lo: &mut gfx::Img, e: &Ent, s: &Sheet, x: f32, y: f32, o: Opt) {
        let man = e.id < -1000;
        let Some(f) = self.frame_of(e, s) else { return };
        self.watch_figure(e, s, f, (x, y), o.alpha);
        let ride = if man && self.s.ride == 5 {
            self.s.mount
        } else if man && self.s.armor > 0 {
            self.s.armor
        } else {
            e.ride
        };
        if let Some((bird, front)) = self.bird_sheets(ride) {
            // On a chocobo: the bird, the rider's upper part 13 dots up, then
            // the bird's front in the same picture (frame log of the guards in
            // Figaro Castle: FieldRideOnEntity, RideOnCharacterVisual,
            // OverlayVisual).  The rider keeps still, whatever the bird does.
            let saddled = man && self.saddled();
            let facing = if saddled { "WalkB" } else { WAYS[e.mounted()] };
            if !man {
                self.watch_mount(e, facing);
            }
            let k = if saddled {
                self.bird_key()
            } else if bird.anims.contains_key(facing) {
                facing
            } else {
                "Default"
            };
            let running = |s| run_frame(s, k, self.time).filter(|_| saddled);
            let Some(af) = running(bird).or_else(|| step_frame(bird, k, e)).or_else(|| rest_frame(bird, k)) else { return };
            draw_frame(lo, bird, af, x, y, o);
            self.trace_frame(e, "chocobo", af, x, y, o.alpha);
            let rf = rest_frame(s, facing).unwrap_or(f);
            let (rx, ry, w, h) = rf.rect;
            let px = (x + rf.ox).round() as i32 + (16 - w) / 2;
            let py = (y - rf.oy).round() as i32 + 16 - h - if saddled { 9 } else { 13 };
            lo.part(&s.img, (rx, ry, w, (h - 8).max(0)), px, py, Opt { flip: rf.flip != o.flip, alpha: (o.alpha as f32 * rf.alpha) as u32, ..o });
            self.trace_rect(e, "rider", rf, (px, py, w, h - 8), o.alpha, rf.flip);
            if let Some(ff) = running(front).or_else(|| step_frame(front, k, e)).or_else(|| rest_frame(front, k)) {
                draw_frame(lo, front, ff, x, y, o);
            }
            return;
        }
        let arm = (ride > 0 && self.d.i("transportation", ride, "type_id") == 12).then(|| self.ride_sheet(ride)).flatten();
        if let Some(arm) = arm {
            // In Magitek armor: the machine, then the rider 14 dots up with
            // the lowest 8 rows inside it (matched dot for dot against the
            // original at Narshe). The rider shows its back while the machine
            // walks away, a riding picture in step with it sideways, and its
            // standing picture facing down (anim logs of the original's
            // march: RideOnCharacterVisual WalkB_00, RideL_00/01).
            let way = e.mounted();
            let facing = WAYS[way];
            let k = if arm.anims.contains_key(facing) { facing } else { "Default" };
            self.watch_mount(e, facing);
            if let Some(af) = step_frame(arm, k, e) {
                draw_frame(lo, arm, af, x, y, o);
                self.trace_frame(e, "armor", af, x, y, o.alpha);
            }
            let side = matches!(way, 1 | 3);
            let rf = if e.forced && e.told_walk().is_none() {
                f
            } else if let Some(r) = s.anims.get(if way == 1 { "RideR" } else { "RideL" }).filter(|r| side && r.frames.len() >= 2) {
                let half = (e.walk_t / WALK_PICTURE) as i64;
                &r.frames[if (e.mv.is_some() || e.still < 0.05) && half % 2 == 0 { 0 } else { 1 }]
            } else {
                rest_frame(s, facing).unwrap_or(f)
            };
            // (the riding pictures all look left, also in "RideR": the
            // original mirrors them to the right)
            let turned = way == 1 && !rf.flip && rf.name.starts_with("RideL");
            let flip = rf.flip != (o.flip != turned);
            let (rx, ry, w, h) = rf.rect;
            let px = (x + rf.ox).round() as i32 + (16 - w) / 2;
            let py = (y - rf.oy).round() as i32 + 16 - h - 14;
            lo.part(&s.img, (rx, ry, w, (h - 8).max(0)), px, py, Opt { flip, alpha: (o.alpha as f32 * rf.alpha) as u32, ..o });
            self.trace_rect(e, "rider", rf, (px, py, w, h - 8), o.alpha, rf.flip != turned);
        } else if man && self.in_trees(e) {
            draw_frame_in_trees(lo, s, f, x, y, o);
            self.trace_frame(e, "body", f, x, y, o.alpha);
        } else {
            draw_frame(lo, s, f, x, y, o);
            self.trace_frame(e, "body", f, x, y, o.alpha);
        }
        if man && self.s.party.get((LEADER - e.id) as usize).is_some_and(|c| c.cond.contains(&STONE())) {
            draw_frame(lo, s, f, x, y, Opt { tint: (0xff808080, 200), ..o });
        }
    }
}

/// The walks' picture names, by direction.
pub(super) const WAYS: [&str; 4] = ["WalkB", "WalkR", "Default", "WalkL"];

/// The walking picture by the step: a stepping picture, then the standing
/// one (the animation's last), over and over while walking; the standing one
/// while standing. On every other step, starting with the first, FFVI's
/// sheets step with the other foot ("WalkB-S" beside "WalkB"); sheets
/// without those use the one animation throughout (anim logs: the march's
/// WalkB_01, 00, 02, 00 and the guards' WalkL_02, 01, 00, 01).
pub(super) fn step_frame<'a>(s: &'a Sheet, key: &str, e: &Ent) -> Option<&'a crate::world::map::Frame> {
    let a = s.anims.get(key)?;
    let walking = e.mv.is_some() || e.still < 0.05;
    // One long walk of many pictures (monsters) runs on from tile to tile by
    // the clock (case `scene-moves`).
    let twins = s.anims.contains_key(&format!("{key}-S"));
    if !twins && a.many() {
        return if walking { Some(a.frame(e.walk_t, -1)) } else { a.frames.last() };
    }
    // FFVI's sheets (the ones with "-S" animations) change picture every
    // 0.15 s of walking in scenes, whatever the pace (`Mv::keyed` has the
    // party's own steps; anim logs: the march's machines
    // 7.3 dots a picture at 0.33 s a tile, Biggs's and Wedge's 10 dots at
    // Narshe's gate, the guards' 9); the other games' every half tile.
    let half = if twins { (e.walk_t / WALK_PICTURE) as i64 } else { (e.dist * 2.0 + 0.001).floor() as i64 };
    let a = if (half / 2) % 2 == 0 { s.anims.get(&format!("{key}-S")).unwrap_or(a) } else { a };
    let rest = a.frames.last()?;
    if !walking || half % 2 == 1 {
        return Some(rest);
    }
    Some(a.frames.iter().find(|f| f.rect != rest.rect || f.flip != rest.flip).unwrap_or(&a.frames[0]))
}

/// Seconds each walking picture of FFVI shows (anim logs of the original).
pub(super) const WALK_PICTURE: f32 = 0.15;

/// The standing picture of a walking animation (its last).
pub(super) fn rest_frame<'a>(s: &'a Sheet, key: &str) -> Option<&'a crate::world::map::Frame> {
    s.anims.get(key).or_else(|| s.anims.get("Default"))?.frames.last()
}
/// A picture of something that moves by the clock, not by its steps.
pub(super) fn run_frame<'a>(s: &'a Sheet, key: &str, time: f32) -> Option<&'a crate::world::map::Frame> {
    s.anims.get(key).map(|a| a.frame(time, -1))
}
