//! Which button and which key does what (`KeyConfigSetting`). The pages that
//! change it are in `screens/buttons.rs`.
use crate::device::platform as pad;
use serde::{Deserialize, Serialize};

/// What a button or key stands for; the first four are the pad's face
/// buttons, in SDL's A, B, X and Y order by default.
pub const DEEDS: [(u32, u32); 16] = [
    (pad::OK, 40),
    (pad::BACK, 42),
    (pad::AUTO | pad::MAP, 20),
    (pad::MENU, 43),
    (pad::UP, 26),
    (pad::DOWN, 22),
    (pad::LEFT, 4),
    (pad::RIGHT, 7),
    (pad::PGUP, 31),
    (pad::PGDN, 32),
    (pad::PGUP, 29),
    (pad::PGDN | pad::PAUSE, 27),
    (pad::MINI | pad::HALT, 44),
    (pad::WALKRUN, 58),
    (pad::FIGHTS, 60),
    (pad::PAGE, 61),
];

/// Keys that always work, unless they were given another task: the arrows,
/// Shift, Escape, the pad's Enter, Page Up and Page Down, Android's Back.
const ALSO: [(u32, u32); 11] = [
    (82, pad::UP),
    (81, pad::DOWN),
    (80, pad::LEFT),
    (79, pad::RIGHT),
    (88, pad::OK),
    (225, pad::BACK),
    (229, pad::BACK),
    (41, pad::BACK),
    (75, pad::PGUP),
    (78, pad::PGDN),
    (270, pad::BACK),
];

/// The buttons as the player set them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binds {
    /// The pad button (SDL's number, 0 to 3) for each of the first four deeds.
    pub pad: Vec<u32>,
    /// The key (SDL's scancode) for each deed.
    pub keys: Vec<u32>,
}

impl Default for Binds {
    fn default() -> Self {
        // Nintendo's face buttons: X opens the menu, Y the map.
        Binds { pad: vec![0, 1, 3, 2], keys: DEEDS.map(|d| d.1).to_vec() }
    }
}

impl Binds {
    /// What was read from a file, or the usual where that makes no sense.
    pub fn sound(&self) -> Binds {
        let once = |l: &[u32]| (1..l.len()).all(|i| !l[..i].contains(&l[i]));
        let usual = Binds::default();
        let pad = self.pad.len() == 4 && once(&self.pad) && self.pad.iter().all(|&b| b < 4);
        // A file from before a deed was added: it gets its usual key, or one
        // that is free.
        let mut own = self.keys.clone();
        while (15..DEEDS.len()).contains(&own.len()) {
            let Some(k) = std::iter::once(DEEDS[own.len()].1).chain(58..=67).find(|k| !own.contains(k)) else { break };
            own.push(k);
        }
        let keys = own.len() == DEEDS.len() && once(&own) && own.iter().all(|&k| name(k).is_some());
        Binds { pad: if pad { self.pad.clone() } else { usual.pad }, keys: if keys { own } else { usual.keys } }
    }
    pub fn key(&self, code: u32) -> Option<u32> {
        let set = self.keys.iter().position(|&k| k == code).map(|i| DEEDS[i].0);
        set.or_else(|| ALSO.iter().find(|a| a.0 == code).map(|a| a.1))
    }
    /// One of the pad's four lettered buttons.
    pub fn letter(&self, button: u32) -> u32 {
        self.pad.iter().position(|&b| b == button).map_or(0, |i| DEEDS[i].0)
    }
    /// The letter on the pad's button for a deed.
    pub fn letter_of(&self, deed: usize) -> &'static str {
        ["A", "B", "X", "Y"][self.pad[deed] as usize & 3]
    }
    pub fn key_of(&self, deed: usize) -> String {
        name(self.keys[deed]).unwrap_or_default()
    }
    /// Gives a deed another button; whatever had it takes the old one
    /// (`KeyConfigSetting.SwitchGamePadKeyAssign`, `SwitchKeyAssign`).
    pub fn give(list: &mut [u32], deed: usize, code: u32) {
        let old = std::mem::replace(&mut list[deed], code);
        if let Some(i) = (0..list.len()).find(|&i| i != deed && list[i] == code) {
            list[i] = old;
        }
    }
}

/// What stands on a key; `None` for those that can't be given a task.
pub fn name(code: u32) -> Option<String> {
    Some(match code {
        4..=29 => ((b'A' + (code - 4) as u8) as char).to_string(),
        30..=38 => (code - 29).to_string(),
        39 => "0".into(),
        58..=69 => format!("F{}", code - 57),
        _ => match code {
            40 => "Enter",
            42 => "Backspace",
            43 => "Tab",
            44 => "Space",
            45 => "-",
            46 => "=",
            47 => "[",
            48 => "]",
            51 => ";",
            52 => "'",
            53 => "`",
            54 => ",",
            55 => ".",
            56 => "/",
            224 => "Ctrl",
            225 => "Shift",
            226 => "Alt",
            228 => "R Ctrl",
            229 => "R Shift",
            230 => "R Alt",
            _ => return None,
        }
        .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_button_given_away_takes_the_old_one() {
        let mut b = Binds::default();
        assert_eq!((b.letter(2), b.letter(3)), (pad::MENU, pad::AUTO | pad::MAP));
        Binds::give(&mut b.pad, 0, 1);
        assert_eq!(b.pad, [1, 0, 3, 2]);
        assert_eq!((b.letter(1), b.letter(0)), (pad::OK, pad::BACK));
        // A free key just replaces the old one; an arrow gives way to nothing.
        Binds::give(&mut b.keys, 3, 16);
        assert_eq!((b.key(16), b.key(43), b.key(82)), (Some(pad::MENU), None, Some(pad::UP)));
        assert_eq!(b.sound(), b);
        // One saved before the last deed was added keeps its keys.
        let old = Binds { keys: b.keys[..15].to_vec(), ..b.clone() };
        assert_eq!(old.sound(), b);
        assert_eq!(Binds { pad: vec![9; 4], keys: vec![1] }.sound(), Binds::default());
        Binds::give(&mut b.keys, 0, 0);
        assert_eq!(b.key(88), Some(pad::OK));
    }
}
