//! Copies the battle effects: their pictures, shapes and the numbers that
//! drive them, written as one small file per effect.
use super::effect_values::*;
use crate::import::unity::{Bundle, Obj, Val};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

/// Bumped whenever what is written here changes.
pub const FORMAT: &str = "27";
/// A kind of our own among the reactions: the blades a leap comes down with.
const BLADES: i64 = 100;

const OBJECT: i32 = 1;
const CAMERA: i32 = 20;
const PLACE: i32 = 4;
const MATERIAL: i32 = 21;
const MESH_DRAW: i32 = 23;
const MESH_OF: i32 = 33;
const MESH: i32 = 43;
const CLIP: i32 = 74;
const CONTROL: i32 = 91;
const ANIMATOR: i32 = 95;
const RIBBON: i32 = 96;
const SCRIPTED: i32 = 114;
const SCRIPT: i32 = 115;
const SKINNED: i32 = 137;
const SYSTEM: i32 = 198;
const SYSTEM_DRAW: i32 = 199;
const TEXTURE: i32 = 28;
const SHADER: i32 = 48;
const SPRITE_DRAW: i32 = 212;
const SPRITE: i32 = 213;

pub struct Pictures {
    pub names: HashMap<i64, String>,
    pub used: BTreeMap<String, i64>,
    /// Sprites cut from them: the picture, its place there in parts of it
    /// (from the bottom left), size and pivot.
    pub cuts: HashMap<i64, Cut>,
    /// The materials of every effect read so far, as some lend theirs to
    /// others, and those that weren't there when one asked for them.
    mats: HashMap<i64, Val>,
    /// The same of movements and what plays them: in which effect's file each
    /// is, and those that others have asked for.
    homes: HashMap<i64, String>,
    moves: HashMap<i64, (i32, Val)>,
    lost: Vec<i64>,
}
impl Pictures {
    /// What the last effect asked for in vain.
    pub fn lost(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.lost)
    }
    pub fn lends(&self, id: i64) -> bool {
        self.mats.contains_key(&id) || self.homes.contains_key(&id)
    }
    /// The file a lent movement is in.
    pub fn home(&self, id: i64) -> Option<&String> {
        self.homes.get(&id)
    }
    /// Keeps the movements of a file, for those who asked.
    pub fn lend_moves(&mut self, b: &Bundle) {
        for o in b.objs.iter().filter(|o| o.class == CLIP || o.class == CONTROL) {
            if let Ok(v) = b.record(o) {
                self.moves.insert(o.id, (o.class, v));
            }
        }
    }
    /// Keeps the materials of a file, for others, and notes its movements.
    pub fn lend(&mut self, b: &Bundle, name: &str) {
        self.homes.extend(b.objs.iter().filter(|o| o.class == CLIP || o.class == CONTROL).map(|o| (o.id, name.to_string())));
        for o in b.objs.iter().filter(|o| o.class == MATERIAL) {
            if let Ok(v) = b.record(o) {
                self.mats.insert(o.id, v);
            }
        }
    }
}

struct One<'a> {
    recs: HashMap<i64, (i32, Val)>,
    nodes: Vec<Value>,
    index: HashMap<i64, usize>,
    mats: Vec<Value>,
    mat_no: HashMap<i64, usize>,
    pics: &'a mut Pictures,
    meshes: Meshes,
    /// Parts a reaction throws: whose, and which.
    flying: Vec<(usize, usize, i64)>,
    /// Reactions that name a part of the effect: the part's number to come.
    points: Vec<(usize, i64)>,
    /// Parts a reaction makes (or holds): whose, and which.
    made: Vec<(usize, usize, i64)>,
    cells: Vec<Value>,
    cell_no: HashMap<i64, usize>,
    /// The part that shows the picture of the field, when a fight opens.
    /// The parts that show the field: the picture itself and its black sheet.
    shot: Vec<i64>,
    /// Which parts are the bones of one.
    bones: Vec<(usize, Vec<i64>)>,
}

/// A figure's way from one place to another along curves.
fn way(path: &Val) -> Value {
    let two = |k: &str| json!([num(path.at(k).at("x").f()), num(path.at(k).at("y").f())]);
    json!({"x": keys(path.at("x")), "y": keys(path.at("y")), "from": path.at("startTargetType").i(), "to": path.at("endTargetType").i(),
        "a": two("startDirectPosition"), "b": two("endDirectPosition"), "a2": two("startInjectionPosition"), "b2": two("endInjectionPosition"),
        "high": num(path.at("parabolaValue").f()), "at": path.at("endPositionType").i()})
}

