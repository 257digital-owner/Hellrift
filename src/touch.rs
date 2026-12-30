//! Touch controls for phones: a thumb stick on the left, round buttons on the right.
//! The layout is worked out here so the game and the HUD agree on where things are.

use macroquad::prelude::*;

pub const ATTACK: usize = 0;
pub const ULT: usize = 5;
pub const POTION: usize = 6;
pub const PAUSE: usize = 7;
/// The small map: a tap opens the large one.
pub const MAP: usize = 8;
pub const BAG: usize = 9;
pub const DODGE: usize = 10;
/// Attack, the four skills, Ultimate, potion, pause, map, bag, dodge.
pub const GUARD: usize = 11;
pub const HOME: usize = 12;
/// The Fatal Blow, when it is charged.
pub const FATAL: usize = 13;
/// Changes between the close camera and the wide one.
pub const CAMERA: usize = 14;
/// The blessings carried.
pub const BLESS: usize = 15;
/// Locks on to an enemy.
pub const LOCK: usize = 16;
pub const BUTTONS: usize = 17;

/// How far a thumb travels for full speed.
pub const STICK_REACH: f32 = 70.0;

/// Centre and radius of a button on a screen of this size, as large as has been chosen, and for the hand that was.
pub fn button(which: usize, sw: f32, sh: f32) -> (Vec2, f32) {
    let (at, r) = laid(which, sw, sh);
    // Those along the top belong to the screen and not to a thumb.
    if matches!(which, PAUSE | BAG | MAP | HOME | CAMERA) {
        return (at, r);
    }
    let (k, left) = crate::controls::hand();
    // Never up into the small map.
    let k = if k > 1.0 { k.min((sh - 178.0) / 384.0).max(1.0) } else { k };
    let at = vec2(sw, sh) - (vec2(sw, sh) - at) * k;
    (if left { vec2(sw - at.x, at.y) } else { at }, r * k)
}

/// Where the thumb of the walking hand rests.
pub fn rest(sw: f32, sh: f32) -> Vec2 {
    vec2(if crate::controls::hand().1 { sw - 140.0 } else { 140.0 }, sh - 130.0)
}
fn walks(at: Vec2, sw: f32) -> bool {
    if crate::controls::hand().1 { at.x > sw * 0.55 } else { at.x < sw * 0.45 }
}

fn laid(which: usize, sw: f32, sh: f32) -> (Vec2, f32) {
    let attack = vec2(sw - 112.0, sh - 112.0);
    // The four skills sit on an arc around the attack button, left to top.
    let on_arc = |degrees: f32| {
        let a = degrees.to_radians();
        attack + vec2(a.cos(), a.sin()) * 168.0
    };
    match which {
        ATTACK => (attack, 64.0),
        1 => (on_arc(180.0), 40.0),
        2 => (on_arc(210.0), 40.0),
        3 => (on_arc(240.0), 40.0),
        4 => (on_arc(270.0), 40.0),
        ULT => (vec2(sw - 374.0, sh - 62.0), 44.0),
        POTION => (vec2(sw - 374.0, sh - 170.0), 34.0),
        PAUSE => (vec2(sw - 240.0, 36.0), 24.0),
        BAG => (vec2(sw - 240.0, 96.0), 24.0),
        // Round on the outside of the small map, so a tap anywhere on it counts.
        MAP => (vec2(sw - 109.0, 80.0), 80.0),
        GUARD => (vec2(sw - 182.0, sh - 348.0), 36.0),
        LOCK => (vec2(sw - 60.0, sh - 352.0), 31.0),
        FATAL => (vec2(sw - 488.0, sh - 76.0), 50.0),
        BLESS => (vec2(sw - 488.0, sh - 196.0), 38.0),
        HOME => (vec2(sw - 240.0, 156.0), 24.0),
        CAMERA => (vec2(sw - 300.0, 36.0), 24.0),
        // Just outside the arc of skills, a short slide from the attack button.
        _ => (vec2(sw - 298.0, sh - 300.0), 40.0),
    }
}

/// The two buttons on the death screen: a new run, or back to class select.
pub fn death_button(which: usize, sw: f32, sh: f32) -> Rect {
    let x = if which == 0 { sw / 2.0 - 232.0 } else { sw / 2.0 + 12.0 };
    Rect::new(x, sh / 2.0 + 40.0, 220.0, 52.0)
}

/// What the thumbs are doing this frame.
#[derive(Clone, Copy, Default)]
pub struct Thumbs {
    /// Set by the first touch and kept: from then on the screen shows buttons.
    pub active: bool,
    /// It is a controller that is being played with, whose buttons are written beside these.
    pub pad: bool,
    /// Where the stick thumb came down, while it is down.
    pub origin: Option<Vec2>,
    /// Stick direction and strength, length 0 to 1.
    pub stick: Vec2,
    /// The attack button is being held.
    pub attack: bool,
    /// The block button is being held.
    pub guard: bool,
    /// Buttons that went down this frame.
    pub pressed: [bool; BUTTONS],
    /// A skill being aimed by dragging from its button: which, and how far from -1 to 1 each way.
    pub aim: Option<(usize, Vec2)>,
    /// A skill let go this frame, with the aim if there was one.
    pub loosed: Option<(usize, Option<Vec2>)>,
    /// A finger that came down this frame, wherever it was.
    pub tap: Option<Vec2>,
}

