//! The six Final Fantasy Pixel Remaster games, rebuilt for small screens on one
//! shared engine. No original files are part of the program: they are read
//! from the player's own installed copies.
mod base;
mod battle;
mod data;
mod device;
mod draw;
mod field;
mod fx;
mod game;
mod import;
mod opera;
mod rules;
mod screens;
mod script;
mod testing;
mod world;

use crate::base::switches;
use base::{games, rng};
#[cfg(target_os = "android")]
use device::android;
use device::platform;
use game::{Dirs, Game, SpeedTest, Stop, ToTitle};
use rules::State;
use screens::title::Start;
use screens::{collection, save};
use script::Flow;
use std::path::{Path, PathBuf};
use testing::{robot, selftest, speed};

struct Args {
    extract_only: bool,
    /// Only the battle effects.
    effects: bool,
    game: Option<PathBuf>,
    shot: Option<PathBuf>,
    test: Option<PathBuf>,
    /// Start a new game on this map and entry point, without the title and the
    /// opening scenes (tests).
    at: Option<(i32, i32)>,
    full: bool,
    lang: String,
    /// Start this game (1-6) straight away, without the choosing screen.
    play: Option<u8>,
    /// The speed test (`testing/speed.rs`).
    speed: bool,
}

#[cfg(not(feature = "public"))]
const HELP: &str = "\
ffpr-reimped [--fullscreen] [--lang en|fr|de|it|es|pt] [--play 1-6] [--game <installed game folder>]
ffpr-reimped extract [--game <folder>]   (every installed game without --game)
ffpr-reimped extract-effects [--game <folder>]
ffpr-reimped [--play 1-6] --screenshot <file.png>
ffpr-reimped [--play 1-6] --self-test <file.json>
ffpr-reimped --speed 6   (visits the heaviest places by itself and writes speed-ff6.txt)
";
#[cfg(feature = "public")]
const HELP: &str = "\
ffpr-reimped [--fullscreen] [--lang en|fr|de|it|es|pt] [--game <folder of the installed FINAL FANTASY VI>]
ffpr-reimped extract [--game <folder>]   (copies the game's files and stops)
ffpr-reimped --speed 6   (visits the heaviest places by itself and writes speed-ff6.txt)
";

fn args(given: &[String]) -> Args {
    let mut a =
        Args { extract_only: false, effects: false, game: None, shot: None, test: None, full: false, lang: "en".into(), play: None, at: None, speed: false };
    let mut it = given.iter().skip(1).cloned();
    while let Some(s) = it.next() {
        match s.as_str() {
            "extract" => a.extract_only = true,
            "extract-effects" => (a.extract_only, a.effects) = (true, true),
            "--game" => a.game = it.next().map(PathBuf::from),
            "--screenshot" => a.shot = it.next().map(PathBuf::from),
            "--self-test" => a.test = it.next().map(PathBuf::from),
            "--fullscreen" => a.full = true,
            "--lang" => a.lang = it.next().unwrap_or_else(|| "en".into()),
            "--at" => a.at = it.next().and_then(|s| s.split_once(':').and_then(|(m, p)| Some((m.parse().ok()?, p.parse().ok()?)))),
            "--play" => a.play = it.next().and_then(|n| n.trim_start_matches("ff").parse().ok()).filter(|&n| games::plays(n)),
            "--speed" => {
                a.speed = true;
                a.play = it.next().and_then(|n| n.trim_start_matches("ff").parse().ok()).filter(|&n| games::plays(n)).or(a.play);
            }
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            other => eprintln!("unknown option {other}"),
        }
    }
    a
}

/// The folder that holds `gamedata/`, `saves/` and `music/`.
fn home() -> PathBuf {
    if let Some(h) = &switches::get().home {
        return h.into();
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    if cwd.join("gamedata").exists() || cwd.join("Cargo.toml").exists() {
        return cwd;
    }
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or(cwd.clone());
    for d in exe.ancestors().take(4) {
        if d.join("gamedata").exists() || d.join("Cargo.toml").exists() {
            return d.to_path_buf();
        }
    }
    exe
}

/// Copies what one game needs out of its install, showing progress.
fn extract(game: &Path, gamedata: &Path, effects: bool, p: Option<&mut platform::Platform>) -> Result<(), String> {
    let n = games::which(game).unwrap_or(games::FIRST);
    let name = games::edition(n).name;
    println!("reading {name} from {}", game.display());
    let mut p = p;
    let mut last = -1;
    let mut shown = std::time::Instant::now();
    // A copy made before the battle effects were added gets only those.
    let work = if effects && import::is_ready(&games::own_dir(gamedata, n)) { import::run_effects } else { import::run };
    work(game, gamedata, &mut |f, what| {
        let pc = (f * 100.0) as i32;
        if pc / 10 != last / 10 {
            println!("{pc:3}% {what}");
        }
        last = pc;
        // (showing a picture takes a 60th of a second)
        if shown.elapsed().as_millis() < 80 && f < 1.0 {
            return;
        }
        shown = std::time::Instant::now();
        if let Some(p) = p.as_deref_mut() {
            copying(p, name, f, what);
        }
    })
}
/// The page shown while files are copied.
fn copying(p: &mut platform::Platform, name: &str, done: f32, what: &str) {
    let mut img = draw::gfx::Img::zoned(p.width(), 480, 640);
    img.clear(0xff101830);
    img.text_c(320, 170, name, draw::gfx::WHITE);
    img.text_c(320, 200, "Copying the game's pictures and sounds from your copy...", draw::gfx::WHITE);
    img.fill(120, 240, 400, 20, 0xff303848);
    img.fill(120, 240, (400.0 * done) as i32, 20, 0xff80d8ff);
    img.text_c(320, 280, what, draw::gfx::GREY);
    if platform::PHONE {
        img.text_c(320, 320, "This can take several minutes. Keep the app open.", draw::gfx::GREY);
    }
    p.present(&img.px, None);
}

/// Files left by the single-game version (everything straight in `gamedata/`
/// and `saves/`) are moved or cleared away.
fn tidy_old_layout(base: &Path) {
    if !games::plays(1) {
        return;
    }
    let data = base.join("gamedata");
    if data.join("format.txt").exists() {
        for d in ["ai", "master", "message", "sprite", "ui", "monster", "effect", "map", "bgm", "se"] {
            let _ = std::fs::remove_dir_all(data.join(d));
        }
        for f in ["format.txt", "credits.txt", "skipped.txt"] {
            let _ = std::fs::remove_file(data.join(f));
        }
    }
    let saves = base.join("saves");
    let own = saves.join("ff1");
    if !own.exists() {
        if let Ok(rd) = std::fs::read_dir(&saves) {
            let old: Vec<_> = rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).collect();
            if !old.is_empty() && std::fs::create_dir_all(&own).is_ok() {
                for e in old {
                    let _ = std::fs::rename(e.path(), own.join(e.file_name()));
                }
            }
        }
    }
}

/// The program: reads the command line, finds the games and plays.
pub fn run() {
    run_with(std::env::args().collect());
}
fn run_with(raw: Vec<String>) {
    // For looking inside one bundle file: `ffpr-reimped --list <bundle>`.
    if cfg!(not(feature = "public")) && raw.get(1).map(String::as_str) == Some("--list") {
        list_bundle(&raw);
        return;
    }
    let mut a = args(&raw);
    let base = home();
    tidy_old_layout(&base);
    let gamedata = base.join("gamedata");
    let found = installs(&a);
    if a.extract_only {
        copy_only(&a, &found, &gamedata);
        return;
    }
    if let Some(p) = &switches::get().chooser_shot {
        collection::snapshot(&gamedata, p);
        return;
    }
    let mut tour = switches::get().tour.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
    let story = switches::get().story;
    // Played by the program itself, without a window.
    let alone = a.test.is_some() || tour.is_some() || story.is_some();
    let quiet = a.shot.is_some() || alone;
    if a.speed {
        let n = a.play.unwrap_or(6);
        let Some((at, places)) = speed::places(n) else {
            eprintln!("no list of places for this game yet");
            std::process::exit(1);
        };
        speed::begin(base.join(format!("speed-ff{n}.txt")), n);
        (a.play, a.at, tour) = (Some(n), Some(at), Some(places));
    }
    let mut p = open_platform(&a, &base, alone, quiet);
    // Tests play the first game unless told otherwise, and copy only that one.
    let pick = a.play.or(quiet.then_some(games::FIRST));
    copy_missing(&found, pick, &gamedata, &mut p);
    #[cfg(target_os = "android")]
    if !ask_for_games(&mut p, &base, &gamedata) {
        return;
    }
    if import::ready(&gamedata).is_empty() {
        p.give_up(&format!("No {} was found. Install it on Steam, or start with --game <folder of the installed game>.", games::WANTED));
    }
    let mut last = std::fs::read_to_string(base.join("saves/last_game.txt")).ok().and_then(|s| s.trim().parse().ok());
    // The game to start anew, at its title.
    let mut again: Option<u8> = None;
    // Whoever plays by itself plays on there.
    let mut kept = None;
    // The speed test was chosen in the settings.
    let mut measure = false;
    loop {
        let ready = import::ready(&gamedata);
        let n = match pick.or(again.take()) {
            Some(n) if ready.contains(&n) => n,
            Some(n) => {
                p.give_up(&format!("{} has not been copied from an installed game.", games::edition(n).name));
            }
            None if ready.len() == 1 => ready[0],
            None => match collection::choose(&mut p, &gamedata, last) {
                Some(n) => n,
                None => return,
            },
        };
        last = Some(n);
        if !quiet && !a.speed {
            let _ = std::fs::create_dir_all(base.join("saves"));
            let _ = std::fs::write(base.join("saves/last_game.txt"), n.to_string());
        }
        let own = games::own_dir(&gamedata, n);
        games::set_roots(&own, &games::shared_dir(&gamedata));
        let d = match data::Data::load(&own, &a.lang, n) {
            Ok(d) => d,
            Err(e) => p.give_up(&e),
        };
        let mut dirs = dirs_of(&base, own, n);
        let places = std::mem::take(&mut measure).then(|| speed::places(n)).flatten();
        let loud = save::load_options(&dirs.saves);
        if quiet || a.at.is_some() || places.is_some() {
            // Test runs never touch the player's own saves.
            dirs.saves = std::env::temp_dir().join(format!("ffpr-test-{}", std::process::id()));
            p.unthrottled = alone;
        }
        let mut g = Game::new(d, p, dirs);
        let measured = base.join(format!("speed-ff{n}.txt"));
        if let Some((at, places)) = &places {
            speed::begin(measured.clone(), n);
            (g.settings.master, g.settings.bgm, g.settings.se) = (loud.master, loud.bgm, loud.se);
            g.volumes();
            g.begin = Some(*at);
            g.rng = rng::Rng::new(20_261_225);
            let mut t = selftest::Tour::new(places);
            t.stoppable = true;
            g.driver = Some(Box::new(t));
        } else if let Some((driver, dice)) = kept.take() {
            (g.driver, g.rng) = (driver, dice);
        } else {
            set_driver(&mut g, &a, tour.as_deref());
        }
        g.can_measure = speed::places(n).is_some();
        g.other_games = pick.is_none() && ready.len() > 1;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(&mut g)));
        if quiet || a.speed || places.is_some() {
            let _ = std::fs::remove_dir_all(&g.dirs.saves);
        }
        if a.speed || places.is_some() {
            speed::end();
        }
        match r {
            Err(e) if places.is_some() && (e.is::<Stop>() || e.is::<ToTitle>()) => {
                p = put_away(g);
                if !p.quit {
                    speed::show(&mut p, &measured);
                }
                if p.quit {
                    return;
                }
                again = Some(n);
            }
            Err(e) if e.is::<SpeedTest>() => {
                (again, measure) = (Some(n), true);
                p = put_away(g);
            }
            // Back to the choosing screen.
            Ok(()) => {
                p = put_away(g);
            }
            Err(e) if e.is::<ToTitle>() => {
                again = Some(n);
                save::save_options(&g.dirs.saves, &g.settings);
                kept = Some((g.driver.take(), std::mem::replace(&mut g.rng, rng::Rng::new(1))));
                p = put_away(g);
            }
            Err(e) => {
                if e.downcast_ref::<Stop>().is_none() {
                    let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                    g.into_platform().give_up(&format!("stopped: {why}"));
                }
                return;
            }
        }
    }
}

