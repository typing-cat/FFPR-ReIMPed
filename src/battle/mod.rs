//! Fights.  The sums follow MECHANICS.md ("Battle").
//!
//! Here: what a fight and those in it are made of. `setup` opens it, `turns`
//! runs it, `orders` asks the player, `foes` thinks for the others, `blows`
//! carries out, `sums` counts, `draw` shows, `end` hands out the winnings.
//! `five` is FFV's own; `six_*` and `story` (its battle scripts) FFVI's.
mod arms;
mod below;
mod blows;
mod come;
mod copies;
mod deeds;
mod draw;
mod effects;
mod end;
mod fall;
mod five;
mod foe_facts;
mod foes;
mod ground;
mod halt;
mod orders;
mod panel;
mod room;
mod setup;
mod six_asked;
mod six_control;
mod six_effects;
mod six_hits;
mod six_jump;
mod six_lists;
mod six_lore;
mod six_moves;
pub(crate) mod six_orders;
mod six_places;
mod six_poses;
mod six_possess;
mod six_spoils;
mod six_states;
pub(crate) mod six_sums;
mod six_throw;
mod six_time;
mod story;
mod story_calls;
mod story_plays;
mod sums;
mod turns;
mod watching;

use crate::data::ways::Rules;
use crate::data::{Data, Kind};
use crate::device::audio::{OTHER, PLACE};
use crate::device::platform as pad;
use crate::draw::gfx::{self, Img, Opt, CYAN, GREEN, GREY, O, RED, WHITE, YELLOW};
use crate::fx;
use crate::game::ui::Key;
use crate::game::{Game, W};
use crate::rules::*;
use crate::script::channel;
use crate::world::map::Sheet;
pub use draw::*;
pub use panel::*;
use setup::*;
use six_lists::Low;
use six_sums::*;
use std::collections::HashMap;
use std::rc::Rc;
pub use sums::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Won,
    Fled,
    Lost,
}

/// How far above its machine's foot a rider in Magitek armor sits (the
/// original's battle meshes: the rider's `pos` is 24 above the armor's).
const RIDER_UP: f32 = 24.0;

/// One line of a battle script: its order and numbers (i, r) and words (s).
#[derive(Clone)]
pub struct Line {
    op: String,
    i: Vec<i32>,
    r: Vec<f32>,
    s: Vec<String>,
}

