//! One floor of the Rift, grown from a seed: rooms, corridors, pools and what stands in them.
//!
//! The floor is kept as grids of distances (to the nearest wall, to anything solid, to the
//! nearest shore). The same grids serve collision, line of sight, path-finding and the lighting.

use macroquad::prelude::*;

use crate::actors::Scenery;
use crate::art::noise;
use crate::props::{Prop, PropKind};
use crate::rng::Rng;
use crate::scenery::Monument;
use crate::sites::Site;
use crate::story::{Door, Who};
use crate::zones::{Zone, ZONES};

/// The open world, laid out by hand-picked regions rather than a wandering path.
#[path = "map_world.rs"]
pub mod world;

/// The four painted places.
#[path = "map_canvas.rs"]
mod canvas;
#[path = "map_lands.rs"]
pub mod lands;
#[path = "map_sites.rs"]
pub mod painted;

/// Side of a floor slab.
pub const SLAB: f32 = 96.0;
/// Spacing of the distance grids.
pub const STEP: f32 = 16.0;
/// Spacing of the path-finding grid.
pub const NAV: f32 = 48.0;
/// Rooms sit in slots of this many slabs, which always leaves thick rock between them.
pub const SLOT: (i32, i32) = (24, 19);
pub const MARGIN: i32 = 5;
/// How tall walls stand on the screen: full height at the back, a low lip in front.
pub const TALL: f32 = 190.0;
pub const LOW: f32 = 20.0;
/// Depth of the stone along the top of a wall.
pub const COPING: f32 = 26.0;
/// World length after which the wall painting repeats.
pub const REPEAT: f32 = 768.0;
/// Bodies keep at least this far from anything solid when finding a way.
const CLEAR: f32 = 20.0;
/// How much slimmer bodies are when moving than when finding a way, so nobody jams in a gap that only
/// just fits.
const SLACK: f32 = 1.5;
/// The eight neighbours of a cell, in the order of the bits in `Map::links`.
const NEXT: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
const FAR: f32 = 240.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Hall,
    /// A hall with its corners cut off.
    Cut,
    Round,
    Cross,
    /// A hall with a rounded bay at the back.
    Apse,
    Cave,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Start,
    Fight,
    Shrine,
    Vault,
    Gate,
    Arena,
    /// A turn in a walk: nothing lives there.
    Way,
    /// Behind a shelf that slides.
    Secret,
}

pub struct Room {
    pub mid: Vec2,
    pub half: Vec2,
    /// The narrower measures of a cross, or the bay of an apse.
    inner: Vec2,
    pub form: Form,
    pub role: Role,
    pub zone: Zone,
    salt: i32,
}

fn boxed(d: Vec2, half: Vec2) -> f32 {
    let q = d.abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

impl Room {
    /// Distance to the room's edge: negative inside.
    pub fn reach(&self, p: Vec2) -> f32 {
        let d = p - self.mid;
        match self.form {
            Form::Hall => boxed(d, self.half),
            Form::Cut => {
                let cut = (d.x.abs() + d.y.abs() - (self.half.x + self.half.y - 2.0 * SLAB)) * 0.707;
                boxed(d, self.half).max(cut)
            }
            Form::Round => ((d / self.half).length() - 1.0) * self.half.x.min(self.half.y),
            Form::Cross => boxed(d, vec2(self.half.x, self.inner.y)).min(boxed(d, vec2(self.inner.x, self.half.y))),
            Form::Apse => {
                let deep = self.inner.y;
                let body = boxed(d - vec2(0.0, deep / 2.0), self.half - vec2(0.0, deep / 2.0));
                body.min((d + vec2(0.0, self.half.y - deep)).length() - deep)
            }
            Form::Cave => {
                // Roof and floor lines that wander as x does: rough, but never folding over itself,
                // so no wall can hide a pocket of floor behind it.
                let s = self.salt as f32;
                let line = |k: f32| {
                    let wide = (1.0 - (d.x / self.half.x).powi(2)).max(0.0).powf(0.38);
                    let wave = (noise(p.x / 170.0 + s, k) - 0.5) * 0.50 + (noise(p.x / 58.0, s + k) - 0.5) * 0.20;
                    self.half.y * wide * (0.90 + wave)
                };
                let tall = (-line(3.0) - d.y).max(d.y - line(9.0)) * 0.8;
                tall.max(d.x.abs() - self.half.x)
            }
        }
    }
    /// Rooms whose edges follow the slab grid can have a laid border.
    fn squared(&self) -> bool {
        matches!(self.form, Form::Hall | Form::Cut | Form::Cross)
    }
}

/// A straight corridor between two rooms, running from middle to middle.
pub struct Passage {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
    pub rooms: (usize, usize),
    /// Just inside each of the two rooms it joins.
    pub doors: (Vec2, Vec2),
}

impl Passage {
    fn reach(&self, p: Vec2) -> f32 {
        boxed(p - (self.a + self.b) * 0.5, (self.b - self.a).abs() * 0.5 + vec2(self.half, self.half))
    }
    pub fn across(&self) -> bool {
        self.a.y == self.b.y
    }
}

pub struct Pool {
    pub mid: Vec2,
    pub half: Vec2,
    square: bool,
    pub zone: Zone,
}

impl Pool {
    /// Distance to the shore: positive in the water.
    pub fn depth(&self, p: Vec2) -> f32 {
        let d = p - self.mid;
        if self.square {
            -(boxed(d, self.half - vec2(28.0, 28.0)) - 28.0)
        } else {
            let wob = 1.0 + 0.10 * (d.y.atan2(d.x) * 3.0 + self.mid.x).sin() + 0.06 * (d.y.atan2(d.x) * 5.0 + self.mid.y).sin();
            (wob - (d / self.half).length()) * self.half.x.min(self.half.y)
        }
    }
}

/// A stretch of wall. `a` to `b` runs with the floor on its right-hand side as seen on screen.
pub struct Edge {
    pub a: Vec2,
    pub b: Vec2,
    pub high: (f32, f32),
    /// Outer edge of the coping at each end.
    pub out: (Vec2, Vec2),
    /// Towards the floor.
    pub normal: Vec2,
    /// Position along the wall painting at each end.
    pub u: (f32, f32),
    pub zone: Zone,
}

impl Edge {
    /// Whether its face can be seen from where the camera hangs.
    pub fn faces(&self) -> bool {
        self.normal.y > 0.02
    }
}

/// A light on a wall or a stand.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub pos: Vec2,
    /// Where it is fixed to the foot of a wall; the same as `pos` for stands.
    pub hook: Vec2,
    pub high: f32,
    pub color: Color,
    pub radius: f32,
    /// Size of its flame, or zero when the light comes from something painted.
    pub flame: f32,
    pub salt: u32,
}

/// What lies on one slab of floor: which region's art, which slab of it, and quarter turns.
#[derive(Clone, Copy)]
pub struct Slab {
    pub zone: Zone,
    pub slot: u8,
    pub turn: u8,
}

/// A carpet or walkway.
pub struct Runner {
    pub a: Vec2,
    pub b: Vec2,
    pub zone: Zone,
}

/// Floor that does something to whoever walks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    Ice,
    Shallows,
    Thorns,
}

#[derive(Clone, Copy)]
pub struct Patch {
    pub mid: Vec2,
    pub half: Vec2,
    pub ground: Ground,
}

/// Where a sleeping group of monsters lies.
#[derive(Clone, Copy)]
pub struct Pack {
    pub pos: Vec2,
    pub room: usize,
}

pub struct Map {
    pub rooms: Vec<Room>,
    pub passages: Vec<Passage>,
    pub pools: Vec<Pool>,
    pub edges: Vec<Edge>,
    pub lamps: Vec<Lamp>,
    pub runners: Vec<Runner>,
    /// Middles of the great floor circles.
    pub medals: Vec<(Vec2, Zone)>,
    pub monuments: Vec<Monument>,
    pub packs: Vec<Pack>,
    pub start: Vec2,
    /// The way on. Nowhere, in a place that has none.
    pub gate: Vec2,
    pub shrines: Vec<Vec2>,
    pub vaults: Vec<Vec2>,
    /// Where corridors open through the tall back wall of a room.
    pub arches: Vec<Vec2>,
    pub secrets: Vec<crate::secrets::Door>,
    /// Nodes across and down in the distance grids.
    pub size: (usize, usize),
    wall: Vec<f32>,
    solid: Vec<f32>,
    pub water: Vec<f32>,
    slabs: Vec<Option<Slab>>,
    cols: usize,
    nav: (usize, usize),
    open: Vec<bool>,
    /// For each open cell, which of its eight neighbours a body can walk straight to.
    links: Vec<u8>,
    /// Path-finding cells the hero has laid eyes on.
    pub seen: Vec<bool>,
    /// Goes up whenever `seen` changes, so the drawn map knows to refresh.
    pub sketch: u32,
    /// The things only the open world has; all empty on a Rift floor.
    pub open_world: bool,
    /// Gates that lead down into Rifts.
    pub portals: Vec<(Vec2, Door)>,
    /// Where people stand, and who each of them is.
    pub folk: Vec<Vec2>,
    pub who: Vec<Who>,
    pub altars: Vec<Vec2>,
    /// Waystones: the town's first, then one in each land.
    pub stones: Vec<Vec2>,
    /// Where each land's champion waits.
    pub thrones: Vec<(Vec2, Zone)>,
    /// Set for one of the four painted places; the rest are empty otherwise.
    pub site: Option<Site>,
    /// The lobby is 0, and the five maps behind it are 1 to 5.
    pub land: Option<u8>,
    pub patches: Vec<Patch>,
    /// The middle of the Guardian's circle.
    pub arena: Vec2,
    /// Where the great statue stands.
    pub colossus: Option<Vec2>,
    /// The great solid things that stand about.
    pub wonders: Vec<(Vec2, crate::wonders::Wonder)>,
    /// Where the crystals or the portals of a painted place stand, against its walls.
    pub marks: Vec<Vec2>,
}

/// Steps to a goal from every path-finding cell.
#[derive(Default)]
pub struct Flow {
    steps: Vec<u16>,
    goal: Option<usize>,
}

const NOWHERE: u16 = u16::MAX;

fn bilinear(grid: &[f32], size: (usize, usize), p: Vec2) -> f32 {
    let q = (p / STEP).clamp(Vec2::ZERO, vec2(size.0 as f32 - 1.001, size.1 as f32 - 1.001));
    let (i, j) = (q.x as usize, q.y as usize);
    let (fx, fy) = (q.x - i as f32, q.y - j as f32);
    let k = j * size.0 + i;
    let top = grid[k] + (grid[k + 1] - grid[k]) * fx;
    let low = grid[k + size.0] + (grid[k + size.0 + 1] - grid[k + size.0]) * fx;
    top + (low - top) * fy
}

impl Map {
    /// Grows floor number `rift`. The same seed always gives the same floor.
    pub fn new(seed: u64, rift: u32) -> Self {
        Self::floor(seed, rift, rift.is_multiple_of(5), None)
    }

