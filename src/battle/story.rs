//! FFVI's battle scripts beside a fight (`monster_party.script_name`, files
//! `ai/sc_b_*.json`): the talk, moves and turns of the story's fights.  A
//! part of the battle, so that it can reach into it.
use super::*;
use crate::fx::Deed;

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
/// Who a script brings into the fight, by the word in its SysCall.
const GUESTS: &[(&str, i32)] = &[("マッシュ", 6), ("ティナ", 1), ("リルム", 9), ("ガストラ", 34), ("ケフカ", 33)];

/// How long Kefka holds each picture of a laugh, a wag and a step.
const KEFKA_STEP: f32 = 0.15;
/// The pictures of `MotionType`, in its order.
const MOTIONS: &[&str] = &[
    "Default_00",
    "Default_01",
    "Damage_00",
    "Down_00",
    "Dying_00",
    "LeftAttack_01",
    "LeftAttack_00",
    "Ready_00",
    "RightAttack_01",
    "RightAttack_00",
    "SkillReady_01",
    "SkillReady_00",
    "Win_00",
    "SkillActivate_00",
    "Spin_00",
    "Spin_01",
    "fingerUp",
    "FingerUp_00",
    "FingerUp_01",
    "HandsUp_00",
    "HandsUpB_00",
    "Laugh_00",
    "Laugh_01",
    "Surprise_00",
    "WalkB_00",
    "WalkL_00",
    "WalkL_01",
    "WalkL_02",
    "Idle_00",
    "Default_02",
    "DamageR_00",
    "DyingR_00",
    "LeftAttackR_00",
    "ReadyR_00",
    "WinR_00",
    "WalkB_01",
    "WalkB_02",
    "WalkR_00",
    "WalkR_01",
    "WalkR_02",
    "IdleR_00",
    "CloseEyes_00",
    "CloseEyesL_00",
    "CloseEyesR_00",
    "Fall_00",
    "LookLeft_00",
    "Wink_00",
    "LookDownB_00",
    "FallR_00",
    // (not in the original's list)
    "SurpriseR_00",
];

/// A hero's middle above the feet: half of 32, less 4.  Who is moved stands
/// this far under the point meant (`EffectReactionMoveCharaV2`; the logs of
/// tests/cases/ff6/do-steal, do-bushido and kefka-leo).
const UNDER: f32 = 12.0;

/// An effect that moves someone about and has them take poses.
pub struct Play {
    who: usize,
    /// Its picture parts, and the colours it gives.
    pub show: Option<fx::Show>,
    pub(super) t: f32,
    deeds: Vec<Deed>,
    /// Where each move began, and that it has ended.
    began: Vec<Option<(f32, f32)>>,
    done: Vec<bool>,
    target: Option<usize>,
    /// A hero's own move in a fight, not a scene's.
    act: bool,
    /// 1, or -1 for the own move of one who faces the other way: it is
    /// mirrored, a scene's isn't (tests/cases/ff6/kefka-espers).
    way: f32,
}
/// Phantom Rush (`EffectReactionMoveCharaVortex`): a tenth of a second to the
/// target's side, then round it on a circle that leans back by 60 degrees.
/// Its middle is half the target's height above its foot.
fn whirl(t: f32, spin: f32, from: (f32, f32), foot: (f32, f32), tall: f32) -> (f32, f32) {
    // (beside it by the width of a hero's picture; a little before it)
    const BESIDE: f32 = 32.0;
    const BEFORE: f32 = -10.0;
    const GO: f32 = 0.1;
    let side = (foot.0 - BESIDE, foot.1 + UNDER);
    if t < GO {
        let k = (t / GO).max(0.0);
        return (from.0 + (side.0 - from.0) * k, from.1 + (side.1 - from.1) * k);
    }
    let d = [-BESIDE, -UNDER - tall * 0.5, BEFORE];
    let (s, c) = 60f32.to_radians().sin_cos();
    let axis = [0.0, -s, c];
    let (sa, ca) = ((t - GO) * spin * std::f32::consts::TAU).sin_cos();
    let along = axis[1] * d[1] + axis[2] * d[2];
    let x = d[0] * ca + (axis[1] * d[2] - axis[2] * d[1]) * sa;
    let y = d[1] * ca + axis[2] * d[0] * sa + axis[1] * along * (1.0 - ca);
    (foot.0 + x, foot.1 - tall * 0.5 - y)
}
impl Play {
    fn busy(&self) -> bool {
        self.show.is_some() || self.done.iter().any(|d| !d)
    }
}

