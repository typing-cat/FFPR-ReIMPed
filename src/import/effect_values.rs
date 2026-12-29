//! Numbers, curves, colours, particle systems, shapes and movements as the
//! effect files keep them.
use crate::import::unity::Val;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

pub(super) fn num(f: f32) -> Value {
    if !f.is_finite() || f.abs() > 1e8 {
        return json!(if f < 0.0 { -1e9 } else { 1e9 });
    }
    // five decimals are plenty and keep the files small
    let r = (f as f64 * 1e5).round() / 1e5;
    if r == r.trunc() {
        json!(r as i64)
    } else {
        json!(r)
    }
}
pub(super) fn xyz(v: &Val) -> Value {
    json!([num(v.at("x").f()), num(v.at("y").f()), num(v.at("z").f())])
}
pub(super) fn rgba(v: &Val) -> Value {
    json!([num(v.at("r").f()), num(v.at("g").f()), num(v.at("b").f()), num(v.at("a").f())])
}
pub(super) fn keys(c: &Val) -> Value {
    c.at("m_Curve")
        .list()
        .iter()
        .map(|k| {
            let mut v = vec![num(k.at("time").f()), num(k.at("value").f()), num(k.at("inSlope").f()), num(k.at("outSlope").f())];
            if k.at("weightedMode").i() != 0 {
                v.extend([json!(k.at("weightedMode").i()), num(k.at("inWeight").f()), num(k.at("outWeight").f())]);
            }
            Value::Array(v)
        })
        .collect()
}
/// A number, `{r:[low,high]}`, or a curve `{s,k}` with an optional lower curve `{s2,m}`.
pub(super) fn curve(v: &Val) -> Value {
    let (hi, lo) = (num(v.at("scalar").f()), num(v.at("minScalar").f()));
    match v.at("minMaxState").i() {
        1 => json!({"s": hi, "k": keys(v.at("maxCurve"))}),
        2 => json!({"s": hi, "k": keys(v.at("maxCurve")), "s2": lo, "m": keys(v.at("minCurve"))}),
        3 => json!({ "r": [lo, hi] }),
        _ => hi,
    }
}
pub(super) fn shades(g: &Val) -> Value {
    let (nc, na) = (g.at("m_NumColorKeys").i(), g.at("m_NumAlphaKeys").i());
    let c: Vec<Value> = (0..nc)
        .map(|i| {
            let k = g.at(&format!("key{i}"));
            json!([num(g.at(&format!("ctime{i}")).f() / 65535.0), num(k.at("r").f()), num(k.at("g").f()), num(k.at("b").f())])
        })
        .collect();
    let a: Vec<Value> = (0..na).map(|i| json!([num(g.at(&format!("atime{i}")).f() / 65535.0), num(g.at(&format!("key{i}")).at("a").f())])).collect();
    json!({"c": c, "a": a, "step": g.at("m_Mode").i()})
}
/// A colour `[r,g,b,a]`, two colours, or one or two runs of colours.
pub(super) fn colour(v: &Val) -> Value {
    match v.at("minMaxState").i() {
        1 => json!({ "g": shades(v.at("maxGradient")) }),
        2 => json!({"c": [rgba(v.at("minColor")), rgba(v.at("maxColor"))]}),
        3 => json!({"g": shades(v.at("maxGradient")), "g2": shades(v.at("minGradient"))}),
        4 => json!({"any": shades(v.at("maxGradient"))}),
        _ => rgba(v.at("maxColor")),
    }
}

