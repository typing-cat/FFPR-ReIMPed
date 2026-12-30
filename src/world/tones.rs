//! FFVI's worlds in colours near the SNES game's: the original's are far
//! brighter. The map's pictures are changed once, when the map is loaded.
//! The SNES colours were read off the owner's picture of that game.

/// A colour of the tile sheets and what it becomes, in order: grass 4acd4a,
/// 52a441, 6ae683 and a4ee8b, forests 393952 to acc552, deserts from bd8339
/// on, mountains the rest.
const TONES: [(u32, u32); 45] = [
    (0x393939, 0x33281a),
    (0x393952, 0x142a14),
    (0x414139, 0x1c2a16),
    (0x4a4141, 0x463928),
    (0x4a4a41, 0x1c3a12),
    (0x4a6a39, 0x29522a),
    (0x4acd4a, 0x3f7d41),
    (0x526a52, 0x2d4b23),
    (0x52a441, 0x3a703a),
    (0x5a4141, 0x4a3828),
    (0x5a9c5a, 0x3a5e30),
    (0x626252, 0x2c4822),
    (0x6a5a52, 0x554836),
    (0x6ae683, 0x4a874b),
    (0x83735a, 0x6d604e),
    (0x838352, 0x3a5530),
    (0x9cbd5a, 0x44613a),
    (0xa4946a, 0x81745a),
    (0xa4ee8b, 0x649464),
    (0xacc552, 0x516d48),
    (0xb4a47b, 0x908371),
    (0xb4c56a, 0x8f8a74),
    (0xbd8339, 0x9a7040),
    (0xc5a46a, 0xb0935c),
    (0xcda44a, 0xb89a4c),
    (0xd5d58b, 0xafaa94),
    (0xdecd4a, 0xcdb058),
    (0xe6b439, 0xc49c48),
    (0xe6e662, 0xd2bc60),
    (0xeed552, 0xd6b95c),
    (0xeedea4, 0xc8b67c),
    (0xeeee83, 0xe0ca73),
    (0xf6de4a, 0xd8bc5e),
    (0xf6e662, 0xdcc264),
    (0xf6e66a, 0xdcc264),
    (0xf6ee83, 0xe0ca73),
    (0xf6f69c, 0xe3cc75),
    (0xf6f6a4, 0xe3cc75),
    (0xfff673, 0xe2c96a),
    (0xfff694, 0xe3cc75),
    (0xfff6bd, 0xc8c2a8),
    (0xffff94, 0xe3cc75),
    (0xffffa4, 0xe6d07c),
    (0xffffac, 0xe8d484),
    (0xffffbd, 0xead890),
];
/// Whatever isn't in the table (the ruined world's ground, houses) is darkened
/// as the grass is, and loses some of its colour (`estimated`).
const REST: (f32, f32) = (0.68, 0.85);
/// The same for the sea: the blue one's red, green and blue become those of the
/// SNES game (3a2c73 on the mean, 294782 there); the red one only darkens
/// (`estimated`).
pub const SEAS: ([f32; 3], [f32; 3]) = ([0.70, 1.62, 1.13], [0.62; 3]);

pub fn toned(p: u32) -> u32 {
    // (a clear dot's colour names the light that glows there: `draw/glow.rs`)
    if p >> 24 == 0 {
        return p;
    }
    let rgb = p & 0xffffff;
    if let Ok(i) = TONES.binary_search_by_key(&rgb, |t| t.0) {
        return p & 0xff000000 | TONES[i].1;
    }
    let c = [16, 8, 0].map(|k| (rgb >> k & 255) as f32);
    let grey = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    c.iter().fold(p >> 24, |all, v| all << 8 | ((grey + (v - grey) * REST.1) * REST.0) as u32)
}

#[cfg(test)]
mod tests {
    #[test]
    fn in_order_and_darker() {
        assert_eq!(super::toned(0xff4acd4a), 0xff3f7d41);
        assert_eq!(super::toned(0x008080), 0x008080);
        assert!(super::toned(0xffffffff) < 0xffb0b0b0);
    }
}
