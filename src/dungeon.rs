//! Draws a floor of the Rift: slabs, carpets, pools, walls and everything that hangs on them.

use macroquad::prelude::{Color, Vec2, Vec4, WHITE, screen_height, screen_width, vec2, vec4};

use crate::art::{Depth, alpha, decal, fire, glow, hash, noise, patch, scale, stamp, unit, Art, Batch, Ink, Region, draw_line, draw_rectangle, draw_triangle, BUBBLE, EMBER, GLOW, LEAF, MIST, RUNE, SHAFT, WISP};
use crate::gpu::{Light, LAMPS};
use crate::map::{Edge, Map, LOW, REPEAT, SLAB, TALL};
use crate::zones::{theme, Liquid, Zone};

/// Slight vertical squash = cheap isometric feel without breaking WASD.
pub const SQUASH: f32 = 0.82;

/// The part of the world the camera can see.
pub struct View {
    pub cam: Vec2,
    pub min: Vec2,
    pub max: Vec2,
    pub time: f32,
    /// How quickly things grow smaller with distance up the screen, for each pixel.
    pub tilt: f32,
    /// How much smaller than life the world is shown, for a camera further back than the picture is
    /// wide: 1 or below.
    pub scale: f32,
}

/// How much smaller the floor is at the top edge of the shown picture than in its middle.
const DEPTH: f32 = 0.44;

impl View {
    pub fn new(cam: Vec2, time: f32) -> Self {
        Self::tilted(cam, time, 1.0, 1.0)
    }
    /// A view leaning back by a share of the usual, 0 to 1, of a world shown at a scale.
    pub fn tilted(cam: Vec2, time: f32, share: f32, scale: f32) -> Self {
        let tilt = DEPTH * share * 2.0 * crate::mirror::closeness() / screen_height();
        let mut v = Self { cam, min: cam, max: cam, time, tilt, scale };
        let (sw, sh) = (screen_width(), screen_height());
        let (far, near) = (v.world(vec2(sw, 0.0)), v.world(vec2(sw, sh)));
        let half = far.x.max(near.x) - cam.x;
        v.min = vec2(cam.x - half, far.y);
        v.max = vec2(cam.x + half, near.y);
        v
    }
    pub fn sees(&self, p: Vec2, pad: f32) -> bool {
        p.x > self.min.x - pad && p.x < self.max.x + pad && p.y > self.min.y - pad && p.y < self.max.y + pad
    }
    pub fn screen(&self, p: Vec2) -> Vec2 {
        let d = (p - self.cam) * self.scale;
        let y = d.y * SQUASH;
        vec2(screen_width() / 2.0, screen_height() / 2.0) + vec2(d.x, y) / (1.0 - y * self.tilt).max(0.3)
    }
    pub fn world(&self, s: Vec2) -> Vec2 {
        let d = s - vec2(screen_width() / 2.0, screen_height() / 2.0);
        let y = d.y / (1.0 + d.y * self.tilt).max(0.3);
        self.cam + vec2(d.x * (1.0 - y * self.tilt), y / SQUASH) / self.scale
    }
    /// The eye, as the brushes and shaders need it.
    pub fn depth(&self) -> Depth {
        Depth { mid: vec2(screen_width() / 2.0, screen_height() / 2.0), tilt: self.tilt, scale: self.scale }
    }
    /// The place on the screen `h` above a point of the floor.
    pub fn above(&self, p: Vec2, h: f32) -> Vec2 {
        self.depth().raise(self.screen(p), h)
    }
}

/// Every light near the view this frame.
pub struct Lights<'a> {
    pub list: Vec<Light>,
    map: &'a Map,
}

impl<'a> Lights<'a> {
    pub fn new(map: &'a Map) -> Self {
        Self { list: Vec::new(), map }
    }
    /// A light at about head height that casts no shadows: spells, loot and the like.
    pub fn add(&mut self, pos: Vec2, color: Color, radius: f32) {
        self.list.push(Light { pos, high: 46.0, color, radius, shadow: false });
    }
    /// A light that walls and pillars block.
    pub fn lamp(&mut self, pos: Vec2, high: f32, color: Color, radius: f32) {
        self.list.push(Light { pos, high, color, radius, shadow: true });
    }

    /// Keeps the lights that matter most to the picture, strongest first.
    pub fn choose(&mut self, view: &View) {
        let worth = |l: &Light| {
            let gap = vec2((l.pos.x - view.cam.x).abs() - (view.max.x - view.cam.x), (l.pos.y - view.cam.y).abs() - (view.max.y - view.cam.y));
            let out = gap.max(Vec2::ZERO).length();
            let near = 1.0 / (1.0 + l.pos.distance(view.cam) / 700.0);
            (1.0 - out / l.radius) * near * (l.color.r + l.color.g + l.color.b) * l.radius
        };
        self.list.retain(|l| worth(l) > 0.0);
        self.list.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        self.list.truncate(LAMPS);
    }

    pub fn ambient(&self, p: Vec2) -> [f32; 3] {
        self.map.mood(p, |t| t.ambient)
    }

