//! FFVI's battle scripts beside a fight (`monster_party.script_name`, files
//! `ai/sc_b_*.json`): the talk, moves and turns of the story's fights.  A
//! part of the battle, so that it can reach into it.
use super::*;
use crate::battle::story_plays::Play;
use crate::draw::dye;
use crate::fx::Deed;
use crate::note;

/// The SysCalls run here, and those that change nothing in ours (`QUIET`).
/// A script with any other (a boss's own checks) is left alone as a whole:
/// half a script could keep a fight from ever ending.
const CALLS: &[&str] = &[
    "HideBattleUI",
    "ShowBattleUI",
    "PauseEscapeManipulate",
    "ResumeEscapeManipulate",
    "StopAutoBattle",
    "RemoveAllAct",
    "ティナ回想セットアップ",
    "ティナ回想終了",
    "sc_b_0036のバトル起動",
    "ティナが魔法を使用したか",
    "イベントチェック：0036",
    "状態異常解除：イベントバトル",
    "ATBゲージ取得(sc_b_0036)",
    "ATBゲージ設定(sc_b_0036)",
    "イベントバトル後見た目を状態異常に",
    "バルガスチェック",
    "参戦待ち表示",
    "バトルイベント向き変更：右",
    "バトルイベント向き変更：左",
    "バトルイベント向き変更：左(0460)",
    "バルガスで離脱",
    "オルトロス潜る",
    "ロックの変装チェック",
    "ATBリセット(ディッグアーマー)",
    "ケフカファイナルアタックチェック",
    "エフェクト再生：順番に",
    "プレイヤーの状況で戦闘終了",
    "アビリティテキスト表示：0555",
    "ケフカ歩く",
    "ケフカ正面向く",
    "バトル背景変更：0555",
    "バトル背景元に戻す",
    "LB:バトル移行準備",
    "LB:画面揺れ再生",
    "LB:画面揺れ停止",
    "LB:プレイヤー消去",
    "LB:プレイヤー表示",
    "LB:2戦目BGMリクエスト",
    "LB:3戦目BGMリクエスト",
    "LB:BGM変更",
    "LB:背景スクロールラウンド2",
    "LB:背景スクロールラウンド3",
    "LB:背景スクロールラウンド4",
    "LB:敵パーティラウンド2",
    "LB:敵パーティラウンド3",
    "LB:敵パーティラウンド4",
    "LB:ケフカ降臨",
    "ガウバトルモード設定",
    "とびこむで離脱",
    "敵パーティをガウに",
    "ガウ登場アニメ",
    "バトル加入：ガウ",
    "ガウ初回予約",
    "メンバー加入：ガウ",
    "血塗られた盾",
    "シャドウ離脱抽選",
    "バトルでシャドウ離脱",
    "ゴエティア敵チェック",
    "プリン敵チェック",
    "チェイサー消滅チェック",
    "オピニンクス時間計測開始",
    "オピニンクス敵チェック",
    "オルトロスバトル終了時処理",
    "オルトロス移動チェック",
    "オルトロス移動アクションOut",
    "オルトロス移動アクションIn",
    "オルトロス移動後処理",
    "イフリート・シヴァ移動チェック",
    "イフリート・シヴァ出現アクション",
    "No128戦復活可能チェック",
    "インフェルノ敵チェック",
    "エアフォース生存チェック",
    "ヒドゥン敵チェック",
    "夢の三兄弟バトル",
    "プレゼンター死亡チェック",
    "プレゼンター頭非表示チェック",
    "プレゼンター頭表示チェック",
    "ResetATBGaugeAllEnemy",
    "チャダルヌーク切り替え処理",
    "魔神のカウンター処理",
    "ネラパ死の宣告",
    "デスゲイズHP設定",
    "デスゲイズHP保存",
    "狂信者の塔状態異常付与",
    "とりつくで離脱",
    "しょくしゅバトル",
    "フンババブレスで離脱",
    "ソウルセイバーチェック",
    "敵バトル行動：ヒューリー",
    "キングベヒーモス乱入",
    "魔列車逃走アニメーション開始",
    "ケフカ笑う_0460",
    "ケフカ指振り_0460",
    "ケフカ指振り終了_0460",
    "ケフカ驚く_0460",
    "ケフカ指振りのみ",
    "WaitBattleEndEnemyDisappear",
    "CheckTimerIsUsing",
    "FinishBattleByTimeOut",
    "魔石化イベント用、ケフカの座標設定",
];
const QUIET: &[&str] = &[
    "プレイヤーサイドZ値変更",
    "プレイヤーサイドZ値戻す",
    "プレイヤーZ値変更：0036",
    "プレイヤーZ値変更：0055",
    "プレイヤーZ値変更：0065ティナ",
    "プレイヤーZ値変更：0065",
    "プレイヤーZ値変更：0555",
    "ケフカZ値変更：0555",
    "プレイヤー重なり順変更：0547_リルム",
    "プレイヤー重なり順変更：0547",
    "空のテキストウィンドウ表示",
    "ティナダウン0036",
    "ティナ起き上がる0036",
    "マッシュIdle00",
    "図鑑登録：バルガス",
    "図鑑登録：オルトロス(幻獣の洞窟)",
    "バトルデータ保存：sc_b_0055",
    "ロック変装",
    "商人・兵士回復",
    "シャドウ追いかける",
    "ティナトランス解除",
    "ティナトランス再開",
    "タイマー一時停止",
    "全滅でタイマー停止",
    "LB:バトル行動データ保存",
    "LB:バトル行動データ保存解除",
    "LB:バトル行動データ復元",
    "LB:死の宣告解除",
    "LB:プレイヤーパーティ変更",
    // Empty in the original as well.
    "トンベリ移動初期処理",
    "トンベリ移動チェック",
    "インフェルノ敵初期処理",
    // Places are kept by the foes themselves here.
    "ソウルセイバー座標保存",
];

