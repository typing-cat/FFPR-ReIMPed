//! Finds and reads the script files.
use super::*;

pub struct Op {
    pub name: String,
    pub i: [i32; 8],
    pub r: [f32; 8],
    pub s: Vec<String>,
}

pub struct Code {
    pub ops: Vec<Op>,
    pub(super) anims: Vec<Value>,
    /// The party's figures stay where the script before left them
    /// (`SystemFlag.KeepPlayerPuppet`).
    pub(super) keeps: bool,
}

impl Code {
    pub fn load(g: &Game, name: &str, map: i32) -> Option<Code> {
        let f = format!("{}.json", name.to_lowercase());
        let root = g.d.root.join("map");
        let mut tries = vec![Map::folder(&g.d, map).join(&f), root.join("map_script").join(&f)];
        // Scripts may be named from another map's door.
        if !tries.iter().any(|p| p.exists()) {
            for a in std::fs::read_dir(&root).into_iter().flatten().flatten() {
                for b in std::fs::read_dir(a.path()).into_iter().flatten().flatten() {
                    tries.push(b.path().join(&f));
                }
            }
        }
        let bytes = match tries.into_iter().find(|p| p.exists()) {
            Some(p) => std::fs::read(p).ok()?,
            // Some scenes are kept only inside a map's package.json, as
            // base64 ("inline"): FFV's meteor over the world, sc_e_0001_7.
            None => {
                let here = Map::folder(&g.d, map).parent().map(|p| p.join("package.json"));
                let all = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|a| a.path().join("package.json"));
                here.into_iter().chain(all).find_map(|p| inline_script(&p, name))?
            }
        };
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        let ops = v["Mnemonics"]
            .as_array()?
            .iter()
            .map(|m| {
                let o = &m["operands"];
                let mut op = Op { name: m["mnemonic"].as_str().unwrap_or("").into(), i: [0; 8], r: [0.0; 8], s: vec![String::new(); 8] };
                for k in 0..8 {
                    op.i[k] = o["iValues"][k].as_f64().unwrap_or(0.0) as i32;
                    op.r[k] = o["rValues"][k].as_f64().unwrap_or(0.0) as f32;
                    op.s[k] = o["sValues"][k].as_str().unwrap_or("").trim().to_string();
                }
                op
            })
            .collect();
        Some(Code {
            ops,
            anims: v["Animations"].as_array().cloned().unwrap_or_default(),
            keeps: v["SystemFlag"]["KeepPlayerPuppet"].as_f64().is_some_and(|k| k != 0.0),
        })
    }
}

impl Game {
    /// The tune the map's own script would start off the Veldt.
    pub fn world_tune(&mut self) -> i32 {
        let map = self.s.at.map;
        let name = self.d.s("map_script", self.d.i("map", map, "script_id"), "script_name").to_string();
        let usual = self.field_music();
        let Some(code) = Code::load(self, &name, map) else { return usual };
        let mut pc = code.ops.iter().position(|o| o.name == "SysCall" && o.s[0] == "獣ヶ原にいる").unwrap_or(code.ops.len());
        for _ in 0..200 {
            let Some(op) = code.ops.get(pc) else { break };
            pc += 1;
            match op.name.as_str() {
                "PlayBGM" => return op.i[0],
                "Jump" => pc = op.i[0] as usize,
                "Exit" => break,
                "Branch" if op.s[1] == "＝" => {
                    let v = if op.s[0] == "ScriptLocalVariable" {
                        0
                    } else {
                        {
                            let (list, n) = flag_key(&op.s[0], op.i[0]);
                            i32::from(self.s.flag(list, n))
                        }
                    };
                    if v == op.i[1] {
                        pc = op.i[2] as usize;
                    }
                }
                _ => {}
            }
        }
        usual
    }
}

/// A script written inside a map's package.json under its name.
fn inline_script(p: &std::path::Path, name: &str) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(p).ok()?;
    // Cheap test before parsing the whole package.
    let key = format!("\"{name}\"");
    if !text.to_lowercase().contains(&key.to_lowercase()) {
        return None;
    }
    let v: Value = serde_json::from_str(&text).ok()?;
    fn find<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
        match v {
            Value::Object(m) => {
                if m.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                    if let Some(s) = m.get("inline").and_then(|s| s.as_str()) {
                        return Some(s);
                    }
                }
                m.values().find_map(|x| find(x, name))
            }
            Value::Array(a) => a.iter().find_map(|x| find(x, name)),
            _ => None,
        }
    }
    unbase64(find(&v, name)?)
}

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Where a scene's flag is kept. The chests' flags run on through both lists,
/// as their own numbers do (`flag_id`, treasure_box.csv): 256 to a list.
pub fn flag_key(list: &str, n: i32) -> (u8, i32) {
    (category(list), if list == "TreasureFlag2" { 256 + n } else { n })
}
pub fn category(s: &str) -> u8 {
    match s {
        "ScenarioFlag1" => 1,
        "ScenarioFlag2" => 2,
        "ScenarioFlag3" => 3,
        "ScenarioFlag4" => 4,
        "TreasureFlag1" | "TreasureFlag2" => 5,
        _ => 6,
    }
}

#[allow(dead_code)]
pub fn bits(b: i32) -> u8 {
    dir_of_bits(b)
}
