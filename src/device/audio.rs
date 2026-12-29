//! Mixes sound effects and music. Music comes from the player's own `music` folder
//! when a matching file is there, then from the game's music pulled out by the
//! extractor, otherwise from the small tunes written for this project.
pub use super::tunes::*;
use std::collections::HashMap;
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
        let p = crate::base::games::resolve(p);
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
        let m = crate::import::csv(&t)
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

pub(super) fn wav_info(b: &[u8]) -> Option<(usize, u32, usize, usize)> {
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
            let pcm = crate::import::hca::decode(&d).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            let peak = pcm.s.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak < 1.5, "{}: peak {peak}", p.display());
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