    /// The light falling on a place, without shadows.
    pub fn at(&self, p: Vec2) -> [f32; 3] {
        let mut sum = self.ambient(p);
        for l in &self.list {
            let q = (p.distance_squared(l.pos) + l.high * l.high) / (l.radius * l.radius);
            if q < 1.0 {
                let f = (1.0 - q) * (1.0 - q) / (1.0 + 5.0 * q);
                sum[0] += l.color.r * f;
                sum[1] += l.color.g * f;
                sum[2] += l.color.b * f;
            }
        }
        sum
    }

    /// Which way a shadow falls at a place, longer the more slanted the light, and how dark it is.
    pub fn away(&self, p: Vec2) -> (Vec2, f32) {
        let (mut sum, mut all) = (vec2(0.10, -0.05), 0.55);
        for l in &self.list {
            let to = p - l.pos;
            let flat = to.length();
            let q = (flat * flat + l.high * l.high) / (l.radius * l.radius);
            if q < 1.0 && flat > 6.0 {
                let w = (1.0 - q) * (1.0 - q) / (1.0 + 5.0 * q) * (l.color.r + l.color.g + l.color.b) / 3.0;
                sum += to / flat * w * (flat / (l.high + 40.0)).min(1.0);
                all += w;
            }
        }
        let lean = sum / all;
        (lean.clamp_length_max(0.85), 0.34 + 0.30 * lean.length().min(1.0))
    }

    /// The colour a surface of colour `c` shows at world point `p`.
    pub fn lit(&self, c: Color, p: Vec2) -> Color {
        let l = self.at(p);
        let f = |c: f32, l: f32| (c * c * l).sqrt().min(1.0);
        Color::new(f(c.r, l[0]), f(c.g, l[1]), f(c.b, l[2]), c.a)
    }
}

/// How brightly lightning lights the Storm Coast just now, from 0 to 1, and which bolt it is. Two soft beats, never closer
/// than some seconds to the next.
pub fn lightning(time: f32) -> (f32, i32) {
    const EVERY: f32 = 7.5;
    let n = (time / EVERY).floor() as i32;
    let id = hash(n, 517);
    let t = time - n as f32 * EVERY - unit(id, 1) * 3.0;
    if t < 0.0 || unit(id, 2) < 0.25 {
        return (0.0, n);
    }
    let beat = |at: f32, high: f32| if t < at { 0.0 } else { high * ((t - at) / 0.05).min(1.0) * (-(t - at - 0.05).max(0.0) * 6.5).exp() };
    (beat(0.0, 0.55).max(beat(0.34, 1.0)), n)
}

/// Adds the dungeon's own lights.
pub fn light_scene(map: &Map, view: &View, lights: &mut Lights) {
    for l in &map.lamps {
        if view.sees(l.pos, l.radius) {
            let k = if l.flame > 0.0 { flicker(view.time, l.salt) } else { 0.96 + 0.04 * (view.time * 1.3 + l.salt as f32).sin() };
            let c = Color::new(l.color.r * k, l.color.g * k, l.color.b * k, 1.0);
            lights.lamp(l.pos, l.high, c, l.radius);
        }
    }
    if map.zone_at(view.cam) == Zone::Storm {
        // High up and off to one side, so everything that stands throws a long shadow.
        let (k, n) = lightning(view.time);
        if k > 0.01 {
            let off = vec2(if n % 2 == 0 { -520.0 } else { 520.0 }, -330.0);
            lights.lamp(view.cam + off, 420.0, Color::new(2.3 * k, 2.5 * k, 3.6 * k, 1.0), 1700.0);
        }
    }
    for p in &map.pools {
        let t = theme(p.zone);
        let k = match t.liquid {
            Liquid::Lava => 1.05,
            Liquid::Venom => 0.55,
            Liquid::Water => 0.34,
            Liquid::Blood => 0.30,
            Liquid::Sand | Liquid::Tar => 0.05,
        };
        if view.sees(p.mid, 420.0) {
            let c = Color::new(t.pool.r * k, t.pool.g * k, t.pool.b * k, 1.0);
            let n = if p.half.x > 200.0 { 2 } else { 1 };
            for i in 0..n {
                let x = if n == 2 { (i as f32 - 0.5) * p.half.x } else { 0.0 };
                lights.list.push(Light { pos: p.mid + vec2(x, 0.0), high: 22.0, color: c, radius: p.half.x.max(p.half.y) + 190.0, shadow: false });
            }
        }
    }
    let violet = Color::new(0.55, 0.40, 1.10, 1.0);
    if map.open_world || map.gate == Vec2::ZERO {
        for &(p, _) in map.portals.iter().filter(|p| view.sees(p.0, 340.0)) {
            lights.lamp(p, 95.0, violet, 330.0);
        }
    } else {
        lights.lamp(map.gate, 95.0, violet, 330.0);
    }
}

fn flicker(time: f32, salt: u32) -> f32 {
    let s = salt as f32;
    1.0 + 0.07 * (time * 11.0 + s).sin() + 0.05 * (time * 17.3 + s * 2.7).sin() + 0.04 * (time * 5.1 + s * 0.9).sin()
}

