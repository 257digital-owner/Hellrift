//! The chat window: a sheet of dark, half clear slate with a thin edge of dull gold; and the small strip it folds into, which
//! stays at the left edge while the game goes on.

use macroquad::prelude::{vec2, Color, Rect, Vec2, WHITE};

use crate::art::{alpha, arc, centered_text, draw_circle, draw_line, draw_rectangle, draw_rectangle_lines, draw_triangle, patch, shadow_text, text_width, SOLID};

/// #1a1816 at the top and #141312 at the foot; dull gold for edges, and a lighter one for what is read.
const HIGH: Color = Color::new(0.102, 0.094, 0.086, 0.93);
const LOW: Color = Color::new(0.078, 0.075, 0.071, 0.95);
const EDGE: Color = Color::new(0.56, 0.46, 0.28, 0.85);
pub const LEAF: Color = Color::new(0.84, 0.71, 0.46, 1.0);
const INK: Color = Color::new(0.10, 0.09, 0.08, 1.0);
const PALE: Color = Color::new(0.80, 0.77, 0.70, 1.0);

/// A small picture beside a word.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Bubble,
    Walker,
    Kit,
    Check,
    Swords,
    Heart,
    Hand,
    Arrow,
    Clover,
    Tick,
    Cross,
    Wave,
    Quill,
    Badge,
    Fold,
    Grow,
    // For the game menu and the friends panel.
    Play,
    Speaker,
    Shake,
    Screen,
    Skull,
    Disk,
    Leave,
    Map,
    Home,
    Book,
    Captions,
    Person,
    People,
    Block,
    Headset,
    Plus,
}
/// Those of the phrases, in their order.
pub const PHRASED: [Mark; 12] = [
    Mark::Bubble, Mark::Walker, Mark::Kit, Mark::Check, Mark::Swords, Mark::Heart, Mark::Hand, Mark::Arrow, Mark::Clover, Mark::Tick, Mark::Cross, Mark::Wave,
];

fn shade(r: Rect, top: Color, foot: Color) {
    patch(SOLID, [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)], [top, top, foot, foot], 0.0, 0.0);
}
/// The edge of a slab, each side laid by itself and wholly inside it.
fn edge(r: Rect, t: f32, c: Color) {
    draw_rectangle(r.x, r.y, r.w, t, c);
    draw_rectangle(r.x, r.y + r.h - t, r.w, t, c);
    draw_rectangle(r.x, r.y + t, t, r.h - 2.0 * t, c);
    draw_rectangle(r.x + r.w - t, r.y + t, t, r.h - 2.0 * t, c);
}
/// A line that fades out towards `to`.
fn fading(from: Vec2, to: Vec2, thick: f32, c: Color) {
    let n = (to - from).normalize_or_zero().perp() * thick * 0.5;
    patch(SOLID, [from + n, to + n, to - n, from - n], [c, alpha(c, 0.0), alpha(c, 0.0), c], 0.0, 0.0);
}