    /// As `new`, choosing whether a Guardian waits and, for story floors, which land it lies under.
    pub fn floor(seed: u64, rift: u32, boss: bool, only: Option<Zone>) -> Self {
        let mut rng = Rng::new(seed);
        loop {
            // An outline that pinches itself shut is thrown away and grown again.
            if let Some(map) = Self::grow(&mut rng, rift, boss, only) {
                return map;
            }
        }
    }

    fn grow(rng: &mut Rng, rift: u32, boss: bool, only: Option<Zone>) -> Option<Self> {
        let (mut rooms, passages) = lay_out(rng, rift, boss);
        if let Some(zone) = only {
            for r in &mut rooms {
                r.zone = zone;
            }
        }
        let (mut map, loops, rows) = Self::raise(rooms, passages)?;
        map.build_walls(&loops, rng);
        map.furnish(rng);
        map.space_out();
        map.settle();
        if !map.joined() {
            // Something blocks a way through; that is always a pool or a pillar.
            map.pools.clear();
            map.monuments.retain(|m| m.radius == 0.0);
            map.settle();
            if !map.joined() {
                return None;
            }
        }
        map.pave(rows, rng);
        Some(map)
    }

    /// The bare rock and floor for a set of rooms and the ways between them.
    fn raise(rooms: Vec<Room>, passages: Vec<Passage>) -> Option<(Self, Vec<Vec<Vec2>>, usize)> {
        let far = |f: fn(f32, f32) -> f32, pick: fn(&Room) -> f32| rooms.iter().map(pick).fold(0.0, f);
        let cols = ((far(f32::max, |r| r.mid.x + r.half.x) / SLAB).ceil() as i32 + MARGIN) as usize;
        let rows = ((far(f32::max, |r| r.mid.y + r.half.y) / SLAB).ceil() as i32 + MARGIN) as usize;
        let per = (SLAB / STEP) as usize;
        let size = (cols * per + 1, rows * per + 1);
        let mut raw = vec![-999.0f32; size.0 * size.1];
        // Each shape only needs looking at close by: further off it is certainly rock.
        let mut carve = |mid: Vec2, half: Vec2, reach: &dyn Fn(Vec2) -> f32| {
            let lo = ((mid - half - vec2(200.0, 200.0)) / STEP).max(Vec2::ZERO);
            let hi = (mid + half + vec2(200.0, 200.0)) / STEP;
            for j in lo.y as usize..=(hi.y as usize).min(size.1 - 1) {
                for i in lo.x as usize..=(hi.x as usize).min(size.0 - 1) {
                    let k = j * size.0 + i;
                    raw[k] = raw[k].max(-reach(vec2(i as f32, j as f32) * STEP));
                }
            }
        };
        for r in &rooms {
            carve(r.mid, r.half, &|p| r.reach(p));
        }
        for h in &passages {
            carve((h.a + h.b) * 0.5, (h.b - h.a).abs() * 0.5 + vec2(h.half, h.half), &|p| h.reach(p));
        }
        let loops = outline(&raw, size)?;
        let wall = distances(&raw, size, &loops);
        Some((Self::bare(rooms, passages, cols, rows, size, wall), loops, rows))
    }

    /// A map with nothing in it yet but its rock and floor.
    fn bare(rooms: Vec<Room>, passages: Vec<Passage>, cols: usize, rows: usize, size: (usize, usize), wall: Vec<f32>) -> Self {
        let nav = (cols * 2, rows * 2);
        Self {
            rooms, passages, size,
            pools: Vec::new(), edges: Vec::new(), lamps: Vec::new(), runners: Vec::new(), medals: Vec::new(),
            monuments: Vec::new(), packs: Vec::new(), start: Vec2::ZERO, gate: Vec2::ZERO, shrines: Vec::new(), vaults: Vec::new(), arches: Vec::new(), secrets: Vec::new(),
            solid: wall.clone(), water: vec![-FAR; wall.len()], wall,
            slabs: Vec::new(), cols, nav, open: Vec::new(), links: Vec::new(), seen: vec![false; nav.0 * nav.1], sketch: 0,
            open_world: false, portals: Vec::new(), folk: Vec::new(), who: Vec::new(), altars: Vec::new(), stones: Vec::new(), thrones: Vec::new(),
            site: None, land: None, patches: Vec::new(), arena: Vec2::ZERO, colossus: None, wonders: Vec::new(), marks: Vec::new(),
        }
    }

    /// Places that nothing may be set down on.
    fn landmarks(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.portals.iter().map(|p| p.0).chain(self.folk.iter().copied()).chain(self.altars.iter().copied())
            .chain(self.stones.iter().copied()).chain(self.thrones.iter().map(|t| t.0))
    }

    /// Lights up everything of the rooms and ways walked before.
    pub fn recall(&mut self, found: u64) {
        let known = |i: usize| i < 64 && found & (1 << i) != 0;
        for i in 0..self.seen.len() {
            let at = self.cell_mid(i);
            let room = (0..self.rooms.len()).any(|r| known(r) && self.rooms[r].reach(at) < 40.0);
            let way = self.passages.iter().any(|h| (known(h.rooms.0) || known(h.rooms.1)) && h.reach(at) < 40.0);
            self.seen[i] |= room || way;
        }
        self.sketch += 1;
    }

    // ------------------------------------------------------------ asking about places

    /// Distance to the nearest wall: positive on the floor.
    pub fn wall(&self, p: Vec2) -> f32 {
        bilinear(&self.wall, self.size, p)
    }
    /// Distance to anything that stops a body: walls, pools, pillars.
    pub fn free(&self, p: Vec2) -> f32 {
        bilinear(&self.solid, self.size, p)
    }
    /// How far into a pool, or a negative distance from one.
    pub fn depth(&self, p: Vec2) -> f32 {
        bilinear(&self.water, self.size, p)
    }
    pub fn extent(&self) -> Vec2 {
        vec2(self.size.0 as f32 - 1.0, self.size.1 as f32 - 1.0) * STEP
    }
    /// Whether light from `solid` things should be blocked here: walls and pillars, not pools.
    pub fn shade(&self, i: usize) -> (f32, f32) {
        (self.wall[i], if self.water[i] > -30.0 { self.wall[i] } else { self.solid[i] })
    }

    /// Moves a round body out of anything solid.
    pub fn slide(&self, p: Vec2, body: f32) -> Vec2 {
        let body = body - SLACK;
        let mut p = p.clamp(Vec2::ZERO, self.extent());
        for _ in 0..4 {
            let gap = body - self.free(p);
            if gap <= 0.0 {
                break;
            }
            let e = 7.0;
            let slope = vec2(
                self.free(p + vec2(e, 0.0)) - self.free(p - vec2(e, 0.0)),
                self.free(p + vec2(0.0, e)) - self.free(p - vec2(0.0, e)),
            );
            let way = slope.normalize_or_zero();
            p += if way == Vec2::ZERO { vec2(0.6, 0.8) } else { way } * (gap + 0.2);
        }
        // Wedged somewhere impossible: step back onto open floor. Bodies too big for a corridor are not
        // wedged in it, only squeezed.
        if self.free(p) < (body - 2.5).min(14.0) { self.cell_mid(self.footing(p)) } else { p }
    }

    /// The furthest point from `a` towards `b` that a body can reach in a straight line.
    pub fn trace(&self, a: Vec2, b: Vec2, body: f32) -> Vec2 {
        let long = a.distance(b);
        let way = (b - a).normalize_or_zero();
        let mut t = 0.0;
        while t < long {
            let gap = self.free(a + way * t) - body;
            if gap < 0.0 && t > 0.0 {
                return self.slide(a + way * (t - 4.0).max(0.0), body);
            }
            t += gap.max(6.0);
        }
        self.slide(b, body)
    }

    /// Where something thrown from `a` at `b` comes down: short of the first wall.
    pub fn throw(&self, a: Vec2, b: Vec2) -> Vec2 {
        let long = a.distance(b);
        let way = (b - a).normalize_or_zero();
        let mut t = 0.0;
        while t < long {
            let gap = self.wall(a + way * t) - 10.0;
            if gap < 0.0 {
                return a + way * (t - 8.0).max(0.0);
            }
            t += gap.max(6.0);
        }
        b
    }

    /// Whether nothing but air lies between two points. Pools and pillars do not block it.
    pub fn sight(&self, a: Vec2, b: Vec2) -> bool {
        let long = a.distance(b);
        let way = (b - a).normalize_or_zero();
        let mut t = 8.0;
        while t < long - 8.0 {
            let gap = self.wall(a + way * t);
            if gap < 1.0 {
                return false;
            }
            t += gap.max(7.0);
        }
        true
    }

    /// Whether a body can walk straight from one point to the other.
    pub fn walkable(&self, a: Vec2, b: Vec2, body: f32) -> bool {
        let long = a.distance(b);
        let way = (b - a).normalize_or_zero();
        // Somebody already pressed against something may still leave it.
        let tight = (self.free(a) - 0.25).min(body - SLACK);
        let mut t = 6.0;
        while t < long {
            let gap = self.free(a + way * t) - if t < 40.0 { tight } else { body };
            if gap < 0.0 {
                return false;
            }
            t += gap.max(6.0);
        }
        true
    }

    /// The room this place belongs to: the one it is in, or the nearest.
    pub fn room_at(&self, p: Vec2) -> usize {
        let by = |i: &usize, j: &usize| self.rooms[*i].reach(p).total_cmp(&self.rooms[*j].reach(p));
        (0..self.rooms.len()).min_by(by).unwrap_or(0)
    }
    /// A colour of the light and air about `p`: the regions' own, mixed.
    pub fn mood(&self, p: Vec2, pick: impl Fn(&crate::zones::Theme) -> [f32; 3]) -> [f32; 3] {
        crate::zones::blend(self.weights(p), pick)
    }

    /// The light of an open sky as clouds go over: their shadows drift across the ground, and over everyone on it.
    pub fn under_clouds(&self, p: Vec2, time: f32, sky: [f32; 3]) -> [f32; 3] {
        if self.land.is_none() || !self.zone_at(p).open_sky() {
            return sky;
        }
        let at = (p + vec2(time * 46.0, time * 17.0)) / 760.0;
        let bank = |q: Vec2, n: i32| {
            let (c, f) = (q.floor(), q - q.floor());
            let f = f * f * (vec2(3.0, 3.0) - 2.0 * f);
            let v = |x: i32, y: i32| crate::art::unit(crate::art::hash(c.x as i32 + x + n * 57, c.y as i32 + y), 6);
            let (a, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * f.x, v(0, 1) + (v(1, 1) - v(0, 1)) * f.x);
            a + (b - a) * f.y
        };
        let thick = bank(at, 0) * 0.68 + bank(at * 2.3, 1) * 0.32;
        let k = 1.10 - 0.42 * ((thick - 0.36) / 0.34).clamp(0.0, 1.0);
        // What light is left in the shade of a cloud is a little bluer.
        [sky[0] * k, sky[1] * (k + 0.012), sky[2] * (k + 0.045 * (1.1 - k) / 0.42)]
    }