const UP: Vec4 = vec4(1.0, 0.0, 0.0, 0.0);

/// A rectangle of the painted sheet, given in its own pixels, as the ground shader wants it.
fn cutout(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    ((x + 1.0) / 1024.0, (y + 1.0) / 1024.0, (w - 2.0) / 1024.0, (h - 2.0) / 1024.0)
}

/// One batch per region, so each painted sheet is bound once per layer.
struct Layers<'a> {
    art: &'a Art,
    batch: [Option<Batch>; crate::zones::ZONES.len()],
}

impl<'a> Layers<'a> {
    fn new(art: &'a Art) -> Self {
        Self { art, batch: [const { None }; crate::zones::ZONES.len()] }
    }
    fn on(&mut self, zone: Zone) -> &mut Batch {
        self.batch[zone as usize].get_or_insert_with(|| Batch::new(Ink::Ground, self.art.surface(zone)))
    }
    fn flush(self) {
        for mut b in self.batch.into_iter().flatten() {
            b.flush();
        }
    }
}

/// Where the shaders are missing, surfaces are shaded by hand and the sheet is only two thirds colour.
fn by_hand(art: &Art, lights: &Lights, p: [Vec2; 4], c: [Color; 4], uv: Region) -> Option<([Color; 4], Region)> {
    if art.gpu.on() {
        return None;
    }
    let mut out = c;
    for (o, p) in out.iter_mut().zip(p) {
        let l = lights.at(p).map(|v| (v * 0.85).sqrt().min(1.0));
        *o = Color::new(o.r * l[0], o.g * l[1], o.b * l[2], o.a);
    }
    Some((out, (uv.0 * 2.0 / 3.0, uv.1, uv.2 * 2.0 / 3.0, uv.3)))
}

/// Slabs, floor circles and carpets, then what polished stone mirrors and windows throw on it.
pub fn floor(art: &Art, map: &Map, view: &View, lights: &Lights) {
    let mut layers = Layers::new(art);
    let put = |b: &mut Batch, w: [Vec2; 4], c: [Color; 4], uv, data: Vec4| {
        let (c, uv) = by_hand(art, lights, w, c, uv).unwrap_or((c, uv));
        b.quad(w.map(|p| view.screen(p)), c, uv, [data; 4]);
    };
    let cell = |v: f32| (v / SLAB).floor() as i32;
    for y in cell(view.min.y)..=cell(view.max.y) {
        for x in cell(view.min.x)..=cell(view.max.x) {
            let Some(s) = map.slab(x, y) else { continue };
            let (a, b) = (vec2(x as f32, y as f32) * SLAB, vec2(x as f32 + 1.0, y as f32 + 1.0) * SLAB);
            let ring = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)];
            let t = s.turn as usize;
            let corners = [0, 1, 2, 3].map(|i| ring[(i + t) % 4]);
            // Broad stains, so no two stretches of floor look alike.
            let c = corners.map(|p| {
                let k = 0.80 + 0.20 * noise(p.x / 330.0, p.y / 330.0 + 40.0);
                // The grotto's floor is drawn back to a plain wet grey, so its walls, lights and
                // whoever walks on it stand apart from one another.
                let [r, g, b] = if s.zone == Zone::Grotto { [0.90, 0.78, 0.98] } else { [1.0; 3] };
                Color::new(k * r, k * g, k * b, 1.0)
            });
            let slot = f32::from(s.slot);
            let uv = if s.slot < 16 {
                cutout((slot % 8.0) * 128.0, 384.0 + (slot / 8.0).floor() * 128.0, 128.0, 128.0)
            } else {
                cutout(384.0 + ((slot - 16.0) % 5.0) * 128.0, 640.0 + ((slot - 16.0) / 5.0).floor() * 128.0, 128.0, 128.0)
            };
            let axis = [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)][t % 4];
            put(layers.on(s.zone), corners, c, uv, vec4(axis.x, axis.y, 0.0, 0.0));
        }
    }
    for &(p, zone) in &map.medals {
        if view.sees(p, 160.0) {
            let h = SLAB * 1.5;
            let all = cutout(0.0, 640.0, 384.0, 384.0);
            const N: usize = 4;
            for k in 0..N * N {
                let (u, v, n) = ((k % N) as f32, (k / N) as f32, N as f32);
                let at = |x: f32, y: f32| p + (vec2(x, y) / n * 2.0 - vec2(1.0, 1.0)) * h;
                put(layers.on(zone), [at(u, v), at(u + 1.0, v), at(u + 1.0, v + 1.0), at(u, v + 1.0)], [WHITE; 4],
                    (all.0 + all.2 * u / n, all.1 + all.3 * v / n, all.2 / n, all.3 / n), UP);
            }
        }
    }
    const LONG: f32 = REPEAT * 1.125;
    for r in &map.runners {
        let long = r.a.distance(r.b);
        if long < 20.0 || !(view.sees(r.a, 200.0) || view.sees(r.b, 200.0) || view.sees((r.a + r.b) * 0.5, 200.0)) {
            continue;
        }
        let way = (r.b - r.a) / long;
        // A road over open ground is a good deal wider than a carpet.
        let (wide, bright) = if r.zone.wild() { (92.0, 0.94) } else { (54.0, 0.72) };
        let side = way.perp() * wide;
        let mut t = 0.0;
        while t < long {
            // Short lengths, so that the pattern keeps straight as it runs into the distance.
            let from = t % LONG;
            let end = (t + LONG / 9.0).min(long);
            let (a, b) = (r.a + way * t, r.a + way * end);
            let whole = cutout(0.0, 288.0, 1024.0, 96.0);
            let uv = (whole.0 + whole.2 * (from / LONG).min(0.999), whole.1, whole.2 * (end - t) / LONG, whole.3);
            put(layers.on(r.zone), [a - side, b - side, b + side, a + side], [Color::new(bright, bright, bright, 1.0); 4], uv, vec4(way.x, way.y, 0.0, 0.0));
            t = end;
        }
    }
    // A sill of coping stone where one region gives way to the next.
    for h in map.passages.iter().filter(|h| map.rooms[h.rooms.0].zone != map.rooms[h.rooms.1].zone && !map.rooms[h.rooms.0].zone.wild()) {
        let mid = (h.doors.0 + h.doors.1) * 0.5;
        if view.sees(mid, 200.0) {
            let way = (h.b - h.a).normalize_or_zero();
            let (side, deep) = (way.perp() * (h.half + 4.0), way * 15.0);
            put(layers.on(map.rooms[h.rooms.1].zone), [mid - side - deep, mid + side - deep, mid + side + deep, mid - side + deep], [WHITE; 4],
                (0.0, 0.2515, 0.26, 0.0285), vec4(way.perp().x, way.perp().y, 0.0, 0.0));
        }
    }
    if art.gpu.on() {
        for e in map.edges.iter().filter(|e| e.faces() && e.high.0 > LOW && e.high.1 > LOW && view.sees((e.a + e.b) * 0.5, 700.0)) {
            reflect(&mut layers, view, e);
        }
    }
    layers.flush();
}

