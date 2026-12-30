//! Reads the effect files (made by `import/effects.rs`).
use super::*;

pub(super) fn solid(v: &Value) -> Solid {
    let three = |k: &str| list(&v[k]).chunks_exact(3).map(|c| [f(&c[0]), f(&c[1]), f(&c[2])]).collect::<Vec<V3>>();
    let (p, i) = (three("v"), list(&v["i"]).chunks_exact(3).map(|c| [n(&c[0]) as u32, n(&c[1]) as u32, n(&c[2]) as u32]).collect());
    let mut uv: Vec<[f32; 2]> = list(&v["uv"]).chunks_exact(2).map(|c| [f(&c[0]), f(&c[1])]).collect();
    uv.resize(p.len(), [0.0; 2]);
    let mut nn = three("n");
    nn.resize(p.len(), [0.0, 0.0, 1.0]);
    let mut a: Vec<f32> = list(&v["a"]).iter().map(f).collect();
    a.resize(p.len(), 1.0);
    Solid { a, bone: list(&v["bone"]).iter().map(|b| n(b) as usize).collect(), v: p, n: nn, uv, i }
}
/// The mist's shape (EF_Plane_07_NY), four by four points: in the original's
/// pictures it thins out to nothing over its outer ring, though its file no
/// longer says so.
pub(super) fn misty(id: &str, mut s: Solid) -> Solid {
    if id == "3323dc4657be6426" {
        for (a, uv) in s.a.iter_mut().zip(&s.uv) {
            *a = f32::from(uv.iter().all(|k| (0.2..0.8).contains(k)));
        }
    }
    s
}
/// The plain shapes every copy of the original's engine carries.
pub(super) fn standard(name: &str) -> Solid {
    if name == "std10207" {
        // a ball half a unit in radius
        let (rows, cols) = (10usize, 16usize);
        let (mut v, mut uv, mut i) = (vec![], vec![], vec![]);
        for r in 0..=rows {
            for c in 0..=cols {
                let (a, b) = (r as f32 / rows as f32, c as f32 / cols as f32);
                let (s, y) = (a * std::f32::consts::PI).sin_cos();
                let (z, x) = (b * std::f32::consts::TAU).sin_cos();
                v.push([x * s * 0.5, -y * 0.5, z * s * 0.5]);
                uv.push([b, a]);
                if r < rows && c < cols {
                    let k = (r * (cols + 1) + c) as u32;
                    let d = cols as u32 + 1;
                    i.push([k, k + d, k + 1]);
                    i.push([k + 1, k + d, k + d + 1]);
                }
            }
        }
        let n = v.iter().map(|p| unit(*p)).collect();
        return Solid { a: vec![1.0; v.len()], bone: vec![], v, n, uv, i };
    }
    Solid {
        bone: vec![],
        v: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]],
        n: vec![[0.0, 0.0, -1.0]; 4],
        uv: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        a: vec![1.0; 4],
        i: vec![[0, 3, 1], [3, 0, 2]],
    }
}

