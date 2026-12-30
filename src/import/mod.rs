//! Pulls the needed files out of an installed copy of the game into `gamedata/`.
mod effect_values;
pub mod effects;
pub mod hca;
pub mod opera;
pub mod sead;
pub mod unity;

use crate::import::effects as fxs;
use crate::import::unity::{Bundle, Image};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "9";

fn bundle_dir(game: &Path) -> Option<PathBuf> {
    crate::base::games::bundle_dir(game)
}

/// The games whose files have been extracted and are ready to play.
pub fn ready(gamedata: &Path) -> Vec<u8> {
    crate::base::games::ALL.iter().map(|e| e.n).filter(|&n| is_ready(&crate::base::games::own_dir(gamedata, n))).collect()
}

/// Whether a game's own files and the shared ones are both current.
pub fn is_ready(out: &Path) -> bool {
    let shared = out.parent().map(|p| p.join("shared")).unwrap_or_default();
    [out, &shared].iter().all(|d| std::fs::read_to_string(d.join("format.txt")).is_ok_and(|s| s.trim() == FORMAT)) && has_backdrops(out, &shared)
}
/// Whether the game's battle backdrops reached the shared folder (an earlier
/// copy of FFIV stopped before its monsters and backdrops; copying again
/// fills in only what is missing).
fn has_backdrops(out: &Path, shared: &Path) -> bool {
    let Some(n) = out.file_name().and_then(|f| f.to_str()).and_then(|f| f.strip_prefix("ff")) else { return true };
    let want = format!("bg_ff{n}_");
    std::fs::read_dir(shared.join("monster")).is_ok_and(|mut r| r.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with(&want))))
}

/// Writes a file under another name first: when the program is ended in the
/// middle (phones do that), nothing half written looks finished.
fn write_whole(path: &Path, d: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    std::fs::write(&part, d).and_then(|_| std::fs::rename(&part, path)).map_err(|e| format!("{}: {e}", path.display()))
}
pub fn write_png(path: &Path, im: &Image) -> Result<(), String> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, im.w as u32, im.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut w| w.write_image_data(&im.px)).map_err(|e| e.to_string())?;
    write_whole(path, &out)
}

struct Ex<'a> {
    dir: &'a Path,
    out: &'a Path,
    /// Files every game can use, stored once.
    shared: PathBuf,
    /// Bundles already copied into `shared` (by this game or another).
    done: HashSet<String>,
    names: HashMap<String, PathBuf>,
    credits: BTreeMap<String, Vec<String>>,
    warn: Vec<String>,
}

impl Ex<'_> {
    fn open(&self, n: &str) -> Result<Bundle, String> {
        let f = self.names.get(&n.to_lowercase()).ok_or_else(|| format!("{n}: not in this copy of the game"))?;
        Bundle::open(&self.dir.join(f))
    }
    fn open_large(&self, n: &str) -> Result<unity::Large, String> {
        let f = self.names.get(&n.to_lowercase()).ok_or_else(|| format!("{n}: not in this copy of the game"))?;
        unity::Large::open(&self.dir.join(f))
    }
    fn save(&mut self, rel: &str, d: &[u8]) -> Result<(), String> {
        write_whole(&self.out.join(rel), d)
    }
    /// Writes a shared file once; a copy from another game is kept.
    fn save_shared(&mut self, rel: &str, d: &[u8]) -> Result<(), String> {
        let p = self.shared.join(rel);
        if p.exists() {
            return Ok(());
        }
        write_whole(&p, d)
    }
    fn png_shared(&self, rel: &str, im: &Image) -> Result<(), String> {
        let p = self.shared.join(rel);
        if p.exists() {
            return Ok(());
        }
        write_png(&p, im)
    }
    /// Marks a bundle as fully copied into `shared`.
    fn mark_done(&mut self, bundle: &str) {
        if self.done.insert(bundle.to_string()) {
            let mut l: Vec<&String> = self.done.iter().collect();
            l.sort();
            let t: String = l.iter().map(|s| format!("{s}\n")).collect();
            let _ = write_whole(&self.shared.join("bundles.txt"), t.as_bytes());
        }
    }
    fn credit_list(&self) -> String {
        let mut c = String::new();
        for (b, l) in &self.credits {
            // (always in the same order, so two copies can be compared)
            let l: std::collections::BTreeSet<_> = l.iter().collect();
            c += &format!("\n- `{b}`\n");
            for f in l {
                c += &format!("  - {f}\n");
            }
        }
        c
    }
    fn credit(&mut self, bundle: &str, what: &str) {
        let f = self.names.get(&bundle.to_lowercase()).map(|p| p.display().to_string()).unwrap_or_default();
        self.credits.entry(f).or_default().push(what.to_string());
    }
    /// Every text file of a bundle whose path passes the filter; `to` maps path -> output.
    fn texts(&mut self, bundle: &str, to: &dyn Fn(&str) -> Option<String>) -> Result<usize, String> {
        let b = self.open(bundle)?;
        let mut n = 0;
        for (p, id) in &b.container {
            let Some(o) = b.get(*id).filter(|o| o.class == unity::TEXT) else { continue };
            if let Some(t) = to(p) {
                let (_, d) = b.text(o)?;
                self.save(&t, d)?;
                self.credit(bundle, p);
                n += 1;
            }
        }
        Ok(n)
    }
    fn textures(&mut self, bundle: &str, to: &dyn Fn(&str, &str) -> Option<String>) -> Result<usize, String> {
        let out = self.out.to_path_buf();
        self.textures_in(&out, bundle, to)
    }
    fn textures_in(&mut self, root: &Path, bundle: &str, to: &dyn Fn(&str, &str) -> Option<String>) -> Result<usize, String> {
        let b = self.open(bundle)?;
        let mut n = 0;
        let mut seen = HashSet::new();
        for (p, id) in &b.container {
            let Some(o) = b.get(*id).filter(|o| o.class == unity::TEXTURE) else { continue };
            if !seen.insert(*id) {
                continue;
            }
            if let Some(t) = to(p, &b.texture_name(o)?) {
                let file = root.join(t);
                if !(root == self.shared && file.exists()) {
                    write_png(&file, &b.texture(o)?)?;
                }
                self.credit(bundle, p);
                n += 1;
            }
        }
        Ok(n)
    }
    /// Sprites packed side by side in one strip, with an index of names.
    fn strip(&mut self, bundle: &str, rel: &str) -> Result<(), String> {
        let out = self.out.to_path_buf();
        self.strip_in(&out, bundle, rel)
    }
    fn strip_in(&mut self, root: &Path, bundle: &str, rel: &str) -> Result<(), String> {
        let b = self.open(bundle)?;
        let mut sp = b.sprites()?;
        sp.sort_by(|a, b| a.name.cmp(&b.name));
        sp.dedup_by(|a, b| a.name == b.name);
        let mut cache = HashMap::new();
        let ims: Vec<(String, Image)> = sp.iter().map(|s| Ok((s.name.clone(), b.sprite_image(s, &mut cache)?))).collect::<Result<_, String>>()?;
        let (w, h) = (ims.iter().map(|i| i.1.w).sum::<usize>().max(1), ims.iter().map(|i| i.1.h).max().unwrap_or(1));
        let mut sheet = Image { w, h, px: vec![0; w * h * 4] };
        let (mut x, mut idx) = (0, String::new());
        for (n, im) in &ims {
            for y in 0..im.h {
                let (a, b) = ((y * w + x) * 4, y * im.w * 4);
                sheet.px[a..a + im.w * 4].copy_from_slice(&im.px[b..b + im.w * 4]);
            }
            idx += &format!("{n}\t{x}\t{}\t{}\n", im.w, im.h);
            x += im.w;
        }
        write_png(&root.join(format!("{rel}.png")), &sheet)?;
        std::fs::write(root.join(format!("{rel}.txt")), idx.as_bytes()).map_err(|e| e.to_string())?;
        self.credit(bundle, &format!("{} pictures ({})", ims.len(), rel.rsplit('/').next().unwrap()));
        Ok(())
    }
}

fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

pub fn csv(s: &str) -> Vec<HashMap<String, String>> {
    let mut l = s.trim_start_matches('\u{feff}').lines();
    let h: Vec<&str> = l.next().unwrap_or("").split(',').collect();
    l.filter(|x| !x.is_empty()).map(|r| h.iter().zip(r.split(',')).map(|(a, b)| (a.to_string(), b.to_string())).collect()).collect()
}

fn bundle_names(dir: &Path) -> Result<HashMap<String, PathBuf>, String> {
    let mut names = HashMap::new();
    for f in crate::base::install::names(dir).map_err(|e| e.to_string())? {
        if let Some(k) = f.find("_assets_all") {
            names.insert(f[..k].to_lowercase(), PathBuf::from(&f));
        }
    }
    Ok(names)
}

/// Whether the battle effects have been copied. They came later than the rest,
/// so an older copy of the files gets just these added.
pub fn effects_ready(out: &Path) -> bool {
    std::fs::read_to_string(out.join("effect/format.txt")).is_ok_and(|s| s.trim() == fxs::FORMAT)
}

/// Enough is there to play, perhaps with effects copied by an older version.
#[cfg(target_os = "android")]
pub fn playable(out: &Path) -> bool {
    is_ready(out) && out.join("effect/format.txt").exists()
}

pub fn run_effects(game: &Path, gamedata: &Path, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    effects(&mut x, progress)?;
    keep_credits(&mut x)
}

/// Adds what was just copied to the list of files used, keeping its other entries.
fn keep_credits(x: &mut Ex) -> Result<(), String> {
    let old = std::fs::read_to_string(x.out.join("credits.txt")).unwrap_or_default();
    let mark = "\n- `";
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    // Files from the same bundle are joined: a later step adds to what an
    // earlier one took from it (the staff roll beside the opening's names).
    for l in old.split(mark).skip(1).chain(x.credit_list().split(mark).skip(1)) {
        let key = l.split('`').next().unwrap_or("").to_string();
        match all.get_mut(&key) {
            Some(had) => {
                let mut lines: Vec<String> = had.trim_end().lines().map(str::to_string).collect();
                for n in l.trim_end().lines().skip(1) {
                    if !lines.iter().any(|h| h == n) {
                        lines.push(n.to_string());
                    }
                }
                *had = lines.join("\n") + "\n";
            }
            None => {
                all.insert(key, l.to_string());
            }
        }
    }
    let c: String = all.values().map(|l| format!("{mark}{l}")).collect();
    x.save("credits.txt", c.as_bytes())
}