/// A place along the painting as a share of it, kept off its very edges so that nothing
/// from the next picture on the sheet shows as a line.
fn inside(at: f32) -> f32 {
    (at / REPEAT).clamp(0.0008, 0.9992)
}

/// Splits a stretch of wall where its painting starts over, giving (from, to, u from, u to) in 0..1.
fn spans(e: &Edge) -> impl Iterator<Item = (f32, f32, f32, f32)> {
    let long = (e.u.1 - e.u.0).max(0.001);
    let u0 = e.u.0;
    let mut t = 0.0;
    std::iter::from_fn(move || {
        if t >= long - 0.01 {
            return None;
        }
        let at = (u0 + t).rem_euclid(REPEAT);
        let step = (REPEAT - at).min(long - t).clamp(0.5, 128.0);
        let out = (t / long, (t + step) / long, inside(at), inside(at + step));
        t += step;
        Some(out)
    })
}

fn reflect(layers: &mut Layers, view: &View, e: &Edge) {
    let (sa, sb) = (view.screen(e.a), view.screen(e.b));
    let way = (e.b - e.a).normalize_or_zero();
    // How polished the floor is there.
    let shine = match e.zone {
        Zone::Hall | Zone::Shrine => 0.34,
        Zone::Crypt => 0.26,
        Zone::Forge => 0.10,
        Zone::Grotto => 0.0,
        Zone::Frost => 0.42,
        Zone::Crater => 0.10,
        Zone::Throne | Zone::Coast => 0.36,
        Zone::Glass => 0.46,
        Zone::Bone => 0.18,
        Zone::Sky => 0.24,
        Zone::Mire => 0.24,
        Zone::Storm => 0.38,
        Zone::Library => 0.48,
        Zone::Marrow | Zone::Mine | Zone::Isle => 0.14,
        Zone::Sand => 0.0,
        Zone::Heath | Zone::Chalk | Zone::Cinder => 0.08,
    };
    // Painted lights that fall through onto the floor: place, half width, top and bottom on the wall painting.
    let panes: &[(f32, f32, f32, f32)] = match e.zone {
        Zone::Hall | Zone::Glass => &[(48.0, 25.0, 45.0, 196.0), (240.0, 25.0, 45.0, 196.0), (432.0, 25.0, 45.0, 196.0), (624.0, 25.0, 45.0, 196.0)],
        Zone::Forge => &[(48.0, 27.0, 90.0, 213.0), (432.0, 27.0, 90.0, 213.0)],
        // Its green windows.
        Zone::Library => &[(240.0, 22.0, 60.0, 218.0), (624.0, 22.0, 60.0, 218.0)],
        Zone::Shrine | Zone::Throne | Zone::Sky => &[(240.0, 19.0, 55.0, 199.0)],
        _ => &[],
    };
    let b = layers.on(e.zone);
    for (t0, t1, u0, u1) in spans(e) {
        let (p, q) = (sa.lerp(sb, t0), sa.lerp(sb, t1));
        if shine > 0.0 {
            let down = vec2(0.0, 104.0);
            let (c, d) = (alpha(WHITE, shine), alpha(WHITE, 0.0));
            // Upside down: the foot of the wall touches its own image.
            b.quad([p, q, q + down, p + down], [c, c, d, d], (u0, 0.249, u1 - u0, -0.137), [vec4(way.x, way.y, 1.0, 0.0); 4]);
        }
        for &(mid, half, top, low) in panes {
            let k = |u: f32| (u / REPEAT - u0) / (u1 - u0);
            let (l, r) = (k(mid - half), k(mid + half));
            if l < 0.0 || r > 1.0 || way.x < 0.5 {
                continue;
            }
            let (l, r) = (p.lerp(q, l) + vec2(8.0, 22.0), p.lerp(q, r) + vec2(8.0, 22.0));
            let lean = if e.zone == Zone::Forge { vec2(0.0, 74.0) } else { vec2(56.0, 124.0) };
            let bright = if e.zone == Zone::Forge { 0.55 } else { 0.80 };
            let (near, far) = (alpha(WHITE, bright), alpha(WHITE, 0.10));
            // The bottom of the window lands nearest the wall.
            let uv = ((mid - half) / REPEAT, low / 1024.0, half * 2.0 / REPEAT, (top - low) / 1024.0);
            b.quad([l, r, r + lean + vec2(10.0, 0.0), l + lean - vec2(6.0, 0.0)], [near, near, far, far], uv, [vec4(1.0, 0.0, 0.0, 2.0); 4]);
        }
    }
}

