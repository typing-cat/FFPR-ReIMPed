//! FFVI's sliding map layers and its march on Narshe.
use super::*;
use crate::base::switches;

impl Game {
    /// FFVI's march on Narshe: the low camera, Narshe's skybox picture.
    pub(super) fn march(&mut self) {
        if !self.f.march {
            self.f.sky = crate::world::bird::Sky::backdrop(&self.d.root.join("map").join("sky"), "nalshe_op").map(Rc::new);
            (self.f.bird, self.f.march, self.f.tilt, self.f.tilt_to) = (true, true, 0.0, 0.0);
        }
    }
    /// FFVI's "layer scroll" calls.
    pub(super) fn slide_layers(&mut self, what: &str) {
        use crate::field::Leg;
        let set = |s: &mut Self, on: &[usize], at: Option<(f32, f32)>, v: Option<(f32, f32)>| {
            s.f.slide_plan.clear();
            for &n in on {
                s.f.slides[n].at = at.unwrap_or(s.f.slides[n].at);
                s.f.slides[n].v = v.unwrap_or(s.f.slides[n].v);
            }
        };
        let plan = |s: &mut Self, n: usize, first: (f32, f32), then: &[(f32, (f32, f32))]| {
            set(s, &[n], None, Some(first));
            s.f.slide_plan = then.iter().map(|&(t, v)| (t, n, v)).collect();
        };
        match what {
            "停車準備" => set(self, &[0, 1], Some((-400.0, 0.0)), None),
            "停車" => self.slide_legs(&[0, 1], &[Leg { from: (-450.0, 0.0), to: (224.0, 0.0), secs: 12.8, ease: 2 }], &[]),
            "停車中" => set(self, &[0, 1], Some((224.0, 0.0)), None),
            "発車" => {
                // How the first step gathers speed is estimated.
                let leg = |a: f32, b: f32, secs: f32, ease: u8| Leg { from: (a * 16.0, 0.0), to: (b * 16.0, 0.0), secs, ease };
                let legs = [
                    leg(14.0, 15.0, 2.56, 1),
                    leg(15.0, 20.0, 4.0, 0),
                    leg(20.0, 23.0, 1.6, 0),
                    leg(23.0, 26.0, 1.4, 0),
                    leg(26.0, 32.0, 1.4, 0),
                    leg(32.0, 38.0, 1.2, 0),
                ];
                let words = [(3.56, "E0214_03_372_a_06"), (4.61, ""), (7.61, "E0214_03_372_a_07"), (8.56, ""), (8.66, "E0214_03_372_a_08"), (9.71, "")];
                self.slide_legs(&[0, 1], &legs, &words);
                set(self, &[0, 1], None, Some((96.0, 0.0)));
            }
            "中断30450" => set(self, &[0, 1], Some((2000.0, 0.0)), Some((0.0, 0.0))),
            "中断30440_1" => set(self, &[0, 3], Some((-300.0, 0.0)), None),
            "切り離し" => {
                self.slide_legs(&[0, 3], &[Leg { from: (0.0, 0.0), to: (-170.0, 0.0), secs: 6.0, ease: 1 }], &[]);
                set(self, &[0, 3], Some((-320.0, 0.0)), None);
            }
            "砂漠" => set(self, &[0], None, Some((48.0, 0.0))),
            "砂漠停止" => set(self, &[0], None, Some((0.0, 0.0))),
            "フィガロ城" => set(self, &[0], None, Some((0.0, -32.0))),
            "EV" => set(self, &[0, 1, 2], None, Some((0.0, -48.0))),
            "バレンの滝１" => set(self, &[1, 2], None, Some((0.0, 25.0))),
            "バレンの滝２" => set(self, &[1, 2], None, Some((0.0, 60.0))),
            "バレンの滝停止" => set(self, &[1, 2], None, Some((0.0, 0.0))),
            "ブラックジャック１" => set(self, &[0], None, Some((8.0, 32.0))),
            "ブラックジャック２" => set(self, &[0], None, Some((8.0, 60.0))),
            "魔大陸出現" => plan(self, 0, (-16.0, -32.0), &[(1.9, (-2.0, 0.0)), (2.6, (0.0, -32.0))]),
            "モブリズの村崩落" => plan(self, 1, (0.0, 64.0), &[(0.8, (0.0, 2.0)), (1.05, (0.0, 16.0))]),
            "魔大陸脱出地割れ" => plan(self, 0, (-32.0, 0.0), &[(0.8, (-4.0, 0.0)), (1.2, (64.0, 0.0)), (1.6, (-8.0, 0.0))]),
            "魔大陸脱出レテ川" => plan(self, 2, (-32.0, 0.0), &[(0.35, (-10.0, 0.0))]),
            "魔大陸脱出コルツ山" => set(self, &[0], Some((0.0, -100.0)), Some((0.0, -28.0))),
            w if w.contains("初期化") => set(self, &[2], Some((0.0, -128.0)), None),
            w if w.contains("落とす") => self.slide_legs(&[2], &[Leg { from: (0.0, -128.0), to: (0.0, 0.0), secs: 0.35, ease: 0 }], &[]),
            w if w.contains("上げる") => self.slide_legs(&[2], &[Leg { from: (0.0, 0.0), to: (0.0, -128.0), secs: 1.4, ease: 0 }], &[]),
            _ => {}
        }
    }
    /// Moves layers step by step while the scene waits; words come up over it
    /// at their times ("" takes them away).
    fn slide_legs(&mut self, on: &[usize], legs: &[crate::field::Leg], words: &[(f32, &str)]) {
        self.f.slide_plan.clear();
        let mut words = words.iter().peekable();
        let mut gone = 0.0;
        for l in legs {
            let mut t = 0.0;
            loop {
                for &n in on {
                    self.f.slides[n].at = l.at(t);
                }
                while let Some((_, key)) = words.next_if(|w| w.0 <= gone + t) {
                    self.f.open_msg = (!key.is_empty()).then(|| {
                        let text = self.d.msg(key).to_string();
                        let page = self.pages(&text).into_iter().next().unwrap_or_default();
                        (self.d.speaker(key).map(|s| s.to_string()), page, false, 0.0)
                    });
                }
                if t >= l.secs {
                    break;
                }
                let step = 0.03f32.min(l.secs - t).max(0.001);
                self.wait(step);
                t += step.max(self.dt * 0.999);
            }
            gone += l.secs;
        }
    }
}

impl Game {
    pub(super) fn path_of_light(&mut self, run: &mut Run) {
        run.local[0] = self.light_caught() as i32;
        if switches::get().trace {
            let m = &self.f.men[0];
            println!(
                "[{}]     light {:?}, party {},{} facing {}: {}",
                self.frame,
                self.f.ents.iter().find(|e| e.id == 16).map(|e| (e.x, e.y)),
                m.x,
                m.y,
                m.dir,
                run.local[0]
            );
        }
    }
}

impl Game {
    pub(super) fn still_layers(&mut self) {
        self.f.slides = Default::default();
        self.f.slide_plan.clear();
        self.f.far_speed = (0.0, 0.0);
        self.f.far_shift = (0.0, 0.0);
    }
}
