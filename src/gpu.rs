//! The picture: lights with shadows, relief on stone, glow and colour, drawn in passes.
//!
//! 1. Light: at a quarter of the size, every lamp is added up for each patch of floor and wall,
//!    walking towards it through the floor's distance grid to find shadows. A second half keeps
//!    the direction most light comes from.
//! 2. Scene: surfaces, liquids, figures and effects, reading the light from pass 1.
//! 3. Glow: bright parts are shrunk, spread and added back.
//! 4. Finish: glow, contrast, colour and darker edges, onto the screen.
//!
//! If a phone refuses the shaders, everything still draws with macroquad's plain ink.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation};
use macroquad::prelude::*;

use crate::flesh::{Crowd, Mould, Place};
use crate::art::{self, Batch, Ink};
use crate::dungeon::View;
use crate::map::Map;

/// The most lamps one frame can hold. Must match the shader.
pub const LAMPS: usize = 24;

/// One lamp as the shader sees it.
#[derive(Clone, Copy)]
pub struct Light {
    pub pos: Vec2,
    /// Height above the floor.
    pub high: f32,
    pub color: Color,
    pub radius: f32,
    pub shadow: bool,
}

/// The shaders that draw the world.
pub struct Inks {
    paste: Material,
    fx: Material,
    figure: Material,
    solid: Material,
    shade: Material,
    ground: Material,
    liquid: Material,
    water: Material,
    halo: Material,
}

impl Inks {
    pub fn get(&self, ink: Ink) -> Option<&Material> {
        match ink {
            Ink::Plain => None,
            Ink::Paste => Some(&self.paste),
            Ink::Fx => Some(&self.fx),
            Ink::Figure => Some(&self.figure),
            Ink::Solid => Some(&self.solid),
            Ink::Shade => Some(&self.shade),
            Ink::Ground => Some(&self.ground),
            Ink::Liquid => Some(&self.liquid),
            Ink::Water => Some(&self.water),
            Ink::Halo => Some(&self.halo),
        }
    }
}

struct Passes {
    light: Material,
    bright: Material,
    down: Material,
    up: Material,
    finish: Material,
    figure: Material,
    solid: Material,
    ground: Material,
    liquid: Material,
    water: Material,
}

struct Targets {
    size: (u32, u32),
    light: RenderTarget,
    scene: RenderTarget,
    glow: [RenderTarget; 4],
}

/// How hard the phone is asked to work.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    High,
    Medium,
    Low,
    /// Only reached by measuring, on phones that cannot keep up even with `Low`.
    Least,
    /// More dots than the screen has, for the cleanest edges. A computer begins here; a phone climbs to it.
    /// Last, because these are kept by their numbers.
    Ultra,
}

impl Quality {
    /// From the best to the least.
    const ALL: [Self; 5] = [Self::Ultra, Self::High, Self::Medium, Self::Low, Self::Least];

    /// Sharpness of the scene, how many logical pixels one light sample covers, and the most lamps.
    fn terms(self) -> (f32, f32, usize) {
        match self {
            Quality::Least => (0.45, 9.0, 9),
            Quality::Ultra => (1.5, 2.5, LAMPS),
            Quality::High => (1.0, 4.0, LAMPS),
            Quality::Medium => (0.75, 5.0, 18),
            Quality::Low => (0.55, 7.0, 12),
        }
    }
    fn step(self, down: i32) -> Self {
        let at = Self::ALL.iter().position(|q| *q == self).unwrap_or(1) as i32;
        Self::ALL[(at + down).clamp(0, Self::ALL.len() as i32 - 1) as usize]
    }
    /// How many times the glow is halved and spread. Each is a pass of its own, which phones feel.
    fn spreads(self) -> usize {
        match self {
            Quality::Ultra | Quality::High | Quality::Medium => 4,
            Quality::Low | Quality::Least => 2,
        }
    }
}

/// How the finished picture is toned.
#[derive(Clone, Copy)]
pub struct Mood {
    /// Added to the darkest parts.
    pub shade: [f32; 3],
    /// 0 to 1: the red rim after a blow or when close to death.
    pub hurt: f32,
    /// 0 to 1: colour drains away, for slow motion and death.
    pub drain: f32,
    /// 0 to 1: how far the picture is faded to black.
    pub dark: f32,
    /// 0 to 1: how hazy the far end of the floor is.
    pub far: f32,
    /// How strongly bright things glow; 1 is usual.
    pub glow: f32,
    /// The colour the land's own fires give to what is bright, and that of the air between here and far away.
    pub warm: [f32; 3],
    pub haze: [f32; 3],
    /// How far the picture smears as the hero rolls, and where the hero is, who stays sharp: shares of the screen.
    pub rush: Vec2,
    pub hero: Vec2,
}

pub struct Gpu {
    passes: Option<Passes>,
    targets: Option<Targets>,
    grid: Option<(Texture2D, Vec4)>,
    noise: Option<[Texture2D; 2]>,
    /// The shaders that bend solid figures, where they work.
    mould: Option<Mould>,
    /// A small picture for the shape of one figure at a time.
    shape: std::cell::OnceCell<RenderTarget>,
    /// The part of the picture the scene is drawn for.
    window: Rect,
    /// Where the figures of this frame's scene are drawn.
    scene: Option<Place>,
    pub quality: Quality,
    /// `None` lets the game choose by measuring.
    pub fixed: Option<Quality>,
    /// Seconds and frames measured since the last look, and frames still to let pass first.
    spent: f32,
    frames: u32,
    settle: u32,
    /// Very slow frames one after another.
    crawl: u32,
    /// Looks in a row at full speed, and whether a better picture has been tried this visit.
    smooth: u32,
    tried: bool,
    /// The picture is being shown larger than life.
    close: bool,
}

/// Draws into a texture with its first row at the top, as the rest of the game expects.
pub struct Sheet<'a>(pub &'a RenderTarget, pub Rect);

impl Camera for Sheet<'_> {
    fn matrix(&self) -> Mat4 {
        let r = self.1;
        Mat4::orthographic_rh_gl(r.x, r.x + r.w, r.y, r.y + r.h, -1.0, 1.0)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        Some(self.0.render_pass.clone())
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}

/// Draws part of the picture straight onto the whole screen, where there are no shaders.
pub struct Glass(pub Rect);

