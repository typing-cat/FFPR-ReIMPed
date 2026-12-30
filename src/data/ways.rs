//! How the six games differ where no table of theirs says so: one named
//! setting for each difference, so that shared code never asks which game it is.
//! Files that belong to one game (`six*`, `five`, `story` …) may ask.

/// Whose rules a fight follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rules {
    One,
    /// FFII, FFIII and FFIV as far as they are done.
    Classic,
    Five,
    Six,
}

/// Whose menu screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screens {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
}

pub struct Ways {
    /// The row of KO in the `condition` table; seven more follow it in the
    /// same order (`rules/cond.rs`).
    pub first_cond: i32,
    /// Whose rules of battle (MECHANICS.md).
    pub battle: Rules,
    /// Fights run by gauges, not rounds; a scene's countdown runs on in them.
    pub gauges: bool,
    /// What strengthens in battle adds up, four times at most.
    pub stacks: bool,
    /// The tune of a fight that names none (0: the one playing goes on).
    pub fight_tune: i32,
    /// After a fight meant to be lost the party wakes fully healed.
    pub lost_heals: bool,
    /// Magic is counted in charges for each level, not in MP.
    pub charges: bool,
    /// `exp_table` holds totals, and each level rolls its own growth.
    pub total_exp: bool,
    /// People grow by what they do.
    pub no_levels: bool,
    /// Jobs with abilities to set, and magic the whole party owns.
    pub jobs: bool,
    /// Two places for relics, whose powers count.
    pub relics: bool,
    /// Magicite is held, teaches magic and adds to each level.
    pub magicite: bool,
    /// First moves that no table names (Lores, Rages, Terra's magic).
    pub own_lists: bool,
    /// Weapon and shield go in either hand, best in the favoured one.
    pub either_hand: bool,
    /// More than four people: the others wait to be chosen, at the party's level.
    pub waiting: bool,
    /// The party can split into two or three.
    pub parties: bool,
    /// Requests name who joins and leaves by name.
    pub people_named: bool,
    /// Who leaves puts their gear in the bag.
    pub leaver_gear: bool,
    /// Whose gear can't be changed, and who may change relics alone
    /// (`CharacterInfomationData`; only FFVI's names anyone).
    pub fixed_gear: &'static [i32],
    pub relics_only: &'static [i32],
    /// Its worlds are shown in colours near the SNES game's unless the player
    /// wants the original's (`world/tones.rs`).
    pub snes_tones: bool,
    /// The elements' names in order, where the game's texts have none (read
    /// off the spells that carry them).
    pub elements: &'static [&'static str],
    /// Which kinds of weapon (`motion_type`) are struck with the arm drawn
    /// back again, having begun with it out (`RightAttack`).
    pub draws_back: &'static [i32],
    /// From which picture on a bow is the reversed one, shown mirrored, and
    /// where it is held whatever the table says (`BattleWeapon.isReverseBow`).
    pub reversed_bow: Option<(i32, i32)>,
    /// Places for members in the menu.
    pub places: usize,
    /// Airships of its own numbers (4, 5), boarded and left in scenes.
    pub two_airships: bool,
    /// A chocobo seats people on any map, and runs off once left.
    pub birds_seat: bool,
    /// One can walk where only the ship lands.
    pub walks_docks: bool,
    /// The camera looks one tile above whoever it follows.
    pub looks_up: bool,
    /// How far above their tile's lower edge people stand (read off the
    /// originals' `SerialOffset`: feet 5, 4, 4, 6, 6 and 0 dots below its
    /// middle). Things stand on the edge itself.
    pub feet: f32,
    /// The same seen from the air.
    pub bird_feet: f32,
    /// What lies over the bottom level is a roof, lifted while the party is
    /// under it (only FFI's scripts speak of roofs).
    pub roofs: bool,
    /// Only a figure's lowest quarter stands behind things.
    pub low_body: bool,
    /// The number of the picture over each kind of shop (`sign_type`), 0 for
    /// none, and how the pictures' files begin (`GpsIconList`).
    pub signs: [i32; 10],
    pub sign_file: &'static str,
    /// Conditions that give a hero other pictures, and whose: (condition, pictures).
    pub forms: &'static [(i32, &'static str)],
    /// The signs over people keep their own height.
    pub high_signs: bool,
    /// The water's shader darkens the ground under it first.
    pub dims_water: bool,
    /// The title has its tune (69).
    pub title_tune: bool,
    /// A new game begins with choosing four heroes.
    pub new_party: bool,
    /// The four heroes are named on one screen at the start.
    pub names_first: bool,
    /// Naming offers names from a list.
    pub offers_names: bool,
    /// The menus' words are found by FFI's own numbers.
    pub ff1_words: bool,
    /// A summon's attack has a name of its own.
    pub summon_names: bool,
    /// The tune of a night's rest where the scene names none.
    pub sleep_tune: i32,
    /// After a lost fight the leader stands alone in the dark first.
    pub alone_after: bool,
    /// Tune 68 leads into the next and doesn't loop.
    pub kefka_tune: bool,
    /// The message for "Skip".
    pub skip_word: i32,
    /// A window's button says "Back", not "Close".
    pub closes_back: bool,
    /// Whose menu screens: their lay-out and words.
    pub screens: Screens,
    /// Rows of the menu that FFI's list doesn't have: FFII's Key Terms,
    /// FFIII's Jobs, FFV's Jobs and Abilities.
    pub more_rows: &'static [usize],
    /// The Magic page's words: the command, "MP", "Cannot use magic." and
    /// FFII's "Forget" (0: none).
    pub magic_words: [i32; 4],
    /// The Items page's: Use, Key Items, Sort, "No items.", "No key items.".
    pub item_words: [i32; 5],
    /// Types of `transportation` that are a chocobo.
    pub chocobos: &'static [i32],
    /// Two pictures to each tile walked, as measured; 0: not measured.
    pub step_pictures: f32,
    /// Heroes' own sheets are numbered up to this (0: those of the party).
    pub hero_sheets: i32,
    /// The menu shows its party in panels with faces.
    pub panel: bool,
    /// Foes of several parts that share one line in the fight's list, and
    /// whether it says how many (`EnemyInfomationData`).
    pub one_foe: &'static [(&'static [i32], bool)],
}