/// Draws `m` about 16 units large, `k` times.
pub fn mark(m: Mark, p: Vec2, k: f32, c: Color) {
    let line = |x1: f32, y1: f32, x2: f32, y2: f32, t: f32| draw_line(p.x + x1 * k, p.y + y1 * k, p.x + x2 * k, p.y + y2 * k, t * k, c);
    let dot = |x: f32, y: f32, r: f32| draw_circle(p.x + x * k, p.y + y * k, r * k, c);
    let slab = |x: f32, y: f32, w: f32, h: f32, c: Color| draw_rectangle(p.x + x * k, p.y + y * k, w * k, h * k, c);
    let wedge = |a: (f32, f32), b: (f32, f32), d: (f32, f32)| draw_triangle(p + vec2(a.0, a.1) * k, p + vec2(b.0, b.1) * k, p + vec2(d.0, d.1) * k, c);
    match m {
        Mark::Bubble => {
            slab(-5.0, -6.0, 10.0, 10.0, c);
            for x in [-5.0, 5.0] {
                dot(x, -1.0, 5.0);
            }
            wedge((-6.0, 2.0), (0.0, 3.0), (-7.0, 8.0));
            for x in [-4.0, 0.0, 4.0] {
                draw_circle(p.x + x * k, p.y - k, 1.2 * k, INK);
            }
        }
        Mark::Walker => {
            dot(1.0, -6.4, 2.1);
            line(0.6, -4.0, -0.4, 1.4, 3.0);
            line(-0.4, 1.0, 2.6, 4.0, 1.9);
            line(2.6, 4.0, 2.8, 8.0, 1.9);
            line(-0.4, 1.0, -2.6, 7.6, 1.9);
            line(0.4, -3.0, 4.0, -0.4, 1.6);
            line(0.2, -3.0, -3.4, -0.2, 1.6);
        }
        Mark::Kit => {
            slab(-7.0, -4.0, 14.0, 10.4, c);
            line(-3.0, -4.0, -3.0, -7.0, 1.5);
            line(3.0, -4.0, 3.0, -7.0, 1.5);
            line(-3.6, -7.0, 3.6, -7.0, 1.5);
            slab(-1.1, -2.2, 2.2, 6.8, INK);
            slab(-3.4, 0.1, 6.8, 2.2, INK);
        }
        Mark::Check => {
            dot(0.0, 0.0, 7.2);
            draw_line(p.x - 3.4 * k, p.y + 0.2 * k, p.x - 0.9 * k, p.y + 2.9 * k, 1.9 * k, INK);
            draw_line(p.x - 0.9 * k, p.y + 2.9 * k, p.x + 3.8 * k, p.y - 2.9 * k, 1.9 * k, INK);
        }
        Mark::Swords => {
            for s in [-1.0, 1.0] {
                line(-6.6 * s, -7.0, 4.6 * s, 5.0, 1.9);
                line(1.4 * s, 5.6, 5.8 * s, 1.2, 1.7);
                line(4.4 * s, 4.8, 7.0 * s, 7.4, 2.3);
            }
        }
        Mark::Heart => {
            // A heart over an open hand.
            dot(-1.9, -4.6, 2.3);
            dot(1.9, -4.6, 2.3);
            wedge((-4.0, -3.7), (4.0, -3.7), (0.0, 0.8));
            line(-7.0, 3.4, 1.0, 3.4, 2.2);
            line(0.4, 4.4, 6.8, 1.8, 2.0);
            line(-7.0, 6.2, 2.0, 6.2, 2.4);
            line(1.6, 6.4, 6.8, 2.6, 2.0);
        }
        Mark::Hand => {
            slab(-4.2, -0.6, 8.0, 5.6, c);
            dot(-0.2, 4.8, 3.9);
            for (x, y) in [(-3.4, -5.2), (-1.1, -6.8), (1.2, -6.4), (3.3, -4.6)] {
                line(x, y, x, 0.4, 1.8);
            }
            line(-6.6, 0.2, -3.0, 4.2, 2.0);
        }
        Mark::Wave => {
            for (x, y) in [(-4.4, -3.4), (-1.6, -5.6), (1.4, -6.0), (4.2, -4.4)] {
                line(x, y, x * 0.55 + 0.8, 1.6, 1.8);
            }
            dot(0.8, 3.0, 3.8);
            line(-5.8, 2.0, -1.4, 4.0, 2.0);
            arc(p, 7.4 * k, 8.6 * k, 0.9, 1.7, c);
            arc(p, 7.4 * k, 8.6 * k, 3.9, 4.6, c);
        }
        Mark::Arrow => {
            line(-7.0, 0.0, 5.6, 0.0, 2.0);
            line(1.4, -4.6, 6.4, 0.2, 2.0);
            line(1.4, 4.6, 6.4, -0.2, 2.0);
        }
        Mark::Clover => {
            for (x, y) in [(-2.9, -4.0), (2.9, -4.0), (-2.9, 1.4), (2.9, 1.4)] {
                dot(x, y, 3.0);
            }
            line(0.2, 0.0, 2.4, 7.8, 1.6);
        }
        Mark::Tick => {
            line(-6.0, 0.4, -1.6, 4.8, 2.1);
            line(-1.6, 4.8, 6.4, -5.0, 2.1);
        }
        Mark::Cross => {
            line(-4.8, -4.8, 4.8, 4.8, 2.0);
            line(-4.8, 4.8, 4.8, -4.8, 2.0);
        }
        Mark::Quill => {
            wedge((6.6, -7.4), (-3.6, 0.4), (0.6, 3.6));
            wedge((6.6, -7.4), (-4.6, -1.2), (-3.4, 2.6));
            line(-6.8, 7.4, 1.6, -1.6, 1.4);
        }
        Mark::Badge => {
            slab(-5.6, -7.0, 11.2, 8.4, c);
            wedge((-5.6, 1.2), (5.6, 1.2), (0.0, 7.8));
            for y in [-4.4, -1.4] {
                slab(-3.2, y, 6.4, 1.5, INK);
            }
        }
        Mark::Play => wedge((-4.0, -6.0), (6.4, 0.0), (-4.0, 6.0)),
        Mark::Speaker => {
            slab(-7.0, -2.6, 3.6, 5.2, c);
            wedge((-3.8, -2.4), (1.6, -6.8), (1.6, 6.8));
            wedge((-3.8, -2.4), (1.6, 6.8), (-3.8, 2.4));
            arc(p + vec2(1.0, 0.0) * k, 3.2 * k, 4.6 * k, -0.9, 0.9, c);
            arc(p + vec2(1.0, 0.0) * k, 6.2 * k, 7.6 * k, -0.9, 0.9, c);
        }
        Mark::Shake => {
            draw_rectangle_lines(p.x - 3.4 * k, p.y - 6.6 * k, 6.8 * k, 13.2 * k, 1.8 * k, c);
            for x in [-6.6, 6.6] {
                line(x, -3.4, x, 3.4, 1.6);
            }
        }
        Mark::Screen => {
            draw_rectangle_lines(p.x - 7.4 * k, p.y - 6.0 * k, 14.8 * k, 10.0 * k, 1.8 * k, c);
            line(0.0, 4.0, 0.0, 6.6, 2.0);
            line(-4.0, 7.0, 4.0, 7.0, 1.8);
        }
        Mark::Skull => {
            dot(0.0, -1.4, 5.8);
            slab(-3.4, 1.8, 6.8, 5.0, c);
            for x in [-2.3, 2.3] {
                draw_circle(p.x + x * k, p.y - 0.8 * k, 1.8 * k, INK);
            }
            slab(-0.5, 4.2, 1.0, 2.6, INK);
        }
        Mark::Disk => {
            slab(-6.6, -6.6, 13.2, 13.2, c);
            slab(-3.6, -6.6, 7.2, 4.6, INK);
            slab(-4.0, 1.4, 8.0, 5.2, INK);
        }
        Mark::Leave => {
            for (x1, y1, x2, y2) in [(1.0, -6.6, -6.0, -6.6), (-6.0, -6.6, -6.0, 6.6), (-6.0, 6.6, 1.0, 6.6), (-2.0, 0.0, 6.6, 0.0), (3.4, -3.2, 6.8, 0.2), (3.4, 3.2, 6.8, -0.2)] {
                line(x1, y1, x2, y2, 1.8);
            }
        }
        Mark::Map => {
            for (x, up) in [(-7.2, -1.0), (-2.4, 1.0), (2.4, -1.0)] {
                wedge((x, -5.0 - up), (x + 4.4, -5.0 + up), (x + 4.4, 6.0 + up));
                wedge((x, -5.0 - up), (x + 4.4, 6.0 + up), (x, 6.0 - up));
            }
        }
        Mark::Home => {
            wedge((-7.6, -0.6), (0.0, -7.4), (7.6, -0.6));
            slab(-5.2, -1.0, 10.4, 7.8, c);
            slab(-1.5, 2.0, 3.0, 4.8, INK);
        }
        Mark::Book => {
            slab(-5.8, -6.8, 11.6, 13.6, c);
            slab(-3.4, -6.8, 1.0, 13.6, INK);
            slab(-0.8, -3.6, 4.6, 1.3, INK);
        }
        Mark::Captions => {
            slab(-7.4, -5.6, 14.8, 11.2, c);
            for (x, y, w) in [(-5.2, -0.4, 4.0), (0.2, -0.4, 5.0), (-5.2, 2.4, 6.4), (2.4, 2.4, 2.8)] {
                slab(x, y, w, 1.5, INK);
            }
        }
        Mark::Person => {
            dot(0.0, -3.4, 3.4);
            dot(0.0, 6.4, 5.6);
        }
        Mark::People => {
            dot(-2.6, -3.2, 3.1);
            dot(-2.6, 5.8, 4.8);
            dot(4.4, -4.0, 2.4);
            dot(5.0, 3.6, 3.4);
        }
        Mark::Block => {
            arc(p, 5.4 * k, 7.4 * k, 0.0, std::f32::consts::TAU, c);
            line(-4.4, -4.4, 4.4, 4.4, 2.0);
        }
        Mark::Headset => {
            arc(p + vec2(0.0, 0.4) * k, 5.4 * k, 7.2 * k, std::f32::consts::PI, std::f32::consts::TAU, c);
            slab(-7.6, -0.2, 3.8, 6.4, c);
            slab(3.8, -0.2, 3.8, 6.4, c);
        }
        Mark::Plus => {
            line(-5.4, 0.0, 5.4, 0.0, 2.2);
            line(0.0, -5.4, 0.0, 5.4, 2.2);
        }
        Mark::Fold => line(-5.6, 3.0, 5.6, 3.0, 2.2),
        Mark::Grow => draw_rectangle_lines(p.x - 5.4 * k, p.y - 5.0 * k, 10.8 * k, 10.0 * k, 1.8 * k, c),
    }
}

