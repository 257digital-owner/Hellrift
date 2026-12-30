//! The two cameras. The close one follows behind and above the hero (the bottom of the screen is
//! near, the top is far), holds them left of centre and a little low so the way ahead is in view,
//! leans towards where they run or strike, and draws back when a crowd or a Guardian is upon
//! them. The wide one takes a fixed shot of each room (`shots.rs`). Neither one turns.
use crate::dungeon::SQUASH;
use crate::game::Game;
use macroquad::prelude::*;

/// Every number worth tuning about the cameras.
pub struct CameraConfig {
    /// Close camera: how far left of the middle the hero stands, as a share of the screen's width.
    pub left: f32,
    /// Close camera: how far below the middle, as a share of the screen's height.
    pub low: f32,
    /// Close camera: how much further in it stands than the old follow camera did.
    pub draw_in: f32,
    /// Seconds to blend from one camera to the other.
    pub blend: f32,
    /// How quickly the wide camera settles into a new shot.
    pub settle: f32,
    /// The furthest back a shot may stand. Below 1.0 the picture would not fill the screen.
    pub widest: f32,
    /// The closest a room's own shot may stand.
    pub nearest_shot: f32,
    /// Room left around a room when fitting it to the screen, in world units.
    pub room_margin: f32,
    /// How much of the hero's walk a shot turns after.
    pub pan_share: f32,
    /// Every room's shot may turn at least this far.
    pub least_pan: Vec2,
    /// How far past a zone's edge the hero goes before the shot is given up.
    pub zone_slack: f32,
    /// Outside every zone: where the middle of the picture sits from the hero, always the same way.
    pub open_shot: Vec2,
    /// The hero never gets further from the middle of a shot than this, as shares of half the
    /// screen: to the left, to the right (where the buttons are), up and down.
    pub keep: [f32; 4],
}

pub const CAMERA: CameraConfig = CameraConfig {
    left: 0.12,
    low: 0.12,
    draw_in: 0.97,
    blend: 0.75,
    settle: 3.5,
    widest: 1.02,
    nearest_shot: 1.30,
    room_margin: 160.0,
    pan_share: 0.35,
    least_pan: Vec2::new(90.0, 60.0),
    zone_slack: 40.0,
    open_shot: Vec2::new(0.0, -50.0),
    keep: [0.55, 0.38, 0.45, 0.52],
};

/// What the camera remembers from frame to frame.
pub struct Eye {
    /// How far the close view has swung ahead of the hero, in world units.
    lead: Vec2,
    /// Drawn in (above 1) or back (below 1) from the usual distance, as shown.
    pub zoom: f32,
    /// The wide, fixed camera is the one wanted.
    pub wide: bool,
    /// How far the picture has gone over to the wide camera, 0 to 1.
    mix: f32,
    /// Where the close camera looks, and how far in it is.
    follow: (Vec2, f32),
    /// Where the wide camera looks, and how far in it is.
    shot: (Vec2, f32),
    /// The zone the wide camera is using.
    zone: Option<usize>,
}

impl Default for Eye {
    fn default() -> Self {
        Self { lead: Vec2::ZERO, zoom: 1.0, wide: false, mix: 0.0, follow: (Vec2::ZERO, 1.0), shot: (Vec2::ZERO, 1.0), zone: None }
    }
}

impl Eye {
    /// How much larger than the world the play picture is shown.
    pub fn closeness(&self) -> f32 {
        crate::mirror::closeness() * self.zoom
    }
    /// The scale the world is shown at, once the camera is further back than the picture is wide.
    pub fn scale(&self) -> f32 {
        self.closeness().min(1.0)
    }
    /// Takes up a camera at once, without blending: for a hero just loaded.
    pub fn set_wide(&mut self, wide: bool) {
        self.wide = wide;
        self.mix = if wide { 1.0 } else { 0.0 };
    }
}

/// How closely the fight in a closed circle is shown: below 1, the world is drawn smaller than life.
const BATTLE: f32 = 0.72;
/// The same for the giants of the painted maps, who are taken in from head to foot.
const GIANT: f32 = 0.58;
/// And for those larger still, Malachor above all: how tall one must be, and how closely it is shown.
const TITAN: (f32, f32) = (85.0, 0.47);

/// The screen's size. The tests have no window to ask, so they play on a phone's.
fn screen() -> Vec2 {
    vec2(crate::mirror::wide(), crate::mirror::tall())
}