/// The condition of whoever rides in Magitek armor (`condition_type`).
pub(crate) const IN_ARMOR: i32 = 607;
/// Anyone in the fight.
#[derive(Clone, Default)]
pub struct Unit {
    /// The foe this hero has under Control (FFVI).
    holds: Option<usize>,
    /// Conditions that come with who one is or what one wears: back again
    /// after a fall (FFV, FFVI).
    worn: Vec<i32>,
    /// What one is without a monster's ways (Rage): absorbs, nothing from,
    /// weak, resists, safe from, its kinds.
    tame: Option<[Vec<i32>; 6]>,
    fell: bool,
    /// Its kind when Libra told its HP (0: never).
    told: i32,
    /// The kind it was first seen as, and the conditions it had then.
    born: (i32, Vec<i32>),
    /// FFVI: what time has done to it; stopped, asleep or frozen.
    clock: six_time::Clock,
    still: bool,
    /// Confused, and takes its own side for the other (`turns_on_its_own`).
    muddled: bool,
    zombie: bool,
    /// Banished: out of sight, and nothing raises them.
    lost: bool,
    /// FFVI: seconds since the fight began, or since their last-gasp attack.
    rested: f32,
    /// FFVI: the gil a monster has thrown away (it still leaves all of it).
    thrown: i32,
    ghost: bool,
    pub hero: Option<usize>,
    pub monster: i32,
    pub name: String,
    pub hp: i32,
    pub mhp: i32,
    pub st: Stats,
    pub int: i32,
    pub luck: i32,
    pub agi: i32,
    pub lv: i32,
    /// (condition, rounds since it began)
    pub cond: Vec<(i32, i32)>,
    pub resist: Vec<i32>,
    pub weak: Vec<i32>,
    /// Elements that do no harm, and those that heal.
    pub null: Vec<i32>,
    pub absorb: Vec<i32>,
    pub safe: Vec<i32>,
    pub species: Vec<i32>,
    /// A foe's magic points (a hero's are on the party's record).
    pub mp: i32,
    /// Elements and species this one's weapon is good against, and what it adds.
    pub hit_weak: Vec<i32>,
    pub hit_species: Vec<i32>,
    pub adds: i32,
    pub adds_el: i32,
    pub boss: bool,
    /// How it leaves the fight when beaten.
    pub fall: fall::Fall,
    /// An end of its own is playing: an effect takes it apart (Kefka).
    pub ends: bool,
    pub gone: bool,
    pub defending: bool,
    /// Place on the 320x240 field: middle of the feet.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub sprite: usize,
    pub pose: &'static str,
    /// A foe who acts like a hero: the picture for each pose.
    pub guises: Vec<(String, usize)>,
    pub shift: f32,
    pub blink: f32,
    /// Which of the nine places of the formation.
    pub place: i32,
    /// Flashes white before acting.
    pub glow: f32,
    pub fade: f32,
    pub armed: bool,
    /// Not on the field yet; how a foe is coming, and for how many seconds.
    pub away: bool,
    pub coming: Option<(come::Way, f32)>,
    /// FFVI's own numbers (its formulas, `six_physical` and `six_magic`):
    /// vigor, battle power, magic power, magic defence, evasion and hit rate.
    pub six: Six,
    /// FFVI: its things were stolen already (a monster has them only once).
    pub robbed: bool,
    /// FFVI: its battle script's own numbers (VariableAssign, ValueCalc).
    pub ai_vars: [i32; 16],
    /// Its script's turns: which of a table's moves comes next, the number
    /// of the table last begun, and the moves counted since.
    pub ai_turn: i32,
    pub ai_table: i32,
    pub ai_line: i32,
    /// FFVI: whether it has had a turn yet (FirstAttackAct).
    pub ai_acted: bool,
    /// FFVI: its mode (ModeSet, ModeCount), how long its lines' words stay
    /// up (ExecMsg, seconds) and the words it says after its next move
    /// (AttackAfterMes).
    pub ai_mode: i32,
    pub ai_msg_secs: f32,
    pub ai_after: Vec<String>,
    pub ai_after_said: bool,
    /// FFVI: drawn in its shell and out of reach (condition 67, which
    /// Ymir's shell puts on and takes off its head every ten seconds: its
    /// moves 776 and 738, functions 9 and 11 of condition 67).  It takes no
    /// turns and nobody can pick it, but it has not fallen.
    pub hidden: bool,
    /// Drawn the other way round (a scene's `isSpriteReverse`).
    pub flip: bool,
    /// Faces the other way than usual (FFVI's back, pincer and side attacks).
    pub turn: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Six {
    /// FFVI relics: percent more physical and magic damage (Gigas Glove,
    /// Hero's Ring, Earring), a second weapon's power (Genji Glove), four
    /// blows at half (Master's Scroll), a two-handed grip (Gauntlet), sure
    /// hits (Sniper Eye).
    pub phys_up: i32,
    pub mag_up: i32,
    pub bp2: i32,
    pub four: bool,
    pub grip: bool,
    pub sure: bool,
    /// FFVI rows: in the back row (half the harm given and taken by blows,
    /// unless the weapon reaches: `weapon.back_flag`).
    pub back: bool,
    pub reach: bool,
    /// The defence as an imp.
    pub imp_def: i32,
    pub vig: i32,
    pub bp: i32,
    /// A hero's own attack, on top of each weapon's.
    pub own: i32,
    pub mag: i32,
    pub mdef: i32,
    pub eva: i32,
    pub hit: i32,
    /// The weapons' rows, right and left (0 none); with the Genji Glove on.
    pub arm: i32,
    pub arm2: i32,
    pub genji: bool,
    /// Which of the weapons strikes, in a plain attack.
    pub hand: usize,
    /// This blow: a plain Attack, by one with this many MP; coming down
    /// from a jump, in halves (3 = x 1.5, 4 with a spear).
    /// Thrown (`raw`): defence and rows don't count.
    pub plain: bool,
    /// This blow is a critical one for certain.
    pub hard: bool,
    pub raw: bool,
    /// A move with a power of its own (`own_power`): the back row doesn't
    /// weaken it, no defence holds it off; its element, and the weapon
    /// whose odds of a critical hit it has.
    pub front: bool,
    pub pierce: bool,
    pub element: i32,
    pub odds_of: i32,
    pub mp: i32,
    pub jump: i32,
}

impl Unit {
    pub fn up(&self) -> bool {
        !self.gone && self.hp > 0 && !self.has(KO()) && !self.has(STONE())
    }
    pub fn has(&self, c: i32) -> bool {
        self.cond.iter().any(|k| k.0 == c)
    }
    /// FFVI: in a tentacle's grip (condition 63).
    pub fn held(&self) -> bool {
        self.hero.is_some() && self.has(GRIPPED)
    }
    /// FFVI: healing harms it (species 1, or made so by Overcast's end).
    /// Off the ground (Float).
    pub fn afloat(&self, d: &Data) -> bool {
        self.cond.iter().any(|c| d.i("condition", c.0, "condition_type") == 409)
    }
    pub fn undead(&self) -> bool {
        self.zombie || self.species.contains(&1)
    }
    pub fn can_act(&self) -> bool {
        self.up() && !self.hidden && !self.still && !self.held() && !self.has(SLEEP()) && !self.has(PARALYSIS())
    }
    /// Sum of a lasting battle bonus.
    pub fn bonus(&self, d: &Data, what: i32) -> i32 {
        self.cond
            .iter()
            .map(|&(c, _)| {
                let g = d.i("condition", c, "parameter_group_id");
                let t = d.t("parameter_group");
                if g == 0 {
                    return 0;
                }
                t.ids
                    .iter()
                    .filter(|&&i| t.i(i, "group_id") == g && t.i(i, "parameter_id") == what)
                    .map(|&i| t.i(i, "value") * if t.i(i, "vertical_id") == 2 { -1 } else { 1 })
                    .sum()
            })
            .sum()
    }
    pub fn attack(&self, d: &Data) -> i32 {
        (self.st.atk + self.bonus(d, 10)).clamp(0, 255)
    }
    pub fn defence(&self, d: &Data) -> i32 {
        (self.st.def + self.bonus(d, 11)).clamp(0, 255)
    }
    pub fn evasion(&self, d: &Data) -> i32 {
        (self.st.eva + self.bonus(d, 17)).clamp(0, 255)
    }
    pub fn accuracy(&self, d: &Data) -> i32 {
        (self.st.acc + self.bonus(d, 16)).clamp(0, 255)
    }
    /// Elements warded off, including the Nul… spells.
    pub fn wards(&self, d: &Data) -> Vec<i32> {
        let mut v = self.resist.clone();
        for &(c, _) in &self.cond {
            v.extend(d.attributes(d.i("condition", c, "attribute_group_id")).into_iter().filter(|a| a.1 == 2).map(|a| a.0));
        }
        v
    }
}

/// How long a fighter holds each pose of a swing.
pub const POSE_SECS: f32 = 0.1;

/// A hero's strike pose, weapon down, for each swing (anim logs: 0.13 s).
pub const STRIKE_SECS: f32 = 0.13;

/// The raised pose before a second or later swing is only a frame or two.
pub const RERAISE_SECS: f32 = 0.033;

/// From the last hit spark fading to the damage showing (anim logs: 0.14 s).
pub const DAMAGE_DELAY: f32 = 0.14;

/// How long a damage number stays (anim logs: 0.7 s).
pub const POP_SECS: f32 = 0.7;

/// Each digit of a number hops this much later than the one on its left.
pub const DIGIT_LAG: f32 = 0.033;

/// Pause after a fighter steps back before the next one moves (anim logs:
/// 0.36 s from the damage leaving to the next swing, stepping included).
pub const BETWEEN_SECS: f32 = 0.16;

/// The command window slides in from the left at every hero's turn.
pub const SLIDE_SECS: f32 = 0.26;

/// An order list left for a moment: whose it was, the place on it, its page, how
/// long both shoulder buttons were held, how far it had slid in, `turn`, and the
/// command whose list was open over it (0: none).
type Left = (usize, usize, usize, f32, f32, u8, i32);
/// Slot's reels: what each shows, where a stopped one rests, how far it has turned.
type Reels = ([usize; 3], [Option<usize>; 3], [f32; 3]);
pub const SLIDE_DOTS: f32 = 53.0;

/// A foe about to strike flashes this many times...
pub const FLASHES: i32 = 2;

/// ...each lasting this long, lit for half of it.
pub const FLASH_SECS: f32 = 0.2;

/// Most blows that still take one, two or three swings; more take four.
pub const SWING_STEPS: [i32; 3] = [1, 6, 11];

/// The condition types scenes lay on people and take off again (V, VI).
const SCENE_GIVEN: [i32; 6] = [521, 522, 607, 676, 677, 684];

/// The sheet a changed hero is drawn from: an imp, Terra in Trance.
fn form<'a>(forms: &'a [Option<Rc<Sheet>>; 2], u: &Unit) -> Option<&'a Rc<Sheet>> {
    if u.has(IMP) {
        return forms[1].as_ref();
    }
    forms[0].as_ref().filter(|_| u.has(TRANCE))
}

