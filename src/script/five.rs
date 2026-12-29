//! FFV's own SysCalls.
use super::*;

impl Game {
    /// Scenes that may be skipped here though the original has no skip mark in
    /// them: Tycoon, Galuf and Lenna, the meteor: on to Bartz in the world;
    /// the scenes set nothing the story needs.
    pub(super) fn five_skips(&mut self, n: &str) {
        match n {
            "sc_e_0001" => self.skip_to = Some((1, 1000, "sc_e_0001_9".to_string())),
            "sc_e_0001_9" => self.skip_to = None,
            _ => {}
        }
    }
    /// FFV's own SysCalls (docs/ff5/SCRIPTS.md); None when the name isn't one.
    pub(super) fn five_sys_call(&mut self, name: &str) -> Option<Option<End>> {
        match name {
            // The escape countdowns' tune goes faster (Karnak, the Ronka
            // ruins): the speed PitchBGM gives the same moment, 1.4.
            "BGMテンポアップ設定" => self.mixer().lock().unwrap().pitch_tune(PLACE, 1.4, 0.0),
            "BGMテンポアップ解除" => self.mixer().lock().unwrap().pitch_tune(PLACE, 1.0, 0.0),
            // Exdeath's castle: one of 16 doors' worth of places, at random.
            "エクスデス城ルーレット" => self.f.vars[0] = self.rng.range(0, 15),
            // Whether the Beastmaster holds a caught Cornago (monster 97,
            // MSG_MON_NAME_97), traded for the Cornago Jar.
            "コルナゴを捕まえてるか" => self.f.vars[0] = i32::from(self.s.caught == 97),
            "コルナゴ消費" => self.s.caught = 0,
            // The ending keeps who stood in the last fight and brings them
            // back after the credits.
            "パーティ保存" => self.s.kept_party = self.s.party.iter().map(|c| c.cid).collect(),
            "パーティ復元" => {
                let cids = self.s.kept_party.clone();
                if !cids.is_empty() {
                    let d = &self.d;
                    self.s.take_party(d, &cids);
                    self.rebuild_men();
                }
            }
            "UIを非表示にする" => self.f.no_ui = true,
            // The ending's scene for who is still standing after Neo
            // Exdeath: sc_e_0162_14 when all four are, otherwise one of
            // b-o by who fell (their lines 33-36: Bartz, Lenna, Faris,
            // Krile; read from which lines each scene has).
            "エンディングスクリプト分岐" => {
                let fell: Vec<i32> = [1, 2, 4, 5]
                    .iter()
                    .enumerate()
                    .filter(|(_, &cid)| self.s.party.iter().any(|c| c.cid == cid && !c.alive()))
                    .map(|(k, _)| 33 + k as i32)
                    .collect();
                let table: [(&str, &[i32]); 15] = [
                    ("", &[]),
                    ("b_", &[33, 36]),
                    ("c_", &[33, 35]),
                    ("d_", &[33, 34]),
                    ("e_", &[33]),
                    ("f_", &[33, 34, 36]),
                    ("g_", &[33, 35, 36]),
                    ("h_", &[36]),
                    ("i_", &[34, 35, 36]),
                    ("j_", &[35, 36]),
                    ("k_", &[35]),
                    ("l_", &[34, 36]),
                    ("m_", &[34, 35]),
                    ("n_", &[34]),
                    ("o_", &[33, 34, 35]),
                ];
                let tag = table.iter().find(|t| t.1 == fell.as_slice()).map_or("", |t| t.0);
                if let Some(c) = Code::load(self, &format!("sc_e_0162_{tag}14"), self.s.at.map) {
                    return Some(match self.run_code(Rc::new(c)) {
                        End::Done => None,
                        e => Some(e),
                    });
                }
            }
            n if n.starts_with("操作キャラ変更") => {
                let who = self.d.ja_names.iter().filter(|(_, j)| n.contains(j.as_str())).max_by_key(|(_, j)| j.chars().count()).map(|p| p.0);
                if let Some(k) = who.and_then(|cid| self.s.party.iter().position(|c| c.cid == cid)) {
                    let c = self.s.party.remove(k);
                    self.s.party.insert(0, c);
                    self.rebuild_men();
                }
            }
            // Known and left out, with nothing of their own to show in
            // ours: the PR's tutorial pages, the Moore forest's elder tree
            // close-up and shadow, the ending's camera offsets and its
            // epilogue page, the flying fortress's explosions, the Jachol
            // cave and pyramid floor gimmicks' own layers, the old man's
            // picture in Lix.
            n if n.starts_with("チュートリアル")
                || n.starts_with("エンディングオフセット")
                || n.starts_with("空中要塞爆発")
                || n.starts_with("ジャコールのギミック")
                || n.starts_with("ピラミッド") => {}
            "物知り爺さん表示" | "エピローグメッセージ" | "ギルガメ抽選" => {}
            _ => return None,
        }
        Some(None)
    }
    /// A person who sells, rather than a counter.
    pub(super) fn five_shop_call(&mut self, name: &str) -> bool {
        match name {
            // FFV's shops opened by a person rather than a counter, tied to
            // their goods in the original's code: Tule's (the same goods as
            // its counters, groups 1 and 16), Karnak's cut-price stalls (4
            // and 19: Karnak's goods for less, one at a time) and the Great
            // Trench's (14 and 28, which no counter sells).  Matched by
            // what they sell (estimated).
            "トゥールの村：武器屋" => self.shop(1, "", ""),
            "トゥールの村：防具屋" => self.shop(16, "", ""),
            "カルナック：武器屋" => self.shop(4, "", ""),
            "カルナック：防具屋" => self.shop(19, "", ""),
            "大海溝：武器屋" => self.shop(14, "", ""),
            "大海溝：防具屋" => self.shop(28, "", ""),
            _ => return false,
        }
        true
    }
}
