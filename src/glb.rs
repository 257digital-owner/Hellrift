//! Reads GLB files: just enough of the format for solid models with plain or painted surfaces.

use macroquad::prelude::*;

/// A value in a JSON text.
pub enum Json {
    Nothing,
    Yes(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

impl Json {
    pub fn read(text: &str) -> Option<Self> {
        let mut r = Reader { b: text.as_bytes(), at: 0 };
        r.value()
    }
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Map(m) => m.iter().find(|e| e.0 == key).map_or(&Json::Nothing, |e| &e.1),
            _ => &Json::Nothing,
        }
    }
    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self { l } else { &[] }
    }
    pub fn item(&self, i: usize) -> &Json {
        self.list().get(i).unwrap_or(&Json::Nothing)
    }
    pub fn number(&self) -> Option<f32> {
        if let Json::Number(n) = self { Some(*n as f32) } else { None }
    }
    pub fn index(&self) -> Option<usize> {
        if let Json::Number(n) = self { (*n >= 0.0).then_some(*n as usize) } else { None }
    }
    pub fn text(&self) -> &str {
        if let Json::Text(t) = self { t } else { "" }
    }
    pub fn yes(&self) -> bool {
        matches!(self, Json::Yes(true))
    }
    fn numbers<const N: usize>(&self, usual: [f32; N]) -> [f32; N] {
        let mut out = usual;
        for (o, n) in out.iter_mut().zip(self.list()) {
            *o = n.number().unwrap_or(*o);
        }
        out
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.b.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
        self.b.get(self.at).copied()
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.at..].starts_with(w.as_bytes()).then(|| {
            self.at += w.len();
            v
        })
    }
    fn string(&mut self) -> Option<String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            match *self.b.get(self.at)? {
                b'"' => {
                    self.at += 1;
                    return String::from_utf8(out).ok();
                }
                b'\\' => {
                    let c = *self.b.get(self.at + 1)?;
                    self.at += 2;
                    match c {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let code = u32::from_str_radix(std::str::from_utf8(self.b.get(self.at..self.at + 4)?).ok()?, 16).ok()?;
                            self.at += 4;
                            out.extend(char::from_u32(code).unwrap_or('?').to_string().bytes());
                        }
                        c => out.push(c),
                    }
                }
                c => {
                    out.push(c);
                    self.at += 1;
                }
            }
        }
    }
    fn value(&mut self) -> Option<Json> {
        match self.peek()? {
            b'{' => {
                self.at += 1;
                let mut m = Vec::new();
                loop {
                    match self.peek()? {
                        b'}' => break,
                        b',' => self.at += 1,
                        b'"' => {
                            let key = self.string()?;
                            if self.peek()? != b':' {
                                return None;
                            }
                            self.at += 1;
                            m.push((key, self.value()?));
                        }
                        _ => return None,
                    }
                }
                self.at += 1;
                Some(Json::Map(m))
            }
            b'[' => {
                self.at += 1;
                let mut l = Vec::new();
                loop {
                    match self.peek()? {
                        b']' => break,
                        b',' => self.at += 1,
                        _ => l.push(self.value()?),
                    }
                }
                self.at += 1;
                Some(Json::List(l))
            }
            b'"' => self.string().map(Json::Text),
            b't' => self.word("true", Json::Yes(true)),
            b'f' => self.word("false", Json::Yes(false)),
            b'n' => self.word("null", Json::Nothing),
            _ => {
                let from = self.at;
                while self.b.get(self.at).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.at += 1;
                }
                std::str::from_utf8(&self.b[from..self.at]).ok()?.parse().ok().map(Json::Number)
            }
        }
    }
}

pub type V = [f32; 3];
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A place and a turn: the three directions of a part, and where it sits.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: V,
    pub y: V,
    pub z: V,
    pub at: V,
}