/// The move behind the command Trance.
const TRANCE_MOVE: i32 = 6;

/// Umaro takes no orders (condition type 622).
const OWN_WAY: i32 = 59;

/// FFVI's conditions with rules of their own, by row of its table: Shell and
/// Protect and their lasting kinds (types 412, 19), Slow (16), Zombie (34),
/// countering (613), in a tentacle's grip (627), out of sight (625), not to be
/// aimed at (667), the painting's face turned away (673).
const SHELL: [i32; 2] = [22, 94];
const PROTECT: [i32; 2] = [23, 93];
const SLOWED: i32 = 25;
const ZOMBIE: i32 = 15;
const COUNTERS: i32 = 48;
const GRIPPED: i32 = 63;
const UNSEEN: i32 = 67;
const NOT_AIMED_AT: i32 = 76;
const TURNED_AWAY: i32 = 84;
/// The Fanatics' Tower's rule (type 670), Imp (601), Shadow's dog (618).
const TOWER: i32 = 78;
const DOG: i32 = 52;

/// (14 in FFVI, 16 in FFV)
const DOOM: [i32; 2] = [14, 16];

/// How long a line a monster says stays up (`AttackAfterMes` and moves of
/// type 34; estimated from the messages' own 3 s at the slowest).
const LINE_SECS: f32 = 2.0;