/// The parts of a particle system that are switched on.
pub(super) fn system(v: &Val, meshes: &mut Meshes) -> Value {
    let mut o = Map::new();
    let set = |o: &mut Map<String, Value>, k: &str, v: Value| {
        o.insert(k.into(), v);
    };
    set(&mut o, "len", num(v.at("lengthInSec").f()));
    set(&mut o, "speed", num(v.at("simulationSpeed").f()));
    set(&mut o, "loop", json!(v.at("looping").i()));
    set(&mut o, "prewarm", json!(v.at("prewarm").i()));
    set(&mut o, "auto", json!(v.at("playOnAwake").i()));
    set(&mut o, "delay", curve(v.at("startDelay")));
    set(&mut o, "world", json!(v.at("moveWithTransform").i()));
    set(&mut o, "scaling", json!(v.at("scalingMode").i()));
    let m = v.at("InitialModule");
    for (k, f) in [("life", "startLifetime"), ("vel", "startSpeed"), ("size", "startSize"), ("rot", "startRotation"), ("grav", "gravityModifier")] {
        set(&mut o, k, curve(m.at(f)));
    }
    set(&mut o, "col", colour(m.at("startColor")));
    set(&mut o, "max", json!(m.at("maxNumParticles").i()));
    set(&mut o, "turn", num(m.at("randomizeRotationDirection").f()));
    if m.at("size3D").yes() {
        set(&mut o, "size3", json!([curve(m.at("startSizeY")), curve(m.at("startSizeZ"))]));
    }
    if m.at("rotation3D").yes() {
        set(&mut o, "rot3", json!([curve(m.at("startRotationX")), curve(m.at("startRotationY"))]));
    }
    let on = |k: &str| Some(v.at(k)).filter(|m| m.at("enabled").yes());
    if let Some(m) = on("EmissionModule") {
        let b: Value = m
            .at("m_Bursts")
            .list()
            .iter()
            .map(|b| {
                json!([num(b.at("time").f()), curve(b.at("countCurve")), b.at("cycleCount").i(), num(b.at("repeatInterval").f()), num(b.at("probability").f())])
            })
            .collect();
        set(&mut o, "emit", json!({"rate": curve(m.at("rateOverTime")), "dist": curve(m.at("rateOverDistance")), "bursts": b}));
    }
    if let Some(m) = on("ShapeModule") {
        let a = m.at("arc");
        let mut s = json!({
            "type": m.at("type").i(), "angle": num(m.at("angle").f()), "length": num(m.at("length").f()), "box": xyz(m.at("boxThickness")),
            "thick": num(m.at("radiusThickness").f()), "donut": num(m.at("donutRadius").f()), "pos": xyz(m.at("m_Position")), "rot": xyz(m.at("m_Rotation")),
            "scale": xyz(m.at("m_Scale")), "align": m.at("alignToDirection").i(), "rdir": num(m.at("randomDirectionAmount").f()),
            "sdir": num(m.at("sphericalDirectionAmount").f()), "rpos": num(m.at("randomPositionAmount").f()), "radius": num(m.at("radius").at("value").f()),
            "arc": [num(a.at("value").f()), a.at("mode").i(), num(a.at("spread").f()), curve(a.at("speed"))],
        });
        if m.at("type").i() == 6 {
            s["tint"] = json!(m.at("m_TextureColorAffectsParticles").i());
            s["mesh"] = json!(meshes.name(m.at("m_Mesh")));
            s["on"] = json!(m.at("placementMode").i());
            s["off"] = num(m.at("m_MeshNormalOffset").f());
        }
        set(&mut o, "shape", s);
    }
    if let Some(m) = on("SizeModule") {
        let c = if m.at("separateAxes").yes() { json!([curve(m.at("curve")), curve(m.at("y")), curve(m.at("z"))]) } else { json!([curve(m.at("curve"))]) };
        set(&mut o, "sizes", c);
    }
    if let Some(m) = on("RotationModule") {
        let c = if m.at("separateAxes").yes() { json!([curve(m.at("curve")), curve(m.at("x")), curve(m.at("y"))]) } else { json!([curve(m.at("curve"))]) };
        set(&mut o, "rots", c);
    }
    if let Some(m) = on("ColorModule") {
        set(&mut o, "cols", colour(m.at("gradient")));
    }
    if let Some(m) = on("UVModule") {
        set(
            &mut o,
            "tiles",
            json!({"x": m.at("tilesX").i(), "y": m.at("tilesY").i(), "row": m.at("animationType").i(), "any": m.at("rowMode").i(), "index": m.at("rowIndex").i(),
                "frame": curve(m.at("frameOverTime")), "start": curve(m.at("startFrame")), "cycles": num(m.at("cycles").f()), "time": m.at("timeMode").i(), "fps": num(m.at("fps").f())}),
        );
    }
    if let Some(m) = on("VelocityModule") {
        let mut s = json!({"v": [curve(m.at("x")), curve(m.at("y")), curve(m.at("z"))], "world": m.at("inWorldSpace").i()});
        s["orbit"] = json!([curve(m.at("orbitalX")), curve(m.at("orbitalY")), curve(m.at("orbitalZ"))]);
        s["off"] = json!([curve(m.at("orbitalOffsetX")), curve(m.at("orbitalOffsetY")), curve(m.at("orbitalOffsetZ"))]);
        s["out"] = curve(m.at("radial"));
        s["times"] = curve(m.at("speedModifier"));
        set(&mut o, "move", s);
    }
    if let Some(m) = on("InheritVelocityModule") {
        set(&mut o, "inherit", json!([m.at("m_Mode").i(), curve(m.at("m_Curve"))]));
    }
    if let Some(m) = on("ForceModule") {
        set(
            &mut o,
            "force",
            json!({"v": [curve(m.at("x")), curve(m.at("y")), curve(m.at("z"))], "world": m.at("inWorldSpace").i(), "any": m.at("randomizePerFrame").i()}),
        );
    }
    if let Some(m) = on("ClampVelocityModule") {
        set(
            &mut o,
            "limit",
            json!({"to": curve(m.at("magnitude")), "dampen": num(m.at("dampen").f()), "drag": curve(m.at("drag")),
                "bysize": m.at("multiplyDragByParticleSize").i(), "byvel": m.at("multiplyDragByParticleVelocity").i()}),
        );
    }
    if let Some(m) = on("NoiseModule") {
        let s = if m.at("separateAxes").yes() {
            json!([curve(m.at("strength")), curve(m.at("strengthY")), curve(m.at("strengthZ"))])
        } else {
            json!([curve(m.at("strength"))])
        };
        set(
            &mut o,
            "noise",
            json!({"by": s, "freq": num(m.at("frequency").f()), "damp": m.at("damping").i(), "octaves": m.at("octaves").i(), "mul": num(m.at("octaveMultiplier").f()),
                "scale": num(m.at("octaveScale").f()), "scroll": curve(m.at("scrollSpeed")), "amount": curve(m.at("positionAmount"))}),
        );
    }
    if let Some(m) = on("TrailModule") {
        set(
            &mut o,
            "trail",
            json!({"mode": m.at("mode").i(), "ratio": num(m.at("ratio").f()), "life": curve(m.at("lifetime")), "gap": num(m.at("minVertexDistance").f()), "world": m.at("worldSpace").i(),
                "die": m.at("dieWithParticles").i(), "bysize": m.at("sizeAffectsWidth").i(), "bylife": m.at("sizeAffectsLifetime").i(), "tint": m.at("inheritParticleColor").i(),
                "cols": colour(m.at("colorOverLifetime")), "along": colour(m.at("colorOverTrail")), "width": curve(m.at("widthOverTrail"))}),
        );
    }
    Value::Object(o)
}

