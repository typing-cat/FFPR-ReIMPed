//! Mixes sound effects and music. Music comes from the player's own `music` folder
//! when a matching file is there, then from the game's music pulled out by the
//! extractor, otherwise from the small tunes written for this project.
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Clip {
    pub s: Vec<i16>,
    pub ch: usize,
    pub rate: u32,
    /// Where the sound loops (in frames), as its bank says; such a sound
    /// plays on until it is stopped.
    pub lp: Option<(usize, usize)>,
    /// How loud the bank plays it (1.0 = as recorded).
    pub vol: f32,
    /// Whether a place's echo is heard on it.
    pub echo: bool,
}

impl Clip {
    pub fn load(p: &Path) -> Option<Clip> {
        let p = crate::games::resolve(p);
        let b = std::fs::read(&p).ok()?;
        let (ch, rate, at, len) = wav_info(&b)?;
        let s: Vec<i16> = b[at..at + len].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        let (mut lp, mut vol, mut echo) = (None, 1.0, false);
        if let (Some(dir), Some(stem)) = (p.parent(), p.file_stem().and_then(|s| s.to_str())) {
            if let Some(&(a, e, v, far)) = extras(dir).get(stem) {
                (vol, echo) = (v, far);
                let frames = s.len() / ch.max(1);
                if e > a && e <= frames {
                    lp = Some((a, e));
                }
            }
        }
        Some(Clip { s, ch, rate, lp, vol, echo })
    }
}

/// Where it loops, how loud it is, whether it echoes.
type Extra = (usize, usize, f32, bool);
/// `se/extras.csv`, read once.
type Extras = HashMap<PathBuf, &'static HashMap<String, Extra>>;
static EXTRAS: std::sync::OnceLock<std::sync::Mutex<Extras>> = std::sync::OnceLock::new();
/// The list has been written anew.
pub fn extras_changed() {
    EXTRAS.get_or_init(Default::default).lock().unwrap().clear();
}
fn extras(dir: &Path) -> &'static HashMap<String, Extra> {
    let mut all = EXTRAS.get_or_init(Default::default).lock().unwrap();
    all.entry(dir.to_path_buf()).or_insert_with(|| {
        let t = std::fs::read_to_string(dir.join("extras.csv")).unwrap_or_default();
        let m = crate::extract::csv(&t)
            .into_iter()
            .filter_map(|r| {
                let n = |k: &str| r.get(k).and_then(|v| v.parse::<f64>().ok());
                Some((
                    r.get("sound")?.clone(),
                    (n("loop_start")? as usize, n("loop_end")? as usize, n("loudness").unwrap_or(0.5) as f32, n("echo") == Some(1.0)),
                ))
            })
            .collect();
        Box::leak(Box::new(m))
    })
}

fn wav_info(b: &[u8]) -> Option<(usize, u32, usize, usize)> {
    if b.get(..4)? != b"RIFF" {
        return None;
    }
    let (mut p, mut f) = (12, None);
    while p + 8 <= b.len() {
        let n = u32::from_le_bytes(b[p + 4..p + 8].try_into().ok()?) as usize;
        match &b[p..p + 4] {
            b"fmt " => {
                let c = u16::from_le_bytes([b[p + 10], b[p + 11]]) as usize;
                let r = u32::from_le_bytes(b[p + 12..p + 16].try_into().ok()?);
                if u16::from_le_bytes([b[p + 22], b[p + 23]]) != 16 || c == 0 || c > 2 {
                    return None;
                }
                f = Some((c, r));
            }
            b"data" => return f.map(|(c, r)| (c, r, p + 8, n.min(b.len() - p - 8) & !1)),
            _ => {}
        }
        p += 8 + n + (n & 1);
    }
    None
}