/// Where the close camera rests for a hero standing at `p`.
fn rest(p: Vec2, zoom: f32) -> Vec2 {
    let near = crate::mirror::closeness() * zoom;
    p + vec2(CAMERA.left * screen().x / near, -CAMERA.low * screen().y / (SQUASH * near))
}

/// Holds the middle of a shot near enough to the hero that they are never out of the picture.
fn hold(at: Vec2, hero: Vec2, closeness: f32) -> Vec2 {
    let half = screen() / (2.0 * closeness) / vec2(1.0, SQUASH);
    let [left, right, up, down] = CAMERA.keep;
    vec2(at.x.clamp(hero.x - right * half.x, hero.x + left * half.x), at.y.clamp(hero.y - down * half.y, hero.y + up * half.y))
}

/// Moves `from` towards `to`, closing most of the way in about `1 / rate` seconds at any frame rate.
fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-dt * rate).exp()
}

impl Game {
    /// Jumps straight to the hero, for a new floor or a journey.
    pub fn cut_camera(&mut self) {
        let wide = self.eye.wide;
        self.eye = Eye::default();
        self.eye.set_wide(wide);
        self.eye.follow = (rest(self.player.pos, 1.0), 1.0);
        self.eye.shot = self.shot_wanted();
        self.eye.shot.0 = hold(self.eye.shot.0, self.player.pos, self.eye.shot.1 * crate::mirror::closeness());
        self.blend_cameras();
    }

    /// Changes over to the other camera.
    pub fn toggle_camera(&mut self) {
        self.eye.wide = !self.eye.wide;
        self.camera_chosen = true;
        self.called = (if self.eye.wide { "WIDE CAMERA" } else { "CLOSE CAMERA" }, 1.4);
    }

    /// Whether a Guardian too tall for the usual view is awake.
    fn titan(&self) -> bool {
        self.enemies.iter().any(|e| e.boss && e.radius > TITAN.0)
    }

    fn battle(&self) -> f32 {
        if self.titan() {
            return TITAN.1;
        }
        if self.map.land.is_some() && self.enemies.iter().any(|e| e.boss) { GIANT } else { BATTLE }
    }

    /// Where the wide camera would look and how far in, and notes which zone that is.
    fn shot_wanted(&mut self) -> (Vec2, f32) {
        let p = self.player.pos;
        let zones = crate::shots::zones(&self.map, screen());
        self.eye.zone = crate::shots::choose(&zones, p, self.eye.zone);
        let (at, closeness) = match self.eye.zone {
            Some(i) => (zones[i].aim(p), zones[i].closeness),
            None => (p + CAMERA.open_shot, CAMERA.widest),
        };
        // A Guardian's fight is taken in from as far back by either camera.
        let closeness = if self.sealed { self.battle() } else { closeness };
        // Up, to where its face is.
        let at = if self.sealed && self.titan() { at - vec2(0.0, 330.0) } else { at };
        (at, closeness / crate::mirror::closeness())
    }

    /// Both cameras are worked out every frame; what is shown lies between them.
    fn blend_cameras(&mut self) {
        let k = self.eye.mix * self.eye.mix * (3.0 - 2.0 * self.eye.mix);
        self.cam = self.eye.follow.0.lerp(self.eye.shot.0, k);
        self.eye.zoom = self.eye.follow.1 + (self.eye.shot.1 - self.eye.follow.1) * k;
    }

    pub fn follow_camera(&mut self, dt: f32) {
        self.follow_close(dt);

        let (at, zoom) = self.shot_wanted();
        let glide = ease(CAMERA.settle, dt);
        let zoom = self.eye.shot.1 + (zoom - self.eye.shot.1) * glide;
        let at = self.eye.shot.0.lerp(at, glide);
        self.eye.shot = (hold(at, self.player.pos, zoom * crate::mirror::closeness()), zoom);

        let step = dt / CAMERA.blend;
        self.eye.mix = (self.eye.mix + if self.eye.wide { step } else { -step }).clamp(0.0, 1.0);
        self.blend_cameras();
    }

