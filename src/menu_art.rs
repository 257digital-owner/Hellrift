//! The start menu as it was painted for us: the hall, the lettering, the two carved arrows, and the frames round the
//! heroes.

use macroquad::prelude::*;

use crate::art;
use crate::chat_box::LEAF;

pub struct MenuArt {
    hall: Texture2D,
    title: Texture2D,
    arrows: [Texture2D; 2],
}

fn load(bytes: &[u8]) -> Texture2D {
    let i = art::picture(bytes);
    Texture2D::from_rgba8(i.width, i.height, &i.bytes)
}

fn picture(t: &Texture2D, r: Rect, tint: Color) {
    let mut b = art::Batch::new(art::Ink::Plain, Some(t.clone()));
    b.quad([vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)], [tint; 4], (0.0, 0.0, 1.0, 1.0), [Vec4::ZERO; 4]);
    b.flush();
}

/// A rectangle shaded from one colour at its head to another at its foot.
fn shade(r: Rect, top: Color, foot: Color) {
    art::patch(art::SOLID, [vec2(r.x, r.y), vec2(r.x + r.w, r.y), vec2(r.x + r.w, r.y + r.h), vec2(r.x, r.y + r.h)], [top, top, foot, foot], 0.0, 0.0);
}

fn edge(r: Rect, thick: f32, c: Color) {
    art::draw_rectangle(r.x, r.y, r.w, thick, c);
    art::draw_rectangle(r.x, r.y + r.h - thick, r.w, thick, c);
    art::draw_rectangle(r.x, r.y + thick, thick, r.h - 2.0 * thick, c);
    art::draw_rectangle(r.x + r.w - thick, r.y + thick, thick, r.h - 2.0 * thick, c);
}

fn gem(at: Vec2, size: f32, metal: Color, stone: Color) {
    for (s, c) in [(size, metal), (size * 0.5, stone)] {
        art::draw_triangle(at + vec2(-s, 0.0), at + vec2(0.0, -s), at + vec2(s, 0.0), c);
        art::draw_triangle(at + vec2(-s, 0.0), at + vec2(0.0, s), at + vec2(s, 0.0), c);
    }
}

impl MenuArt {
    pub fn new() -> Self {
        Self {
            hall: load(include_bytes!("../assets/menu/menu_hall.jpg")),
            title: load(include_bytes!("../assets/menu/menu_title.png")),
            arrows: [load(include_bytes!("../assets/menu/menu_left.jpg")), load(include_bytes!("../assets/menu/menu_right.jpg"))],
        }
    }

    /// The hall, filling the screen whatever its shape.
    pub fn hall(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let k = (sw / self.hall.width()).max(sh / self.hall.height());
        let (w, h) = (self.hall.width() * k, self.hall.height() * k);
        clear_background(BLACK);
        picture(&self.hall, Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h), WHITE);
    }

    pub fn title(&self, mid: f32, top: f32, tall: f32) {
        let w = tall * self.title.width() / self.title.height();
        picture(&self.title, Rect::new(mid - w / 2.0, top, w, tall), WHITE);
    }

    pub fn arrow(&self, back: bool, r: Rect, on: bool) {
        let tint = if on { WHITE } else { Color::new(0.86, 0.84, 0.82, 1.0) };
        picture(&self.arrows[usize::from(!back)], r, tint);
    }
}

/// A hero's card: dark stone lit from below in their colour, a double frame of old metal and a stone at each corner.
/// `lit` is the one pointed at, or else the one last played.
pub fn frame(r: Rect, color: Color, lit: bool) {
    let dim = |k: f32, a: f32| Color::new(color.r * k, color.g * k, color.b * k, a);
    shade(Rect::new(r.x + 4.0, r.y + 6.0, r.w, r.h), Color::new(0.0, 0.0, 0.0, 0.5), Color::new(0.0, 0.0, 0.0, 0.5));
    let dark = Color::new(0.07, 0.055, 0.05, 0.96);
    let mid = r.y + r.h * 0.55;
    shade(Rect::new(r.x, r.y, r.w, mid - r.y), dark, dim(0.30, 0.96));
    shade(Rect::new(r.x, mid, r.w, r.y + r.h - mid), dim(0.30, 0.96), dark);
    let metal = if lit { LEAF } else { Color::new(0.42, 0.35, 0.24, 1.0) };
    if lit {
        for n in 1..6 {
            let g = n as f32;
            edge(Rect::new(r.x - g * 2.0, r.y - g * 2.0, r.w + g * 4.0, r.h + g * 4.0), 2.0, Color::new(1.0, 0.72, 0.24, 0.30 / g));
        }
    }
    edge(r, 3.0, metal);
    edge(Rect::new(r.x + 6.0, r.y + 6.0, r.w - 12.0, r.h - 12.0), 1.0, Color::new(metal.r, metal.g, metal.b, 0.55));
    let stone = dim(0.9, 1.0);
    for at in [vec2(r.x + 3.0, r.y + 3.0), vec2(r.x + r.w - 3.0, r.y + 3.0), vec2(r.x + 3.0, r.y + r.h - 3.0), vec2(r.x + r.w - 3.0, r.y + r.h - 3.0)] {
        gem(at, 9.0, metal, stone);
    }
    gem(vec2(r.x + r.w / 2.0, r.y + 1.0), 11.0, metal, stone);
}

/// The ringed step a hero stands on, in their colour.
pub fn step(at: Vec2, color: Color) {
    let ring = |rx: f32, ry: f32, thick: f32, c: Color| {
        let point = |i: u32, out: f32| {
            let a = std::f32::consts::TAU * i as f32 / 36.0;
            at + vec2(a.cos() * (rx + out), a.sin() * (ry + out * ry / rx))
        };
        for i in 0..36 {
            art::draw_triangle(point(i, 0.0), point(i + 1, 0.0), point(i + 1, thick), c);
            art::draw_triangle(point(i, 0.0), point(i + 1, thick), point(i, thick), c);
        }
    };
    ring(52.0, 16.0, 3.0, Color::new(color.r, color.g, color.b, 0.85));
    ring(42.0, 12.0, 2.0, Color::new(color.r, color.g, color.b, 0.45));
}

/// The pointed plate under a hero's figures.
pub fn plate(r: Rect, fill: Color, metal: Color) {
    let (point, mid) = (10.0, r.y + r.h / 2.0);
    let draw = |grow: f32, c: Color| {
        let (l, t, rr, b) = (r.x - grow, r.y - grow, r.x + r.w + grow, r.y + r.h + grow);
        shade(Rect::new(l + point, t, rr - l - 2.0 * point, b - t), c, c);
        art::draw_triangle(vec2(l, mid), vec2(l + point, t), vec2(l + point, b), c);
        art::draw_triangle(vec2(rr, mid), vec2(rr - point, t), vec2(rr - point, b), c);
    };
    draw(2.0, metal);
    draw(0.0, fill);
}