    pub fn zone_at(&self, p: Vec2) -> Zone {
        self.rooms[self.owner(p)].zone
    }
    /// The room whose colours a place wears. A corridor belongs half to each of its rooms.
    fn owner(&self, p: Vec2) -> usize {
        let near = self.room_at(p);
        if self.rooms[near].reach(p) > -20.0 {
            if let Some(h) = self.passages.iter().find(|h| h.reach(p) < 60.0) {
                let (a, b) = h.doors;
                let half = (p - (a + b) * 0.5).dot(b - a);
                return if half < 0.0 { h.rooms.0 } else { h.rooms.1 };
            }
        }
        near
    }
    /// How much each region colours a place, in `ZONES` order; adds up to one.
    pub fn weights(&self, p: Vec2) -> [f32; ZONES.len()] {
        let mut w = [0.0f32; ZONES.len()];
        for r in &self.rooms {
            // A room a long way off adds nothing that could be seen.
            let out = (p - r.mid).abs() - r.half;
            if out.x.max(out.y) < 500.0 {
                w[r.zone as usize] += (-r.reach(p).max(0.0) / 70.0).exp();
            }
        }
        let sum = w.iter().sum::<f32>();
        if sum > 1e-9 { w.map(|k| k / sum) } else { [1.0 / ZONES.len() as f32; ZONES.len()] }
    }
    pub fn slab(&self, x: i32, y: i32) -> Option<Slab> {
        if x < 0 || y < 0 || x as usize >= self.cols {
            return None;
        }
        self.slabs.get(y as usize * self.cols + x as usize).copied().flatten()
    }

    // ------------------------------------------------------------ finding a way

    pub fn cell(&self, p: Vec2) -> usize {
        let x = ((p.x / NAV) as usize).min(self.nav.0 - 1);
        let y = ((p.y / NAV) as usize).min(self.nav.1 - 1);
        y * self.nav.0 + x
    }
    pub fn cell_mid(&self, i: usize) -> Vec2 {
        vec2((i % self.nav.0) as f32 + 0.5, (i / self.nav.0) as f32 + 0.5) * NAV
    }
    pub fn nav_size(&self) -> (usize, usize) {
        self.nav
    }
    pub fn is_open(&self, i: usize) -> bool {
        self.open[i]
    }

    /// The nearest place to `p` that a body can stand on and walk from.
    pub fn footing(&self, p: Vec2) -> usize {
        let at = self.cell(p);
        if self.open[at] {
            return at;
        }
        let (cx, cy) = ((at % self.nav.0) as i32, (at / self.nav.0) as i32);
        for r in 1..24i32 {
            let ring = (-r..=r).flat_map(|k| [(k, -r), (k, r), (-r, k), (r, k)]);
            let best = ring
                .map(|(dx, dy)| (cx + dx, cy + dy))
                .filter(|&(x, y)| x >= 0 && y >= 0 && (x as usize) < self.nav.0 && (y as usize) < self.nav.1)
                .map(|(x, y)| y as usize * self.nav.0 + x as usize)
                .filter(|&i| self.open[i])
                .min_by(|&i, &j| self.cell_mid(i).distance(p).total_cmp(&self.cell_mid(j).distance(p)));
            if let Some(i) = best {
                return i;
            }
        }
        at
    }

    /// Fills `flow` with the way to `goal` from everywhere. Does nothing if it already leads there.
    pub fn lead(&self, flow: &mut Flow, goal: Vec2) {
        let goal = self.footing(goal);
        if flow.goal == Some(goal) {
            return;
        }
        flow.goal = Some(goal);
        flow.steps.clear();
        flow.steps.resize(self.open.len(), NOWHERE);
        // Straight steps cost 5 and slanted ones 7, so eight buckets are enough.
        let mut buckets: [Vec<u32>; 8] = Default::default();
        flow.steps[goal] = 0;
        buckets[0].push(goal as u32);
        let w = self.nav.0 as i32;
        let (mut now, mut idle) = (0u16, 0);
        while idle < 8 {
            let list = std::mem::take(&mut buckets[now as usize % 8]);
            if list.is_empty() {
                idle += 1;
                now += 1;
                continue;
            }
            idle = 0;
            for i in list {
                let i = i as usize;
                if flow.steps[i] != now {
                    continue;
                }
                for (k, (dx, dy)) in NEXT.into_iter().enumerate() {
                    if self.links[i] & (1 << k) == 0 {
                        continue;
                    }
                    let j = (i as i32 + dy * w + dx) as usize;
                    let cost = now + if dx != 0 && dy != 0 { 7 } else { 5 };
                    if cost < flow.steps[j] {
                        flow.steps[j] = cost;
                        buckets[cost as usize % 8].push(j as u32);
                    }
                }
            }
        }
    }

    /// World distance along the way from `p` to the flow's goal, if there is one.
    pub fn trek(&self, flow: &Flow, p: Vec2) -> Option<f32> {
        let s = *flow.steps.get(self.footing(p))?;
        (s != NOWHERE).then_some(f32::from(s) * NAV / 5.0)
    }

    /// Where to head from `p` to follow the flow: the furthest of the next few steps in a clear line.
    pub fn follow(&self, flow: &Flow, p: Vec2, body: f32) -> Option<Vec2> {
        let steps = |i: usize| flow.steps.get(i).copied().unwrap_or(NOWHERE);
        let body = body.min(CLEAR);
        let (w, h) = (self.nav.0 as i32, self.nav.1 as i32);
        let here = self.cell(p);
        let mut i = here;
        if !self.open[here] || steps(here) == NOWHERE {
            // Pressed against something: begin from a cell on this side of it.
            let (cx, cy) = (here as i32 % w, here as i32 / w);
            let near = (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (cx + dx, cy + dy)));
            i = near
                .filter(|&(x, y)| x >= 0 && y >= 0 && x < w && y < h)
                .map(|(x, y)| (y * w + x) as usize)
                .filter(|&i| self.open[i] && steps(i) != NOWHERE)
                .map(|i| {
                    let at = self.cell_mid(i);
                    (i, at.distance(p) + if self.walkable(p, at, body) { 0.0 } else { 400.0 })
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or_else(|| self.footing(p), |a| a.0);
            if steps(i) == NOWHERE {
                return None;
            }
        }
        let start = i;
        let mut best = None;
        let mut after = None;
        for _ in 0..6 {
            let mut next = i;
            for (k, (dx, dy)) in NEXT.into_iter().enumerate() {
                let j = (i as i32 + dy * w + dx) as usize;
                if self.links[i] & (1 << k) != 0 && steps(j) < steps(next) {
                    next = j;
                }
            }
            if next == i {
                break;
            }
            i = next;
            after = after.or(Some(self.cell_mid(i)));
            // Cutting a corner takes a little to spare, or the next pace could lose sight of the goal.
            if !self.walkable(p, self.cell_mid(i), if best.is_some() { body + SLACK } else { body }) {
                break;
            }
            best = Some(self.cell_mid(i));
        }
        if best.is_some() {
            return best;
        }
        // Only brushing a corner: carry on, and sliding along it does the rest. From the middle of a
        // cell the way to the next is known to be clear, so being a step off it does not matter.
        let slim = body - if self.cell_mid(start).distance(p) < 5.0 { 4.5 } else { SLACK };
        if let Some(next) = after.filter(|next| self.walkable(p, *next, slim)) {
            return Some(next);
        }
        // Of all the places close by that can be walked straight to, take the one with the shortest
        // way on: every step then brings the goal nearer, so nobody pushes against a corner for ever.
        let (cx, cy) = (here as i32 % w, here as i32 / w);
        let around = (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (cx + dx, cy + dy)));
        let way_out = around
            .filter(|&(x, y)| x >= 0 && y >= 0 && x < w && y < h)
            .map(|(x, y)| (y * w + x) as usize)
            .filter(|&i| self.open[i] && steps(i) != NOWHERE)
            .map(|i| (self.cell_mid(i), f32::from(steps(i)) * NAV / 5.0))
            .filter(|(at, _)| at.distance(p) > 3.0 && self.walkable(p, *at, body))
            .min_by(|a, b| (a.1 + a.0.distance(p)).total_cmp(&(b.1 + b.0.distance(p))));
        way_out.map(|w| w.0).or_else(|| self.squeeze(p, body)).or(after).or(Some(self.cell_mid(start)))
    }