impl Place {
    pub const HERE: Self = Self { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], at: [0.0; 3] };

    pub fn way(&self, p: V) -> V {
        std::array::from_fn(|i| self.x[i] * p[0] + self.y[i] * p[1] + self.z[i] * p[2])
    }
    pub fn point(&self, p: V) -> V {
        add(self.way(p), self.at)
    }
    /// First `inner`, then this.
    pub fn then(&self, inner: &Self) -> Self {
        Self { x: self.way(inner.x), y: self.way(inner.y), z: self.way(inner.z), at: self.point(inner.at) }
    }
    /// Turns by these angles about the x, y and z axes, z first, holding `about` still.
    pub fn turn([ax, ay, az]: V, about: V) -> Self {
        let ((sx, cx), (sy, cy), (sz, cz)) = (ax.sin_cos(), ay.sin_cos(), az.sin_cos());
        let mut p = Self {
            x: [cy * cz, sx * sy * cz + cx * sz, sx * sz - cx * sy * cz],
            y: [-cy * sz, cx * cz - sx * sy * sz, cx * sy * sz + sx * cz],
            z: [sy, -sx * cy, cx * cy],
            at: [0.0; 3],
        };
        p.at = sub(about, p.way(about));
        p
    }
    fn of(node: &Json) -> Self {
        if let l @ [_, ..] = node.get("matrix").list() {
            let n = |i: usize| l.get(i).and_then(Json::number).unwrap_or(0.0);
            return Self { x: [n(0), n(1), n(2)], y: [n(4), n(5), n(6)], z: [n(8), n(9), n(10)], at: [n(12), n(13), n(14)] };
        }
        let [x, y, z, w] = node.get("rotation").numbers([0.0, 0.0, 0.0, 1.0]);
        let [a, b, c] = node.get("scale").numbers([1.0; 3]);
        Self {
            x: [(1.0 - 2.0 * (y * y + z * z)) * a, 2.0 * (x * y + z * w) * a, 2.0 * (x * z - y * w) * a],
            y: [2.0 * (x * y - z * w) * b, (1.0 - 2.0 * (x * x + z * z)) * b, 2.0 * (y * z + x * w) * b],
            z: [2.0 * (x * z + y * w) * c, 2.0 * (y * z - x * w) * c, (1.0 - 2.0 * (x * x + y * y)) * c],
            at: node.get("translation").numbers([0.0; 3]),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Corner {
    pub at: V,
    pub normal: V,
    pub uv: Vec2,
}

/// A mesh with one surface, where it stands in the whole model.
pub struct Piece {
    pub corners: Vec<Corner>,
    pub faces: Vec<[u16; 3]>,
    pub glow: f32,
    /// Paint of its own, which no dye reaches: faces, hair and boots.
    pub own: bool,
    /// For each corner of a jointed skin, the joints that carry it and how much each does.
    pub binds: Vec<[(u8, f32); 4]>,
}

pub struct Glb {
    pub pieces: Vec<Piece>,
    pub painting: Option<Vec<u8>>,
    /// The joints of a skin: the name of each and where it is.
    pub joints: Vec<(String, V)>,
    /// For each joint, the name of the one it hangs from.
    pub hangs: Vec<String>,
}

struct File<'a> {
    json: Json,
    bin: &'a [u8],
}

impl File<'_> {
    fn view(&self, i: usize) -> Option<(&[u8], usize)> {
        let v = self.json.get("bufferViews").item(i);
        let (from, n) = (v.get("byteOffset").index().unwrap_or(0), v.get("byteLength").index()?);
        Some((self.bin.get(from..from + n)?, v.get("byteStride").index().unwrap_or(0)))
    }
    /// Reads a table of numbers with `N` in each row.
    fn table<const N: usize>(&self, accessor: &Json) -> Option<Vec<[f32; N]>> {
        let a = self.json.get("accessors").item(accessor.index()?);
        let (bytes, stride) = self.view(a.get("bufferView").index()?)?;
        let (from, n) = (a.get("byteOffset").index().unwrap_or(0), a.get("count").index()?);
        let whole = a.get("normalized").yes();
        let kind = a.get("componentType").index()?;
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
        let stride = if stride == 0 { size * N } else { stride };
        let one = |at: usize| -> Option<f32> {
            let b = bytes.get(at..at + size)?;
            let share = |v: f32, most: f32| if whole { (v / most).max(-1.0) } else { v };
            Some(match kind {
                5120 => share(f32::from(b[0] as i8), 127.0),
                5121 => share(f32::from(b[0]), 255.0),
                5122 => share(f32::from(i16::from_le_bytes([b[0], b[1]])), 32767.0),
                5123 => share(f32::from(u16::from_le_bytes([b[0], b[1]])), 65535.0),
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            })
        };
        (0..n).map(|row| {
            let mut out = [0.0; N];
            for (k, o) in out.iter_mut().enumerate() {
                *o = one(from + row * stride + k * size)?;
            }
            Some(out)
        }).collect()
    }

    fn walk(&self, node: usize, over: &Place, out: &mut Vec<Piece>) -> Option<()> {
        let n = self.json.get("nodes").item(node);
        let here = over.then(&Place::of(n));
        if let Some(m) = n.get("mesh").index() {
            for p in self.json.get("meshes").item(m).get("primitives").list() {
                out.push(self.piece(p, &here)?);
            }
        }
        for c in n.get("children").list() {
            self.walk(c.index()?, &here, out)?;
        }
        Some(())
    }

    fn piece(&self, p: &Json, here: &Place) -> Option<Piece> {
        let a = p.get("attributes");
        let at = self.table::<3>(a.get("POSITION"))?;
        let normals = self.table::<3>(a.get("NORMAL"))?;
        let uv = self.table::<2>(a.get("TEXCOORD_0"));
        // Normals turn with the part but shrink where it is stretched.
        let flat = |v: V| dot(v, v).max(1e-12);
        let skew = Place { x: here.x.map(|c| c / flat(here.x)), y: here.y.map(|c| c / flat(here.y)), z: here.z.map(|c| c / flat(here.z)), at: [0.0; 3] };
        let corners = at.iter().zip(&normals).enumerate().map(|(i, (p, n))| {
            let n = skew.way(*n);
            let l = dot(n, n).sqrt().max(1e-9);
            Corner { at: here.point(*p), normal: n.map(|c| c / l), uv: uv.as_ref().and_then(|u| u.get(i)).map_or(Vec2::ZERO, |u| vec2(u[0], u[1])) }
        }).collect::<Vec<_>>();
        let index: Vec<u16> = match self.table::<1>(p.get("indices")) {
            Some(t) => t.iter().map(|i| i[0] as u16).collect(),
            None => (0..corners.len() as u16).collect(),
        };
        let faces: Vec<[u16; 3]> = index.chunks_exact(3).map(|f| [f[0], f[1], f[2]]).collect();
        if corners.len() > usize::from(u16::MAX) || faces.iter().flatten().any(|i| usize::from(*i) >= corners.len()) {
            return None;
        }
        let m = self.json.get("materials").item(p.get("material").index().unwrap_or(usize::MAX));
        let light = m.get("emissiveFactor").numbers([0.0; 3]);
        Some(Piece {
            corners,
            faces,
            own: m.get("name").text() == "own",
            glow: light.iter().fold(0.0, |a: f32, b| a.max(*b)).min(1.0),
            binds: match (self.table::<4>(a.get("JOINTS_0")), self.table::<4>(a.get("WEIGHTS_0"))) {
                (Some(j), Some(w)) => j.iter().zip(&w).map(|(j, w)| std::array::from_fn(|i| (j[i] as u8, w[i]))).collect(),
                _ => Vec::new(),
            },
        })
    }
}