    fn follow_close(&mut self, dt: f32) {
        let p = &self.player;
        // Ahead of a running hero; towards the blow while one is being struck.
        let mut lead = p.vel.clamp_length_max(280.0) * 0.30;
        if p.swing > 0.0 || p.attack_cd > 0.0 {
            lead += p.facing * 42.0;
        }
        // A little towards whoever is locked on to.
        if let Some(at) = self.locked_at() {
            lead += (at - p.pos).clamp_length_max(360.0) * 0.14;
        }
        // Up the screen is foreshortened, so it takes more of the world to look as far.
        lead.y *= 1.15;

        // Beside the edge of the world, the view shifts towards the room, not the dark outside it.
        let near = crate::mirror::closeness() * self.eye.follow.1;
        let reach = screen().y / near;
        let open = |way: Vec2| [0.25, 0.45, 0.65].into_iter().filter(|k| self.map.wall(p.pos + way * *k * reach) > 0.0).count() as f32 / 3.0;
        lead.x += (open(vec2(1.0, 0.0)) - open(vec2(-1.0, 0.0))) * 0.16 * reach;
        lead.y -= (1.0 - open(vec2(0.0, 0.8))) * 0.05 * reach;
        // However fast they go, the hero stays well inside the picture and left of its middle.
        let across = 0.08 * screen().x / near;
        lead.x = lead.x.clamp(-across, across);
        lead.y = lead.y.clamp(-0.13 * reach / SQUASH, 0.20 * reach / SQUASH);

        // In a closed circle it is the two of them, hero and Guardian, that the picture is about, with
        // room above for how tall it stands.
        if let Some(e) = self.enemies.iter().find(|e| e.boss && self.sealed) {
            let above = if self.titan() { 0.21 } else if self.map.land.is_some() { 0.15 } else { 0.07 };
            let off = (e.pos - p.pos) * 0.36 - vec2(0.0, above * reach / SQUASH);
            let (across, up, down) = (0.15 * screen().x / near, (if self.titan() { 0.19 } else { above + 0.13 }) * reach / SQUASH, 0.16 * reach / SQUASH);
            lead = vec2(off.x.clamp(-across, across), off.y.clamp(-up, down));
        }

        // Near a colossus the view rises and draws back to take it in.
        let awe = self.map.colossus.filter(|_| !self.sealed).map_or(0.0, |c| (1.0 - (c.distance(p.pos) - 280.0) / 300.0).clamp(0.0, 1.0));
        lead.y -= 0.17 * reach / SQUASH * awe;

        let (mut close, mut guardian) = (0usize, false);
        for e in self.enemies.iter().filter(|e| e.awake) {
            let far = e.pos.distance(p.pos);
            close += usize::from(far < 320.0);
            // The great beasts of the painted levels need the room as well.
            guardian |= (e.boss || e.radius >= 40.0) && far < 620.0;
        }
        let zoom = CAMERA.draw_in
            * if guardian {
                // Room for the whole of it, and for what it throws.
                0.66
            } else {
                // Close in on a quiet walk, back as the crowd thickens.
                1.34 - 0.24 * (close as f32 / 9.0).min(1.0)
            };

        // The closed circle is taken in from further back.
        let zoom = if self.sealed { self.battle() / crate::mirror::closeness() } else { zoom * (1.0 - 0.45 * awe) };
        let held = rest(p.pos, self.eye.follow.1) + self.eye.lead;
        let lag = self.eye.follow.0 - held;
        // The swing ahead changes gently; the hero is followed closely, so they never drift.
        self.eye.lead += (lead - self.eye.lead) * ease(3.2, dt);
        self.eye.follow.1 += (zoom - self.eye.follow.1) * ease(if zoom < self.eye.follow.1 { 2.4 } else { 1.1 }, dt);
        self.eye.follow.0 = rest(p.pos, self.eye.follow.1) + self.eye.lead + lag * (1.0 - ease(9.0, dt));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    const FRAME: f32 = 1.0 / 60.0;

    fn run(g: &mut Game, seconds: f32) {
        for _ in 0..(seconds / FRAME).round() as usize {
            g.follow_camera(FRAME);
        }
    }

    /// Where the hero's feet come on the screen, as shares of its size.
    fn shown(g: &Game) -> Vec2 {
        let d = g.player.pos - g.cam;
        vec2(d.x, d.y * SQUASH) * g.eye.closeness() / screen() + vec2(0.5, 0.5)
    }

    #[test]
    fn the_hero_never_leaves_the_picture_under_malachor() {
        use crate::map::lands::FORTRESS;
        for wide in [false, true] {
            let mut g = Game::new(Class::Barbarian);
            g.enter_reach(None);
            g.enter_rift(crate::story::Door::Region(FORTRESS));
            (g.enemies, g.quest.toll) = (Vec::new(), g.quest.whole());
            g.raise_warden();
            g.sealed = true;
            g.eye.set_wide(wide);
            for k in 0..8 {
                let a = k as f32 * 0.8;
                g.player.pos = g.map.arena + vec2(a.cos(), a.sin()) * 330.0;
                run(&mut g, 3.0);
                let at = shown(&g);
                assert!((0.05..0.95).contains(&at.x) && (0.10..0.95).contains(&at.y), "wide {wide}, {k}: {at:?}");
            }
        }
    }

    #[test]
    fn the_close_camera_holds_the_hero_left_of_centre() {
        let mut g = Game::new(Class::Barbarian);
        g.enemies.clear();
        run(&mut g, 3.0);
        let at = shown(&g);
        assert!(at.x > 0.25 && at.x < 0.48 && at.y > 0.5 && at.y < 0.75, "{at:?}");
    }

    #[test]
    fn a_change_of_camera_blends_without_a_jump_and_goes_back() {
        let mut g = Game::new(Class::Barbarian);
        g.enemies.clear();
        // Long enough to have come fully to rest.
        run(&mut g, 12.0);
        let close = (g.cam, g.eye.zoom);
        for _ in 0..2 {
            let was_wide = g.eye.wide;
            g.toggle_camera();
            assert_ne!(g.eye.wide, was_wide);
            let span = 60;
            for frame in 0..span {
                let (cam, zoom) = (g.cam, g.eye.zoom);
                g.follow_camera(FRAME);
                assert!(g.cam.distance(cam) < 30.0 && (g.eye.zoom - zoom).abs() < 0.03, "a jump at frame {frame}: {cam:?} {zoom} to {:?} {}", g.cam, g.eye.zoom);
                let done = if g.eye.wide { g.eye.mix >= 1.0 } else { g.eye.mix <= 0.0 };
                // 0.75 s is 45 frames, give or take the last bit of a float.
                assert!(if done { frame >= 43 } else { frame < 46 }, "done={done} at frame {frame}");
            }
        }
        run(&mut g, 3.0);
        assert!(g.cam.distance(close.0) < 1.0 && (g.eye.zoom - close.1).abs() < 0.001);
    }

    #[test]
    fn the_wide_camera_does_not_turn_with_the_hero() {
        let mut g = Game::new(Class::Barbarian);
        g.enemies.clear();
        g.eye.set_wide(true);
        g.cut_camera();
        let mut seen = Vec::new();
        for way in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
            (g.player.facing, g.player.vel) = (way, way * 250.0);
            run(&mut g, 1.0);
            seen.push(g.cam);
        }
        assert!(seen.iter().all(|c| c.distance(seen[0]) < 0.5), "{seen:?}");
    }