    /// The way out of a nook the path grid is too coarse to see into: feels around in small steps for
    /// the nearest open ground, and answers with a place a little way along that path.
    fn squeeze(&self, p: Vec2, body: f32) -> Option<Vec2> {
        const STEP: f32 = 8.0;
        const REACH: i32 = 16;
        const SIDE: i32 = REACH * 2 + 1;
        let at = |i: usize| p + vec2((i as i32 % SIDE - REACH) as f32, (i as i32 / SIDE - REACH) as f32) * STEP;
        let floor = self.free(p).min(body) - 5.0;
        let start = (REACH * SIDE + REACH) as usize;
        let mut from = vec![usize::MAX; (SIDE * SIDE) as usize];
        from[start] = start;
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            let q = at(i);
            let cell = self.cell(q);
            if i != start && self.open[cell] && self.free(q) >= body && self.walkable(q, self.cell_mid(cell), body) {
                let mut path = vec![i];
                while path[path.len() - 1] != start {
                    path.push(from[path[path.len() - 1]]);
                }
                return Some(at(path[path.len().saturating_sub(4)]));
            }
            for (dx, dy) in NEXT {
                let (x, y) = (i as i32 % SIDE + dx, i as i32 / SIDE + dy);
                if x < 0 || y < 0 || x >= SIDE || y >= SIDE {
                    continue;
                }
                let j = (y * SIDE + x) as usize;
                if from[j] == usize::MAX && self.free(at(j)) >= floor {
                    from[j] = i;
                    queue.push_back(j);
                }
            }
        }
        None
    }

    /// Marks what can be seen from `p` as explored.
    pub fn explore(&mut self, p: Vec2) {
        let r = (620.0 / NAV) as i32;
        let (cx, cy) = ((p.x / NAV) as i32, (p.y / NAV) as i32);
        let mut news = false;
        for y in (cy - r).max(0)..=(cy + r).min(self.nav.1 as i32 - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.nav.0 as i32 - 1) {
                let i = y as usize * self.nav.0 + x as usize;
                if self.seen[i] {
                    continue;
                }
                let at = self.cell_mid(i);
                let far = at.distance(p);
                // Look a little short of the cell, so walls themselves come into view.
                if self.wall(at) > -NAV && far < 620.0 && !self.hidden_at(at) && self.sight(p, at.lerp(p, 36.0 / far.max(37.0))) {
                    self.seen[i] = true;
                    news = true;
                }
            }
        }
        if news {
            self.sketch += 1;
        }
    }

    // ------------------------------------------------------------ building

    /// Turns the outline into stretches of wall and hangs lights on them.
    fn build_walls(&mut self, loops: &[Vec<Vec2>], rng: &mut Rng) {
        for pts in loops {
            let n = pts.len();
            let dir: Vec<Vec2> = (0..n).map(|i| (pts[(i + 1) % n] - pts[i]).normalize_or_zero()).collect();
            let normal = |i: usize| dir[i % n].perp();
            let tall = |i: usize| normal(i).y > 0.2;
            // Behind the walls of the open maps there may be another road close by, which they must not hide.
            let room = |p: Vec2| {
                let mut d = 40.0;
                while d < 260.0 && self.wall(p - vec2(0.0, d)) < 0.0 {
                    d += 10.0;
                }
                ((d - 16.0) * 0.8).clamp(LOW + 14.0, TALL)
            };
            let low: Vec<f32> = (0..n).map(|i| {
                if self.land.is_none() {
                    return TALL;
                }
                let mid = (pts[i] + pts[(i + 1) % n]) * 0.5;
                room(mid).min(room(pts[i])).min(room(pts[(i + 1) % n]))
            }).collect();
            let high = |i: usize| match (tall(i), tall(i + n - 1)) {
                (true, true) => low[i % n].min(low[(i + n - 1) % n]),
                (true, false) => low[i % n],
                (false, true) => low[(i + n - 1) % n],
                _ => LOW,
            };
            let out = |i: usize| {
                let m = (normal(i) + normal(i + n - 1)).normalize_or_zero();
                let k = m.dot(normal(i)).max(0.62);
                pts[i % n] - m * (COPING / k)
            };
            // Begin where a tall face begins, so each face's painting runs on unbroken.
            let from = (0..n).find(|&i| tall(i) && !tall(i + n - 1)).unwrap_or(0);
            let mut run: Vec<usize> = Vec::new();
            let mut u = vec![0.0f32; n];
            let mut faces: Vec<(Vec<usize>, f32)> = Vec::new();
            for k in 0..=n {
                let i = (from + k) % n;
                if k < n && normal(i).y > 0.02 {
                    run.push(i);
                } else if !run.is_empty() {
                    let long: f32 = run.iter().map(|&i| pts[i].distance(pts[(i + 1) % n])).sum();
                    // A bay of the painting falls on the middle of the wall.
                    let start = SLAB / 2.0 + SLAB * rng.below(8) as f32 - long / 2.0;
                    let mut at = start.rem_euclid(REPEAT);
                    for &i in &run {
                        u[i] = at;
                        at += pts[i].distance(pts[(i + 1) % n]);
                    }
                    faces.push((std::mem::take(&mut run), long));
                }
            }
            // The outsides of low walls carry on from where the last face ended.
            let mut at = 0.0;
            for k in 0..n {
                let i = (from + k) % n;
                if normal(i).y > 0.02 {
                    at = u[i];
                } else {
                    u[i] = at;
                }
                at = (at + pts[i].distance(pts[(i + 1) % n])).rem_euclid(REPEAT);
            }
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let zone = self.zone_at((a + b) * 0.5 + normal(i) * 40.0);
                self.edges.push(Edge {
                    a, b, high: (high(i), high((i + 1) % n)), out: (out(i), out((i + 1) % n)), normal: normal(i),
                    u: (u[i], u[i] + a.distance(b)), zone,
                });
            }
            for (list, long) in faces {
                let mut arc = 0.0;
                for i in list {
                    let (a, b) = (pts[i], pts[(i + 1) % n]);
                    let span = a.distance(b);
                    let zone = self.zone_at((a + b) * 0.5 + normal(i) * 40.0);
                    for &(at, height, [r, g, b], radius, flame) in wall_lights(zone) {
                        let color = Color::new(r, g, b, 1.0);
                        let mut t = (at - u[i]).rem_euclid(REPEAT);
                        while t < span {
                            // Not right at the end of a wall, where a doorway or a corner begins.
                            if tall(i) && arc + t > 44.0 && arc + t < long - 44.0 {
                                let pos = a + dir[i] * t + normal(i) * 30.0;
                                self.lamps.push(Lamp { pos, hook: pos - normal(i) * 30.0, high: height, color, radius, flame, salt: rng.below(1000) as u32 });
                            }
                            t += REPEAT;
                        }
                    }
                    arc += span;
                }
            }
        }
    }

    /// Whether something `r` across can stand here without blocking a way through.
    fn roomy(&self, p: Vec2, r: f32) -> bool {
        let shore = self.pools.iter().map(|w| -w.depth(p)).fold(FAR, f32::min);
        self.wall(p) > r
            && shore > r + 26.0
            // Somebody has to be able to squeeze past on one side at least.
            && self.wall(p).max(shore) > r + 84.0
            && self.monuments.iter().all(|m| m.pos.distance(p) > m.radius.max(24.0) + r + 34.0)
            && self.doors().all(|d| d.distance(p) > r + 150.0)
            // Corridors stay clear, and so does the straight way through the open land.
            && (!self.open_world && self.land.is_none() || self.off_road(p) > r + 70.0)
            && self.rooms.iter().any(|q| q.reach(p) < -24.0)
            && p.distance(self.start) > r + 150.0
            && p.distance(self.gate) > r + 190.0
            && self.shrines.iter().chain(&self.vaults).all(|s| s.distance(p) > r + 110.0)
            && self.landmarks().all(|s| s.distance(p) > r + 130.0)
            && self.wonders.iter().all(|w| w.0.distance(p) > r + w.1.wide() + 60.0)
    }

    /// How far `p` is from the straight ways between the places.
    fn off_road(&self, p: Vec2) -> f32 {
        self.passages.iter().map(|h| {
            let way = h.b - h.a;
            let t = ((p - h.a).dot(way) / way.length_squared().max(1.0)).clamp(0.0, 1.0);
            (h.a + way * t).distance(p)
        }).fold(FAR * 100.0, f32::min)
    }

    fn doors(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.passages.iter().flat_map(|h| [h.doors.0, h.doors.1])
    }

    fn stand(&mut self, pos: Vec2, kind: Scenery) -> bool {
        let radius = kind.girth();
        if !self.roomy(pos, radius.max(16.0) + 8.0) {
            return false;
        }
        self.monuments.push(Monument { pos, kind, radius });
        true
    }

    fn furnish(&mut self, rng: &mut Rng) {
        let pick = |role: Role| self.rooms.iter().find(|r| r.role == role);
        self.start = pick(Role::Start).map_or(Vec2::ZERO, |r| r.mid);
        if let Some(r) = self.rooms.iter().find(|r| matches!(r.role, Role::Gate | Role::Arena)) {
            self.gate = r.mid - vec2(0.0, (r.half.y * 0.42 / 48.0).round() * 48.0);
        }
        self.shrines = self.rooms.iter().filter(|r| r.role == Role::Shrine).map(|r| r.mid).collect();
        self.vaults = self.rooms.iter().filter(|r| r.role == Role::Vault).map(|r| r.mid).collect();

        self.arches = self.passages.iter().filter(|h| !h.across() && [h.rooms.0, h.rooms.1].iter().all(|&r| self.rooms[r].role != Role::Secret))
            .map(|h| if h.a.y > h.b.y { h.doors.0 } else { h.doors.1 } - vec2(0.0, 24.0)).collect();
        for h in &self.passages {
            // Each half of a corridor is dressed in the colours of the room it leads to.
            let mid = (h.doors.0 + h.doors.1) * 0.5;
            let way = (h.b - h.a).normalize_or_zero();
            for (from, to, room) in [(h.a, mid, h.rooms.0), (mid, h.b, h.rooms.1)] {
                let r = &self.rooms[room];
                let (a, b) = if room == h.rooms.0 { (h.doors.0 + way * 24.0, to) } else { (from, h.doors.1 - way * 24.0) };
                self.runners.push(Runner { a, b, zone: r.zone });
            }
        }

        for i in 0..self.rooms.len() {
            let (mid, half, role, zone, form) = {
                let r = &self.rooms[i];
                (r.mid, r.half, r.role, r.zone, r.form)
            };
            let big = half.x > 430.0 && half.y > 280.0;
            let medal = matches!(role, Role::Arena | Role::Start) || (big && form != Form::Cave && role != Role::Gate && rng.chance(0.45));
            if medal {
                // Snap to the slab grid so the emblem replaces whole slabs.
                let at = ((mid - vec2(1.5, 1.5) * SLAB) / SLAB + vec2(0.5, 0.5)).floor() * SLAB + vec2(1.5, 1.5) * SLAB;
                self.medals.push((at, zone));
            }
            if role == Role::Fight && rng.chance(if medal { 0.75 } else { 0.9 }) {
                let centre = !medal && rng.chance(0.55);
                self.dig(i, centre, rng);
            } else if role == Role::Arena {
                self.dig(i, false, rng);
            }
            self.pillars(i, medal, rng);
            self.fittings(i, rng);
        }
        self.place_packs(rng);
    }

    /// A great pool in the middle, or smaller ones in the corners, clear of the doors.
    fn dig(&mut self, room: usize, centre: bool, rng: &mut Rng) {
        let (mid, half, zone, form) = {
            let r = &self.rooms[room];
            (r.mid, r.half, r.zone, r.form)
        };
        let square = !matches!(form, Form::Cave | Form::Round) && zone != Zone::Grotto && rng.chance(0.6);
        let mut plans: Vec<(Vec2, Vec2)> = Vec::new();
        if centre {
            plans.push((mid, half * vec2(rng.range(0.40, 0.54), rng.range(0.30, 0.42))));
        } else {
            for (sx, sy) in [(-1.0, -1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)] {
                if rng.chance(0.72) {
                    let size = vec2(rng.range(95.0, 170.0), rng.range(66.0, 105.0));
                    plans.push((mid + vec2(sx * (half.x - size.x - 92.0), sy * (half.y - size.y - 86.0)), size));
                }
            }
        }
        for (at, size) in plans {
            let ring = (0..20).map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 20.0;
                at + vec2(a.cos() * (size.x + 14.0), a.sin() * (size.y + 14.0))
            });
            let fits = ring.clone().all(|p| {
                self.wall(p) > if centre { 132.0 } else { 56.0 } && self.doors().all(|d| d.distance(p) > 120.0) && self.medals.iter().all(|m| m.0.distance(p) > 185.0)
            }) && self.pools.iter().all(|q| ring.clone().all(|p| q.depth(p) < -90.0));
            if fits {
                self.pools.push(Pool { mid: at, half: size, square, zone });
            }
        }
    }

    /// Pillars in rows, or in a circle in round rooms.
    fn pillars(&mut self, room: usize, medal: bool, rng: &mut Rng) {
        let (mid, half, role, zone, form) = {
            let r = &self.rooms[room];
            (r.mid, r.half, r.role, r.zone, r.form)
        };
        if half.x < 380.0 || matches!(role, Role::Shrine | Role::Vault) || form == Form::Cave {
            return;
        }
        let kind = match zone {
            Zone::Hall => Scenery::Pillar,
            Zone::Crypt => Scenery::Column,
            Zone::Forge => Scenery::Boiler,
            Zone::Grotto => Scenery::Stalagmite,
            Zone::Shrine => Scenery::Obelisk,
            Zone::Frost | Zone::Crater | Zone::Bone | Zone::Coast => Scenery::Column,
            Zone::Throne | Zone::Glass | Zone::Sky => Scenery::Obelisk,
            Zone::Heath | Zone::Chalk | Zone::Sand | Zone::Storm | Zone::Marrow => Scenery::Column,
            Zone::Library => Scenery::Pillar,
            Zone::Mine => Scenery::Crystals,
            Zone::Isle => Scenery::Column,
            Zone::Mire | Zone::Cinder => Scenery::Stalagmite,
        };
        if role == Role::Arena || form == Form::Round {
            let n = if role == Role::Arena { 10 } else { 6 };
            for k in 0..n {
                let a = (k as f32 + 0.5) * std::f32::consts::TAU / n as f32;
                self.stand(mid + vec2(a.cos() * (half.x - 120.0), a.sin() * (half.y - 105.0)), kind);
            }
        } else if medal || rng.chance(0.6) {
            let gap = if rng.chance(0.5) { 2.5 } else { 3.0 } * SLAB;
            let n = ((half.x - 110.0) / gap) as i32;
            for k in -n..=n {
                for side in [-1.0, 1.0] {
                    if k != 0 || !medal {
                        self.stand(mid + vec2(k as f32 * gap, side * (half.y - 1.35 * SLAB)), kind);
                    }
                }
            }
        }
    }

    /// Smaller things along the walls, things to smash, and lights on stands.
    fn fittings(&mut self, room: usize, rng: &mut Rng) {
        let (mid, role, zone, area) = {
            let r = &self.rooms[room];
            (r.mid, r.role, r.zone, r.half.x * r.half.y)
        };
        if role == Role::Secret {
            return;
        }
        // The town of the open land has its shelves set out along its north wall: see `secrets.rs`.
        let town = self.open_world && zone == Zone::Hall;
        let list: &[Scenery] = match zone {
            Zone::Hall => &[Scenery::Bookshelf, Scenery::Candelabra, Scenery::Statue, Scenery::Bookshelf, Scenery::Candelabra],
            Zone::Crypt => &[Scenery::Tomb, Scenery::Sarcophagus, Scenery::Bones, Scenery::Skulls, Scenery::Lamp, Scenery::Tomb],
            Zone::Forge => &[Scenery::Anvil, Scenery::Crucible, Scenery::Rack, Scenery::Brazier, Scenery::Crucible],
            Zone::Grotto => &[Scenery::Mushrooms, Scenery::Crystals, Scenery::Fern, Scenery::Fern, Scenery::Mushrooms, Scenery::Stalagmite, Scenery::Crystals],
            Zone::Frost | Zone::Crater | Zone::Throne | Zone::Bone | Zone::Coast | Zone::Glass | Zone::Sky => &[Scenery::Crystals, Scenery::Statue, Scenery::Candles],
            Zone::Shrine => &[Scenery::Font, Scenery::Candles, Scenery::Statue, Scenery::Skulls, Scenery::Candles, Scenery::Brazier],
            Zone::Heath => &[Scenery::Tomb, Scenery::Bones, Scenery::Fern, Scenery::Statue, Scenery::Lamp, Scenery::Skulls],
            Zone::Mire => &[Scenery::Fern, Scenery::Mushrooms, Scenery::Fern, Scenery::Bones, Scenery::Stalagmite, Scenery::Lamp],
            Zone::Sand => &[Scenery::Statue, Scenery::Sarcophagus, Scenery::Bones, Scenery::Lamp, Scenery::Column, Scenery::Skulls],
            Zone::Storm => &[Scenery::Statue, Scenery::Lamp, Scenery::Tomb, Scenery::Brazier, Scenery::Lamp],
            Zone::Marrow => &[Scenery::Bones, Scenery::Skulls, Scenery::Bones, Scenery::Fern, Scenery::Tomb, Scenery::Lamp],
            Zone::Library => &[Scenery::Bookshelf, Scenery::Candelabra, Scenery::Bookshelf, Scenery::Statue, Scenery::Candles, Scenery::Bookshelf],
            Zone::Mine => &[Scenery::Crystals, Scenery::Lamp, Scenery::Anvil, Scenery::Crystals, Scenery::Rack, Scenery::Stalagmite],
            Zone::Isle => &[Scenery::Column, Scenery::Obelisk, Scenery::Brazier, Scenery::Column, Scenery::Stalagmite, Scenery::Bones],
            Zone::Chalk => &[Scenery::Bones, Scenery::Skulls, Scenery::Bones, Scenery::Tomb, Scenery::Lamp],
            Zone::Cinder => &[Scenery::Stalagmite, Scenery::Crystals, Scenery::Skulls, Scenery::Brazier, Scenery::Bones],
        };
        let want = (area / 26000.0) as usize + 3;
        let mut tries = 0;
        let mut set = 0;
        while set < want && tries < want * 8 {
            tries += 1;
            let a = rng.range(0.0, std::f32::consts::TAU);
            // Walk outwards until the wall is close, then set it down.
            let way = vec2(a.cos(), a.sin());
            let kind = list[rng.below(list.len())];
            let near = kind.girth().max(20.0) + rng.range(14.0, 60.0);
            let mut p = mid;
            while self.wall(p + way * 12.0) > near && p.distance(mid) < 1700.0 {
                p += way * 12.0;
            }
            if !(town && kind == Scenery::Bookshelf) && self.stand(p, kind) {
                set += 1;
            }
        }
        if matches!(role, Role::Gate | Role::Arena) {
            for s in [-1.0, 1.0] {
                let pos = self.gate + vec2(s * 205.0, 40.0);
                if self.wall(pos) > 60.0 {
                    self.monuments.push(Monument { pos, kind: Scenery::Brazier, radius: Scenery::Brazier.girth() });
                }
            }
        }
        for m in &self.monuments[..] {
            if let Some((high, color, radius, flame)) = m.kind.light(zone) {
                if self.rooms[room].reach(m.pos) < 0.0 && !self.lamps.iter().any(|l| l.pos.distance(m.pos) < 3.0) {
                    self.lamps.push(Lamp { pos: m.pos, hook: m.pos, high, color, radius, flame, salt: rng.below(1000) as u32 });
                }
            }
        }
    }

    /// Barrels, crates and urns in huddles near the walls.
    pub fn clutter(&self, rng: &mut Rng) -> Vec<Prop> {
        let mut out: Vec<Prop> = Vec::new();
        for r in &self.rooms {
            // The lobby is kept swept.
            if self.land == Some(0) {
                break;
            }
            let huddles = match r.role {
                Role::Vault => 3,
                Role::Shrine => 1,
                Role::Secret => 0,
                _ => 2 + rng.below(3),
            };
            for _ in 0..huddles {
                let a = rng.range(0.0, std::f32::consts::TAU);
                let way = vec2(a.cos(), a.sin());
                let mut p = r.mid;
                while self.wall(p + way * 12.0) > 62.0 && p.distance(r.mid) < 900.0 {
                    p += way * 12.0;
                }
                let chest = rng.below(9) == 0;
                for n in 0..2 + rng.below(4) {
                    let pos = p + vec2(rng.range(-46.0, 46.0), rng.range(-34.0, 34.0));
                    let apart = out.iter().all(|q| q.pos.distance(pos) > 27.0);
                    if self.free(pos) < 24.0 || !apart || pos.distance(self.start) < 170.0 || pos.distance(self.gate) < 190.0 || self.landmarks().any(|s| s.distance(pos) < 150.0) {
                        continue;
                    }
                    let kind = if n == 0 && chest {
                        PropKind::Chest
                    } else {
                        [PropKind::Barrel, PropKind::Crate, PropKind::Urn, PropKind::Barrel][rng.below(4)]
                    };
                    out.push(Prop { pos, kind, broken: false });
                }
            }
        }
        out
    }

    fn place_packs(&mut self, rng: &mut Rng) {
        for i in 0..self.rooms.len() {
            let r = &self.rooms[i];
            let n = match r.role {
                Role::Fight => ((r.half.x * r.half.y) / 62000.0) as usize + 1,
                Role::Vault => 1,
                Role::Gate => 2,
                _ => 0,
            };
            let mut set: Vec<Vec2> = Vec::new();
            for _ in 0..60 {
                if set.len() == n {
                    break;
                }
                let p = r.mid + vec2(rng.range(-1.0, 1.0) * r.half.x, rng.range(-1.0, 1.0) * r.half.y);
                let clear = self.wall(p) > 95.0 && self.pools.iter().all(|w| w.depth(p) < -60.0)
                    && self.monuments.iter().all(|m| m.pos.distance(p) > m.radius + 46.0);
                if clear && set.iter().all(|q| q.distance(p) > 250.0) && p.distance(self.gate) > 150.0 {
                    set.push(p);
                }
            }
            self.packs.extend(set.into_iter().map(|pos| Pack { pos, room: i }));
        }
    }

    /// The round things that always stand where they are: shrines, vaults, altars, stones and gateposts.
    fn fixtures(&self) -> Vec<(Vec2, f32)> {
        // A floor's own gate and any portals on it, each as wide as it is drawn.
        let own = (self.gate != Vec2::ZERO && !self.open_world).then_some((self.gate, Door::Deep));
        let gate = own.into_iter().chain(self.portals.iter().copied()).flat_map(|(g, door)| {
            let (out, post) = match door {
                Door::Companions => (92.0, 38.0),
                Door::Oblivion => (108.0, 44.0),
                _ => (58.0, 30.0),
            };
            // Solid from post to post, but thin enough before the light for a hero to step up to it.
            [(-1.0, post, 0.0), (-0.5, 30.0, -8.0), (0.0, 30.0, -8.0), (0.5, 30.0, -8.0), (1.0, post, 0.0)].map(|(k, r, y)| (g + vec2(out * k, y), r))
        });
        self.shrines.iter().chain(&self.vaults).map(|&p| (p, 30.0))
            .chain(self.altars.iter().chain(&self.stones).map(|&p| (p, 26.0)))
            .chain(gate)
            // The crystals and portals against the walls of a painted place.
            .chain(self.marks.iter().map(|&p| (p, self.site.and_then(|s| s.mark()).map_or(0.0, |m| m.1 * 0.30))))
            .chain(self.wonders.iter().flat_map(|&(p, w)| w.stops().iter().map(move |&(x, r)| (p + vec2(x, 0.0), r))))
            .chain(self.colossus.into_iter().flat_map(|c| [-90.0, 0.0, 90.0].map(|x| (c + vec2(x * self.colossus_spread(), -20.0), 56.0))))
            .collect()
    }

    fn colossus_spread(&self) -> f32 {
        self.site.map_or(0.0, |s| s.colossus_width() / 420.0)
    }

    /// What is underfoot at `p`.
    pub fn ground(&self, p: Vec2) -> Option<Ground> {
        self.patches.iter().find(|q| ((p - q.mid) / q.half).length_squared() < 1.0).map(|q| q.ground)
    }

    /// Moves pillars and statues so the gap to a wall or a shore is either wide enough to walk through or
    /// plainly shut. One in between is where bodies used to jam.
    fn space_out(&mut self) {
        const SHUT: f32 = 20.0;
        const WIDE: f32 = 52.0;
        let wet = |map: &Self, p: Vec2| map.pools.iter().map(|q| -q.depth(p) - 6.0).fold(FAR, f32::min);
        for i in 0..self.monuments.len() {
            let Monument { pos: old, radius, .. } = self.monuments[i];
            if radius == 0.0 {
                continue;
            }
            let mut p = old;
            let awkward = |gap: f32| gap > SHUT && gap < WIDE;
            for _ in 0..3 {
                let near = self.wall(p).min(wet(self, p));
                let gap = near - radius;
                if !awkward(gap) {
                    break;
                }
                let at = |q: Vec2| self.wall(q).min(wet(self, q));
                let away = vec2(at(p + vec2(9.0, 0.0)) - at(p - vec2(9.0, 0.0)), at(p + vec2(0.0, 9.0)) - at(p - vec2(0.0, 9.0))).normalize_or_zero();
                // Towards a wall if that is nearer, but never into the water.
                let shut = gap < (SHUT + WIDE) * 0.5 && wet(self, p) > near + 60.0;
                p += away * if shut { SHUT - 10.0 - gap } else { WIDE + 1.0 - gap };
            }
            if p == old {
                continue;
            }
            self.monuments[i].pos = p;
            for lamp in self.lamps.iter_mut().filter(|l| l.pos.distance(old) < 1.0) {
                lamp.pos += p - old;
                lamp.hook += p - old;
            }
        }
        // Pillars that ended up with such a gap to something else that stands: they go.
        let fixed = self.fixtures();
        let mut keep: Vec<Monument> = Vec::new();
        for m in std::mem::take(&mut self.monuments) {
            let jams = |&(at, r): &(Vec2, f32)| m.radius > 0.0 && at.distance(m.pos) - r - m.radius < WIDE - 2.0;
            let others = keep.iter().filter(|q| q.radius > 0.0).map(|q| (q.pos, q.radius));
            if others.chain(fixed.iter().copied()).any(|q| jams(&q)) {
                self.lamps.retain(|l| l.pos.distance(m.pos) > 1.0);
            } else {
                keep.push(m);
            }
        }
        self.monuments = keep;
    }

    /// Changes which gates stand, and makes the new ones as solid as those the map was made with.
    pub fn regate(&mut self, change: impl FnOnce(&mut Self)) {
        let stood = |map: &Self| {
            let mut all: Vec<(u32, u32)> = map.portals.iter().map(|p| (p.0.x.to_bits(), p.0.y.to_bits())).collect();
            all.sort_unstable();
            all
        };
        let was = stood(self);
        change(self);
        if stood(self) != was {
            self.settle();
        }
    }

    /// Writes pools and solid things into the grids once everything stands.
    pub fn settle(&mut self) {
        let (w, h) = self.size;
        self.solid.clone_from(&self.wall);
        self.water.fill(-FAR);
        for j in 0..h {
            for i in 0..w {
                let k = j * w + i;
                let p = vec2(i as f32, j as f32) * STEP;
                if self.wall[k] < -60.0 {
                    continue;
                }
                let water = self.pools.iter().map(|q| q.depth(p)).fold(self.water[k], f32::max);
                self.water[k] = water;
                self.solid[k] = self.solid[k].min(-water - 6.0);
            }
        }
        let round = self.monuments.iter().filter(|m| m.radius > 0.0).map(|m| (m.pos, m.radius)).chain(self.fixtures());
        for (c, r) in round {
            let span = |v: f32, n: usize| (((v - FAR) / STEP).max(0.0) as usize, (((v + FAR) / STEP) as usize + 1).min(n - 1));
            let ((x0, x1), (y0, y1)) = (span(c.x, w), span(c.y, h));
            for j in y0..=y1 {
                for i in x0..=x1 {
                    let d = vec2(i as f32, j as f32) * STEP;
                    let k = j * w + i;
                    self.solid[k] = self.solid[k].min(d.distance(c) - r);
                }
            }
        }
        self.open = (0..self.nav.0 * self.nav.1).map(|i| self.free(self.cell_mid(i)) > CLEAR).collect();
        self.link();
        // Gaps behind pillars that nobody can walk to do not count as open floor.
        let mut flow = Flow::default();
        self.lead(&mut flow, self.start);
        for (open, steps) in self.open.iter_mut().zip(&flow.steps) {
            *open &= *steps != NOWHERE;
        }
    }

    /// Works out which open cells lead to which.
    fn link(&mut self) {
        let (w, h) = (self.nav.0 as i32, self.nav.1 as i32);
        let mut links = vec![0u8; self.open.len()];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if !self.open[i] {
                    continue;
                }
                // Half of the directions; the other half are the same ways walked back.
                for k in [0, 2, 4, 5] {
                    let (dx, dy): (i32, i32) = NEXT[k];
                    let (x, y) = (x + dx, y + dy);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let j = (y * w + x) as usize;
                    if self.open[j] && self.walkable(self.cell_mid(i), self.cell_mid(j), 18.0) {
                        links[i] |= 1 << k;
                        links[j] |= 1 << [1, 0, 3, 2, 7, 6][k];
                    }
                }
            }
        }
        self.links = links;
    }

    /// Whether every door, pack and goal can be reached from the start.
    fn joined(&self) -> bool {
        let front = vec2(0.0, 80.0);
        let goals = self.shrines.iter().chain(&self.vaults).chain([&self.gate]).filter(|p| **p != Vec2::ZERO).map(|&p| p + front);
        let world = self.landmarks().map(|p| p + front);
        // The ways behind the town's shelves are meant to be shut.
        let doors = self.passages.iter().filter(|h| self.rooms.get(h.rooms.0).is_none_or(|r| r.role != Role::Secret)).flat_map(|h| [h.doors.0, h.doors.1]);
        doors.chain(self.packs.iter().map(|p| p.pos)).chain(goals).chain(world)
            .all(|p| self.cell_mid(self.footing(p)).distance(p) < 85.0)
    }

    /// Chooses the slab for every cell of floor.
    fn pave(&mut self, rows: usize, rng: &mut Rng) {
        let style: Vec<usize> = self.rooms.iter().map(|_| rng.below(4)).collect();
        let mut out = Vec::with_capacity(self.cols * rows);
        for y in 0..rows as i32 {
            for x in 0..self.cols as i32 {
                let mid = vec2(x as f32 + 0.5, y as f32 + 0.5) * SLAB;
                let near = [vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(-0.5, 0.5), vec2(0.5, 0.5), Vec2::ZERO, vec2(0.5, 0.0), vec2(-0.5, 0.0), vec2(0.0, 0.5), vec2(0.0, -0.5)];
                if near.iter().all(|o| self.wall(mid + *o * SLAB) < -8.0) {
                    out.push(None);
                    continue;
                }
                let n = self.owner(mid);
                let r = &self.rooms[n];
                let zone = r.zone;
                let mut slot = rng.below(12) as u8;
                let mut turn = rng.below(4) as u8;
                let luck = rng.unit();
                if luck < 0.13 {
                    slot = 12 + rng.below(4) as u8;
                } else if luck < 0.155 {
                    (slot, turn) = (24 + rng.below(4) as u8, 0);
                }
                if r.squared() && r.reach(mid) < 0.0 {
                    let d = mid - r.mid;
                    let on = |v: f32, h: f32| (v.abs() - (h - SLAB / 2.0)).abs() < 1.0;
                    let (ex, ey) = (on(d.x, r.half.x), on(d.y, r.half.y));
                    let straight = r.form == Form::Hall || (r.form == Form::Cut && (d.x.abs() + d.y.abs()) < r.half.x + r.half.y - 2.6 * SLAB);
                    let doorway = self.passages.iter().any(|h| h.reach(mid) < 0.0);
                    if straight && !doorway && (ex || ey) {
                        // The trim runs along the wall; corners turn it.
                        (slot, turn) = if ex && ey {
                            (17, match (d.x > 0.0, d.y > 0.0) { (false, false) => 0, (true, false) => 1, (true, true) => 2, (false, true) => 3 })
                        } else {
                            let turn = if ey { if d.y < 0.0 { 0 } else { 2 } } else if d.x > 0.0 { 1 } else { 3 };
                            (if (x + y) % 3 == 0 { 18 } else { 16 }, turn)
                        };
                    } else if luck >= 0.155 {
                        match style[n] {
                            0 => (slot, turn) = (if (x + y) % 2 == 0 { 20 } else { 21 } + 2 * (rng.below(3) == 0) as u8, 0),
                            1 if x % 3 == 0 && y % 3 == 0 => (slot, turn) = (if rng.chance(0.5) { 19 } else { 30 }, 0),
                            2 if (x + 2 * y) % 5 == 0 => (slot, turn) = (28 + rng.below(2) as u8, 0),
                            _ => {}
                        }
                    }
                }
                out.push(Some(Slab { zone, slot, turn }));
            }
        }
        self.slabs = out;
    }
}