/// How long Kefka holds each picture of a laugh, a wag and a step.
pub(super) const KEFKA_STEP: f32 = 0.15;
/// What a battle script has going on.
#[derive(Default)]
pub struct Story {
    pub plays: Vec<Play>,
    /// Where everyone stood when the fight began.
    pub(super) home: Vec<(i32, i32)>,
    /// The scene has the heroes: they look as told, whatever ails them.
    pub staged: bool,
    /// Standing the other way round.
    pub turned: bool,
    /// BattlePause: no time passes at the script's waits.
    pub(super) held: bool,
    /// Ended by the script: 1 keeping what happened, 2 without a trace.
    pub forced: u8,
    /// The end was told to the script once already.
    pub(super) told: bool,
    /// Orders given are to be forgotten.
    pub drop_acts: bool,
    /// What the script last put into its second number (Vargas's stages).
    pub(super) stage: i32,
    pub(super) gauges: Vec<f32>,
    /// Who has used magic.
    pub casters: Vec<i32>,
    /// Characters brought in, at the end of the party.
    pub guests: Vec<i32>,
    /// Who the next one-by-one effect hits.
    pub(super) turn: usize,
    /// The party's shade over the fight (FadeOut): colour, how far.
    pub shade: (u32, f32),
    pub started: bool,
    /// BattleEndEnabled off: the last foe's fall doesn't end the fight.
    pub(super) goes_on: bool,
    /// Someone ran away and will be back: with nobody else left the fight
    /// waits (condition type 625 is no `game_over_target`).
    pub(super) awaited: bool,
    /// The top row of a tall backdrop on the original's screen (216 rows),
    /// and whether it trembles.
    pub view: Option<f32>,
    pub trembles: bool,
    /// Terra's memory: all yellow, and the heroes' window empty.
    pub memory: bool,
    /// How clear the heroes are, and where that is heading.
    pub party: Option<(f32, f32)>,
    /// How far a foe still hangs above its place (Kefka coming down).
    pub above: f32,
    /// How the sky is coloured from now on.
    pub dim: Option<dye::Dye>,
    /// The colour an effect left on someone, until another takes over.
    pub worn: Vec<(usize, [f32; 4])>,
    /// Gau has leapt, and whose ways he takes with him.
    pub leapt: bool,
    pub prey: Vec<i32>,
    /// Who leaves the party and who joins it once the fight is over.
    pub leaves: Vec<i32>,
    pub joins: Vec<i32>,
    /// Clocks of the script's own, by the monster they are for.
    pub(super) clocks: Vec<(i32, f32)>,
    /// Whom a tentacle holds: tentacle, hero, since when.
    pub(super) held_by: Vec<(usize, usize, f32)>,
    /// The party runs all through the fight (from the Phantom Train).
    pub runs: bool,
    /// Who a breath has carried off (Humbaba's).
    pub blown: Vec<i32>,
    /// When the script began to count the time.
    pub(super) since: f64,
    /// How long Kefka has been wagging his finger.
    pub(super) wags: Option<f32>,
}

