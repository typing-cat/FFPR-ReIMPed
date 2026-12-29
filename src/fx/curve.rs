//! Values that change with time: numbers, colours, and how the effect files write them.
use super::*;

#[derive(Clone, Debug)]
pub(super) enum Curve {
    One(f32),
    Between(f32, f32),
    Line(f32, Keys),
    Lines(f32, Keys, f32, Keys),
}
pub(super) fn on_keys(k: &Keys, t: f32) -> f32 {
    let Some(first) = k.first() else { return 1.0 };
    if t <= first[0] {
        return first[1];
    }
    for w in k.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if t < b[0] {
            if a[3].abs() > 1e8 || b[2].abs() > 1e8 {
                return a[1];
            }
            let d = b[0] - a[0];
            let s = (t - a[0]) / d;
            let (s2, s3) = (s * s, s * s * s);
            return (2.0 * s3 - 3.0 * s2 + 1.0) * a[1] + (s3 - 2.0 * s2 + s) * a[3] * d + (3.0 * s2 - 2.0 * s3) * b[1] + (s3 - s2) * b[2] * d;
        }
    }
    k[k.len() - 1][1]
}
impl Curve {
    pub(super) fn at(&self, t: f32, r: f32) -> f32 {
        match self {
            Curve::One(v) => *v,
            Curve::Between(a, b) => a + (b - a) * r,
            Curve::Line(s, k) => s * on_keys(k, t),
            Curve::Lines(s, k, s2, m) => {
                let (a, b) = (s2 * on_keys(m, t), s * on_keys(k, t));
                a + (b - a) * r
            }
        }
    }
    pub(super) fn is(&self, v: f32) -> bool {
        matches!(self, Curve::One(x) if *x == v)
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Shades {
    pub(super) c: Vec<[f32; 4]>,
    pub(super) a: Vec<[f32; 2]>,
    pub(super) step: bool,
}
impl Shades {
    pub(super) fn at(&self, t: f32) -> [f32; 4] {
        let mix = |i: usize, n: usize, time: &dyn Fn(usize) -> f32| -> (usize, usize, f32) {
            // i: first key at or after t
            if i == 0 {
                return (0, 0, 0.0);
            }
            if i >= n {
                return (n - 1, n - 1, 0.0);
            }
            if self.step {
                return (i, i, 0.0);
            }
            let (a, b) = (time(i - 1), time(i));
            (i - 1, i, if b > a { (t - a) / (b - a) } else { 0.0 })
        };
        let mut o = [1.0; 4];
        if !self.c.is_empty() {
            let i = self.c.iter().position(|k| k[0] >= t).unwrap_or(self.c.len());
            let (a, b, f) = mix(i, self.c.len(), &|i| self.c[i][0]);
            for (k, o) in o.iter_mut().enumerate().take(3) {
                *o = self.c[a][k + 1] + (self.c[b][k + 1] - self.c[a][k + 1]) * f;
            }
        }
        if !self.a.is_empty() {
            let i = self.a.iter().position(|k| k[0] >= t).unwrap_or(self.a.len());
            let (a, b, f) = mix(i, self.a.len(), &|i| self.a[i][0]);
            o[3] = self.a[a][1] + (self.a[b][1] - self.a[a][1]) * f;
        }
        o
    }
}
#[derive(Clone, Debug)]
pub(super) enum Colour {
    One([f32; 4]),
    Between([f32; 4], [f32; 4]),
    Run(Shades),
    Runs(Shades, Shades),
    Any(Shades),
}
pub(super) fn blend4(a: [f32; 4], b: [f32; 4], f: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
}
pub(super) fn times4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| a[i] * b[i])
}
impl Colour {
    pub(super) fn at(&self, t: f32, r: f32) -> [f32; 4] {
        match self {
            Colour::One(c) => *c,
            Colour::Between(a, b) => blend4(*a, *b, r),
            Colour::Run(g) => g.at(t),
            Colour::Runs(g, h) => blend4(h.at(t), g.at(t), r),
            Colour::Any(g) => g.at(r),
        }
    }
}

// ---- reading -----------------------------------------------------------------
pub(super) fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}
pub(super) fn n(v: &Value) -> i32 {
    v.as_i64().unwrap_or(0) as i32
}
pub(super) fn v3(v: &Value) -> V3 {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}
pub(super) fn v4(v: &Value) -> [f32; 4] {
    [f(&v[0]), f(&v[1]), f(&v[2]), f(&v[3])]
}
pub(super) fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}
pub(super) fn keys(v: &Value) -> Keys {
    list(v).iter().map(v4).collect()
}
pub(super) fn curve(v: &Value) -> Curve {
    if let Some(r) = v.get("r") {
        Curve::Between(f(&r[0]), f(&r[1]))
    } else if v.get("m").is_some() {
        Curve::Lines(f(&v["s"]), keys(&v["k"]), f(&v["s2"]), keys(&v["m"]))
    } else if v.get("k").is_some() {
        Curve::Line(f(&v["s"]), keys(&v["k"]))
    } else {
        Curve::One(f(v))
    }
}
pub(super) fn curves(v: &Value) -> Vec<Curve> {
    list(v).iter().map(curve).collect()
}
pub(super) fn shades(v: &Value) -> Shades {
    Shades { c: list(&v["c"]).iter().map(v4).collect(), a: list(&v["a"]).iter().map(|k| [f(&k[0]), f(&k[1])]).collect(), step: n(&v["step"]) == 1 }
}
pub(super) fn colour(v: &Value) -> Colour {
    if v.is_array() {
        Colour::One(v4(v))
    } else if let Some(h) = v.get("g2") {
        Colour::Runs(shades(&v["g"]), shades(h))
    } else if let Some(g) = v.get("g") {
        Colour::Run(shades(g))
    } else if let Some(g) = v.get("any") {
        Colour::Any(shades(g))
    } else if let Some(c) = v.get("c") {
        Colour::Between(v4(&c[0]), v4(&c[1]))
    } else {
        Colour::One([1.0; 4])
    }
}