pub fn pools(art: &Art, map: &Map, view: &View, lights: &Lights) {
    let mut b = Batch::new(Ink::Liquid, art.surface(map.zone_at(view.cam)));
    for p in &map.pools {
        if !view.sees(p.mid, p.half.x + 60.0) {
            continue;
        }
        let t = theme(p.zone);
        if !art.gpu.on() {
            let s = view.screen(p.mid);
            crate::art::draw_ellipse(s.x, s.y, p.half.x + 8.0, (p.half.y + 8.0) * SQUASH, 0.0, lights.lit(t.stone, p.mid));
            crate::art::draw_ellipse(s.x, s.y + 6.0, p.half.x - 6.0, (p.half.y - 8.0) * SQUASH, 0.0, scale(t.pool, 0.85));
            continue;
        }
        let kind = match t.liquid {
            Liquid::Water => 0.0,
            Liquid::Lava => 1.0,
            Liquid::Blood | Liquid::Tar => 2.0,
            Liquid::Venom => 3.0,
            Liquid::Sand => 4.0,
        };
        let h = p.half * 1.18 + vec2(20.0, 20.0);
        let ring = [p.mid - h, p.mid + vec2(h.x, -h.y), p.mid + h, p.mid + vec2(-h.x, h.y)];
        b.quad(ring.map(|p| view.screen(p)), [t.stone; 4], (0.0, 0.0, 1.0, 1.0), [vec4(kind, t.pool.r, t.pool.g, t.pool.b); 4]);
    }
    b.flush();
}

/// Walls that stand behind the action, with the coping along their tops.
pub fn walls(art: &Art, map: &Map, view: &View, lights: &Lights) {
    let mut layers = Layers::new(art);
    for e in map.edges.iter().filter(|e| view.sees((e.a + e.b) * 0.5, 700.0) && !in_front(e)) {
        if e.faces() || aside(view, e) {
            face(art, &mut layers, view, lights, e);
        }
        coping(art, &mut layers, view, lights, e);
    }
    layers.flush();
    for l in map.lamps.iter().filter(|l| l.flame > 0.0 && l.hook != l.pos && view.sees(l.pos, 260.0)) {
        torch(view, view.above(l.hook, l.high), map.zone_at(l.pos), l.salt, l.flame);
    }
}

/// Low walls seen from outside. Those beyond the hero are drawn before the figures, which stand before
/// them however tall they are; those between the hero and the camera, `near`, are drawn after.
pub fn front_walls(art: &Art, map: &Map, view: &View, lights: &Lights, hero: f32, near: bool) {
    let mut layers = Layers::new(art);
    for e in map.edges.iter().filter(|e| view.sees((e.a + e.b) * 0.5, 700.0) && in_front(e) && ((e.a.y + e.b.y) * 0.5 > hero) == near) {
        let (sa, sb) = (view.above(e.out.0, e.high.0), view.above(e.out.1, e.high.1));
        let way = (e.b - e.a).normalize_or_zero();
        // The outside of the wall, sinking into the dark.
        let (top, end) = (Color::new(0.62, 0.62, 0.62, 1.0), Color::new(0.0, 0.0, 0.0, 1.0));
        for (t0, t1, u0, u1) in spans(e) {
            let (p, q) = (sa.lerp(sb, t0), sa.lerp(sb, t1));
            // The top of the wall painting, seen from outside.
            let down = vec2(0.0, 84.0 * view.scale);
            let c = [top, top, end, end];
            let uv = (u0, 0.002, u1 - u0, 0.108);
            let w = [e.a, e.b, e.b, e.a];
            let (c, uv) = by_hand(art, lights, w, c, uv).unwrap_or((c, uv));
            layers.on(e.zone).quad([p, q, q + down, p + down], c, uv, [vec4(-way.x, -way.y, 1.0, 0.0); 4]);
        }
        coping(art, &mut layers, view, lights, e);
    }
    layers.flush();
}