/// How long each line of Libra stays (`ScanBattleFunction.IsFunctionEnd`).
const SCAN_SECS: f32 = 1.5;

/// Added to a target: its whole side is meant.
const ALL: usize = 1 << 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Nothing,
    Attack(usize),
    Defend,
    Flee,
    /// Ability, target, charge level used (-1 none), item spent (content id).
    Cast {
        ab: i32,
        target: usize,
        level: i32,
    },
    Item {
        content: i32,
        target: usize,
    },
    /// FFVI's Steal (Locke), and Mug: a blow and a steal at once.
    Steal {
        target: usize,
        mug: bool,
    },
    /// FFVI's Tools (Edgar): a machine from the bag, kept after use.
    Tool {
        content: i32,
        target: usize,
    },
    /// FFVI's Throw (Shadow): a weapon or scroll from the bag, used up.
    Throw {
        content: i32,
        target: usize,
    },
    /// FFVI's Jump: a blow from above, half again as strong.
    Jump(usize),
    /// The way down, by this move; the target is a place past everyone if
    /// any foe will do.
    Fall {
        ab: i32,
        target: usize,
    },
    /// FFVI's Sketch (Relm): one of the drawn monster's own moves.
    Sketch(usize),
    /// FFV's Catch (Beastmaster): a weakened monster is taken along.
    Catch(usize),
    /// FFV's Release: the caught monster lets loose one of its moves.
    Release(usize),
}

/// What a thing in a list does, at the foot of the list's window; a long text
/// takes two lines.
fn about(hi: &mut Img, t: &str) {
    let lines = crate::draw::gfx::wrap(t, 560);
    for (k, l) in lines.iter().take(2).enumerate() {
        hi.text(40, if lines.len() > 1 { 284 + 20 * k as i32 } else { 304 }, l, YELLOW);
    }
}