impl Camera for Glass {
    fn matrix(&self) -> Mat4 {
        let r = self.0;
        Mat4::orthographic_rh_gl(r.x, r.x + r.w, r.y + r.h, r.y, -1.0, 1.0)
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}

const BASE: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0; attribute vec4 normal;
uniform mat4 Model; uniform mat4 Projection;
varying highp vec2 uv; varying highp vec4 tint; varying highp vec4 nd;
void main() { gl_Position = Projection * Model * vec4(position, 1.0); uv = texcoord; tint = color0 / 255.0; nd = normal; }";

const PASTE: &str = "#version 100
precision mediump float;
varying vec2 uv; varying vec4 tint; varying vec4 nd; uniform sampler2D Texture;
void main() { gl_FragColor = texture2D(Texture, uv) * tint; }";

const FX: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd;
uniform sampler2D Texture;
void main() {
  vec4 t = texture2D(Texture, uv);
  float v = t.r;
  vec3 c = tint.rgb * v * (1.0 + 0.10 * nd.y) * (1.0 - 0.30 * nd.x) + vec3(nd.y * v * v * v * v * 0.26);
  c *= tint.a;
  // Light laid on light takes the place of some of what is under it. Otherwise a few spells at once
  // would add up to plain white, whatever their colours.
  float most = max(max(c.r, c.g), c.b);
  gl_FragColor = vec4(c, max(t.a * tint.a * (1.0 - nd.x), nd.x * min(most, 1.0) * 0.72));
}";

const WORLD: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0; attribute vec4 normal;
uniform mat4 Model; uniform mat4 Projection; uniform highp vec4 Screen; uniform highp vec4 Eye;
varying highp vec2 uv; varying highp vec4 tint; varying highp vec4 nd; varying highp vec2 at;
void main() {
  gl_Position = Projection * Model * vec4(position, 1.0); uv = texcoord; tint = color0 / 255.0; nd = normal;
  at = position.xy * Screen.zw;
}";

/// What every lit shader needs: the light and its direction at a place on the screen.
macro_rules! lit {
    ($body:literal) => {
        concat!(
            "#version 100
precision highp float;
uniform sampler2D Texture; uniform sampler2D Light; uniform sampler2D Grid; uniform sampler2D Noise;
uniform vec4 Screen; uniform vec4 Eye; uniform vec4 Field; uniform vec4 _Time;
varying vec2 uv; varying vec4 tint; varying vec4 nd; varying vec2 at;
// The floor seen at this pixel, looking along it.
vec2 under() { vec2 d = (at - 0.5) * Screen.xy; float y = d.y / max(1.0 + d.y * Eye.z, 0.3); return Eye.xy + vec2(d.x * (1.0 - y * Eye.z), y / 0.82) * Eye.w; }
vec2 spot(vec2 p) { return vec2(clamp(p.x, 0.003, 0.997), clamp(p.y, 0.008, 0.992) * 0.5); }
vec3 soft(vec3 c) { float m = max(c.r, max(c.g, c.b)); vec3 k = c * (1.0 - exp(-1.15 * m)) / max(m, 0.001); return mix(c / (1.0 + 0.35 * m), k, 0.7); }
vec3 light(vec2 p) { vec3 l = texture2D(Light, spot(p)).rgb; l *= l * 4.0; return l * 1.16 / (1.0 + 0.30 * max(l.r, max(l.g, l.b))); }
vec3 way(vec2 p) { return texture2D(Light, spot(p) + vec2(0.0, 0.5)).rgb * 2.0 - 1.0; }
",
            $body
        )
    };
}

const GROUND: &str = lit!("
uniform sampler2D Grain; uniform float Fine;
void main() {
  vec2 wp = under();
  // nd: which way the picture's x axis runs in the world, whether this is a wall, and what kind of layer.
  vec2 cuv = vec2(uv.x * 0.6666667, uv.y);
  vec2 muv = vec2(0.6666667 + uv.x * 0.3333333, uv.y * 0.5);
  vec3 a = texture2D(Texture, cuv).rgb; a *= a;
  vec4 m = texture2D(Texture, muv);
  if (nd.w > 1.5) { gl_FragColor = vec4(sqrt(a) * m.a * tint.rgb * tint.a, 0.0); return; }
  vec3 L = light(at); vec3 D = way(at);
  vec2 T = nd.xy; vec2 B = vec2(-T.y, T.x);
  vec2 s = m.xy * 2.0 - 1.0;
  // Rock close up, over everything that is stone: not over gold, nor over what shines by itself. Once at
  // the size of a chip and once larger and turned, so that nobody sees it repeat.
  float rock = Fine * (1.0 - smoothstep(0.80, 0.90, m.z)) * (1.0 - m.a);
  // Far off, the smallest chips would only flicker.
  float close = rock * mix(0.22, 1.0, smoothstep(0.10, 0.62, at.y));
  vec2 q = uv * vec2(2.7, 2.7);
  vec3 g1 = texture2D(Grain, fract(q)).rgb; vec3 g2 = texture2D(Grain, fract(vec2(q.y, -q.x) * 0.37 + 0.31)).rgb;
  s += (g1.xy - 0.5) * 1.7 * close + (g2.xy - 0.5) * 1.35 * rock;
  float grey = dot(a, vec3(0.30, 0.52, 0.18));
  // Painted colours are cleaner than stone ever is.
  a = mix(a, mix(vec3(grey), a, 0.74), rock);
  a *= mix(1.0, clamp(g1.z * 2.3 - 0.22, 0.10, 2.0), close) * mix(1.0, clamp(g2.z * 2.1 - 0.08, 0.15, 2.0), rock);
  vec3 n = vec3(s, sqrt(max(0.05, 1.0 - dot(s, s))));
  vec3 d = mix(vec3(dot(D.xy, T), dot(D.xy, B), D.z), vec3(dot(D.xy, T), -D.z, dot(D.xy, B)), nd.z);
  vec3 V = mix(vec3(T.y * 0.57, B.y * 0.57, 0.82), vec3(T.y * 0.57, -0.82, B.y * 0.57), nd.z);
  float rel = clamp((max(dot(n, d), 0.0) + 0.22) / (max(d.z, 0.0) + 0.22), 0.0, 2.4);
  vec3 c = a * L * rel * 1.15 * tint.rgb;
  vec3 H = normalize(normalize(d + vec3(0.0, 0.0, 0.05)) + V);
  float g = m.z; float sp = pow(max(dot(n, H), 0.0), 5.0 + 60.0 * g * g) * g * g * (0.25 + 1.1 * g);
  float gold = smoothstep(0.86, 0.95, g);
  c += L * sp * mix(vec3(0.20), a * 2.6, gold) * length(D);
  float beat = 0.88 + 0.12 * sin(_Time.x * 1.7 + (wp.x + wp.y) * 0.011);
  c += a * m.a * (1.15 + 0.55 * m.a) * beat * tint.rgb;
  c = soft(c) * 1.05;
  float k = 1.0;
  if (nd.z < 0.5) { float w = texture2D(Grid, (wp - Field.xy) * Field.zw).r * 288.0 - 48.0; k = smoothstep(-9.0, -5.0, w); }
  gl_FragColor = vec4(sqrt(c) * k * tint.a, tint.a);
}");

const LIQUID: &str = lit!("
float pool(vec2 p) { return texture2D(Grid, (p - Field.xy) * Field.zw).b * 255.0 - 128.0; }
vec3 N(vec2 p) { return texture2D(Noise, fract(p)).rgb; }
void main() {
  vec2 wp = under();
  float t = _Time.x; float d = pool(wp);
  if (d < -17.0) { gl_FragColor = vec4(0.0); return; }
  vec3 L = light(at); vec3 D = way(at); vec3 Dn = normalize(D + vec3(0.0, 0.0, 0.02));
  vec3 c;
  if (d < 0.0) {
    // The stone rim: a rounded kerb of blocks.
    vec2 g = normalize(vec2(pool(wp + vec2(6.0, 0.0)) - pool(wp - vec2(6.0, 0.0)), pool(wp + vec2(0.0, 6.0)) - pool(wp - vec2(0.0, 6.0))) + 1e-4);
    float s = (d + 8.0) / 8.0; vec3 n = normalize(vec3(g * s * 1.15, 1.0));
    float along = dot(wp, vec2(-g.y, g.x)) / 38.0; float j = smoothstep(0.02, 0.09, abs(fract(along) - 0.5));
    vec3 st = tint.rgb * (0.62 + 0.55 * N(wp / 150.0).b) * mix(0.45, 1.0, j);
    c = st * st * L * (0.35 + 1.0 * max(dot(n, Dn), 0.0)) + L * pow(max(dot(n, normalize(Dn + vec3(0.0, 0.57, 0.82))), 0.0), 24.0) * 0.12;
    c *= smoothstep(-17.0, -13.0, d) * 0.6 + 0.4;
    float edge = smoothstep(-17.0, -14.5, d);
    gl_FragColor = vec4(sqrt(c) * edge, edge); return;
  }
  vec2 q = wp - vec2(0.0, 18.0); float dn = pool(q);
  vec3 deep = nd.yzw;
  if (dn < 0.0) {
    // The far bank, below floor level.
    vec3 st = tint.rgb * (0.30 + 0.35 * N(wp / 90.0).b); c = st * st * L * 0.8;
    if (nd.x > 0.5) { c += deep * deep * smoothstep(-16.0, 0.0, dn) * 0.9; }
    gl_FragColor = vec4(sqrt(c), 1.0); return;
  }
  if (nd.x > 0.5 && nd.x < 1.5) {
    // Lava: dark crust drifting over fire.
    vec2 f = q / 300.0;
    float n1 = N(f + vec2(t * 0.009, -t * 0.006)).r; float n2 = N(f * 2.1 + vec2(-t * 0.013, t * 0.008) + n1 * 0.22).r;
    // Plates of crust with fire in the cracks between them, and a few open pools.
    float cell = N(f * 0.8 + vec2(t * 0.006, t * 0.0035) + (vec2(n1, n2) - 0.5) * 0.22).g;
    float drift = n1 * 0.5 + n2 * 0.5 + 0.02 * sin(t * 0.8 + q.x * 0.012);
    float open_ = smoothstep(0.41, 0.27, drift);
    float hot = max(max(smoothstep(0.30, 1.0, cell) * (0.55 + 0.6 * (1.0 - drift)), open_), smoothstep(15.0, 0.0, dn) * 0.62);
    vec3 fire = mix(vec3(0.62, 0.030, 0.0), vec3(1.0, 0.33, 0.035), smoothstep(0.20, 1.0, hot));
    float rough = N(q / 70.0).b;
    vec3 crust = vec3(0.030, 0.010, 0.010) + vec3(0.075, 0.010, 0.002) * smoothstep(0.62, 0.40, drift);
    crust *= 0.6 + 0.9 * rough;
    c = mix(crust * (1.0 + 1.2 * L), fire, smoothstep(0.04, 0.60, hot));
    gl_FragColor = vec4(sqrt(c), 1.0); return;
  }
  if (nd.x > 3.5) {
    // Sand that runs inwards and down: ridges drawn to the middle, darker the deeper they go.
    float slope = smoothstep(0.0, 78.0, dn); float grain = N(q / 46.0).b; float blow = N(q / 210.0 + vec2(t * 0.010, 0.0)).r;
    float r = dn / 7.5 - t * 0.85 + blow * 3.2 + N(q / 120.0).g * 0.7; float ridge = sin(r * 1.9); float fall = cos(r * 1.9);
    vec2 g = normalize(vec2(pool(q + vec2(9.0, 0.0)) - pool(q - vec2(9.0, 0.0)), pool(q + vec2(0.0, 9.0)) - pool(q - vec2(0.0, 9.0))) + 1e-4);
    vec3 n = normalize(vec3(g * (0.75 * (1.0 - slope * 0.5) + fall * 0.42) + (vec2(grain, blow) - 0.5) * 0.30, 1.0));
    vec3 st = deep * (0.72 + 0.30 * grain + 0.10 * ridge); c = st * st * (L * (0.30 + 1.15 * max(dot(n, Dn), 0.0)) + 0.16);
    c *= mix(1.0, 0.16, slope * slope) * mix(0.55, 1.0, smoothstep(0.0, 12.0, dn));
    gl_FragColor = vec4(sqrt(soft(c)), 1.0); return;
  }
  vec2 f = q / 240.0;
  vec3 a = N(f + vec2(t * 0.016, t * 0.011)); vec3 b = N(f * 1.7 + vec2(-t * 0.013, t * 0.019));
  vec2 w = vec2(a.r + b.b, b.r + a.b) - 1.0;
  float net = N(f * 1.4 + w * 0.07 + vec2(t * 0.012, 0.0)).g * 0.6 + N(f * 1.15 - w * 0.08 + vec2(0.0, t * 0.014)).g * 0.6;
  float far = smoothstep(0.0, 85.0, dn);
  vec3 sh = mix(deep * 2.1 + 0.02, deep, far); vec3 body = sh * sh;
  float self = nd.x > 2.5 ? 0.75 : nd.x > 1.5 ? 0.30 : 0.42;
  c = body * (L * 1.25 + self) + sqrt(body) * net * (L * 0.55 + self * 0.7) * (1.1 - 0.6 * far) * (nd.x > 1.5 && nd.x < 2.5 ? 0.35 : 1.0);
  vec3 n = normalize(vec3(w * 0.75, 1.0)); vec3 H = normalize(Dn + vec3(0.0, 0.57, 0.82));
  c += L * pow(max(dot(n, H), 0.0), 46.0) * 1.5 * length(D);
  c += (L * 0.35 + self * body * 3.0) * smoothstep(9.0, 0.0, dn - 6.0 * a.r) * 0.55;
  c = mix(c, body * (L + self), 0.25) * (0.60 - 0.22 * far);
  gl_FragColor = vec4(sqrt(soft(c) * 1.05), 1.0);
}");

/// The fountain's water (see `basin.rs`). nd: 0 for the pool, where uv is the place in the measure of the model, across and
/// towards the viewer; or 1 for a fall, where uv is across it and down it, with the number of the fall.
const WATER: &str = lit!("
vec3 N(vec2 p) { return texture2D(Noise, fract(p)).rgb; }
void main() {
  float t = _Time.x; vec3 L = light(at); vec3 D = way(at); vec3 Dn = normalize(D + vec3(0.0, 0.0, 0.02));
  vec3 eye = vec3(0.0, 0.8253, 0.5646); vec3 teal = vec3(0.05, 0.62, 0.54);
  if (nd.x > 1.5) {
    // The bowl: water welling out from the foot of the spire and sliding over the lip.
    float r0 = length(uv); vec2 o = uv / r0; vec3 m1 = N(uv * 1.7 - o * t * 0.05); vec3 m2 = N(uv * 3.1 - o * t * 0.09 + 0.4);
    vec2 h = o * (cos(r0 * 96.0 - t * 9.0) * 0.16 + cos(r0 * 151.0 - t * 12.0 + m1.r * 5.0) * 0.10) + (vec2(m1.r + m2.b, m2.r + m1.b) - 1.0) * 0.55;
    vec3 w = normalize(vec3(-h, 1.0)); vec3 half_ = normalize(Dn + eye); float hot = max(dot(w, half_), 0.0);
    float worn2 = N(uv * 1.3 + h * 0.03).b; vec3 bed = vec3(0.13, 0.15, 0.135) * (0.5 + 0.9 * worn2) * exp(-vec3(1.0, 0.25, 0.22));
    float bare2 = 0.05 + 0.9 * pow(1.0 - max(dot(w, eye), 0.0), 5.0);
    vec3 e = mix(bed * (L * (0.8 + 1.4 * m2.g) + teal * 0.5), vec3(0.05, 0.08, 0.11) + L * 0.45, min(bare2 * 2.0, 0.7)) + teal * 0.06;
    e += L * (pow(hot, 120.0) * 3.6 + pow(hot, 20.0) * 0.28);
    gl_FragColor = vec4(sqrt(soft(e) * 1.05), 1.0) * 0.94; return;
  }
  if (nd.x > 0.5) {
    // Falling water runs faster the farther it has come, tears into threads, and catches the light on their edges.
    float s = uv.y; float own = nd.y * 0.37;
float rill = step(19.5, nd.y);
    float a = N(vec2(uv.x * 0.10 + own, s * 0.24 - t * 0.60)).b; float b = N(vec2(uv.x * 0.24 + own * 1.7, s * 0.13 - t * 0.44)).r;
    float fine = N(vec2(uv.x * 0.42 + own * 0.6, s * 0.40 - t * 0.95)).b;
    float thread = a * 0.55 + b * 0.35 + fine * 0.35; float side = 1.0 - uv.x * uv.x;
    // Whole at the lip, and torn into threads by the time it lands.
    float sheet = smoothstep(0.10 + 0.34 * s, 0.50 + 0.30 * s, thread + 0.30 * side);
    float body = smoothstep(0.0, 0.40, side) * sheet * smoothstep(0.0, 0.03, s);
    float lit = smoothstep(0.52, 0.92, thread); float edge = smoothstep(0.75, 0.30, side) * 0.35;
    vec3 c = vec3(0.10, 0.17, 0.18) * (L + 0.20) + vec3(0.80, 0.92, 0.94) * (lit * lit * 1.25 + edge * 0.45) * (L * 0.95 + 0.26) + teal * (0.10 + 0.16 * rill);
    float k = clamp(body * (0.54 + 0.46 * lit + edge) * (1.0 - 0.25 * rill), 0.0, 0.95);
    gl_FragColor = vec4(sqrt(soft(c)) * k, k); return;
  }
  vec2 p = uv; float r = length(p); vec2 out_ = p / r;
  // The lean of the surface: small waves crossing each other, ripples off the wall, and rings where each fall lands.
  vec2 g = vec2(0.0);
  g += vec2(0.80, 0.60) * cos(dot(p, vec2(0.80, 0.60)) * 31.0 + t * 2.1) * 0.050;
  g += vec2(-0.55, 0.83) * cos(dot(p, vec2(-0.55, 0.83)) * 43.0 + t * 2.7) * 0.045;
  g += vec2(0.98, -0.20) * cos(dot(p, vec2(0.98, -0.20)) * 67.0 - t * 3.6) * 0.035;
  vec3 n1 = N(p * 0.95 + vec2(t * 0.020, -t * 0.013)); vec3 n2 = N(p * 1.9 + vec2(-t * 0.024, t * 0.031));
  g += (vec2(n1.r + n2.b, n2.r + n1.b) - 1.0) * 0.30;
  g += out_ * cos((0.61 - r) * 88.0 - t * 5.2) * exp(-(0.61 - r) * 15.0) * 0.10;
  float seg = 0.7853982; float ang = atan(p.x, p.y) + 0.24; float near = floor(ang / seg + 0.5) * seg; float da = ang - near;
  vec2 q = vec2(sin(da), cos(da)) * r - vec2(0.0, 0.425); float d = length(q); float beat = near * 1.7;
  float sn = sin(near - 0.24); float cs = cos(near - 0.24); vec2 from = vec2(q.x * cs + q.y * sn, q.y * cs - q.x * sn) / max(d, 0.004);
  g += from * cos(d * 118.0 - t * 11.0 + beat) * exp(-d * 11.0) * 0.52 * smoothstep(0.0, 0.02, d);
  vec3 n = normalize(vec3(-g, 1.0));
  // What lies under it, bent by the surface: worn stone in rings of blocks, going down into the dark.
  vec2 b = p - vec2(0.0, 0.085) + g * 0.055; float rb = length(b);
  float ring = rb * 11.5; float row = floor(ring); float blocks = (atan(b.x, b.y) / 6.2831853 + 0.5) * floor(row * 5.0 + 3.0) + row * 0.37;
  float joint = smoothstep(0.0, 0.10, abs(fract(ring) - 0.5) * -1.0 + 0.5) * smoothstep(0.0, 0.09, 0.5 - abs(fract(blocks) - 0.5));
  float worn = N(b * 0.9).b; vec3 stone = vec3(0.150, 0.155, 0.135) * (0.45 + 0.95 * worn) * mix(0.35, 1.0, joint) * (0.80 + 0.35 * fract(sin(floor(blocks) * 12.9 + row * 78.2) * 437.5));
  // Moss in the corners, and the light the waves gather into a net that moves over it.
  stone = mix(stone, vec3(0.045, 0.080, 0.030), smoothstep(0.50, 0.80, N(b * 1.7 + 0.3).r) * 0.6);
  float net = min(N(b * 1.55 + g * 0.05 + vec2(t * 0.021, t * 0.012)).g, N(b * 1.35 - g * 0.05 + vec2(-t * 0.016, t * 0.020)).g); net = net * net * 2.4 + 0.25 * (n1.r - 0.4);
  // The windows of the shrine shine into it.
  float hall = exp(-(r - 0.26) * 8.0); float pane = 0.55 + 0.45 * cos((ang - seg * 0.5) * 8.0); vec3 inner = teal * hall * (0.35 + 0.75 * pane);
  float deep = smoothstep(0.62, 0.40, r) * 0.55 + 0.45;
  vec3 through = exp(-vec3(1.9, 0.52, 0.46) * (0.4 + 0.9 * deep));
  vec3 c = stone * (L * (0.55 + 1.7 * max(net, 0.0)) + inner * 1.5 + 0.05) * through;
  c += vec3(0.004, 0.030, 0.032) * (L * 0.9 + 0.35) * deep + inner * vec3(0.05, 0.11, 0.11);
  // What it mirrors: the night sky, and before the shrine its dark stone with the light in its windows, drawn out by the waves.
  float bare = 0.030 + 0.97 * pow(1.0 - max(dot(n, eye), 0.0), 5.0); vec3 back = reflect(-eye, n);
  float shrine = smoothstep(0.30, 0.16, abs(p.x + back.x * 0.35)) * smoothstep(0.10, 0.26, p.y);
  float window = smoothstep(0.55, 0.95, cos((p.x + back.x * 0.42) * 27.0 + 1.6)) * shrine * smoothstep(0.62, 0.30, p.y);
  vec3 sky = mix(vec3(0.045, 0.070, 0.105) + L * 0.22, vec3(0.012, 0.016, 0.016) + teal * window * 1.5, shrine * 0.85);
  c = mix(c, sky, min(bare * 2.2 + 0.04, 0.75));
  vec3 H = normalize(Dn + eye); float hit = max(dot(n, H), 0.0);
  c += L * (pow(hit, 160.0) * 4.0 + pow(hit, 28.0) * 0.20) * length(D);
  // Foam where a fall comes down, and a bright line where the water touches stone.
  float froth = N(p * 5.0 + vec2(t * 0.11, -t * 0.09)).b; float foam = smoothstep(0.055, 0.004, d + (froth - 0.5) * 0.045) * 0.75;
  foam += smoothstep(0.022, 0.0, 0.612 - r + (froth - 0.5) * 0.020) * 0.16;
  c = mix(c, vec3(0.50, 0.58, 0.58) * (L * 0.9 + 0.10), clamp(foam, 0.0, 0.8));
  // The rim throws its shadow on it, and so does the shrine.
  c *= mix(0.45, 1.0, smoothstep(0.0, 0.055, 0.622 - r)) * mix(0.50, 1.0, smoothstep(0.0, 0.05, r - 0.268));
  gl_FragColor = vec4(sqrt(soft(c) * 1.05), 1.0);
}");

/// Light about a shape. nd: one pixel in the measure of the picture, across and down, and how large the figure is.
const HALO: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd; uniform sampler2D Texture;
// How much of a ring that far off touches the shape.
float ring(float r, float turn) {
  vec2 k = nd.xy * nd.z * r; float s = 0.0;
  for (int i = 0; i < 10; i++) { float a = float(i) * 0.6283185 + turn; s += texture2D(Texture, uv + vec2(cos(a), sin(a)) * k).r; }
  return min(s * 0.36, 1.0);
}
void main() {
  // How far off the shape is, in pixels: every ring that misses it adds the way to the next.
  float h1 = max(texture2D(Texture, uv).r, ring(1.6, 0.0)); float h2 = max(h1, ring(3.6, 0.31)); float h3 = max(h2, ring(6.0, 0.13));
  float h4 = max(h3, ring(8.6, 0.44)); float h5 = max(h4, ring(11.4, 0.21)); float h6 = max(h5, ring(14.6, 0.52)); float h7 = max(h6, ring(18.0, 0.0));
  float d = (1.0 - h1) * 2.6 + (1.0 - h2) * 2.2 + (1.0 - h3) * 2.5 + (1.0 - h4) * 2.7 + (1.0 - h5) * 3.0 + (1.0 - h6) * 3.3 + (1.0 - h7) * 3.0;
  float green = exp(-pow(max(d - 1.2, 0.0) / 2.7, 2.0)) * 0.74; float gold = exp(-pow((d - 9.6) / 3.0, 2.0)) * 0.60;
  float cold = step(0.5, nd.w);
  vec3 c = mix(vec3(0.16, 0.92, 0.46), vec3(0.30, 0.62, 1.0), cold) * green + mix(vec3(0.96, 0.80, 0.16), vec3(0.68, 0.30, 1.0), cold) * gold; c *= step(0.02, h7);
  gl_FragColor = vec4(c, max(green, gold) * 0.45) * tint.a;
}";

const FIGURE_V: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0; attribute vec4 normal;
uniform mat4 Model; uniform mat4 Projection; uniform highp vec4 Screen;
varying highp vec2 uv; varying highp vec4 tint; varying highp vec4 nd; varying highp vec2 at; varying highp vec2 wp;
void main() {
  gl_Position = Projection * Model * vec4(position, 1.0); uv = texcoord; tint = color0 / 255.0; nd = normal;
  at = normal.xy * Screen.zw; wp = position.xy - normal.xy;
}";

const FIGURE: &str = lit!("
uniform vec4 Texel; uniform float Fine; varying vec2 wp;
// Close to the hero, the painted pixels are larger than the screen's: a smoother curve through
// them keeps edges crisp where plain blending would blur.
vec4 sharp(vec2 t) {
  vec2 p = t * Texel.zw; vec2 c = floor(p - 0.5) + 0.5; vec2 f = p - c;
  vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f)); vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f)); vec2 w3 = f * f * (-0.5 + 0.5 * f); vec2 w = w1 + w2;
  vec2 a = (c - 1.0) * Texel.xy; vec2 b = (c + w2 / w) * Texel.xy; vec2 d = (c + 2.0) * Texel.xy;
  vec4 r = (texture2D(Texture, vec2(a.x, b.y)) * w0.x + texture2D(Texture, b) * w.x + texture2D(Texture, vec2(d.x, b.y)) * w3.x) * w.y
    + (texture2D(Texture, vec2(b.x, a.y)) * w0.y + texture2D(Texture, vec2(b.x, d.y)) * w3.y) * w.x;
  return clamp(r / ((w0.x + w.x + w3.x) * w.y + (w0.y + w3.y) * w.x), 0.0, 1.0);
}
void main() {
  // nd: the feet on the screen, the flash of a blow (or -1 for a shadow), and half the width (negative when mirrored).
  vec4 a = Texel.z > 0.0 ? sharp(uv) : texture2D(Texture, uv);
  // What is not there must not hide what is behind it.
  if (a.a * tint.a < 0.03) discard;
  if (nd.z < -0.5) { gl_FragColor = vec4(0.0, 0.0, 0.0, a.a * tint.a); return; }
  vec3 L = light(at); vec3 D = way(at);
  float side = clamp(wp.x / abs(nd.w), -1.0, 1.0);
  // The silhouette says which way the body turns: where the paint runs out to one side, the
  // surface is falling away that way. Arms, legs and cloaks each come out round.
  // Eight more looks at the painting for every pixel, so only where the phone can afford them.
  vec3 n = vec3(side * 0.9, 0.42, 0.55);
  if (Fine > 0.5) {
    vec2 lean = vec2(0.0);
    for (int i = 1; i <= 2; i++) {
      float r = float(i * i) * 4.0;
      vec2 sx = vec2(Texel.x * r, 0.0); vec2 sy = vec2(0.0, Texel.y * r);
      lean += vec2(texture2D(Texture, uv - sx).a - texture2D(Texture, uv + sx).a,
                   texture2D(Texture, uv - sy).a - texture2D(Texture, uv + sy).a) * 0.5;
    }
    n = vec3(side * 0.55 + lean.x * sign(nd.w) * 1.2, 0.42, 0.55 + lean.y * 0.75);
  }
  n = normalize(n);
  vec3 c = a.rgb / max(a.a, 0.004); c = c * c * tint.rgb;
  vec3 col = c * (L * (0.42 + 1.20 * max(dot(n, D), 0.0)) + 0.13);
  // Close to the ground less light gets in.
  col *= mix(0.62, 1.0, smoothstep(0.0, abs(nd.w) * 0.9, -wp.y));
  col = soft(col) * 1.06;
  vec2 to = vec2(D.x * sign(nd.w), D.y * 0.55 - D.z * 0.55); float far = length(to);
  float edge = 1.0 - texture2D(Texture, uv + to / max(far, 0.01) * Texel.xy * 2.8).a;
  col += L / (1.0 + 0.4 * L) * (0.10 + 1.3 * c) * edge * min(length(D) * 1.5, 1.0) * 0.8;
  // A steady key light from high on the left shapes the body even where the lamps are flat. It
  // goes on after the soft shoulder above, which would otherwise press it out again.
  float key = max(dot(n, normalize(vec3(-0.62, 0.35, 0.70))), 0.0);
  col = sqrt(col) * (0.62 + 0.62 * key);
  col = mix(col, vec3(1.0, 0.95, 0.88), clamp(nd.z, 0.0, 1.0));
  gl_FragColor = vec4(col * a.a, a.a) * tint.a;
}");

const SOLID_V: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0; attribute vec4 normal;
uniform mat4 Model; uniform mat4 Projection; uniform highp vec4 Screen;
varying highp vec2 uv; varying highp vec4 tint; varying highp vec4 nd; varying highp vec2 at; varying highp vec2 wp;
void main() {
  gl_Position = Projection * Model * vec4(position, 1.0); uv = texcoord; tint = color0 / 255.0; nd = normal;
  at = normal.zw * Screen.zw; wp = position.xy - normal.zw;
}";

const SOLID: &str = lit!("
varying vec2 wp; uniform sampler2D Grain; uniform float Fine; uniform vec4 Here;
float bright(vec3 c) { return dot(c, vec3(0.35, 0.5, 0.15)); }
void main() {
  // nd: which way the surface faces on the screen, and the feet. Tens in uv.y are the flash of a blow, fours
  // in uv.x are paint that gives light, twos are faces, hair and boots, which are painted finely already.
  float flash = floor((uv.y + 0.02) / 10.0); 
  if (flash > 15.0) { gl_FragColor = vec4(tint.rgb * tint.a, tint.a * 0.72); return; }
  float lamp = step(3.5, uv.x); float own = step(1.5, uv.x) * (1.0 - lamp);
  vec2 t = vec2(uv.x - lamp * 4.0 - own * 2.0, uv.y - flash * 10.0);
  vec3 a = texture2D(Texture, t).rgb;
  // The paint tells its own relief: what the painter lit stands proud, what he darkened lies deep. So every
  // rivet, scar and fold turns the light a little, whichever way it comes.
  vec2 e = vec2(0.0009765625, 0.0);
  vec2 g = vec2(bright(texture2D(Texture, t + e.xy).rgb), bright(texture2D(Texture, t + e.yx).rgb)) - bright(a);
  g = clamp(g * clamp((max(abs(g.x), abs(g.y)) - 0.008) / 0.03, 0.0, 1.0) * mix(1.7, 0.7, own), -0.55, 0.55) * (1.0 - lamp);
  vec2 f = nd.xy + vec2(-g.x, g.y); f *= min(1.0, 0.985 / max(length(f), 0.001));
  // From the screen's directions to the floor's: across, towards the viewer, and up.
  float z = sqrt(max(1.0 - dot(f, f), 0.0));
  vec3 n = normalize(vec3(f.x, z * 0.8253 - f.y * 0.5646, f.y * 0.8253 + z * 0.5646));
  vec3 c = min(a * tint.rgb * 1.22, 1.0);
  // Hide, bark and rock have pores and scratches of their own.
  c *= mix(1.0, clamp(texture2D(Grain, fract(t * 4.3)).b * 1.75 + 0.04, 0.35, 1.5), Fine * (1.0 - lamp) * (1.0 - own));
  c = pow(c, vec3(1.76));
  // A menu brings a light of its own.
  vec3 L = mix(light(at), Here.rgb, Here.a); vec3 D = mix(way(at), vec3(-0.45, 0.45, 0.77), Here.a);
  float face = max(dot(n, D), 0.0); float shine = max(dot(n, normalize(D + vec3(0.0, 0.8253, 0.5646))), 0.0); float w = bright(c);
  // Cool from above, warm from the floor.
  vec3 col = c * (L * (0.44 + 1.02 * face) + mix(vec3(0.115, 0.095, 0.085), vec3(0.20, 0.225, 0.29), n.z * 0.5 + 0.5));
  // Faces are never lost in the dark: a soft light of their own, from where the viewer stands.
  float seen = own * smoothstep(64.0, 112.0, -wp.y); col += c * seen * (0.30 + 0.34 * L) * (0.55 + 0.45 * z);
  // Pale metal and wet skin glint; everything has a sheen.
  col += L * (pow(shine, 26.0) * (0.03 + 1.5 * w * w) + pow(shine, 7.0) * (0.02 + 0.22 * w));
  // Light caught along the edges.
  float rim = pow(1.0 - z, 3.0);
  col += L / (1.0 + 0.4 * L) * (0.05 + c) * rim * max(dot(n, D) + 0.35, 0.0);
  // Close to the ground less gets in.
  col *= mix(mix(0.60, 0.90, own), 1.0, smoothstep(0.0, 46.0, -wp.y));
  col = sqrt(soft(col) * 1.06);
  col *= 0.76 + 0.46 * max(dot(n, normalize(vec3(-0.62, 0.35, 0.70))), 0.0);
  col = mix(min(col, vec3(0.94)), sqrt(c) * 1.02 + 0.05, lamp * 0.92);
  col = mix(col, vec3(1.0, 0.95, 0.88), min(flash * 0.1, 1.0));
  gl_FragColor = vec4(col, 1.0) * tint.a;
}");

const SHADED: &str = "#version 100
precision lowp float;
varying vec4 tint;
void main() { gl_FragColor = vec4(0.0, 0.0, 0.0, tint.a); }";

const LIGHT: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd;
uniform sampler2D Texture; uniform vec4 Field; uniform float Count;
uniform vec4 Place[24]; uniform vec4 Glow[24];
float gap(vec2 p) { return texture2D(Texture, (p - Field.xy) * Field.zw).g * 288.0 - 48.0; }
void main() {
  // uv: the place in the world. nd: height, which way a wall faces, and 1 for walls plus 2 for the direction half.
  float half2 = step(1.5, nd.w); float wall = nd.w - 2.0 * half2;
  vec3 N = mix(vec3(0.0, 0.0, 1.0), vec3(nd.yz, 0.0), wall);
  vec2 g = uv + nd.yz * wall * 16.0; float here = gap(uv);
  if (wall < 0.5 && here < 14.0) {
    // On or beside a wall: judge the light from the open floor next to it.
    vec2 out_ = vec2(gap(uv + vec2(9.0, 0.0)) - gap(uv - vec2(9.0, 0.0)), gap(uv + vec2(0.0, 9.0)) - gap(uv - vec2(0.0, 9.0)));
    g = uv + normalize(out_ + 1e-4) * (14.0 - here);
  }
  vec3 P = vec3(g, nd.x);
  vec3 sum = tint.rgb * tint.rgb; vec3 dir = vec3(0.0, 0.30, 0.95) * dot(sum, vec3(0.4)); float all = dot(sum, vec3(0.4)) * 1.6 + 0.0001;
  for (int i = 0; i < 24; i++) {
    if (float(i) >= Count) break;
    vec4 l = Place[i]; vec3 d = l.xyz - P; float q = dot(d, d) / (l.w * l.w);
    if (q >= 1.0) continue;
    float far = sqrt(dot(d, d)); vec3 u = d / far;
    float f = (1.0 - q) * (1.0 - q) / (1.0 + 5.0 * q);
    float k = f * max(dot(N, u) * 0.75 + 0.25, 0.0);
    if (Glow[i].w > 0.5 && k > 0.004) {
      float len = length(d.xy); vec2 step_ = d.xy / max(len, 1.0); float t = 14.0; float s = 1.0;
      for (int j = 0; j < 9; j++) {
        if (t > len - 20.0) break;
        float h = gap(g + step_ * t); s = min(s, (h + 7.0) * 7.0 / t); t += clamp(h, 11.0, 130.0);
      }
      k *= clamp(s, 0.0, 1.0);
    }
    vec3 c = Glow[i].rgb * k; sum += c; float w = dot(c, vec3(0.4)); dir += u * w; all += w;
  }
  float floor_ = here < 0.0 ? 0.85 : mix(0.42, 1.0, smoothstep(0.0, 62.0, here));
  float ao = mix(floor_, mix(0.62, 1.0, smoothstep(0.0, 46.0, nd.x)), wall);
  gl_FragColor = half2 > 0.5 ? vec4(dir / all * 0.5 + 0.5, 1.0) : vec4(sqrt(sum * ao * 0.25), 1.0);
}";

const BRIGHT: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd; uniform sampler2D Texture;
void main() {
  vec2 s = nd.xy;
  vec3 c = (texture2D(Texture, uv + s).rgb + texture2D(Texture, uv - s).rgb + texture2D(Texture, uv + vec2(s.x, -s.y)).rgb + texture2D(Texture, uv + vec2(-s.x, s.y)).rgb) * 0.25;
  float b = max(max(c.r, c.g), c.b);
  gl_FragColor = vec4(c * c * smoothstep(0.62, 1.0, b), 1.0);
}";
const SPREAD: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd; uniform sampler2D Texture;
void main() {
  vec2 s = nd.xy;
  vec3 c = texture2D(Texture, uv + s).rgb + texture2D(Texture, uv - s).rgb + texture2D(Texture, uv + vec2(s.x, -s.y)).rgb + texture2D(Texture, uv + vec2(-s.x, s.y)).rgb;
  gl_FragColor = vec4(c * 0.25 * tint.rgb, 1.0);
}";
const FINISH: &str = "#version 100
precision highp float;
varying vec2 uv; varying vec4 tint; varying vec4 nd;
uniform sampler2D Texture; uniform sampler2D Bloom; uniform vec4 Tone; uniform vec4 Extra;
uniform vec4 Warm; uniform vec4 Haze; uniform vec4 Rush;
void main() {
  vec3 c = texture2D(Texture, uv).rgb; vec3 b = texture2D(Bloom, uv).rgb;
  float smear = dot(Rush.xy, Rush.xy);
  if (smear > 0.0) {
    // The world streams past; whoever is rolling stays sharp in the middle of it.
    vec2 from = (uv - Rush.zw) * vec2(1.0, 0.62); vec2 way = Rush.xy * smoothstep(0.05, 0.24, length(from));
    c = (c * 2.0 + texture2D(Texture, uv + way * 0.5).rgb * 1.5 + texture2D(Texture, uv - way * 0.5).rgb * 1.5
      + texture2D(Texture, uv + way).rgb + texture2D(Texture, uv - way).rgb) / 7.0;
  }
  b *= Extra.w; b /= 1.0 + 0.9 * max(max(b.r, b.g), b.b);
  c = c * c * 1.08 + b;
  c = c * (1.0 + c * 0.10) / (1.0 + c * 0.32);
  c = sqrt(c);
  float g = dot(c, vec3(0.30, 0.59, 0.11));
  c = mix(vec3(g), c, 1.14 * (1.0 - 0.85 * Extra.y));
  c = mix(c, c * c * (3.0 - 2.0 * c), 0.22);
  // The dark takes the colour of the land, and the bright that of its fires.
  c += Tone.rgb * (1.0 - g) * (1.0 - g);
  c *= mix(vec3(1.0), Warm.rgb, smoothstep(0.30, 0.95, g) * Warm.w);
  // The far end sinks into the land's own haze.
  float far = smoothstep(0.30, 0.0, uv.y) * Tone.w;
  // Light on its way through that air is scattered: haze is brighter about whatever shines in it.
  c = mix(c, c * 0.62 + Tone.rgb * 1.6 + Haze.rgb * Haze.w + b * 0.30, far * 0.75);
  vec2 v = uv - 0.5; float r = dot(v, v);
  c *= 1.0 - r * 0.62;
  c = mix(c, vec3(0.62, 0.02, 0.04), clamp(r * 2.6 - 0.12, 0.0, 1.0) * Extra.x);
  c *= 1.0 - Extra.z;
  c += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
  gl_FragColor = vec4(c, 1.0);
}";

const WHOLE: art::Region = (0.0, 0.0, 1.0, 1.0);

fn build(vertex: &str, fragment: &str, blend: Option<BlendState>, uniforms: &[(&str, UniformType, usize)], textures: &[&str]) -> Result<Material, macroquad::Error> {
    build_deep(vertex, fragment, blend, Comparison::Always, uniforms, textures)
}

/// The same, for what may hide or be hidden: it is drawn only where the test holds.
fn build_deep(vertex: &str, fragment: &str, blend: Option<BlendState>, depth_test: Comparison, uniforms: &[(&str, UniformType, usize)], textures: &[&str]) -> Result<Material, macroquad::Error> {
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            pipeline_params: PipelineParams { color_blend: blend, depth_test, depth_write: depth_test != Comparison::Always, ..Default::default() },
            uniforms: uniforms.iter().map(|&(name, kind, n)| if n > 1 { UniformDesc::new(name, kind).array(n) } else { UniformDesc::new(name, kind) }).collect(),
            textures: textures.iter().map(|t| (*t).to_owned()).collect(),
        },
    )
}