impl One<'_> {
    /// A sprite from the common pictures, as its number in the effect's list.
    fn cell(&mut self, id: i64) -> Option<usize> {
        if let Some(n) = self.cell_no.get(&id) {
            return Some(*n);
        }
        let (tex, at, size, pivot) = self.pics.cuts.get(&id).copied()?;
        let name = self.pics.names.get(&tex)?.clone();
        self.pics.used.insert(name.clone(), tex);
        self.cells.push(json!([name, at.map(num), size.map(num), pivot.map(num)]));
        self.cell_no.insert(id, self.cells.len() - 1);
        Some(self.cells.len() - 1)
    }
    fn rec(&self, id: i64) -> Option<&(i32, Val)> {
        self.recs.get(&id).or_else(|| self.pics.moves.get(&id))
    }
    /// Notes a movement, or what plays them, that is in another effect's file.
    fn miss(&mut self, id: i64) {
        if id != 0 && self.rec(id).is_none() {
            self.pics.lost.push(id);
        }
    }
    fn parts(&self, object: &Val) -> Vec<i64> {
        object.at("m_Component").list().iter().map(|c| c.at("component").link().0).collect()
    }
    fn material(&mut self, link: &Val) -> Value {
        let id = link.link().0;
        if let Some(n) = self.mat_no.get(&id) {
            return json!(n);
        }
        let m = match self.rec(id) {
            Some((MATERIAL, m)) => m.clone(),
            _ => match self.pics.mats.get(&id) {
                Some(m) => m.clone(),
                None => {
                    if id != 0 {
                        self.pics.lost.push(id);
                    }
                    return Value::Null;
                }
            },
        };
        let p = m.at("m_SavedProperties");
        let mut o = Map::new();
        // Drawn by a rule of its own instead of the common one, on the picture
        // of the field.
        let rule = m.at("m_Shader").link();
        if rule.1 {
            o.insert("own".into(), json!(self.rec(rule.0).map_or("", |s| s.1.at("m_ParsedForm").at("m_Name").s())));
        }
        for (k, f) in [("tex", "_MainTex"), ("mask", "_MaskTex"), ("noise", "_NoiseTex"), ("ramp", "_GradientTex")]
            .into_iter()
            .filter(|k| !rule.1 && (k.0 != "ramp" || m.at("m_ShaderKeywords").s().contains("GRADIENT_TEX_ON")))
        {
            if let Some(t) = p.at("m_TexEnvs").list().iter().find(|t| t.at("first").s() == f) {
                let id = t.at("second").at("m_Texture").link().0;
                if let Some(n) = self.pics.names.get(&id).cloned() {
                    self.pics.used.insert(n.clone(), id);
                    let (s, f) = (t.at("second").at("m_Scale"), t.at("second").at("m_Offset"));
                    o.insert(k.into(), json!([n, num(s.at("x").f()), num(s.at("y").f()), num(f.at("x").f()), num(f.at("y").f())]));
                }
            }
        }
        o.insert("keys".into(), json!(m.at("m_ShaderKeywords").s().split_whitespace().map(|k| k.trim_end_matches("_ON")).collect::<Vec<_>>()));
        o.insert("queue".into(), json!(m.at("m_CustomRenderQueue").i()));
        // A sprite's picture that runs (`_Time.x`, a twentieth of the seconds).
        if m.at("m_ShaderKeywords").s().split_whitespace().any(|k| k == "IS_UVSCROLL") {
            let v = |n: &str| p.at("m_Floats").list().iter().find(|f| f.at("first").s() == n).map_or(0.0, |f| f.at("second").f() / 20.0);
            o.insert("scroll".into(), json!([num(v("_UVScrollX")), num(v("_UVScrollY"))]));
        }
        for f in p.at("m_Floats").list() {
            if FLOATS.contains(&f.at("first").s()) {
                o.insert(f.at("first").s().into(), num(f.at("second").f()));
            }
        }
        for f in p.at("m_Colors").list() {
            if matches!(f.at("first").s(), "_GradientBlackColor" | "_GradientWhiteColor" | "_AlphaEdgeColor") {
                o.insert(f.at("first").s().into(), rgba(f.at("second")));
            }
        }
        self.mats.push(Value::Object(o));
        self.mat_no.insert(id, self.mats.len() - 1);
        json!(self.mats.len() - 1)
    }

    fn walk(&mut self, object: i64, parent: i64, path: &str, paths: &mut Vec<(usize, String)>) {
        let Some((OBJECT, o)) = self.rec(object).cloned() else { return };
        let me = self.nodes.len();
        let name = o.at("m_Name").s().to_string();
        let path = if parent < 0 {
            String::new()
        } else if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        paths.push((me, path.clone()));
        self.nodes.push(json!({"name": name, "up": parent, "on": o.at("m_IsActive").i()}));
        self.index.insert(object, me);
        let mut kids = vec![];
        let mut fx = vec![];
        for id in self.parts(&o) {
            let Some((class, v)) = self.rec(id).cloned() else { continue };
            self.index.insert(id, me);
            match class {
                PLACE => {
                    let q = v.at("m_LocalRotation");
                    self.nodes[me]["pos"] = xyz(v.at("m_LocalPosition"));
                    self.nodes[me]["rot"] = json!([num(q.at("x").f()), num(q.at("y").f()), num(q.at("z").f()), num(q.at("w").f())]);
                    self.nodes[me]["scale"] = xyz(v.at("m_LocalScale"));
                    kids = v.at("m_Children").list().iter().map(|c| c.link().0).collect();
                }
                // The camera a map effect is filmed with: how far it sees.
                CAMERA => self.nodes[me]["ortho"] = num(v.at("orthographic size").f().max(v.at("m_OrthographicSize").f())),
                SYSTEM => {
                    let mut p = system(&v, &mut self.meshes);
                    let m = v.at("UVModule");
                    // Its pictures are single ones, not the squares of a sheet.
                    if p["tiles"].is_object() && m.at("mode").i() == 1 {
                        p["tiles"]["cells"] = m.at("sprites").list().iter().filter_map(|c| self.cell(c.at("sprite").link().0)).map(|c| json!(c)).collect();
                    }
                    self.nodes[me]["ps"] = p;
                }
                SYSTEM_DRAW => {
                    let mats: Vec<Value> = v.at("m_Materials").list().iter().map(|m| self.material(m)).collect();
                    let mode = v.at("m_RenderMode").i();
                    let mut d = json!({"on": v.at("m_Enabled").i(), "mode": mode, "mats": mats, "order": v.at("m_SortingOrder").i(), "layer": v.at("m_SortingLayer").i(),
                        "sort": v.at("m_SortMode").i(), "fudge": num(v.at("m_SortingFudge").f()), "vscale": num(v.at("m_VelocityScale").f()), "lscale": num(v.at("m_LengthScale").f()),
                        "align": v.at("m_RenderAlignment").i(), "pivot": xyz(v.at("m_Pivot")), "flip": xyz(v.at("m_Flip")), "maxsize": num(v.at("m_MaxParticleSize").f())});
                    if mode == 4 {
                        let l: Vec<Value> = ["m_Mesh", "m_Mesh1", "m_Mesh2", "m_Mesh3"]
                            .iter()
                            .filter(|k| v.at(k).link().0 != 0)
                            .map(|k| json!(self.meshes.name(v.at(k))))
                            .collect();
                        d["meshes"] = json!(l);
                    }
                    self.nodes[me]["draw"] = d;
                }
                MESH_DRAW => {
                    let mats: Vec<Value> = v.at("m_Materials").list().iter().map(|m| self.material(m)).collect();
                    self.nodes[me]["solid"] = json!({"on": v.at("m_Enabled").i(), "mats": mats, "order": v.at("m_SortingOrder").i()});
                }
                SKINNED => {
                    let mats: Vec<Value> = v.at("m_Materials").list().iter().map(|m| self.material(m)).collect();
                    self.nodes[me]["solid"] = json!({"on": v.at("m_Enabled").i(), "mats": mats, "order": v.at("m_SortingOrder").i()});
                    self.nodes[me]["mesh"] = json!(self.meshes.name(v.at("m_Mesh")));
                    self.bones.push((me, v.at("m_Bones").list().iter().map(|b| b.link().0).collect()));
                }
                SPRITE_DRAW => self.flat(me, id, &v),
                MESH_OF => self.nodes[me]["mesh"] = json!(self.meshes.name(v.at("m_Mesh"))),
                RIBBON => {
                    let mats: Vec<Value> = v.at("m_Materials").list().iter().map(|m| self.material(m)).collect();
                    let p = v.at("m_Parameters");
                    self.nodes[me]["ribbon"] = json!({"on": v.at("m_Enabled").i(), "mats": mats, "order": v.at("m_SortingOrder").i(), "life": num(v.at("m_Time").f()),
                        "gap": num(v.at("m_MinVertexDistance").f()), "width": {"s": num(p.at("widthMultiplier").f()), "k": keys(p.at("widthCurve"))}, "cols": {"g": shades(p.at("colorGradient"))}});
                }
                ANIMATOR => {
                    let c = v.at("m_Controller").link().0;
                    self.miss(c);
                    if let Some((CONTROL, c)) = self.rec(c) {
                        fx = c.at("m_AnimationClips").list().iter().map(|l| l.link().0).collect::<Vec<_>>();
                    }
                }
                SCRIPTED => {
                    let k = self.rec(v.at("m_Script").link().0).map_or("", |s| s.1.at("m_ClassName").s()).to_string();
                    if v.at("isRaster").i() == 1 {
                        let w = v.at("rasterStatus");
                        self.nodes[me]["wave"] = json!({"often": num(w.at("frequency").f()), "far": [num(w.at("amplitude").at("x").f()), num(w.at("amplitude").at("y").f())], "speed": num(w.at("speed").f())});
                    }
                    if k == "EffectPositionInfo" {
                        self.nodes[me]["place"] = json!({"use": v.at("usageType").i(), "layer": v.at("selectedCameraType").i(), "at": v.at("positionType").i(),
                            "delay": num(v.at("delayViewTime").f()), "once": v.at("isUnique").i(), "big": v.at("isScaleUp").i()});
                    } else if k == "EffectReactionInspector" {
                        self.reaction(me, &v);
                    } else if !v.at("weaponSprites").list().is_empty() {
                        // (FFVI's Jump: the blade that falls ahead)
                        let own = v.at("spriteRenderer").link().0;
                        self.points.push((me, self.rec(own).map_or(0, |o| o.1.at("m_GameObject").link().0)));
                        let blades: Vec<Value> = v.at("weaponSprites").list().iter().map(|s| json!(self.cell(s.link().0))).collect();
                        let r = json!({"type": BLADES, "delay": 0, "time": 0, "who": 3, "blades": blades});
                        self.nodes[me].as_object_mut().unwrap().entry("react").or_insert(json!([])).as_array_mut().unwrap().push(r);
                    }
                }
                _ => {}
            }
        }
        let first = paths.len() - 1;
        for k in kids {
            let next = self.rec(k).map_or(0, |v| v.1.at("m_GameObject").link().0);
            self.walk(next, me as i64, &path, paths);
        }
        fx.first().iter().for_each(|c| self.miss(**c));
        if let Some((CLIP, c)) = fx.first().and_then(|c| self.rec(*c)).cloned() {
            // track names count from the animated part itself
            let skip = if path.is_empty() { 0 } else { path.len() + 1 };
            let under = paths[first..].iter().map(|(n, p)| (crc(p.get(skip..).unwrap_or("")), *n)).collect();
            let mut k = clip(&c, &under, FLOATS);
            // Sprites that take turns: which, by their numbers in the list.
            let turns: Vec<i64> = c.at("m_ClipBindingConstant").at("pptrCurveMapping").list().iter().map(|l| l.link().0).collect();
            for t in k["tracks"].as_array_mut().into_iter().flatten().filter(|t| t["what"] == "sprite") {
                for p in t["c"][0].as_array_mut().into_iter().flatten() {
                    let n = p[4].as_f64().unwrap_or(0.0).round() as usize;
                    p[4] = turns.get(n).and_then(|&id| self.cell(id)).map_or(json!(-1), |n| json!(n));
                }
            }
            self.nodes[me]["clip"] = k;
        }
    }
    /// A sprite: the picture of a material, or a cell of a sheet.
    fn flat(&mut self, me: usize, id: i64, v: &Val) {
        let mat = v.at("m_Materials").list().first().map_or(Value::Null, |m| self.material(m));
        let mut d = json!({"on": v.at("m_Enabled").i(), "mat": mat, "order": v.at("m_SortingOrder").i(), "col": rgba(v.at("m_Color"))});
        let pic = self.rec(v.at("m_Sprite").link().0).filter(|_| !self.shot.contains(&id)).cloned();
        if let Some((SPRITE, p)) = pic {
            let (r, k) = (p.at("m_Rect"), p.at("m_PixelsToUnits").f().max(1e-3));
            let t = p.at("m_RD").at("texture").link().0;
            if let Some(n) = self.pics.names.get(&t).cloned() {
                self.pics.used.insert(n.clone(), t);
                d["pic"] = json!([n, num(r.at("width").f() / k), num(r.at("height").f() / k)]);
            }
        } else if !self.shot.contains(&id) {
            if let Some(c) = self.cell(v.at("m_Sprite").link().0) {
                d["cell"] = json!(c);
            }
            d["flip"] = json!([v.at("m_FlipX").i(), v.at("m_FlipY").i()]);
        }
        self.nodes[me]["flat"] = d;
    }
    /// What the effect does to those it hits.
    fn reaction(&mut self, me: usize, v: &Val) {
        let e = v.at("effectProperty");
        let (s, c) = (e.at("shaderProperty"), e.at("cameraProperty"));
        let mut r = json!({"type": v.at("currentType").i(), "delay": num(e.at("delayTime").f()), "time": num(e.at("playTime").f()), "fade": keys(e.at("fade")),
            "who": e.at("targetType").i(), "again": e.at("isRepert").i(), "tint": shades(s.at("TintColor")), "weight": num(s.at("TintWeight").f()),
            "c1": rgba(s.at("DamageColor1")), "c2": rgba(s.at("DamageColor2")), "cweight": num(s.at("DamageWeight").f()), "cspeed": num(s.at("DamageSpeed").f()),
            "shake": c.at("shakerType").i(), "each": num(c.at("Duration").f()), "over": rgba(s.at("OverrideTargetColor")),
            "invert": num(e.at("backGroundProperty").at("NegaPosiWeight").f())});
        self.reaction_kind(me, v, &mut r);
        let kind = v.at("currentType").i();
        // A new part at someone's spot (CreatePrefab), or one that
        // stays with someone (Follow: 0 a new part, 1 one that
        // is there, 2 a run of sprites, which no effect uses).
        let spot = |p: &Val| json!({"pos": xyz(p.at("pos")), "rot": xyz(p.at("rotate")), "scale": xyz(p.at("scale")), "at": p.at("positionType").i()});
        let mut makes = 0;
        if kind == 21 {
            let p = e.at("createPrefabProperty");
            r["make"] = spot(p);
            makes = p.at("createObj").link().0;
        } else if kind == 23 {
            let p = e.at("followProperty");
            r["make"] = spot(p);
            r["make"]["hold"] = json!(p.at("followType").i());
            r["make"]["own"] = p
                .at("individualFollowProperty")
                .list()
                .iter()
                .map(|q| {
                    let mut s = spot(q);
                    s["cid"] = json!(q.at("characterId").i());
                    s
                })
                .collect();
            makes = p.at(if p.at("followType").i() == 0 { "followCreatePrefab" } else { "followPrefab" }).link().0;
        }
        let l = self.nodes[me].as_object_mut().unwrap().entry("react").or_insert(json!([])).as_array_mut().unwrap();
        l.push(r);
        if makes != 0 {
            self.made.push((me, l.len() - 1, makes));
        }
    }
    /// The numbers only some kinds of reaction have.
    fn reaction_kind(&mut self, me: usize, v: &Val, r: &mut Value) {
        let e = v.at("effectProperty");
        let w = e.at("cruveProperty");
        let two = |v: &Val| [num(v.at("x").f()), num(v.at("y").f())];
        // What it did stays when its time is over.
        if e.at("isNotReset").i() == 1 {
            r["keep"] = json!(1);
        }
        // Dissolve: a picture says which dots go first, a
        // curve how much is left.
        if v.at("currentType").i() == 36 {
            let t = e.at("dissolveProperty").at("texture").link().0;
            if let Some(n) = self.pics.names.get(&t).cloned() {
                self.pics.used.insert(n.clone(), t);
                r["melt"] = json!([n, keys(e.at("dissolveProperty").at("alpha"))]);
            }
        }
        // What it does to the figure's (or the field's) picture itself.
        let waves = |w: &Val| json!({"often": num(w.at("frequency").f()), "far": two(w.at("amplitude")), "speed": num(w.at("speed").f())});
        match v.at("currentType").i() {
            8 => {
                let m = e.at("multiSpriteProperty");
                let t = m.at("Texture").link().0;
                if let Some(n) = self.pics.names.get(&t).cloned() {
                    self.pics.used.insert(n.clone(), t);
                    r["film"] = json!({"pic": n, "by": num(m.at("Overlapped").f()), "scroll": two(m.at("ScrollSpeed")), "wave": waves(m.at("rasterStatus")),
                        "adds": m.at("ColorType").i() == 0, "col": rgba(m.at("Color"))});
                }
            }
            9 => r["wave"] = waves(e.at("rasterStatus")),
            // Nearer to whoever looks on, or farther (`EffectReactionZpos`).
            27 => r["deep"] = num(e.at("moveProperty").at("zPosition").f()),
            10 => r["cut"] = json!([num(e.at("shaderProperty").at("CuttingRange").f()), num(e.at("shaderProperty").at("CuttingHeight").f())]),
            18 => r["name"] = json!(e.at("uniqueName").s()),
            26 => {
                let a = e.at("afterImageProperty");
                r["trail"] = json!([
                    a.at("size").i(),
                    num(a.at("distance").f()),
                    num(a.at("duration").f()),
                    num(a.at("fadeTime").f()),
                    num(a.at("lifeTime").f()),
                    num(a.at("defalutAlpha").f())
                ]);
            }
            31 => {
                self.points.push((me, e.at("moveCharaMultiSetting").at("targetObject").link().0));
                r["dives"] = e
                    .at("moveCharaMultiSetting")
                    .at("moveCharaMultiProperties")
                    .list()
                    .iter()
                    .map(|m| {
                        let mut g = way(m);
                        (g["delay"], g["time"]) = (num(m.at("delayTime").f()), num(m.at("activeTime").f()));
                        g
                    })
                    .collect();
            }
            33 => {
                let m = e.at("moveCharaVortexProperty");
                r["whirl"] = json!([num(m.at("spinCount").f()), num(m.at("offset").f()), num(m.at("vortexMoveTime").f()), num(m.at("curveMoveTime").f())]);
            }
            37 => {
                let sides: Vec<Value> = (1..=6).map(|k| json!(self.cell(e.at(&format!("diceSprite{k}")).link().0))).collect();
                r["dice"] = json!([e.at("dicePosition").i(), sides]);
                self.points.push((me, e.at("targetObject").link().0));
            }
            43 => self.points.push((me, e.at("targetObject").link().0)),
            42 => r["ground"] = json!(e.at("switchSpriteIndex").i()),
            _ => {}
        }
        // MoveCharaProg: away from its place along curves.
        if v.at("currentType").i() == 14 {
            let m = e.at("moveProperty");
            r["sway"] = json!({"x": keys(m.at("x")), "y": keys(m.at("y")), "far": [num(m.at("maxPosition").at("x").f()), num(m.at("maxPosition").at("y").f())],
                "round": m.at("x").at("m_PostInfinity").i()});
        }
        if v.at("currentType").i() == 11 {
            // something thrown from one side to the other
            r["fly"] = json!({"x": keys(w.at("animationCurveX")), "y": keys(w.at("animationCurveY")), "from": w.at("startPositionType").i(),
                "to": w.at("endPositionType").i(), "turn": w.at("isTurn").i(),
                "off": [two(w.at("startPositionOffsetPos")), two(w.at("endPositionOffsetPos"))]});
            // (the reaction is added after this)
            let nth = self.nodes[me]["react"].as_array().map_or(0, Vec::len);
            self.flying.push((me, nth, w.at("curvePrefab").link().0));
        }
        // What a story fight has someone do: a pose, or a move
        // from one place to another along curves.
        let kind = v.at("currentType").i();
        if matches!(kind, 16 | 32) {
            r["pose"] = json!([e.at("motion").i(), e.at("isSpriteReverse").i(), e.at("isNotReset").i(), e.at("changeMotion").i()]);
        }
        let path = match kind {
            24 | 35 => e.at("moveCharaV2Property"),
            28 => e.at("targetMoveProperty"),
            44 => e.at("moveCharaV2IgnoreSelfTargetProperty"),
            _ => v.at("none"),
        };
        if matches!(kind, 24 | 28 | 35 | 44) {
            r["go"] = way(path);
            r["go"]["keep"] = json!(e.at("isNotReset").i());
        }
    }
}

