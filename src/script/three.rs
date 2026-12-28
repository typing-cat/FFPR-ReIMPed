//! FFIII's own SysCalls.
use super::*;

impl Game {
    /// FFII's opening lines, "OP①：…" to "OP⑩：…", in the order of its story text.
    /// FFIII's prologue and the lines after the first crystal: longer
    /// lines, each left up for about seven seconds (estimated from the
    /// original's opening, recorded 2026-12-23).
    pub(super) fn prologue_line(&mut self, n: &str) {
        let keys: &[&str] = match n.trim_start_matches("PRL：").trim_start_matches("OP：") {
            "そのグルガン族の男は…" => &["E0001_00_999_a_01"],
            "世界の光の源である…" => &["E0001_00_999_a_02"],
            "これから訪れるものに…" => &["E0001_00_999_a_03"],
            "それはとてつもなく…" => &["E0001_00_999_a_04"],
            "４つの魂が…" => &["E0001_00_999_a_05"],
            "４人の少年たちは…" => &["E0001_00_999_a_06"],
            "大地震でクリスタルが…" => &["E0001_00_999_a_07"],
            "４人は探検気分…" => &["E0001_00_999_a_08"],
            "４人は光の中で…" => &["E0008_00_155_a_08"],
            "さあ、闇を振り払い…" => &["E0008_00_155_a_09"],
            "クリスタルの光を…" => &["E0008_00_155_a_10", "E0008_00_155_a_11"],
            _ => &[],
        };
        for k in keys {
            let t = self.d.msg(k).to_string();
            self.caption_for(&t, 7.0);
        }
    }
}