/// Which round a call of the last fight names, counted from its second.
pub(super) fn round(name: &str) -> usize {
    name.chars().last().and_then(|c| c.to_digit(10)).map_or(0, |d| (d as usize).saturating_sub(2).min(2))
}

/// The lines of a battle script, or none when it holds a call not run here.
pub fn load(g: &Game, name: &str) -> Vec<Line> {
    let Some(v) = std::fs::read(crate::base::games::resolve(&g.d.root.join("ai").join(format!("{name}.json"))))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return Vec::new();
    };
    let nums = |o: &serde_json::Value, k: &str| -> Vec<f64> { o[k].as_array().into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect() };
    let mut out = Vec::new();
    for m in v["Mnemonics"].as_array().into_iter().flatten() {
        let o = &m["operands"];
        let mut i: Vec<i32> = nums(o, "iValues").iter().map(|&x| x as i32).collect();
        let mut r: Vec<f32> = nums(o, "rValues").iter().map(|&x| x as f32).collect();
        let mut s: Vec<String> = o["sValues"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        i.resize(8, 0);
        r.resize(8, 0.0);
        s.resize(8, String::new());
        let op = m["mnemonic"].as_str().unwrap_or("").to_string();
        let c = s[0].as_str();
        let known = op != "SysCall" || CALLS.contains(&c) || QUIET.contains(&c) || c.starts_with("バトル参戦：") || c.starts_with("エフェクト再生：");
        if !known {
            note!(tour: "tour: battle script {name} left alone ({op} {c})");
            return Vec::new();
        }
        out.push(Line { op, i, r, s });
    }
    out
}

/// Kefka at the very last.
const KEFKA: i32 = 299;

/// Kefka at the last hangs in the air, and his end is one of its own.
pub(super) fn last_kefka(rules: Rules, u: &Unit) -> bool {
    rules == Rules::Six && u.monster == KEFKA
}

