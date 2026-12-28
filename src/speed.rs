//! `ffpr-reimped --speed 6`: visits the heaviest places of a game by itself, in the
//! real window and at the real pace, and writes down how long the pictures
//! took. Made to be started on the handheld, where nothing else can measure.
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Where to start, and the tour (`tools/README.md`); the places are the
/// slowest ones of `tools/runall.py GAME maps|effects|scripts --pace`.
pub fn places(game: u8) -> Option<((i32, i32), String)> {
    if game != 6 {
        return None;
    }
    let mut t = String::from("party 1:40 5:40 6:40 3:40\nuntil walk 1200\n");
    let maps = [(21, "Narshe"), (2, "World of Ruin"), (572, "Narshe, snow"), (414, "burning house"), (351, "map 351"), (542, "map 542"), (575, "from the air")];
    for (id, name) in maps {
        t += &format!("goto {id} 1\nawait walk 600\nwait 40\npace {name}\nhold right 60\nhold down 60\nhold left 60\npace\n");
    }
    t += "goto 21 1\nawait walk 600\nstill\nbattle 2\nawait battle 600\nwait 90\npace a quiet fight\nwait 150\npace\n";
    let effects = [
        (66, "Flood"),
        (320, "Quasar"),
        (202, "Cyclonic"),
        (218, "Humbaba Breath"),
        (233, "Gale Cut"),
        (198, "Saintly Beam"),
        (231, "Landslide"),
        (188, "Cloudy Heaven"),
        (306, "Tsunami"),
        (64, "Ultima"),
        (33, "Firaga"),
        (9, "Bio Blast"),
    ];
    for (id, name) in effects {
        t += &format!("pace {name}\neffect {id} 1\nwait 3\nends\npace\nwait 20\n");
    }
    t += "endbattle\nawait walk 900\nscript sc_e_0315_1\nawait opera 9000\nwait 60\npace the opera\nwait 1200\npace\n";
    Some(((21, 1), t))
}
/// Begins the file with what kind of machine it is.
pub fn begin(file: PathBuf, game: u8) {
    let _ = std::fs::write(&file, "");
    let _ = FILE.set(file);
    let model = std::fs::read_to_string("/proc/device-tree/model").unwrap_or_default();
    note(&format!("FF{game} speed test, version {}, {} {}, {} cores", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH, model.trim_matches(['\0', '\n', ' ']), std::thread::available_parallelism().map_or(1, |n| n.get())));
    note(&format!("{:16} {:>9} {:>9} {:>9} {:>12} {:>6}", "", "work, ms", "slowest", "one", "pictures", "late"));
    note(&format!("{:16} {:>9} {:>9} {:>9} {:>12} {:>6}", "place", "average", "half sec.", "picture", "a second", ""));
}
/// A line for the file and the terminal.
pub fn note(s: &str) {
    println!("{s}");
    if let Some(mut f) = FILE.get().and_then(|f| std::fs::OpenOptions::new().append(true).open(f).ok()) {
        let _ = writeln!(f, "{s}");
    }
}
/// The most memory it ever held, in MB (Linux says so).
pub fn memory() -> Option<u32> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let l = s.lines().find(|l| l.starts_with("VmHWM"))?;
    l.split_whitespace().nth(1)?.parse::<u32>().ok().map(|k| k / 1024)
}
/// The last line.
pub fn end() {
    if let Some(f) = FILE.get() {
        note(&format!("memory: {} MB at most", memory().map_or("?".into(), |m| m.to_string())));
        println!("written to {}", f.display());
    }
}