impl Thumbs {
    /// Lets go of everything that only happens on the frame it was pressed.
    pub fn once(&mut self) {
        (self.pressed, self.loosed, self.tap) = ([false; BUTTONS], None, None);
    }
}

/// One finger on the screen, in the game's own units.
#[derive(Clone, Copy)]
pub struct Finger {
    pub id: u64,
    pub at: Vec2,
    pub phase: TouchPhase,
}

/// Follows fingers from one frame to the next.
#[derive(Default)]
pub struct Tracker {
    known: Vec<u64>,
    stick: Option<(u64, Vec2)>,
    /// The finger on an aimed skill: its id, the skill, where it came down, and whether it has moved off.
    drag: Option<(u64, usize, Vec2, bool)>,
    active: bool,
}

/// How far a finger has to slide before a tap becomes an aim, and how far for full range.
const SLIDE: f32 = 20.0;
const FULL: f32 = 95.0;

impl Tracker {
    /// `aimed` says which skills are worth aiming; the others go off as soon as they are touched.
    pub fn read(&mut self, aimed: [bool; 4]) -> Thumbs {
        // Touch positions arrive in device pixels, unlike the mouse.
        let dpi = screen_dpi_scale();
        let fingers: Vec<Finger> = touches().iter().map(|t| Finger { id: t.id, at: t.position / dpi, phase: t.phase }).collect();
        self.follow(aimed, screen_width(), screen_height(), &fingers)
    }

    /// As `read`, for these fingers on a screen of this size.
    pub fn follow(&mut self, aimed: [bool; 4], sw: f32, sh: f32, touches: &[Finger]) -> Thumbs {
        let mut now = Thumbs::default();
        let mut still_down = Vec::with_capacity(touches.len());
        let mut stick_seen = false;

        for t in touches {
            self.active = true;
            let at = t.at;
            let lifted = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
            // A tap can start and end inside one frame, so "new" means not seen before.
            let new = !self.known.contains(&t.id);
            if !lifted {
                still_down.push(t.id);
                let (centre, r) = button(GUARD, sw, sh);
                now.guard |= at.distance(centre) <= r + 14.0 && self.stick.is_none_or(|s| s.0 != t.id);
            }
            if new {
                now.tap = Some(at);
                let mut on_button = false;
                for which in 0..BUTTONS {
                    let (centre, r) = button(which, sw, sh);
                    if at.distance(centre) <= r + 8.0 {
                        on_button = true;
                        if (1..=4).contains(&which) && aimed[which - 1] {
                            if lifted {
                                now.loosed = Some((which - 1, None));
                            } else {
                                self.drag = Some((t.id, which - 1, at, false));
                            }
                        } else {
                            now.pressed[which] = true;
                        }
                        break;
                    }
                }
                if !on_button && !lifted && self.stick.is_none() && walks(at, sw) && at.y > 160.0 {
                    self.stick = Some((t.id, at));
                }
            }
            if let Some((id, slot, from, moved)) = self.drag.filter(|d| d.0 == t.id) {
                let pull = at - from;
                let moved = moved || pull.length() > SLIDE;
                self.drag = Some((id, slot, from, moved));
                // Sliding back to where it began calls the skill off.
                let aim = (moved && pull.length() > SLIDE * 0.8).then(|| (pull / FULL).clamp_length_max(1.0));
                if !lifted {
                    now.aim = aim.map(|a| (slot, a));
                } else {
                    self.drag = None;
                    if t.phase == TouchPhase::Ended && (!moved || aim.is_some()) {
                        now.loosed = Some((slot, aim));
                    }
                }
                continue;
            }
            match self.stick {
                Some((id, origin)) if id == t.id => {
                    if !lifted {
                        stick_seen = true;
                        let pull = (at - origin) / STICK_REACH;
                        let strength = pull.length().min(1.0);
                        now.stick = if strength < 0.15 { Vec2::ZERO } else { pull.normalize() * strength };
                        now.origin = Some(origin);
                    }
                }
                _ => {
                    // Sliding a finger onto the attack button counts too.
                    let (centre, r) = button(ATTACK, sw, sh);
                    now.attack |= !lifted && at.distance(centre) <= r * 1.25;
                }
            }
        }
        if !stick_seen {
            self.stick = None;
        }
        if self.drag.is_some_and(|d| !touches.iter().any(|t| t.id == d.0)) {
            self.drag = None;
        }
        // A quick tap on attack still swings once.
        now.attack |= now.pressed[ATTACK];
        self.known = still_down;
        now.active = self.active;
        now
    }
}
