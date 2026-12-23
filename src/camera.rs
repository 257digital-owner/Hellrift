//! The third-person camera. It hangs behind and above the hero (the bottom of the screen is near,
//! the top is far), keeps the hero a little low so the way ahead is in view, leans towards where
//! they run or strike, and draws back when a crowd or a Guardian is upon them.
use crate::dungeon::SQUASH;
use crate::game::Game;
use macroquad::prelude::*;

/// How far below the middle of the screen the hero stands, as a share of its height.
const LOW: f32 = 0.12;

/// What the camera remembers from frame to frame.
pub struct Eye {
    /// How far the view has swung ahead of the hero, in world units.
    lead: Vec2,
    /// Drawn in (above 1) or back (below 1) from the usual distance.
    pub zoom: f32,
}

impl Default for Eye {
    fn default() -> Self {
        Self { lead: Vec2::ZERO, zoom: 1.0 }
    }
}

impl Eye {
    /// How much larger than the world the play picture is shown.
    pub fn closeness(&self) -> f32 {
        crate::mirror::closeness() * self.zoom
    }
    /// Where the middle of the view rests for a hero standing at `p`.
    fn rest(&self, p: Vec2) -> Vec2 {
        p - vec2(0.0, LOW * crate::mirror::tall() / (SQUASH * self.closeness()))
    }
}

/// Moves `from` towards `to`, closing most of the way in about `1 / rate` seconds at any frame rate.
fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-dt * rate).exp()
}

impl Game {
    /// Jumps straight to the hero, for a new floor or a journey.
    pub fn cut_camera(&mut self) {
        self.eye = Eye::default();
        self.cam = self.eye.rest(self.player.pos);
    }

    pub fn follow_camera(&mut self, dt: f32) {
        let p = &self.player;
        // Ahead of a running hero; towards the blow while one is being struck.
        let mut lead = p.vel.clamp_length_max(280.0) * 0.30;
        if p.swing > 0.0 || p.attack_cd > 0.0 {
            lead += p.facing * 42.0;
        }
        // Up the screen is foreshortened, so it takes more of the world to look as far.
        lead.y *= 1.15;
        // Coming up to the tavern, the view rises to take in the house.
        if let Some(door) = self.map.doorway(false).filter(|_| !self.inside) {
            let near = (1.0 - (door.distance(p.pos) - 120.0) / 320.0).clamp(0.0, 1.0);
            if p.pos.y > door.y - 40.0 {
                lead.y -= 85.0 * near;
            }
        }

        // Beside the edge of the world, the view shifts towards the room, not the dark outside it.
        let reach = crate::mirror::tall() / self.eye.closeness();
        let open = |way: Vec2| [0.25, 0.45, 0.65].into_iter().filter(|k| self.map.wall(p.pos + way * *k * reach) > 0.0).count() as f32 / 3.0;
        lead.x += (open(vec2(1.0, 0.0)) - open(vec2(-1.0, 0.0))) * 0.16 * reach;
        lead.y -= (1.0 - open(vec2(0.0, 0.8))) * 0.05 * reach;
        // However fast they go, the hero stays well inside the picture.
        lead.x = lead.x.clamp(-0.26 * reach, 0.26 * reach);
        lead.y = lead.y.clamp(-0.13 * reach / SQUASH, 0.20 * reach / SQUASH);

        let (mut close, mut guardian) = (0usize, false);
        for e in self.enemies.iter().filter(|e| e.awake) {
            let far = e.pos.distance(p.pos);
            close += usize::from(far < 320.0);
            guardian |= e.boss && far < 620.0;
        }
        let zoom = if guardian {
            0.98
        } else {
            // Close in on a quiet walk, back as the crowd thickens.
            1.34 - 0.24 * (close as f32 / 9.0).min(1.0)
        };

        let held = self.eye.rest(p.pos) + self.eye.lead;
        let lag = self.cam - held;
        // The swing ahead changes gently; the hero is followed closely, so they never drift.
        self.eye.lead += (lead - self.eye.lead) * ease(3.2, dt);
        self.eye.zoom += (zoom - self.eye.zoom) * ease(if zoom < self.eye.zoom { 2.4 } else { 1.1 }, dt);
        self.cam = self.eye.rest(p.pos) + self.eye.lead + lag * (1.0 - ease(9.0, dt));
    }
}
