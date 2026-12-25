//! Cut scenes: the game's paintings, slowly looked over, with a line or two of the tale under each.
//! A tap goes on to the next picture; the button in the corner leaves them all.

use macroquad::prelude::*;

use crate::art::{centered_text, picture, text_width};
use crate::player::{class_def, Class};
use crate::sites::{called, Site};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    /// A new hero walks in.
    Opening(Class),
    /// The first time down to a painted level.
    Gate(Site),
    /// The first time before the Crimson Warden.
    Throne,
    /// The door is shut.
    Ending,
    /// Maera Vane greets the hero, by their name, at Pilgrim's Gate.
    Pilgrim(&'static str),
}

impl Cut {
    /// Its place among the ones a hero has seen; each plays once. The opening belongs to a hero who
    /// has not been saved yet, so it needs none.
    pub fn bit(self) -> u32 {
        match self {
            Cut::Opening(_) => 0,
            // Two others were given the seventh and the eighth place before there were more levels.
            Cut::Gate(site) if site.slot() < 6 => 1 << site.slot(),
            Cut::Gate(site) => 1 << (site.slot() + 2),
            Cut::Throne => 1 << 6,
            Cut::Ending => 1 << 7,
            // Clear of the levels' places.
            Cut::Pilgrim(_) => 1 << 30,
        }
    }