/// What a fade leads to.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Go,
    End,
    Hold,
}
/// A loudness (or a pitch) on its way to another.
#[derive(Clone, Copy)]
struct Slide {
    now: f32,
    to: f32,
    by: f32,
}
impl Slide {
    fn at(v: f32) -> Slide {
        Slide { now: v, to: v, by: 0.0 }
    }
    fn go(&mut self, to: f32, secs: f32, rate: u32) {
        self.to = to;
        self.by = (to - self.now).abs() / (secs.max(0.005) * rate as f32);
    }
    fn step(&mut self) -> f32 {
        if self.now != self.to {
            self.now += (self.to - self.now).clamp(-self.by, self.by);
        }
        self.now
    }
}
/// A tune's or sound's fade, and whether it is held.
struct Fade {
    level: Slide,
    then: Then,
}
impl Fade {
    fn begin(secs: f32, rate: u32) -> Fade {
        let mut level = Slide::at(1.0);
        if secs > 0.0 {
            level.now = 0.0;
            level.go(1.0, secs, rate);
        }
        Fade { level, then: Then::Go }
    }
    fn to(&mut self, then: Then, secs: f32, rate: u32) {
        // (one that is ending isn't brought back)
        if self.then == Then::End && then != Then::End {
            return;
        }
        self.then = then;
        self.level.go(if then == Then::Go { 1.0 } else { 0.0 }, secs, rate);
    }
    fn over(&self) -> bool {
        self.then == Then::End && self.level.now <= 0.0
    }
    fn held(&self) -> bool {
        self.then == Then::Hold && self.level.now <= 0.0
    }
}

struct Voice {
    clip: Arc<Clip>,
    pos: u64,
    step: u64,
    looped: bool,
    tag: i32,
    id: i32,
    fade: Fade,
    /// how loud in the left and the right ear
    ears: (f32, f32),
    pitch: Slide,
    done: bool,
}
impl Voice {
    /// The next sample for both ears; none while it is held or over.
    fn next(&mut self) -> Option<(f32, f32)> {
        if self.fade.held() {
            return None;
        }
        let c = &self.clip;
        if let (true, Some((a, e))) = (self.looped, c.lp) {
            if (self.pos >> 16) as usize >= e {
                self.pos = (a as u64) << 16 | (self.pos & 0xffff);
            }
        }
        let mut i = (self.pos >> 16) as usize * c.ch;
        if i + c.ch > c.s.len() {
            if !self.looped || c.s.is_empty() {
                self.done = true;
                return None;
            }
            (self.pos, i) = (0, 0);
        }
        let g = self.fade.level.step();
        let p = self.pitch.step();
        self.pos += if p == 1.0 { self.step } else { (self.step as f32 * p) as u64 };
        Some((c.s[i] as f32 * g * self.ears.0, c.s[i + c.ch - 1] as f32 * g * self.ears.1))
    }
}

/// The caves' echo (`map.reverb_flag` 1). The original's preset 1, "Cave",
/// measured: the sound comes back after 237.7 ms at 0.353 of its loudness and
/// again and again at 0.387 of the time before, a little softened, the same
/// in both ears. Its presets 2 to 5 add nothing.
struct Echo {
    line: Vec<f32>,
    at: usize,
    last: (f32, f32),
    /// samples until the line has gone quiet
    left: usize,
}
const ECHO_SECS: f32 = 0.237708;
const ECHO_FIRST: f32 = 0.353;
const ECHO_AGAIN: f32 = 0.387;
impl Echo {
    fn new(rate: u32) -> Echo {
        Echo { line: vec![0.0; (ECHO_SECS * rate as f32) as usize], at: 0, last: (0.0, 0.0), left: 0 }
    }
    fn next(&mut self, x: f32) -> f32 {
        if x != 0.0 {
            // (after ten times round it is below a sixteen-bit step)
            self.left = self.line.len() * 10;
        } else if self.left == 0 {
            return 0.0;
        }
        self.left -= 1;
        let back = self.line[self.at];
        let soft = 0.25 * x + 0.5 * self.last.0 + 0.25 * self.last.1;
        self.last = (x, self.last.0);
        self.line[self.at] = soft * ECHO_FIRST + back * ECHO_AGAIN;
        self.at = (self.at + 1) % self.line.len();
        back
    }
}

