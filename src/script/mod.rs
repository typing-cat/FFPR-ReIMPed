//! Plays the original's event scripts (`sc_*.json`): the loop that reads their
//! lines. The rest by subject: `load` finds and reads the files, `puppets`
//! moves people, `calls` answers SysCalls (`five`: FFV's own), `layers` slides
//! the map's layers, `pages` shows captions and staff cards, `party` names
//! heroes and switches parties.
mod calls;
mod five;
mod flow;
mod goods;
mod layers;
mod load;
mod one;
mod pages;
mod party;
mod people;
mod puppets;
mod rides;
mod screen;
mod six;
mod sound;
mod story;
mod three;
mod two;
mod words;

use crate::data::ways::Screens;
use crate::device::audio::{OTHER, PLACE};
use crate::field::{Ent, Mv, DX, DY, LEADER};
use crate::game::Game;
use crate::rules::{KO, STONE};
use crate::world::map::Map;
pub use load::*;
pub use pages::*;
pub use puppets::*;
use serde_json::Value;
use std::rc::Rc;

/// What the caller has to do next.
pub enum Flow {
    Go,
    /// Back to the title screen.
    Title,
    /// A saved game was loaded: start over from its map.
    Reload,
}

/// How many times faster the darkening and flickers before each attack of the
/// sepia memory play (owner's request; the slash itself keeps its pace).
const BRISK: f32 = 3.0;

/// Tiles a second of the ship's speeds 0 to 4 (0 and 3 traced in the
/// original; 1, 2 and 4 estimated).
const SHIP_TILES: [f32; 5] = [26.67, 13.33, 13.33, 6.67, 6.67];

/// How long the capital rises ahead of the airship (at least; the log stops there).
const CAPITAL_SECS: f32 = 26.4;

/// The channel a command names (0 a place's, 1 the other).
pub fn channel(n: i32) -> usize {
    usize::from(n == 1)
}

fn shake(g: &mut Game, op: &Op) {
    g.shake.order(&op.i, op.r[0]);
}

/// Where a script stands while it runs.
pub(super) struct Run {
    code: Rc<Code>,
    pc: usize,
    /// Where `Return` goes back to.
    stack: Vec<usize>,
    /// Puppets named for the next `ExecPuppet`: seat, who, first line.
    queue: Vec<(i32, i32, usize)>,
    /// The last question's.
    answer: i32,
    local: [i32; 32],
}

