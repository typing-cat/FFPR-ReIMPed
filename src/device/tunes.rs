//! Where tunes come from: the player's own files, the game's own music, and
//! the few written for this project.
use super::audio::wav_info;
use crate::device::audio::{Clip, Source};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Finds a file for a track: the full name (BGM_FF1_07), or a name that begins or
/// ends with the track number (07 - Town.ogg, ff1-7.pcm).
pub fn own_file(dir: &Path, track: u32) -> Option<PathBuf> {
    let mut best = None;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        let ext = p.extension()?.to_string_lossy().to_lowercase();
        if !["ogg", "wav", "pcm"].contains(&ext.as_str()) {
            continue;
        }
        let s = p.file_stem()?.to_string_lossy().to_lowercase();
        if s == format!("bgm_ff1_{track:02}") || s == format!("swav_bgm_ff1_{track:02}") {
            return Some(p);
        }
        let lead: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        let tail: String = s.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
        if lead.parse() == Ok(track) || lead.is_empty() && tail.parse() == Ok(track) {
            best = Some(p);
        }
    }
    best
}

pub fn open_file(p: &Path, rate: u32, looped: bool) -> Option<Box<dyn Source>> {
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    if ext == "ogg" {
        let r = lewton::inside_ogg::OggStreamReader::new(BufReader::new(File::open(p).ok()?)).ok()?;
        let step = r.ident_hdr.audio_sample_rate as f32 / rate as f32;
        return Some(Box::new(Ogg { ch: r.ident_hdr.audio_channels as usize, r, buf: vec![], i: 0.0, step, looped }));
    }
    let mut f = BufReader::with_capacity(1 << 16, File::open(p).ok()?);
    let mut head = vec![0; 4096];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    let size = f.get_ref().metadata().ok()?.len();
    // MSU-1 tracks: "MSU1", the loop point in samples, then 44.1 kHz stereo
    let (ch, sr, at, end, lp) = if head.get(..4)? == b"MSU1" {
        (2, 44100, 8u64, size, u32::from_le_bytes(head.get(4..8)?.try_into().ok()?) as u64 * 4)
    } else {
        let mut h2 = head.clone();
        h2.resize(size.min(1 << 20) as usize, 0);
        let (c, r, a, _) = wav_info(&head).or_else(|| wav_info(&h2))?;
        (c, r, a as u64, size, 0)
    };
    f.seek(SeekFrom::Start(at)).ok()?;
    Some(Box::new(Raw { f, ch, at, end, pos: at, lp, step: sr as f32 / rate as f32, t: 1.0, cur: (0.0, 0.0), looped }))
}

pub(super) struct Raw {
    pub(super) f: BufReader<File>,
    pub(super) ch: usize,
    pub(super) at: u64,
    pub(super) end: u64,
    pub(super) pos: u64,
    pub(super) lp: u64,
    pub(super) step: f32,
    pub(super) t: f32,
    pub(super) cur: (f32, f32),
    pub(super) looped: bool,
}
impl Source for Raw {
    fn next(&mut self) -> Option<(f32, f32)> {
        while self.t >= 1.0 {
            self.t -= 1.0;
            let n = self.ch as u64 * 2;
            if self.pos + n > self.end {
                if !self.looped || self.end < self.at + n {
                    return None;
                }
                self.pos = if self.at + self.lp + n < self.end { self.at + self.lp } else { self.at };
                self.f.seek(SeekFrom::Start(self.pos)).ok()?;
            }
            let mut b = [0u8; 4];
            self.f.read_exact(&mut b[..n as usize]).ok()?;
            self.pos += n;
            let a = i16::from_le_bytes([b[0], b[1]]) as f32;
            self.cur = (a, if self.ch == 2 { i16::from_le_bytes([b[2], b[3]]) as f32 } else { a });
        }
        self.t += self.step;
        Some(self.cur)
    }
}

pub(super) struct Ogg {
    pub(super) r: lewton::inside_ogg::OggStreamReader<BufReader<File>>,
    pub(super) ch: usize,
    pub(super) buf: Vec<i16>,
    pub(super) i: f32,
    pub(super) step: f32,
    pub(super) looped: bool,
}
impl Source for Ogg {
    fn next(&mut self) -> Option<(f32, f32)> {
        while (self.i as usize + 1) * self.ch > self.buf.len() {
            self.i -= (self.buf.len() / self.ch) as f32;
            match self.r.read_dec_packet_itl().ok()? {
                Some(b) => self.buf = b,
                None if self.looped => {
                    self.r.seek_absgp_pg(0).ok()?;
                    self.buf.clear();
                    self.i = 0.0;
                }
                None => return None,
            }
        }
        let k = self.i as usize * self.ch;
        self.i += self.step;
        Some((self.buf[k] as f32, self.buf[k + (self.ch > 1) as usize] as f32))
    }
}