pub(super) fn system(v: &Value, shape_of: &mut dyn FnMut(&str) -> Arc<Solid>) -> System {
    let e = &v["emit"];
    let opt = |k: &str| v.get(k).filter(|v| !v.is_null());
    let deg = |v: &Value| euler(mul(v3(v), std::f32::consts::PI / 180.0));
    System {
        len: f(&v["len"]).max(0.01),
        speed: f(&v["speed"]),
        again: n(&v["loop"]) != 0,
        prewarm: n(&v["prewarm"]) != 0,
        delay: curve(&v["delay"]),
        world: n(&v["world"]) == 1,
        own_scale: n(&v["scaling"]) == 1,
        life: curve(&v["life"]),
        vel: curve(&v["vel"]),
        size: curve(&v["size"]),
        size3: curves(&v["size3"]),
        rot: curve(&v["rot"]),
        rot3: curves(&v["rot3"]),
        turn: f(&v["turn"]),
        grav: curve(&v["grav"]),
        col: colour(&v["col"]),
        max: n(&v["max"]).clamp(0, 1000) as usize,
        rate: curve(&e["rate"]),
        dist: curve(&e["dist"]),
        bursts: list(&e["bursts"])
            .iter()
            .map(|b| Burst { time: f(&b[0]), count: curve(&b[1]), cycles: n(&b[2]), gap: f(&b[3]).max(0.01), chance: f(&b[4]) })
            .collect(),
        emits: e.is_object(),
        shape: opt("shape").map(|s| Shape {
            kind: n(&s["type"]),
            angle: f(&s["angle"]).to_radians().clamp(0.0, 1.55),
            length: f(&s["length"]),
            thick: f(&s["thick"]).clamp(0.0, 1.0),
            donut: f(&s["donut"]),
            radius: f(&s["radius"]),
            pos: v3(&s["pos"]),
            rot: deg(&s["rot"]),
            scale: v3(&s["scale"]),
            align: n(&s["align"]) != 0,
            any: f(&s["rdir"]),
            round: f(&s["sdir"]),
            jitter: f(&s["rpos"]),
            arc: f(&s["arc"][0]).to_radians(),
            arc_mode: n(&s["arc"][1]),
            arc_speed: curve(&s["arc"][3]),
            mesh: s["mesh"].as_str().map(&mut *shape_of),
            on: n(&s["on"]),
            tint: n(&s["tint"]) != 0,
        }),
        sizes: curves(&v["sizes"]),
        rots: curves(&v["rots"]),
        cols: opt("cols").map(colour),
        tiles: opt("tiles").map(|t| Tiles {
            x: n(&t["x"]).max(1),
            y: n(&t["y"]).max(1),
            row: n(&t["row"]) == 1,
            any: n(&t["any"]) == 1,
            index: n(&t["index"]),
            frame: curve(&t["frame"]),
            start: curve(&t["start"]),
            cycles: f(&t["cycles"]),
            fps: (n(&t["time"]) == 2).then(|| f(&t["fps"])),
            cells: list(&t["cells"]).iter().map(|c| n(c) as usize).collect(),
        }),
        moves: opt("move").map(|m| {
            let (orbit, out, times) = (curves(&m["orbit"]), curve(&m["out"]), curve(&m["times"]));
            let spins = orbit.iter().any(|c| !c.is(0.0)) || !out.is(0.0);
            Move { v: curves(&m["v"]), world: n(&m["world"]) == 1, orbit, off: curves(&m["off"]), out, times, spins }
        }),
        inherit: opt("inherit").map(|m| curve(&m[1])),
        force: opt("force").map(|m| curves(&m["v"])).unwrap_or_default(),
        force_world: opt("force").is_some_and(|m| n(&m["world"]) == 1),
        limit: opt("limit").map(|m| Limit {
            to: curve(&m["to"]),
            dampen: f(&m["dampen"]).clamp(0.0, 1.0),
            drag: curve(&m["drag"]),
            by_size: n(&m["bysize"]) == 1,
            by_speed: n(&m["byvel"]) == 1,
        }),
        noise: opt("noise").map(|m| Noise {
            by: curves(&m["by"]),
            freq: f(&m["freq"]).max(0.001),
            octaves: n(&m["octaves"]).clamp(1, 4),
            mul: f(&m["mul"]),
            scale: f(&m["scale"]),
            scroll: curve(&m["scroll"]),
            amount: curve(&m["amount"]),
        }),
        trail: opt("trail").map(|m| Trail {
            joined: n(&m["mode"]) == 1,
            world: n(&m["world"]) == 1,
            ratio: f(&m["ratio"]),
            life: curve(&m["life"]),
            gap: f(&m["gap"]),
            die: n(&m["die"]) == 1,
            by_size: n(&m["bysize"]) == 1,
            tint: n(&m["tint"]) == 1,
            cols: colour(&m["cols"]),
            along: colour(&m["along"]),
            width: curve(&m["width"]),
        }),
        subs: list(&v["subs"]).iter().map(|s| (n(&s[0]) as usize, n(&s[1]), n(&s[2]), f(&s[3]))).collect(),
    }
}