fn compile() -> Result<(Inks, Passes), macroquad::Error> {
    use UniformType::{Float1, Float4};
    let over = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha)));
    let add = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One));
    let world: &[(&str, UniformType, usize)] = &[("Screen", Float4, 1), ("Eye", Float4, 1), ("Field", Float4, 1)];
    let maps = &["Light", "Grid", "Noise"];
    let fx = build(BASE, FX, over, &[], &[])?;
    let paste = build(BASE, PASTE, over, &[], &[])?;
    let figure = build_deep(FIGURE_V, FIGURE, over, Comparison::LessOrEqual, &[("Screen", Float4, 1), ("Texel", Float4, 1), ("Fine", Float1, 1)], &["Light"])?;
    let solid = build_deep(SOLID_V, SOLID, over, Comparison::LessOrEqual, &[("Screen", Float4, 1), ("Fine", Float1, 1), ("Here", Float4, 1)], &["Light", "Grain"])?;
    let shade = build_deep(BASE, SHADED, over, Comparison::Less, &[], &[])?;
    let ground = build(WORLD, GROUND, over, &[world, &[("Fine", Float1, 1)]].concat(), &["Light", "Grid", "Grain"])?;
    let liquid = build(WORLD, LIQUID, over, world, maps)?;
    let water = build_deep(WORLD, WATER, over, Comparison::LessOrEqual, world, maps)?;
    let halo = build(BASE, HALO, over, &[], &[])?;
    let light = build(BASE, LIGHT, None, &[("Field", Float4, 1), ("Count", Float1, 1), ("Place", Float4, LAMPS), ("Glow", Float4, LAMPS)], &[])?;
    let bright = build(BASE, BRIGHT, None, &[], &[])?;
    let down = build(BASE, SPREAD, None, &[], &[])?;
    let up = build(BASE, SPREAD, add, &[], &[])?;
    let finish = build(BASE, FINISH, None, &[("Tone", Float4, 1), ("Extra", Float4, 1), ("Warm", Float4, 1), ("Haze", Float4, 1), ("Rush", Float4, 1)], &["Bloom"])?;
    let passes = Passes { light, bright, down, up, finish, figure: figure.clone(), solid: solid.clone(), ground: ground.clone(), liquid: liquid.clone(), water: water.clone() };
    Ok((Inks { paste, fx, figure, solid, shade, ground, liquid, water, halo }, passes))
}

