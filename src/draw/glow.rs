//! Tiles whose colours take turns: surf along the coasts and lava in FFVI,
//! the water of some places in FFV and FFVI.  A dot that is wholly clear but still has a colour is a key:
//! it picks a row of the picture `TILES_pal_anim.png`, and time the column.
//! Read from `MapOpaqueTileShader`, `MapTransparentTileShader` and
//! `MapWaterOpaqueTileShader`.
use crate::draw::gfx::Img;
use std::collections::HashMap;
use std::path::Path;

/// Columns of the picture, and rows of it for each key.
const LONG: usize = 128;
const TALL: usize = 8;

pub struct Glow {
    /// The colours of each key, by time.
    rows: Vec<[u32; LONG]>,
    /// Times a second the colours of each layer run through (`pal_anim_speed`).
    pub speed: [f32; 4],
    /// The tiles with keys: where in the tile, and which key.
    tiles: HashMap<u16, Vec<(u8, u8, u8)>>,
}

/// Which row a clear dot asks for, 1 to 15; 0 for none.  Each colour counts as
/// dark, middling (a third to two thirds) or bright; bright ones go first.
fn key(p: u32) -> u8 {
    let bits = |f: &dyn Fn(u32) -> bool| [16, 8, 0].iter().fold(0, |b, k| b << 1 | u8::from(f(p >> k & 255)));
    let (bright, middling) = (bits(&|c| c > 170), bits(&|c| (85..=170).contains(&c)));
    if bright > 0 {
        (8 + bright + middling).min(15)
    } else {
        middling
    }
}

impl Glow {
    /// `sheet` is the tile sheet the right way up; its file's name leads to
    /// the colours.
    pub fn load(file: &Path, sheet: &Img) -> Option<Glow> {
        let pic = Img::load(&file.with_file_name(format!("{}_pal_anim.png", file.file_stem()?.to_str()?)))?;
        if pic.w as usize != LONG || (pic.h as usize) < 16 * TALL {
            return None;
        }
        let rows = (0..16).map(|k| std::array::from_fn(|x| pic.px[(k * TALL + TALL / 2) * LONG + x])).collect();
        let mut tiles: HashMap<u16, Vec<(u8, u8, u8)>> = HashMap::new();
        for (i, &p) in sheet.px.iter().enumerate() {
            if p >> 24 == 0 && key(p) > 0 {
                let (x, y) = (i as i32 % sheet.w, i as i32 / sheet.w);
                tiles.entry((y / 16 * (sheet.w / 16) + x / 16) as u16).or_default().push((x as u8 & 15, y as u8 & 15, key(p)));
            }
        }
        // A layer without a speed of its own runs once a second.
        Some(Glow { rows, speed: [1.0; 4], tiles })
    }
    pub fn has(&self, tile: u16) -> bool {
        self.tiles.contains_key(&tile)
    }
    fn column(&self, layer: usize, ms: u32) -> usize {
        ((ms as f64 / 1000.0 * self.speed[layer] as f64).fract() * LONG as f64) as usize % LONG
    }
    /// The colour of one clear dot of a layer.
    pub fn dot(&self, p: u32, layer: usize, ms: u32) -> u32 {
        self.now(layer, ms)(p)
    }
    /// The same for many dots of one picture; dots that aren't clear stay.
    pub fn now(&self, layer: usize, ms: u32) -> impl Fn(u32) -> u32 + Sync + '_ {
        let at = self.column(layer, ms);
        move |p| match key(p) {
            _ if p >> 24 > 0 => p,
            0 => 0,
            k => self.rows[k as usize][at],
        }
    }
    /// Lays a tile's changing dots over what is drawn.
    pub fn draw(&self, dst: &mut Img, tile: u16, dx: i32, dy: i32, layer: usize, ms: u32) {
        let Some(dots) = self.tiles.get(&tile) else { return };
        let at = self.column(layer, ms);
        for &(x, y, k) in dots {
            let (x, y) = (dx + x as i32, dy + y as i32);
            if (0..dst.w).contains(&x) && (0..dst.h).contains(&y) {
                let d = &mut dst.px[(y * dst.w + x) as usize];
                *d = lay(self.rows[k as usize][at], *d);
            }
        }
    }
}
/// A colour laid over another by how solid it is.
pub fn lay(c: u32, under: u32) -> u32 {
    match c >> 24 {
        0 => under,
        255 => c,
        a => crate::draw::gfx::blend(under, c, a + (a >> 7)),
    }
}

#[cfg(test)]
mod tests {
    use super::key;
    /// The keys the sheets use, in the order of the picture's rows.
    #[test]
    fn keys() {
        let sheet = [0, 0x80, 0x8000, 0x8080, 0x800000, 0x800080, 0x808000, 0x808080];
        assert!(sheet.iter().enumerate().all(|(i, &c)| key(c) as usize == i));
        let bright = [0xff, 0xff00, 0xffff, 0xff0000, 0xff00ff, 0xffff00, 0xffffff];
        assert!(bright.iter().enumerate().all(|(i, &c)| key(c) as usize == i + 9));
    }
}