impl Story {
    /// Nobody moves `who` any longer.
    pub(super) fn plays_end(&mut self, who: usize) {
        self.plays.retain(|p| p.who != who);
    }
}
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
    told: bool,
    /// Orders given are to be forgotten.
    pub drop_acts: bool,
    /// What the script last put into its second number (Vargas's stages).
    stage: i32,
    gauges: Vec<f32>,
    /// Who has used magic.
    pub casters: Vec<i32>,
    /// Characters brought in, at the end of the party.
    pub guests: Vec<i32>,
    /// Who the next one-by-one effect hits.
    turn: usize,
    /// The party's shade over the fight (FadeOut): colour, how far.
    pub shade: (u32, f32),
    /// The backdrop as it was.
    scenery: Option<Option<Img>>,
    pub started: bool,
    /// BattleEndEnabled off: the last foe's fall doesn't end the fight.
    goes_on: bool,
    /// Someone ran away and will be back: with nobody else left the fight
    /// waits (condition type 625 is no `game_over_target`).
    awaited: bool,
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
    pub dim: Option<fx::Dye>,
    /// The colour an effect left on someone, until another takes over.
    pub worn: Vec<(usize, [f32; 4])>,
    /// Gau has leapt, and whose ways he takes with him.
    pub leapt: bool,
    pub prey: Vec<i32>,
    /// Who leaves the party and who joins it once the fight is over.
    pub leaves: Vec<i32>,
    pub joins: Vec<i32>,
    /// Clocks of the script's own, by the monster they are for.
    clocks: Vec<(i32, f32)>,
    /// Whom a tentacle holds: tentacle, hero, since when.
    held_by: Vec<(usize, usize, f32)>,
    /// The party runs all through the fight (from the Phantom Train).
    pub runs: bool,
    /// Who a breath has carried off (Humbaba's).
    pub blown: Vec<i32>,
    /// When the script began to count the time.
    since: f64,
    /// How long Kefka has been wagging his finger.
    wags: Option<f32>,
}

/// The last fight's rounds: formation, where its backdrop ends up, and the
/// seconds it climbs. Measured picture by picture in the original.
/// How long the Soul Savers stay down.
const SOULS_SECS: f32 = 1.0;
const ROUNDS: [(i32, f32, f32); 3] = [(513, 434.0, 15.0), (514, 284.0, 21.0), (515, 34.0, 21.0)];

/// Which round a call of the last fight names, counted from its second.
fn round(name: &str) -> usize {
    name.chars().last().and_then(|c| c.to_digit(10)).map_or(0, |d| (d as usize).saturating_sub(2).min(2))
}

/// The lines of a battle script, or none when it holds a call not run here.
pub fn load(g: &Game, name: &str) -> Vec<Line> {
    let Some(v) = std::fs::read(crate::games::resolve(&g.d.root.join("ai").join(format!("{name}.json"))))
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
            if std::env::var_os("FFPR_TOUR").is_some() {
                eprintln!("tour: battle script {name} left alone ({op} {c})");
            }
            return Vec::new();
        }
        out.push(Line { op, i, r, s });
    }
    out
}

/// Kefka at the very last.
const KEFKA: i32 = 299;