/// What this phone settled on the last time, so that it does not have to stutter to find out again.
fn remembered() -> Quality {
    let new = if cfg!(target_arch = "wasm32") { Quality::High } else { Quality::Ultra };
    let kept = crate::phone::ease(-1);
    Quality::ALL.into_iter().find(|q| *q as i32 == kept).unwrap_or(new)
}

impl Gpu {
    pub fn new() -> Self {
        let passes = match compile() {
            Ok((inks, passes)) => {
                art::give_inks(inks);
                Some(passes)
            }
            Err(e) => {
                println!("shaders are not available, drawing plainly: {e:?}");
                None
            }
        };
        let noise = passes.as_ref().map(|p| {
            let i = art::picture(include_bytes!("../assets/fx/noise.jpg"));
            let t = Texture2D::from_rgba8(i.width, i.height, &i.bytes);
            p.liquid.set_texture("Noise", t.clone());
            p.water.set_texture("Noise", t.clone());
            let i = art::picture(include_bytes!("../assets/fx/grain.jpg"));
            let rock = Texture2D::from_rgba8(i.width, i.height, &i.bytes);
            rock.set_filter(FilterMode::Linear);
            p.ground.set_texture("Grain", rock.clone());
            p.solid.set_texture("Grain", rock.clone());
            p.ground.set_uniform("Fine", 1.0f32);
            p.solid.set_uniform("Fine", 0.22f32);
            p.solid.set_uniform("Here", Vec4::ZERO);
            // Kept here: a picture nobody holds is thrown away, whoever is drawing with it.
            [t, rock]
        });
        let mould = passes.as_ref().and_then(|_| Mould::new(SOLID, SHADED));
        Self { passes, targets: None, grid: None, noise, mould, shape: std::cell::OnceCell::new(), window: Rect::new(0.0, 0.0, 1.0, 1.0), scene: None, quality: remembered(), fixed: None, spent: 0.0, frames: 0, settle: 30, crawl: 0, smooth: 0, tried: false, close: false }
    }