/// What most of them share.
const COMMON: Ways = Ways {
    first_cond: 5,
    battle: Rules::Classic,
    gauges: false,
    stacks: false,
    fight_tune: 0,
    lost_heals: false,
    charges: false,
    total_exp: false,
    no_levels: false,
    jobs: false,
    relics: false,
    magicite: false,
    own_lists: false,
    either_hand: false,
    waiting: false,
    parties: false,
    people_named: false,
    leaver_gear: false,
    fixed_gear: &[],
    relics_only: &[],
    snes_tones: false,
    elements: &[],
    draws_back: &[2, 3],
    reversed_bow: None,
    places: 4,
    two_airships: false,
    birds_seat: false,
    walks_docks: false,
    looks_up: false,
    feet: 4.0,
    bird_feet: 4.0,
    roofs: false,
    low_body: false,
    signs: [0; 10],
    sign_file: "",
    forms: &[],
    high_signs: false,
    dims_water: false,
    title_tune: false,
    new_party: false,
    names_first: false,
    offers_names: false,
    ff1_words: false,
    summon_names: false,
    sleep_tune: 0,
    alone_after: false,
    kefka_tune: false,
    skip_word: 377,
    closes_back: false,
    screens: Screens::One,
    more_rows: &[],
    magic_words: [136, 147, 160, 0],
    item_words: [149, 148, 150, 154, 155],
    chocobos: &[9, 11],
    step_pictures: 0.0,
    hero_sheets: 0,
    panel: false,
    one_foe: &[],
};