/// One whole effect as text, or why it couldn't be read.
pub fn effect(b: &Bundle, pics: &mut Pictures, shapes: &mut BTreeMap<String, i64>) -> Result<String, String> {
    let mut recs = HashMap::new();
    for o in &b.objs {
        if KINDS.contains(&o.class) {
            recs.insert(o.id, (o.class, b.record(o)?));
        }
    }
    let root = recs
        .iter()
        .find(|(_, r)| r.0 == OBJECT && matches!(r.1.at("m_Name").s(), "EffectPrefab" | "EncountPrefab" | "BgPrefab"))
        .map(|r| *r.0)
        .ok_or("no effect inside")?;
    let shot = recs
        .values()
        .filter(|r| r.0 == SCRIPTED)
        .flat_map(|r| ["screenshotRenderer", "blackfilterRenderer"].map(|n| r.1.at(n).link().0))
        .filter(|l| *l != 0)
        .collect();
    let own = |id: i64| b.get(id).is_some_and(|o| o.class == MESH).then(|| shape(b, id));
    tree(recs, root, shot, pics, shapes, &own)
}
/// A battlefield: what it has beyond its one still picture `base`, which is
/// drawn apart from the rest. Nothing if it has nothing.
pub fn ground(b: &Bundle, pics: &mut Pictures, shapes: &mut BTreeMap<String, i64>, base: &str) -> Result<Option<String>, String> {
    let mut v: Value = serde_json::from_str(&effect(b, pics, shapes)?).map_err(|e| e.to_string())?;
    let mut mats = v["mats"].take();
    let mut g = Map::new();
    let mut more = false;
    for x in v["nodes"].as_array_mut().into_iter().flatten() {
        if x["solid"].is_object() {
            return Err("a scene with solid shapes and a camera of its own".into());
        }
        if x["wave"].is_object() {
            g.insert("wave".into(), x["wave"].take());
        }
        if x["flat"]["pic"][0] == *base {
            x["flat"]["on"] = json!(0);
            if let Some(m) = x["flat"]["mat"].as_u64().and_then(|m| mats[m as usize].get("scroll")) {
                g.insert("scroll".into(), m.clone());
            }
            g.insert("up".into(), x["pos"][1].clone());
        } else {
            more |= x["flat"].is_object() || x["ps"].is_object();
            // A sprite shows its own picture whatever its material is.
            if let (Some(p), Some(m)) = (x["flat"]["pic"][0].as_str(), x["flat"]["mat"].as_u64()) {
                let mut m = mats[m as usize].clone();
                m["tex"] = json!([p, 1, 1, 0, 0]);
                let l = mats.as_array_mut().ok_or("no materials")?;
                l.push(m);
                x["flat"]["mat"] = json!(l.len() - 1);
            }
        }
    }
    v["mats"] = mats;
    if !more && !g.contains_key("wave") && !g.contains_key("scroll") {
        return Ok(None);
    }
    g.insert("more".into(), json!(more));
    v["ground"] = g.into();
    pics.used.remove(base);
    serde_json::to_string(&v).map(Some).map_err(|e| e.to_string())
}
/// One part of a scene that isn't a file of its own (FFVI's opera), out of
/// the records given; `own` reads the shapes that come with it.
pub fn part(recs: Recs, root: i64, pics: &mut Pictures, own: Own) -> Result<String, String> {
    tree(recs, root, vec![], pics, &mut BTreeMap::new(), own)
}
pub type Recs = HashMap<i64, (i32, Val)>;
type Own<'a> = &'a dyn Fn(i64) -> Option<Result<Value, String>>;
fn tree(recs: Recs, root: i64, shot: Vec<i64>, pics: &mut Pictures, shapes: &mut BTreeMap<String, i64>, own: Own) -> Result<String, String> {
    let mut x = One {
        shot,
        bones: vec![],
        recs,
        nodes: vec![],
        index: HashMap::new(),
        mats: vec![],
        mat_no: HashMap::new(),
        pics,
        meshes: Meshes::default(),
        flying: vec![],
        points: vec![],
        made: vec![],
        cells: vec![],
        cell_no: HashMap::new(),
    };
    x.walk(root, -1, "", &mut vec![]);
    for (n, k, id) in std::mem::take(&mut x.flying) {
        // What flies is the effect's own part of that name (the original's
        // frame logs show one, in the effect); the link only names it.
        let name = x.rec(id).map(|r| r.1.at("m_Name").s().to_string()).unwrap_or_default();
        let own = x.nodes.iter().position(|p| p["up"] == 0 && p["name"] == name.as_str());
        let at = own.unwrap_or(x.nodes.len());
        if own.is_none() {
            x.walk(id, -1, "", &mut vec![]);
        }
        x.nodes[n]["react"][k]["fly"]["node"] = json!(at);
    }
    // (what a made part's own reactions make isn't followed: none does)
    let mut there: HashMap<i64, usize> = HashMap::new();
    for (n, k, id) in std::mem::take(&mut x.made) {
        let hold = x.nodes[n]["react"][k]["make"]["hold"].as_i64();
        let at = if hold == Some(1) {
            // a part of the effect itself, or nothing
            x.index.get(&id).copied()
        } else {
            Some(*there.entry(id).or_insert_with(|| {
                let at = x.nodes.len();
                x.walk(id, -1, "", &mut vec![]);
                at
            }))
        };
        if let Some(at) = at.filter(|at| *at < x.nodes.len()) {
            x.nodes[n]["react"][k]["make"]["node"] = json!(at);
        }
    }
    // (in the order they were read, as `points` has them)
    let mut named: HashMap<usize, usize> = HashMap::new();
    for (n, id) in std::mem::take(&mut x.points) {
        let nth = named.entry(n).or_insert(0);
        let at = x.index.get(&id).copied();
        if let Some(r) =
            x.nodes[n]["react"].as_array_mut().into_iter().flatten().filter(|r| matches!(r["type"].as_i64(), Some(31 | 37 | 43 | BLADES))).nth(*nth)
        {
            r["part"] = json!(at);
        }
        *nth += 1;
    }
    // Links between parts become places in the list.
    for (me, l) in std::mem::take(&mut x.bones) {
        x.nodes[me]["bones"] = json!(l.iter().map(|id| x.index.get(id).copied()).collect::<Option<Vec<_>>>().ok_or("a bone is missing")?);
    }
    for (id, o) in &x.recs {
        let (SYSTEM, Some(&me)) = (o.0, x.index.get(id)) else { continue };
        let m = o.1.at("SubModule");
        if !m.at("enabled").yes() {
            continue;
        }
        let l: Vec<Value> = m
            .at("subEmitters")
            .list()
            .iter()
            .filter_map(|e| Some(json!([x.index.get(&e.at("emitter").link().0)?, e.at("type").i(), e.at("properties").i(), num(e.at("emitProbability").f())])))
            .collect();
        x.nodes[me]["ps"]["subs"] = json!(l);
    }
    // A few carry their shapes with them; the rest come from the common ones.
    let mut mine = Map::new();
    for (n, id) in std::mem::take(&mut x.meshes.want) {
        match own(id) {
            Some(s) => {
                mine.insert(n, s?);
            }
            None => {
                shapes.insert(n, id);
            }
        }
    }
    let mut all = json!({"nodes": x.nodes, "mats": x.mats});
    if !x.cells.is_empty() {
        all["cells"] = json!(x.cells);
    }
    if !mine.is_empty() {
        all["shapes"] = mine.into();
    }
    serde_json::to_string(&all).map_err(|e| e.to_string())
}