/// Pictures and shapes shared by all effects, read once.
pub struct Store {
    pub(super) dir: std::path::PathBuf,
    pub(super) modes: HashMap<String, (bool, [u8; 2])>,
    pub(super) shapes: Value,
    pub(super) solids: HashMap<String, Arc<Solid>>,
    pub(super) ready: HashMap<String, Option<Arc<Effect>>>,
    pub(super) order: Vec<String>,
}
pub(super) fn go(g: &Value) -> Go {
    let two = |k: &str| [f(&g[k][0]), f(&g[k][1])];
    Go {
        x: keys(&g["x"]),
        y: keys(&g["y"]),
        from: n(&g["from"]),
        to: n(&g["to"]),
        a: two("a"),
        b: two("b"),
        a2: two("a2"),
        b2: two("b2"),
        high: f(&g["high"]),
        spot: n(&g["at"]),
    }
}
pub fn wave(w: &Value) -> Wave {
    Wave { far: [f(&w["far"][0]), f(&w["far"][1])], often: f(&w["often"]), speed: f(&w["speed"]) }
}
/// What an effect does to those it hits, or to the whole picture.
pub(super) fn react(r: &Value, melts: &HashMap<String, Arc<Tex>>) -> React {
    let c = &r["fly"];
    React {
        kind: n(&r["type"]),
        delay: f(&r["delay"]),
        time: f(&r["time"]),
        fade: keys(&r["fade"]),
        again: n(&r["again"]) == 1,
        who: n(&r["who"]),
        tint: shades(&r["tint"]),
        weight: f(&r["weight"]),
        c1: v4(&r["c1"]),
        c2: v4(&r["c2"]),
        cweight: f(&r["cweight"]),
        cspeed: f(&r["cspeed"]),
        shake: n(&r["shake"]),
        each: f(&r["each"]),
        fly: c.is_object().then(|| Fly {
            x: keys(&c["x"]),
            y: keys(&c["y"]),
            from: n(&c["from"]),
            to: n(&c["to"]),
            node: n(&c["node"]) as usize,
            off: [0, 1].map(|k| [f(&c["off"][k][0]), f(&c["off"][k][1]), 0.0]),
            turns: n(&c["turn"]) == 1,
        }),
        keep: n(&r["keep"]) == 1,
        melt: r["melt"][0].as_str().and_then(|n| melts.get(n)).map(|t| (t.clone(), keys(&r["melt"][1]))),
        make: r["make"]["node"].as_u64().map(|node| {
            let seat = |s: &Value| Seat { at: n(&s["at"]), pos: v3(&s["pos"]), rot: v3(&s["rot"]), scale: v3(&s["scale"]) };
            let m = &r["make"];
            Make {
                node: node as usize,
                hold: m["hold"].as_i64().map(|h| h == 0),
                seat: seat(m),
                own: list(&m["own"]).iter().map(|o| (n(&o["cid"]), seat(o))).collect(),
            }
        }),
        sway: r["sway"].is_object().then(|| (keys(&r["sway"]["x"]), keys(&r["sway"]["y"]), [f(&r["sway"]["far"][0]), f(&r["sway"]["far"][1])])),
        pose: r["pose"].is_array().then(|| (n(&r["pose"][0]).max(0) as usize, n(&r["pose"][1]) == 1)),
        go: r["go"].is_object().then(|| go(&r["go"])),
        deep: r["deep"].as_f64().map(|d| d as f32),
        wave: r["wave"].is_object().then(|| wave(&r["wave"])),
        cut: r["cut"].is_array().then(|| (f(&r["cut"][0]), f(&r["cut"][1]))),
        film: r["film"]["pic"].as_str().and_then(|p| melts.get(p)).map(|pic| {
            let m = &r["film"];
            Film { pic: pic.clone(), by: f(&m["by"]), scroll: [f(&m["scroll"][0]), f(&m["scroll"][1])], wave: wave(&m["wave"]), col: v4(&m["col"]) }
        }),
        trail: r["trail"].is_array().then(|| std::array::from_fn(|i| f(&r["trail"][i]))),
        name: r["name"].as_str().unwrap_or("").to_string(),
        dives: list(&r["dives"]).iter().map(|d| (f(&d["delay"]), f(&d["time"]), go(d))).collect(),
        dice: r["dice"].is_array().then(|| (n(&r["dice"][0]).max(0) as usize, list(&r["dice"][1]).iter().map(|c| c.as_u64().map(|c| c as usize)).collect())),
        ground: r["ground"].as_i64().map(|g| g as i32),
        part: r["part"].as_u64().map(|p| p as usize),
        blades: list(&r["blades"]).iter().map(|b| b.as_u64().map(|b| b as usize)).collect(),
        whirl: r["whirl"].is_array().then(|| f(&r["whirl"][0])),
    }
}