static WAYS: [Ways; 6] = [
    Ways {
        first_cond: 4,
        battle: Rules::One,
        stacks: true,
        fight_tune: 77,
        elements: &["Fire", "Ice", "Lightning", "Earth", "Mind", "Poison", "Time", "Death", "Holy"],
        charges: true,
        total_exp: true,
        walks_docks: true,
        feet: 3.0,
        bird_feet: 3.0,
        title_tune: true,
        new_party: true,
        ff1_words: true,
        sleep_tune: 84,
        roofs: true,
        signs: [0, 3, 4, 2, 5, 6, 1, 0, 0, 0],
        sign_file: "ui_ff1_minimapicon",
        item_words: [56, 54, 55, 60, 61],
        ..COMMON
    },
    Ways {
        stacks: true,
        lost_heals: true,
        no_levels: true,
        leaver_gear: true,
        elements: &["Fire", "Ice", "Lightning", "Poison", "Body", "Mind", "Death", "Time"],
        names_first: true,
        skip_word: 346,
        screens: Screens::Two,
        panel: true,
        signs: [0, 3, 4, 2, 5, 0, 1, 0, 6, 0],
        sign_file: "ui_ff2_minimapicon",
        reversed_bow: Some((3, -21)),
        more_rows: &[5],
        magic_words: [60, 58, 14, 69],
        item_words: [60, 59, 61, 65, 66],
        ..COMMON
    },
    Ways {
        charges: true,
        dims_water: true,
        names_first: true,
        offers_names: true,
        skip_word: 542,
        closes_back: true,
        screens: Screens::Three,
        signs: [0, 2, 3, 5, 4, 0, 1, 0, 0, 0],
        sign_file: "ui_ff3_minimapicon",
        more_rows: &[3],
        item_words: [264, 263, 265, 269, 270],
        ..COMMON
    },
    Ways {
        either_hand: true,
        places: 5,
        feet: 2.0,
        bird_feet: 2.0,
        skip_word: 444,
        screens: Screens::Four,
        signs: [0, 3, 4, 2, 0, 0, 1, 0, 0, 0],
        sign_file: "ui_ff4_minimapicon",
        ..COMMON
    },
    Ways {
        battle: Rules::Five,
        draws_back: &[3],
        gauges: true,
        jobs: true,
        feet: 2.0,
        bird_feet: 2.0,
        skip_word: 436,
        screens: Screens::Five,
        panel: true,
        signs: [0, 3, 4, 2, 5, 0, 1, 0, 6, 0],
        sign_file: "ui_ff5_minimapicon",
        // Neo Exdeath, the Dragon Flowers, the Launchers
        one_foe: &[(&[389, 387, 388, 390, 511], false), (&[320, 321, 322, 323, 324], true), (&[371, 372], true)],
        more_rows: &[3, 4],
        magic_words: [132, 143, 154, 0],
        item_words: [146, 145, 147, 151, 152],
        chocobos: &[11],
        ..COMMON
    },
    Ways {
        battle: Rules::Six,
        gauges: true,
        relics: true,
        // Banon, Leo, the ghosts, the Moogles, Biggs and Wedge; Umaro.
        fixed_gear: &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 31, 32],
        relics_only: &[14],
        snes_tones: true,
        magicite: true,
        own_lists: true,
        waiting: true,
        parties: true,
        people_named: true,
        two_airships: true,
        birds_seat: true,
        looks_up: true,
        feet: 8.0,
        bird_feet: 18.0,
        low_body: true,
        high_signs: true,
        dims_water: true,
        summon_names: true,
        alone_after: true,
        kefka_tune: true,
        skip_word: 475,
        screens: Screens::Six,
        panel: true,
        signs: [0, 3, 4, 2, 0, 0, 1, 5, 6, 7],
        sign_file: "ui_ff6_minimapicon",
        forms: &[(13, "bc_ff6_p016")],
        // Ymir, the Whelk, Chadarnook, Erebus
        one_foe: &[(&[257, 309], false), (&[258, 310], false), (&[287, 329], false), (&[295, 353, 354, 355], true)],
        magic_words: [172, 148, 178, 0],
        step_pictures: 2.0,
        hero_sheets: 14,
        ..COMMON
    },
];

/// The settings of a game, 1 to 6.
pub fn of(game: u8) -> &'static Ways {
    &WAYS[usize::from(game.clamp(1, 6)) - 1]
}

/// The game that runs, for the few rules without its data at hand (what a
/// condition's number is); one at a time, set when its data is read.
static NOW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
pub(super) fn set_now(game: u8) {
    NOW.store(game, std::sync::atomic::Ordering::Relaxed);
}
pub fn now() -> &'static Ways {
    of(NOW.load(std::sync::atomic::Ordering::Relaxed))
}