    /// Whether the shaders work here. When they do not, callers shade by hand.
    pub fn on(&self) -> bool {
        self.passes.is_some() && self.noise.is_some()
    }

    /// Takes in a new floor: its distances become a texture the shaders can read.
    pub fn enter(&mut self, map: &Map) {
        let Some(p) = &self.passes else { return };
        let (w, h) = map.size;
        let mut px = Vec::with_capacity(w * h * 4);
        let pack = |d: f32| ((d + 48.0) / 288.0 * 255.0).clamp(0.0, 255.0) as u8;
        for i in 0..w * h {
            let (wall, shade) = map.shade(i);
            px.extend([pack(wall), pack(shade), (map.water[i] + 128.0).clamp(0.0, 255.0) as u8, 255]);
        }
        let grid = Texture2D::from_rgba8(w as u16, h as u16, &px);
        // Grid points sit on texel centres.
        let step = crate::map::STEP;
        let field = vec4(-0.5 * step, -0.5 * step, 1.0 / (w as f32 * step), 1.0 / (h as f32 * step));
        for m in [&p.ground, &p.liquid] {
            m.set_texture("Grid", grid.clone());
            m.set_uniform("Field", field);
        }
        p.light.set_uniform("Field", field);
        self.grid = Some((grid, field));
    }