/// Walls to the left and right lean away from the middle of the picture, which shows their insides.
fn aside(view: &View, e: &Edge) -> bool {
    let (a, b) = (view.screen(e.a), view.screen(e.b));
    let side = |p: Vec2, q: Vec2| p.x * q.y - p.y * q.x;
    let (ta, tb) = (view.above(e.a, e.high.0), view.above(e.b, e.high.1));
    e.normal.y > -0.2 && side(b - a, ta - a) < 0.0 && side(b - a, tb - b) < 0.0 && e.high.0.max(e.high.1) > LOW
}

fn in_front(e: &Edge) -> bool {
    e.normal.y < -0.02 && e.high.0 <= LOW && e.high.1 <= LOW
}

fn face(art: &Art, layers: &mut Layers, view: &View, lights: &Lights, e: &Edge) {
    let (sa, sb) = (view.screen(e.a), view.screen(e.b));
    if sa.x.max(sb.x) < -20.0 || sa.x.min(sb.x) > screen_width() + 20.0 {
        return;
    }
    let way = (e.b - e.a).normalize_or_zero();
    let b = layers.on(e.zone);
    for (t0, t1, u0, u1) in spans(e) {
        let high = |t: f32| e.high.0 + (e.high.1 - e.high.0) * t;
        let (p, q, hp, hq) = (sa.lerp(sb, t0), sa.lerp(sb, t1), high(t0), high(t1));
        let v = |h: f32| (1.0 - h / TALL) * 0.25 + 0.001;
        let uv = [vec2(u0, v(hp)), vec2(u1, v(hq)), vec2(u1, 0.249), vec2(u0, 0.249)];
        let depth = view.depth();
        let at = [depth.raise(p, hp), depth.raise(q, hq), q, p];
        let base = [e.a, e.b, e.b, e.a];
        match by_hand(art, lights, base, [WHITE; 4], (0.0, 0.0, 1.0, 1.0)) {
            Some((c, _)) => b.shape(at, c, uv.map(|u| vec2(u.x * 2.0 / 3.0, u.y)), [UP; 4]),
            None => b.shape(at, [WHITE; 4], uv, [vec4(way.x, way.y, 1.0, 0.0); 4]),
        }
    }
}

fn coping(art: &Art, layers: &mut Layers, view: &View, lights: &Lights, e: &Edge) {
    let lift = |p: Vec2, h: f32| view.above(p, h);
    let (ia, ib) = (lift(e.a, e.high.0), lift(e.b, e.high.1));
    let (oa, ob) = (lift(e.out.0, e.high.0), lift(e.out.1, e.high.1));
    let way = (e.b - e.a).normalize_or_zero();
    let b = layers.on(e.zone);
    for (t0, t1, u0, u1) in spans(e) {
        let at = [oa.lerp(ob, t0), oa.lerp(ob, t1), ia.lerp(ib, t1), ia.lerp(ib, t0)];
        let (dark, c) = (Color::new(0.55, 0.55, 0.55, 1.0), WHITE);
        let uv = (u0, 0.2515, u1 - u0, 0.0285);
        let (c, uv) = by_hand(art, lights, [e.a, e.b, e.b, e.a], [dark, dark, c, c], uv).unwrap_or(([dark, dark, c, c], uv));
        b.quad(at, c, uv, [vec4(way.x, way.y, 1.0, 0.0); 4]);
    }
}

/// A burning iron bracket.
fn torch(view: &View, at: Vec2, zone: Zone, salt: u32, size: f32) {
    let iron = Color::new(0.16, 0.13, 0.15, 1.0);
    let edge = Color::new(0.52, 0.44, 0.40, 1.0);
    draw_rectangle(at.x - 3.0, at.y + 8.0, 6.0, 26.0, iron);
    draw_line(at.x - 3.0, at.y + 8.0, at.x - 3.0, at.y + 33.0, 1.2, edge);
    draw_triangle(at + vec2(-12.0, 4.0), at + vec2(12.0, 4.0), at + vec2(0.0, 20.0), iron);
    draw_line(at.x - 12.0, at.y + 4.0, at.x + 12.0, at.y + 4.0, 2.4, edge);
    flame(view, at + vec2(0.0, 6.0), zone, salt, size);
}

/// A flame standing on `base`.
pub fn flame(view: &View, base: Vec2, zone: Zone, salt: u32, size: f32) {
    let c = theme(zone).flame;
    let k = flicker(view.time, salt);
    let half = vec2(23.0, 46.0) * size;
    glow(base - vec2(0.0, 24.0 * size), 88.0 * size * k, 84.0 * size * k, alpha(c, 0.34));
    stamp(fire(view.time, salt), base - vec2(0.0, half.y - 5.0), half, 0.0, alpha(c, 1.0), 1.0, 1.0);
    stamp(fire(view.time * 1.17 + 3.0, salt + 5), base - vec2(0.0, half.y * 0.72 - 4.0), half * 0.72, 0.0, alpha(c, 0.9), 1.0, 1.0);
}