    pub fn shots(self) -> Vec<Shot> {
        match self {
            // The lines of these scenes are CUTSCENES.md's, word for word.
            Cut::Opening(class) => vec![
                Shot::new(Art::Keyframe(Key::Ferryman), "FERRYMAN: No. Not you. The Rift already paid your toll."),
                Shot::new(Art::Keyframe(Key::Ferryman), "PILGRIM GHOST: Eight nails, pilgrim. Pull them out... or become the hammer."),
                Shot::new(Art::Place(Site::Throne), "The winter the Rift opened, the lamps were all the town had left. So they named it Lastlight."),
                Shot::new(Art::Company, "For twenty years the Crimson Warden held the door alone. Last winter he broke its seals, and walked out wearing red."),
                Shot::new(Art::Place(Site::Ruins), format!("Tonight a {} comes up the road. Find Captain Maren in the square.", class_def(class).name)),
            ],
            Cut::Gate(Site::Coast) => vec![Shot::new(Art::Keyframe(Key::DrownedGod), "Vesskar, the Drowned God.")],
            Cut::Gate(Site::Glass) => vec![
                Shot::new(Art::Keyframe(Key::Offer), "MALACHOR: They never meant to seal Hell, pilgrim. They meant to leash it."),
                Shot::new(Art::Keyframe(Key::Offer), "MALACHOR: I am simply the dog that learned the chain. Sit with me, or pull the nails and see what you become."),
            ],
            Cut::Gate(Site::Sky) => vec![Shot::new(Art::Keyframe(Key::SkyAnchor), "AZH'GORATH: They buried the others. I grew wings.")],
            Cut::Gate(site) => vec![
                Shot::new(Art::Place(site), format!("{}.", site.title())),
                Shot::new(Art::Place(site), format!("{} waits below.", spoken(site.warden()))),
            ],
            Cut::Throne => vec![
                Shot::new(Art::Keyframe(Key::EightNails), "MALACHOR: Eight nails. One hammer. Choose, pilgrim."),
                Shot::new(Art::Place(Site::Throne), "Past the sealed gate, the last seal's place. Someone has been sitting here a long while."),
                Shot::new(Art::Place(Site::Throne), "His name was Aldric. He was the Warden. Something else is learning to use it."),
            ],
            Cut::Pilgrim(name) => vec![
                Shot::new(Art::Keyframe(Key::Pilgrim), format!("MAERA VANE: {name}. The bell rang your name before you reached my gate. Eight nails hold the Rift shut. Tonight, they are listening.")),
                Shot::new(Art::Keyframe(Key::Pilgrim), "The bell tolls. The chains drop. The doors of Pilgrim's Gate open."),
            ],
            Cut::Ending => vec![
                Shot::new(Art::Place(Site::Throne), "The Crimson Warden falls, and the door swings to behind him."),
                Shot::new(Art::Company, "Shut, not gone. The deep gate still goes down as far as anyone dares."),
                Shot::new(Art::Company, "Lastlight will keep its lamps burning."),
            ],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Place(Site),
    /// The painting of all the heroes together.
    Company,
    /// A painted moment of its own, shown whole.
    Keyframe(Key),
}

/// The keyframes that have a place in the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Ferryman,
    DrownedGod,
    Offer,
    SkyAnchor,
    EightNails,
    Pilgrim,
}

impl Art {
    /// The share of the painting that is shown: left, top, width and height.
    fn part(self) -> Rect {
        let (x, y, side) = match self {
            Art::Keyframe(_) => (0.0, 0.0, 1.0),
            Art::Company => (0.0, 0.0, 1.0),
            Art::Place(Site::Cathedral) => (0.27, 0.14, 0.46),
            Art::Place(Site::Forge) => (0.27, 0.12, 0.45),
            Art::Place(Site::Temple) => (0.56, 0.24, 0.42),
            Art::Place(Site::Ruins) => (0.28, 0.12, 0.45),
            Art::Place(Site::Crater) => (0.33, 0.07, 0.46),
            Art::Place(Site::Throne) => (0.22, 0.01, 0.40),
            Art::Place(Site::Catacombs) => (0.28, 0.24, 0.46),
            Art::Place(Site::Coast) => (0.02, 0.00, 0.52),
            Art::Place(Site::Glass) => (0.10, 0.34, 0.52),
            Art::Place(Site::Sky) => (0.42, 0.00, 0.50),
            Art::Place(Site::Maw) => (0.30, 0.02, 0.45),
            Art::Place(Site::Foundry) => (0.28, 0.20, 0.45),
            Art::Place(Site::Ashfall) => (0.28, 0.20, 0.45),
            Art::Place(Site::Below) => (0.28, 0.02, 0.45),
            Art::Place(Site::Dock) => (0.30, 0.20, 0.45),
            Art::Place(Site::Observatory) => (0.34, 0.20, 0.45),
            Art::Place(Site::Ironroot) => (0.30, 0.15, 0.45),
            Art::Place(Site::Fen) => (0.30, 0.15, 0.45),
            Art::Place(Site::Gallows) => (0.30, 0.15, 0.45),
            Art::Place(Site::Candlewax) => (0.30, 0.15, 0.45),
        };
        Rect::new(x, y, side, side)
    }
}

impl Key {
    /// Where the hero stands in it: the middle and the feet as shares of the painting, and how
    /// much of its height they fill.
    fn stand(self) -> (f32, f32, f32) {
        match self {
            Key::Ferryman => (0.22, 0.99, 0.50),
            Key::DrownedGod => (0.285, 0.94, 0.34),
            Key::Offer => (0.22, 0.99, 0.50),
            Key::SkyAnchor => (0.22, 0.97, 0.48),
            Key::EightNails => (0.33, 1.0, 0.48),
            Key::Pilgrim => (0.64, 0.86, 0.34),
        }
    }
}

pub struct Shot {
    pub art: Art,
    pub words: String,
}

impl Shot {
    fn new(art: Art, words: impl Into<String>) -> Self {
        Self { art, words: words.into() }
    }
}

/// A Guardian's name as it opens a sentence.
fn spoken(name: &str) -> String {
    let name = called(name);
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// How long a picture stays if nobody taps.
const STAYS: f32 = 6.0;
/// A tap this soon after a picture appears is one that was meant for something else.
const DEAF: f32 = 0.6;

/// A cut scene under way.
pub struct Playing {
    shots: Vec<Shot>,
    at: usize,
    age: f32,
    /// The painting on the screen, the texture of it, and how large it was painted.
    picture: Option<(Art, Texture2D, f32, f32)>,
    /// The chosen class, and its figure seen from behind once it is needed.
    class: Class,
    figure: Option<Texture2D>,
}

impl Playing {
    pub fn new(cut: Cut, class: Class) -> Self {
        Self { shots: cut.shots(), at: 0, age: 0.0, picture: None, class, figure: None }
    }

    /// Lets time pass, with `next` if a tap or a key asked to go on. False once it is over.
    pub fn step(&mut self, dt: f32, next: bool) -> bool {
        self.age += dt;
        if self.age >= STAYS || next && self.age >= DEAF {
            (self.at, self.age) = (self.at + 1, 0.0);
        }
        self.at < self.shots.len()
    }

    /// Draws the picture of the moment over the whole screen.
    pub fn draw(&mut self, painting: impl Fn(Art) -> &'static [u8], behind: impl Fn(Class) -> &'static [u8]) {
        let Some(shot) = self.shots.get(self.at) else { return };
        if self.picture.as_ref().is_none_or(|(art, ..)| *art != shot.art) {
            let image = picture(painting(shot.art));
            let t = Texture2D::from_rgba8(image.width, image.height, &image.bytes);
            self.picture = Some((shot.art, t, f32::from(image.width), f32::from(image.height)));
        }
        let (sw, sh) = (screen_width(), screen_height());
        clear_background(BLACK);
        // It comes up out of the dark and draws slowly closer, drifting one way and then the other.
        let share = self.age / STAYS;
        let lit = (self.age / 0.7).min(1.0).min((STAYS - self.age) / 0.5).max(0.0);
        if let Some((_, t, wide, high)) = &self.picture {
            // Only the part of the painting that is the place itself, clear of the map's lettering.
            let part = shot.art.part();
            let size = vec2(*wide * part.w, *high * part.h);
            let k = (sw / size.x).max(sh / size.y) * (1.04 + 0.12 * share);
            let size = size * k;
            let side = if self.at.is_multiple_of(2) { 1.0 } else { -1.0 };
            let spare = (size - vec2(sw, sh)) * 0.5;
            let at = -spare + vec2(spare.x * side * (share - 0.5), spare.y * (0.5 - share) * 0.6);
            let tint = Color::new(lit, lit, lit, 1.0);
            let corner = |u: f32, v: f32| Vertex::new(at.x + size.x * u, at.y + size.y * v, 0.0, part.x + part.w * u, part.y + part.h * v, tint);
            draw_mesh(&Mesh { vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: Some(t.clone()) });
            if let Art::Keyframe(key) = shot.art {
                let class = self.class;
                let figure = self.figure.get_or_insert_with(|| {
                    let image = picture(behind(class));
                    Texture2D::from_rgba8(image.width, image.height, &image.bytes)
                });
                let (x, feet, tall) = key.stand();
                let high = size.y * tall;
                let wide = high * figure.width() / figure.height();
                // Never behind the black bar with the words, nor off the side of a narrow screen.
                let foot = at + vec2(size.x * x, size.y * feet);
                let foot = vec2(foot.x.max(wide / 2.0).min(sw - wide / 2.0), foot.y.min(sh * (1.0 - 0.23 + 0.02)));
                draw_ellipse(foot.x, foot.y - high * 0.02, wide * 0.42, high * 0.05, 0.0, Color::new(0.0, 0.0, 0.0, 0.6 * lit));
                let (left, top) = (foot.x - wide / 2.0, foot.y - high);
                let corner = |u: f32, v: f32| Vertex::new(left + wide * u, top + high * v, 0.0, u, v, tint);
                draw_mesh(&Mesh { vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: Some(figure.clone()) });
            }
        }
        // Black bars, as in a picture house, and the words in the lower one.
        let bar = sh * 0.11;
        let below = sh * 0.23;
        draw_rectangle(0.0, 0.0, sw, bar, BLACK);
        draw_rectangle(0.0, sh - below, sw, below, Color::new(0.0, 0.0, 0.0, 0.86));
        let size = (sh * 0.042).clamp(18.0, 30.0);
        let lines = wrap(&shot.words, |line| text_width(line, size) <= sw * 0.84);
        // They are written out as one watches.
        let mut left = (self.age * 55.0) as usize;
        for (i, line) in lines.iter().enumerate() {
            let shown: String = line.chars().take(left).collect();
            left = left.saturating_sub(line.chars().count());
            centered_text(&shown, sw / 2.0, sh - below + size * 1.7 + i as f32 * size * 1.35, size, Color::new(0.93, 0.83, 0.62, 1.0));
        }
        centered_text("Tap to go on", sw / 2.0, sh - 10.0, 14.0, Color::new(0.6, 0.55, 0.5, 1.0));
        let skip = skip_button(sw);
        draw_rectangle(skip.x, skip.y, skip.w, skip.h, Color::new(0.0, 0.0, 0.0, 0.7));
        draw_rectangle_lines(skip.x, skip.y, skip.w, skip.h, 2.0, Color::new(0.55, 0.38, 0.18, 1.0));
        centered_text("Skip", skip.x + skip.w / 2.0, skip.y + skip.h / 2.0 + 7.0, 22.0, WHITE);
    }
}

/// Where the button that leaves a cut scene sits.
pub fn skip_button(sw: f32) -> Rect {
    Rect::new(sw - 126.0, 12.0, 112.0, 46.0)
}

/// Breaks words into lines that each satisfy `fits`.
fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if fits(&format!("{line} {word}")) => *line = format!("{line} {word}"),
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_scene_runs_to_its_end_and_each_is_marked_apart() {
        let all: Vec<Cut> = Site::ALL.iter().map(|&s| Cut::Gate(s)).chain([Cut::Throne, Cut::Ending]).collect();
        let marks = all.iter().fold(0, |m, c| m | c.bit());
        assert_eq!(marks.count_ones() as usize, all.len());
        for cut in all {
            let mut p = Playing::new(cut, Class::Barbarian);
            let shots = p.shots.len();
            // A tap at once is ignored; one a moment later goes on.
            assert!(p.step(0.1, true) && p.at == 0);
            for _ in 1..shots {
                assert!(p.step(DEAF, true));
            }
            assert!(!p.step(DEAF, true));
        }
    }

    #[test]
    fn words_wrap_without_losing_any() {
        let lines = wrap("one two three four five", |l| l.len() <= 9);
        assert_eq!(lines, ["one two", "three", "four five"]);
    }
}