impl Store {
    pub fn new(root: &Path) -> Store {
        let dir = root.join("effect");
        let mut modes = HashMap::new();
        for l in std::fs::read_to_string(dir.join("pictures.csv")).unwrap_or_default().lines() {
            let p: Vec<&str> = l.split(',').collect();
            if let [name, filter, u, v] = p[..] {
                modes.insert(name.to_string(), (filter != "0", [u.parse().unwrap_or(0), v.parse().unwrap_or(0)]));
            }
        }
        let shapes = std::fs::read(dir.join("shapes.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        Store { dir, modes, shapes, solids: HashMap::new(), ready: HashMap::new(), order: vec![] }
    }
    pub fn path(&self, name: &str) -> std::path::PathBuf {
        self.dir.join(format!("{name}.json"))
    }
    pub fn get(&mut self, name: &str) -> Option<Arc<Effect>> {
        crate::base::pace::effect(name);
        if let Some(e) = self.ready.get(name) {
            return e.clone();
        }
        // A small handheld keeps only the most recent ones.
        if self.order.len() >= 24 {
            let old = self.order.remove(0);
            self.ready.remove(&old);
        }
        let e = self.read(name).map(Arc::new);
        self.ready.insert(name.to_string(), e.clone());
        self.order.push(name.to_string());
        e
    }
    pub(super) fn read(&mut self, name: &str) -> Option<Effect> {
        let v: Value = serde_json::from_slice(&std::fs::read(crate::base::games::resolve(&self.path(name))).ok()?).ok()?;
        let looks: Vec<Look> = {
            let mut raw: HashMap<String, Option<Arc<Tex>>> = HashMap::new();
            list(&v["mats"]).iter().map(|m| Look::read(m, &mut |n, bake| self.tex(&mut raw, n, bake))).collect()
        };
        let mut melts: HashMap<String, Arc<Tex>> = HashMap::new();
        for r in list(&v["nodes"]).iter().flat_map(|x| list(&x["react"])) {
            if let Some((n, t)) = r["melt"][0].as_str().or(r["film"]["pic"].as_str()).and_then(|n| Some((n, self.tex(&mut HashMap::new(), n, None)?))) {
                melts.insert(n.to_string(), t);
            }
        }
        let cells: Vec<Cell> = {
            let mut raw = HashMap::new();
            list(&v["cells"])
                .iter()
                .map(|c| {
                    let name = c[0].as_str().unwrap_or("").to_string();
                    let tex = self.tex(&mut raw, &name, None).unwrap_or_else(|| Arc::new(Tex::of(&crate::draw::gfx::Img::new(1, 1))));
                    Cell { name, tex, at: v4(&c[1]), size: [f(&c[2][0]), f(&c[2][1])], pivot: [f(&c[3][0]), f(&c[3][1])] }
                })
                .collect()
        };
        let (shapes, solids, own) = (&self.shapes, &mut self.solids, &v["shapes"]);
        let mut shape_of = |k: &str| {
            solids
                .entry(k.to_string())
                .or_insert_with(|| {
                    Arc::new(if k.starts_with("std") {
                        standard(k)
                    } else if own[k].is_object() {
                        solid(&own[k])
                    } else {
                        misty(k, solid(&shapes[k]))
                    })
                })
                .clone()
        };
        let mats = |v: &Value| list(v).iter().map(|m| m.as_u64().map(|m| m as usize)).collect::<Vec<_>>();
        let mut nodes: Vec<Node> = vec![];
        let mut reacts = vec![];
        for x in list(&v["nodes"]) {
            for r in list(&x["react"]) {
                reacts.push(react(r, &melts));
            }
            let d = x.get("draw").filter(|d| n(&d["on"]) == 1);
            let mesh = x["mesh"].as_str().map(&mut shape_of);
            nodes.push(Node {
                name: x["name"].as_str().unwrap_or("").to_string(),
                up: n(&x["up"]),
                on: n(&x["on"]) == 1,
                pos: v3(&x["pos"]),
                rot: v4(&x["rot"]),
                scale: v3(&x["scale"]),
                ps: x.get("ps").map(|p| system(p, &mut shape_of)),
                is_sub: false,
                draw: d.map(|d| Draw {
                    mode: n(&d["mode"]),
                    mats: mats(&d["mats"]),
                    order: n(&d["order"]),
                    fudge: f(&d["fudge"]),
                    sort: n(&d["sort"]),
                    align: n(&d["align"]),
                    vscale: f(&d["vscale"]),
                    lscale: f(&d["lscale"]),
                    pivot: v3(&d["pivot"]),
                    flip: [f(&d["flip"][0]) > 0.5, f(&d["flip"][1]) > 0.5],
                    max: f(&d["maxsize"]),
                    meshes: list(&d["meshes"]).iter().filter_map(|m| m.as_str()).map(&mut shape_of).collect(),
                }),
                solid: mesh.zip(x.get("solid").filter(|s| n(&s["on"]) == 1)).and_then(|(m, s)| Some((m, mats(&s["mats"]).first().copied()??, n(&s["order"])))),
                bones: list(&x["bones"]).iter().map(|b| n(b) as usize).collect(),
                ribbon: x.get("ribbon").filter(|r| n(&r["on"]) == 1).map(|r| Ribbon {
                    mat: mats(&r["mats"]).first().copied().flatten(),
                    order: n(&r["order"]),
                    life: f(&r["life"]),
                    gap: f(&r["gap"]),
                    width: curve(&r["width"]),
                    cols: colour(&r["cols"]),
                }),
                place: x.get("place").map(|p| Place {
                    kind: n(&p["use"]),
                    layer: n(&p["layer"]).clamp(0, 4) as usize,
                    at: n(&p["at"]),
                    delay: f(&p["delay"]),
                    once: n(&p["once"]) == 1,
                    big: n(&p["big"]) == 1,
                }),
                clip: x.get("clip").map(|c| Clip {
                    end: f(&c["end"]),
                    again: n(&c["loop"]) == 1,
                    tracks: list(&c["tracks"])
                        .iter()
                        .map(|t| Track {
                            node: n(&t["node"]) as usize,
                            what: t["what"].as_str().unwrap_or("").to_string(),
                            c: list(&t["c"]).iter().map(|c| list(c).iter().map(|p| [f(&p[0]), f(&p[1]), f(&p[2]), f(&p[3]), f(&p[4])]).collect()).collect(),
                        })
                        .collect(),
                }),
                flat: x.get("flat").filter(|s| n(&s["on"]) == 1 && s["mat"].is_u64()).map(|s| Flat {
                    mat: n(&s["mat"]) as usize,
                    order: n(&s["order"]),
                    col: v4(&s["col"]),
                    size: s["pic"].is_array().then(|| [f(&s["pic"][1]), f(&s["pic"][2])]),
                    cell: s["cell"].as_u64().map(|c| c as usize),
                    flip: [n(&s["flip"][0]) == 1, n(&s["flip"][1]) == 1],
                }),
                end: 0,
            });
        }
        // Nodes follow their parents, so everything below one is a run of them.
        for i in (0..nodes.len()).rev() {
            let mut e = i + 1;
            while e < nodes.len() && nodes[e].up >= i as i32 {
                e = nodes[e].end.max(e + 1);
            }
            nodes[i].end = e;
        }
        let subs: Vec<usize> = nodes.iter().filter_map(|x| x.ps.as_ref()).flat_map(|p| p.subs.iter().map(|s| s.0)).collect();
        for s in subs {
            if let Some(x) = nodes.get_mut(s) {
                x.is_sub = true;
            }
        }
        let reach = list(&v["nodes"]).iter().map(|x| f(&x["ortho"])).fold(0.0, f32::max);
        let raw = list(&v["nodes"]);
        let cam_z = raw.iter().position(|x| f(&x["ortho"]) > 0.0).map(|mut i| {
            // (counted like the parts' own places: from the outermost node, not with it)
            let mut z = 0.0;
            for _ in 0..64 {
                z += f(&raw[i]["pos"][2]);
                match raw[i]["up"].as_i64() {
                    Some(u) if u > 0 && (u as usize) < raw.len() => i = u as usize,
                    _ => break,
                }
            }
            z
        });
        Some(Effect { nodes, looks, reacts, cells, reach, cam_z })
    }
    pub(super) fn tex(&self, raw: &mut HashMap<String, Option<Arc<Tex>>>, name: &str, bake: Option<&dyn Fn([u8; 4]) -> [u8; 4]>) -> Option<Arc<Tex>> {
        let (smooth, wrap) = self.modes.get(name).copied().unwrap_or((true, [0, 0]));
        let file = self.dir.join(format!("{name}.png"));
        match bake {
            Some(b) => Tex::load(&file, smooth, wrap, b).map(Arc::new),
            None => raw.entry(name.to_string()).or_insert_with(|| Tex::load(&file, smooth, wrap, &|c| c).map(Arc::new)).clone(),
        }
    }
}
pub type Shared = Arc<Mutex<Store>>;