/// Whether the music was copied with its lettered versions ("01b",
/// "01ab_last"), its original-style ones ("01_original") and how loud each is;
/// older copies had less.
pub fn music_ready(out: &Path) -> bool {
    std::fs::read_to_string(out.join("bgm/loops.csv")).is_ok_and(|s| s.starts_with(TUNES)) && out.join("bgm/names.txt").exists()
}
const TUNES: &str = "track,loop_start,loop_end,loudness\n";
pub fn run_music(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    music(&mut x, n, &mut |_, _| {})?;
    keep_credits(&mut x)
}
/// Music: the SEAD banks are unscrambled and kept as HCA streams, decoded while playing.
fn music(x: &mut Ex, n: u8, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let mut loops = String::from(TUNES);
    let rows = std::fs::read_to_string(x.out.join("master/bgm_asset.csv")).map(|s| csv(&s)).unwrap_or_default();
    let bgm = format!("ff{n}_bgm");
    match x.open_large(&bgm) {
        Ok(mut b) => {
            let total = rows.len().max(1) as f32;
            let mut seen = HashSet::new();
            for (i, r) in rows.iter().enumerate() {
                progress(0.9 + 0.07 * i as f32 / total, "Copying music");
                let name = r["asset_name"].to_lowercase();
                let track = track_key(&name);
                if track.is_empty() || !seen.insert(track.clone()) {
                    continue;
                }
                // SWAV_BGM_FF1_07.mab is stored as SWAV_BGM_FF1_07.win.mab.bytes
                let stem = name.trim_end_matches(".mab");
                // (the first games' own play as loud as the arrangements: measured in FFII)
                let mut loud = None;
                for (style, needed) in [("", true), ("_original", false)] {
                    let whole = format!("{stem}{style}");
                    let Some((p, o)) = b
                        .container()
                        .iter()
                        .find(|(p, _)| {
                            let n = base(p).to_lowercase();
                            n.strip_prefix(&whole).is_some_and(|t| t.starts_with('.') && t.contains(".mab"))
                        })
                        .cloned()
                    else {
                        if needed {
                            x.warn.push(format!("music {name} isn't in this copy"));
                        }
                        continue;
                    };
                    let Some(d) = b.text(o)? else { continue };
                    match crate::import::sead::materials(&d) {
                        Ok(m) if !m.is_empty() => {
                            let m = &m[0];
                            if let Err(e) = crate::import::hca::Decoder::new(&m.hca) {
                                x.warn.push(format!("{whole}: {e}"));
                                continue;
                            }
                            x.save(&format!("bgm/{track}{style}.hca"), &m.hca)?;
                            let loud = *loud.get_or_insert_with(|| crate::import::sead::tune_volume(&d).unwrap_or(crate::import::sead::FULL));
                            loops += &format!("{track}{style},{},{},{loud:.4}\n", m.loop_start, m.loop_end);
                            x.credit(&bgm, &p);
                        }
                        Ok(_) => x.warn.push(format!("{whole}: no music stream inside")),
                        Err(e) => x.warn.push(format!("{whole}: {e}")),
                    }
                }
            }
        }
        Err(e) => x.warn.push(e),
    }
    x.save("bgm/loops.csv", loops.as_bytes())?;
    x.save("bgm/names.txt", b"1\n")
}

/// Whether the menus' face pictures have been copied (they came later than
/// the rest, so an older copy gets just these added).
pub fn faces_ready(out: &Path) -> bool {
    out.join("ui/face/done.txt").exists()
}
pub fn run_faces(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    faces(&mut x)?;
    keep_credits(&mut x)
}
/// Whether the ending's staff roll texts have been copied.
/// Battle extras: where each of the nine monster places stands, and more
/// (battle_extra_data.json, read by FFVI's placement of monsters).
pub fn extras_ready(out: &Path) -> bool {
    std::fs::read_to_string(out.join("battle/done.txt")).is_ok_and(|s| s.trim() == EXTRAS)
}
/// 2: the names of FFVI's ending are pictures; 3: the Coliseum's "VS."; 4: the
/// picture brightness is set by.
const EXTRAS: &str = "4";
pub fn run_extras(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    extras(&mut x)?;
    keep_credits(&mut x)
}
fn extras(x: &mut Ex) -> Result<(), String> {
    if x.names.contains_key("battleextradata") {
        x.texts("battleextradata", &|p| p.ends_with(".json").then(|| format!("battle/{}", p.rsplit('/').next().unwrap_or(p).to_lowercase())))?;
    }
    if x.names.contains_key("ending_sprite") {
        x.textures("ending_sprite", &|p, _| base(p).starts_with("Ending_").then(|| format!("ui/ending/{}", base(p).to_lowercase())))?;
    }
    x.textures("key_menu", &|p, _| base(p).contains("_Config_Brightness").then(|| format!("ui/{}", base(p).to_lowercase())))?;
    if x.names.contains_key("common_colosseum") {
        // (2 is the English one of twelve)
        x.textures("common_colosseum", &|p, _| base(p).contains("_VS_2").then(|| "ui/coliseum_vs.png".into()))?;
    }
    x.save("battle/done.txt", EXTRAS.as_bytes())
}
/// FFVI's opera; the other games have none.
pub fn opera_ready(out: &Path) -> bool {
    std::fs::read_to_string(out.join("opera/done.txt")).is_ok_and(|s| s.trim() == OPERA)
}
/// 2: with the prompts' signs and the fades; 4: with flames, beams and dust.
const OPERA: &str = "4";
pub fn run_opera(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    opera(&mut x)?;
    keep_credits(&mut x)
}
fn opera(x: &mut Ex) -> Result<(), String> {
    use crate::import::opera::{Opera, BUNDLES, PARTS};
    let art = x.open("effects_textures")?;
    let mut all = Opera::new(BUNDLES.iter().map(|b| x.open(b)).collect::<Result<_, _>>()?, fxs::pictures(&art)?, x.out.join("opera"));
    for (id, name) in PARTS {
        let (t, effects) = all.part(id, name).map_err(|e| format!("opera {name}: {e}"))?;
        x.save(&format!("opera/{id}.json"), t.as_bytes())?;
        for (n, t) in effects {
            x.save(&format!("opera/effect/{n}.json"), t.as_bytes())?;
        }
    }
    let mut modes = String::new();
    for (n, id) in all.effect_pictures() {
        let o = art.get(*id).ok_or_else(|| format!("opera effect picture {n} is missing"))?;
        write_png(&x.out.join(format!("opera/effect/{n}.png")), &art.texture(o)?)?;
        modes += &format!("{n},{}\n", fxs::picture_mode(&art, o)?);
        x.credit("effects_textures", n);
    }
    x.save("opera/effect/pictures.csv", modes.as_bytes())?;
    all.signs();
    let mut rows = serde_json::Map::new();
    for (file, row) in all.pictures()? {
        rows.insert(file.to_string(), row.clone());
    }
    for b in BUNDLES {
        x.credit(b, "scenes and pictures of the opera");
    }
    x.save("opera/pictures.json", Value::Object(rows).to_string().as_bytes())?;
    x.save("opera/done.txt", OPERA.as_bytes())
}
pub fn roll_ready(out: &Path) -> bool {
    out.join("message/roll/done.txt").exists()
}
pub fn run_roll(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    roll(&mut x)?;
    keep_credits(&mut x)
}
/// The ending's staff roll: the names (stuff_ja.txt, in English whatever its
/// name says) and the pages that list them in order (01_..., 02_...).
fn roll(x: &mut Ex) -> Result<(), String> {
    let mut n = 0;
    if x.names.contains_key("end_roll") {
        let r = x.texts("end_roll", &|p| {
            let b = p.rsplit('/').next().unwrap_or(p);
            let numbered = b.len() > 3 && b.as_bytes()[..2].iter().all(u8::is_ascii_digit) && b.as_bytes()[2] == b'_';
            (b == "stuff_ja.txt" || numbered && b.ends_with(".txt")).then(|| format!("message/roll/{}", b.to_lowercase()))
        });
        match r {
            Ok(k) => n = k,
            Err(e) => x.warn.push(format!("staff roll: {e}")),
        }
    }
    x.save("message/roll/done.txt", format!("{n}\n").as_bytes())
}
/// The faces the menus show beside each member (FFIV: `fa_ff4_p001` is the
/// first character of `character_status`), with their pig, toad and mini forms.
fn faces(x: &mut Ex) -> Result<(), String> {
    let mut list: Vec<String> = x.names.keys().filter(|k| k.starts_with("fa_ff")).cloned().collect();
    list.sort();
    for b in &list {
        if let Err(e) = x.textures(b, &|p, _| Some(format!("ui/face/{b}_{}", base(p).to_lowercase()))) {
            x.warn.push(e);
        }
    }
    x.save("ui/face/done.txt", format!("{}\n", list.len()).as_bytes())
}

