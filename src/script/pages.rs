//! Captions over a scene, staff cards and the staff roll.
use super::*;

impl Game {
    /// A centred line over the scene that fades in and out by itself.
    pub fn caption(&mut self, text: &str) {
        self.caption_for(text, 2.6);
    }
    /// The same, left up for `show` seconds in all.
    pub fn caption_for(&mut self, text: &str, show: f32) {
        let lines = crate::draw::gfx::wrap(text, 560);
        let mut t = 0.0f32;
        while t < show {
            self.field_frame();
            let a = (t / 0.4).min((show - t) / 0.4).clamp(0.0, 1.0);
            // Bare text in the middle of the picture; it fades by being mixed in.
            let y0 = 234 - lines.len() as i32 * 13;
            let ink = ((a * 255.0) as u32) << 24;
            if a > 0.0 {
                for (n, l) in lines.iter().enumerate() {
                    let (x, y) = (320 - crate::draw::gfx::text_w(l) / 2, y0 + n as i32 * 26);
                    for (dx, dy) in [(-1, 0), (0, -1), (1, 1), (2, 2)] {
                        self.hi.text_on(x + dx, y + dy, l, ink | 0x181820, 2, 0x01000000);
                    }
                    self.hi.text_on(x, y, l, ink | 0xffffff, 2, 0x01000000);
                }
            }
            self.end_frame();
            t += self.dt;
            if self.hit(crate::device::platform::OK) && t > 0.4 {
                t = t.max(show - 0.4);
            }
        }
    }
    pub(super) fn story_page(&mut self, keys: &[&str]) {
        for k in keys {
            if self.d.has_msg(k) {
                let t = self.d.msg(k).replace("<P>", "\n");
                self.caption(&t);
            }
        }
    }
    pub(super) fn prologue(&mut self) {
        // The chapter card after the bridge: the game's name over the valley.
        let logo = crate::draw::gfx::Img::load(&self.dirs.data.join("ui").join("titlelogoimage_en.png")).map(|l| l.scaled(520, 520 * l.h / l.w));
        let mut t = 0.0;
        while t < 4.5 {
            self.field_frame();
            if let Some(l) = &logo {
                let a = ((t - 0.5f32) / 1.0).min(4.5 - t).clamp(0.0, 1.0);
                self.hi.part(l, (0, 0, l.w, l.h), 320 - l.w / 2, 200 - l.h / 2, crate::draw::gfx::Opt { alpha: (a * 256.0) as u32, ..crate::draw::gfx::O });
            }
            self.end_frame();
            t += self.dt;
        }
    }
    pub(super) fn look_out(&mut self) {
        let mut t = 0.0;
        while t < 12.0 && !self.hit(crate::device::platform::OK) {
            self.field_frame();
            self.end_frame();
            t += self.dt;
        }
    }
}

/// The opening's staff cards (`op_staff.txt`): each line a card, its text
/// with `<color="#rrggbb">` and `<b>` marks and `\n` between lines.
pub(super) fn read_staff(path: &std::path::Path) -> Vec<Vec<(String, u32)>> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    // The last card is empty: nothing shows while it would.
    text.lines().filter_map(|row| row.split_once('\t')).map(|(_, body)| staff_lines(body)).collect()
}

/// One staff entry's lines with their colours (<color="#rrggbb"> tags,
/// \n between lines; other tags such as <b> are dropped).
fn staff_lines(body: &str) -> Vec<(String, u32)> {
    let mut lines: Vec<(String, u32)> = vec![(String::new(), 0xffffffff)];
    let (mut colour, mut stack) = (0xffffffffu32, vec![]);
    let mut rest = body.trim_end();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("\\n") {
            lines.push((String::new(), colour));
            rest = r;
        } else if rest.starts_with('<') {
            let end = rest.find('>').unwrap_or(rest.len() - 1);
            let tag = &rest[1..end];
            if let Some(hex) = tag.strip_prefix("color=\"#").map(|h| h.trim_end_matches('"')) {
                stack.push(colour);
                colour = 0xff000000 | u32::from_str_radix(hex, 16).unwrap_or(0xffffff);
            } else if tag == "/color" {
                colour = stack.pop().unwrap_or(0xffffffff);
            }
            rest = &rest[end + 1..];
        } else {
            let ch = rest.chars().next().unwrap();
            let last = lines.last_mut().unwrap();
            if last.0.is_empty() {
                last.1 = colour;
            }
            last.0.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    lines.retain(|l| !l.0.trim().is_empty());
    lines
}

/// The ending's staff roll, as the game's pages list it (message/roll):
/// every page's names in order, blank lines where a page has STUFF_SIGN,
/// shared out over the `parts` pieces the ending plays one by one.  The
/// pages' columns and logos are left out; the names run in one column.
pub fn read_roll(dir: &std::path::Path, parts: usize) -> Vec<Vec<(String, u32)>> {
    let Ok(names) = std::fs::read_to_string(dir.join("stuff_ja.txt")) else { return vec![] };
    let names: std::collections::HashMap<&str, &str> = names.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut pages: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.as_bytes().first().is_some_and(u8::is_ascii_digit)))
                .collect()
        })
        .unwrap_or_default();
    pages.sort();
    let mut out = vec![vec![]; parts.max(1)];
    let n = pages.len().max(1);
    for (k, p) in pages.iter().enumerate() {
        let part = &mut out[k * parts.max(1) / n];
        let Ok(text) = std::fs::read_to_string(p) else { continue };
        let mut rest = text.as_str();
        while let Some(i) = rest.find("\"STUFF_") {
            let tail = &rest[i + 1..];
            let end = tail.find('"').unwrap_or(tail.len());
            let id = &tail[..end];
            match names.get(id) {
                Some(body) if id != "STUFF_SIGN" => part.extend(staff_lines(body)),
                _ => part.push((String::new(), 0)),
            }
            rest = &tail[end..];
        }
        part.extend([(String::new(), 0), (String::new(), 0)]);
    }
    out
}