impl Game {
    /// Runs a script to its end, following it across maps.
    pub fn run_script(&mut self, name: &str, map: i32) -> Flow {
        // One begun from the menu (a tent, Teleport) plays on the main display.
        let below = self.second.open;
        if !below {
            return self.play_script(name, map);
        }
        self.come_back();
        let r = self.play_script(name, map);
        self.go_below();
        r
    }
    fn play_script(&mut self, name: &str, map: i32) -> Flow {
        self.trace_script = name.to_string();
        crate::base::trace::event("script", name);
        let mut next = Some((name.to_string(), map));
        // A scene asked for by a picture-taking run plays instead.
        if let Some((map, at, air, name)) = self.jump.take() {
            // Map 0: the scene plays on the map the party stands on.
            if map > 0 {
                self.enter_map(map, at);
                self.set_bird(air);
            }
            next = Some((name, self.s.at.map));
        }
        // Everyone begins a scene where the leader stands (the same routine, in all six games): should
        // the leader leave in it, the next one leads from there.
        if !self.f.event {
            if let Some((lead, rest)) = self.f.men.split_first_mut() {
                for e in rest {
                    (e.x, e.y, e.layer, e.dir) = (lead.x, lead.y, lead.layer, lead.dir);
                }
            }
        }
        let mut follows = false;
        while let Some((n, m)) = next.take() {
            let Some(code) = Code::load(self, &n, m) else {
                if std::env::var_os("FFPR_TRACE").is_some() {
                    eprintln!("script {n} is missing");
                }
                break;
            };
            if std::env::var_os("FFPR_TRACE").is_some() {
                eprintln!("script {n}");
            }
            self.own_skips(&n);
            // Only the leader is seen when a script begins, whomever the one before
            // had placed (`Integrator.InitializePlayerPuppetEntities`).
            if follows && !code.keeps {
                for e in self.f.men.iter_mut().skip(1) {
                    (e.alpha, e.alpha_to) = (0.0, 0.0);
                }
            }
            follows = true;
            self.f.event = true;
            self.screen = "event";
            match self.run_code(Rc::new(code)) {
                End::Done => {}
                End::Then(n) => next = Some((n, self.s.at.map)),
                End::Title => return Flow::Title,
                End::Reload => return Flow::Reload,
            }
        }
        self.after_script();
        Flow::Go
    }
    /// Puts camera and party back in order when a scene is over.
    fn after_script(&mut self) {
        self.f.event = false;
        self.clear_cast();
        self.msg_at = 0;
        self.f.bird = false;
        self.f.cam = None;
        self.f.cam_mv = None;
        self.f.brisk = 1.0;
        if self.f.msg_left <= 0.0 {
            self.f.open_msg = None;
        }
        let map = self.s.at.map;
        if let Some(e) = self.f.men.first_mut() {
            let m = e.mv.take();
            e.way.clear();
            if let Some(m) = m {
                e.x += m.dx * m.left;
                e.y += m.dy * m.left;
            }
            e.alpha = 1.0;
            e.alpha_to = 1.0;
            // (a pose the scene holds the leader in stays until they walk: `camp-sabin`)
            e.forced &= e.cue.is_some();
            let (x, y) = (e.x.round() as i32, e.y.round() as i32);
            if x >= 0 && y >= 0 {
                self.s.at = crate::rules::Place { map, x, y, layer: e.layer, dir: e.dir };
            } else {
                (e.x, e.y) = (self.s.at.x as f32, self.s.at.y as f32);
            }
        }
        self.f.men.iter_mut().for_each(|e| e.ride = 0);
        for e in self.f.men.iter_mut().skip(1) {
            e.alpha = 0.0;
            e.alpha_to = 0.0;
            e.forced = false;
        }
        // Whoever was left on a walk that has played out, or facing us so, acts
        // by himself again.
        for e in &mut self.f.ents {
            e.led = false;
            if !e.routed {
                e.way.clear();
            }
            if e.repeat > 0 && matches!(e.anim.as_str(), "Default" | "WalkL" | "WalkR" | "WalkB") && matches!(e.obj.kind(), 6 | 17) {
                e.forced = false;
            }
        }
        if self.f.fade.1 > 0.0 && self.f.fade_to.0 == 1.0 {
            self.fade_in(0.3);
        }
        // (a tint that multiplies stays until the map is left)
        if !self.f.wash.times && self.f.wash.now[3] > 0.0 {
            let n = self.f.wash.now;
            self.f.wash.go([n[0], n[1], n[2], 0.0], n[3] / 3.0);
        }
        self.f.show_roof = None;
    }
    /// Runs a script's lines, one command after another.
    /// Long because it is a list: one line for each command.
    fn run_code(&mut self, code: Rc<Code>) -> End {
        let mut run = Run { code: code.clone(), pc: 0, stack: vec![], queue: vec![], answer: 0, local: [0; 32] };
        let mut guard = 0u32;
        let traced = std::env::var_os("FFPR_TRACE").is_some() || self.probe.contains_key("undying");
        loop {
            let Some(op) = code.ops.get(run.pc) else { return End::Done };
            // The player chose to skip: on with the scene the script named.
            if self.skipping {
                return self.skip_scene();
            }
            if std::env::var_os("FFPR_OPS").is_some() {
                eprintln!("op {} {} {:?} at frame {}", run.pc, op.name, &op.i[..3], self.frame);
            }
            if traced {
                self.at_op = format!("op {} {} {:?} {}", run.pc, op.name, &op.i[..3], op.s[0]);
            }
            run.pc += 1;
            guard += 1;
            if guard > 200_000 {
                return End::Done;
            }
            let (i, r) = (&op.i, &op.r);
            let mut end = None;
            self.cast_actors();
            match op.name.as_str() {
                "Nop" | "Blank" => {}
                "Exit" => return End::Done,
                "Jump" => run.pc = i[0] as usize,
                "Call" => {
                    run.stack.push(run.pc);
                    run.pc = i[0] as usize;
                }
                "Return" => match run.stack.pop() {
                    Some(p) => run.pc = p,
                    None => return End::Done,
                },
                "Branch" => self.branch(&mut run, op),
                "Calc" => self.calc(&mut run, op),
                "SetFlag" => {
                    self.s.flags.insert(flag_key(&op.s[0], i[0]));
                }
                "ResetFlag" => {
                    self.s.flags.remove(&flag_key(&op.s[0], i[0]));
                }
                "SetRandomValue" => self.random_value(&mut run, op),
                "BranchByPlayerDirection" => self.branch_by_facing(&mut run, op),
                "BranchByLeader" => self.branch_by_leader(&mut run, op),
                "BranchByCharacter" => self.branch_by_character(&mut run, op),
                "BranchByNumOfMember" => self.branch_by_number(&mut run, op),
                "BranchByEntityActive" => self.branch_by_presence(&mut run, op),
                // Scenes timed to a tune have other times for the first games' own.
                "BranchByOriginalAudioType" if self.settings.first_tunes => run.pc = i[0].max(0) as usize,
                // (in English)
                "BranchByOriginalAudioType" | "JumpIfSpecificLanguage" => {}
                "MsgFinishWait" | "MsgWaitInput" => {}
                "ShowPlayer" => self.show_player(),
                "Tag" => self.tag(op),
                "RemoveItem" => {
                    self.s.take(i[0], i[1].max(1));
                }
                "AddCondition" => self.add_condition(op),
                "SubtractionHP" => self.lose_hp(op),
                "OrganizePartySlot" if self.d.ways.parties => self.organize_slot(op),
                // FFVI: play party n; the second number 1 keeps the party
                // where it stands, 0 goes to where that party was left.
                "ChangePartySlot" if self.d.ways.parties => self.switch_slot(i[0].max(1) as usize, i[1] == 1),
                "ChangeMapRenderArea" => self.stretch_map(op),
                "SetTimer" => self.set_timer(op),
                "FinishTimer" | "ResetTimer" => self.s.timer = None,
                "InvalidateTelepo" => self.s.telepo.clear(),
                "Wait" => self.wait(r[0] / self.f.brisk.max(1.0)),
                "AssignMoveRoute" => self.assign_route(op),
                "SetPuppet" => {
                    run.queue.retain(|q| q.0 != i[0]);
                    run.queue.push((i[0], i[1], i[2] as usize));
                }
                "ExecPuppet" => self.exec_puppets(&mut run, op),
                "FinishPuppet" => self.finish_puppets(),
                "Msg" | "MsgFunfare" => self.message(&mut run, op),
                "MsgClose" => self.f.open_msg = None,
                "Select" => self.select(&mut run, op),
                "FadeOut" => self.fade_out_line(op),
                "FadeIn" => self.fade_in_line(op),
                "ColorFade" => self.color_fade(op),
                "Flash" => self.flash_line(op),
                "Shake" => self.shake_line(op),
                "SetEntities" => self.set_events(&op.s[0]),
                "AddAirShipMoveTask" => self.flight_move(op),
                "AddAirShipRotateChangeTask" => self.flight_turn(op),
                "AddAirshipUpDownMoveTask" => self.flight_lift(op),
                "AddAirShipFlightAltitudeChangeTask" => self.flight_climb(op),
                "StartAirShipAutoManipulate" => self.start_flight(),
                // The scene from here may be skipped, to that map, entrance
                // and script; 0 ends it.
                "SetEventSkipMode" => self.skip_to = (i[0] > 0 && !op.s[0].is_empty()).then(|| (i[0], i[1], op.s[0].clone())),
                "FreeRes" | "SyncAI" => {}
                "ShowHelpAndExit" => self.controls_help(),
                "ChangeView" => self.change_view(&mut run, op),
                "ScreenEffect" => self.screen_effect(op),
                "Water" => self.water_line(op),
                "ShowMapTitle" => self.show_map_title(op),
                "HidePlayer" => self.hide_player(),
                "HideMob" | "RestoreMob" => self.hide_others(op),
                "ChangeMap" => end = self.change_map(op),
                "ChangeScript" => end = self.change_script(op),
                "Encount" | "EncountBoss" if self.probe.contains_key("nofight") => return End::Done,
                "Encount" | "EncountBoss" => end = self.encounter_line(op),
                "TreasureBox" => self.treasure_box(op),
                "GetItem" => self.get_item(op),
                "UseItem" => {
                    self.s.take(i[0], i[1].max(1));
                }
                "SetGilTag" => self.f.blanks.gil = self.d.gil_group(i[0]),
                "RemoveGil" => self.pay_gil(op),
                "RecoveryHP" | "RecoveryMP" => self.recover(op),
                "RemoveCondition" => self.remove_condition(op),
                "AddTelepoCache" => self.s.telepo.push([i[0], i[1], i[2], i[3]]),
                "RemoveTelepoCache" => self.s.telepo.clear(),
                "CastTelepo" => end = self.cast_telepo(op),
                "PlayBGM" => self.play_tune(op),
                "StopBGM" => self.end_tune(channel(i[0]), r[0]),
                "PauseBGM" => self.pause_tune(op),
                "ReplayBgm" => self.replay_tune(r[0]),
                "WaitBgmTiming" => self.wait_for_tune(op),
                // Music and sounds are read when played; nothing to make ready.
                "ReadyBGM" | "LoadSE" => {}
                // i1 1 holds the place's sound, 0 lets it go on.
                "PauseEnvSe" => self.mixer().lock().unwrap().hold_place(channel(i[0]), i[1] > 0, r[0]),
                // the player's music (0) or sounds, times this, in so many seconds
                "SetVolume" => self.mixer().lock().unwrap().tell_volume(i[0] != 0, r[1], r[0]),
                "BackdropColor" => self.backdrop_color(op),
                "SyncBGM" => self.sync_tune(channel(i[0])),
                // Scenes seen from the air start on their music alone: the
                // shared field set's engine drone (the propeller) is not heard
                // over the Red Wings in the original's opening.  Their own
                // sounds, like FFI's thunder, still play.
                "PlaySE" if self.f.bird && self.d.s("se_asset", i[0], "se_name") == "ff0_field" => {}
                "PlaySE" => self.play_sound(op),
                "StopSE" => self.mixer().lock().unwrap().stop_se(i[0], r[0]),
                "PlayEnvSe" => self.play_place_sound(op),
                "StopEnvSe" => self.end_place_sound(channel(i[0]), r[0]),
                // FFV: the tune at a speed [speed, seconds] (1.4 as the
                // Ronka ruins fall; 1 again); the place's sound at a pitch
                // (0.5).
                "PitchBGM" => self.mixer().lock().unwrap().pitch_tune(channel(i[0]), if r[0] > 0.0 { r[0] } else { 1.0 }, r[1]),
                "PitchEnvSe" => self.mixer().lock().unwrap().pitch_place(channel(i[0]), if r[0] > 0.0 { r[0] } else { 1.0 }, r[1]),
                "ExecDamageFloor" => self.damage_floor(op),
                "SyncSE" => self.sync_sound(op),
                "AutoSave" => self.auto_save_line(),
                "OpenSaveWindow" => self.open_save_window(),
                "GoToTitle" => end = self.go_to_title(),
                "SetVehicle" if matches!((self.d.i("transportation", op.i[0], "type_id"), self.d.game), (11, _) | (9, 1..=4 | 6)) => self.set_chocobo(op),
                "SetVehicle" if self.d.ways.two_airships && matches!(op.i[0], 4 | 5) => self.set_airship(op),
                "SetVehicle" => self.s.set_vehicle = op.i[0],
                "OnTheVehicle" if self.d.ways.two_airships => self.on_the_vehicle(op),
                "SwitchVehicleActive" => self.s.airship_hidden = op.i[0] == 0,
                "ChangeGpsData" => {
                    self.s.gps = op.i[0];
                    let map = self.d.i("gps", op.i[0], "map_id");
                    self.s.world_at = self.s.world_at.filter(|w| w.0 == map);
                }
                // Whether the leader's touch scripts run (0 off, 1 on) while
                // the airship scenes play; ours run the scenes' own scripts
                // regardless, so this changes nothing here.
                "ChangeScriptAtOnTrigger" => {}
                // The chocobo's rider-only poses (FFVI): ours draws the rider
                // and the bird as one.
                "SetAnimOnlyJockey" | "ResetAnimOnlyJockey" => {}
                "LoseVehicle" if op.i[0] == self.s.mount && self.s.mount > 0 => self.lose_chocobo(),
                "LoseVehicle" if self.d.ways.two_airships && matches!(op.i[0], 4 | 5) => self.lose_airship(),
                "LoseVehicle" => self.lose_armor(op),
                "RideVehicleNPC" => self.ride_vehicle(op),
                // The last fight's end, into the script's variable 0.
                // Who leads the party just spoken to, by character number.
                "SysCall" if op.s[0] == "RTS：他パーティと会話" => run.local[0] = self.party_ahead(),
                "SysCall" if op.s[0] == "獣ヶ原にいる" => run.local[0] = self.on_veldt() as i32,
                "SysCall" if op.s[0] == "戦闘結果取得" => run.local[0] = self.battle_result,
                "SysCall" if op.s[0] == "光の道判定" => self.path_of_light(&mut run),
                "SysCall" if op.s[0].starts_with("光の道ポリライン") => self.f.lines_held = op.s[0].ends_with("停止"),
                "SysCall" => end = self.sys_call(&op.s[0]),
                other => {
                    if std::env::var_os("FFPR_TRACE").is_some() {
                        eprintln!("not handled: {other}");
                    }
                }
            }
            if let Some(e) = end {
                return e;
            }
        }
    }
    fn mark_box(&mut self) {
        if self.f.pending_box > 0 {
            self.s.flags.insert((5, self.f.pending_box - 1));
        }
    }
    /// Takes the leader's present spot as the party's place.
    pub(crate) fn sync_place(&mut self) {
        let e = self.man();
        let (x, y, layer, dir) = (e.tx(), e.ty(), e.layer, e.dir);
        if x >= 0 && y >= 0 {
            (self.s.at.x, self.s.at.y, self.s.at.layer, self.s.at.dir) = (x, y, layer, dir);
        }
    }
    /// Scenes that may be skipped here though the original has no skip mark in
    /// them. Whatever the skipped part would have left behind is done here.
    fn own_skips(&mut self, n: &str) {
        match (self.d.game, n) {
            // Tycoon, Galuf and Lenna, the meteor: on to Bartz in the world;
            // the scenes set nothing the story needs.
            (5, "sc_e_0001") => self.skip_to = Some((1, 1000, "sc_e_0001_9".to_string())),
            (5, "sc_e_0001_9") => self.skip_to = None,
            // Terra's memory of Kefka and the crown: on to the cave.
            (6, "sc_e_0017_2") => self.skip_to = Some((318, 1, "sc_e_0017_4".to_string())),
            (6, "sc_e_0017_4") => {
                self.skip_to = None;
                if let Some(k) = self.d.cond_of_type(crate::battle::IN_ARMOR) {
                    self.s.party.iter_mut().for_each(|c| c.cond.retain(|&c| c != k));
                }
            }
            _ => {}
        }
    }
    /// Leaves a skipped scene: everything of it stops, and the scene its
    /// script named goes on from its map and entrance.
    fn skip_scene(&mut self) -> End {
        self.skipping = false;
        let Some((map, at, script)) = self.skip_to.take() else { return End::Done };
        // (what `sc_e_0017_3` does at its end)
        if self.d.game == 6 && script == "sc_e_0017_4" {
            self.end_tune(PLACE, 0.7);
        }
        // (estimated: the order that ends it may be in the part skipped)
        self.shake.stop();
        self.f.jobs.clear();
        self.f.open_msg = None;
        self.f.staff = None;
        // (one the scene began; the map's own begins again on arriving)
        for ch in [PLACE, OTHER] {
            self.end_place_sound(ch, 0.3);
        }
        self.sounds_leave(map, false);
        if self.f.fade.1 < 1.0 {
            self.fade_out(0xff000000, 0.3);
        }
        self.s.ride = 1;
        self.enter_map(map, at);
        self.f.title = None;
        End::Then(script)
    }
}

enum End {
    Done,
    Then(String),
    Title,
    Reload,
}