/// A tune in one of the two channels.
struct Track {
    src: Box<dyn Source>,
    id: i32,
    /// The bank's own loudness.
    own: f32,
    fade: Fade,
    /// The tune's speed (FFV's PitchBGM and BGMテンポアップ): samples are
    /// skipped or repeated, so it goes higher as it goes faster.
    pitch: Slide,
    acc: f32,
    last: (f32, f32),
    /// Samples gone by so far (scenes timed to the music).
    played: u64,
    done: bool,
}
impl Track {
    fn next(&mut self) -> (f32, f32) {
        if self.done || self.fade.held() {
            return (0.0, 0.0);
        }
        self.played += 1;
        self.acc += self.pitch.step().clamp(0.1, 4.0);
        while self.acc >= 1.0 {
            self.acc -= 1.0;
            match self.src.next() {
                Some(x) => self.last = x,
                None => {
                    self.done = true;
                    return (0.0, 0.0);
                }
            }
        }
        let g = self.fade.level.step() * self.own;
        (self.last.0 * g, self.last.1 * g)
    }
}

pub trait Source: Send {
    /// Next stereo sample, or None at the end.
    fn next(&mut self) -> Option<(f32, f32)>;
    /// Starts this many seconds in (only the game's own tunes can).
    fn seek(&mut self, _secs: f32) {}
    /// How long it is, if it ends and that is known.
    fn secs(&self) -> Option<f32> {
        None
    }
}

/// How loud a sound of one channel plays in the middle, against one of two
/// (measured in FFVI).
const ONE_EAR: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// A tune that makes room for another in its channel fades this long
/// (`StaticChannelController.AddToChannel`).
const MAKES_ROOM: f32 = 0.5;
/// The channels: a place's tune and own sound are in the first, a fight's
/// tune and a vehicle's sound in the second.
pub const PLACE: usize = 0;
pub const OTHER: usize = 1;
/// How a sound begins: faded in, from some seconds in, and where between left
/// (-0.5) and right (0.5).
#[derive(Clone, Copy, Default)]
pub struct How {
    pub fade: f32,
    pub seek: f32,
    pub side: f32,
}
/// A sound no script's variable names.
pub const NO_TAG: i32 = -1;
/// The tags of the places' sounds, by channel.
const PLACE_TAG: i32 = -7000;

pub struct Mixer {
    pub rate: u32,
    voices: Vec<Voice>,
    tunes: [Option<Track>; 2],
    /// Tunes that have given way and are fading out.
    going: Vec<Track>,
    /// The scripts' own loudness of the music and the sounds (SetVolume).
    told: [Slide; 2],
    pub vol_bgm: f32,
    pub vol_se: f32,
    /// Whether the place gives its sounds an echo.
    pub echoes: bool,
    echo: Echo,
}

impl Mixer {
    pub fn new(rate: u32) -> Mixer {
        Mixer {
            rate,
            voices: vec![],
            tunes: [None, None],
            going: vec![],
            told: [Slide::at(1.0); 2],
            vol_bgm: 0.5,
            vol_se: 0.5,
            echoes: false,
            echo: Echo::new(rate),
        }
    }

    // ---- sounds
    pub fn play(&mut self, clip: Arc<Clip>, id: i32, tag: i32, looped: bool, how: How) {
        let How { fade, seek, side } = how;
        // (what a script's variable named before can't be stopped by it any more)
        self.voices.iter_mut().filter(|v| v.tag == tag && tag >= 0).for_each(|v| v.tag = NO_TAG);
        let step = ((clip.rate as u64) << 16) / self.rate as u64;
        // Full: the oldest one-off sound gives way; sounds that go round
        // (a place's wind) keep playing.
        if self.voices.len() >= 16 {
            let k = self.voices.iter().position(|v| !v.looped).unwrap_or(0);
            self.voices.remove(k);
        }
        // (measured: gains by the sine and cosine, 0.707 each in the middle)
        let turn = std::f32::consts::FRAC_PI_4 * (1.0 + std::f32::consts::SQRT_2 * side.clamp(-0.5, 0.5));
        let g = clip.vol * std::f32::consts::SQRT_2 * if clip.ch == 1 { ONE_EAR } else { 1.0 };
        let looped = looped || clip.lp.is_some();
        let fade = Fade::begin(fade, self.rate);
        self.voices.push(Voice {
            pos: ((seek * clip.rate as f32) as u64) << 16,
            clip,
            step,
            looped,
            tag,
            id,
            fade,
            ears: (g * turn.cos(), g * turn.sin()),
            pitch: Slide::at(1.0),
            done: false,
        });
    }
    pub fn stop_se(&mut self, tag: i32, secs: f32) {
        let r = self.rate;
        self.voices.iter_mut().filter(|v| v.tag == tag).for_each(|v| v.fade.to(Then::End, secs, r));
    }
    /// Whether the sound a script's variable names is still heard.
    pub fn se_busy(&self, tag: i32) -> bool {
        self.voices.iter().any(|v| !v.looped && v.tag == tag)
    }