/// Every battle and map effect with the pictures and shapes it uses, and the
/// pictures the water in towns and caves is made of.
fn effects(x: &mut Ex, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let what = "Copying battle, water and map effects";
    progress(0.0, what);
    let table = |n: &str| std::fs::read_to_string(x.out.join("master").join(n)).map(|s| csv(&s)).unwrap_or_default();
    let mut list: Vec<(String, &str)> = table("battle_effect_asset.csv").iter().map(|r| (r["asset_name"].to_lowercase(), "battle effect")).collect();
    let mut seen: HashSet<String> = list.iter().map(|l| l.0.clone()).collect();
    for r in table("mapobject.csv") {
        let n = r["asset_name"].to_lowercase();
        if n.starts_with("ef_") && seen.insert(n.clone()) {
            list.push((n, "map effect"));
        }
    }
    let art = x.open("effects_textures")?;
    // Only the pictures and shapes that something uses are kept; the old ones go
    // once the original can be read.
    let _ = std::fs::remove_dir_all(x.out.join("effect"));
    let mut pics = fxs::pictures(&art)?;
    let mut shapes = BTreeMap::new();
    let mut bad = vec![];
    let mut later = vec![];
    for (i, (n, kind)) in list.iter().enumerate() {
        progress(0.5 * i as f32 / list.len() as f32, what);
        let read = x.open(n).and_then(|b| {
            pics.lend(&b, n);
            fxs::effect(&b, &mut pics, &mut shapes)
        });
        let lost = pics.lost();
        if !lost.is_empty() {
            later.push((n, lost));
        }
        match read {
            Ok(t) => {
                x.save(&format!("effect/{n}.json"), t.as_bytes())?;
                x.credit(n, kind);
            }
            Err(e) => bad.push(format!("effect {n}: {e}")),
        }
    }
    // Some use the materials or the movement of an effect read after them, or
    // of one that no table names.
    if later.iter().any(|l| l.1.iter().any(|&id| !pics.lends(id))) {
        let more: Vec<String> = x.names.keys().filter(|k| k.starts_with("ef_") && !seen.contains(*k)).cloned().collect();
        for n in more {
            if let Ok(b) = x.open(&n) {
                pics.lend(&b, &n);
            }
        }
    }
    let homes: BTreeSet<String> = later.iter().flat_map(|l| &l.1).filter_map(|&id| pics.home(id).cloned()).collect();
    for n in homes {
        pics.lend_moves(&x.open(&n)?);
    }
    for (n, _) in later {
        match x.open(n).and_then(|b| fxs::effect(&b, &mut pics, &mut shapes)) {
            Ok(t) => x.save(&format!("effect/{n}.json"), t.as_bytes())?,
            Err(e) => bad.push(format!("effect {n}: {e}")),
        }
        bad.extend(pics.lost().iter().map(|id| format!("effect {n}: its part {id} is nowhere")));
    }
    let mut modes = String::new();
    openings(x, &mut pics, &mut shapes, &mut modes, &mut bad);
    let count = pics.used.len() as f32;
    for (i, (n, id)) in pics.used.iter().enumerate() {
        progress(0.5 + 0.48 * i as f32 / count, what);
        let Some(o) = art.get(*id) else { continue };
        if x.shared.join(format!("effect/{n}.png")).exists() {
            modes += &format!("{n},{}\n", fxs::picture_mode(&art, o)?);
            x.credit("effects_textures", n);
            continue;
        }
        match art.texture(o) {
            Ok(im) => {
                x.png_shared(&format!("effect/{n}.png"), &im)?;
                modes += &format!("{n},{}\n", fxs::picture_mode(&art, o)?);
                x.credit("effects_textures", n);
            }
            Err(e) => bad.push(format!("effect picture {n}: {e}")),
        }
    }
    let mut rows: Vec<&str> = modes.lines().collect();
    rows.sort();
    x.save("effect/pictures.csv", (rows.join("\n") + "\n").as_bytes())?;
    let solid = x.open("effects_meshes")?;
    let mut all = serde_json::Map::new();
    for (n, id) in shapes.iter().filter(|s| !s.0.starts_with("std")) {
        match fxs::shape(&solid, *id) {
            Ok(v) => {
                all.insert(n.clone(), v);
            }
            Err(e) => bad.push(format!("effect shape {n}: {e}")),
        }
    }
    x.credit("effects_meshes", &format!("{} shapes used by the effects", all.len()));
    x.save("effect/shapes.json", Value::Object(all).to_string().as_bytes())?;
    small_pictures(x, &mut bad);
    x.save("effect/skipped.txt", bad.join("\n").as_bytes())?;
    x.warn.extend(bad);
    x.save("effect/format.txt", fxs::FORMAT.as_bytes())
}