/// Lights painted into each region's walls, as (place along the painting, height, colour, reach, flame).
fn wall_lights(zone: Zone) -> &'static [(f32, f32, [f32; 3], f32, f32)] {
    match zone {
        Zone::Hall => &[(48.0, 90.0, [0.95, 0.35, 1.15], 330.0, 0.0), (192.0, 118.0, [1.60, 0.92, 0.38], 380.0, 0.9), (432.0, 90.0, [0.40, 0.55, 1.35], 330.0, 0.0), (576.0, 118.0, [1.60, 0.92, 0.38], 380.0, 0.9)],
        Zone::Crypt => &[(144.0, 60.0, [0.15, 1.25, 1.15], 330.0, 0.0), (384.0, 118.0, [0.35, 1.30, 1.30], 370.0, 0.9), (528.0, 90.0, [0.25, 0.95, 1.20], 280.0, 0.0), (672.0, 118.0, [0.35, 1.30, 1.30], 370.0, 0.9)],
        Zone::Forge => &[(48.0, 60.0, [1.95, 0.85, 0.22], 370.0, 0.0), (240.0, 80.0, [2.05, 0.75, 0.15], 390.0, 0.0), (432.0, 60.0, [1.95, 0.85, 0.22], 370.0, 0.0), (624.0, 80.0, [2.05, 0.75, 0.15], 390.0, 0.0)],
        Zone::Grotto => &[(112.0, 50.0, [0.25, 1.10, 1.45], 340.0, 0.0), (300.0, 50.0, [0.45, 1.45, 0.70], 320.0, 0.0), (496.0, 50.0, [0.25, 1.10, 1.45], 340.0, 0.0), (679.0, 50.0, [0.45, 1.45, 0.70], 320.0, 0.0)],
        Zone::Crater => &[(144.0, 60.0, [0.80, 0.34, 1.45], 270.0, 0.0), (384.0, 118.0, [1.35, 0.92, 1.45], 370.0, 0.9), (528.0, 90.0, [0.60, 0.30, 1.20], 220.0, 0.0), (672.0, 118.0, [1.35, 0.92, 1.45], 370.0, 0.9)],
        Zone::Frost => &[(144.0, 60.0, [0.45, 0.85, 1.60], 340.0, 0.0), (384.0, 118.0, [0.70, 1.05, 1.60], 380.0, 0.9), (528.0, 90.0, [0.35, 0.75, 1.50], 290.0, 0.0), (672.0, 118.0, [0.70, 1.05, 1.60], 380.0, 0.9)],
        Zone::Bone => &[(144.0, 60.0, [1.55, 0.22, 0.18], 300.0, 0.0), (384.0, 118.0, [1.70, 0.80, 0.36], 370.0, 0.9), (528.0, 90.0, [1.40, 0.18, 0.16], 260.0, 0.0), (672.0, 118.0, [1.70, 0.80, 0.36], 370.0, 0.9)],
        Zone::Coast => &[(144.0, 60.0, [0.15, 1.20, 1.35], 330.0, 0.0), (384.0, 118.0, [0.45, 1.25, 1.35], 370.0, 0.9), (528.0, 90.0, [0.15, 1.05, 1.25], 290.0, 0.0), (672.0, 118.0, [0.45, 1.25, 1.35], 370.0, 0.9)],
        Zone::Glass => &[(48.0, 90.0, [1.70, 0.95, 0.25], 330.0, 0.0), (192.0, 118.0, [1.80, 1.20, 0.45], 380.0, 0.9), (432.0, 90.0, [1.70, 0.95, 0.25], 330.0, 0.0), (576.0, 118.0, [1.80, 1.20, 0.45], 380.0, 0.9)],
        Zone::Heath => &[(48.0, 86.0, [1.65, 0.85, 0.32], 340.0, 0.0), (240.0, 76.0, [1.60, 0.92, 0.42], 260.0, 0.0), (432.0, 86.0, [1.65, 0.85, 0.32], 340.0, 0.0), (624.0, 76.0, [1.60, 0.92, 0.42], 260.0, 0.0)],
        Zone::Mire => &[(48.0, 50.0, [0.12, 1.05, 0.98], 280.0, 0.0), (240.0, 86.0, [0.16, 1.30, 1.20], 350.0, 0.0), (480.0, 118.0, [1.60, 0.90, 0.42], 360.0, 0.9), (624.0, 86.0, [0.16, 1.30, 1.20], 350.0, 0.0)],
        Zone::Chalk => &[(96.0, 118.0, [1.60, 0.80, 0.42], 380.0, 0.9), (384.0, 118.0, [1.60, 0.80, 0.42], 380.0, 0.9), (528.0, 96.0, [1.40, 0.42, 0.20], 260.0, 0.0), (672.0, 118.0, [1.60, 0.80, 0.42], 380.0, 0.9)],
        Zone::Cinder => &[(48.0, 86.0, [1.85, 0.42, 0.16], 340.0, 0.0), (288.0, 86.0, [1.85, 0.42, 0.16], 380.0, 0.0), (624.0, 86.0, [1.85, 0.42, 0.16], 340.0, 0.0), (720.0, 70.0, [2.00, 0.70, 0.18], 370.0, 0.0)],
        // Only the crack and the fall of lava burn in its walls.
        Zone::Isle => &[(432.0, 86.0, [1.85, 0.60, 0.18], 330.0, 0.0), (720.0, 70.0, [2.00, 0.70, 0.18], 370.0, 0.0)],
        Zone::Sky => &[(48.0, 60.0, [1.45, 1.00, 0.70], 330.0, 0.0), (240.0, 90.0, [1.00, 0.45, 1.65], 350.0, 0.0), (480.0, 118.0, [1.50, 1.00, 0.70], 370.0, 0.9), (624.0, 60.0, [0.95, 0.42, 1.60], 320.0, 0.0)],
        // Places on the wall painting: three quarters of a dot of the sheet.
        Zone::Sand => &[(144.0, 118.0, [1.75, 1.00, 0.44], 380.0, 0.9), (336.0, 118.0, [1.75, 1.00, 0.44], 360.0, 0.9), (528.0, 118.0, [1.75, 1.00, 0.44], 380.0, 0.9), (720.0, 118.0, [1.75, 1.00, 0.44], 360.0, 0.9)],
        Zone::Storm => &[(48.0, 90.0, [1.10, 0.70, 1.70], 340.0, 0.0), (240.0, 118.0, [1.70, 0.92, 0.40], 370.0, 0.9), (432.0, 90.0, [1.10, 0.70, 1.70], 340.0, 0.0), (624.0, 118.0, [1.70, 0.92, 0.40], 370.0, 0.9)],
        Zone::Marrow => &[(96.0, 118.0, [1.65, 0.90, 0.40], 370.0, 0.9), (384.0, 118.0, [1.65, 0.90, 0.40], 370.0, 0.9), (528.0, 96.0, [1.20, 0.60, 1.40], 260.0, 0.0), (672.0, 118.0, [1.65, 0.90, 0.40], 370.0, 0.9)],
        Zone::Library => &[(240.0, 90.0, [0.42, 1.60, 0.60], 390.0, 0.0), (432.0, 118.0, [0.50, 1.45, 0.66], 320.0, 0.9), (624.0, 90.0, [0.42, 1.60, 0.60], 390.0, 0.0), (48.0, 118.0, [0.50, 1.45, 0.66], 320.0, 0.9)],
        Zone::Mine => &[(149.0, 50.0, [0.34, 0.95, 1.80], 360.0, 0.0), (288.0, 118.0, [1.70, 0.90, 0.38], 370.0, 0.9), (533.0, 50.0, [0.34, 0.95, 1.80], 360.0, 0.0), (672.0, 118.0, [1.70, 0.90, 0.38], 370.0, 0.9)],
        Zone::Shrine | Zone::Throne => &[(48.0, 60.0, [1.60, 0.80, 0.36], 330.0, 0.0), (240.0, 90.0, [1.75, 0.22, 0.32], 350.0, 0.0), (480.0, 118.0, [1.70, 0.60, 0.30], 370.0, 0.9), (624.0, 60.0, [1.55, 0.18, 0.28], 320.0, 0.0)],
    }
}