/// The slate itself, with its edge and a turn of leaf in every corner.
pub fn slate(r: Rect) {
    draw_rectangle(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0, Color::new(0.0, 0.0, 0.0, 0.34));
    shade(r, HIGH, LOW);
    edge(r, 1.6, EDGE);
    edge(Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0), 1.0, alpha(EDGE, 0.26));
    for (x, sx) in [(r.x, 1.0), (r.x + r.w, -1.0)] {
        for (y, sy) in [(r.y, 1.0), (r.y + r.h, -1.0)] {
            draw_line(x + 5.0 * sx, y + 18.0 * sy, x + 18.0 * sx, y + 5.0 * sy, 1.3, EDGE);
            draw_line(x + 9.0 * sx, y + 9.0 * sy, x + 26.0 * sx, y + 9.0 * sy, 1.1, alpha(EDGE, 0.7));
            draw_line(x + 9.0 * sx, y + 9.0 * sy, x + 9.0 * sx, y + 26.0 * sy, 1.1, alpha(EDGE, 0.7));
        }
    }
}

/// The turned leaf in the middle of a line that fades to both sides.
pub fn filigree(mid: Vec2, half: f32) {
    for s in [-1.0, 1.0] {
        fading(mid + vec2(20.0 * s, 0.0), mid + vec2(half * s, 0.0), 1.3, EDGE);
        // Two curls that lean on each other.
        let c = mid + vec2(9.5 * s, -1.0);
        let (from, to) = if s < 0.0 { (0.2, 4.0) } else { (std::f32::consts::TAU - 4.0, std::f32::consts::TAU - 0.2) };
        arc(c, 4.0, 5.3, from, to, LEAF);
        draw_line(mid.x + 14.0 * s, mid.y + 2.0, mid.x + 22.0 * s, mid.y, 1.3, LEAF);
    }
    draw_line(mid.x - 5.0, mid.y + 3.0, mid.x, mid.y + 9.0, 1.5, LEAF);
    draw_line(mid.x + 5.0, mid.y + 3.0, mid.x, mid.y + 9.0, 1.5, LEAF);
    crate::art::diamond(mid.x, mid.y - 1.0, 3.6, LEAF);
}

