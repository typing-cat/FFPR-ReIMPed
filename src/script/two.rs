//! FFII's own SysCalls.
use super::*;

impl Game {
    pub(super) fn opening_line(&mut self, n: &str) {
        const KEYS: [&str; 10] = [
            "E0001_00_999_a_01",
            "E0001_01_014_a_01",
            "E0001_01_014_a_02",
            "E0001_01_014_a_03",
            "E0001_01_014_a_04",
            "E0001_02_043_a_01",
            "E0001_02_043_a_02",
            "E0001_02_001_a_03",
            "E0001_02_001_a_04",
            "E0001_02_001_a_05",
        ];
        if let Some(k) = n.chars().nth(2).and_then(|c| "①②③④⑤⑥⑦⑧⑨⑩".chars().position(|d| d == c)) {
            let t = self.d.msg(KEYS[k]).to_string();
            self.caption(&t);
        }
    }
}