impl Glb {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let word = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        if word(0)? != 0x4654_6C67 {
            return None;
        }
        let n = word(12)?;
        let json = Json::read(std::str::from_utf8(bytes.get(20..20 + n)?).ok()?)?;
        let file = File { json, bin: bytes.get(28 + n..)? };
        let scene = file.json.get("scene").index().unwrap_or(0);
        let mut pieces = Vec::new();
        for r in file.json.get("scenes").item(scene).get("nodes").list() {
            file.walk(r.index()?, &Place::HERE, &mut pieces)?;
        }
        let painting = file.json.get("images").item(0).get("bufferView").index().and_then(|i| file.view(i)).map(|v| v.0.to_vec());
        let skin = file.json.get("skins").item(0);
        let undo = file.table::<16>(skin.get("inverseBindMatrices")).unwrap_or_default();
        let joints = skin.get("joints").list().iter().zip(&undo).filter_map(|(n, m)| {
            let name = file.json.get("nodes").item(n.index()?).get("name").text().to_owned();
            Some((name, [-m[12], -m[13], -m[14]]))
        }).collect();
        let nodes = file.json.get("nodes");
        let hangs = skin.get("joints").list().iter().map(|n| {
            let up = nodes.list().iter().find(|p| p.get("children").list().iter().any(|c| c.index() == n.index()));
            up.map_or(String::new(), |p| p.get("name").text().to_owned())
        }).collect();
        Some(Self { pieces, painting, joints, hangs })
    }
}
