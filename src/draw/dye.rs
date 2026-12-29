//! What a figure's picture is dyed with while something happens to it: tints, runs of
//! colour, outlines.

/// How someone or the backdrop is coloured by the effect, in the order given.
#[derive(Clone, Copy, PartialEq)]
pub struct Dye {
    /// Towards a run from one colour to another, picked by how bright a dot is:
    /// both colours, how far along the run it starts, and how strongly.
    pub run: ([f32; 3], [f32; 3], f32, f32),
    pub invert: f32,
    pub mul: [f32; 4],
    pub add: [f32; 3],
    /// A colour for the dark outline, and whether only that is left.
    pub rim: [f32; 4],
    pub hollow: bool,
}
pub const PLAIN: Dye = Dye { run: ([0.0; 3], [0.0; 3], 0.0, 0.0), invert: 0.0, mul: [1.0; 4], add: [0.0; 3], rim: [0.0; 4], hollow: false };
/// A foe about to act flashes like a photo negative without colour.
pub const ACTING: Dye = Dye { run: ([1.0; 3], [0.0; 3], 0.0, 1.0), ..PLAIN };

/// Colours every dot of a picture that isn't clear.
pub fn dye(px: &mut [u32], k: &Dye) {
    if *k == PLAIN {
        return;
    }
    // After the first step each colour only depends on its own value.
    let t: [[u32; 256]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|v| {
            let c = (v as f32 / 255.0 - k.invert).abs() * k.mul[i] + k.add[i];
            (c.clamp(0.0, 1.0) * 255.0) as u32
        })
    });
    let run: Option<Vec<[f32; 3]>> = (k.run.3 > 0.0).then(|| {
        (0..256)
            .map(|v| {
                let f = (v as f32 / 255.0 + k.run.2).rem_euclid(1.0);
                std::array::from_fn(|i| (k.run.0[i] + (k.run.1[i] - k.run.0[i]) * f) * 255.0)
            })
            .collect()
    });
    let alpha = (k.mul[3].clamp(0.0, 1.0) * 256.0) as u32;
    let rim = [0, 1, 2].map(|i| (k.rim[i].clamp(0.0, 1.0) * 255.0) as u32);
    let rim_by = (k.rim[3].clamp(0.0, 1.0) * 255.0) as u32;
    for p in px {
        let c = *p;
        let a = c >> 24;
        if a == 0 {
            continue;
        }
        let mut q = [c >> 16 & 255, c >> 8 & 255, c & 255];
        // the original draws every outline in this one dark grey
        if q.iter().all(|v| v.abs_diff(24) < 3) {
            if rim_by > 0 {
                q = [0, 1, 2].map(|i| (q[i] * (255 - rim_by) + rim[i] * rim_by) / 255);
            }
        } else if k.hollow {
            *p = 0;
            continue;
        }
        if let Some(r) = &run {
            let to = r[((q[0] * 56 + q[1] * 181 + q[2] * 18) >> 8).min(255) as usize];
            q = [0, 1, 2].map(|i| (q[i] as f32 + (to[i] - q[i] as f32) * k.run.3).clamp(0.0, 255.0) as u32);
        }
        *p = ((a * alpha) >> 8) << 24 | t[0][q[0] as usize] << 16 | t[1][q[1] as usize] << 8 | t[2][q[2] as usize];
    }
}