/// The installs to read: the one named, or every one found.
fn installs(a: &Args) -> Vec<(u8, PathBuf)> {
    let mut found = games::installed();
    if let Some(g) = &a.game {
        match games::which(g) {
            Some(n) => {
                found.retain(|f| f.0 != n);
                found.push((n, g.clone()));
            }
            None => eprintln!("{} doesn't look like an {}", g.display(), games::WANTED),
        }
    }
    found
}
/// The window and speaker, with the screen settings; tests go without.
fn open_platform(a: &Args, base: &Path, alone: bool, quiet: bool) -> platform::Platform {
    // The self-test plays without a window, so it never gets in the player's way.
    // The screen settings are shared by every game; test runs use the plain
    // 640x480 unless FFPR_SIZE (0-2) asks for a wider one.
    let display_file = base.join("saves/display.json");
    let (mut display, upright) = platform::Display::load(if quiet { Path::new("") } else { &display_file });
    if let Some(k) = switches::get().size {
        display.size = k.min(2) as u8;
    }
    if let Some(k) = switches::get().second {
        display.second = k;
    }
    if switches::get().apart {
        platform::OTHER_SCREEN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let opened = if alone { Err("self-test".to_string()) } else { platform::Platform::open(a.full, quiet, display) };
    let mut p = match opened {
        Ok(mut p) => {
            p.other = upright;
            p
        }
        Err(_) if alone => platform::Platform::headless(),
        Err(e) if quiet => {
            eprintln!("{e}; drawing off-screen");
            platform::Platform::headless()
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    p.display = display;
    if !quiet {
        crate::fx::lean::free();
        let _ = std::fs::create_dir_all(base.join("saves"));
        p.display_file = Some(display_file);
    }
    p
}
/// Where a game's files, saves and own music are.
fn dirs_of(base: &Path, own: PathBuf, n: u8) -> Dirs {
    let mut dirs = Dirs { data: own, saves: base.join("saves").join(format!("ff{n}")), music: base.join("music").join(format!("ff{n}")) };
    if n == 1 && !dirs.music.exists() {
        // The single-game version kept the player's own music straight in music/.
        dirs.music = base.join("music");
    }
    dirs
}
/// Who plays, if the program was asked to play by itself.
fn set_driver(g: &mut Game, a: &Args, tour: Option<&str>) {
    g.begin = a.at;
    if let Some(s) = &a.shot {
        g.driver = Some(Box::new(selftest::Shot { path: s.clone(), frames: 0 }));
    }
    if let Some(t) = tour {
        // The same tour plays the same way every time (`FFPR_SEED`: another).
        let dice = switches::get().seed.map_or(0, |v| v << 32);
        g.rng = rng::Rng::new(20_261_225 ^ dice);
        g.driver = Some(Box::new(selftest::Tour::new(t)));
    }
    if let Some(n) = switches::get().story {
        g.rng = rng::Rng::new(20_261_225);
        g.driver = Some(Box::new(robot::Robot::new(n)));
    }
    if let Some(t) = &a.test {
        g.rng = rng::Rng::new(20_261_220);
        g.driver = Some(Box::new(selftest::Test::new(t.clone())));
    }
}
/// The game ends, its sounds fade; the window goes on.
fn put_away(g: Game) -> platform::Platform {
    g.mixer().lock().unwrap().leave(0.3);
    g.into_platform()
}

/// `--list <bundle>`: what is inside one bundle file.
fn list_bundle(raw: &[String]) {
    if let Some(p) = raw.get(2) {
        match import::unity::Bundle::open(Path::new(p)) {
            Ok(b) => {
                // `records`: everything in it, as it is laid out.
                if raw.get(3).is_some_and(|w| w == "records") {
                    for o in &b.objs {
                        println!("{} class {} {:?}", o.id, o.class, b.record(o));
                    }
                    return;
                }
                // With a third word: print that text file instead (with a
                // fourth: write each one that fits into this folder, as it is).
                if let Some(want) = raw.get(3) {
                    for (path, id) in &b.container {
                        if let Some(o) = b.get(*id).filter(|o| o.class == 49 && path.contains(want.as_str())) {
                            if let (Ok((_, t)), Some(out)) = (b.text(o), raw.get(4)) {
                                let _ = std::fs::write(Path::new(out).join(path.rsplit('/').next().unwrap_or("x")), t);
                            } else if let Ok((_, t)) = b.text(o) {
                                println!("{}", String::from_utf8_lossy(t));
                            }
                        }
                    }
                    return;
                }
                for (path, id) in &b.container {
                    println!("{} {}", b.get(*id).map_or(0, |o| o.class), path);
                }
            }
            Err(e) => eprintln!("{e}"),
        }
    }
}

/// `--extract`: copies the games and stops.
fn copy_only(a: &Args, found: &[(u8, PathBuf)], gamedata: &Path) {
    let list: Vec<_> = match &a.game {
        Some(g) => found.iter().filter(|f| &f.1 == g).cloned().collect(),
        None => found.to_vec(),
    };
    if list.is_empty() {
        eprintln!("No {} was found. Use --game <folder of the installed game>.", games::WANTED);
        std::process::exit(1);
    }
    for (_, g) in &list {
        if let Err(e) = extract(g, gamedata, a.effects, None) {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    copy_later(&list, None, gamedata, None);
    println!("done: {}", gamedata.display());
}

/// Everything of a game is there, so the original isn't needed.
#[cfg(target_os = "android")]
fn whole(gamedata: &Path, n: u8) -> bool {
    use import::*;
    let own = games::own_dir(gamedata, n);
    [is_ready, effects_ready, faces_ready, roll_ready, extras_ready, music_ready, arrows_ready].iter().all(|there| there(&own))
        && (n != 6 || opera_ready(&own))
        && se_extras_ready(gamedata, &[n])
}

/// Has the player choose the folder of their games until one is there whole, or
/// they go on with an older copy; false when the app is being closed.
#[cfg(target_os = "android")]
fn ask_for_games(p: &mut platform::Platform, base: &Path, gamedata: &Path) -> bool {
    loop {
        let has = |there: fn(&Path, u8) -> bool| games::ALL.iter().any(|e| there(gamedata, e.n));
        // (copied by an older version: playable, but some of it is out of date)
        let old = has(|d, n| import::playable(&games::own_dir(d, n)) && !whole(d, n));
        if has(whole) && !old {
            break;
        }
        let Some(picked) = android::choose(p, base, old) else { return false };
        if old && picked.is_empty() {
            break;
        }
        copy_missing(&picked, None, gamedata, p);
        if !picked.is_empty() && picked.iter().all(|g| whole(gamedata, g.0)) {
            android::copied(p);
        }
        // (what couldn't be copied from this edition isn't asked for again)
        if has(|d, n| import::playable(&games::own_dir(d, n))) {
            break;
        }
    }
    true
}

/// Copies what isn't there yet from the installed games.
fn copy_missing(found: &[(u8, PathBuf)], pick: Option<u8>, gamedata: &Path, p: &mut platform::Platform) {
    for (n, g) in found {
        if pick.is_some_and(|k| k != *n) {
            continue;
        }
        let own = games::own_dir(gamedata, *n);
        if !import::is_ready(&own) || !import::effects_ready(&own) {
            let fresh = !import::is_ready(&own);
            if let Err(e) = extract(g, gamedata, !fresh, Some(&mut *p)) {
                p.tell(&e);
            }
        }
    }
    copy_later(found, pick, gamedata, Some(p));
}

/// What is copied apart from the rest, where it isn't there yet.
fn copy_later(found: &[(u8, PathBuf)], pick: Option<u8>, gamedata: &Path, mut p: Option<&mut platform::Platform>) {
    // For copies made before these were taken: the menus' faces, the ending's
    // staff roll, where monsters stand in battle, FFVI's opera, the lettered
    // music versions, the arrows at the Serpent Trench's forks.
    type Later = (fn(&Path) -> bool, fn(&Path, &Path) -> Result<(), String>);
    let later: [Later; 6] = [
        (import::faces_ready, import::run_faces),
        (import::roll_ready, import::run_roll),
        (import::extras_ready, import::run_extras),
        (import::opera_ready, import::run_opera),
        (import::music_ready, import::run_music),
        (import::arrows_ready, import::run_arrows),
    ];
    let steps = later.len() as f32;
    for (k, (there, take)) in later.into_iter().enumerate() {
        for (n, g) in found.iter().filter(|f| k != 3 || f.0 == 6) {
            let own = games::own_dir(gamedata, *n);
            if pick.is_none_or(|k| k == *n) && import::is_ready(&own) && !there(&own) {
                if let Some(p) = p.as_deref_mut() {
                    copying(p, games::edition(*n).name, k as f32 / steps, "The last pieces");
                }
                if let Err(e) = take(g, gamedata) {
                    match p.as_deref_mut() {
                        Some(p) if platform::PHONE => p.tell(&e),
                        _ => eprintln!("{e}"),
                    }
                }
            }
        }
    }
    // Where sounds loop and how loud they are.
    let own: Vec<u8> = found.iter().map(|f| f.0).filter(|&n| import::is_ready(&games::own_dir(gamedata, n))).collect();
    if !own.is_empty() && !import::se_extras_ready(gamedata, &own) {
        if let Err(e) = import::se_extras(found, gamedata) {
            eprintln!("{e}");
        }
        device::audio::extras_changed();
    }
}

/// Plays one game until the player goes back to choose another.
fn play(g: &mut Game) {
    loop {
        if let Some((map, point)) = g.begin.take() {
            let flow = g.begin_at(map, point);
            g.play_on(flow);
            continue;
        }
        let first = g.title();
        let flow = match first {
            Start::OtherGame => return,
            Start::New(party) => {
                g.s = State::new(&g.d, party);
                g.new_game()
            }
            Start::Load(s) => {
                g.s = *s;
                g.resume()
            }
        };
        g.play_on(flow);
    }
}

impl Game {
    /// Plays until the title is asked for.
    fn play_on(&mut self, mut flow: Flow) {
        loop {
            match flow {
                Flow::Title if std::mem::take(&mut self.lost) => flow = self.after_defeat(),
                Flow::Title => break,
                Flow::Reload => flow = self.resume(),
                Flow::Go => flow = self.field_loop(),
            }
        }
        self.mixer().lock().unwrap().leave(0.5);
    }
    /// A new game that starts anywhere (`--at MAP:POINT`), for tests: the game's
    /// first party under its own names, and no opening scene.
    fn begin_at(&mut self, map: i32, point: i32) -> Flow {
        let mut who = self.d.init_list("INIT_PARTY_");
        if who.is_empty() {
            who = (1..=4).collect();
        }
        let name = |c: i32| {
            Some(rules::Char::default_name(&self.d, c)).filter(|n| !n.is_empty() && n != "None" && !n.starts_with("MSG_")).unwrap_or_else(|| format!("Hero{c}"))
        };
        let party = who.into_iter().map(|c| rules::Char::from_status(&self.d, c, &name(c))).collect();
        self.s = State::new(&self.d, party);
        self.s.gil = self.d.init("INIT_GIL").0;
        for (c, n) in self.d.init_items() {
            self.s.give(&self.d, c, n);
        }
        self.arrive(map, point)
    }
    fn new_game(&mut self) -> Flow {
        self.mixer().lock().unwrap().leave(0.6);
        self.sounded = -1;
        // Where the story begins and the event that opens it, from the game's own table.
        let (map, script) = self.d.init("INT_START_MAP_ID");
        let map = map.max(1);
        let point = self.d.init("INT_MAP_POINTIN").0;
        let gil = self.d.init("INIT_GIL").0;
        self.s.gil = gil;
        for (c, n) in self.d.init_items() {
            self.s.give(&self.d, c, n);
        }
        let name = self.d.s("script", script, "script_name").to_string();
        let name = if name.is_empty() { "sc_e_0001".to_string() } else { name };
        self.f.fade = (0xff000000, 1.0);
        self.enter_map(map, point);
        // The story starts at once: no map name over its first scene.
        self.f.title = None;
        self.f.fade = (0xff000000, 1.0);
        self.f.fade_to = (1.0, 1.0);
        self.run_script(&name, map)
    }
    fn resume(&mut self) -> Flow {
        self.shake = Default::default();
        let at = self.s.at;
        let m = std::rc::Rc::new(self.load_map(at.map).unwrap_or_else(|e| panic!("{e}")));
        self.f.fade = (0xff000000, 1.0);
        // The map's own script says which sets of people stand here.
        self.s.events.clear();
        self.put_on_map(m, at);
        self.f.fade = (0xff000000, 1.0);
        self.f.fade_to = (1.0, 1.0);
        self.field_sounds();
        let r = self.map_script();
        if let Flow::Go = r {
            self.fade_in(0.4);
        }
        r
    }
}