/// Rooms along a wandering path of slots, with a few side rooms.
fn lay_out(rng: &mut Rng, rift: u32, boss: bool) -> (Vec<Room>, Vec<Passage>) {
    let steps = if boss { 3 } else { 4 + (rift as usize / 3).min(2) };
    let ways = [(1, 0), (0, -1), (-1, 0), (0, 1)];
    // Wander, starting over if the path boxes itself in.
    let path = 'again: loop {
        let mut path = vec![(0i32, 0i32)];
        while path.len() < steps + 1 {
            let (x, y) = path[path.len() - 1];
            let free: Vec<_> = ways.iter().map(|&(dx, dy)| (x + dx, y + dy)).filter(|p| !path.contains(p) && p.0.abs() < 3 && p.1.abs() < 3).collect();
            if free.is_empty() {
                continue 'again;
            }
            path.push(free[rng.below(free.len())]);
        }
        break path;
    };
    let mut slots: Vec<((i32, i32), Role)> = path
        .iter()
        .enumerate()
        .map(|(i, &p)| (p, if i == 0 { Role::Start } else if i < steps { Role::Fight } else if boss { Role::Arena } else { Role::Gate }))
        .collect();
    let mut links: Vec<(usize, usize)> = (1..slots.len()).map(|i| (i - 1, i)).collect();
    // Side rooms: a shrine always, a vault often, more ground to fight over later on.
    let mut extra = vec![Role::Shrine];
    if rng.chance(0.7) {
        extra.push(Role::Vault);
    }
    if !boss && rift > 2 {
        extra.push(Role::Fight);
    }
    for role in extra {
        for _ in 0..30 {
            let from = 1 + rng.below(steps - usize::from(boss));
            let (dx, dy) = ways[rng.below(4)];
            let at = (slots[from].0 .0 + dx, slots[from].0 .1 + dy);
            if !slots.iter().any(|s| s.0 == at) {
                links.push((from, slots.len()));
                slots.push((at, role));
                break;
            }
        }
    }
    // One shortcut between neighbours that are not joined yet.
    let mut loops = Vec::new();
    for i in 0..slots.len() {
        for j in i + 1..slots.len() {
            let (a, b) = (slots[i].0, slots[j].0);
            let near = (a.0 - b.0).abs() + (a.1 - b.1).abs() == 1;
            let plain = |r: Role| matches!(r, Role::Fight | Role::Start);
            if near && plain(slots[i].1) && plain(slots[j].1) && !links.contains(&(i, j)) {
                loops.push((i, j));
            }
        }
    }
    if !loops.is_empty() && rng.chance(0.7) {
        links.push(loops[rng.below(loops.len())]);
    }

    // Each floor visits three regions; the first rifts show each in turn.
    let first = (rift as usize + 4) % 5;
    let turn = if rng.chance(0.5) { 1 } else { 3 };
    let regions = [first, (first + turn) % 5, (first + 2 * turn) % 5].map(|i| ZONES[i]);
    let low = |f: fn(&(i32, i32)) -> i32| slots.iter().map(|s| f(&s.0)).min().unwrap_or(0);
    let (x0, y0) = (low(|p| p.0), low(|p| p.1));
    let total = steps + 1;
    let mut rooms: Vec<Room> = Vec::new();
    for (i, &((sx, sy), role)) in slots.iter().enumerate() {
        let depth = if i < total { i } else { links.iter().find(|l| l.1 == i).map_or(0, |l| l.0) };
        let zone = regions[(depth * 3 / total).min(2)];
        let pick = |rng: &mut Rng, lo: i32, hi: i32| lo + rng.below((hi - lo + 1) as usize) as i32;
        let (w, h, form) = match role {
            Role::Start => (13, 10, Form::Cut),
            Role::Shrine => (10, 10, Form::Round),
            Role::Vault => (10, 8, Form::Hall),
            Role::Arena => (20, 14, Form::Round),
            // Only the painted places have turns in a walk.
            Role::Way | Role::Secret => (8, 8, Form::Round),
            Role::Gate => (pick(rng, 16, 18), 12, if zone == Zone::Grotto { Form::Cave } else { Form::Cut }),
            Role::Fight => {
                let form = match (zone, rng.below(5)) {
                    (Zone::Grotto, 0..=3) => Form::Cave,
                    (_, 0) => Form::Cross,
                    (_, 1) => Form::Apse,
                    (_, 2) => Form::Cut,
                    (_, 3) => Form::Round,
                    _ => Form::Hall,
                };
                (pick(rng, 16, 20), pick(rng, 11, 14), form)
            }
        };
        let left = MARGIN + (sx - x0) * SLOT.0 + (SLOT.0 - w) / 2;
        let top = MARGIN + (sy - y0) * SLOT.1 + (SLOT.1 - h) / 2;
        let half = vec2(w as f32, h as f32) * SLAB / 2.0;
        let inner = match form {
            Form::Cross => half - vec2(3.0, if h > 7 { 2.0 } else { 1.0 }) * SLAB,
            _ => vec2(0.0, 2.0) * SLAB,
        };
        rooms.push(Room { mid: vec2(left as f32, top as f32) * SLAB + half, half, inner, form, role, zone, salt: rng.below(500) as i32 });
    }
    let passages = links
        .iter()
        .map(|&(i, j)| {
            let (a, b) = (rooms[i].mid, rooms[j].mid);
            // Middles rarely line up exactly; meet halfway, on the slab grid's half steps.
            let snap = |v: f32| (v / (SLAB / 2.0)).round() * SLAB / 2.0;
            let (a, b) = if slots[i].0 .1 == slots[j].0 .1 {
                let y = snap((a.y + b.y) / 2.0);
                (vec2(a.x, y), vec2(b.x, y))
            } else {
                let x = snap((a.x + b.x) / 2.0);
                (vec2(x, a.y), vec2(x, b.y))
            };
            let door = |from: Vec2, to: Vec2, room: &Room| {
                let way = (to - from).normalize_or_zero();
                let mut p = from;
                while p.distance(to) > 8.0 && room.reach(p) > -24.0 {
                    p += way * 8.0;
                }
                p
            };
            Passage { a, b, half: 120.0, rooms: (i, j), doors: (door(b, a, &rooms[i]), door(a, b, &rooms[j])) }
        })
        .collect();
    (rooms, passages)
}

