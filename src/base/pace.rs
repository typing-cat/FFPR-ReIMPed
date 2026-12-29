//! How long the pictures take to work out, for finding what is too slow for a
//! handheld (`FFPR_PACE=1`, `tools/runall.py … --pace`, and `--speed`).
use crate::base::switches;
use std::cell::RefCell;

/// So many pictures together are judged: one slow picture isn't seen, half a
/// second of them is.
const SPAN: usize = 30;

#[derive(Default)]
struct Pace {
    last: [f32; SPAN],
    n: usize,
    sum: f64,
    worst: f32,
    top: f32,
    /// The effect begun last, now, at the slowest half second and picture.
    now: String,
    at: [String; 2],
    /// When the picture before was done, and the times from one to the next.
    done: Option<std::time::Instant>,
    gaps: Vec<f32>,
}
thread_local! {
    static PACE: RefCell<Option<Pace>> = RefCell::new(switches::get().pace.then(Pace::default));
}
/// Counts from here on, or from the start again.
pub fn begin() {
    PACE.set(Some(Pace::default()));
}
/// This effect begins.
pub fn effect(name: &str) {
    PACE.with_borrow_mut(|p| {
        if let Some(p) = p {
            p.now = name.replace(' ', "_");
        }
    });
}
/// One picture was worked out in so many milliseconds.
pub fn picture(ms: f32) {
    PACE.with_borrow_mut(|p| {
        let Some(p) = p else { return };
        let now = std::time::Instant::now();
        if let Some(t) = p.done.replace(now) {
            p.gaps.push((now - t).as_secs_f32() * 1000.0);
        }
        p.last[p.n % SPAN] = ms;
        p.n += 1;
        p.sum += ms as f64;
        if ms > p.top {
            (p.top, p.at[1]) = (ms, p.now.clone());
        }
        if p.n >= SPAN {
            let mean = p.last.iter().sum::<f32>() / SPAN as f32;
            if mean > p.worst {
                (p.worst, p.at[0]) = (mean, p.now.clone());
            }
        }
    });
}
/// The slowest half second, the average and the slowest picture since the last
/// time this was asked, in milliseconds.
pub fn told() -> Option<String> {
    PACE.with_borrow_mut(|p| {
        let p = std::mem::take(p.as_mut()?);
        (p.n >= SPAN).then(|| format!("pace {:.2} {:.2} {:.2} {} {}", p.worst, p.sum / p.n as f64, p.top, p.at[0], p.at[1]))
    })
}
/// The same for a table (`testing/speed.rs`): work on average, in the slowest half
/// second and in one picture; pictures a second in the slowest half second; how
/// many of a hundred pictures came late.
pub fn row(name: &str) -> Option<String> {
    PACE.with_borrow_mut(|p| {
        let p = p.take()?;
        let slow = p.gaps.windows(SPAN).map(|w| w.iter().sum::<f32>()).fold(0.0, f32::max) / SPAN as f32;
        let late = p.gaps.iter().filter(|g| **g > 20.0).count() * 100 / p.gaps.len().max(1);
        Some(format!("{name:16} {:9.1} {:9.1} {:9.1} {:12.1} {late:5}%", p.sum / p.n.max(1) as f64, p.worst, p.top, 1000.0 / slow.max(0.01)))
    })
}