/// Shapes the effects refer to, by record number in the shapes bundle.
#[derive(Default)]
pub(super) struct Meshes {
    pub(super) want: BTreeMap<String, i64>,
}
impl Meshes {
    pub(super) fn name(&mut self, link: &Val) -> String {
        let id = link.link().0;
        let n = if id > 0 && id < 100_000 { format!("std{id}") } else { format!("{:016x}", id as u64) };
        if id != 0 {
            self.want.insert(n.clone(), id);
        }
        n
    }
}

/// Points, picture places and triangles of a shape.
pub(super) fn mesh(v: &Val) -> Result<Value, String> {
    let d = v.at("m_VertexData");
    let n = d.at("m_VertexCount").i() as usize;
    let raw = d.at("m_DataSize").bytes();
    let ch = d.at("m_Channels").list();
    // (halves take two bytes, shares of 255 one, the rest four)
    let size = |c: &Val| (c.at("dimension").i() & 15) as usize * [4, 2, 1].get(c.at("format").i() as usize).copied().unwrap_or(4);
    // Its points can lie in several runs, one after the other.
    let mut runs: Vec<(usize, usize)> = vec![];
    for k in 0..=ch.iter().map(|c| c.at("stream").i()).max().unwrap_or(0) {
        let from = runs.last().map_or(0, |r: &(usize, usize)| (r.0 + n * r.1).div_ceil(16) * 16);
        let each =
            ch.iter().filter(|c| c.at("stream").i() == k && c.at("dimension").i() & 15 > 0).map(|c| c.at("offset").i() as usize + size(c)).max().unwrap_or(0);
        runs.push((from, each.div_ceil(4) * 4));
    }
    let place = |c: &Val, i: usize| {
        let (from, each) = runs[c.at("stream").i() as usize];
        from + i * each + c.at("offset").i() as usize
    };
    let full = runs.last().map_or(0, |r| r.0 + n * r.1);
    let grab = |k: usize, want: usize| -> Vec<Value> {
        let Some(c) = ch.get(k).filter(|c| c.at("dimension").i() & 15 >= want as i64) else { return vec![] };
        let half = c.at("format").i() == 1;
        let mut o = vec![];
        for i in 0..n {
            for j in 0..want {
                let p = place(c, i);
                let f = if half {
                    raw.get(p + j * 2..p + j * 2 + 2).map_or(0.0, |b| from_half(u16::from_le_bytes([b[0], b[1]])))
                } else {
                    raw.get(p + j * 4..p + j * 4 + 4).map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                };
                o.push(num(f));
            }
        }
        o
    };
    let ix = v.at("m_IndexBuffer").bytes();
    let tri: Vec<u32> = if v.at("m_IndexFormat").i() == 0 {
        ix.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32).collect()
    } else {
        ix.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
    };
    if n == 0 || raw.len() < full || tri.iter().any(|&i| i as usize >= n) {
        return Err(format!("{}: shape layout not understood", v.at("m_Name").s()));
    }
    let mut all = json!({"v": grab(0, 3), "n": grab(1, 3), "uv": grab(4, 2), "i": tri});
    // One that hangs on bones, a point on each: the points as the bone sees
    // them, whose they are, and how solid.
    let binds = v.at("m_BindPose").list();
    if let (false, Some(bone)) = (binds.is_empty(), ch.get(13).filter(|c| c.at("dimension").i() & 15 == 1)) {
        let (at, tint) = (&ch[0], &ch[3]);
        let float = |p: usize| raw.get(p..p + 4).map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let (mut points, mut bones, mut solid) = (vec![], vec![], vec![]);
        for i in 0..n {
            let k = raw.get(place(bone, i)).copied().unwrap_or(0) as usize;
            let b = binds.get(k).ok_or("a bone too many")?;
            let q = [0, 4, 8].map(|o| float(place(at, i) + o));
            for row in 0..3 {
                let e = |c: usize| b.at(&format!("e{row}{c}")).f();
                points.push(num(e(0) * q[0] + e(1) * q[1] + e(2) * q[2] + e(3)));
            }
            bones.push(k);
            solid.push(num(if size(tint) == 4 { raw[place(tint, i) + 3] as f32 / 255.0 } else { 1.0 }));
        }
        all["v"] = json!(points);
        all["bone"] = json!(bones);
        all["a"] = json!(solid);
    }
    Ok(all)
}
pub(super) fn from_half(h: u16) -> f32 {
    let (s, e, m) = (h >> 15, (h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = if e == 0 { m / 1024.0 * 2f32.powi(-14) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 {
        -v
    } else {
        v
    }
}

pub fn crc(s: &str) -> u32 {
    let mut c = !0u32;
    for b in s.bytes() {
        c ^= b as u32;
        for _ in 0..8 {
            c = c >> 1 ^ (0xedb8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

/// A clip as tracks: which part, which property, and pieces `[start, a, b, c, d]`
/// of the curve `((a*t + b)*t + c)*t + d` counted from each start.
pub(super) fn clip(v: &Val, paths: &HashMap<u32, usize>, floats: &[&str]) -> Value {
    let m = v.at("m_MuscleClip");
    let c = m.at("m_Clip").at("data");
    let s = c.at("m_StreamedClip");
    let count = s.at("curveCount").i() as usize;
    let fixed: Vec<f32> = c.at("m_ConstantClip").at("data").list().iter().map(|v| v.f()).collect();
    let mut curves: Vec<Vec<Value>> = vec![vec![]; count + fixed.len()];
    let w: Vec<u32> = s.at("data").list().iter().map(|v| v.i() as u32).collect();
    let mut p = 0;
    while p + 1 < w.len() {
        let (t, n) = (f32::from_bits(w[p]), w[p + 1] as usize);
        p += 2;
        for _ in 0..n {
            if p + 5 > w.len() {
                break;
            }
            let k = w[p] as usize;
            let q: Vec<Value> = w[p + 1..p + 5].iter().map(|b| num(f32::from_bits(*b))).collect();
            p += 5;
            if let Some(c) = curves.get_mut(k) {
                let mut piece = vec![num(t)];
                piece.extend(q);
                c.push(Value::Array(piece));
            }
        }
    }
    for (i, f) in fixed.iter().enumerate() {
        curves[count + i] = vec![json!([0, 0, 0, 0, num(*f)])];
    }
    let mut tracks = vec![];
    let mut at = 0;
    for b in v.at("m_ClipBindingConstant").at("genericBindings").list() {
        let (class, attr, custom) = (b.at("typeID").i(), b.at("attribute").i() as u32, b.at("customType").i());
        let n = match (class, attr) {
            (4, 1 | 3 | 4) => 3,
            (4, 2) => 4,
            _ => 1,
        };
        let what = match (class, attr) {
            (4, 1) => "pos".to_string(),
            (4, 2) => "rot".to_string(),
            (4, 3) => "scale".to_string(),
            (4, 4) => "euler".to_string(),
            (1, a) if a == crc("m_IsActive") => "on".to_string(),
            (198, a) if a == crc("simulationSpeed") => "speed".to_string(),
            (212, a) if custom == 0 => ["r", "g", "b", "a"].iter().find(|c| crc(&format!("m_Color.{c}")) == a).map_or(String::new(), |c| format!("col.{c}")),
            (212, _) if custom == 23 => "sprite".to_string(),
            (114, a) => {
                [("backgroundScale", "back.size"), ("backgroundAlpha", "back.cover")].iter().find(|n| crc(n.0) == a).map_or(String::new(), |n| n.1.to_string())
            }
            (_, a) if custom == 22 => floats.iter().find(|f| crc(f) & 0x0fff_ffff == a & 0x0fff_ffff).map_or(String::new(), |f| f.to_string()),
            _ => String::new(),
        };
        if let (Some(&node), false) = (paths.get(&(b.at("path").i() as u32)), what.is_empty()) {
            tracks.push(json!({"node": node, "what": what, "c": curves.get(at..at + n).unwrap_or(&[])}));
        }
        at += n;
    }
    json!({"end": num(m.at("m_StopTime").f()), "loop": m.at("m_LoopTime").i(), "tracks": tracks})
}

pub(super) const FLOATS: &[&str] = &[
    "_FlipX",
    "_GradientTexBlend",
    "_GradientTexSpeed",
    "_AEmission",
    "_AlphaEdgeMax",
    "_AlphaEdgeMin",
    "_AlphaMask",
    "_AlphaReductionLevel",
    "_BaseOffsetX",
    "_BaseOffsetY",
    "_BaseScrollX",
    "_BaseScrollY",
    "_BuiltInTime",
    "_CenterX",
    "_CenterY",
    "_ColorReductionLevel",
    "_Cull",
    "_CutOffThreshold",
    "_DissolveOffset",
    "_Dst",
    "_Edge",
    "_EffectAmount",
    "_ElapsedSec",
    "_Emission",
    "_MOffsetX",
    "_MOffsetY",
    "_MTileX",
    "_MTileY",
    "_MaskScrollX",
    "_MaskScrollY",
    "_NOffsetX",
    "_NOffsetY",
    "_NTileX",
    "_NTileY",
    "_NoiseScale",
    "_NoiseScrollX",
    "_NoiseScrollY",
    "_PixelScale",
    "_Src",
    "_TileX",
    "_TileY",
    "_Transparency",
    "_UVScale",
    "_Whiteness",
];

/// Sheet, part of it, size and pivot.
pub(super) type Cut = (i64, [f32; 4], [f32; 2], [f32; 2]);