    /// Applies the saved graphics setting: 0 for automatic, then high, medium, low and ultra.
    pub fn set(&mut self, choice: u8) {
        self.fixed = [None, Some(Quality::High), Some(Quality::Medium), Some(Quality::Low), Some(Quality::Ultra)][choice as usize % 5];
        self.quality = self.fixed.unwrap_or_else(remembered);
        (self.spent, self.frames, self.settle, self.smooth) = (0.0, 0, 30, 0);
    }
    /// The setting in words.
    pub fn setting(&self) -> &'static str {
        match (self.fixed, self.quality) {
            (None, Quality::Ultra) => "AUTO (ULTRA)",
            (Some(Quality::Ultra), _) => "ULTRA",
            (None, Quality::High) => "AUTO (HIGH)",
            (None, Quality::Medium) => "AUTO (MEDIUM)",
            (None, Quality::Low) => "AUTO (LOW)",
            (None, Quality::Least) => "AUTO (LOWEST)",
            (Some(Quality::High), _) => "HIGH",
            (Some(Quality::Medium), _) => "MEDIUM",
            (Some(_), _) => "LOW",
        }
    }

    /// Watches how long frames take and eases off if the phone cannot keep up.
    pub fn measure(&mut self, dt: f32) {
        if let Some(q) = self.fixed {
            self.quality = q;
            return;
        }
        // One long gap is the browser or a new floor, not the picture. Many in a row are the picture:
        // a phone that slow must still be helped.
        if dt > 0.25 {
            self.crawl = if dt < 2.0 { self.crawl + 1 } else { 0 };
            if self.crawl >= 8 {
                self.crawl = 0;
                self.ease_off(2);
            }
            return;
        }
        self.crawl = 0;
        if self.settle > 0 {
            self.settle -= 1;
            return;
        }
        self.frames += 1;
        self.spent += dt;
        if self.frames < 90 {
            return;
        }
        let each = self.spent / self.frames as f32;
        (self.spent, self.frames) = (0.0, 0);
        self.smooth = if each < 1.0 / 57.0 { self.smooth + 1 } else { 0 };
        let down = if each > 1.0 / 26.0 {
            2
        } else if each > 1.0 / 45.0 {
            1
        } else if self.smooth >= 12 && !self.tried {
            // Easy going for a while: worth one try at a better picture.
            self.tried = true;
            -1
        } else {
            0
        };
        self.ease_off(down);
    }

    /// Moves so many steps down the levels of quality, or up if negative.
    fn ease_off(&mut self, down: i32) {
        let next = self.quality.step(down);
        if next != self.quality {
            self.quality = next;
            (self.settle, self.smooth) = (30, 0);
            crate::phone::ease(next as i32);
        }
    }

    fn resize(&mut self) {
        let (sharp, coarse, _) = self.quality.terms();
        let k = screen_dpi_scale() * sharp;
        let size = ((screen_width() * k).round().max(8.0) as u32, (screen_height() * k).round().max(8.0) as u32);
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let small = |n: u32| render_target((size.0 / n).max(2), (size.1 / n).max(2));
        let light = render_target((screen_width() / coarse).ceil().max(2.0) as u32, (screen_height() / coarse).ceil().max(2.0) as u32 * 2);
        self.targets = Some(Targets { size, light, scene: render_target_ex(size.0, size.1, RenderTargetParams { depth: true, ..Default::default() }), glow: [small(4), small(8), small(16), small(32)] });
    }

    /// Works out the light, then points all further drawing at the scene. `window` is the part of
    /// the picture that will fill the screen.
    pub fn begin(&mut self, map: &Map, view: &View, lights: &[Light], ambient: impl Fn(Vec2) -> [f32; 3], window: Rect) {
        self.close = window.w < screen_width() * 0.98;
        if self.passes.is_none() {
            if self.close {
                set_camera(&Glass(window));
            }
            clear_background(BLACK);
            return;
        }
        self.resize();
        let (Some(p), Some(t), Some((grid, _))) = (&self.passes, &self.targets, &self.grid) else { return };
        let (w, h) = (screen_width(), screen_height());
        let most = self.quality.terms().2;
        let mut place = [Vec4::ZERO; LAMPS];
        let mut shine = [Vec4::ZERO; LAMPS];
        for (i, l) in lights.iter().take(most).enumerate() {
            place[i] = vec4(l.pos.x, l.pos.y, l.high, l.radius);
            shine[i] = vec4(l.color.r, l.color.g, l.color.b, if l.shadow { 1.0 } else { 0.0 });
        }
        p.light.set_uniform("Count", lights.len().min(most) as f32);
        p.light.set_uniform_array("Place", &place);
        p.light.set_uniform_array("Glow", &shine);

        set_camera(&Sheet(&t.light, Rect::new(0.0, 0.0, w, h * 2.0)));
        clear_background(BLACK);
        gl_use_material(&p.light);
        let mut b = Batch::new(Ink::Plain, Some(grid.clone()));
        for half in 0..2 {
            let (down, kind) = (h * half as f32, 2.0 * half as f32);
            const N: (i32, i32) = (16, 12);
            let corner = |i: i32, j: i32| vec2(w * i as f32 / N.0 as f32, h * j as f32 / N.1 as f32);
            let shade = |s: Vec2| {
                let [r, g, b] = ambient(view.world(s)).map(|v| v.max(0.0).sqrt());
                Color::new(r.min(1.0), g.min(1.0), b.min(1.0), 1.0)
            };
            let tints: Vec<Color> = (0..=N.1).flat_map(|j| (0..=N.0).map(move |i| (i, j))).map(|(i, j)| shade(corner(i, j))).collect();
            for j in 0..N.1 {
                for i in 0..N.0 {
                    let at = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    b.shape(
                        at.map(|(i, j)| corner(i, j) + vec2(0.0, down)),
                        at.map(|(i, j)| tints[(j * (N.0 + 1) + i) as usize]),
                        at.map(|(i, j)| view.world(corner(i, j))),
                        [vec4(0.0, 0.0, 0.0, kind); 4],
                    );
                }
            }
            for e in map.edges.iter().filter(|e| e.faces() && view.sees((e.a + e.b) * 0.5, 700.0)) {
                let (sa, sb) = (view.screen(e.a), view.screen(e.b));
                if sa.x.max(sb.x) < 0.0 || sa.x.min(sb.x) > w {
                    continue;
                }
                let depth = view.depth();
                let rise = |s: Vec2, k: f32| s.y - (s.y - k * depth.size(s.y)).clamp(0.0, h);
                let up = |s: Vec2, k: f32| s + vec2(depth.lean(s.x) * rise(s, k), down - rise(s, k));
                let tint = shade((sa + sb) * 0.5 + vec2(0.0, 30.0));
                let data = |k: f32| vec4(k, e.normal.x, e.normal.y, 1.0 + kind);
                b.shape(
                    // A little higher than the wall, so that the coping on top is lit as well.
                    [up(sa, e.high.0 + 24.0), up(sb, e.high.1 + 24.0), up(sb, 0.0), up(sa, 0.0)],
                    [tint; 4],
                    [e.a, e.b, e.b, e.a],
                    [data(rise(sa, e.high.0 + 24.0)), data(rise(sb, e.high.1 + 24.0)), data(rise(sb, 0.0)), data(rise(sa, 0.0))],
                );
            }
        }
        b.draw_now();

        let screen = vec4(w, h, 1.0 / w, 1.0 / h);
        for m in [&p.ground, &p.figure, &p.solid, &p.liquid, &p.water] {
            m.set_texture("Light", t.light.texture.clone());
            m.set_uniform("Screen", screen);
        }
        for m in [&p.ground, &p.liquid] {
            m.set_uniform("Eye", vec4(view.cam.x, view.cam.y, view.tilt, 1.0 / view.scale));
        }
        self.window = window;
        let camera = Sheet(&t.scene, window);
        set_camera(&camera);
        clear_background(BLACK);
        let grain = self.noise.as_ref().map(|n| n[1].raw_miniquad_id());
        let place = grain.map(|grain| Place {
            pass: Some(t.scene.render_pass.raw_miniquad_id()), projection: camera.matrix(), screen: screen.to_array(),
            light: Some(t.light.texture.raw_miniquad_id()), grain, here: [0.0; 4], fresh: false,
        });
        self.scene = place;
    }

    /// The shaders for figures that the graphics chip bends itself.
    pub fn mould(&self) -> Option<&Mould> {
        self.mould.as_ref()
    }

    /// Figures to be drawn into the scene, or straight onto the screen for a menu.
    pub fn crowd(&self, menu: bool) -> Option<Crowd> {
        self.mould.as_ref()?;
        if !menu {
            return self.scene.clone().map(Crowd::new);
        }
        let (w, h) = (screen_width(), screen_height());
        let grain = self.noise.as_ref()?[1].raw_miniquad_id();
        Some(Crowd::new(Place {
            pass: None, projection: Mat4::orthographic_rh_gl(0.0, w, h, 0.0, -1.0, 1.0), screen: [w, h, 1.0 / w, 1.0 / h],
            light: None, grain, here: [1.05, 0.99, 0.96, 1.0], fresh: true,
        }))
    }

    /// Draws something into a small picture that `window` fills, and goes back to what was being drawn: the scene, or the
    /// screen itself for a menu.
    pub fn aside(&self, window: Rect, menu: bool, draw: impl FnOnce()) -> Texture2D {
        let t = self.shape.get_or_init(|| {
            let t = render_target(260, 312);
            t.texture.set_filter(FilterMode::Linear);
            t
        });
        art::flush();
        set_camera(&Sheet(t, window));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        draw();
        match &self.targets {
            Some(all) if !menu => set_camera(&Sheet(&all.scene, self.window)),
            _ => set_default_camera(),
        }
        t.texture.clone()
    }

    /// Tells the figure shader how large one pixel of the coming sheet is.
    pub fn sheet(&self, texture: &Texture2D) {
        if let Some(p) = &self.passes {
            let (w, h) = (texture.width(), texture.height());
            let fine = self.quality == Quality::High;
            let (pw, ph) = if self.close && fine { (w, h) } else { (0.0, 0.0) };
            p.figure.set_uniform("Texel", vec4(1.0 / w, 1.0 / h, pw, ph));
            p.figure.set_uniform("Fine", if fine { 1.0f32 } else { 0.0 });
        }
    }

    /// Adds the glow and puts the finished picture on the screen.
    pub fn end(&self, mood: Mood) {
        art::plain();
        let (Some(p), Some(t)) = (&self.passes, &self.targets) else {
            set_default_camera();
            return;
        };
        let (w, h) = (screen_width(), screen_height());
        let pass = |to: Option<&RenderTarget>, from: &RenderTarget, m: &Material, tint: f32| {
            match to {
                Some(to) => set_camera(&Sheet(to, Rect::new(0.0, 0.0, w, h))),
                None => set_default_camera(),
            }
            gl_use_material(m);
            let mut b = Batch::new(Ink::Plain, Some(from.texture.clone()));
            let s = vec4(1.0 / from.texture.width(), 1.0 / from.texture.height(), 0.0, 0.0);
            let c = Color::new(tint, tint, tint, 1.0);
            b.quad([vec2(0.0, 0.0), vec2(w, 0.0), vec2(w, h), vec2(0.0, h)], [c; 4], WHOLE, [s; 4]);
            b.draw_now();
        };
        pass(Some(&t.glow[0]), &t.scene, &p.bright, 1.0);
        let spreads = self.quality.spreads();
        for i in 1..spreads {
            pass(Some(&t.glow[i]), &t.glow[i - 1], &p.down, 1.0);
        }
        // Fewer, wider steps each carry more, so the glow stays about as strong.
        let carry = if spreads == 4 { 0.80 } else { 1.95 };
        for i in (0..spreads - 1).rev() {
            pass(Some(&t.glow[i]), &t.glow[i + 1], &p.up, carry);
        }
        p.finish.set_texture("Bloom", t.glow[0].texture.clone());
        let [r, g, b] = mood.shade;
        p.finish.set_uniform("Tone", vec4(r, g, b, mood.far));
        p.finish.set_uniform("Extra", vec4(mood.hurt, mood.drain, mood.dark, mood.glow * 0.95));
        // A tint, not a brightness: the brightest of the three stays as it is.
        let tint = |c: [f32; 3]| { let top = c[0].max(c[1]).max(c[2]).max(0.01); c.map(|v| 0.55 + 0.45 * v / top) };
        let ([wr, wg, wb], [hr, hg, hb]) = (tint(mood.warm), mood.haze);
        p.finish.set_uniform("Warm", vec4(wr, wg, wb, 0.42));
        p.finish.set_uniform("Haze", vec4(hr, hg, hb, 0.055));
        // The slowest phones are spared the smear.
        let rush = if matches!(self.quality, Quality::Low | Quality::Least) { Vec2::ZERO } else { mood.rush };
        p.finish.set_uniform("Rush", vec4(rush.x, rush.y, mood.hero.x, mood.hero.y));
        pass(None, &t.scene, &p.finish, 1.0);
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(quality: Quality) -> Gpu {
        Gpu { passes: None, targets: None, grid: None, noise: None, mould: None, shape: std::cell::OnceCell::new(), window: Rect::new(0.0, 0.0, 1.0, 1.0), scene: None, quality, fixed: None, spent: 0.0, frames: 0, settle: 0, crawl: 0, smooth: 0, tried: false, close: false }
    }
    fn run(g: &mut Gpu, fps: f32, frames: u32) {
        (0..frames).for_each(|_| g.measure(1.0 / fps));
    }

    #[test]
    fn a_struggling_phone_is_eased_quickly_and_a_quick_one_is_not() {
        let mut g = gpu(Quality::High);
        run(&mut g, 22.0, 90);
        assert_eq!(g.quality, Quality::Low);
        run(&mut g, 30.0, 120);
        assert_eq!(g.quality, Quality::Least);
        // A quick one climbs to the best there is and stays.
        let mut g = gpu(Quality::High);
        run(&mut g, 60.0, 2000);
        assert_eq!(g.quality, Quality::Ultra);
        // Being put away for an hour says nothing.
        g.measure(3600.0);
        run(&mut g, 60.0, 200);
        assert_eq!(g.quality, Quality::Ultra);
    }

    #[test]
    fn a_better_picture_is_tried_once() {
        let mut g = gpu(Quality::Low);
        run(&mut g, 60.0, 90 * 12);
        assert_eq!(g.quality, Quality::Medium);
        run(&mut g, 35.0, 130);
        assert_eq!(g.quality, Quality::Low);
        run(&mut g, 60.0, 90 * 30);
        assert_eq!(g.quality, Quality::Low);
    }
}