/// How a fighter was before a move.
pub(super) struct Before {
    hp: i32,
    cond: Vec<(i32, i32)>,
    up: bool,
}
/// Where fighter `k` stood before their moves began, and where they belong.
pub(super) struct Stood {
    k: usize,
    x: i32,
    y: i32,
    shift: f32,
    home: (i32, i32),
}
pub struct Battle {
    /// The words over the party's window.
    caption: halt::Caption,
    pub units: Vec<Unit>,
    /// The group's battle flags (see `Data::battle_flags`).
    pub flags: Vec<i32>,
    /// The fight has no tune of its own, so the map's music plays on
    /// (FFIV's Red Wings fights in the opening).
    pub keep_music: bool,
    /// When a death sound last began, so that foes falling together sound once.
    death_at: (f32, i32),
    backdrop: Option<Img>,
    /// What moves on it, if anything does.
    field: Option<ground::Ground>,
    /// The field's name and which of its pictures is up.
    painted: (String, i32),
    /// The ground fought on (`battle_background_asset`): now, and at first.
    ground: (i32, i32),
    /// FFVI: who last ordered which dance (its group).
    danced: Vec<(usize, i32)>,
    /// Whose dance has been chosen and has yet to begin.
    begins: Vec<usize>,
    /// FFVI: the move just made drew a plain blow.
    drew_blow: bool,
    /// FFVI: time goes on although a hero is being asked; the list was left
    /// for a moment, whose it was with the place on it, its page and how long
    /// both shoulder buttons were held; when the next order given is due.
    flowing: bool,
    paused: bool,
    resume: Option<Left>,
    /// Where the lists and the pointer over the commands were left, the
    /// innermost first (`steps_aside`); a Slot's reels; Dualcast's first spell.
    trail: Vec<[usize; 4]>,
    reels: Option<Reels>,
    first_of_two: Option<Act>,
    /// Who chose Row while a move was shown: they step after it.
    rows_due: Vec<usize>,
    /// The party is running away: no more orders.
    fled: bool,
    /// Heroes whose gauge is full, waiting to be given orders.
    ready: Vec<usize>,
    /// FFVI: how much of the fight has been drawn, and up to where orders may
    /// be given while a move is shown (`ask_meanwhile`).
    lived: f32,
    until: Option<f32>,
    due_at: f32,
    /// Seconds a hero has been waiting for orders while moves were shown. The
    /// original takes orders meanwhile; here time stands still as long.
    owed: f32,
    /// Seconds that ran by on the open list since it was last left.
    listed: f32,
    /// Who has an order waiting or is acting.
    busy: Vec<usize>,
    /// Who has given an order that isn't carried out yet.
    waits: Vec<usize>,
    /// When the fight was won.
    won: Option<f32>,
    pics: Vec<Img>,
    /// Each monster picture's shadow on the ground, and the row of the picture
    /// it starts under.
    shadows: Vec<(Img, i32)>,
    /// Which dots of a falling foe go first.
    dots: fall::Dots,
    growth: come::Growth,
    sheets: Vec<Option<Rc<Sheet>>>,
    /// FFVI: the party fights from its Magitek armour (the field's armour,
    /// `Save::armor`): the machine's own battle picture, the rider over it,
    /// and Magitek for orders.
    mech: Option<Rc<Sheet>>,
    /// The foe the next step out heads for, and where a figure that walked
    /// out stood (its row) before it did.
    aim: Option<usize>,
    walked: Vec<(usize, i32)>,
    pops: Vec<Pop>,
    digits: Digits,
    show: Option<fx::Show>,
    /// Further hit sparks running at the same time, one for every swing.
    echoes: Vec<fx::Show>,
    /// The signs of lasting conditions: who, which effect, and its picture.
    marks: Vec<(usize, i32, fx::Show)>,
    trails: Vec<copies::Trail>,
    room: room::Room,
    /// FFVI: moves that come by themselves after a wait (`six_jump`).
    later: Vec<(usize, Act, f32)>,
    /// When the move now carried out began, by the fight's clock.
    began: f32,
    /// FFVI: where the one leaping belongs, and which picture of a blade
    /// falls ahead of them.
    leaps: Option<(i32, i32)>,
    falls_with: Option<usize>,
    /// FFVI: what is being done is Sketch's move.
    sketches: bool,
    /// FFVI: the conditions a move will leave everyone with, worked out before
    /// it is shown, and whether they are to be seen already (then what they
    /// had is kept here).
    coming: Vec<(usize, Vec<(i32, i32)>)>,
    come: bool,
    /// Whom an effect has made vanish, until when: they don't come back into
    /// view before the move has done its work (Banisher).
    vanished: (Vec<usize>, f32),
    scene: fx::Scene,
    /// The sheet that some layers of an effect are gathered on.
    sheet: Vec<u32>,
    banner: String,
    /// What is left of a critical hit's flash, and of the moment before it.
    flash: f32,
    zoom: f32,
    /// Weapons in a hand or in the air.
    arms: Vec<arms::Arm>,
    /// Who paints a monster (Sketch), and its picture.
    drawn: (Option<usize>, usize),
    /// A hero who is light and flies (Possess).
    light: Option<six_possess::Light>,
    /// Which blow of how many a hero's attack is at (0 of 1).
    blow: (usize, usize),
    active: Option<usize>,
    last: Vec<Act>,
    spoils: bool,
    /// FFVI: a plain Attack is being made (its weapon's own routine may join
    /// in), whether the last blow hit, and what Ragnarok turned foes into.
    plain: bool,
    landed: bool,
    prizes: Vec<i32>,
    /// FFVI: the last order a hero gave (for Gogo's Mimic).
    last_hero: Option<Act>,
    /// What tours see as the screen: "battle", or "command" and "spells"
    /// while a hero is given orders.
    screen: &'static str,
    /// The formation (`monster_party` row) being fought.
    formation: i32,
    /// FFVI: heroes who have called their esper this fight (once each).
    summoned: Vec<usize>,
    /// FFVI: the Lores Strago has watched in this fight.
    lores: Vec<i32>,
    /// What the 2nd display tells of each kind of foe, the names of the
    /// elements, and whether the Veldt didn't have this formation before.
    facts: Vec<(i32, foe_facts::Facts)>,
    elements: Vec<(i32, String)>,
    new_here: bool,
    /// What each member was told to do this round, for the party window.
    said: Vec<String>,
    /// "2 HITS" beside whoever was struck.
    /// The spell being cast reaches more than one.
    shared: bool,
    /// FFVI: whom the move in hand is for, and the gil thrown with it.
    aims: i32,
    hurled: Option<i32>,
    struck: Option<(usize, i32)>,
    pub round: i32,
    speed: f32,
    /// The field giving way as the fight begins, and whether the party's own
    /// figure stands on it.
    veil: Option<(fx::Show, bool)>,
    /// How large and how clear the backdrop is meanwhile.
    back: (f32, f32, u32),
    /// FFVI's time gauges, one for each in the fight (0 empty, 1 full),
    /// empty while the fight is fought in rounds.
    atb: Vec<f32>,
    /// Seconds of fighting so far (FFVI's IsTimerJump).
    clock: f32,
    /// FFVI: when each fighter's given order may be carried out.
    cast_at: Vec<f32>,
    /// FFVI: what is left of the Trance, in seconds; the rings that cast
    /// Shell or Protect once on who is nearly fallen, and have.
    trance: f32,
    /// How much this Trance began with: the green gauge shows the share left.
    tranced: f32,
    rings: Vec<(usize, i32)>,
    /// Terra's sheet in Trance, and the imps'; whom Interceptor jumped at.
    forms: [Option<Rc<Sheet>>; 2],
    dog: Option<(usize, usize)>,
    /// FFVI: how the fight opened (1 normal … 5 first strike).
    opening: u8,
    /// FFVI: the battle script running beside an ordinary fight
    /// (`monster_party.script_name`, e.g. sc_b_0011 at the Whelk): its lines,
    /// where it stopped (at a SyncBattleAI), its own numbers, and whether it
    /// has hidden the command windows.
    side: Vec<Line>,
    side_pc: usize,
    side_vars: [i32; 16],
    side_calls: Vec<usize>,
    hide_ui: bool,
    /// What that script has going on.
    story: story::Story,
    /// Further moves a monster makes in the same turn (FFVI's LoopAct).
    extra: std::collections::VecDeque<(usize, Act)>,
    /// FFVI: a move made right after a hero's own (Dualcast's second
    /// spell, a controlled monster's move): whose turn, who moves, what.
    twin: Vec<(usize, usize, Act)>,
    /// FFVI: the command being given (`command`; 0 changing equipment), what
    /// the bottom windows show, the commands offered and the one chosen, and
    /// who is pointed at.
    asked: i32,
    low: Low,
    offered: (Vec<(String, bool)>, usize),
    aimed: Vec<usize>,
    /// What was stolen since a test's last move.
    took: Vec<i32>,
    /// FFVI: what the Golem still takes for the party, and the elements a
    /// Force Field keeps from everyone.
    golem: i32,
    rules: Rules,
    /// Seconds of the fight not yet dealt with (`six_pass`).
    passed: f32,
    /// FFVI: the one clock all monsters' timed script lines go by
    /// (`script_due`), and whether it stands still.
    script_clock: f32,
    script_clock_held: bool,
    warded: Vec<i32>,
    /// FFVI: heroes fighting by themselves (Rage, Dance) and the ability
    /// group their moves come from.
    auto: Vec<(usize, i32)>,
}