// ---- the game's own music, extracted from the player's copy

/// Opens `bgm/NN.hca` from the extracted data, looping as the game does.
/// The game's own tune and how loud its bank plays it.
pub fn game_track(data: &Path, track: &str, rate: u32, looped: bool) -> Option<(Box<dyn Source>, f32)> {
    if track.is_empty() {
        return None;
    }
    let d = std::fs::read(data.join(format!("bgm/{track}.hca"))).ok()?;
    // Numbered rows may be written without the leading zero.
    let same = |v: &str| v == track || v.parse::<u32>().ok().zip(track.parse::<u32>().ok()).is_some_and(|(a, b)| a == b);
    let dec = crate::import::hca::Decoder::new(&d).ok()?;
    let (mut ls, mut le, mut own) = (0u64, 0u64, crate::import::sead::FULL);
    if let Ok(t) = std::fs::read_to_string(data.join("bgm/loops.csv")) {
        for r in crate::import::csv(&t) {
            if r.get("track").is_some_and(|v| same(v)) {
                ls = r.get("loop_start").and_then(|v| v.parse().ok()).unwrap_or(0);
                le = r.get("loop_end").and_then(|v| v.parse().ok()).unwrap_or(0);
                own = r.get("loudness").and_then(|v| v.parse().ok()).unwrap_or(crate::import::sead::FULL);
            }
        }
    }
    // A track without loop points plays once and ends (the FFVI prologue,
    // FFI's fanfares): the originals' own files carry no loop for them.
    let looped = looped && le > ls;
    let (delay, ch) = (dec.delay as u64, dec.ch);
    let end = (dec.frames as u64 * 1024).saturating_sub(dec.pad as u64);
    let (lp, end) = if looped && le > ls && delay + le <= end { (delay + ls, delay + le) } else { (delay, end) };
    let step = dec.rate as f64 / rate as f64;
    Some((
        Box::new(HcaMusic {
            d,
            dec,
            buf: vec![0.0; 1024 * ch],
            old: vec![0.0; 1024 * ch],
            have: usize::MAX,
            pos: delay as f64,
            start: delay,
            lp,
            end,
            step,
            looped,
        }),
        own,
    ))
}

pub(super) struct HcaMusic {
    pub(super) d: Vec<u8>,
    pub(super) dec: crate::import::hca::Decoder,
    pub(super) buf: Vec<f32>,
    /// the frame before it
    pub(super) old: Vec<f32>,
    /// which frame is in `buf`
    pub(super) have: usize,
    /// read position, in source samples from the start of the stream
    pub(super) pos: f64,
    pub(super) start: u64,
    pub(super) lp: u64,
    pub(super) end: u64,
    pub(super) step: f64,
    pub(super) looped: bool,
}
impl HcaMusic {
    pub(super) fn sample(&mut self, at: u64) -> Option<(f32, f32)> {
        let f = (at / 1024) as usize;
        let ch = self.dec.ch;
        let k = (at as usize % 1024) * ch;
        if f.wrapping_add(1) == self.have {
            return Some((self.old[k], self.old[k + ch - 1]));
        }
        if f != self.have {
            std::mem::swap(&mut self.buf, &mut self.old);
            if f != self.have.wrapping_add(1) {
                // a jump: run the frame before once so the overlap is right
                self.dec.reset();
                if f > 0 {
                    self.dec.frame(&self.d, f - 1, &mut self.old).ok()?;
                }
            }
            self.dec.frame(&self.d, f, &mut self.buf).ok()?;
            self.have = f;
        }
        Some((self.buf[k], self.buf[k + ch - 1]))
    }
}
impl Source for HcaMusic {
    fn next(&mut self) -> Option<(f32, f32)> {
        if self.pos + 1.0 >= self.end as f64 {
            if !self.looped || self.end <= self.lp + 1 {
                return None;
            }
            self.pos -= (self.end - self.lp) as f64;
            self.pos = self.pos.max(self.start as f64);
        }
        let i = self.pos as u64;
        let t = (self.pos - i as f64) as f32;
        let a = self.sample(i)?;
        let b = if i + 1 < self.end { self.sample(i + 1)? } else { self.sample(self.lp)? };
        self.pos += self.step;
        Some(((a.0 + (b.0 - a.0) * t) * 32767.0, (a.1 + (b.1 - a.1) * t) * 32767.0))
    }
    fn seek(&mut self, secs: f32) {
        let to = self.start as f64 + secs as f64 * self.dec.rate as f64;
        if to < self.end as f64 {
            self.pos = to;
        }
    }
    fn secs(&self) -> Option<f32> {
        (!self.looped).then(|| (self.end - self.start) as f32 / self.dec.rate as f32)
    }
}