/// The floor's outline as closed loops, walked with the floor on the right. `None` if any stays open.
fn outline(raw: &[f32], size: (usize, usize)) -> Option<Vec<Vec<Vec2>>> {
    use std::collections::HashMap;
    let key = |p: Vec2| ((p.x * 8.0).round() as i32, (p.y * 8.0).round() as i32);
    let mut next: HashMap<(i32, i32), Vec2> = HashMap::new();
    let mut begin: Vec<Vec2> = Vec::new();
    for j in 0..size.1 - 1 {
        for i in 0..size.0 - 1 {
            // Corners clockwise from the top left.
            let at = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let v = at.map(|(x, y)| raw[y * size.0 + x]);
            let inside = v.map(|v| v > 0.0);
            let count = inside.iter().filter(|b| **b).count();
            if count == 0 || count == 4 {
                continue;
            }
            // Going round clockwise, note where the outline leaves and enters the floor.
            let mut leave = Vec::new();
            let mut enter = Vec::new();
            for k in 0..4 {
                let m = (k + 1) % 4;
                if inside[k] != inside[m] {
                    let t = v[k] / (v[k] - v[m]);
                    let (a, b) = (at[k], at[m]);
                    let p = vec2(a.0 as f32, a.1 as f32).lerp(vec2(b.0 as f32, b.1 as f32), t) * STEP;
                    if inside[k] { leave.push(p) } else { enter.push(p) }
                }
            }
            let twisted = leave.len() == 2 && v.iter().sum::<f32>() <= 0.0;
            for (n, &a) in leave.iter().enumerate() {
                // On a saddle, join the ends so that the pinch stays closed or open as its middle is.
                let b = if leave.len() == 2 { enter[if twisted == inside[0] { (n + 1) % 2 } else { n }] } else { enter[0] };
                if key(a) != key(b) {
                    if next.insert(key(a), b).is_some() {
                        return None;
                    }
                    begin.push(a);
                }
            }
        }
    }
    let mut loops = Vec::new();
    for a in begin {
        let mut pts = Vec::new();
        let mut at = a;
        while let Some(b) = next.remove(&key(at)) {
            pts.push(at);
            at = b;
        }
        if pts.is_empty() {
            continue;
        }
        if key(at) != key(a) {
            return None;
        }
        loops.push(simplify(&pts));
    }
    Some(loops)
}