    // ---- a place's own sounds
    pub fn place_sound(&self, ch: usize) -> i32 {
        self.voices.iter().find(|v| v.tag == PLACE_TAG - ch as i32 && v.fade.then != Then::End).map_or(0, |v| v.id)
    }
    /// The same sound goes on; another makes room for it.
    pub fn play_place(&mut self, ch: usize, clip: Arc<Clip>, id: i32, fade: f32) {
        if self.place_sound(ch) != id {
            self.stop_place(ch, MAKES_ROOM);
            self.play(clip, id, PLACE_TAG - ch as i32, true, How { fade, ..How::default() });
        }
    }
    pub fn stop_place(&mut self, ch: usize, secs: f32) {
        self.stop_se(PLACE_TAG - ch as i32, secs);
    }
    pub fn hold_place(&mut self, ch: usize, held: bool, secs: f32) {
        let r = self.rate;
        let then = if held { Then::Hold } else { Then::Go };
        self.voices.iter_mut().filter(|v| v.tag == PLACE_TAG - ch as i32).for_each(|v| v.fade.to(then, secs, r));
    }
    pub fn pitch_place(&mut self, ch: usize, pitch: f32, secs: f32) {
        let r = self.rate;
        self.voices.iter_mut().filter(|v| v.tag == PLACE_TAG - ch as i32).for_each(|v| v.pitch.go(pitch.max(0.05), secs, r));
    }

    // ---- tunes
    /// The tune in a channel, 0 if none (or it is fading out).
    pub fn tune(&self, ch: usize) -> i32 {
        self.tunes[ch].as_ref().filter(|t| t.fade.then != Then::End).map_or(0, |t| t.id)
    }
    /// Puts a tune into a channel; what is there makes room for it.
    pub fn start_tune(&mut self, ch: usize, src: Option<(Box<dyn Source>, f32)>, id: i32, fade: f32, seek: f32) {
        let r = self.rate;
        if let Some(mut t) = self.tunes[ch].take() {
            if !t.done && !t.fade.held() {
                // (one told to go goes as it was told)
                if t.fade.then != Then::End {
                    t.fade.to(Then::End, MAKES_ROOM, r);
                }
                self.going.push(t);
                // (nothing clears them where no sound is put out)
                if self.going.len() > 8 {
                    self.going.remove(0);
                }
            }
        }
        // (without a file its place is still taken, so it isn't sought each frame)
        let done = src.is_none();
        let (mut src, own) = src.unwrap_or((Box::new(Nothing), 0.0));
        if seek > 0.0 {
            src.seek(seek);
        }
        self.tunes[ch] =
            Some(Track { src, id, own, fade: Fade::begin(fade, r), pitch: Slide::at(1.0), acc: 0.0, last: (0.0, 0.0), played: (seek * r as f32) as u64, done });
    }
    pub fn stop_tune(&mut self, ch: usize, secs: f32) {
        let r = self.rate;
        if let Some(t) = &mut self.tunes[ch] {
            // (held, it is gone at once)
            t.fade.to(Then::End, secs, r);
        }
    }
    pub fn hold_tune(&mut self, ch: usize, secs: f32) {
        let r = self.rate;
        if let Some(t) = &mut self.tunes[ch] {
            t.fade.to(Then::Hold, secs, r);
        }
    }
    /// Lets a held tune go on; whether there is one.
    pub fn tune_goes_on(&mut self, ch: usize, secs: f32) -> bool {
        let r = self.rate;
        if let Some(t) = &mut self.tunes[ch] {
            t.fade.to(Then::Go, secs, r);
        }
        self.tune(ch) != 0
    }
    pub fn pitch_tune(&mut self, ch: usize, pitch: f32, secs: f32) {
        let r = self.rate;
        if let Some(t) = &mut self.tunes[ch] {
            t.pitch.go(pitch, secs, r);
        }
    }
    /// Whether nothing is heard from the channel any more.
    pub fn tune_done(&self, ch: usize) -> bool {
        self.tunes[ch].as_ref().is_none_or(|t| t.done)
    }
    pub fn tune_held(&self, ch: usize) -> bool {
        self.tunes[ch].as_ref().is_some_and(|t| t.fade.then == Then::Hold)
    }
    /// How long the tune is, if it ends.
    pub fn tune_secs(&self, ch: usize) -> Option<f32> {
        self.tunes[ch].as_ref().and_then(|t| t.src.secs())
    }
    /// Seconds of the tune gone by.
    pub fn played(&self, ch: usize) -> f32 {
        self.tunes[ch].as_ref().map_or(0.0, |t| t.played as f32 / self.rate.max(1) as f32)
    }