/// A button of the same slate: a mark and a word. The one that matters most is bronze.
fn key(r: Rect, m: Mark, text: &str, first: bool) {
    let (top, foot) = if first { (Color::new(0.42, 0.33, 0.20, 0.96), Color::new(0.25, 0.19, 0.12, 0.96)) } else { (Color::new(0.165, 0.152, 0.138, 0.90), Color::new(0.115, 0.107, 0.098, 0.92)) };
    shade(r, top, foot);
    edge(r, 1.5, if first { LEAF } else { alpha(EDGE, 0.62) });
    let size = crate::world_map::fitting(text, 20.0, r.w - 46.0);
    let wide = text_width(text, size);
    let left = r.x + (r.w - wide - 26.0) / 2.0;
    mark(m, vec2(left + 8.0, r.y + r.h / 2.0), 1.0, LEAF);
    shadow_text(text, left + 26.0, r.y + r.h / 2.0 + size * 0.31, size, if first { WHITE } else { PALE });
}

/// How a button is to be taken.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    /// The one that matters most: warm gold.
    First,
    /// The tab that is open.
    Open,
    /// Not to be had just now.
    Off,
}

/// A button of the menus: the same slate, a mark and a word, the two set in the middle of it.
pub fn tile(r: Rect, m: Option<Mark>, text: &str, kind: Kind) {
    let (top, foot, rim) = match kind {
        Kind::First => (Color::new(0.85, 0.69, 0.40, 1.0), Color::new(0.56, 0.41, 0.19, 1.0), Color::new(0.98, 0.87, 0.60, 1.0)),
        Kind::Open => (Color::new(0.24, 0.20, 0.14, 0.95), Color::new(0.15, 0.125, 0.09, 0.95), LEAF),
        Kind::Plain => (Color::new(0.165, 0.152, 0.138, 0.90), Color::new(0.115, 0.107, 0.098, 0.92), alpha(EDGE, 0.62)),
        Kind::Off => (Color::new(0.11, 0.105, 0.10, 0.80), Color::new(0.09, 0.085, 0.08, 0.82), alpha(EDGE, 0.28)),
    };
    shade(r, top, foot);
    edge(r, 1.5, rim);
    let ink = match kind {
        Kind::First => INK,
        Kind::Off => alpha(PALE, 0.45),
        _ => PALE,
    };
    let room = if m.is_some() { 26.0 } else { 0.0 };
    let size = crate::world_map::fitting(text, 21.0, r.w - 20.0 - room);
    let left = r.x + (r.w - text_width(text, size) - room) / 2.0;
    if let Some(m) = m {
        let c = match kind {
            Kind::First => INK,
            Kind::Off => alpha(LEAF, 0.4),
            _ => LEAF,
        };
        mark(m, vec2(left + 8.0, r.y + r.h / 2.0), 1.0, c);
    }
    let base = r.y + r.h / 2.0 + size * 0.31;
    if kind == Kind::First {
        // Dark letters on gold want no shadow behind them.
        crate::art::centered_text(text, left + room + text_width(text, size) / 2.0, base, size, ink);
    } else {
        shadow_text(text, left + room, base, size, ink);
    }
}