/// Drops points that lie within a unit of the line through their neighbours.
fn simplify(pts: &[Vec2]) -> Vec<Vec2> {
    let n = pts.len();
    // Split at the two points furthest apart in x, so both halves are open lines.
    let a = (0..n).min_by(|&i, &j| pts[i].x.total_cmp(&pts[j].x)).unwrap_or(0);
    let b = (0..n).max_by(|&i, &j| pts[i].x.total_cmp(&pts[j].x)).unwrap_or(0);
    let mut keep = vec![false; n];
    keep[a] = true;
    keep[b] = true;
    let mut jobs = vec![(a, if b > a { b } else { b + n }), (b, if a > b { a } else { a + n })];
    while let Some((i, j)) = jobs.pop() {
        let (p, q) = (pts[i % n], pts[j % n]);
        let way = (q - p).normalize_or_zero();
        let off = |k: usize| {
            let d = pts[k % n] - p;
            if way == Vec2::ZERO { d.length() } else { d.dot(way.perp()).abs() }
        };
        if let Some(k) = (i + 1..j).max_by(|&x, &y| off(x).total_cmp(&off(y))) {
            if off(k) > 0.9 {
                keep[k % n] = true;
                jobs.push((i, k));
                jobs.push((k, j));
            }
        }
    }
    (0..n).filter(|&i| keep[i]).map(|i| pts[i]).collect()
}

/// True distances to the outline, positive on the floor.
fn distances(raw: &[f32], size: (usize, usize), loops: &[Vec<Vec2>]) -> Vec<f32> {
    let mut best = vec![FAR * FAR; raw.len()];
    for pts in loops {
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            let ab = b - a;
            let long2 = ab.length_squared().max(1e-6);
            let low = |v: f32| ((v - FAR) / STEP).max(0.0) as usize;
            let (x0, y0) = (low(a.x.min(b.x)), low(a.y.min(b.y)));
            let x1 = (((a.x.max(b.x) + FAR) / STEP) as usize).min(size.0 - 1);
            let y1 = (((a.y.max(b.y) + FAR) / STEP) as usize).min(size.1 - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let p = vec2(x as f32, y as f32) * STEP;
                    let t = ((p - a).dot(ab) / long2).clamp(0.0, 1.0);
                    let d = p.distance_squared(a + ab * t);
                    let k = y * size.0 + x;
                    if d < best[k] {
                        best[k] = d;
                    }
                }
            }
        }
    }
    best.iter().zip(raw).map(|(d, r)| if *r > 0.0 { d.sqrt() } else { -d.sqrt() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn many() -> impl Iterator<Item = Map> {
        (0..60u32).map(|k| Map::new(u64::from(k) * 7919 + 3, 1 + k % 12))
    }

    /// Bodies pressed against things still find their way to the goal.
    #[test]
    fn nobody_gets_stuck_on_the_way() {
        let mut snags = Vec::new();
        let rifts = (0..60).map(|seed| (seed, Map::new(seed * 131 + 9, 1 + seed as u32 % 6), 30));
        let worlds = (100..112).map(|seed| (seed, Map::world(seed * 57 + 1), 220));
        for (seed, map, drops) in rifts.chain(worlds) {
            let mut flow = Flow::default();
            let end = if map.open_world { map.start } else { map.gate + vec2(0.0, 40.0) };
            map.lead(&mut flow, end);
            let mut rng = Rng::new(seed);
            for _ in 0..drops {
                let raw = vec2(rng.range(0.0, map.extent().x), rng.range(0.0, map.extent().y));
                // Nobody stands in a room whose door has never been opened.
                if map.wall(raw) < 1.0 || map.hidden_at(raw) {
                    continue;
                }
                let mut p = map.slide(raw, 18.0);
                let far = map.trek(&flow, p).unwrap_or(0.0);
                let goal = map.cell_mid(flow.goal.unwrap());
                let mut walked = 0.0;
                while p.distance(goal) > 60.0 {
                    let to = map.follow(&flow, p, 18.0).expect("there is a way");
                    p = map.slide(p + (to - p).normalize_or_zero() * 3.5, 18.0);
                    walked += 3.5;
                    if walked >= far * 1.8 + 600.0 {
                        snags.push(format!("seed {seed}: at {p:?} on the way from {raw:?}, heading for {to:?}"));
                        break;
                    }
                }
            }
        }
        assert!(snags.is_empty(), "{} of them: {snags:#?}", snags.len());
    }

    #[test]
    fn every_place_that_matters_can_be_walked_to() {
        let mut pools = 0;
        for (k, m) in many().enumerate() {
            assert!(m.joined() && m.packs.len() >= 2, "floor {k} is cut apart");
            assert!(m.packs.iter().all(|p| m.wall(p.pos) > 40.0));
            pools += m.pools.len();
        }
        assert!(pools > 60, "only {pools} pools on sixty floors");
        let bare = many().filter(|m| m.monuments.iter().all(|t| t.radius == 0.0)).count();
        assert!(bare < 4, "{bare} floors had to be cleared to stay passable");
    }

    #[test]
    fn tall_walls_never_hide_another_room() {
        for (k, m) in many().enumerate() {
            for e in m.edges.iter().filter(|e| e.high.0 == TALL && e.high.1 == TALL && e.faces()) {
                let mid = (e.a + e.b) * 0.5;
                for d in [40.0, 120.0, 200.0, TALL / 0.82 + 24.0] {
                    assert!(m.wall(mid - vec2(0.0, d)) < 0.0, "floor {k}: floor behind the wall at {mid:?}");
                }
            }
        }
    }

    #[test]
    fn bodies_are_kept_out_of_everything_solid() {
        for m in many().take(12) {
            let mut rng = Rng::new(5);
            for _ in 0..400 {
                let r = &m.rooms[rng.below(m.rooms.len())];
                let p = r.mid + vec2(rng.range(-1.1, 1.1) * r.half.x, rng.range(-1.1, 1.1) * r.half.y);
                let q = m.slide(p, 18.0);
                assert!(m.free(q) > 5.0, "{p:?} ended at {q:?} with {}", m.free(q));
                let far = m.trace(q, r.mid + vec2(0.0, 90.0), 18.0);
                assert!(m.free(far) > 5.0, "tracing ended with {}", m.free(far));
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_floor() {
        let (a, b) = (Map::new(77, 4), Map::new(77, 4));
        assert_eq!(a.edges.len(), b.edges.len());
        assert!(a.gate == b.gate && a.monuments.len() == b.monuments.len() && a.lamps.len() == b.lamps.len());
        assert!(Map::new(78, 4).edges.len() != a.edges.len() || Map::new(78, 4).gate != a.gate);
    }
}