pub fn pictures(b: &Bundle) -> Result<Pictures, String> {
    let mut names = HashMap::new();
    for o in b.objs.iter().filter(|o| o.class == TEXTURE) {
        names.insert(o.id, b.texture_name(o)?.to_lowercase());
    }
    let mut sizes: HashMap<i64, [f32; 2]> = HashMap::new();
    let mut cuts = HashMap::new();
    for o in b.objs.iter().filter(|o| o.class == SPRITE) {
        let p = b.record(o)?;
        let (rd, whole, k) = (p.at("m_RD"), p.at("m_Rect"), p.at("m_PixelsToUnits").f().max(1e-3));
        let (tex, q) = (rd.at("texture").link().0, rd.at("textureRect"));
        let size = match sizes.get(&tex) {
            Some(s) => *s,
            None => {
                let Some(t) = b.get(tex).filter(|t| t.class == TEXTURE) else { continue };
                let t = b.record(t)?;
                let s = [t.at("m_Width").f().max(1.0), t.at("m_Height").f().max(1.0)];
                sizes.insert(tex, s);
                s
            }
        };
        let (l, t) = (q.at("x").f(), q.at("y").f());
        let at = [l / size[0], t / size[1], (l + q.at("width").f()) / size[0], (t + q.at("height").f()) / size[1]];
        cuts.insert(o.id, (tex, at, [whole.at("width").f() / k, whole.at("height").f() / k], [p.at("m_Pivot").at("x").f(), p.at("m_Pivot").at("y").f()]));
    }
    Ok(Pictures { names, used: BTreeMap::new(), cuts, mats: HashMap::new(), homes: HashMap::new(), moves: HashMap::new(), lost: vec![] })
}
/// How a picture is read beyond its edge and between its dots.
pub fn picture_mode(b: &Bundle, o: &Obj) -> Result<String, String> {
    let r = b.record(o)?;
    let s = r.at("m_TextureSettings");
    Ok(format!("{},{},{}", s.at("m_FilterMode").i(), s.at("m_WrapU").i(), s.at("m_WrapV").i()))
}

pub fn shape(b: &Bundle, id: i64) -> Result<Value, String> {
    let o = b.get(id).filter(|o| o.class == MESH).ok_or("shape missing")?;
    mesh(&b.record(o)?)
}
/// The kinds of records a part is made of.
pub const KINDS: [i32; 18] = [
    OBJECT,
    CAMERA,
    PLACE,
    MATERIAL,
    MESH_DRAW,
    MESH_OF,
    CLIP,
    CONTROL,
    ANIMATOR,
    RIBBON,
    SCRIPTED,
    SCRIPT,
    SYSTEM,
    SYSTEM_DRAW,
    SPRITE_DRAW,
    SPRITE,
    SHADER,
    SKINNED,
];
/// A shape out of its record.
pub fn shape_of(v: &Val) -> Result<Value, String> {
    mesh(v)
}
