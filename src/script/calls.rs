//! SysCalls: special requests of the scripts, by their original (Japanese) names.
use super::*;

impl Game {
    /// One of the scripts' own calls, made from elsewhere.
    pub fn call(&mut self, name: &str) {
        let _ = self.sys_call(name);
    }
    /// Special requests of the scripts, by their original (Japanese) names.
    pub(super) fn sys_call(&mut self, name: &str) -> Option<End> {
        if self.d.game == 5 {
            if let Some(e) = self.five_sys_call(name) {
                return e;
            }
        }
        // Back on their feet after a lost fight the story goes on from
        // ("revive if wiped out", "revive everyone knocked out"): 1 HP.
        if name == "全滅してたら蘇生" || name == "戦闘不能キャラを全て蘇生" {
            let all = name == "戦闘不能キャラを全て蘇生" || self.s.party.iter().all(|c| !c.alive());
            if all {
                for c in self.s.party.iter_mut().filter(|c| !c.alive()) {
                    c.revive(1);
                }
            }
            return None;
        }
        // "Name entry: <hero>" (FFVI names its heroes as they appear: Terra
        // at Arvis's house, Locke, Edgar ...).  The game's default name is
        // offered; a name must be given.
        if let Some(who) = name.strip_prefix("名前入力：").or_else(|| name.strip_prefix("名前入力:")) {
            if let Some(cid) = self.d.ja_names.iter().filter(|(_, n)| who.contains(n.as_str())).max_by_key(|(_, n)| n.chars().count()).map(|p| p.0) {
                self.rename(cid);
            }
            return None;
        }
        // Someone joins or leaves the party (FFII, FFIV, FFV, FFVI). The
        // request names them in Japanese; FFIII's companions only walk along.
        let joins = name.contains("加入");
        if (joins || name.contains("離脱") || name.starts_with("控えに移動")) && !name.contains("同行者") {
            // FFVI's groups and doubles: the ten moogles of the defence, the
            // two ghosts (both nameless), the Mog who chooses a scenario.
            let several: &[i32] = match name.split('：').nth(1) {
                _ if self.d.game != 6 => &[],
                Some("モーグリたち") => &[19, 20, 21, 22, 23, 24, 25, 26, 27, 28],
                Some("ゆうれい-１") => &[17],
                Some("ゆうれい-２") => &[18],
                Some("モグ（ナルシェSIM）") => &[29],
                _ => &[],
            };
            if !several.is_empty() {
                for &cid in several {
                    if joins {
                        self.s.join(&self.d, cid);
                    } else {
                        self.s.leave(cid);
                    }
                }
                self.rebuild_men();
                return None;
            }
            let who = self.d.ja_names.iter().filter(|(_, n)| name.contains(n.as_str())).max_by_key(|(_, n)| n.chars().count()).map(|p| p.0);
            if let Some(cid) = who {
                if joins {
                    self.s.join(&self.d, cid);
                } else {
                    self.s.leave(cid);
                    // FFII puts the leaver's gear in the bag: after the Black
                    // Knights, Leon's Broadsword, Buckler and Leather Armor
                    // are there (original, Altair).
                    if self.d.game == 2 {
                        if let Some(c) = self.s.reserve.iter_mut().find(|c| c.cid == cid) {
                            let mut gear: Vec<i32> = std::mem::take(&mut c.gear).into_iter().filter(|&g| g > 0).collect();
                            // Weapons first, then the rest, as the original lists them.
                            gear.sort_by_key(|&g| !matches!(self.d.kind(g), crate::data::Kind::Weapon(_)));
                            for g in gear {
                                self.s.give(g, 1);
                            }
                        }
                    }
                }
                self.rebuild_men();
                return None;
            }
        }
        // "Open the shop: <place>" (FFVI's Figaro Castle, South Figaro and
        // Mobliz after the fall, the Phantom Train, the lone peddler).  The
        // names are tied to their goods in the original's code; these are the
        // product groups no shop on the maps uses, matched by what they sell
        // and by their prices (Edgar leading halves Figaro's).
        if let Some(place) = name.strip_prefix("ショップを開く:").or_else(|| name.strip_prefix("ショップを開く：")) {
            if let Some(group) = six_shop(place) {
                self.shop(group, "", "");
            }
            return None;
        }
        // "Form a party" (FFVI), one, two or three.
        if name.starts_with("パーティ編成") && self.d.game == 6 {
            let n = if name.contains('３') { 3 } else if name.contains('２') { 2 } else { 1 };
            if n > 1 {
                self.form_parties(n);
            } else {
                // (`OrganizeEnterOperaParty`: Celes and Locke go in any case)
                self.party_select(if name.contains("オペラ") { &[7, 2] } else { &[] });
            }
            self.rebuild_men();
            return None;
        }
        // "RTS: switch the party being played" (the field's party key runs
        // sc_sht_corps, which calls this between a fade out and in).
        // The fight belongs to the party the foe met, whose number is in the
        // map's variable 0; afterwards the one played before goes on.
        if name == "RTS：エンカウントパーティ切替" {
            self.f.before_fight = self.s.slot.max(1);
            let n = self.f.vars[0] as usize + 1;
            if n != self.s.slot.max(1) && self.s.slots.get(n - 1).is_some_and(|s| !s.0.is_empty()) {
                self.switch_slot(n, false);
            }
            return None;
        }
        if name == "RTS：エンカウント前パーティ復元" {
            let n = std::mem::take(&mut self.f.before_fight);
            if n > 0 && n != self.s.slot {
                // Where a scene put the beaten party is where it stays.
                if let Some(e) = self.f.men.first() {
                    (self.s.at.x, self.s.at.y, self.s.at.layer, self.s.at.dir) = (e.tx(), e.ty(), e.layer, e.dir);
                }
                self.switch_slot(n, false);
            }
            return None;
        }
        if name == "RTS：操作パーティ切替" {
            if let Some(n) = self.s.next_slot() {
                self.switch_slot(n, false);
            }
            return None;
        }
        // "Get on the vehicle: Magitek armor" (FFVI's opening).
        if name.starts_with("乗り物に乗る") && name.contains("魔導アーマー") {
            let v = self.s.set_vehicle;
            self.s.armor = if self.d.i("transportation", v, "type_id") == 12 { v } else { 6 };
            self.load_vehicles();
            return None;
        }
        if name.starts_with("乗り物から降りる") {
            self.s.armor = 0;
            if self.s.ride == 5 {
                self.s.ride = 1;
                // The rider steps out on foot again (FFV hides him while
                // Boko stands in his place, then makes him jump off).
                if let Some(e) = self.f.ent(-1001) {
                    (e.alpha, e.alpha_to) = (1.0, 1.0);
                }
                // FFVI's runs off home once left.
                if self.d.game == 6 {
                    self.s.chocobo = None;
                }
            }
            if self.d.game == 6 && self.s.ride == 3 {
                self.leave_ship();
            }
            return None;
        }
        // The leader shows on the bird by riding it.
        if name == "リーダーがチョコボに乗る" {
            return None;
        }
        // FFVI's airships: on board in the view from the air, and off again
        // where it then waits.
        if self.d.game == 6 && name.starts_with("乗り物に乗る") && ["ブラックジャック", "ファルコン", "トランスティナ", "鳥"].iter().any(|n| name.contains(n)) {
            // Esper Terra and the bird that carries the letter fly likewise.
            self.s.flown = if name.contains("ティナ") { 7 } else if name.contains("鳥") { 8 } else { 0 };
            if self.s.flown == 0 {
                self.s.airship_kind = if name.contains("ファルコン") { 5 } else { 4 };
                // Flown once: from now on the wheel leaves the ship where it
                // waits, and asks where to go (`tests/cases/ff6/wheel.toml`).
                self.s.flags.insert((category("TreasureFlag4"), 131 + self.s.airship_kind));
            }
            self.load_vehicles();
            if self.d.is_world(self.s.at.map) {
                (self.s.ride, self.f.air) = (3, 1.0);
                if self.f.bird {
                    self.f.fly.up = 1.0;
                }
            }
            return None;
        }
        // "Get on the vehicle: chocobo" (FFV, Bartz on Boko at the start).
        if name.starts_with("乗り物に乗る") && name.contains("チョコボ") && self.s.chocobo.is_some() {
            self.s.ride = 5;
            // It stands where the scene put it; its rider is there too.
            if let Some((x, y)) = self.s.chocobo.filter(|_| self.d.game == 6 && self.s.chocobo_map == self.s.at.map) {
                (self.s.at.x, self.s.at.y) = (x, y);
                if let Some(e) = self.f.men.first_mut() {
                    (e.x, e.y) = (x as f32, y as f32);
                }
            }
            return None;
        }
        match name {
            "MapEntryRoofControl" => self.f.show_roof = None,
            "タイマー一時停止" => self.s.timer_held = true,
            // "Change script on time-out" (no numbers): the countdown's own
            // script takes over once it reaches zero, which the field
            // already does each frame, in battle too.
            "時間切れでスクリプト変更" => {}
            "タイマー一時停止解除" => self.s.timer_held = false,
            "モノクロフィルターかける" => self.f.mono = true,
            "モノクロフィルターはずす" => self.f.mono = false,
            "荒れた海" => self.f.rough = true,
            "通常の海" => self.f.rough = false,
            // The sky of the view from the air: storm clouds, or the usual.
            // FFVI's march on Narshe under the opening's staff roll: the
            // low camera, Narshe's skybox picture, and the scene holds while
            // the walkers go on (their Lerps take 117 s).
            "スカイボックススクロール：帝国へ" => {
                if let Some(c) = &mut self.f.capital {
                    c.0 = Some(0.0);
                }
                self.wait(CAPITAL_SECS);
            }
            "スカイボックススクロール：OP" => {
                self.march();
                let cards = read_staff(&self.d.root.join("message").join("op_staff.txt"));
                if !cards.is_empty() {
                    self.f.staff = Some((cards, self.time));
                }
                while !self.f.jobs.is_empty() && !self.skipping {
                    self.field_frame();
                    self.end_frame();
                }
            }
            "暗雲スカイボックス" | "通常スカイボックス" => {
                self.f.sky_dark = name == "暗雲スカイボックス";
                self.f.sky = None;
                if self.f.bird {
                    self.set_bird(true);
                }
            }
            "砂嵐表示" => {
                if self.sheets.sand.is_none() {
                    self.sheets.sand = crate::gfx::Img::load(&self.dirs.data.join("map").join("far").join("bg_near_sandstorm.png"));
                }
                self.f.storm_to = 1.0;
            }
            "砂嵐非表示" => self.f.storm_to = 0.0,
            // FFVI slides layers of the map itself: the ghost train, the
            // clouds under the deck, the falls. Places, speeds and times
            // are the original's (Current.LayerScroll*, Scroll*, *PhantomTrain);
            // it holds the scene while a move lasts.
            n if n.starts_with("レイヤースクロール：") => self.slide_layers(&n["レイヤースクロール：".len()..]),
            "全レイヤーのスクロールリセット" => {
                self.f.slides = Default::default();
                self.f.slide_plan.clear();
                self.f.far_speed = (0.0, 0.0);
                self.f.far_shift = (0.0, 0.0);
            }
            n if n.starts_with("背景変更：") => self.f.far_hidden = n.contains("黒") || n.ends_with("FO"),
            n if n.starts_with("瓦礫の塔頂上背景変更：") => self.f.far_hidden = n.contains("消去") || n.ends_with("フェードアウト"),
            "カメラターゲット変更：カメラ" => {
                let (cx, cy) = self.f.cam.unwrap_or_else(|| self.f.men.first().map_or((0.0, 0.0), |e| (e.x, e.y)));
                self.f.cam = Some((cx, cy));
            }
            "カメラターゲット変更：プレイヤー" => self.f.cam = None,
            "UI非表示" => self.f.no_ui = true,
            "ミニマップ表示" => self.f.no_ui = false,
            "セピア中めまい開始" | "セピア中めまい再生中" => self.f.dizzy = true,
            "セピア中めまい終了" => self.f.dizzy = false,
            "タイルカラー変更：白色" => {
                self.f.wash = (0xffffffff, 0.6);
                self.f.wash_to = (0.6, 0.0);
            }
            "タイルカラー変更：原色" => {
                self.f.wash = (0xffffffff, 0.0);
                self.f.wash_to = (0.0, 0.0);
            }
            // FFVI's ending: each hero's name fades or slides in and out,
            // faces of those who join late, and the staff roll in seven
            // pieces, each played and then waited for.
            n if n.starts_with("ED名前") => {
                let who = self.d.ja_names.iter().filter(|(_, j)| n.contains(j.as_str())).max_by_key(|(_, j)| j.chars().count()).map(|p| p.0);
                let step = match n.get("ED名前".len().."ED名前".len() + 2) {
                    Some("FI") => Some(crate::field::EdStep::NameIn),
                    Some("SO") => Some(crate::field::EdStep::NameOut),
                    Some("SI") => Some(crate::field::EdStep::FullIn),
                    Some("FO") => Some(crate::field::EdStep::FullOut),
                    _ => None,
                };
                self.f.ed_name = step.zip(who).map(|(s, c)| (s, c, 0.0));
            }
            n if n.starts_with("顔グラ表示") => {
                self.f.face = n.strip_prefix("顔グラ表示：").and_then(|w| self.d.ja_names.iter().find(|(_, j)| w.contains(j.as_str())).map(|p| p.0));
            }
            n if n.starts_with("スタッフロール再生：") => {
                let k: usize = n["スタッフロール再生：".len()..].chars().filter_map(|c| c.to_digit(10).or_else(|| "０１２３４５６７８９".chars().position(|d| d == c).map(|d| d as u32))).fold(0, |a, d| a * 10 + d as usize);
                let parts = read_roll(&self.d.root.join("message").join("roll"), 7);
                if let Some(lines) = parts.get(k.max(1) - 1).filter(|l| !l.is_empty()) {
                    self.f.roll = Some((lines.clone(), self.time));
                }
            }
            "スタッフロール終了待ち" => {
                while self.f.roll.is_some() && !self.skipping {
                    self.field_frame();
                    self.end_frame();
                }
                self.f.roll = None;
            }
            n if n.starts_with("スタッフロール") || n == "ED上下マスクのみ終了" => {}
            // The mine cart and the Serpent Trench ride along paths kept in
            // the game's code, in the view from the air; ours flies on ahead
            // for the time the rides take (estimated), and the airship's
            // flights to a destination likewise.
            n if n.starts_with("飛空艇目的地移動：") => {
                let to = n.trim_start_matches("飛空艇目的地移動：");
                if let Some(p) = crate::flight_paths::path(to) {
                    self.f.path = Some((p, 0.0));
                    while self.f.path.is_some() {
                        self.field_frame();
                        self.end_frame();
                    }
                }
            }
            n if n.starts_with("トロッコ移動：") || n.starts_with("蛇の道移動：") => {
                let secs = if n.starts_with("トロッコ") { 8.0 } else { 16.0 };
                let tiles = secs * FLIGHT_TILES;
                self.f.cam_mv = Some(Mv { dx: 0.0, dy: -1.0, left: tiles, secs: secs / tiles });
                if !n.starts_with("トロッコ") {
                    self.wait(secs);
                }
            }
            "トロッコ移動終了待" => {
                let left = self.f.cam_mv.as_ref().map_or(0.0, |m| m.left * m.secs);
                self.wait(left);
            }
            // Cid's health on the island (ScenarioVariable 2): the seconds
            // left on the timer. The care script feeds him fish between the
            // two checks; 29 or less and he dies, over 255 and he is well.
            // Away on the world map the clock stands still.
            // (Current.CheckHpAtCidTimer, CheckTimerAtCidTimer, ...)
            "シドタイマー：HPチェック" | "シドタイマー：一時停止" => {
                let left = self.s.timer.as_ref().map_or(0, |t| t.0 as i32);
                if self.s.svars.len() < 3 {
                    self.s.svars.resize(3, 0);
                }
                // (A save loaded outside: the clock stands already, and what
                // is left of it was noted before.)
                if !(name.ends_with("停止") && self.s.timer.is_none()) {
                    self.s.svars[2] = left;
                }
                if name.ends_with("停止") {
                    self.s.timer = None;
                }
            }
            "シドタイマー：タイマーチェック" | "シドタイマー：再開" => {
                let left = self.s.svars.get(2).copied().unwrap_or(0);
                if name.ends_with("再開") && self.s.timer.is_some() {
                    // Still running (a save loaded in the house).
                } else if (30..=255).contains(&left) || name.ends_with("再開") && left != 0 {
                    self.s.timer = Some((left as f32, String::new()));
                    (self.s.timer_hidden, self.s.timer_held, self.s.timer_ways) = (true, false, (true, false));
                } else if !name.ends_with("再開") {
                    self.s.timer = None;
                }
            }
            // Shadow's wait on the Floating Continent: the countdown itself
            // is the script's SetTimer; whether Shadow is waited for is told
            // by the flags the scripts set, so nothing more is kept here.
            "シャドウタイマー設定" | "シャドウタイマー解除" => {}
            // The opera: the performance itself. Its part is given in the
            // map's variable 7, which then tells whether it failed.
            "オペラアセット再生開始" => {
                let failed = self.opera(self.f.vars[7]);
                self.f.vars[7] = i32::from(failed);
            }
            n if n.starts_with("オペラ") => {}
            // FFVI: everyone's (or the reserve's) equipment back into the
            // bag, and the strongest put on everyone.
            "全員の装備を外す" | "控えメンバーの装備を外す" => {
                let all = name == "全員の装備を外す";
                let mut back = Vec::new();
                let members = self.s.reserve.iter_mut().chain(if all { Some(self.s.party.iter_mut()) } else { None }.into_iter().flatten());
                for c in members {
                    for g in c.gear.iter_mut().filter(|g| **g != 0) {
                        back.push(std::mem::take(g));
                    }
                }
                for g in back {
                    self.s.give(g, 1);
                }
            }
            "最強装備" => {
                for k in 0..self.s.party.len() {
                    let (s, d) = (&mut self.s, &self.d);
                    s.equip_best(d, k);
                }
            }
            "マップUI全て表示" => self.f.no_ui = false,
            // The ship waits in the air while the party is inside it.
            "バードビュー情報を保存" => {
                let at = self.f.men.first().map_or((self.s.at.x as f32, self.s.at.y as f32), |e| (e.x, e.y));
                self.s.hangs = Some((self.s.at.map, at.0, at.1, self.f.fly.heading, self.f.fly.alt));
            }
            "バードビュー情報を設定" => {
                if let Some((_, x, y, heading, alt)) = self.s.hangs.take().filter(|h| h.0 == self.s.at.map) {
                    (self.f.fly.heading, self.f.fly.alt) = (heading, alt);
                    self.put_ship(x, y);
                }
            }
            // The words said last go by themselves while the party walks on
            // (FFVI's "hurry it up"): their <WAIT04>, by the fitted times.
            "一定時間後メッセージ消去" => self.f.msg_left = 0.45 + 0.24 * 4.0,
            // The cliff flashes with the ground, which the tile colour does.
            n if n.starts_with("ラストバトルの崖カラー変更") => {}
            "タイマー表示" => self.s.timer_hidden = false,
            n if n.contains("遠景") && (n.ends_with("のみ表示") || n.ends_with("遠景４スクロール")) => {
                self.f.far_hidden = false;
                self.f.far_only = "１２３４".chars().position(|c| n.contains(c)).map(|i| i as u8 + 1);
                if n == "ファルコン号遠景４スクロール" {
                    self.f.far_speed = (192.0, 0.0);
                }
            }
            "魔大陸遠景１フェードアウト" => self.f.far_hidden = true,
            // "Wait for a key or the tune's end": OK goes on at once.
            // The last save is offered; the scene then goes to it or to the title.
            "謎の幻獣戦バトルUI初期化" => {}
            "謎の幻獣戦バトルUI表示" => self.f.fight_windows = true,
            "謎の幻獣戦バトルUI非表示" => self.f.fight_windows = false,
            // Ours switches parties by itself (field.rs) and plays no demo
            // before the title.
            "RTS：マップスクリプト実行" | "現在マップのBGM再生" | "アドバタイズデモからタイトル遷移" => {}
            "AndYou表示" => self.f.ed_name = Some((crate::field::EdStep::AndYou, 0, 0.0)),
            "コンティニュー表示" => self.loading = self.offer_last_save().map(Box::new),
            "キー入力、BGM再生終了待ち" => {
                let until = self.time + 30.0;
                while !self.skipping && self.time < until && !self.hit(crate::platform::OK) {
                    self.field_frame();
                    self.end_frame();
                }
            }
            // Fixed routines with nothing to show in ours: the opera's and
            // the field's leader swaps and party placement, the back-row
            // placing of the last battle's line-up, the bestiary, the demo
            // flag, the airship landing's own show, the bird view's saved
            // settings, smoke following, the map manager and the ending's
            // stand-in copies of the heroes.
            "パペット入れ替え：解除" => self.end_cast(),
            n if n.starts_with("パペット入れ替え：") && self.d.game == 6 => {
                // "２", "３" name the party, "先頭" its leader alone and
                // "先頭以外" the others; the tower's "NPC" kinds are the
                // leaders' stand-ins. The fight's party (バトルパーティ) is
                // the one being played already; the opera's cast stays.
                let leads = n.contains("先頭") && !n.contains("以外");
                let picks: Vec<(usize, usize, usize)> = if n.contains("２・３") {
                    vec![(1, 2, 0), (2, 3, 0)]
                } else if let Some(p) = if n.contains("スロット２") { Some(2) } else if n.contains("スロット３") { Some(3) } else { None } {
                    (if n.contains("以外") { 1 } else { 0 }..if leads { 1 } else { 4 }).map(|k| (k, p, k)).collect()
                } else {
                    vec![]
                };
                self.swap_cast(&picks);
                // Two story figures stand in for those leaders as they drop
                // on Kefka's Tower (sc_e_0966_4): -16 and -15.
                if n.contains("２・３") {
                    self.dress_stand_ins();
                }
            }
            n if n.starts_with("パーティ配置：") && self.d.game == 6 => self.place_parties(&n["パーティ配置：".len()..]),
            n if n.starts_with("パペット入れ替え") || n.starts_with("パーティ配置") || n == "後列配置" => {}
            "後列配置：バナン" => {
                if let Some(c) = self.s.party.iter_mut().find(|c| c.cid == 15) {
                    c.back = true;
                }
            }
            // The best gear for one who joins with nothing on.
            "最強装備：ティナ" | "最強装備：エドガー" => {
                let cid = if name.ends_with("ティナ") { 1 } else { 4 };
                if let Some(k) = self.s.party.iter().position(|c| c.cid == cid) {
                    let (s, d) = (&mut self.s, &self.d);
                    s.equip_best(d, k);
                }
            }
            // Cyan's dream teaches him every Bushido, Duncan Sabin's last Blitz.
            "アビリティ習得：必殺剣" => self.learn_all(3, 124..=131),
            "アビリティ習得：夢幻闘舞" => self.learn_all(6, 139..=139),
            // Terra may use Trance from here on: its command waits for state 56.
            "コマンド追加：トランス" => self.s.trance = true,
            // Cyan's dream: one member goes on alone and finds the others.
            "夢のダンジョン：分離" => {
                let cids: Vec<i32> = self.s.party.iter().map(|c| c.cid).collect();
                self.s.slots = vec![(cids[..1].to_vec(), None), (cids.get(1).copied().into_iter().collect(), None), (cids.get(2..).unwrap_or(&[]).to_vec(), None)];
                self.s.slot = 1;
                let (s, d) = (&mut self.s, &self.d);
                s.take_party(d, &cids[..1]);
                self.rebuild_men();
            }
            "夢のダンジョン：１人目合流" | "夢のダンジョン：２人目合流" => {
                let n = if name.contains('１') { 1 } else { 2 };
                if let Some(slot) = self.s.slots.get_mut(n) {
                    let more = std::mem::take(&mut slot.0);
                    let mut cids: Vec<i32> = self.s.party.iter().map(|c| c.cid).collect();
                    cids.extend(more);
                    let (s, d) = (&mut self.s, &self.d);
                    s.take_party(d, &cids);
                    s.slots[0].0 = cids;
                    if n == 2 {
                        s.slots.clear();
                        s.slot = 0;
                    }
                    self.rebuild_men();
                }
            }
            "コロシアム開始" => {
                if self.coliseum() {
                    return Some(End::Then("sc_e_0676_1".to_string()));
                }
            }
            // After the fight everyone is well again.
            "コロシアム回復" => {
                for c in &mut self.s.party {
                    c.cond.clear();
                    (c.hp, c.mp) = (c.mhp, c.mmp);
                }
            }
            // The Rename Card, used from the bag: whom, then the new name.
            "リネームカード" => {
                self.rename_someone();
            }
            // Nothing to show or keep in ours: the bestiary counts what is
            // fought, a lost defence plays its own scene, and the rest is
            // housekeeping of the original's engine.
            n if ["図鑑登録：", "ゲームオーバー設定：", "Entity更新状態：", "宝箱リセット：", "甲板で常時爆発：", "バトルデータ復元："].iter().any(|p| n.starts_with(p)) => {}
            "図鑑登録" | "ゲームオーバー設定" | "アドバタイズデモフラグを設定" | "Entity更新状態" | "宝箱リセット" | "GPSの対象をプレイヤーに" | "GPSの対象をブラックジャック号に" | "甲板で常時爆発" | "飛空艇着陸時演出開始" | "ダリルの墓" | "夢のダンジョン" | "幻獣界フィルターをかける" | "ラストバトルの崖カラー変更" | "芝居のセリフ練習メッセージ表示" | "バトルデータ復元" | "コマンド追加" | "アビリティ習得" => {}
            n if n.starts_with("煙エフェクト追従") || n.starts_with("非同期マップマネージャー") || n.starts_with("エンディング用") => {}
            // FFV's Guardian Tree: its crown with a hole round the party takes
            // the place of the whole one; its shadow goes.
            "長老の木近景：マスクあり" => {
                self.show_near(2, true);
                self.show_near(3, false);
            }
            "デスゲイズ配置" => self.place_deathgaze(),
            "長老の木影非表示" => self.show_near(1, false),
            // The tents' roofs open round the party in 0.35 s, and close.
            n if n.starts_with("帝国軍陣地マスク") => {
                let to = if n.ends_with("なし") || n.ends_with("縮小") { 0.0 } else { 1.0 };
                let slow = n.ends_with("拡大") || n.ends_with("縮小");
                self.f.hole = (if slow { self.f.hole.0 } else { to }, to, 1.0 / 0.35);
            }
            // FFV: a crystal hands out a job.
            n if n.starts_with("ジョブ開放：") => self.open_job(&n["ジョブ開放：".len()..]),
            // FFV's memories in sepia (100 uses); the "not under the black
            // colour fade" kind is the same picture here.
            n if n.starts_with("特殊セピア設定") || n.starts_with("特殊セピア(") => self.f.sepia = true,
            "特殊セピア解除" => self.f.sepia = false,
            // Known and left out: the near layer (we draw no near
            // pictures), the path of light in the dream, Owzer's painting
            // puzzle and the like, and status effect sparkles on the map.
            "近景１：表示" | "霧を表示" => self.show_near(1, true),
            "霧を非表示に" | "フェードアウト：霧" => self.show_near(1, false),
            n if n.starts_with("瓦礫の塔頂上近景変更") => self.show_near(1, !n.contains("消去")),
            n if n.starts_with("近景１") || n == "瓦礫の塔近景１スクロール" => {}
            // Something of the map's that goes on by itself every few seconds:
            // the floors that come and go in the Cave to the Sealed Gate, the
            // doors of Owzer's mansion (`Current.SetGimmickTimer...`).
            "ギミック開始：sc_e_0443" => self.f.start_gimmick("sc_e_0443_t", 3.0),
            "ギミック開始：sc_e_0444" => self.f.start_gimmick("sc_e_0444_t", 3.0),
            "ギミック開始：アウザーの館" => self.f.start_gimmick("sc_e_1063_t", 1.0),
            "ギミック解除：sc_e_0443" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0443_t"),
            "ギミック解除：sc_e_0444" => self.f.gimmicks.retain(|g| g.0 != "sc_e_0444_t"),
            "ギミック解除：アウザーの館" => self.f.gimmicks.retain(|g| g.0 != "sc_e_1063_t"),
            n if n.starts_with("光の道") || n.starts_with("ギミック") || n == "状態異常エフェクト" => {}
            "屋根(開く)" => {
                self.f.show_roof = Some(false);
                self.f.roof = 0.0;
            }
            "教会：人数確認" => {
                let dead: Vec<usize> = (0..self.s.party.len()).filter(|&i| self.s.party[i].cond.contains(&KO()) || self.s.party[i].cond.contains(&STONE())).collect();
                self.f.vars[0] = dead.len().min(2) as i32;
                self.f.church = dead.first().copied();
                self.f.blanks.who = dead.first().map_or(String::new(), |&i| self.s.party[i].name.clone());
            }
            "教会：対象選択" => {
                let dead: Vec<usize> = (0..self.s.party.len()).filter(|&i| self.s.party[i].cond.contains(&KO()) || self.s.party[i].cond.contains(&STONE())).collect();
                let names: Vec<String> = dead.iter().map(|&i| self.s.party[i].name.clone()).collect();
                let t = self.d.msg("MSG_MAP0A01_07").to_string();
                self.say(&t, None);
                match self.choose(420, 120, 190, &names, 0, &mut |g| g.field_frame()) {
                    Some(k) => {
                        self.f.church = Some(dead[k]);
                        self.f.blanks.who = names[k].clone();
                    }
                    None => return Some(End::Done),
                }
            }
            "教会：蘇生" => {
                if let Some(c) = self.f.church.and_then(|i| self.s.party.get_mut(i)) {
                    c.cond.clear();
                    c.hp = c.mhp;
                }
            }
            "船の入手" => self.s.ship = Some((203, 146)),
            "カヌーの入手" => {
                self.s.canoe = true;
                self.s.give(58, 0);
            }
            "飛行船の入手" => {
                self.s.airship = Some((212, 234));
            }
            "クラスチェンジ" => {
                for c in &mut self.s.party {
                    c.job = crate::rules::promoted(c.job);
                }
                self.rebuild_men();
            }
            // FFV's shops opened by a person rather than a counter, tied to
            // their goods in the original's code: Tule's (the same goods as
            // its counters, groups 1 and 16), Karnak's cut-price stalls (4
            // and 19: Karnak's goods for less, one at a time) and the Great
            // Trench's (14 and 28, which no counter sells).  Matched by
            // what they sell (estimated).
            "トゥールの村：武器屋" => self.shop(1, "", ""),
            "トゥールの村：防具屋" => self.shop(16, "", ""),
            "カルナック：武器屋" => self.shop(4, "", ""),
            "カルナック：防具屋" => self.shop(19, "", ""),
            "大海溝：武器屋" => self.shop(14, "", ""),
            "大海溝：防具屋" => self.shop(28, "", ""),
            "妖精の瓶ショップ" => self.shop(37, "", ""),
            "キャラバンショップ" => self.shop(38, "", ""),
            "キー入力待ち" => {
                while !self.hit(crate::platform::OK) {
                    self.field_frame();
                    self.end_frame();
                }
            }
            "展望台を覗く" => self.look_out(),
            "エンディングメッセージ" => self.story_page(&["MSG_EPL_01", "MSG_EPL_02", "MSG_EPL_03", "MSG_EPL_04", "MSG_EPL_05", "MSG_EPL_06", "MSG_EPL_07", "MSG_EPL_08", "MSG_EPL_09", "MSG_EPL_10"]),
            "エンディング：謝辞" | "スタッフロールメッセージ" => {}
            "プロローグメッセージ" => self.prologue(),
            // FFII's opening lines, "OP①：…" to "OP⑩：…", in the order of its story text.
            // FFIII's prologue and the lines after the first crystal: longer
            // lines, each left up for about seven seconds (estimated from the
            // original's opening, recorded 2026-12-23).
            n if self.d.game == 3 && (n.starts_with("PRL：") || n.starts_with("OP：")) => {
                let keys: &[&str] = match n.trim_start_matches("PRL：").trim_start_matches("OP：") {
                    "そのグルガン族の男は…" => &["E0001_00_999_a_01"],
                    "世界の光の源である…" => &["E0001_00_999_a_02"],
                    "これから訪れるものに…" => &["E0001_00_999_a_03"],
                    "それはとてつもなく…" => &["E0001_00_999_a_04"],
                    "４つの魂が…" => &["E0001_00_999_a_05"],
                    "４人の少年たちは…" => &["E0001_00_999_a_06"],
                    "大地震でクリスタルが…" => &["E0001_00_999_a_07"],
                    "４人は探検気分…" => &["E0001_00_999_a_08"],
                    "４人は光の中で…" => &["E0008_00_155_a_08"],
                    "さあ、闇を振り払い…" => &["E0008_00_155_a_09"],
                    "クリスタルの光を…" => &["E0008_00_155_a_10", "E0008_00_155_a_11"],
                    _ => &[],
                };
                for k in keys {
                    let t = self.d.msg(k).to_string();
                    self.caption_for(&t, 7.0);
                }
            }
            n if self.d.game == 2 && n.starts_with("OP") => {
                const KEYS: [&str; 10] = [
                    "E0001_00_999_a_01",
                    "E0001_01_014_a_01",
                    "E0001_01_014_a_02",
                    "E0001_01_014_a_03",
                    "E0001_01_014_a_04",
                    "E0001_02_043_a_01",
                    "E0001_02_043_a_02",
                    "E0001_02_001_a_03",
                    "E0001_02_001_a_04",
                    "E0001_02_001_a_05",
                ];
                if let Some(k) = n.chars().nth(2).and_then(|c| "①②③④⑤⑥⑦⑧⑨⑩".chars().position(|d| d == c)) {
                    let t = self.d.msg(KEYS[k]).to_string();
                    self.caption(&t);
                }
            }
            n if n.contains("オープニングメッセージ") => {
                let k = n.chars().last().and_then(|c| "１２３４５６７８".chars().position(|d| d == c)).unwrap_or(0);
                // The second one is used twice; its other showing is the raging sea.
                let key = match k {
                    1 if self.f.vars[30] == 1 => "MSG_OP_07",
                    1 => {
                        self.f.vars[30] = 1;
                        "MSG_OP_02"
                    }
                    0 => "MSG_OP_01",
                    3 => "MSG_OP_08",
                    4 => "MSG_OP_03",
                    5 => "MSG_OP_04",
                    6 => "MSG_OP_05",
                    _ => "MSG_OP_06",
                };
                let t = self.d.msg(key).to_string();
                self.caption(&t);
            }
            _ => {
                if std::env::var_os("FF1_TRACE").is_some() {
                    eprintln!("not handled: SysCall {name}");
                }
            }
        }
        None
    }
}

/// FFVI's shops opened by name: their product group.
fn six_shop(place: &str) -> Option<i32> {
    let edgar = place.contains("エドガー先頭");
    if place.starts_with("フィガロ城") {
        let left = place.ends_with("_左");
        let stage = if place.contains("崩壊後") { 2 } else if place.contains("城移動可能後") { 1 } else { 0 };
        let groups = [[(1, 2), (83, 84)], [(22, 23), (85, 86)], [(68, 69), (87, 88)]];
        let (l, r) = groups[stage][edgar as usize];
        return Some(if left { l } else { r });
    }
    let kind = |w, a, r, i| {
        if place.contains("武器屋") {
            Some(w)
        } else if place.contains("防具屋") {
            Some(a)
        } else if place.contains("アクセサリー屋") {
            Some(r)
        } else if place.contains("道具屋") {
            Some(i)
        } else {
            None
        }
    };
    if place.starts_with("サウスフィガロ") {
        return if edgar { kind(89, 90, 91, 92) } else { kind(64, 65, 66, 67) };
    }
    if place.starts_with("モブリズ") {
        return kind(10, 11, 12, 9);
    }
    match place {
        "魔列車" => Some(13),
        "一軒家_行商" => Some(8),
        _ => None,
    }
}
