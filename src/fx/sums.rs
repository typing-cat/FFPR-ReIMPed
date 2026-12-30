//! Vectors, turns and dice of the effects.

pub(super) type V3 = [f32; 3];
pub(super) type Q = [f32; 4];

// ---- small sums ------------------------------------------------------------
pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub(super) fn each(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
pub(super) fn size_of(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
pub(super) fn unit(a: V3) -> V3 {
    let l = size_of(a);
    if l > 1e-9 {
        mul(a, 1.0 / l)
    } else {
        [0.0, 0.0, 1.0]
    }
}
pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(super) fn turn(q: Q, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = mul(cross(u, v), 2.0);
    add(add(v, mul(t, q[3])), cross(u, t))
}
/// A turn and a stretch in one: where the three axes come to lie. A turned
/// child of something stretched unevenly is skewed, which a turn and a scale
/// of its own can't tell.
pub(super) type M3 = [V3; 3];
pub(super) const STILL: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
pub(super) fn through(m: &M3, v: V3) -> V3 {
    add(add(mul(m[0], v[0]), mul(m[1], v[1])), mul(m[2], v[2]))
}
/// The axes of a child turned by `q` and stretched by `scale`.
pub(super) fn within(m: &M3, q: Q, scale: V3) -> M3 {
    [0, 1, 2].map(|k| {
        let mut a = [0.0; 3];
        a[k] = scale[k];
        through(m, turn(q, a))
    })
}
pub(super) fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
pub(super) fn back(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
pub(super) fn axis(a: V3, r: f32) -> Q {
    let (s, c) = (r * 0.5).sin_cos();
    [a[0] * s, a[1] * s, a[2] * s, c]
}
/// Turned about z, then x, then y (radians).
pub(super) fn euler(r: V3) -> Q {
    qmul(axis([0.0, 1.0, 0.0], r[1]), qmul(axis([1.0, 0.0, 0.0], r[0]), axis([0.0, 0.0, 1.0], r[2])))
}
/// The turn that points the z axis along `d`.
pub(super) fn facing(d: V3) -> Q {
    let d = unit(d);
    let c = d[2];
    if c < -0.9999 {
        return [0.0, 1.0, 0.0, 0.0];
    }
    let a = cross([0.0, 0.0, 1.0], d);
    let w = 1.0 + c;
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2] + w * w).sqrt();
    [a[0] / l, a[1] / l, a[2] / l, w / l]
}

#[derive(Clone)]
pub(super) struct Dice(pub(super) u32);
impl Dice {
    pub(super) fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub(super) fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}
/// A steady random number for one dot and one purpose.
pub(super) fn of(seed: u32, what: u32) -> f32 {
    let mut h = (seed ^ what.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h >> 8) as f32 / 16_777_216.0
}

// ---- curves and colours ------------------------------------------------------
pub(super) type Keys = Vec<[f32; 4]>;