// ---- tunes written for this project

pub(super) struct Part {
    pub(super) notes: Vec<(u32, u32, f32)>,
    pub(super) i: usize,
    pub(super) ph: f32,
    pub(super) kind: u8,
}
pub(super) struct Synth {
    pub(super) parts: Vec<Part>,
    pub(super) t: u32,
    pub(super) len: u32,
    pub(super) looped: bool,
    pub(super) rate: f32,
    pub(super) noise: u32,
}

pub(super) fn parse(s: &str, tempo: f32, rate: f32) -> (Vec<(u32, u32, f32)>, u32) {
    let whole = 240.0 / tempo * rate;
    let b: Vec<char> = s.chars().collect();
    let (mut i, mut oct, mut len, mut t) = (0, 4i32, 8.0f32, 0.0f32);
    let mut v = vec![];
    let num = |i: &mut usize| {
        let mut n = 0;
        while *i < b.len() && b[*i].is_ascii_digit() {
            n = n * 10 + b[*i] as u32 - 48;
            *i += 1;
        }
        n
    };
    while i < b.len() {
        let c = b[i];
        i += 1;
        match c {
            'o' => oct = num(&mut i) as i32,
            'l' => len = num(&mut i) as f32,
            '<' => oct -= 1,
            '>' => oct += 1,
            'a'..='g' | 'r' | 'x' | 'y' | 'z' => {
                let mut k = match c {
                    'c' => 0,
                    'd' => 2,
                    'e' => 4,
                    'f' => 5,
                    'g' => 7,
                    'a' => 9,
                    _ => 11,
                };
                if i < b.len() && (b[i] == '+' || b[i] == '-') {
                    k += if b[i] == '+' { 1 } else { -1 };
                    i += 1;
                }
                let n = num(&mut i);
                let mut d = 1.0 / if n > 0 { n as f32 } else { len };
                if i < b.len() && b[i] == '.' {
                    d *= 1.5;
                    i += 1;
                }
                let f = match c {
                    'r' => 0.0,
                    'x' => 1.0, // drum
                    'y' => 2.0, // snare
                    'z' => 3.0, // hat
                    _ => 440.0 * 2f32.powf((oct * 12 + k - 57) as f32 / 12.0),
                };
                let e = t + d * whole;
                if f > 0.0 {
                    v.push((t as u32, e as u32, f));
                }
                t = e;
            }
            _ => {}
        }
    }
    (v, t as u32)
}

pub fn tune(track: u32, rate: u32, looped: bool) -> Option<Box<dyn Source>> {
    let name = match track {
        1 | 2 => "title",
        3 | 30 => "castle",
        4 => "world",
        5 | 8 | 29 => "calm",
        7 => "town",
        6 | 10 => "cave",
        9 => "sail",
        11 | 14 | 15 => "deep",
        12 => "calm",
        13 => "sky",
        16 => "battle",
        17 => "win",
        18 => "sad",
        19 => "rest",
        20..=28 => "gain",
        31..=33 => "boss",
        34 => "deep",
        _ => return None,
    };
    let (_, tempo, ps) = TUNES.iter().find(|t| t.0 == name)?;
    let mut parts = vec![];
    let mut len = 0;
    for (k, p) in ps.iter().enumerate() {
        let (one, n) = parse(p, *tempo, rate as f32);
        len = len.max(n);
        parts.push((one, n, k as u8));
    }
    let parts = parts
        .into_iter()
        .filter(|p| p.1 > 0)
        .map(|(one, n, kind)| {
            // short patterns repeat under the long ones
            let notes = (0..len.div_ceil(n)).flat_map(|r| one.iter().map(move |x| (x.0 + r * n, x.1 + r * n, x.2))).filter(|x| x.0 < len).collect();
            Part { notes, i: 0, ph: 0.0, kind }
        })
        .collect();
    let once = matches!(name, "rest" | "gain");
    Some(Box::new(Synth { parts, t: 0, len, looped: looped && !once, rate: rate as f32, noise: 1 }))
}