/// Circles of light on the floor: where the hero arrived, and under the gate.
pub fn circles(map: &Map, view: &View, open: bool, k: f32) {
    let t = view.time;
    let circle = |p: Vec2, r: f32, c: Color, spin: f32| {
        if view.sees(p, r + 40.0) {
            decal(RUNE, view.screen(p), vec2(r, r), t * spin, c, 1.0, 0.2);
            decal(GLOW, view.screen(p), vec2(r, r) * 1.2, 0.0, alpha(c, c.a * 0.4), 1.0, 0.0);
        }
    };
    circle(map.start, 118.0, Color::new(0.35, 0.60, 1.0, (0.30 + 0.07 * (t * 1.4).sin()) * k), 0.10);
    if open {
        circle(map.gate + vec2(0.0, 26.0), 170.0, Color::new(0.80, 0.45, 1.0, 0.70 + 0.2 * (t * 3.0).sin()), -0.35);
    }
}

/// Mist, drifting motes and shafts of light, over everything.
pub fn atmosphere(map: &Map, view: &View) {
    let t = view.time;
    // Shafts falling from the coloured windows.
    for e in map.edges.iter().filter(|e| e.zone == Zone::Hall && e.faces() && e.high.0 > LOW && e.high.1 > LOW && view.sees((e.a + e.b) * 0.5, 700.0)) {
        let (sa, sb) = (view.screen(e.a), view.screen(e.b));
        if (e.b - e.a).normalize_or_zero().x < 0.7 {
            continue;
        }
        for (t0, t1, u0, u1) in spans(e) {
            for (i, mid) in [48.0, 240.0, 432.0, 624.0].into_iter().enumerate() {
                let k = (mid / REPEAT - u0) / (u1 - u0);
                if (0.05..0.95).contains(&k) {
                    let p = sa.lerp(sb, t0 + (t1 - t0) * k) - vec2(0.0, 104.0);
                    let c = [Color::new(0.85, 0.40, 1.0, 0.26), Color::new(0.45, 0.55, 1.0, 0.24)][i % 2];
                    let c = alpha(c, c.a * (0.82 + 0.18 * (t * 0.6 + mid).sin()));
                    let end = p + vec2(62.0, 222.0);
                    patch(SHAFT, [p - vec2(21.0, 34.0), p + vec2(21.0, -34.0), end + vec2(58.0, 0.0), end - vec2(48.0, 0.0)], [c; 4], 1.0, 0.0);
                }
            }
        }
    }
    let (w, h) = (screen_width(), screen_height());
    // Mist drifts in world space, a few wide sheets at a time.
    const SPAN: Vec2 = vec2(520.0, 330.0);
    let drift = vec2(t * 9.0, (t * 0.13).sin() * 20.0);
    let first = ((view.min - drift) / SPAN).floor();
    for j in 0..=((view.max.y - view.min.y) / SPAN.y) as i32 + 1 {
        for i in 0..=((view.max.x - view.min.x) / SPAN.x) as i32 + 1 {
            let c = first + vec2(i as f32, j as f32);
            let id = hash(c.x as i32, c.y as i32);
            let p = (c + vec2(unit(id, 1), unit(id, 2))) * SPAN + drift;
            if map.wall(p) < 10.0 {
                continue;
            }
            let m = theme(map.zone_at(p)).mist;
            let k = (0.6 + 0.4 * (t * 0.35 + unit(id, 3) * 6.0).sin()) * (map.wall(p) / 130.0).min(1.0);
            stamp(MIST, view.screen(p), vec2(300.0, 105.0) * (0.8 + 0.5 * unit(id, 4)), 0.0, alpha(m, m.a * k), 0.7, 0.0);
        }
    }
    match map.zone_at(view.cam) {
        // Rain, slanting with the wind, and where it lands.
        Zone::Storm => {
            for i in 0..110i32 {
                let r = |s: u32| unit(hash(i, 733), s);
                let near = 0.6 + 0.8 * r(1);
                let y = (r(2) * 1300.0 - view.cam.y * SQUASH * near + t * 1150.0 * near).rem_euclid(h + 160.0) - 80.0;
                let x = (r(3) * 1900.0 - view.cam.x * near - t * 250.0 * near).rem_euclid(w + 120.0) - 60.0;
                let (long, c) = (vec2(-11.0, 50.0) * near, Color::new(0.70, 0.80, 0.95, 0.22 + 0.22 * r(4)));
                patch(crate::art::SOLID, [vec2(x, y), vec2(x + 2.2, y), vec2(x + 2.2, y) + long, vec2(x, y) + long], [alpha(c, 0.0), alpha(c, 0.0), c, c], 1.0, 0.0);
            }
            for i in 0..34i32 {
                let life = t * 1.9 + unit(hash(i, 811), 1);
                let id = hash(i, life.floor() as i32 + 4000);
                let p = view.min + (view.max - view.min) * vec2(unit(id, 2), unit(id, 3));
                if map.wall(p) > 8.0 {
                    let k = life.fract();
                    let out = vec2(1.0, SQUASH * 0.8) * (4.0 + 15.0 * k);
                    let c = Color::new(0.75, 0.86, 1.0, 0.34 * (1.0 - k));
                    crate::art::ring(view.screen(p), out * 0.72, out, alpha(c, 0.0), c);
                }
            }
            let flash = lightning(t).0;
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.62, 0.66, 1.0, 0.10 * flash));
        }
        // Sand on the wind, low and quick.
        Zone::Sand => {
            for i in 0..80i32 {
                let r = |s: u32| unit(hash(i, 377), s);
                let near = 0.6 + 0.8 * r(1);
                let x = (r(2) * 1900.0 - view.cam.x * near + t * (150.0 + 260.0 * r(3)) * near).rem_euclid(w + 120.0) - 60.0;
                let y = (r(4) * 1300.0 - view.cam.y * SQUASH * near + (t * 1.7 + r(5) * 6.0).sin() * 12.0).rem_euclid(h + 60.0) - 30.0;
                let c = Color::new(1.0, 0.86, 0.60, 0.14 + 0.20 * r(6));
                patch(crate::art::SOLID, [vec2(x, y), vec2(x + 20.0 * near, y - 1.0), vec2(x + 20.0 * near, y + 0.6), vec2(x, y + 1.6)], [alpha(c, 0.0), c, c, alpha(c, 0.0)], 1.0, 0.0);
            }
        }
        _ => {}
    }
    // Motes: a slowly moving field that wraps around the screen. In the cathedral it snows, and
    // over the ruins petals come down.
    let snow = map.zone_at(view.cam) == Zone::Frost;
    let petals = map.site == Some(crate::sites::Site::Ruins);
    for i in 0..if snow { 96i32 } else { 46 } {
        let r = |s: u32| unit(hash(i, 91), s);
        let near = 0.55 + r(1) * 0.9;
        let zone = map.zone_at(view.cam);
        let rise = match zone {
            Zone::Forge | Zone::Throne | Zone::Cinder => 42.0,
            Zone::Shrine | Zone::Crater | Zone::Bone | Zone::Glass => 16.0,
            Zone::Sky => 26.0,
            Zone::Grotto => 9.0,
            Zone::Frost => -74.0,
            _ => 6.0,
        };
        let x = (r(2) * 1700.0 - view.cam.x * near + (t * (0.4 + r(3)) + r(4) * 6.0).sin() * 24.0).rem_euclid(w + 60.0) - 30.0;
        let y = (r(5) * 1100.0 - view.cam.y * near * SQUASH - t * rise * (0.5 + r(6))).rem_euclid(h + 60.0) - 30.0;
        let k = (0.5 + 0.5 * (t * (0.7 + r(7)) + r(8) * 6.0).sin()) * 0.75;
        let c = alpha(theme(zone).mote, k);
        let s = (2.2 + 3.0 * r(9)) * near;
        match zone {
            Zone::Frost => glow(vec2(x + (t * 0.8 + r(4) * 6.0).sin() * 10.0, y), s * 1.15, s * 1.15, alpha(WHITE, 0.35 + 0.5 * r(7))),
            Zone::Shrine if petals && i % 3 == 0 => {
                let down = (r(5) * 1100.0 - view.cam.y * near * SQUASH + t * 46.0 * (0.6 + r(6))).rem_euclid(h + 60.0) - 30.0;
                stamp(LEAF, vec2(x, down), vec2(s, s) * 1.6, t * (r(3) - 0.5) * 3.0 + r(4) * 6.0, Color::new(0.95, 0.16, 0.26, 0.75), 0.25, 0.0);
            }
            Zone::Forge | Zone::Shrine | Zone::Throne | Zone::Bone | Zone::Glass => stamp(EMBER, vec2(x, y), vec2(s, s), 0.0, c, 1.0, 1.0),
            Zone::Grotto if i % 4 == 0 => stamp(LEAF, vec2(x, y), vec2(s, s) * 1.7, t * (r(3) - 0.5) * 2.0 + r(4) * 6.0, alpha(Color::new(0.50, 0.80, 0.24, 1.0), 0.55), 0.2, 0.0),
            Zone::Crypt | Zone::Coast if i % 5 == 0 => stamp(BUBBLE, vec2(x, y), vec2(s, s) * 1.5, 0.0, alpha(c, k * 0.5), 1.0, 0.0),
            Zone::Hall | Zone::Crater | Zone::Sky if i % 6 == 0 => stamp(WISP, vec2(x, y), vec2(s, s) * 3.0, t * 0.6 + r(4) * 6.0, alpha(c, k * 0.5), 1.0, 0.4),
            _ => stamp(EMBER, vec2(x, y), vec2(s, s), 0.0, alpha(c, k * 0.7), 1.0, 0.4),
        }
    }
}