/// Something said: who, what, and the colour of who.
pub struct Line<'a> {
    pub who: &'a str,
    pub text: &'a str,
    pub hue: Color,
}

/// Where the parts of the window lie, as the game listens for taps on them.
pub struct Places {
    pub sheet: Rect,
    pub close: Rect,
    pub fold: Rect,
    pub phrases: [Rect; 12],
    pub write: Rect,
    pub status: Rect,
}

pub fn window(at: &Places, said: &[Line], phrases: &[&str; 12], status: &str) {
    let r = at.sheet;
    let mid = r.x + r.w / 2.0;
    slate(r);
    mark(Mark::Bubble, vec2(r.x + 36.0, r.y + 38.0), 1.35, LEAF);
    shadow_text("CHAT", r.x + 58.0, r.y + 48.0, 32.0, LEAF);
    key(at.fold, Mark::Fold, "MINIMIZE", false);
    key(at.close, Mark::Cross, "CLOSE", false);
    filigree(vec2(mid, r.y + 74.0), r.w / 2.0 - 26.0);
    for (i, l) in said.iter().enumerate() {
        let y = r.y + 104.0 + 23.0 * i as f32;
        let who = format!("{}:", l.who);
        shadow_text(&who, r.x + 24.0, y, 19.0, l.hue);
        let x = r.x + 32.0 + text_width(&who, 19.0);
        let size = crate::world_map::fitting(l.text, 19.0, r.x + r.w - 24.0 - x);
        shadow_text(l.text, x, y, size, PALE);
    }
    if said.is_empty() {
        centered_text("Nothing has been said yet", mid, r.y + 144.0, 24.0, PALE);
    }
    for s in [-1.0, 1.0] {
        fading(vec2(mid, r.y + 205.0), vec2(mid + s * (r.w / 2.0 - 22.0), r.y + 205.0), 1.0, alpha(EDGE, 0.55));
    }
    centered_text("Everybody here sees these. What you write yourself goes to friends only.", mid, r.y + 223.0, 17.0, alpha(PALE, 0.86));
    for (i, text) in phrases.iter().enumerate() {
        key(at.phrases[i], PHRASED[i], text, false);
    }
    key(at.write, Mark::Quill, "WRITE", true);
    key(at.status, Mark::Badge, status, false);
}