/// What a hero did to a monster, as FFVI's battle scripts ask about it.
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    /// Who did it (usize::MAX: nobody).
    by: usize,
    /// The kind of move: its ability's `type_id` (4 Fight, 9 an esper, 1
    /// magic, 601 Bushido and so on); -1 an item, a tool or a throw.
    kind: i32,
    ab: i32,
    item: i32,
    physical: bool,
    damaged: bool,
    /// The element of what struck (attribute id: 1 fire, 2 ice, 3
    /// lightning, 4 earth, 5 water, 6 poison, 7 holy, 8 wind), 0 none.
    el: i32,
    /// Whom it struck, when a friend is asked (usize::MAX: the one asked).
    who: usize,
}

impl Default for Struck {
    fn default() -> Struck {
        Struck { by: usize::MAX, kind: 0, ab: 0, item: 0, physical: false, damaged: false, el: 0, who: usize::MAX }
    }
}

#[derive(Clone, Copy, Debug)]
enum Ev {
    /// Before the gauges run (`foes_begin`).
    Start,
    Turn,
    Hit(Struck),
    Death,
}

/// Battle flags (`BattleFlagType`, numbered from 1 in the game's order).
const MAY_LOSE: i32 = 1;
const AUTO: i32 = 2;
const NO_RESULT: i32 = 3;
const NO_FANFARE: i32 = 4;
const NO_FANFARE_NO_RESULT: i32 = 10;
const NO_EXP: i32 = 11;
const NO_GIL: i32 = 12;
const NEVER_LOST: i32 = 23;

