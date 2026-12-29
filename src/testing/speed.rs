//! `ffpr-reimped --speed 6`: visits the heaviest places of a game by itself, in the
//! real window and at the real pace, and writes down how long the pictures
//! took. Made to be started on the handheld, where nothing else can measure;
//! also in the settings behind the title screen, which then shows the result.
use crate::device::platform::{self as pad, Platform};
use crate::draw::gfx::{self, Img};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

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
    *FILE.lock().unwrap() = Some(file);
    let mut model = std::fs::read_to_string("/proc/device-tree/model").unwrap_or_default();
    if pad::PHONE {
        let said = std::process::Command::new("getprop").arg("ro.product.model").output();
        model = said.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    }
    note(&format!(
        "FF{game} speed test, version {}, {} {}, {} cores",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH,
        model.trim_matches(['\0', '\n', ' ']),
        std::thread::available_parallelism().map_or(1, |n| n.get())
    ));
    note(&format!("{:16} {:>9} {:>9} {:>9} {:>12} {:>6}", "", "work, ms", "slowest", "one", "pictures", "late"));
    note(&format!("{:16} {:>9} {:>9} {:>9} {:>12} {:>6}", "place", "average", "half sec.", "picture", "a second", ""));
}
/// A line for the file and the terminal.
pub fn note(s: &str) {
    println!("{s}");
    if let Some(mut f) = FILE.lock().unwrap().as_ref().and_then(|f| std::fs::OpenOptions::new().append(true).open(f).ok()) {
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
    // (not held while `note` asks for it)
    let file = FILE.lock().unwrap().clone();
    if let Some(f) = file {
        note(&format!("memory: {} MB at most", memory().map_or("?".into(), |m| m.to_string())));
        println!("written to {}", f.display());
    }
}
/// The result, until the player leaves the page.
pub fn show(p: &mut Platform, file: &Path) {
    let all = std::fs::read_to_string(file).unwrap_or_default();
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    loop {
        // (the phone may be turned meanwhile)
        let mut img = Img::zoned(p.width(), 480, 640);
        img.clear(0xff101830);
        let mut lines = all.lines();
        for (k, l) in gfx::wrap(lines.next().unwrap_or(""), 592).iter().enumerate() {
            img.text(24, 10 + k as i32 * 18, l, gfx::WHITE);
        }
        img.text(24, 54, "milliseconds:", gfx::GREY);
        for (x, a) in [(260, "average"), (360, "half sec."), (450, "slowest"), (550, "a second"), (616, "late")] {
            img.text_r(x, 54, a, gfx::GREY);
        }
        // (the file's own two lines of headings are left out)
        for (k, l) in lines.skip(2).enumerate() {
            let y = 76 + k as i32 * 17;
            let row = l.char_indices().nth(16).filter(|_| l.ends_with('%')).map(|(at, _)| l.split_at(at));
            let Some((place, numbers)) = row else {
                img.text(24, y, l, gfx::GREY);
                continue;
            };
            img.text(24, y, place.trim(), gfx::WHITE);
            for (x, n) in [260, 360, 450, 550, 616].into_iter().zip(numbers.split_whitespace()) {
                img.text_r(x, y, n, gfx::WHITE);
            }
        }
        let foot = if pad::PHONE { "A: share the result     B: back".to_string() } else { format!("Written to {name}. Press any button.") };
        img.text_c(320, 456, &foot, gfx::YELLOW);
        p.present(&img.px, None);
        #[cfg(target_os = "android")]
        if p.hit & pad::OK != 0 {
            crate::device::android::share();
            continue;
        }
        if p.quit || p.hit & if pad::PHONE { pad::BACK } else { pad::OK | pad::BACK } != 0 {
            return;
        }
    }
}
