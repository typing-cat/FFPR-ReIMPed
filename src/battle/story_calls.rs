//! What the story's battle scripts call by name (`side_call`): bosses that change,
//! leave, speak or come back.
use super::story::{round, KEFKA_STEP};
use super::*;
use crate::draw::dye;

/// The last fight's rounds: formation, where its backdrop ends up, and the
/// seconds it climbs. Measured picture by picture in the original.
/// How long the Soul Savers stay down.
const SOULS_SECS: f32 = 1.0;
const ROUNDS: [(i32, f32, f32); 3] = [(513, 434.0, 15.0), (514, 284.0, 21.0), (515, 34.0, 21.0)];
/// Who a script brings into the fight, by the word in its SysCall.
const GUESTS: &[(&str, i32)] = &[("マッシュ", 6), ("ティナ", 1), ("リルム", 9), ("ガストラ", 34), ("ケフカ", 33)];
impl Battle {
    pub(super) fn erase_foes(&mut self) {
        for k in self.foes().collect::<Vec<_>>() {
            let u = &mut self.units[k];
            u.hidden = false;
            u.hp = 0;
            u.cond = vec![(KO(), 0)];
        }
    }
    /// The bosses' own checks, as the original's functions of `Current` have
    /// them (MECHANICS.md, "The bosses' own scripts").
    pub(super) fn boss_call(&mut self, g: &mut Game, name: &str) -> bool {
        match name {
            "オルトロス移動チェック" => self.ultros_moves(g),
            "オルトロス移動アクションOut" => self.ultros_dives(),
            "オルトロス移動アクションIn" => self.ultros_surfaces(g),
            "オルトロス移動後処理" => self.ultros_speaks(g),
            "オルトロスバトル終了時処理" => self.ultros_ends(g),
            "イフリート・シヴァ移動チェック" => self.espers_swap(),
            "イフリート・シヴァ出現アクション" => self.esper_appears(g),
            // Number 128's blades and Inferno's arms.
            "No128戦復活可能チェック" => {
                self.reborn(268, 320, 20.0);
                self.reborn(268, 321, 40.0);
            }
            "インフェルノ敵チェック" => {
                self.reborn(269, 322, 40.0);
                self.reborn(269, 323, 60.0);
            }
            "エアフォース生存チェック" => self.air_force(),
            "ヒドゥン敵チェック" => self.hidon(),
            "夢の三兄弟バトル" => self.dream_brothers(g),
            "プレゼンター頭非表示チェック" => self.presenter_hides(),
            "プレゼンター頭表示チェック" => self.presenter_shows(),
            "プレゼンター死亡チェック" => self.presenter_falls(),
            "ResetATBGaugeAllEnemy" => {
                for k in self.foes().collect::<Vec<_>>() {
                    if let Some(a) = self.atb.get_mut(k) {
                        *a = 0.0;
                    }
                }
            }
            "チャダルヌーク切り替え処理" => self.painting_turns(g),
            "魔神のカウンター処理" => self.fiend_counters(g),
            "ネラパ死の宣告" => self.neraffa_dooms(g),
            "デスゲイズHP設定" => self.deathgaze_returns(g),
            "デスゲイズHP保存" => self.deathgaze_leaves(g),
            // Nothing but magic and items in the Fanatics' Tower.
            "狂信者の塔状態異常付与" => {
                for k in self.heroes().collect::<Vec<_>>() {
                    if !self.units[k].has(TOWER) {
                        self.units[k].cond.push((TOWER, 0));
                    }
                }
            }
            "魔列車逃走アニメーション開始" => self.story.runs = true,
            "とりつくで離脱" => self.ghosts_leave(g),
            "フンババブレスで離脱" => {
                for cid in std::mem::take(&mut self.story.blown) {
                    self.story.leaves.push(cid);
                    self.side_vars[1] += 1;
                }
            }
            "ソウルセイバーチェック" => self.soul_savers(),
            "敵バトル行動：ヒューリー" => {
                if let Some(k) = self.named(g, 2, 8) {
                    self.cast(g, k, 355, k, None);
                }
            }
            "キングベヒーモス乱入" => self.second_king(g),
            "しょくしゅバトル" => self.tentacles(g),
            _ => return false,
        }
        true
    }
    pub(super) fn side_call(&mut self, g: &mut Game, l: &Line) {
        let name = l.s[0].as_str();
        if self.boss_call(g, name) {
            return;
        }
        if let Some(who) = name.strip_prefix("バトル参戦：") {
            if let Some(q) = GUESTS.iter().find(|q| q.0 == who) {
                self.add_guest(g, q.1, true);
            }
            return;
        }
        if name == "エフェクト再生：順番に" {
            // One hero after another is struck down (effect 2912, as the
            // unused sc_b_0460_2 has it).
            let up = self.heroes_up();
            if let Some(&k) = up.get(self.story.turn) {
                self.story.turn += 1;
                self.play(g, k, 2912, None);
            }
            return;
        }
        if let Some(n) = name.strip_prefix("エフェクト再生：").and_then(|n| n.parse::<i32>().ok()) {
            // The first three but Terra, whose own part comes later
            // (`Current.PlayEffectToPartyCommon`).
            let tina = self.named(g, 1, 1);
            for k in self.heroes_up().into_iter().filter(|&k| Some(k) != tina).take(3) {
                self.play(g, k, n, None);
            }
            return;
        }
        let (first, kefka) = (self.foes().next(), self.named(g, 1, 33));
        match name {
            "ティナ回想セットアップ" => self.story.memory = true,
            "HideBattleUI" => self.hide_ui = true,
            "ShowBattleUI" => {
                self.hide_ui = false;
                self.unstage();
            }
            "LB:バトル移行準備" => {
                if self.side_vars[0] >= 0 {
                    self.side_vars[0] = (self.foes_up().is_empty() && !self.heroes_up().is_empty()) as i32;
                }
            }
            "LB:画面揺れ再生" => self.story.trembles = true,
            "LB:画面揺れ停止" => self.story.trembles = false,
            "LB:プレイヤー消去" => self.story.party = Some((self.story.party.map_or(1.0, |p| p.0), 0.0)),
            "LB:プレイヤー表示" => self.story.party = Some((0.0, 1.0)),
            "LB:2戦目BGMリクエスト" => g.music_at(OTHER, 66, 0.5, 0.0),
            "LB:3戦目BGMリクエスト" => g.music_at(OTHER, 67, 0.5, 0.0),
            "LB:BGM変更" => g.music_at(OTHER, 68, 0.5, 0.0),
            "LB:ケフカ降臨" => self.kefka_descends(g),
            n if n.starts_with("LB:背景スクロールラウンド") => self.tower_scrolls(g, n),
            n if n.starts_with("LB:敵パーティラウンド") => {
                let k = round(n);
                self.next_round(g, ROUNDS[k].0);
                self.story.above = if k == 2 { 160.0 } else { 0.0 };
            }
            "ガウバトルモード設定" => self.gau_may_come(g),
            "とびこむで離脱" if self.story.leapt => self.gau_leaps(g),
            // Another formation for his first coming than for the later ones.
            "敵パーティをガウに" => self.change_foes(g, if g.s.flag(1, 126) { 523 } else { 522 }),
            "ガウ登場アニメ" => {
                if let Some(&k) = self.foes_up().first() {
                    self.play(g, k, 2088, None);
                    self.plays_done(g);
                }
            }
            "バトル加入：ガウ" | "メンバー加入：ガウ" => self.story.joins.push(12),
            "ガウ初回予約" => g.after_fight = Some("sc_e_0239".into()),
            "血塗られた盾" => self.cursed_shield(g),
            "シャドウ離脱抽選" => self.shadow_may_leave(g),
            "バトルでシャドウ離脱" => {
                if let Some(k) = self.named(g, 1, 4) {
                    self.units[k].away = true;
                }
                self.story.leaves.push(4);
            }
            "ゴエティア敵チェック" => self.goetia(),
            "プリン敵チェック" => self.flans(),
            "チェイサー消滅チェック" => {
                if self.foes().any(|i| !self.units[i].up()) {
                    self.side_vars[1] = 1;
                }
            }
            "オピニンクス時間計測開始" => {
                if self.story.since == 0.0 {
                    self.story.since = g.time as f64;
                }
            }
            "オピニンクス敵チェック" => self.opinicus(g),
            "StopAutoBattle" => g.auto_battle = false,
            "RemoveAllAct" => self.story.drop_acts = true,
            "状態異常解除：イベントバトル" => {
                self.plays_done(g);
                self.story.staged = true;
                for u in self.units.iter_mut().filter(|u| u.hero.is_some()) {
                    u.pose = "Default_00";
                }
            }
            "イベントバトル後見た目を状態異常に" => self.unstage(),
            "参戦待ち表示" => self.units.iter_mut().filter(|u| u.hero.is_some() && !u.gone).for_each(|u| u.away = false),
            "バトルイベント向き変更：右" => self.story.turned = true,
            "バトルイベント向き変更：左" | "バトルイベント向き変更：左(0460)" => self.story.turned = false,
            "ATBゲージ取得(sc_b_0036)" => self.story.gauges = self.atb.clone(),
            "ATBゲージ設定(sc_b_0036)" => {
                for (a, b) in self.atb.iter_mut().zip(std::mem::take(&mut self.story.gauges)) {
                    *a = b;
                }
            }
            "ATBリセット(ディッグアーマー)" => self.atb.iter_mut().for_each(|a| *a = 0.0),
            "ティナが魔法を使用したか" => self.side_vars[1] = self.story.casters.contains(&1) as i32,
            // Terra casts by herself once the fight would end without it
            // (3; the original's own moment is estimated).
            "イベントチェック：0036" if self.story.stage == 2 => self.side_vars[1] = 2,
            "イベントチェック：0036" => self.side_vars[1] = if self.foes_up().is_empty() && !self.heroes_up().is_empty() { 3 } else { 0 },
            "バルガスチェック" => self.side_vars[1] = self.story.stage,
            "バルガスで離脱" => self.vargas_blows(g),
            "オルトロス潜る" => {
                if let Some(k) = self.named(g, 2, 5) {
                    self.units[k].hidden = true;
                }
            }
            "ロックの変装チェック" => {
                self.side_vars[2] = if g.s.flag(1, 52) {
                    1
                } else if g.s.flag(1, 53) {
                    2
                } else {
                    0
                }
            }
            "ケフカファイナルアタックチェック" => self.side_vars[1] = self.foes_up().is_empty() as i32,
            "プレイヤーの状況で戦闘終了" => {
                if self.heroes_up().is_empty() {
                    (self.side_vars[0], self.side_vars[1]) = (-1, -1);
                }
            }
            "魔石化イベント用、ケフカの座標設定" => self.kefka_stands(g),
            "アビリティテキスト表示：0555" => {
                // The name of the move that comes next.
                if let Some(n) = self.side[self.side_pc..].iter().find(|n| n.op == "BattleAction") {
                    self.banner = g.d.ability_name(n.i[2]);
                }
            }
            "ケフカ歩く" => {
                // Three rounds of the walk; the script waits.
                let walk = ["WalkL_00", "WalkL_01", "WalkL_02", "WalkL_01"];
                self.kefka_acts(kefka, (0..13).map(|k| (k as f32 * KEFKA_STEP, walk[k % 4])).collect());
                self.rest(g, 1.8);
            }
            "ケフカ正面向く" => self.kefka_acts(kefka, vec![(0.0, "Default_01")]),
            "ケフカ笑う_0460" => {
                // Two pictures, 0.15 s each, eight times over; the script waits.
                self.kefka_acts(
                    first,
                    (0..16).map(|k| (k as f32 * KEFKA_STEP, if k % 2 == 0 { "Laugh_00" } else { "Laugh_01" })).chain([(2.4, "WalkL_01")]).collect(),
                );
                self.rest(g, 2.4);
            }
            "ケフカ指振り_0460" => {
                self.kefka_acts(first, vec![(0.0, "WalkR_01")]);
                self.story.wags = Some(0.0);
            }
            "ケフカ指振りのみ" => self.story.wags = Some(0.0),
            "ケフカ指振り終了_0460" => self.story.wags = None,
            "ケフカ驚く_0460" => self.kefka_acts(first, vec![(0.0, "SurpriseR_00"), (0.5, "Fall_00")]),
            // The backdrop's `_TintColor` is red with a weight of 0.7, multiplied.
            "バトル背景変更：0555" => self.story.dim = Some(dye::Dye { mul: [1.0, 0.3, 0.3, 1.0], ..dye::PLAIN }),
            "バトル背景元に戻す" => self.story.dim = None,
            "CheckTimerIsUsing" => self.side_vars[2] = g.s.timer.is_some() as i32,
            "FinishBattleByTimeOut" => self.side_vars[1] = g.s.timer.as_ref().is_some_and(|t| t.0 <= 0.0) as i32,
            "WaitBattleEndEnemyDisappear" => self.rest(g, 0.5),
            _ => {}
        }
    }
    /// Ultros at the falls' four places: his script says where he comes
    /// up next (9) and what he says there (8).
    pub(super) fn ultros_moves(&mut self, g: &mut Game) {
        let all: Vec<usize> = self.foes().collect();
        if let Some(&k) = all.iter().find(|&&k| !self.units[k].has(UNSEEN) && self.units[k].ai_vars[9] != 0 && self.units[k].up()) {
            let vars = self.units[k].ai_vars;
            (self.side_vars[1], self.side_vars[2], self.side_vars[3]) = (self.units[k].place + 1, vars[9], vars[8]);
            for &j in &all {
                let v = &mut self.units[j].ai_vars;
                (v[8], v[9]) = (0, 0);
            }
            if let Some(j) = self.named(g, 2, vars[9]) {
                let from = self.units[k].ai_vars;
                self.units[j].ai_vars[..11].copy_from_slice(&from[..11]);
            }
        }
    }
    pub(super) fn ultros_dives(&mut self) {
        self.story.goes_on = true;
        let seen = self.foes().find(|&k| !self.units[k].has(UNSEEN));
        if let Some(k) = seen {
            self.units[k].ai_vars[14] = 1;
            self.dive(k, UNSEEN, true);
        }
    }
    pub(super) fn ultros_surfaces(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 2, self.side_vars[2]) {
            self.dive(k, UNSEEN, false);
        }
        (self.side_vars[1], self.side_vars[2]) = (0, 0);
    }
    pub(super) fn ultros_speaks(&mut self, g: &mut Game) {
        self.story.goes_on = false;
        let seen = self.foes().find(|&k| !self.units[k].has(UNSEEN));
        if let Some(k) = seen {
            let say: &[i32] = match self.side_vars[3] {
                1 | 6 => &[1118],
                2 | 7 => &[1116, 1117],
                3 => &[1122],
                4 => &[1121],
                5 => &[1119, 1120],
                8 => &[1115],
                _ => &[],
            };
            for &ab in say {
                self.cast(g, k, ab, k, None);
            }
            self.units[k].ai_vars[8] = 0;
        }
    }
    pub(super) fn ultros_ends(&mut self, g: &mut Game) {
        let seen = self.foes().find(|&k| !self.units[k].has(UNSEEN) && self.units[k].hp <= 0);
        if let Some(k) = seen {
            if self.units[k].ai_vars[11] == 0 {
                for j in self.foes().collect::<Vec<_>>() {
                    self.units[j].ai_vars[11] = 1;
                }
                self.cast(g, k, 1123, k, None);
                self.cast(g, k, 1124, k, None);
                self.erase_foes();
            }
        }
    }
    /// Ifrit and Shiva take turns.
    pub(super) fn espers_swap(&mut self) {
        let all: Vec<usize> = self.foes().collect();
        let next = all.iter().copied().find(|&k| self.units[k].has(UNSEEN));
        let now = all.iter().copied().find(|&k| self.units[k].ai_vars[9] == 1 && self.units[k].up());
        if let (Some(n), Some(k)) = (next, now) {
            self.side_vars[2] = self.units[n].place + 1;
            for &j in &all {
                self.units[j].ai_vars[9] = 0;
            }
            self.dive(k, UNSEEN, true);
            self.story.goes_on = true;
            self.side_vars[1] = 1;
        }
    }
    pub(super) fn esper_appears(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 2, self.side_vars[2]) {
            self.dive(k, UNSEEN, false);
        }
        self.story.goes_on = false;
        (self.side_vars[1], self.side_vars[2]) = (0, 0);
    }
    /// The Air Force calls its bit once the laser is gone; the wave
    /// cannon tells the bit to go.
    pub(super) fn air_force(&mut self) {
        let laser = self.kind(326).iter().any(|&k| !self.units[k].up());
        if let Some(&k) = self.kind(276).first() {
            if self.units[k].ai_vars[8] == 1 {
                for b in self.kind(327) {
                    self.units[b].ai_vars[9] = 1;
                }
            }
            if laser && self.units[k].ai_vars[9] != 1 {
                self.units[k].ai_vars[9] = 1;
            }
        }
    }
    /// Curlax, Laragorn and Moebius (`CurlaxsBattle`). They count the blows
    /// they take together (3); at four each is ready for the Delta Attack (5),
    /// and whoever does it starts the count again for all. Once in the fight
    /// Laragorn runs away for half a minute, after the fourth blow (2) since a
    /// brother fell, and returns with all HP.
    pub(super) fn dream_brothers(&mut self, g: &mut Game) {
        let all: Vec<usize> = self.foes().filter(|&k| self.units[k].up()).collect();
        let ready = all.iter().filter(|&&k| self.units[k].ai_vars[5] == 1).count();
        let most = all.iter().map(|&k| self.units[k].ai_vars[3]).max().unwrap_or(0);
        for &k in &all {
            let v = &mut self.units[k].ai_vars;
            if most < 4 {
                if ready == 0 {
                    v[3] = most;
                }
            } else if ready == 0 {
                v[5] = 1;
            } else if ready < all.len() {
                (v[3], v[5]) = (0, 0);
            }
        }
        let Some(k) = self.kind(289).first().copied().filter(|&k| self.units[k].up() && self.units[k].ai_vars[10] != 1) else { return };
        let away = self.units[k].has(UNSEEN);
        if !away && self.units[k].ai_vars[2] >= 4 {
            self.banner = g.d.msg("E0901_01_529_b_01").to_string();
            self.wait(g, 1.5);
            self.banner.clear();
            self.units[k].ai_vars[2] = 0;
            self.dive(k, UNSEEN, true);
            self.story.awaited = true;
        }
        if self.held_for(289, self.units[k].has(UNSEEN)) >= 30.0 {
            self.dive(k, UNSEEN, false);
            self.held_for(289, false);
            self.story.awaited = false;
            self.banner = g.d.msg("E0901_01_529_b_02").to_string();
            self.wait(g, 1.5);
            self.banner.clear();
            let u = &mut self.units[k];
            (u.hp, u.ai_vars[10]) = (u.mhp, 1);
        }
    }
    /// Eighty seconds after the last Erebus Hidon may call them again.
    pub(super) fn hidon(&mut self) {
        let some = [295, 353, 354, 355].iter().any(|&m| self.kind(m).iter().any(|&k| self.units[k].up()));
        if let Some(&k) = self.kind(292).first() {
            if self.held_for(292, !some && self.units[k].ai_vars[9] != 1) > 80.0 {
                self.units[k].ai_vars[9] = 1;
            }
        }
    }
    /// The Presenter draws its head in after two blows, for 20 s.
    pub(super) fn presenter_hides(&mut self) {
        let head = self.kind(310).first().copied();
        if self.kind(258).iter().any(|&k| !self.units[k].up()) {
            self.side_vars[2] = 2;
        } else if head.is_some_and(|k| self.units[k].up() && self.units[k].ai_vars[1] >= 2) {
            self.side_vars[2] = 1;
        }
    }
    pub(super) fn presenter_shows(&mut self) {
        if self.held_for(310, true) >= 20.0 {
            self.held_for(310, false);
            if let Some(k) = self.kind(310).first().copied().filter(|&k| self.units[k].hp > 0) {
                self.units[k].ai_vars[1] = 0;
                self.side_vars[2] = 3;
            }
        }
    }
    pub(super) fn presenter_falls(&mut self) {
        let all: Vec<usize> = self.kind(310).into_iter().chain(self.kind(258)).collect();
        if all.iter().any(|&k| self.units[k].hp <= 0) {
            for k in all {
                if self.units[k].hidden {
                    self.dive(k, UNSEEN, false);
                }
            }
        }
    }
    /// The painting's two faces; one falls, both fall.
    pub(super) fn painting_turns(&mut self, g: &mut Game) {
        let all: Vec<usize> = self.foes().collect();
        if let Some(k) = all.iter().copied().find(|&k| !self.units[k].hidden && self.units[k].hp <= 0) {
            if self.units[k].ai_vars[5] == 0 {
                self.units[k].ai_vars[5] = 1;
                self.cast(g, k, 1164, k, None);
                self.cast(g, k, 1165, k, None);
                self.erase_foes();
            }
        } else if let (Some(k), Some(n)) = (all.iter().copied().find(|&k| self.units[k].ai_vars[9] == 1), all.iter().copied().find(|&k| self.units[k].hidden)) {
            self.units[k].ai_vars[9] = 0;
            self.units[n].ai_vars[3] = self.units[k].ai_vars[3];
            let ((x, y), (nx, ny)) = ((self.units[k].x, self.units[k].y), (self.units[n].x, self.units[n].y));
            self.cast(g, k, if self.units[k].monster == 329 { 1108 } else { 1107 }, k, None);
            self.dive(k, TURNED_AWAY, true);
            self.dive(n, TURNED_AWAY, false);
            (self.units[k].x, self.units[k].y, self.units[n].x, self.units[n].y) = (nx, ny, x, y);
        }
    }
    pub(super) fn fiend_counters(&mut self, g: &mut Game) {
        for k in self.kind(296) {
            if self.units[k].ai_vars[9] == 1 && self.units[k].up() {
                self.units[k].ai_vars[9] = 0;
                for ab in [1056, 733, 1155] {
                    self.cast(g, k, ab, k, None);
                }
            }
        }
    }
    /// Neraffa: Doom for everyone at the start.
    pub(super) fn neraffa_dooms(&mut self, g: &mut Game) {
        if let Some(k) = self.kind(281).into_iter().find(|&k| self.units[k].up() && self.units[k].ai_vars[7] == 0) {
            self.cast(g, k, 1163, k, None);
            self.units[k].ai_vars[7] = 1;
            for h in self.heroes_up() {
                self.cast(g, k, 140, h, None);
            }
        }
    }
    /// Deathgaze keeps its wounds from one meeting to the next.
    pub(super) fn deathgaze_returns(&mut self, g: &mut Game) {
        let hp = g.s.svars.get(3).copied().unwrap_or(0);
        if hp > 0 {
            for k in self.kind(286) {
                self.units[k].hp = hp.min(self.units[k].mhp);
            }
        }
    }
    pub(super) fn deathgaze_leaves(&mut self, g: &mut Game) {
        if let Some(&k) = self.kind(286).first() {
            if g.s.svars.len() < 4 {
                g.s.svars.resize(4, 0);
            }
            g.s.svars[3] = self.units[k].hp;
        }
    }
    /// A ghost that possessed someone, or fell, is gone for good.
    pub(super) fn ghosts_leave(&mut self, g: &mut Game) {
        for k in self.heroes().collect::<Vec<_>>() {
            let cid = g.s.party[self.units[k].hero.unwrap()].cid;
            if matches!(cid, 17 | 18) && !self.units[k].up() {
                self.story.leaves.push(cid);
            }
        }
    }
    /// The Soul Savers are up again a while after both have fallen.
    pub(super) fn soul_savers(&mut self) {
        let two = self.kind(360);
        let down = two.iter().all(|&k| !self.units[k].up()) && self.kind(291).iter().any(|&k| self.units[k].up());
        if self.held_for(360, down) >= SOULS_SECS {
            for k in two {
                self.rise_again(k);
            }
            self.held_for(360, false);
        }
    }
    /// The second Behemoth King falls on them from behind.
    pub(super) fn second_king(&mut self, g: &mut Game) {
        let Some(k) = self.kind(282).first().copied() else { return };
        if self.units[k].up() {
            self.story.goes_on = true;
        } else if self.kind(128).is_empty() && !self.heroes_up().is_empty() {
            self.rest(g, 1.0);
            self.cast(g, k, 1188, k, None);
            self.story.turned = true;
            self.cast(g, k, 1189, k, None);
            self.story.turned = false;
            self.units[k].gone = true;
            // It becomes a back attack (`KingBehemahInBattle`): they
            // slide across, turn, and it stands behind them. The
            // rows stay as they were.
            self.six_cross(g);
            self.add_foe(g, 128, 6);
            self.story.goes_on = false;
        }
    }
    /// A free tentacle takes someone who is slowed; it lets go after
    /// half a minute or when it falls.
    pub(super) fn tentacles(&mut self, g: &mut Game) {
        let arms = [284, 317, 318, 319];
        for (a, h, since) in std::mem::take(&mut self.story.held_by) {
            if self.units[a].up() && self.units[h].up() && self.clock - since < 30.0 {
                self.story.held_by.push((a, h, since));
                continue;
            }
            if self.units[a].up() {
                self.cast(g, a, 356, h, None);
            }
            self.units[a].ai_vars[7] = 0;
            self.units[h].cond.retain(|c| c.0 != GRIPPED);
        }
        let free: Vec<usize> =
            self.foes_up().into_iter().filter(|&a| arms.contains(&self.units[a].monster) && !self.story.held_by.iter().any(|b| b.0 == a)).collect();
        let slow: Vec<usize> = self.heroes_up().into_iter().filter(|&h| self.units[h].has(SLOWED) && !self.units[h].has(GRIPPED)).collect();
        if let (false, Some(&h)) = (free.is_empty(), slow.first()) {
            let a = free[g.rng.range(0, free.len() as i32 - 1) as usize];
            self.cast(g, a, 337, h, None);
            if self.units[h].has(GRIPPED) {
                self.units[a].ai_vars[7] = 1;
                self.units[a].ai_vars[3] = self.units[h].hero.map_or(0, |p| g.s.party[p].cid);
                self.story.held_by.push((a, h, self.clock));
            }
        }
    }
    pub(super) fn kefka_descends(&mut self, g: &mut Game) {
        let (from, secs) = (self.story.above, 8.0);
        let mut t = 0.0;
        while t < secs {
            t += g.dt;
            self.story.above = from * (1.0 - (t / secs).min(1.0));
            self.draw(g);
            g.end_frame();
        }
        self.story.above = 0.0;
    }
    pub(super) fn tower_scrolls(&mut self, g: &mut Game, n: &str) {
        let (_, to, secs) = ROUNDS[round(n)];
        let from = self.story.view.unwrap_or(to);
        let mut t = 0.0;
        while t < secs {
            t += g.dt;
            self.story.view = Some(from + (to - from) * (t / secs).min(1.0));
            self.draw(g);
            g.end_frame();
        }
    }
    /// The rules below are read from the original's own functions
    /// (MECHANICS.md, "The Veldt and Gau").
    pub(super) fn gau_may_come(&mut self, g: &mut Game) {
        self.story.prey.clear();
        let met = g.s.party.iter().chain(&g.s.reserve).any(|c| c.cid == 12);
        if !met || !g.on_veldt() {
        } else if g.s.party.iter().any(|c| c.cid == 12) {
            self.side_vars[2] = 1;
        } else if !matches!(self.opening, 2 | 4 | 5) && g.s.party.len() < 4 && g.rng.range(0, 99) < 70 {
            self.story.prey = self.foes().map(|i| self.units[i].monster).collect();
            self.side_vars[2] = 2;
        }
    }
    pub(super) fn gau_leaps(&mut self, g: &mut Game) {
        let prey: Vec<i32> = self.foes().map(|i| self.units[i].monster).collect();
        g.s.learn_rages(&g.d, &prey);
        if let Some(k) = self.named(g, 1, 12) {
            self.units[k].away = true;
        }
        self.story.leaves.push(12);
        self.side_vars[0] = -1;
    }
    pub(super) fn cursed_shield(&mut self, g: &mut Game) {
        for p in 0..g.s.party.len() {
            let Some(k) = g.s.party[p].gear.iter().position(|&e| e == 213) else { continue };
            g.s.shield_wins += 1;
            if g.s.shield_wins >= 256 {
                g.s.shield_wins = 0;
                g.s.party[p].gear[k] = 214;
                self.side_vars[1] = -1;
            }
        }
    }
    pub(super) fn shadow_may_leave(&mut self, g: &mut Game) {
        let now = [(97, 108), (123, 125), (147, 158)].iter().any(|&(a, b)| g.s.flag(1, a) && !g.s.flag(1, b));
        let him = self.named(g, 1, 4).filter(|&k| self.units[k].up());
        if now && him.is_some() && !g.on_veldt() && g.s.party.len() > 1 && !matches!(self.opening, 2 | 4 | 5) && g.rng.range(0, 99) < 1 {
            self.side_vars[3] = 1;
        }
    }
    /// While a Goetia stands, the others know it by their 15th number.
    pub(super) fn goetia(&mut self) {
        let stands = self.foes_up().iter().any(|&i| self.units[i].monster == 116) as i32;
        for i in self.foes().collect::<Vec<_>>() {
            if self.units[i].monster == 210 {
                self.units[i].ai_vars[14] = stands;
            }
        }
    }
    /// The flan's place says what comes when it falls.
    pub(super) fn flans(&mut self) {
        if self.side_vars[0] == 0 {
            if let Some(p) = self.foes_up().iter().map(|&i| self.units[i].place + 1).max() {
                self.side_vars[5] = p;
            }
        } else if matches!(self.side_vars[5], 5 | 6 | 8) {
            self.side_vars[3] = std::mem::take(&mut self.side_vars[5]);
            self.side_vars[0] = 0;
        }
    }
    pub(super) fn opinicus(&mut self, g: &mut Game) {
        self.side_vars[3] = 0;
        if self.side_vars[4] != 1 && self.side_vars[0] != 0 && !self.heroes_up().is_empty() {
            let rate = super::six_time::gauge_pace(g) as f64;
            if (g.time as f64 - self.story.since) * rate < 70.0 {
                let last = if self.side_vars[5] == 0 { 1 } else { self.side_vars[5] };
                let left: Vec<i32> = [1, 2, 4, 7, 8].into_iter().filter(|&n| n != last).collect();
                self.side_vars[5] = left[g.rng.range(0, 3) as usize];
                self.side_vars[3] = self.side_vars[5];
            } else {
                self.side_vars[3] = 10;
                self.side_vars[4] = 1;
            }
        }
    }
    pub(super) fn vargas_blows(&mut self, g: &mut Game) {
        // Vargas blows the others away: only Sabin fights on.
        for k in self.heroes().collect::<Vec<_>>() {
            if g.s.party[self.units[k].hero.unwrap()].cid != 6 {
                (self.units[k].gone, self.units[k].away) = (true, true);
            }
        }
    }
    /// He stands lower than the party's first does (252, 120 in the
    /// original) and takes in the espers' fire.
    pub(super) fn kefka_stands(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 1, 33) {
            let u = &mut self.units[k];
            (u.x, u.y, u.pose) = (252, 120, "Idle_00");
            u.absorb.push(1);
            self.story.home[k] = (252, 120);
        }
    }
}