/// The strip it folds into, `r` large: the last few words, and small buttons to write, to open it again and to close it.
pub fn strip(r: Rect, buttons: &[(Rect, Mark)], said: &[Line], heard: Option<&str>) {
    shade(r, alpha(HIGH, 0.80), alpha(LOW, 0.84));
    edge(r, 1.5, EDGE);
    mark(Mark::Bubble, vec2(r.x + 17.0, r.y + 16.0), 0.85, LEAF);
    let title = heard.map_or("CHAT".to_owned(), |h| format!("{h} is speaking"));
    let size = crate::world_map::fitting(&title, 17.0, 150.0);
    shadow_text(&title, r.x + 32.0, r.y + 22.0, size, LEAF);
    for (b, m) in buttons {
        mark(*m, b.center(), 0.9, LEAF);
    }
    fading(vec2(r.x + 6.0, r.y + 31.0), vec2(r.x + r.w - 6.0, r.y + 31.0), 1.0, EDGE);
    for (i, l) in said.iter().enumerate() {
        let y = r.y + 50.0 + 21.0 * i as f32;
        let who = format!("{}:", l.who);
        shadow_text(&who, r.x + 10.0, y, 17.0, l.hue);
        let x = r.x + 17.0 + text_width(&who, 17.0);
        let most = r.x + r.w - 10.0 - x;
        // What does not fit is cut, not squeezed until nobody can read it.
        let mut text = l.text.to_owned();
        while text_width(&text, 17.0) > most && text.chars().count() > 4 {
            text = text.chars().take(text.chars().count().saturating_sub(5)).chain("...".chars()).collect();
        }
        shadow_text(&text, x, y, 17.0, PALE);
    }
    if said.is_empty() {
        shadow_text("Nothing has been said yet", r.x + 10.0, r.y + 50.0, 16.0, alpha(PALE, 0.7));
    }
}