    #[test]
    fn the_hero_is_in_the_wide_shot_wherever_they_stand() {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        g.enemies.clear();
        g.eye.set_wide(true);
        let size = g.map.extent();
        let mut stood = 0;
        let mut x = 0.0;
        while x < size.x {
            let mut y = 0.0;
            while y < size.y {
                if g.map.free(vec2(x, y)) > 20.0 {
                    g.player.pos = vec2(x, y);
                    g.follow_camera(FRAME);
                    let at = shown(&g);
                    assert!(at.x > 0.1 && at.x < 0.9 && at.y > 0.1 && at.y < 0.9, "{at:?} at {x} {y}");
                    stood += 1;
                }
                y += 96.0;
            }
            x += 96.0;
        }
        assert!(stood > 1000, "{stood}");
    }

    #[test]
    fn the_town_has_its_hand_placed_shots_and_the_north_road_has_a_rail() {
        let mut g = Game::new(Class::Barbarian);
        g.enter_reach(None);
        let zones = crate::shots::zones(&g.map, screen());
        assert_eq!(zones.iter().filter(|z| z.priority == 2).count(), 1);
        let rail: Vec<_> = zones.iter().filter(|z| z.rail.is_some()).collect();
        assert_eq!(rail.len(), 1);
        let (a, b) = rail[0].rail.unwrap();
        assert!(rail[0].aim(a).distance(a) < 0.1 && rail[0].aim(b).distance(b) < 0.1);
        assert!(zones.iter().all(|z| z.closeness >= CAMERA.widest && z.closeness <= CAMERA.nearest_shot));
    }
}