/// How the field gives way to a fight, and the battlefields that move; these
/// carry pictures of their own.
fn openings(x: &mut Ex, pics: &mut fxs::Pictures, shapes: &mut BTreeMap<String, i64>, modes: &mut String, bad: &mut Vec<String>) {
    let mut all: Vec<String> = x.names.keys().filter(|k| k.starts_with("bg_ff")).cloned().collect();
    all.sort();
    all.extend(["encount_screenscale", "encount_dungeon", "encount_bossec"].map(String::from));
    for n in all.iter().map(String::as_str) {
        let mut one = |x: &mut Ex| -> Result<(), String> {
            let b = x.open(n)?;
            let own = fxs::pictures(&b)?.names;
            pics.names.extend(own.iter().map(|(id, k)| (*id, format!("{n}_{k}"))));
            let field = n.starts_with("bg_");
            let t = if field { fxs::ground(&b, pics, shapes, &format!("{n}_{n}"))? } else { Some(fxs::effect(&b, pics, shapes)?) };
            let Some(t) = t else { return Ok(()) };
            x.save(&format!("effect/{n}.json"), t.as_bytes())?;
            x.credit(n, if field { "moving battlefield" } else { "opening of a fight" });
            for (id, k) in own {
                let k = format!("{n}_{k}");
                if let Some(o) = b.get(id).filter(|_| pics.used.contains_key(&k)) {
                    x.png_shared(&format!("effect/{k}.png"), &b.texture(o)?)?;
                    *modes += &format!("{k},{}\n", fxs::picture_mode(&b, o)?);
                    x.credit(n, &k);
                }
            }
            Ok(())
        };
        if let Err(e) = one(x) {
            bad.push(format!("opening {n}: {e}"));
        }
    }
}

/// The water's pictures, signs, digits and names that no effect lists.
fn small_pictures(x: &mut Ex, bad: &mut Vec<String>) {
    for n in ["water_fluctuation_noise", "water_normal_small", "water_normal_large", "water_condensing_pattern"] {
        let to = |p: &str, _: &str| base(p).to_lowercase().starts_with(n).then(|| format!("effect/{n}.png"));
        let shared = x.shared.clone();
        if let Err(e) = x.textures_in(&shared, "map_common", &to) {
            bad.push(format!("{n}: {e}"));
        }
    }
    // The signs over whoever or whatever OK would act on.
    let shared = x.shared.clone();
    let to = |p: &str, _: &str| {
        let b = base(p).to_lowercase();
        ["icon_talk", "icon_get_o", "icon_exclamation_mark"].iter().any(|n| b.starts_with(n)).then(|| format!("effect/{b}"))
    };
    if let Err(e) = x.textures_in(&shared, "map_common", &to) {
        bad.push(format!("signs over people: {e}"));
    }
    // The paper, the frame and the signs of the small map.
    let sheet = |p: &str, _: &str| {
        let b = base(p).to_lowercase();
        ["minimapframe", "minimapmask01", "minimapmask02"].iter().any(|k| b.contains(k)).then(|| format!("effect/{b}"))
    };
    for b in ["map_ui", "common_expand_minimap"] {
        if let Err(e) = x.textures(b, &sheet) {
            bad.push(format!("{b}: {e}"));
        }
    }
    // The worlds in small (gps.csv).
    for w in 1..=5 {
        let bundle = format!("world{w}");
        let to = |p: &str, _: &str| base(p).starts_with("gps_").then(|| format!("effect/{bundle}_{}", base(p)));
        if x.names.contains_key(&bundle) {
            if let Err(e) = x.textures(&bundle, &to) {
                bad.push(format!("{bundle} in small: {e}"));
            }
        }
    }
    let signs = |x: &mut Ex| -> Result<(), String> {
        let b = x.open("map_ui")?;
        let mut cache = HashMap::new();
        for s in b.sprites()?.iter().filter(|s| s.name.contains("MiniMapIcon") || s.name.contains("WorldMapIcon")) {
            write_png(&x.out.join(format!("effect/{}.png", s.name.to_lowercase())), &b.sprite_image(s, &mut cache)?)?;
            x.credit("map_ui", &s.name);
        }
        Ok(())
    };
    if let Err(e) = signs(x) {
        bad.push(format!("map signs: {e}"));
    }
    // The battle's own digits for damage and the "HIT"/"HITS" words beside a
    // count of blows and "MISS" (white set, as the anim logs show: _2).
    let digits = |x: &mut Ex| -> Result<(), String> {
        for (bundle, keep) in [
            ("view_damage", "Battle_Common_DamageNumber_"),
            ("hit_sprite", "Battle_Common_DamageNumber_HIT"),
            ("miss_sprite", "Battle_Common_DamageNumber_Miss"),
        ] {
            let b = x.open(bundle)?;
            let mut cache = HashMap::new();
            for s in b.sprites()?.iter().filter(|s| s.name.starts_with(keep)) {
                let n = s.name.to_lowercase();
                if bundle != "view_damage" && !n.ends_with("_2") {
                    continue;
                }
                x.png_shared(&format!("effect/{n}.png"), &b.sprite_image(s, &mut cache)?)?;
                x.credit(bundle, &s.name);
            }
        }
        Ok(())
    };
    let shared = x.shared.to_path_buf();
    let dots = x.textures_in(&shared, "chara_battle", &|p, _| {
        (base(p).starts_with("monster_dithering_tex_") || base(p).starts_with("dither_boss_") || base(p).starts_with("FF6_Dissotex02"))
            .then(|| format!("effect/{}", base(p)))
    });
    if let Err(e) = dots {
        bad.push(format!("dots of a fall: {e}"));
    }
    if let Err(e) = digits(x) {
        bad.push(format!("damage digits: {e}"));
    }
    // The names shown over a scene of the opening (FFVI's march on Narshe).
    if x.names.contains_key("end_roll") {
        if let Err(e) = x.texts("end_roll", &|p| p.ends_with("/op_staff_ja.txt").then(|| "message/op_staff.txt".to_string())) {
            bad.push(format!("opening staff: {e}"));
        }
    }
}