impl Source for Synth {
    fn next(&mut self) -> Option<(f32, f32)> {
        if self.t >= self.len {
            if !self.looped {
                return None;
            }
            self.t = 0;
            self.parts.iter_mut().for_each(|p| p.i = 0);
        }
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let nz = (self.noise & 0xffff) as f32 / 32768.0 - 1.0;
        let (mut l, mut r) = (0.0, 0.0);
        for p in self.parts.iter_mut() {
            while p.i < p.notes.len() && p.notes[p.i].1 <= self.t {
                p.i += 1;
            }
            let Some(&(a, b, f)) = p.notes.get(p.i) else { continue };
            if self.t < a {
                continue;
            }
            let age = (self.t - a) as f32 / self.rate;
            let left = (b - self.t) as f32 / self.rate;
            let edge = (age * 200.0).min(1.0) * (left * 80.0).min(1.0);
            if p.kind == 3 {
                let v = match f as i32 {
                    1 => (age * (90.0 - age * 200.0).max(30.0) * std::f32::consts::TAU).sin() * (-age * 18.0).exp() * 5200.0,
                    2 => nz * (-age * 22.0).exp() * 2600.0,
                    _ => nz * (-age * 70.0).exp() * 1100.0,
                };
                l += v;
                r += v;
                continue;
            }
            p.ph = (p.ph + f / self.rate).fract();
            let (w, g, pan) = match p.kind {
                0 => (if p.ph < 0.25 { 1.0 } else { -0.33 }, 3300.0 * (0.55 + 0.45 * (-age * 3.0).exp()), 0.56),
                1 => (if p.ph < 0.5 { 0.6 } else { -0.6 }, 2300.0 * (0.4 + 0.6 * (-age * 5.0).exp()), 0.36),
                _ => (4.0 * (p.ph - 0.5).abs() - 1.0, 5200.0, 0.5),
            };
            let v = w * g * edge;
            l += v * (1.0 - pan) * 2.0;
            r += v * pan * 2.0;
        }
        self.t += 1;
        Some((l, r))
    }
}