    // ---- all of it
    /// A fight begins: the place's tune and sounds are held.
    pub fn hold_all(&mut self, tune: bool, secs: f32) {
        if tune {
            self.hold_tune(PLACE, secs);
        }
        for ch in [PLACE, OTHER] {
            self.hold_place(ch, true, secs);
        }
    }
    pub fn all_go_on(&mut self, secs: f32) {
        self.tune_goes_on(PLACE, secs);
        for ch in [PLACE, OTHER] {
            self.hold_place(ch, false, secs);
        }
    }
    /// Ends every tune and place's sound for good.
    pub fn leave(&mut self, secs: f32) {
        for ch in [PLACE, OTHER] {
            self.stop_tune(ch, secs);
            self.stop_place(ch, secs);
        }
        self.told = [Slide::at(1.0); 2];
    }
    /// A script's own loudness on top of the player's.
    pub fn tell_volume(&mut self, sounds: bool, v: f32, secs: f32) {
        let r = self.rate;
        self.told[sounds as usize].go(v.clamp(0.0, 1.0), secs, r);
    }

    pub fn mix(&mut self, out: &mut [i16]) {
        for f in out.chunks_exact_mut(2) {
            let (mut l, mut r) = (0.0, 0.0);
            let g = self.vol_bgm * self.told[0].step();
            for t in self.tunes.iter_mut().flatten().chain(&mut self.going) {
                let x = t.next();
                l += x.0 * g;
                r += x.1 * g;
            }
            let g = self.vol_se * self.told[1].step();
            let mut far = 0.0;
            for v in &mut self.voices {
                if let Some(x) = v.next() {
                    l += x.0 * g;
                    r += x.1 * g;
                    if v.clip.echo && self.echoes {
                        far += x.0 * g;
                    }
                }
            }
            let back = self.echo.next(far);
            f[0] = (l + back).clamp(-32768.0, 32767.0) as i16;
            f[1] = (r + back).clamp(-32768.0, 32767.0) as i16;
        }
        self.voices.retain(|v| !v.done && !v.fade.over());
        self.going.retain(|t| !t.done && !t.fade.over());
        for t in &mut self.tunes {
            if t.as_ref().is_some_and(|t| t.fade.over()) {
                *t = None;
            }
        }
    }
}

struct Nothing;
impl Source for Nothing {
    fn next(&mut self) -> Option<(f32, f32)> {
        None
    }
}

// ---- the player's own files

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