/// Opens the extractor on one installed game. `gamedata` holds `ffN/` and `shared/`.
fn begin<'a>(dir: &'a Path, gamedata: &Path, out: &'a Path) -> Result<Ex<'a>, String> {
    let names = bundle_names(dir)?;
    let shared = crate::base::games::shared_dir(gamedata);
    // Shared files from an older version of the extractor are made again. The
    // mark is only written when it is new, and in one step: a second copy of
    // the program that found it half written would clear the folder.
    let mark = shared.join("format.txt");
    if std::fs::read_to_string(&mark).map_or(true, |s| s.trim() != FORMAT) {
        let _ = std::fs::remove_dir_all(&shared);
        std::fs::create_dir_all(&shared).map_err(|e| format!("{}: {e}", shared.display()))?;
        let new = shared.join(format!("format.{}", std::process::id()));
        std::fs::write(&new, FORMAT).and_then(|_| std::fs::rename(&new, &mark)).map_err(|e| e.to_string())?;
    }
    let done = std::fs::read_to_string(shared.join("bundles.txt")).unwrap_or_default().lines().map(str::to_string).collect();
    Ok(Ex { dir, out, shared, done, names, credits: BTreeMap::new(), warn: vec![] })
}

/// Copies one game: its own tables, maps, menus and music into `gamedata/ffN/`,
/// and anything shared that isn't there yet into `gamedata/shared/`.
pub fn run(game: &Path, gamedata: &Path, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut x = begin(&dir, gamedata, &out)?;

    progress(0.0, "Reading tables and text");
    x.texts("master", &|p| p.ends_with(".csv").then(|| format!("master/{}", base(p).to_lowercase())))?;
    x.texts("message", &|p| p.ends_with(".txt").then(|| format!("message/{}", base(p).to_lowercase())))?;
    if let Err(e) = x.texts("misc", &|p| p.ends_with("serial_misc_assets.json").then(|| "misc.json".to_string())) {
        x.warn.push(e);
    }
    // More texts, such as FFIII's suggested names.
    if let Err(e) = x.texts("common_message", &|p| p.ends_with(".txt").then(|| format!("message/common_{}", base(p).to_lowercase()))) {
        x.warn.push(e);
    }
    let ai = x.names.keys().filter(|k| k.contains("monster_ai") || k.contains("battle_script")).cloned().collect::<Vec<_>>();
    for b in ai {
        x.texts(&b, &|p| p.ends_with(".json").then(|| format!("ai/{}", base(p).to_lowercase())))?;
    }
    maps(&mut x, progress)?;
    sprites(&mut x, progress)?;
    menu_pictures(&mut x, n, progress)?;
    sounds(&mut x, progress)?;
    music(&mut x, n, &mut *progress)?;

    effects(&mut x, &mut |f, w| progress(0.97 + 0.03 * f, w))?;
    faces(&mut x)?;
    let c = x.credit_list();
    x.save("credits.txt", c.as_bytes())?;
    let w = x.warn.join("\n");
    x.save("skipped.txt", w.as_bytes())?;
    x.save("format.txt", FORMAT.as_bytes())?;
    progress(1.0, "Done");
    Ok(())
}

/// Maps with their scenes, what lies far behind them, and the sky.
fn maps(x: &mut Ex, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let mut maps: Vec<String> =
        x.names.keys().filter(|k| k.strip_prefix("map_").is_some_and(|r| r.len() == 5 && r.bytes().all(|c| c.is_ascii_digit()))).cloned().collect();
    maps.sort();
    let total = maps.len() as f32;
    for (i, m) in maps.iter().enumerate() {
        progress(0.04 + 0.3 * i as f32 / total, "Copying maps and story events");
        let to = |p: &str| {
            let i = p.find("/Res/Map/")?;
            p.ends_with(".json").then(|| format!("map/{}", &p[i + 9..]).to_lowercase())
        };
        x.texts(m, &to)?;
        x.textures(m, &|p, _| p.find("/Res/Map/").map(|i| format!("map/{}", p[i + 9..].to_lowercase())))?;
    }
    x.texts("map_script", &|p| p.ends_with(".json").then(|| format!("map/map_script/{}", base(p).to_lowercase())))?;
    let far: Vec<String> = x.names.keys().filter(|k| k.starts_with("map_far") || k.starts_with("map_near")).cloned().collect();
    for b in far {
        if let Err(e) = x.textures(&b, &|p, _| Some(format!("map/far/{}", base(p).to_lowercase()))) {
            x.warn.push(e);
        }
    }

    // The sky and haze shown when the world map is seen tilted ("bird view").
    if x.names.contains_key("world_skybox") {
        if let Err(e) = x.textures("world_skybox", &|p, _| Some(format!("map/sky/{}", base(p).to_lowercase()))) {
            x.warn.push(e);
        }
    }
    Ok(())
}