pub(super) type Tune = (&'static str, f32, [&'static str; 4]);
#[rustfmt::skip]
pub(super) const TUNES: [Tune; 15] = [
    ("title", 72.0, [
        "o5 l4 e-2 f g a-2 g f e-2 c d e-1 f2 g a- b-2 a- g f2 e- d c1",
        "o4 l8 c g > c < g a- > c e- c < f > c < a- f g > d < b g e- b- g e- f a- > c < a- g b > d < b c e- g e-",
        "o2 l2 c c f f g g c c e- e- a- a- g g < a- b-", ""]),
    ("castle", 104.0, [
        "o5 l8 g4. a b4 > d4 < c4. < b a2 > b4. > c d4 < b4 a4 g a g2 e4. f+ g4 b4 a4. g f+4 d4 e4 f+ g a4 c+4 d2. r4",
        "o4 l8 d g b g d g b g c e a e d f+ a f+ < b > e g e < b > e g e < a > c+ e c+ < a > d f+ d",
        "o2 l4 g g > d d < a a > d d < e e b b a a > d d", "l8 x z y z x z y z"]),
    ("world", 126.0, [
        "o5 l8 d4. a g4 f4 e4 f g a2 b-4. a g4 e4 f2 d4 r4 d4. f a4 > d4 c4 < b- a g2 a4. g f4 e4 d2. r4",
        "o4 l8 d a f a d a f a c g e g c g e g < b- > f d f < b- > f d f < a > e c+ e < a > e c+ e",
        "o2 l8 d4 d d a4 d4 c4 c c g4 c4 < b-4 b- b- > f4 < b-4 a4 a a > e4 < a4", "l8 x z z z y z z z x z x z y z z z"]),
    ("town", 92.0, [
        "o5 l8 e g4 e c4 d e f a4 f d2 e g4 > c < b4 a g a4 g f e2 c e4 g a4 g e d f4 a g2 f4 e d c4 e g > c2. r4",
        "o4 l8 c g e g d a f a < b > g d g c g e g < a > e c e < f > c < a > c < g > d < b > d c e g e",
        "o2 l4 c g d a < g > d c g < a > e < f > c < g > d c c", ""]),
    ("calm", 84.0, [
        "o5 l8 a4. f+ d4 e f+ g4. e c+2 f+4. a b4 a f+ e2. r4 d4. f+ a4 g f+ e4. g b2 a4 f+ d e4 c+4 d2. r4",
        "o4 l8 d f+ a f+ d f+ a f+ < a > c+ e c+ < a > c+ e c+ < b > d f+ d < b > d f+ d < g b > d < b a > c+ e c+",
        "o2 l2 d d < a a b b g a", ""]),
    ("cave", 96.0, [
        "o4 l8 e4 r g b-4 a4 r2 e4 r g+ b4 a+4 r2 > c4 < b a g4 e-4 f4 e r e-2 e1",
        "o3 l8 e b- e b- e b- e b- e b e b e a+ e a+ c g c g e- b- e- b- d- a- d- a- e b- e b-",
        "o2 l4 e r e r < b- r b- r > c r e- r d- r e r", "l8 x r z r r z y r"]),
    ("sail", 132.0, [
        "o5 l8 c4 e g4 e a4 g e2 d4 f a4 f g4 e c2 c4 e g4 > c < b4 a g4 f e4 f d4 e c2. r4",
        "o4 l8 c e g e c e g e d f a f < g b > d < b a > c e c < f a > c < a g b > d < b c e g e",
        "o2 l4 c g c g d a < g > d < a > e < f > c < g > d c g", "l8 x z y z x x y z"]),
    ("sky", 148.0, [
        "o5 l8 a > c+ e4 c+ < b a4 b > c+ d4 < b4 a4 f+ a > c+4 < a f+ e2. r4 a b > c+4 e c+ d4 < b a g+4 a b > c+4 < b4 a2. r4",
        "o4 l16 a e c+ e a e c+ e b f+ d f+ b f+ d f+ a f+ c+ f+ a f+ c+ f+ g+ e < b > e g+ e < b > e",
        "o2 l8 a a > e < a b b > f+ < b f+ f+ > c+ < f+ e e b e", "l8 x z y z x z y x"]),
    ("deep", 88.0, [
        "o4 l8 c4 d- r f+2 e4 e- r c2 c4 d- r g2 f+4 e- d- c2 > c4 < b r a-2 g4 f+ r e-2 d-4 e- f+ a2 g1",
        "o3 l8 c g- c g- c g- c g- c e- c e- c e- c e- c g c g d- a- d- a- < b > f < b > f c g c g",
        "o2 l2 c f+ c e- c g d- < b", "l8 x r r z r x r z y r r z r r z r"]),
    ("battle", 168.0, [
        "o5 l8 a a4 g a > c4 < a g4 e g a2 a a4 b > c d4 c < b4 g b a2 > e e4 d c d4 < b > c4 < a f e2 f f4 g a g4 f e4 g+ b a2",
        "o4 l8 a e c e a e c e g d < b > d g d < b > d f c < a > c f c < a > c g d < b > d e < b g+ b >",
        "o2 l8 a a > a < a a a > a < a g g > g < g g g > g < g f f > f < f f f > f < f g g > g < g e e > e < e", "l8 x z y z x x y z"]),
    ("boss", 176.0, [
        "o5 l8 d d r d e- r d4 f f r f f+ r f4 a- a- g f e-4 d- c d2 < b- > c d- d- r d- d r d-4 f+ f+ f e- d-4 c < b > c4 e- g- a2",
        "o4 l16 d a- d a- e- a- d a- d a- d a- e- a- d a- d- g d- g d g d- g d- g d- g d g d- g",
        "o2 l8 d d > d < d d d > d- < d d- d- > d- < d- d- d- > c < d-", "l8 x x y z x x y y"]),
    ("win", 138.0, [
        "o5 l8 g g g4 b4 > d4 < a4 b > c d2 < g g a b > c4 e4 d4 < b a g2 e4 g a b4 a g a4 f+ d e f+4. g2. r4",
        "o4 l8 b > d < b > d c e c e < b > d < b > d < a > d < a > d c e c e < b > d < b > d < a > c < a > c < b > d < b > d",
        "o2 l4 g > d c c < g > d d < a > c c < g g > d d < g g", "l8 x z y z"]),
    ("sad", 60.0, [
        "o5 l4 c < b- a- g a-2 g f g2 e- d c1", "o4 l2 e- d c < b- > c c < b b > c1", "o2 l2 a- g f e- f g g g c1", ""]),
    ("gain", 150.0, ["o5 l8 c e g > c4 < b- > c d2", "o4 l8 e g > c < g4 f a b2", "o3 l4 c c f f g2", ""]),
    ("rest", 80.0, ["o5 l8 e f g4 > c4 < b g a4 g1", "o4 l4 c e f e c1", "o3 l4 c c d d c1", ""]),
];

/// Tiny cache of sound effects.
#[derive(Default)]
pub struct Sounds {
    pub(super) map: HashMap<i32, Option<Arc<Clip>>>,
}
impl Sounds {
    /// The sound with this id; `file` is where it is stored.
    pub fn get(&mut self, file: &Path, id: i32) -> Option<Arc<Clip>> {
        if self.map.len() > 48 {
            self.map.clear();
        }
        self.map.entry(id).or_insert_with(|| Clip::load(file).map(Arc::new)).clone()
    }
}