struct Raw {
    f: BufReader<File>,
    ch: usize,
    at: u64,
    end: u64,
    pos: u64,
    lp: u64,
    step: f32,
    t: f32,
    cur: (f32, f32),
    looped: bool,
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

struct Ogg {
    r: lewton::inside_ogg::OggStreamReader<BufReader<File>>,
    ch: usize,
    buf: Vec<i16>,
    i: f32,
    step: f32,
    looped: bool,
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
    let dec = crate::hca::Decoder::new(&d).ok()?;
    let (mut ls, mut le, mut own) = (0u64, 0u64, FULL);
    if let Ok(t) = std::fs::read_to_string(data.join("bgm/loops.csv")) {
        for r in crate::extract::csv(&t) {
            if r.get("track").is_some_and(|v| same(v)) {
                ls = r.get("loop_start").and_then(|v| v.parse().ok()).unwrap_or(0);
                le = r.get("loop_end").and_then(|v| v.parse().ok()).unwrap_or(0);
                own = r.get("loudness").and_then(|v| v.parse().ok()).unwrap_or(FULL);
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
/// How loud a tune plays whose bank says nothing (the player's own files,
/// the tunes written for this project): as the games' usual ones (estimated).
pub const FULL: f32 = 0.5;

struct HcaMusic {
    d: Vec<u8>,
    dec: crate::hca::Decoder,
    buf: Vec<f32>,
    /// the frame before it
    old: Vec<f32>,
    /// which frame is in `buf`
    have: usize,
    /// read position, in source samples from the start of the stream
    pos: f64,
    start: u64,
    lp: u64,
    end: u64,
    step: f64,
    looped: bool,
}
impl HcaMusic {
    fn sample(&mut self, at: u64) -> Option<(f32, f32)> {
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

struct Part {
    notes: Vec<(u32, u32, f32)>,
    i: usize,
    ph: f32,
    kind: u8,
}
struct Synth {
    parts: Vec<Part>,
    t: u32,
    len: u32,
    looped: bool,
    rate: f32,
    noise: u32,
}

fn parse(s: &str, tempo: f32, rate: f32) -> (Vec<(u32, u32, f32)>, u32) {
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

type Tune = (&'static str, f32, [&'static str; 4]);
#[rustfmt::skip]
const TUNES: [Tune; 15] = [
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
    map: HashMap<i32, Option<Arc<Clip>>>,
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

#[cfg(test)]
mod tests {
    /// Needs `gamedata/` from a real copy; skipped otherwise.
    #[test]
    fn extracted_music_decodes_and_loops() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gamedata");
        let Ok(dir) = std::fs::read_dir(data.join("bgm")) else { return };
        let mut n = 0;
        for e in dir.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "hca") {
                continue;
            }
            let d = std::fs::read(&p).unwrap();
            let pcm = crate::hca::decode(&d).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            let peak = pcm.s.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak < 1.5, "{}: peak {peak}", p.display());
            if let Ok(out) = std::env::var("BGM_DUMP") {
                if p.file_stem().unwrap() == "03" {
                    std::fs::write(out, crate::extract::wav_bytes(&pcm)).unwrap();
                }
            }
            let track = p.file_stem().unwrap().to_string_lossy().to_string();
            let mut s = super::game_track(&data, &track, 48000, true).unwrap().0;
            let secs = pcm.s.len() / pcm.ch / pcm.rate as usize + 5;
            for _ in 0..secs * 48000 {
                s.next().expect("looped music ended");
            }
            n += 1;
        }
        eprintln!("{n} tracks ok");
    }
}

#[cfg(test)]
mod channels {
    use super::*;
    const RATE: u32 = 48000;

    /// A tune of one steady value, so loudness can be read off.
    struct Steady;
    impl Source for Steady {
        fn next(&mut self) -> Option<(f32, f32)> {
            Some((10000.0, 10000.0))
        }
    }
    fn clip(s: Vec<i16>, echo: bool) -> Arc<Clip> {
        Arc::new(Clip { s, ch: 1, rate: RATE, lp: None, vol: 1.0, echo })
    }
    /// The last pair of so many seconds.
    fn after(m: &mut Mixer, secs: f32) -> (i16, i16) {
        let mut out = vec![0; (secs * RATE as f32) as usize * 2];
        out.chunks_mut(960).for_each(|c| m.mix(c));
        (out[out.len() - 2], out[out.len() - 1])
    }

    /// (the mixer cuts off what is behind the point)
    fn near(a: i16, b: i16) -> bool {
        (a - b).abs() <= 1
    }

    #[test]
    fn a_fight_and_back() {
        let mut m = Mixer::new(RATE);
        m.vol_bgm = 1.0;
        m.start_tune(PLACE, Some((Box::new(Steady), 1.0)), 5, 0.0, 0.0);
        assert_eq!((after(&mut m, 0.1).0, m.tune(PLACE)), (10000, 5));
        m.hold_all(true, 0.2);
        assert_eq!(after(&mut m, 0.3).0, 0);
        let at = m.played(PLACE);
        m.start_tune(OTHER, Some((Box::new(Steady), 0.5)), 6, 0.0, 0.0);
        assert_eq!(after(&mut m, 1.0).0, 5000);
        assert_eq!(m.played(PLACE), at, "a held tune stands still");
        m.stop_tune(OTHER, 0.5);
        m.all_go_on(0.5);
        assert_eq!(after(&mut m, 0.6).0, 10000);
        assert_eq!((m.tune(PLACE), m.tune(OTHER)), (5, 0));
        // Another makes room for the first in half a second.
        m.start_tune(PLACE, Some((Box::new(Steady), 1.0)), 7, 0.0, 0.0);
        assert!((14900..15100).contains(&after(&mut m, 0.25).0));
        assert_eq!((after(&mut m, 0.3).0, m.tune(PLACE)), (10000, 7));
        // Ended while held, it is gone.
        m.hold_tune(PLACE, 0.0);
        after(&mut m, 0.1);
        m.stop_tune(PLACE, 1.0);
        assert!(!m.tune_goes_on(PLACE, 0.0));
        assert_eq!(after(&mut m, 0.1).0, 0);
    }

    #[test]
    fn sides_and_echo() {
        let mut m = Mixer::new(RATE);
        m.vol_se = 1.0;
        let one = |m: &mut Mixer, side: f32| {
            m.play(clip(vec![10000; 4800], false), 1, NO_TAG, false, How { side, ..How::default() });
            let x = after(m, 0.05);
            after(m, 0.1);
            x
        };
        let (l, r) = one(&mut m, 0.0);
        assert!(near(l, 7071) && near(r, 7071));
        // (measured in the original at the far left: 0.974 and 0.228)
        let (l, r) = one(&mut m, -0.5);
        assert!((l as f32 / 10000.0 - 0.974).abs() < 0.003 && (r as f32 / 10000.0 - 0.228).abs() < 0.003, "{l} {r}");
        // The cave's echo: after 237.7 ms at 0.353, then at 0.387 of that.
        m.echoes = true;
        m.play(clip(vec![10000; 480], true), 1, NO_TAG, false, How::default());
        assert!(near(after(&mut m, 0.005).0, 7071));
        assert_eq!(after(&mut m, 0.1).0, 0);
        let first = after(&mut m, 0.1377).0;
        assert!((first - 2496).abs() < 5, "{first}");
        let again = after(&mut m, 0.2377).0;
        assert!((again - 966).abs() < 5, "{again}");
        m.play(clip(vec![10000; 480], false), 1, NO_TAG, false, How::default());
        after(&mut m, 5.0);
        assert_eq!(after(&mut m, 0.1), (0, 0));
    }

    #[test]
    fn places_and_variables() {
        let mut m = Mixer::new(RATE);
        m.vol_se = 1.0;
        let wind = clip(vec![1000; 48000], false);
        m.play_place(PLACE, wind.clone(), 946, 0.0);
        m.play_place(PLACE, wind.clone(), 946, 0.0);
        assert!(near(after(&mut m, 3.0).0, 707), "the same goes on, once");
        m.play_place(OTHER, wind.clone(), 951, 0.0);
        assert!(near(after(&mut m, 0.1).0, 1414));
        m.stop_place(PLACE, 0.0);
        assert!(near(after(&mut m, 0.1).0, 707));
        assert_eq!((m.place_sound(PLACE), m.place_sound(OTHER)), (0, 951));
        m.stop_place(OTHER, 0.0);
        after(&mut m, 0.1);
        // A variable names the last sound it was given.
        m.play(wind.clone(), 1, 0, false, How::default());
        m.play(wind, 2, 0, false, How::default());
        assert!(m.se_busy(0) && !m.se_busy(1));
        m.stop_se(0, 0.0);
        assert!(near(after(&mut m, 0.1).0, 707));
        assert!(!m.se_busy(0));
    }
}