/// Characters, weapons, monsters and backdrops.
fn sprites(x: &mut Ex, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    // Characters, weapons, monsters and backdrops carry the game they come
    // from in their names, and games lend them to each other, so they are shared.
    let shared = x.shared.clone();
    let mut sets: Vec<String> = x.names.keys().filter(|k| ["mo_ff", "bc_ff", "wp_ff"].iter().any(|p| k.starts_with(p))).cloned().collect();
    sets.sort();
    let total = sets.len() as f32;
    for (i, b) in sets.iter().enumerate() {
        progress(0.34 + 0.2 * i as f32 / total, "Copying characters and weapons");
        if !x.done.contains(b) {
            std::fs::create_dir_all(shared.join("sprite")).map_err(|e| e.to_string())?;
            x.strip_in(&shared, b, &format!("sprite/{b}"))?;
            if b.starts_with("mo_") {
                let bb = x.open(b)?;
                for (p, id) in &bb.container {
                    if let Some(o) = bb.get(*id).filter(|o| o.class == unity::TEXT && p.ends_with("anim_info.json")) {
                        let (_, d) = bb.text(o)?;
                        x.save_shared(&format!("sprite/{b}.json"), d)?;
                    }
                }
            }
            x.mark_done(b);
        }
        x.credit(b, "pictures (shared)");
    }
    let mut mons: Vec<String> = x.names.keys().filter(|k| k.starts_with("mn_ff") || k.starts_with("bg_ff")).cloned().collect();
    mons.sort();
    let total = mons.len() as f32;
    for (i, b) in mons.iter().enumerate() {
        progress(0.54 + 0.2 * i as f32 / total, "Copying monsters and backdrops");
        if !x.done.contains(b) {
            x.textures_in(&shared, b, &|_, n| Some(format!("monster/{}.png", n.to_lowercase())))?;
            x.mark_done(b);
        } else {
            x.credit(b, "pictures (shared)");
        }
    }
    Ok(())
}

fn menu_pictures(x: &mut Ex, n: u8, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    progress(0.74, "Copying menu pictures");
    let own_ui = format!("UI_FF{n}");
    x.textures("common", &|p, _| {
        let b = base(p);
        (b.starts_with("UI_Common") || b.starts_with(&own_ui) || b.contains("_en") || b.starts_with("Field_")).then(|| format!("ui/{}", b.to_lowercase()))
    })?;
    x.textures("common_title", &|p, _| Some(format!("ui/{}", base(p).to_lowercase())))?;
    x.textures("chara_field", &|p, _| Some(format!("ui/{}", base(p).to_lowercase())))?;
    x.textures("battle", &|p, _| Some(format!("ui/{}", base(p).to_lowercase())))?;
    x.textures("key_menu", &|p, _| base(p).starts_with("cursor").then(|| format!("ui/{}", base(p).to_lowercase())))?;
    x.strip("ui_icons", "ui/icons")?;
    if n == 6 {
        arrows(x)?;
    }
    Ok(())
}
/// Whether FFVI's arrows for the forks of the Serpent Trench have been copied.
pub fn arrows_ready(out: &Path) -> bool {
    !out.ends_with("ff6") || out.join("ui/ui_ff6_arrow_unselected.png").exists()
}
pub fn run_arrows(game: &Path, gamedata: &Path) -> Result<(), String> {
    let dir = bundle_dir(game).ok_or_else(|| format!("{} doesn't look like an installed Pixel Remaster game", game.display()))?;
    let n = crate::base::games::which(game).ok_or_else(|| format!("{}: can't tell which game this is", game.display()))?;
    let out = crate::base::games::own_dir(gamedata, n);
    let mut x = begin(&dir, gamedata, &out)?;
    arrows(&mut x)?;
    keep_credits(&mut x)
}
fn arrows(x: &mut Ex) -> Result<(), String> {
    x.textures("key_choice_direction", &|p, _| Some(format!("ui/{}", base(p).to_lowercase()))).map(|_| ())
}