/// Kefka at the last hangs in the air, and his end is one of its own.
pub(super) fn last_kefka(game: u8, u: &Unit) -> bool {
    game == 6 && u.monster == KEFKA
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
    fn rest(&mut self, g: &mut Game, secs: f32) {
        let mut t = 0.0;
        while t < secs {
            self.draw(g);
            g.end_frame();
            t += g.dt;
        }
    }
    pub(super) fn plays_done(&mut self, g: &mut Game) {
        let mut t = 0.0;
        while t < 40.0 && self.story.plays.iter().any(Play::busy) {
            self.draw(g);
            g.end_frame();
            t += g.dt;
        }
    }
    /// Whether any of these is still moved by an effect.
    pub(super) fn plays_on(&self, who: &[(usize, i32)]) -> bool {
        self.story.plays.iter().any(|p| p.busy() && who.iter().any(|w| w.0 == p.who))
    }
    /// Someone the script names, fallen or not: a character by its number,
    /// a monster by its place.
    fn named(&self, g: &Game, side: i32, who: i32) -> Option<usize> {
        if side == 1 {
            self.heroes().find(|&k| g.s.party.get(self.units[k].hero.unwrap()).is_some_and(|c| c.cid == who))
        } else if who <= 0 {
            self.foes_up().first().copied()
        } else {
            self.foes().find(|&k| self.units[k].place == who - 1)
        }
    }
    /// Starts an effect that moves and poses `who`.
    pub(super) fn play(&mut self, g: &mut Game, who: usize, id: i32, target: Option<usize>) {
        self.units[who].away = false;
        self.se_at(g, g.d.i("battle_effect_asset", id, "se_asset_id"), target.unwrap_or(who));
        let Some(e) = g.effect(id) else { return };
        let at = target.unwrap_or(who);
        let spots = [(at, self.spot(&g.d, at))];
        let show = fx::Show::new(e.clone(), (who, self.spot(&g.d, who)), &spots, false, g.frame as u32 + 1);
        let deeds = e.deeds();
        let n = deeds.len();
        // The newest has the say over the same one's looks.
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: Some(show), t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target, act: false, way: 1.0 });
    }
    /// The moves and poses of a hero's own act, while its pictures are shown
    /// by `Battle::effect`: the hero's, and those of the heroes it is for.
    pub(super) fn act_moves(&mut self, e: &fx::Effect, by: usize, at: &[usize]) {
        let all = e.deeds();
        let mut parts: Vec<(usize, Vec<Deed>)> = vec![(by, all.iter().filter(|d| d.who == 3 || at == [by]).cloned().collect())];
        for &t in at.iter().filter(|&&t| t != by && self.units[t].hero.is_some()) {
            parts.push((t, all.iter().filter(|d| d.who == 0).cloned().collect()));
        }
        for (who, deeds) in parts.into_iter().filter(|p| !p.1.is_empty()) {
            let n = deeds.len();
            self.story.plays.push(Play {
                who,
                show: None,
                t: 0.0,
                deeds,
                began: vec![None; n],
                done: vec![false; n],
                target: at.first().copied(),
                act: true,
                way: self.units[who].way(),
            });
        }
    }
    /// A pose or a little act of `BattleAnimatorBase`'s, by its number.  The
    /// times are `estimated` but the laugh's (0.15 s a picture, as in
    /// ef_ff6_0460_kefka_003).
    fn act_out(&mut self, who: usize, n: i32) {
        self.units[who].away = false;
        let steps: Vec<(f32, usize)> = match n {
            10 => vec![(0.0, 11)],
            17 => vec![(0.0, 13)],
            24 => vec![(0.0, 12)],
            62 => vec![(0.0, 19), (0.6, 0)],
            63 => (0..3).flat_map(|k| [(k as f32 * 0.5, 19), (k as f32 * 0.5 + 0.25, 0)]).collect(),
            64 => (0..16).map(|k| (k as f32 * 0.15, 21 + k % 2)).chain([(2.4, 0)]).collect(),
            65 | 66 => vec![(0.0, 19), (0.5, 0)],
            79 => vec![(0.0, 34)],
            83 => (0..2).flat_map(|k| [(k as f32 * 0.5, 19), (k as f32 * 0.5 + 0.25, 0)]).collect(),
            _ => vec![(0.0, 0)],
        };
        let deeds: Vec<Deed> = steps.into_iter().map(|(t, m)| Deed::pose(t, m)).collect();
        let n = deeds.len();
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: None, t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target: None, act: false, way: 1.0 });
    }
    /// Has Kefka take these poses at their times: the first foe (sc_b_0460),
    /// or the one brought in (sc_b_0555).
    fn kefka_acts(&mut self, who: Option<usize>, steps: Vec<(f32, &'static str)>) {
        let Some(who) = who else { return };
        let deeds: Vec<Deed> = steps.into_iter().filter_map(|(t, p)| MOTIONS.iter().position(|m| *m == p).map(|m| Deed::pose(t, m))).collect();
        let n = deeds.len();
        self.story.plays.retain(|p| p.who != who || p.show.is_some());
        self.story.plays.push(Play { who, show: None, t: 0.0, deeds, began: vec![None; n], done: vec![false; n], target: None, act: false, way: 1.0 });
    }
    /// Moves the scene's effects on.
    pub(super) fn play_story(&mut self, g: &Game, dt: f32) {
        if let Some(t) = &mut self.story.wags {
            *t += dt;
            let n = (*t / KEFKA_STEP) as i32;
            let kefka = self.foes().next();
            if let (true, Some(k)) = (n > 0, kefka) {
                self.units[k].pose = if n % 2 == 1 { "FingerUp_01" } else { "FingerUp_00" };
            }
        }
        if let Some((now, to)) = &mut self.story.party {
            // A second and a half either way (estimated from the pictures).
            *now += (*to - *now).clamp(-dt / 1.5, dt / 1.5);
            if *now >= 1.0 && *to >= 1.0 {
                self.story.party = None;
            }
        }
        let mut plays = std::mem::take(&mut self.story.plays);
        for p in &mut plays {
            if let Some(s) = &mut p.show {
                self.show_stands(g, s);
            }
            let over = p.show.as_mut().is_some_and(|s| !s.step(dt));
            if let Some(s) = &p.show {
                for i in 0..self.units.len() {
                    let c = s.leaves(i);
                    if c.is_some() || s.frees(i) {
                        self.story.worn.retain(|w| w.0 != i);
                    }
                    if let Some(c) = c {
                        self.story.worn.push((i, c));
                    }
                }
            }
            if over {
                // What the last end did to the sky stays (Kefka's).
                if p.target.is_some_and(|t| self.units[t].ends) {
                    self.story.dim = p.show.as_ref().map(|s| s.backdrop()).filter(|d| *d != fx::PLAIN);
                }
                p.show = None;
            }
            p.t += dt;
            for k in 0..p.deeds.len() {
                let d = &p.deeds[k];
                if p.done[k] || p.t < d.delay {
                    continue;
                }
                if let Some((m, flip)) = d.pose {
                    if p.began[k].is_none() {
                        p.began[k] = Some((0.0, 0.0));
                        self.units[p.who].pose = MOTIONS.get(m).copied().unwrap_or("Default_00");
                        self.units[p.who].flip = flip;
                    }
                }
                if let (true, Some(t)) = (d.dissolve, p.target) {
                    // The picture's dots go by themselves (`Show::melt`).
                    if p.t >= d.delay + d.time {
                        self.units[t].fade = 0.0;
                        self.units[t].hidden = !self.units[t].ends;
                    }
                }
                if let (Some(spin), Some(t)) = (d.whirl, p.target) {
                    let (x, y) = (self.units[p.who].x as f32, self.units[p.who].y as f32);
                    let from = *p.began[k].get_or_insert((x, y));
                    let u = &self.units[t];
                    let at = whirl(p.t - d.delay, spin, from, (u.x as f32, u.y as f32), u.h as f32);
                    let u = &mut self.units[p.who];
                    (u.x, u.y) = (at.0.round() as i32, at.1.round() as i32);
                }
                if let Some(go) = &d.go {
                    let u = &self.units[p.who];
                    let now = (u.x as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - u.y as f32);
                    let start = *p.began[k].get_or_insert(now);
                    let place = |kind: i32, direct: [f32; 2], add: [f32; 2]| -> (f32, f32) {
                        let q = match kind {
                            1 => p.target.map_or(start, |t| {
                                let u = &self.units[t];
                                let up = match go.spot {
                                    _ if !p.act => 0.0,
                                    5 => u.h as f32 * 0.5 - UNDER,
                                    6 if six_hits::listed(&g.d, "battle_effect_center_bottom_to_center", u).is_some() => u.h as f32 * 0.5 - UNDER,
                                    _ => -UNDER,
                                };
                                (u.x as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - u.y as f32 + up)
                            }),
                            2 => (direct[0], direct[1]),
                            3 => self.story.home.get(p.who).map_or(start, |h| (h.0 as f32 - fx::MIDDLE.0, fx::MIDDLE.1 - h.1 as f32)),
                            _ => start,
                        };
                        (q.0 + add[0] * p.way, q.1 + add[1])
                    };
                    let (a, mut b) = (place(go.from, go.a, go.a2), place(go.to, go.b, go.b2));
                    // The end is where the mover's middle comes to, not the feet.
                    let middle = |u: &Unit| if u.hero.is_some() { UNDER } else { u.h as f32 * 0.5 };
                    match (go.to, p.target) {
                        (2, _) => b.1 -= middle(u),
                        (1, Some(t)) if !p.act && go.spot == 5 => b.1 += middle(&self.units[t]) - middle(u),
                        _ => {}
                    }
                    let k = if d.time > 0.0 { ((p.t - d.delay) / d.time).min(1.0) } else { 1.0 };
                    let (x, y) = go.at(k, a, b);
                    let u = &mut self.units[p.who];
                    u.x = (x + fx::MIDDLE.0).round() as i32;
                    u.y = (fx::MIDDLE.1 - y).round() as i32;
                }
                p.done[k] = p.t >= d.delay + d.time;
            }
        }
        plays.retain(Play::busy);
        // One with an end of its own is gone when that is over.
        for i in 0..self.units.len() {
            if self.units[i].ends && !plays.iter().any(|p| p.target == Some(i)) {
                self.units[i].fade = 0.0;
            }
        }
        self.story.plays = plays;
    }
    /// Brings a character into the fight, beside the party.
    fn add_guest(&mut self, g: &mut Game, cid: i32, hidden: bool) {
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
    fn change_foes(&mut self, g: &mut Game, formation: i32) {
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
    fn next_round(&mut self, g: &mut Game, formation: i32) {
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
    fn unstage(&mut self) {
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
                crate::trace::event("fight", &format!("{} {} {:?}", l.op, l.s[0], &l.i[..5]));
                if std::env::var_os("FFPR_TRACE").is_some() {
                    eprintln!("  side {} {} {} {:?}", self.side_pc - 1, l.op, l.s[0], &l.i[..5]);
                }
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
                "PlaySE" => g.se_how(l.i[0], l.i[2], crate::audio::How { fade: l.r[0], seek: l.r[1], side: 0.0 }),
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
    fn kind(&self, monster: i32) -> Vec<usize> {
        self.foes().filter(|&k| self.units[k].monster == monster && self.units[k].place >= 0).collect()
    }
    /// Seconds since something began to hold; 0 when it doesn't.
    fn held_for(&mut self, key: i32, holds: bool) -> f32 {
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
    fn rise_again(&mut self, k: usize) {
        let u = &mut self.units[k];
        u.hp = u.mhp;
        u.cond.clear();
        (u.gone, u.hidden, u.fade) = (false, false, 0.0);
        if let Some(a) = self.atb.get_mut(k) {
            *a = 0.0;
        }
    }
    /// An arm that comes back while the body stands.
    fn reborn(&mut self, body: i32, arm: i32, secs: f32) {
        let stands = self.kind(body).iter().any(|&k| self.units[k].up());
        let Some(k) = self.kind(arm).first().copied() else { return };
        let down = stands && !self.units[k].up();
        if self.held_for(arm, down) >= secs {
            self.rise_again(k);
            self.units[k].ai_vars[9] = 1;
            self.held_for(arm, false);
        }
    }
    fn erase_foes(&mut self) {
        for k in self.foes().collect::<Vec<_>>() {
            let u = &mut self.units[k];
            u.hidden = false;
            u.hp = 0;
            u.cond = vec![(KO(), 0)];
        }
    }
    /// The bosses' own checks, as the original's functions of `Current` have
    /// them (MECHANICS.md, "The bosses' own scripts").
    fn boss_call(&mut self, g: &mut Game, name: &str) -> bool {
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
    fn side_call(&mut self, g: &mut Game, l: &Line) {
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
            "バトル背景変更：0555" => self.story.dim = Some(fx::Dye { mul: [1.0, 0.3, 0.3, 1.0], ..fx::PLAIN }),
            "バトル背景元に戻す" => self.story.dim = None,
            "CheckTimerIsUsing" => self.side_vars[2] = g.s.timer.is_some() as i32,
            "FinishBattleByTimeOut" => self.side_vars[1] = g.s.timer.as_ref().is_some_and(|t| t.0 <= 0.0) as i32,
            "WaitBattleEndEnemyDisappear" => self.rest(g, 0.5),
            _ => {}
        }
    }
    /// Ultros at the falls' four places: his script says where he comes
    /// up next (9) and what he says there (8).
    fn ultros_moves(&mut self, g: &mut Game) {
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
    fn ultros_dives(&mut self) {
        self.story.goes_on = true;
        let seen = self.foes().find(|&k| !self.units[k].has(UNSEEN));
        if let Some(k) = seen {
            self.units[k].ai_vars[14] = 1;
            self.dive(k, UNSEEN, true);
        }
    }
    fn ultros_surfaces(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 2, self.side_vars[2]) {
            self.dive(k, UNSEEN, false);
        }
        (self.side_vars[1], self.side_vars[2]) = (0, 0);
    }
    fn ultros_speaks(&mut self, g: &mut Game) {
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
    fn ultros_ends(&mut self, g: &mut Game) {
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
    fn espers_swap(&mut self) {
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
    fn esper_appears(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 2, self.side_vars[2]) {
            self.dive(k, UNSEEN, false);
        }
        self.story.goes_on = false;
        (self.side_vars[1], self.side_vars[2]) = (0, 0);
    }
    /// The Air Force calls its bit once the laser is gone; the wave
    /// cannon tells the bit to go.
    fn air_force(&mut self) {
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
    fn dream_brothers(&mut self, g: &mut Game) {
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
    fn hidon(&mut self) {
        let some = [295, 353, 354, 355].iter().any(|&m| self.kind(m).iter().any(|&k| self.units[k].up()));
        if let Some(&k) = self.kind(292).first() {
            if self.held_for(292, !some && self.units[k].ai_vars[9] != 1) > 80.0 {
                self.units[k].ai_vars[9] = 1;
            }
        }
    }
    /// The Presenter draws its head in after two blows, for 20 s.
    fn presenter_hides(&mut self) {
        let head = self.kind(310).first().copied();
        if self.kind(258).iter().any(|&k| !self.units[k].up()) {
            self.side_vars[2] = 2;
        } else if head.is_some_and(|k| self.units[k].up() && self.units[k].ai_vars[1] >= 2) {
            self.side_vars[2] = 1;
        }
    }
    fn presenter_shows(&mut self) {
        if self.held_for(310, true) >= 20.0 {
            self.held_for(310, false);
            if let Some(k) = self.kind(310).first().copied().filter(|&k| self.units[k].hp > 0) {
                self.units[k].ai_vars[1] = 0;
                self.side_vars[2] = 3;
            }
        }
    }
    fn presenter_falls(&mut self) {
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
    fn painting_turns(&mut self, g: &mut Game) {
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
    fn fiend_counters(&mut self, g: &mut Game) {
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
    fn neraffa_dooms(&mut self, g: &mut Game) {
        if let Some(k) = self.kind(281).into_iter().find(|&k| self.units[k].up() && self.units[k].ai_vars[7] == 0) {
            self.cast(g, k, 1163, k, None);
            self.units[k].ai_vars[7] = 1;
            for h in self.heroes_up() {
                self.cast(g, k, 140, h, None);
            }
        }
    }
    /// Deathgaze keeps its wounds from one meeting to the next.
    fn deathgaze_returns(&mut self, g: &mut Game) {
        let hp = g.s.svars.get(3).copied().unwrap_or(0);
        if hp > 0 {
            for k in self.kind(286) {
                self.units[k].hp = hp.min(self.units[k].mhp);
            }
        }
    }
    fn deathgaze_leaves(&mut self, g: &mut Game) {
        if let Some(&k) = self.kind(286).first() {
            if g.s.svars.len() < 4 {
                g.s.svars.resize(4, 0);
            }
            g.s.svars[3] = self.units[k].hp;
        }
    }
    /// A ghost that possessed someone, or fell, is gone for good.
    fn ghosts_leave(&mut self, g: &mut Game) {
        for k in self.heroes().collect::<Vec<_>>() {
            let cid = g.s.party[self.units[k].hero.unwrap()].cid;
            if matches!(cid, 17 | 18) && !self.units[k].up() {
                self.story.leaves.push(cid);
            }
        }
    }
    /// The Soul Savers are up again a while after both have fallen.
    fn soul_savers(&mut self) {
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
    fn second_king(&mut self, g: &mut Game) {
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
    fn tentacles(&mut self, g: &mut Game) {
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
    fn kefka_descends(&mut self, g: &mut Game) {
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
    fn tower_scrolls(&mut self, g: &mut Game, n: &str) {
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
    fn gau_may_come(&mut self, g: &mut Game) {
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
    fn gau_leaps(&mut self, g: &mut Game) {
        let prey: Vec<i32> = self.foes().map(|i| self.units[i].monster).collect();
        g.s.learn_rages(&g.d, &prey);
        if let Some(k) = self.named(g, 1, 12) {
            self.units[k].away = true;
        }
        self.story.leaves.push(12);
        self.side_vars[0] = -1;
    }
    fn cursed_shield(&mut self, g: &mut Game) {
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
    fn shadow_may_leave(&mut self, g: &mut Game) {
        let now = [(97, 108), (123, 125), (147, 158)].iter().any(|&(a, b)| g.s.flag(1, a) && !g.s.flag(1, b));
        let him = self.named(g, 1, 4).filter(|&k| self.units[k].up());
        if now && him.is_some() && !g.on_veldt() && g.s.party.len() > 1 && !matches!(self.opening, 2 | 4 | 5) && g.rng.range(0, 99) < 1 {
            self.side_vars[3] = 1;
        }
    }
    /// While a Goetia stands, the others know it by their 15th number.
    fn goetia(&mut self) {
        let stands = self.foes_up().iter().any(|&i| self.units[i].monster == 116) as i32;
        for i in self.foes().collect::<Vec<_>>() {
            if self.units[i].monster == 210 {
                self.units[i].ai_vars[14] = stands;
            }
        }
    }
    /// The flan's place says what comes when it falls.
    fn flans(&mut self) {
        if self.side_vars[0] == 0 {
            if let Some(p) = self.foes_up().iter().map(|&i| self.units[i].place + 1).max() {
                self.side_vars[5] = p;
            }
        } else if matches!(self.side_vars[5], 5 | 6 | 8) {
            self.side_vars[3] = std::mem::take(&mut self.side_vars[5]);
            self.side_vars[0] = 0;
        }
    }
    fn opinicus(&mut self, g: &mut Game) {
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
    fn vargas_blows(&mut self, g: &mut Game) {
        // Vargas blows the others away: only Sabin fights on.
        for k in self.heroes().collect::<Vec<_>>() {
            if g.s.party[self.units[k].hero.unwrap()].cid != 6 {
                (self.units[k].gone, self.units[k].away) = (true, true);
            }
        }
    }
    /// He stands lower than the party's first does (252, 120 in the
    /// original) and takes in the espers' fire.
    fn kefka_stands(&mut self, g: &mut Game) {
        if let Some(k) = self.named(g, 1, 33) {
            let u = &mut self.units[k];
            (u.x, u.y, u.pose) = (252, 120, "Idle_00");
            u.absorb.push(1);
            self.story.home[k] = (252, 120);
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