/// Flags of FFVI's moves: sure to hit, the same for each of many, past defence.
const SURE: i32 = 1;
const UNDIVIDED: i32 = 2;
const PIERCES: i32 = 5;

/// `Act::Cast` level for a spell paid with MP rather than a charge.
const MP_CAST: i32 = -2;

/// FFVI: a command's own technique, free (Bushido, Blitz, Dance, Rage, Pray).
const CMD_CAST: i32 = -5;

/// Kefka before the esper (condition type 669): he takes poses, and rests in
/// `Idle_00` as his sheet has it, not turned about.
const ON_STAGE: i32 = 81;

/// A character's battle picture turned to face the party.
fn facing_foe(s: &crate::world::map::Sheet) -> Option<Img> {
    let &(x, y, w, h) = s.rects.get("Default_00")?;
    let mut im = Img::new(w, h);
    for q in 0..h {
        for p in 0..w {
            im.px[(q * w + p) as usize] = s.img.px[((y + q) * s.img.w + x + w - 1 - p) as usize];
        }
    }
    Some(im)
}

/// `Act::Cast` level for FFVI's Magitek: free, and not stopped by silence.
const TEK_CAST: i32 = -3;

/// FFVI's Magitek (ability group 7): the first three beams and Healing
/// Force for anyone in the armour, all eight for Terra (the original's menu
/// for Wedge in the Narshe mines: Fire, Thunder and Ice Beam, Healing Force).
const TEK_ALL: [i32; 8] = [218, 219, 220, 221, 222, 223, 224, 225];
const TEK_SOME: [i32; 4] = [218, 219, 220, 222];

/// The windows along the bottom: commands, enemies and party.
const WIN_Y: i32 = 368;
const FOES_X: i32 = 126;
const PARTY_X: i32 = 290;

impl Battle {
    pub fn heroes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.units.len()).filter(|&i| self.units[i].hero.is_some())
    }
    pub fn foes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.units.len()).filter(|&i| self.units[i].hero.is_none())
    }
    pub fn foes_up(&self) -> Vec<usize> {
        self.foes().filter(|&i| self.units[i].up() && !self.units[i].hidden).collect()
    }
    /// The foes that can be picked: not Vargas behind his bears (condition
    /// 76, NotTargeting) while anyone else stands.
    pub fn foes_open(&self) -> Vec<usize> {
        let up = self.foes_up();
        let open: Vec<usize> = up.iter().copied().filter(|&i| self.rules != Rules::Six || !self.units[i].has(NOT_AIMED_AT) && !self.aloft(i)).collect();
        if open.is_empty() || self.atb.is_empty() {
            up
        } else {
            open
        }
    }
    pub fn heroes_up(&self) -> Vec<usize> {
        self.heroes().filter(|&i| self.units[i].up()).collect()
    }
    fn hero_at(&self, i: usize) -> usize {
        self.heroes().nth(i).unwrap()
    }
}