impl Battle {
    /// The fight's own battle script.  Without one, FFVI's first magic of
    /// Terra's can still come up (ScenarioFlag1 25, script `none`).
    pub(super) fn side_script(&self, g: &Game) -> Vec<Line> {
        let id = g.d.i("monster_party", self.formation, "script_name");
        let name = g.d.s("script", id, "script_name").to_lowercase();
        if id == 0 || name.is_empty() || name == "none" || name == "sc_b_none" {
            let first_magic = g.s.flag(1, 25) && g.s.party.iter().any(|c| c.cid == 1);
            return if first_magic { load(g, "sc_b_0036") } else { Vec::new() };
        }
        load(g, &name)
    }
    /// Before the fight is shown: up to WaitToBattleStart.
    pub(super) fn side_start(&mut self, g: &mut Game) {
        self.side = self.side_script(g);
        self.story.home = self.units.iter().map(|u| (u.x, u.y)).collect();
        self.speed = 1.5;
        self.side_pass(g);
        self.story.started = true;
    }
    /// The script holds back the end of the fight.
    pub(super) fn story_goes_on(&self) -> bool {
        (self.story.goes_on || self.story.awaited) && self.side_on()
    }
    fn side_on(&self) -> bool {
        self.side_pc < self.side.len()
    }
    /// One side is down, or the script has ended the fight: what comes of it.
    /// `None` when the fight goes on after all.
    pub(super) fn side_over(&mut self, g: &mut Game) -> Option<Outcome> {
        let down = |b: &Battle| b.heroes_up().is_empty() || b.foes_up().is_empty() && !b.story.awaited;
        if self.side_on() && down(self) && !self.story.told && self.story.forced == 0 {
            // First the scene that waits for this moment, then the end.
            self.story.told = true;
            self.side_vars[0] = 0;
            self.side_pass(g);
            for _ in 0..6 {
                if !self.side_on() || !down(self) || self.story.forced > 0 {
                    break;
                }
                self.side_vars[0] = 1;
                self.side_pass(g);
            }
            if !down(self) {
                self.story.told = false;
            }
        }
        (self.story.forced > 0).then_some(Outcome::Won)
    }
    /// Real seconds going by, with the picture running.
    pub(super) fn rest(&mut self, g: &mut Game, secs: f32) {
        let mut t = 0.0;
        while t < secs {
            self.draw(g);
            g.end_frame();
            t += g.dt;
        }
    }
    /// Brings a character into the fight, beside the party.
    pub(super) fn add_guest(&mut self, g: &mut Game, cid: i32, hidden: bool) {
        if g.s.party.iter().any(|c| c.cid == cid) {
            return;
        }
        let c = match g.s.reserve.iter().find(|c| c.cid == cid) {
            Some(c) => c.clone(),
            None => g.s.fresh(&g.d, cid),
        };
        let i = g.s.party.len();
        let mut u = hero_unit(&g.d, &c, i);
        (u.w, u.h) = (24, 30);
        u.away = hidden;
        self.units.push(u);
        let last = self.units.len() - 1;
        self.six_stand(i, i + 1, last);
        // Beside someone in armor they ride in too, from below the display to
        // nearer the foes (`InBattleMoveSetting`: 40 right, 160 down of their
        // place, to 50 left, 20 down; log of tests/cases/ff6/scene-flashback).
        if self.mech.is_some() {
            const RIDE_IN: f32 = 1.25;
            const STEP: f32 = 0.24;
            self.units[last].x -= 50;
            self.units[last].y += 20;
            let walk = [25, 26, 27, 26, 25].into_iter().enumerate().map(|(n, m)| Deed::pose(n as f32 * STEP, m));
            let deeds: Vec<Deed> = std::iter::once(Deed::arrive(RIDE_IN, [90.0, -140.0])).chain(walk).chain([Deed::pose(RIDE_IN, 0)]).collect();
            let n = deeds.len();
            self.story.plays.push(Play {
                who: last,
                show: None,
                t: 0.0,
                deeds,
                began: vec![None; n],
                done: vec![false; n],
                target: None,
                act: false,
                way: 1.0,
            });
        }
        self.story.home.push((self.units[last].x, self.units[last].y));
        let n = g.d.char_asset(c.cid, c.job).map_or(String::new(), |i| g.d.s("character_asset", i, "asset_name").to_string());
        self.sheets.push(g.sheets.get(&n));
        self.last.push(Act::Nothing);
        self.said.push(String::new());
        g.s.party.push(c);
        self.story.guests.push(cid);
    }
    /// One more foe, at a place of the formation (1 to 9).
    pub(super) fn add_foe(&mut self, g: &mut Game, monster: i32, place: i32) {
        let d = &g.d;
        let mut u = monster_unit(d, monster);
        let pic = monster_picture(d, monster).unwrap_or_else(|| Img::new(32, 32));
        u.sprite = self.pics.len();
        u.place = place - 1;
        (u.w, u.h) = (pic.w, pic.h);
        // It comes up as the fallen ones went (`estimated`).
        u.fade = 0.0;
        self.shadows.push(ground_shadow(&pic));
        self.pics.push(pic);
        self.units.push(u);
        let last = self.units.len() - 1;
        self.six_foe_stands(&g.d, last);
        self.story.home.push((self.units[last].x, self.units[last].y));
        self.atb.push(0.0);
        self.cast_at.push(0.0);
        g.expect_effects(&self.units);
    }
    /// Another formation in place of the foes; the heroes stay as they are.
    pub(super) fn change_foes(&mut self, g: &mut Game, formation: i32) {
        self.let_go();
        let new = Battle::new(g, formation, 50);
        let heroes: Vec<(Unit, f32)> = self.heroes().map(|i| (self.units[i].clone(), self.atb.get(i).copied().unwrap_or(0.0))).collect();
        self.units = new.units.into_iter().filter(|u| u.hero.is_none()).collect();
        self.atb = vec![0.0; self.units.len()];
        for (u, t) in heroes {
            self.units.push(u);
            self.atb.push(t);
        }
        (self.pics, self.shadows) = (new.pics, new.shadows);
        self.formation = formation;
        self.story.home = self.units.iter().map(|u| (u.x, u.y)).collect();
        self.story.plays.clear();
        // Orders given to the old line-up (auto battle, Mimic) point at
        // places that may be gone.
        self.last.fill(Act::Nothing);
        (self.last_hero, self.aim, self.struck, self.dog) = (None, None, None, None);
        self.story.drop_acts = true;
        self.story.told = false;
        (self.show, self.active) = (None, None);
        (self.marks, self.pops, self.extra, self.twin, self.auto) = Default::default();
        self.cast_at = vec![0.0; self.units.len()];
    }
    /// The next foes of the last fight; those who fell make room for the
    /// next who wait, and the rest close up (seen in the original).
    pub(super) fn next_round(&mut self, g: &mut Game, formation: i32) {
        self.let_go();
        self.keep(g);
        let order: Vec<usize> = (0..g.s.party.len()).collect();
        let stand: Vec<usize> = order.iter().copied().filter(|&p| self.heroes().any(|i| self.units[i].hero == Some(p) && self.units[i].up())).collect();
        let old: Vec<(i32, Unit, f32)> = stand
            .iter()
            .filter_map(|&p| {
                self.heroes()
                    .find(|&i| self.units[i].hero == Some(p))
                    .map(|i| (g.s.party[p].cid, self.units[i].clone(), self.atb.get(i).copied().unwrap_or(0.0)))
            })
            .collect();
        let mut party = Vec::new();
        let mut fell = Vec::new();
        for (p, c) in std::mem::take(&mut g.s.party).into_iter().enumerate() {
            if stand.contains(&p) {
                party.push(c)
            } else {
                fell.push(c)
            }
        }
        while party.len() < 4 {
            let Some(k) = g.s.reserve.iter().position(|c| c.hp > 0 && !g.s.away.contains(&c.cid) && c.cid <= 14) else { break };
            party.push(g.s.reserve.remove(k));
        }
        g.s.party = party;
        g.s.reserve.extend(fell);
        let new = Battle::new(g, formation, 50);
        let n = new.units.len();
        (self.units, self.pics, self.shadows, self.sheets) = (new.units, new.pics, new.shadows, new.sheets);
        (self.last, self.said) = (new.last, new.said);
        self.formation = formation;
        self.flags = g.d.battle_flags(formation);
        for i in 0..n {
            let Some(p) = self.units[i].hero else { continue };
            let cid = g.s.party[p].cid;
            if let Some((_, was, _)) = old.iter().find(|o| o.0 == cid) {
                let (x, y) = (self.units[i].x, self.units[i].y);
                self.units[i] = Unit { x, y, hero: Some(p), pose: "Default_00", defending: false, ..was.clone() };
            }
        }
        self.story.home = self.units.iter().map(|u| (u.x, u.y)).collect();
        self.story.plays.clear();
        // Orders given to the old line-up (auto battle, Mimic) point at
        // places that may be gone.
        self.last.fill(Act::Nothing);
        (self.last_hero, self.aim, self.struck, self.dog) = (None, None, None, None);
        self.story.drop_acts = true;
        (self.show, self.active) = (None, None);
        (self.marks, self.pops, self.extra, self.twin, self.auto) = Default::default();
        self.summoned.clear();
        let gauges: Vec<f32> = (0..n).map(|i| self.units[i].hero.and_then(|p| old.iter().find(|o| o.0 == g.s.party[p].cid)).map_or(0.0, |o| o.2)).collect();
        self.atb = gauges;
        self.cast_at = vec![0.0; n];
    }
    pub(super) fn unstage(&mut self) {
        self.story.staged = false;
        self.story.turned = false;
        for u in self.units.iter_mut().filter(|u| u.hero.is_some()) {
            u.pose = "Default_00";
            u.flip = false;
        }
    }
    /// Runs the battle script from where it stopped to its next SyncBattleAI,
    /// where its loop waits for the fight: at the start, after each move and
    /// now and then in between.  Its first number is 0 there while the fight
    /// goes on and 1 once a side is down.
    pub(super) fn side_pass(&mut self, g: &mut Game) {
        let mut steps = 0;
        while self.side_on() && steps < 5000 && self.story.forced == 0 {
            steps += 1;
            let l = self.side[self.side_pc].clone();
            self.side_pc += 1;
            let var = |k: i32| (k.clamp(0, 15)) as usize;
            if self.story.started && !matches!(l.op.as_str(), "Nop" | "Blank" | "Branch" | "SyncBattleAI" | "Jump" | "Call" | "Return") {
                crate::base::trace::event("fight", &format!("{} {} {:?}", l.op, l.s[0], &l.i[..5]));
                note!(trace: "  side {} {} {} {:?}", self.side_pc - 1, l.op, l.s[0], &l.i[..5]);
            }
            match l.op.as_str() {
                "WaitToBattleStart" if !self.story.started => return,
                "SyncBattleAI" => {
                    if self.story.held && !self.heroes_up().is_empty() && !self.foes_up().is_empty() {
                        // The fight stands still: straight on to the scene.
                        self.rest(g, 0.001);
                        self.side_vars[0] = 0;
                        if steps > 300 {
                            self.story.held = false;
                        }
                        continue;
                    }
                    self.side_vars[0] = 0;
                    self.set_told();
                    return;
                }
                "Exit" => self.side_pc = self.side.len(),
                "Call" => {
                    self.side_calls.push(self.side_pc);
                    self.side_pc = l.i[0].max(0) as usize;
                }
                "Return" => match self.side_calls.pop() {
                    Some(b) => self.side_pc = b,
                    None => self.side_pc = self.side.len(),
                },
                "Jump" => self.side_pc = l.i[0].max(0) as usize,
                "Branch" => {
                    let a = match l.s[0].as_str() {
                        "ScriptLocalVariable" => self.side_vars[var(l.i[0])],
                        "ScenarioVariable" => g.s.svars.get(l.i[0].max(0) as usize).copied().unwrap_or(0),
                        f => {
                            let (list, n) = crate::script::flag_key(f, l.i[0]);
                            g.s.flag(list, n) as i32
                        }
                    };
                    if compare(a, &l.s[1], l.i[1]) {
                        self.side_pc = l.i[2].max(0) as usize;
                    }
                }
                "Calc" => {
                    let k = var(l.i[0]);
                    let v = match l.s[2].as_str() {
                        "ScriptLocalVariable" => self.side_vars[var(l.i[1])],
                        "ScenarioVariable" => g.s.svars.get(l.i[1].max(0) as usize).copied().unwrap_or(0),
                        _ => l.i[1],
                    };
                    self.side_vars[k] = match l.s[1].as_str() {
                        "＋" => self.side_vars[k] + v,
                        "－" => self.side_vars[k] - v,
                        _ => v,
                    };
                    if k == 1 {
                        self.story.stage = self.side_vars[1];
                    }
                }
                "SetFlag" => {
                    g.s.flags.insert(crate::script::flag_key(&l.s[0], l.i[0]));
                }
                "ResetFlag" => {
                    g.s.flags.remove(&crate::script::flag_key(&l.s[0], l.i[0]));
                }
                // One who has fled has no stage to tell: the script's own "done"
                // mark stands, and it ends.
                "BattleAddEnemy" => self.add_foe(g, l.i[0], l.i[1]),
                "GetEnemyMode" => match self.named(g, 2, l.i[0]) {
                    Some(k) if self.units[k].gone => {}
                    k => self.side_vars[1] = k.map_or(0, |k| self.units[k].ai_mode),
                },
                "BattlePause" => self.story.held = l.i[0] != 0,
                "Wait" => self.rest(g, l.r[0]),
                "PlaySE" => g.se_how(l.i[0], l.i[2], crate::device::audio::How { fade: l.r[0], seek: l.r[1], side: 0.0 }),
                "StopSE" => g.mixer().lock().unwrap().stop_se(l.i[0], l.r[0]),
                "StopEnvSe" => g.end_place_sound(channel(l.i[0]), l.r[0]),
                "PlayBGM" => g.music_at(channel(l.i[2]), l.i[0], l.r[0], l.r[1]),
                // Until the tune that plays once is over.
                "SyncBGM" => {
                    for _ in 0..60 * 40 {
                        if g.tune_over(channel(l.i[0])) {
                            break;
                        }
                        self.rest(g, 0.001);
                    }
                }
                "BattleEndEnabled" => self.story.goes_on = l.i[0] == 0,
                "StopBGM" => g.end_tune(channel(l.i[0]), l.r[0]),
                "FadeOut" => {
                    let secs = l.r[0].max(0.01);
                    while self.story.shade.1 < 1.0 {
                        self.story.shade.1 = (self.story.shade.1 + g.dt / secs).min(1.0);
                        self.draw(g);
                        g.end_frame();
                    }
                }
                "Msg" if g.d.has_msg(&l.s[0]) => {
                    if l.i[0] == 0 {
                        self.talk(g, &l.s[0]);
                    } else {
                        // Words over the fight, as a monster's.
                        self.banner = g.fill_text(g.d.msg(&l.s[0]));
                        let secs = if l.r[0] > 0.0 { l.r[0] } else { 2.0 };
                        self.rest(g, turns::speech(g, &l.s[0], secs));
                        self.banner.clear();
                    }
                }
                "MsgClose" => self.banner.clear(),
                "BattleForceExit" => self.story.forced = 2,
                "BattleForceExitOnSave" => self.story.forced = 1,
                "BattleAddFellow" => self.add_guest(g, l.i[0], false),
                "BattleAnim" => {
                    if let Some(k) = self.named(g, l.i[0], l.i[1]).filter(|&k| !self.clad(k)) {
                        self.act_out(k, l.i[2]);
                    }
                }
                "BattleCondition" => self.side_condition(g, &l),
                "BattleAction" => self.side_action(g, &l),
                "PlayBattleEffect" => {
                    if let Some(k) = self.named(g, l.i[0], l.i[1]) {
                        self.play(g, k, l.i[2], None);
                        if l.i[3] == 0 {
                            self.plays_done(g);
                        }
                    }
                }
                "SyncBattleEffect" | "BattleSyncAction" => self.plays_done(g),
                "SysCall" => self.side_call(g, &l),
                // ExecBattleAI, BattleInteractive, BattleSleepEnemy: the
                // fight stands still while a script runs in ours anyway.
                _ => {}
            }
        }
    }
    fn set_told(&mut self) {
        if !self.heroes_up().is_empty() && !self.foes_up().is_empty() {
            self.story.told = false;
        }
    }
    /// side, who (0 all), condition, 1 on / 0 off: Locke's disguises change
    /// his sheet.
    fn side_condition(&mut self, g: &mut Game, l: &Line) {
        let hit: Vec<usize> = match (l.i[0], l.i[1]) {
            (1, 0) => self.heroes().collect(),
            (_, 0) => self.foes().collect(),
            (s, w) => self.named(g, s, w).into_iter().collect(),
        };
        for k in hit {
            if l.i[3] == 0 && matches!(l.i[2], UNSEEN | TURNED_AWAY) {
                self.dive(k, l.i[2], false);
                continue;
            }
            if l.i[3] == 0 {
                self.units[k].cond.retain(|c| c.0 != l.i[2]);
                continue;
            }
            if matches!(l.i[2], UNSEEN | TURNED_AWAY) {
                self.dive(k, l.i[2], true);
                continue;
            }
            self.inflict(&g.d, k, l.i[2]);
            match l.i[2] {
                // EventFadeOut.
                98 => self.units[k].hidden = true,
                // Locke in a soldier's and in a merchant's clothes.
                79 | 80 => {
                    let n = if l.i[2] == 79 { "bc_ff6_p021_c01" } else { "bc_ff6_p025" };
                    if let (Some(h), Some(s)) = (self.units[k].hero, g.sheets.get(n)) {
                        self.sheets[h] = Some(s);
                    }
                }
                _ => {}
            }
        }
    }
    /// side, who, ability (1 = attack), target side, target, without waiting.
    fn side_action(&mut self, g: &mut Game, l: &Line) {
        let Some(a) = self.named(g, l.i[0], l.i[1]) else { return };
        let t = self.named(g, if l.i[3] == 0 { l.i[0] } else { l.i[3] }, l.i[4]);
        // The scenes' own moves (type 35) are an effect and nothing more.
        if g.d.i("ability", l.i[2], "type_id") == 35 {
            self.play(g, a, g.d.i("ability", l.i[2], "battle_effect_asset_id"), t);
            if l.i[5] == 0 {
                self.plays_done(g);
            }
            if let Some(t) = t {
                self.six_quiet(g, a, l.i[2], &[t]);
            }
            return;
        }
        let Some(t) = t else { return };
        if l.i[2] <= 1 {
            self.attack(g, a, t);
        } else {
            self.cast(g, a, l.i[2], t, None);
        }
        // No hero falls in a scene.
        for u in self.units.iter_mut().filter(|u| u.hero.is_some() && u.hp <= 0 && !u.gone) {
            u.hp = 1;
            u.cond.retain(|c| c.0 != KO());
        }
    }
    /// Out of the fight and back into it, by condition 67 or 84.
    pub(super) fn dive(&mut self, i: usize, cond: i32, down: bool) {
        let u = &mut self.units[i];
        u.cond.retain(|c| c.0 != cond);
        if down {
            u.cond.push((cond, 0));
        }
        u.hidden = u.cond.iter().any(|c| matches!(c.0, UNSEEN | TURNED_AWAY));
        if !down {
            u.gone = false;
        }
    }
    /// The foes of one kind, fallen or not.
    pub(super) fn kind(&self, monster: i32) -> Vec<usize> {
        self.foes().filter(|&k| self.units[k].monster == monster && self.units[k].place >= 0).collect()
    }
    /// Seconds since something began to hold; 0 when it doesn't.
    pub(super) fn held_for(&mut self, key: i32, holds: bool) -> f32 {
        let now = self.clock;
        if !holds {
            self.story.clocks.retain(|c| c.0 != key);
            return 0.0;
        }
        match self.story.clocks.iter().find(|c| c.0 == key) {
            Some(c) => now - c.1,
            None => {
                self.story.clocks.push((key, now));
                0.0
            }
        }
    }
    /// A fallen foe up again with all its HP.
    pub(super) fn rise_again(&mut self, k: usize) {
        let u = &mut self.units[k];
        u.hp = u.mhp;
        u.cond.clear();
        (u.gone, u.hidden, u.fade) = (false, false, 0.0);
        if let Some(a) = self.atb.get_mut(k) {
            *a = 0.0;
        }
    }
    /// An arm that comes back while the body stands.
    pub(super) fn reborn(&mut self, body: i32, arm: i32, secs: f32) {
        let stands = self.kind(body).iter().any(|&k| self.units[k].up());
        let Some(k) = self.kind(arm).first().copied() else { return };
        let down = stands && !self.units[k].up();
        if self.held_for(arm, down) >= secs {
            self.rise_again(k);
            self.units[k].ai_vars[9] = 1;
            self.held_for(arm, false);
        }
    }
}

impl Game {
    /// Shadow and Gau come or go with the end of a fight; what Gau met he
    /// has learnt.
    pub(super) fn come_and_go(&mut self, b: &mut Battle) {
        for (cid, way) in b.story.leaves.iter().map(|&c| (c, "離脱")).chain(b.story.joins.iter().map(|&c| (c, "加入"))) {
            let who = if cid == 4 { "シャドウ" } else { "ガウ" };
            self.call(&format!("メンバー{way}：{who}"));
        }
        if !b.story.joins.is_empty() {
            let prey = std::mem::take(&mut b.story.prey);
            let d = &self.d;
            self.s.learn_rages(d, &prey);
        }
    }
}

impl Story {
    /// The fight was on hold: what goes by the game's clock goes on from there.
    pub(super) fn held_up(&mut self, secs: f32) {
        if self.since > 0.0 {
            self.since += secs as f64;
        }
    }
}