fn sounds(x: &mut Ex, progress: &mut dyn FnMut(f32, &str)) -> Result<(), String> {
    let table = std::fs::read_to_string(x.out.join("master").join("se_asset.csv")).map(|s| csv(&s)).unwrap_or_default();
    // Sound effects: every game carries all six banks, so each sound is
    // stored once under its own name; `se_asset.csv` says which id is which.
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in table {
        by.entry(r["se_name"].clone()).or_default().push(r["asset_name"].to_lowercase());
    }
    let total = by.values().map(|v| v.len()).sum::<usize>().max(1) as f32;
    let mut done = 0;
    for (bundle, mut list) in by {
        list.sort();
        list.dedup();
        let todo: Vec<String> = list.iter().filter(|n| !x.shared.join(format!("se/{}.wav", se_stem(n))).exists()).cloned().collect();
        done += list.len() - todo.len();
        if todo.is_empty() {
            x.credit(&bundle, &format!("{} sounds (shared)", list.len()));
            continue;
        }
        let b = match x.open(&bundle) {
            Ok(b) => b,
            Err(e) => {
                x.warn.push(e);
                continue;
            }
        };
        for name in todo {
            progress(0.78 + 0.12 * done as f32 / total, "Converting sound effects");
            done += 1;
            let Some((p, o)) = b.container.iter().find(|(p, _)| base(p).to_lowercase().starts_with(&name)) else {
                x.warn.push(format!("sound {name} isn't in this copy"));
                continue;
            };
            let Some(o) = b.get(*o) else { continue };
            let (_, d) = b.text(o)?;
            // The banks scramble their streams like the music's; read them the
            // same way, and fall back to a plain stream for any other kind.
            let pcm = match crate::import::sead::materials(d).ok().and_then(|m| m.into_iter().next()) {
                Some(m) => crate::import::hca::decode(&m.hca),
                None => crate::import::hca::find_stream(d).ok_or("no sound inside".to_string()).and_then(crate::import::hca::decode),
            };
            match pcm {
                Ok(pcm) => {
                    x.save_shared(&format!("se/{}.wav", se_stem(&name)), &wav_bytes(&pcm))?;
                    x.credit(&bundle, p);
                }
                Err(e) => x.warn.push(format!("{name}: {e}")),
            }
        }
    }
    Ok(())
}

/// Whether the list of sounds, their loops and loudness has been made with
/// all of these games.
pub fn se_extras_ready(gamedata: &Path, games: &[u8]) -> bool {
    let dir = crate::base::games::shared_dir(gamedata).join("se");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    let done = read("extras-games.txt");
    read("extras.csv").starts_with(SE_EXTRAS) && games.iter().all(|n| done.lines().any(|l| l == n.to_string()))
}
const SE_EXTRAS: &str = "sound,loop_start,loop_end,loudness,echo\n";

/// Reads, for every sound effect of these games, where it loops, how loud the
/// bank plays it and whether a place's echo is heard on it, into
/// `shared/se/extras.csv` (the sounds themselves are plain WAVs). What is
/// there already stays.
pub fn se_extras(games: &[(u8, PathBuf)], gamedata: &Path) -> Result<(), String> {
    let file = crate::base::games::shared_dir(gamedata).join("se/extras.csv");
    let mut rows = std::fs::read_to_string(&file).ok().filter(|s| s.starts_with(SE_EXTRAS)).unwrap_or_else(|| SE_EXTRAS.into());
    let mut done = String::new();
    let mut seen: HashSet<String> = csv(&rows).into_iter().map(|r| r["sound"].clone()).collect();
    for (n, game) in games {
        let Some(dir) = bundle_dir(game) else { continue };
        let out = crate::base::games::own_dir(gamedata, *n);
        if !is_ready(&out) {
            continue;
        }
        done += &format!("{n}\n");
        let x = begin(&dir, gamedata, &out)?;
        let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in std::fs::read_to_string(out.join("master/se_asset.csv")).map(|s| csv(&s)).unwrap_or_default() {
            let name = r["asset_name"].to_lowercase();
            if seen.insert(se_stem(&name)) {
                by.entry(r["se_name"].clone()).or_default().push(name);
            }
        }
        for (bundle, list) in by {
            let Ok(b) = x.open(&bundle) else { continue };
            for name in list {
                let Some((_, o)) = b.container.iter().find(|(p, _)| base(p).to_lowercase().starts_with(&name)) else { continue };
                let Some(o) = b.get(*o) else { continue };
                let Ok((_, d)) = b.text(o) else { continue };
                let vol = crate::import::sead::volume(d).unwrap_or(0.5);
                let (ls, le) = crate::import::sead::materials(d).ok().and_then(|m| m.into_iter().next()).map_or((0, 0), |m| (m.loop_start, m.loop_end));
                rows += &format!("{},{ls},{le},{vol:.4},{}\n", se_stem(&name), u8::from(crate::import::sead::echoes(d)));
            }
        }
    }
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&file, rows).map_err(|e| e.to_string())?;
    std::fs::write(file.with_file_name("extras-games.txt"), done).map_err(|e| e.to_string())
}

/// What follows the game in a music file name: `SWAV_BGM_FF6_01b.mab` is
/// "01b", `SWAV_BGM_FF1_7.mab` "07"; empty when it isn't one.
pub fn track_key(asset: &str) -> String {
    let a = asset.to_lowercase();
    let a = a.trim_end_matches(".mab");
    let Some(i) = a.find("_ff") else { return String::new() };
    let rest = &a[i + 3..];
    let Some(j) = rest.find('_') else { return String::new() };
    let key = &rest[j + 1..];
    match key.parse::<u32>() {
        Ok(n) if n > 0 => format!("{n:02}"),
        _ if !key.is_empty() && key.as_bytes()[0].is_ascii_digit() => key.to_string(),
        _ => String::new(),
    }
}

/// A sound's file name without its `.sab` ending.
pub fn se_stem(asset: &str) -> String {
    asset.to_lowercase().trim_end_matches(".sab").to_string()
}

pub fn wav_bytes(p: &crate::import::hca::Pcm) -> Vec<u8> {
    let data: Vec<u8> = p.s.iter().flat_map(|v| ((v * 32767.0).clamp(-32768.0, 32767.0) as i16).to_le_bytes()).collect();
    let mut o = Vec::with_capacity(44 + data.len());
    o.extend(b"RIFF");
    o.extend((36 + data.len() as u32).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend((p.ch as u16).to_le_bytes());
    o.extend(p.rate.to_le_bytes());
    o.extend((p.rate * p.ch as u32 * 2).to_le_bytes());
    o.extend((p.ch as u16 * 2).to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend((data.len() as u32).to_le_bytes());
    o.extend(data);
    o
}
