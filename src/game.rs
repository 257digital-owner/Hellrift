//! Game state: XP, the per-frame update, and everything alive on the floor.

use macroquad::prelude::*;

use crate::controls::{key, Act};
use crate::map::Ground;
use crate::adorn::Trail;
use crate::art::GOLD;
use crate::bag::Pick;
use crate::boons::Boon;
use crate::combat::Feel;
use crate::dungeon::View;
use crate::enemy::{hurt_enemy, Enemy};
use crate::foes::{Blaze, Danger, Shot};
use crate::gait::Pose;
use crate::fx::{burst, Corpse, Decal, Effect, FloatText, Gib, Particle, Shape};
use crate::loot::{Coin, Loot, Orb, Rarity};
use crate::map::{Flow, Map};
use crate::mirror::Mirror;
use crate::panes::Tab;
use crate::player::{class_def, Class, Player, ROLL, ROLL_SPEED};
use crate::props::Prop;
use crate::realm::{Shop, Talk};
use crate::rift::Quest;
use crate::rng::Rng;
use crate::sites::Site;
use crate::save::Hero;
use crate::skills::{skills, Kind, Projectile, Works};
use crate::sound::Sfx;
use crate::stones::{Fallen, Peril, Stone};
use crate::story::{Door, Line, Place, Story};
use crate::zones::Zone;
use crate::touch::{self, Thumbs};

pub const TAU: f32 = std::f32::consts::TAU;

pub struct Game {
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub particles: Vec<Particle>,
    pub texts: Vec<FloatText>,
    pub loot: Vec<Loot>,
    pub orbs: Vec<Orb>,
    pub coins: Vec<Coin>,
    /// The floor being played, and the ways to the hero and to where the player clicked.
    pub map: Map,
    pub flow: Flow,
    pub path: Flow,
    pub flow_rest: f32,
    pub quest: Quest,
    /// Where the camera looks; it trails the hero and leans the way they run.
    pub cam: Vec2,
    pub eye: crate::camera::Eye,
    /// The camera was just changed by hand, and the choice is to be saved.
    pub camera_chosen: bool,
    /// A new floor waits for its surfaces to be loaded; nothing moves until then.
    pub floor_new: bool,
    /// How deep the monsters here are a match for: in a Rift, which Rift it is.
    pub wave: u32,
    /// The deepest Rift reached under the old Hall.
    pub depth: u32,
    pub peril: Peril,
    /// A peril that has just opened, to be announced.
    pub new_peril: Option<Peril>,
    pub fallen_stones: Vec<Fallen>,
    /// The gem last tapped on the gear page.
    pub gem_look: Option<Stone>,
    pub story: Story,
    /// In the open world, or down one of its gates.
    pub place: Place,
    /// The land of the open world the hero stands in.
    pub land: Zone,
    pub talk: Option<Talk>,
    /// Words waiting for a quiet moment.
    pub pending_talk: Option<(f32, &'static [Line])>,
    /// The cut scene about to be shown, and how soon.
    pub pending_cut: Option<(f32, crate::cutscene::Cut)>,
    /// Which cut scenes this hero has seen.
    pub seen: u32,
    pub shop: Option<Shop>,
    /// The level the Painted Gate leads to, counting from 0.
    pub painted: usize,
    /// The hero was put back where they left off, so nothing is introduced.
    pub returned: bool,
    /// The Guardian's circle has closed behind the hero.
    pub sealed: bool,
    /// Counts down between cuts from thorns.
    pub thorn_cd: f32,
    /// Seconds until the Guardian of a painted place begins its next rite.
    pub rite: f32,
    /// How far the giant's fight has gone, and how many of his rites he has done.
    pub giant: (usize, usize),
    /// How often the Guardian of each painted place has fallen to this hero.
    pub sites_won: Vec<u32>,
    /// Which of the townsfolk the hero is standing by.
    pub near_folk: Option<usize>,
    pub lock: crate::lock::Lock,
    /// When Duce The Maker was spoken to on this visit to the lobby: his aura is another from then on.
    pub duce_heard: Option<f32>,
    /// When the Star Rift last opened to let El Figre through.
    pub figre_came_at: Option<f32>,
    /// Seconds for which the hero still counts as fighting.
    pub fight: f32,
    /// Venom sacs lying about.
    pub tokens: Vec<Vec2>,
    /// For each band of the open world, how long it has been wiped out.
    pub lairs: Vec<f32>,
    /// The altar being fought over.
    pub altar_fight: Option<usize>,
    /// What goes on at the riddle the hero is after.
    pub hunt: crate::gold::Hunt,
    /// The match being played or waited for, with others.
    pub online: Option<crate::online::Online>,
    pub square: crate::square::Square,
    /// The gate being stepped through.
    pub diving: Option<Door>,
    pub over_to: Option<Site>,
    /// Standing in a gate that will not open.
    pub at_gate: f32,
    pub kills: u32,
    pub time: f32,
    pub paused: bool,
    /// Copies for the pause menu: whether the sound is off, and whether the phone stays still.
    pub hear: crate::sound::Hear,
    pub still: bool,
    /// The graphics setting in words, for the pause menu.
    pub graphics: &'static str,
    pub dead: bool,
    pub banner: String,
    pub banner_timer: f32,
    /// Spawns and loot draw their luck from here.
    pub rng: Rng,
    pub props: Vec<Prop>,
    /// Seconds spent walking into one of them.
    pub shoved: f32,
    pub feel: Feel,
    /// The blow on its way to landing.
    pub pending: Option<crate::combat::Pending>,
    pub fatal: crate::fatal::Fatal,
    pub bless: crate::blessings::Called,
    /// The skill just used, and the seconds its name is still shown.
    pub called: (&'static str, f32),
    pub dangers: Vec<Danger>,
    pub blazes: Vec<Blaze>,
    /// Seconds until burning ground can hurt again.
    pub scorch: f32,
    /// Something passed through the hero mid-dodge this frame.
    pub near_miss: bool,
    /// Explosions about to go off: place, seconds left, damage.
    pub fuses: Vec<(Vec2, f32, f32)>,
    pub spark_rest: f32,
    pub thorn_rest: f32,
    pub storm_rest: f32,
    /// Gold picked up since the last time the total was shown.
    pub gold_shown: (u32, f32),
    /// What the hero is aiming at, for the ring under it.
    pub mark: Option<usize>,
    /// The large map is on screen.
    pub map_open: bool,
    /// The map of the world is unrolled, and the land it shows while the hero is not out in it.
    pub world_open: bool,
    /// Seconds for which a roll that was asked for is still wanted.
    pub roll_asked: f32,
    pub far_land: Option<Box<Map>>,
    /// Life bars drain slowly behind the real ones.
    pub ghost_hp: f32,
    pub ghost_boss: f32,
    /// Which way to go, and the colour of the arrow that says so.
    pub guide: Option<(Vec2, Color)>,
    pub lead: Flow,
    pub shots: Vec<Shot>,
    /// Dust off the floor: place, drift and age.
    pub dust: Vec<(Vec2, Vec2, f32)>,
    /// Fading afterimages of a dodge.
    pub trail: Vec<(Vec2, Pose, f32)>,
    /// A skill pressed a moment too early, and how long to remember it.
    queued: Option<(usize, f32, Option<Vec2>)>,
    /// Second Wind has been used this Rift.
    pub wind_spent: bool,
    pub tab: Tab,
    pub powers: crate::powers::Powers,
    /// A brand new hero, still being customised.
    pub fresh: bool,
    /// The hero's sprites need repainting.
    pub dress_wanted: bool,
    /// Counts down after a level up before the choice of power appears.
    evolve_wait: f32,
    /// Real seconds the choice has been on screen.
    pub evolve_age: f32,
    /// Seconds left of saying that the game was saved.
    pub saved_for: f32,
    pub works: Works,
    pub bag_open: bool,
    pub pick: Option<Pick>,
    /// Set when something worth keeping has changed.
    pub save_wanted: bool,
    /// Seconds into a recall to town, and the life there was when last looked.
    pub recalling: Option<(f32, f32)>,
    /// What the floor underfoot was grown from.
    pub floor_seed: u64,
    /// Sounds asked for since the last frame.
    pub sfx: Vec<Sfx>,
    /// Seconds since the hero fell.
    pub fallen: f32,
    /// Touch input for this frame; stays empty when playing with a keyboard.
    pub thumbs: Thumbs,
    /// True from the second step of a slow frame on, when its key presses have been acted on already.
    pub again: bool,
    /// Whether story scenes are shown with their words.
    pub subtitles: bool,
    /// The Codex entry being read, while the Codex is open.
    /// The page where keys and buttons are chosen, while it is open.
    pub controls: Option<crate::controls::Page>,
    pub codex: Option<usize>,
    /// A Guardian's whisper on the screen, and the seconds it has left.
    pub whispered: (String, f32),
    /// The Guardian now in the fight has said its whisper.
    pub hailed: bool,
    // Visuals only; nothing below affects play.
    pub gibs: Vec<Gib>,
    pub corpses: Vec<Corpse>,
    pub effects: Vec<Effect>,
    pub decals: Vec<Decal>,
    pub mirror: Mirror,
    pub wake: Trail,
}

/// Monsters are drawn a little larger than their hit circle.
pub const FOE_SCALE: f32 = 1.55;
/// How large a monster is drawn for each unit of its radius. The great ones are giants already,
/// and grow a little less so that the hero is not lost behind them. Only the picture: not the reach.
pub fn foe_size(radius: f32) -> f32 {
    radius * if radius > 50.0 { 1.4 } else { FOE_SCALE }
}
/// How long before it is ready a roll may be asked for.
const ROLL_KEPT: f32 = 0.30;
/// How large the hero is drawn.
pub const HERO_SIZE: f32 = 1.28;

impl Game {
    pub fn new(class: Class) -> Self {
        let mut g = Self::blank(class);
        g.enter_reach(None);
        g
    }

    /// A hero who is not anywhere yet.
    fn blank(class: Class) -> Self {
        Self {
            player: Player::new(class),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            particles: Vec::new(),
            texts: Vec::new(),
            loot: Vec::new(),
            orbs: Vec::new(),
            coins: Vec::new(),
            map: Map::new(1, 1),
            flow: Flow::default(),
            path: Flow::default(),
            flow_rest: 0.0,
            quest: Quest::default(),
            cam: Vec2::ZERO,
            eye: Default::default(),
            camera_chosen: false,
            floor_new: true,
            wave: 1,
            depth: 1,
            peril: Peril::default(),
            new_peril: None,
            fallen_stones: Vec::new(),
            gem_look: None,
            story: Story::default(),
            place: Place::Reach,
            land: Zone::Hall,
            talk: None,
            pending_talk: None,
            pending_cut: None,
            seen: 0,
            shop: None,
            painted: 0,
            returned: false,
            sealed: false,
            thorn_cd: 0.0,
            rite: 0.0, giant: (0, 0),
            sites_won: Vec::new(),
            near_folk: None,
            lock: crate::lock::Lock::default(),
            duce_heard: None,
            figre_came_at: None,
            fight: 0.0,
            tokens: Vec::new(),
            lairs: Vec::new(),
            altar_fight: None,
            hunt: Default::default(),
            online: None,
            square: Default::default(),
            diving: None,
            over_to: None,
            at_gate: 0.0,
            kills: 0,
            time: 0.0,
            paused: false,
            hear: Default::default(),
            still: false,
            graphics: "AUTO",
            dead: false,
            banner: String::new(),
            banner_timer: 0.0,
            rng: Rng::new(u64::from(rand::rand())),
            props: Vec::new(),
            shoved: 0.0,
            feel: Feel::default(),
            pending: None,
            fatal: Default::default(),
            bless: Default::default(),
            called: ("", 0.0),
            dangers: Vec::new(),
            blazes: Vec::new(),
            scorch: 0.0,
            near_miss: false,
            fuses: Vec::new(),
            spark_rest: 0.0,
            thorn_rest: 0.0,
            storm_rest: 0.0,
            gold_shown: (0, 0.0),
            mark: None,
            map_open: false,
            world_open: false,
            roll_asked: 0.0,
            far_land: None,
            ghost_hp: 1.0,
            ghost_boss: 1.0,
            guide: None,
            lead: Flow::default(),
            shots: Vec::new(),
            dust: Vec::new(),
            trail: Vec::new(),
            queued: None,
            wind_spent: false,
            tab: Tab::Gear,
            powers: Default::default(),
            fresh: false,
            dress_wanted: true,
            evolve_wait: 0.0,
            evolve_age: 0.0,
            saved_for: 0.0,
            works: Works::default(),
            bag_open: false,
            pick: None,
            save_wanted: false,
            recalling: None,
            floor_seed: 0,
            sfx: Vec::new(),
            fallen: 0.0,
            thumbs: Thumbs::default(),
            again: false,
            subtitles: true,
            controls: None,
            codex: None,
            whispered: (String::new(), 0.0),
            hailed: false,
            gibs: Vec::new(),
            corpses: Vec::new(),
            effects: Vec::new(),
            decals: Vec::new(),
            mirror: Mirror::default(),
            wake: Trail::default(),
        }
    }

    /// Picks a saved hero up in the town, with the tale and the Rift they had reached.
    pub fn resume(hero: &Hero) -> Self {
        let mut g = Self::blank(hero.class);
        g.player = Player::from_save(hero);
        g.kills = hero.kills;
        g.depth = hero.rift.max(1);
        g.story = hero.story.clone();
        g.peril = hero.peril;
        g.sites_won.clone_from(&hero.sites);
        // Levels may have been added before the one they had come to.
        g.painted = if hero.sites.is_empty() { hero.painted } else { g.unwon().unwrap_or(hero.painted) };
        // Won before there was a flag for it.
        g.story.fifth_defeated |= hero.sites.get(Site::ALL[crate::spoils::FIFTH].slot()).is_some_and(|&w| w > 0);
        g.story.fifth_rift |= g.depth > 5;
        g.story.pilgrims_gate_defeated |= Site::ALL.last().and_then(|s| hero.sites.get(s.slot())).is_some_and(|&w| w > 0);
        g.enter_reach(None);
        if let Some(mark) = &hero.mark {
            g.go_back(mark);
        }
        g.sfx.clear();
        g
    }

    pub fn to_save(&self) -> Hero {
        let p = &self.player;
        Hero {
            class: p.class, level: p.level, xp: p.xp, gold: p.gold, rift: self.depth, kills: self.kills,
            gear: p.gear.clone(), bag: p.bag.clone(), look: p.look, attrs: p.attrs, perks: p.perks.clone(), boons: p.boons.clone(), story: self.story.clone(),
            stones: p.stones, sockets: p.sockets, peril: self.peril, mark: self.mark(), sites: self.sites_won.clone(), painted: self.painted, wardrobe: p.wardrobe, seen: self.seen, held: p.held.clone(),
        }
    }

    pub fn gain_xp(&mut self, amount: f32) {
        self.player.xp += amount;
        if self.player.class.earned() {
            // A God has no higher to climb.
            self.player.xp = 0.0;
        }
        while self.player.xp >= self.player.xp_next {
            self.player.xp -= self.player.xp_next;
            self.player.level += 1;
            self.player.xp_next = crate::evolve::xp_for(self.player.level);
            self.player.refresh();
            // Whole again, and something to drink.
            self.player.heal(100.0);
            self.player.potions = (self.player.potions + 1).min(5);
            self.evolve_wait = 1.4;
            self.banner = format!("LEVEL {}", self.player.level);
            self.banner_timer = 2.0;
            self.sfx.push(Sfx::Level);
            burst(&mut self.particles, self.player.pos, GOLD, 40, 260.0);
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GOLD));
        }
    }

    /// Where a skill goes without a mouse: a dash follows the stick, or the way the
    /// hero faces; everything else finds the nearest monster.
    fn thumb_target(&self, slot: usize) -> Vec2 {
        let from = self.player.pos;
        let ahead = from + self.player.facing.normalize_or_zero() * 260.0;
        match skills(self.player.class)[slot].kind {
            Kind::Dash { .. } if self.thumbs.stick != Vec2::ZERO => from + self.thumbs.stick.normalize() * 260.0,
            Kind::Dash { .. } => self.locked_at().unwrap_or(ahead),
            _ if self.locked_at().is_some_and(|p| p.distance(from) < 700.0) => self.locked_at().unwrap_or(ahead),
            _ => self
                .enemies
                .iter()
                .map(|e| e.pos)
                .filter(|p| p.distance(from) < 520.0 && self.map.sight(from, *p))
                .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
                .unwrap_or(ahead),
        }
    }

    /// Where a dragged aim points: `a` is the pull on the button, -1 to 1 each way.
    pub fn aimed_at(&self, slot: usize, a: Vec2) -> Vec2 {
        let way = vec2(a.x, a.y / 0.82);
        let far = match skills(self.player.class)[slot].kind {
            Kind::Dash { reach, .. } => return self.player.pos + way.normalize_or_zero() * reach,
            Kind::Fan { .. } | Kind::Beam { .. } | Kind::Trap { .. } => return self.player.pos + way.normalize_or_zero() * 300.0,
            _ => 520.0,
        };
        self.map.throw(self.player.pos, self.player.pos + way * far)
    }

    pub fn add_decal(&mut self, decal: Decal) {
        if self.decals.len() >= Decal::MAX {
            self.decals.remove(0);
        }
        self.decals.push(decal);
    }

    /// Whether the game is waiting for the player to choose a power.
    pub fn evolving(&self) -> bool {
        self.player.can_evolve() && self.evolve_wait <= 0.0 && !self.dead && !self.bag_open && !self.paused && !self.counter_open()
    }

    /// Whether somebody is speaking or selling, so that everything waits.
    pub fn counter_open(&self) -> bool {
        self.talk.is_some() || self.shop.is_some()
    }

    /// Casts a skill, or remembers it if it is about to be ready.
    fn try_skill(&mut self, slot: usize, at: Vec2) {
        if (0.001..0.35).contains(&self.player.skill_cds[slot]) || self.player.roll > 0.0 {
            self.queued = Some((slot, 0.4, self.thumbs.loosed.and_then(|l| l.1).map(|_| at)));
        } else {
            self.cast_skill(slot, at);
        }
    }

    /// Whether a key was pressed, counted once however many steps the frame takes.
    fn struck(&self, key: KeyCode) -> bool {
        !self.again && is_key_pressed(key)
    }

    pub fn update(&mut self, dt: f32) {
        self.saved_for = (self.saved_for - dt).max(0.0);
        self.update_online(dt);
        if self.awaiting_match() {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
            return;
        }
        if self.dead {
            self.fallen += dt;
            return;
        }
        self.follow_bars(dt);
        self.update_mirror(dt);
        if self.paused || self.bag_open || self.map_open || self.world_open || self.floor_new || self.square.open() {
            return;
        }
        if self.departing(dt) {
            return;
        }
        if self.talk.is_some() || self.shop.is_some() {
            // The world waits, but the arrival fade and the banner still run out.
            self.quest.age += dt;
            self.banner_timer = (self.banner_timer - dt).max(0.0);
            if let Some(t) = &mut self.talk {
                t.age += dt;
            }
            if let Some(s) = &mut self.shop {
                s.age += dt;
            }
            return;
        }
        if self.quest.choosing() {
            self.quest.offer_age += dt;
            return;
        }
        self.evolve_wait -= dt;
        if self.evolving() && !self.in_match() {
            self.evolve_age += dt;
            return;
        }
        // Hit-stop: game time crawls for a moment after a heavy blow.
        let dt = self.feel.tick(dt);
        self.time += dt;
        self.banner_timer = (self.banner_timer - dt).max(0.0);

        // ---- timers
        self.player.attack_cd = (self.player.attack_cd - dt).max(0.0);
        self.player.potion_cd = (self.player.potion_cd - dt).max(0.0);
        self.player.ult_timer = (self.player.ult_timer - dt).max(0.0);
        self.evolve_age = 0.0;
        self.player.roll_cd = (self.player.roll_cd - dt).max(0.0);
        self.player.sure_crit = (self.player.sure_crit - dt).max(0.0);
        self.player.woozy = (self.player.woozy - dt).max(0.0);
        self.player.ward = (self.player.ward - dt).max(0.0);
        self.player.leap.0 = (self.player.leap.0 - dt).max(0.0);
        self.player.rush.1 = (self.player.rush.1 - dt).max(0.0);
        self.player.tick_ult(dt);
        self.player.swing = (self.player.swing - dt).max(0.0);
        self.player.combo_timer = (self.player.combo_timer - dt).max(0.0);
        self.follow_through(dt);
        self.called.1 = (self.called.1 - dt).max(0.0);
        self.fatal.haste = if self.player.has(crate::evolve::Perk::Deathblow) { 1.35 } else { 1.0 };
        if self.fatal.tick(dt) {
            self.sfx.push(Sfx::Bless);
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, ORANGE));
        }
        let quick = if self.player.blessed(crate::boons::Blessing::Gales) { 1.4 } else { 1.0 };
        for cd in self.player.skill_cds.iter_mut() {
            *cd = (*cd - dt * quick).max(0.0);
        }

        // Whoever has fallen in a match watches the rest of it.
        if self.down_online().is_some() {
            self.player.vel = Vec2::ZERO;
            self.follow_online(dt);
            self.tick_gaits(dt);
            self.follow_camera(dt);
            self.age_effects(dt);
            return;
        }

        // On a touch screen the "mouse" is just the last finger down, so it is ignored.
        let thumbs = self.thumbs;
        let mouse = vec2(mouse_position().0, mouse_position().1);
        let lens = 1.0 / self.eye.closeness().max(1.0);
        let middle = vec2(screen_width(), screen_height()) / 2.0;
        let mouse_world = View::tilted(self.cam, 0.0, 1.0, self.eye.scale()).world(middle + (mouse - middle) * lens);

        // ---- movement: WASD overrides click-to-move
        let def = class_def(self.player.class);
        let speed = self.player.speed() * self.quickened();
        let before = self.player.pos;
        let mut dir = Vec2::ZERO;
        if is_key_down(key(Act::Up)) || is_key_down(KeyCode::Up) { dir.y -= 1.0; }
        if is_key_down(key(Act::Down)) || is_key_down(KeyCode::Down) { dir.y += 1.0; }
        if is_key_down(key(Act::Left)) || is_key_down(KeyCode::Left) { dir.x -= 1.0; }
        if is_key_down(key(Act::Right)) || is_key_down(KeyCode::Right) { dir.x += 1.0; }
        // A small push of the stick walks; anything near the rim runs.
        let mut pace = 1.0;
        if thumbs.stick != Vec2::ZERO {
            dir = thumbs.stick;
            pace = (thumbs.stick.length() * 1.25).min(1.0);
        }
        let mut want = Vec2::ZERO;
        if dir != Vec2::ZERO {
            self.player.move_target = None;
            want = dir.normalize() * pace;
        } else if is_mouse_button_down(MouseButton::Right) {
            let goal = self.map.cell_mid(self.map.footing(mouse_world));
            let goal = if self.map.free(mouse_world) > 18.0 { mouse_world } else { goal };
            self.player.move_target = Some(goal);
            self.map.lead(&mut self.path, goal);
        }
        if let Some(target) = self.player.move_target {
            let to = target - self.player.pos;
            if to.length() < 10.0 {
                self.player.move_target = None;
            } else {
                // Slow down over the last few steps instead of stopping dead.
                let pace = (to.length() / 40.0).clamp(0.35, 1.0);
                let clear = self.map.walkable(self.player.pos, target, 18.0);
                let step = if clear { target } else { self.map.follow(&self.path, self.player.pos, 18.0).unwrap_or(target) };
                want = (step - self.player.pos).normalize_or_zero() * pace;
            }
        }
        if want != Vec2::ZERO {
            self.player.facing = want.normalize();
        }
        if thumbs.pressed[touch::DODGE] || self.struck(key(Act::Dodge)) {
            self.roll_asked = ROLL_KEPT;
        }
        if self.roll_asked > 0.0 {
            // Asked for a moment too soon, it comes as soon as it can.
            self.roll_asked -= dt;
            if self.dodge(want) {
                self.roll_asked = 0.0;
            }
        }
        let block = thumbs.guard || is_key_down(key(Act::Block));
        let free = self.player.roll <= 0.0;
        self.player.guard.tick(block, free, dt);
        let place = |s: Vec2| View::tilted(self.cam, 0.0, 1.0, self.eye.scale()).world(middle + (s - middle) * lens);
        // A finger that came down on the field, and neither on a button nor to walk.
        let tap = thumbs.tap.filter(|&t| thumbs.origin.is_none_or(|o| o.distance(t) > 1.0) && (0..touch::BUTTONS).all(|b| {
            let (at, r) = touch::button(b, screen_width(), screen_height());
            at.distance(t) > r + 14.0
        }));
        let ask = crate::lock::Asked { button: thumbs.pressed[touch::LOCK] || self.struck(key(Act::Lock)), tap: tap.map(place), cursor: (!thumbs.active).then_some(mouse_world), push: want };
        self.update_lock(&ask, dt);
        self.keep_fight(dt);
        if self.player.guard.up {
            // Braced: slow on their feet.
            want *= 0.4;
        }
        if thumbs.pressed[touch::CAMERA] || self.struck(key(Act::Camera)) {
            self.toggle_camera();
        }
        if thumbs.pressed[touch::HOME] || self.struck(key(Act::Recall)) {
            self.recall();
        }
        if self.player.roll > 0.0 {
            self.player.roll = (self.player.roll - dt).max(0.0);
            // Fast off the mark, easing out at the end.
            let k = 0.45 + 0.75 * (self.player.roll / ROLL);
            self.player.vel = self.player.roll_dir * ROLL_SPEED * k;
            self.player.facing = self.player.roll_dir;
            if self.trail.last().is_none_or(|t| t.0.distance(self.player.pos) > 26.0) {
                let pose = self.hero_pose();
                self.trail.push((self.player.pos, pose, 0.0));
            }
        } else {
            // Quick to start, quicker to stop: weighty, but never sluggish.
            let grip = if want == Vec2::ZERO { 18.0 } else { 13.0 };
            let underfoot = self.map.ground(self.player.pos);
            let goal = want * speed * if underfoot == Some(Ground::Shallows) { 0.78 } else { 1.0 } * if self.player.woozy > 0.0 { 0.62 } else { 1.0 };
            // Ice gives little to push against, going or stopping.
            let grip = if underfoot == Some(Ground::Ice) { 2.2 } else { grip };
            let v = self.player.vel;
            self.player.vel = v + (goal - v) * (dt * grip).min(1.0);
        }
        self.player.pos = self.map.slide(self.player.pos + self.player.vel * dt, 18.0);
        self.bump(dt);
        if !self.in_match() {
            self.site_hazards(dt);
        }
        let pace = self.player.vel.length();
        self.player.moving = pace > 28.0 && self.player.pos != before;
        // The hero looks where they strike, and otherwise where they are going.
        let busy = self.player.swing > 0.0 || self.player.attack_cd > 0.0;
        let gone = (self.player.pos - before) / dt.max(0.001);
        let look = if busy || !self.player.moving || self.locked().is_some() { self.player.facing } else { self.player.vel };
        let landed = self.player.gait.tick(look, gone, speed, 102.0, true, dt);
        self.player.gait.reel = self.player.gait.reel.max(self.feel.hurt * 0.45);
        if landed && self.player.moving && self.player.roll <= 0.0 {
            let back = self.player.vel.normalize_or_zero() * -18.0;
            self.puff(self.player.pos + back * 0.5, back);
            self.sfx.push(Sfx::step(self.map.zone_at(self.player.pos)));
        }
        self.follow_camera(dt);

        // ---- aim: nearest enemy in range, else mouse
        let mut aim = if thumbs.active {
            self.player.facing
        } else {
            (mouse_world - self.player.pos).normalize_or_zero()
        };
        // The closest monster in reach that is not behind a wall.
        let mut near: Vec<(f32, usize)> = self
            .enemies
            .iter()
            .enumerate()
            // Giants are as near as their edge is.
            .map(|(i, e)| (e.pos.distance(self.player.pos) - (e.radius - 28.0).max(0.0), i))
            .filter(|(d, _)| *d < def.range + 120.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let seen = near.into_iter().find(|&(_, i)| self.map.sight(self.player.pos, self.enemies[i].pos));
        // Whoever is locked on to comes before the nearest, however far off.
        let seen = self.locked().map(|i| (self.enemies[i].pos.distance(self.player.pos) - (self.enemies[i].radius - 28.0).max(0.0), i)).or(seen);
        self.mark = seen.map(|(_, i)| i);
        let nearest = seen.map(|(d, i)| (d, self.enemies[i].pos));
        if let Some((_, epos)) = nearest {
            aim = (epos - self.player.pos).normalize_or_zero();
        }
        if aim != Vec2::ZERO {
            self.player.facing = aim;
        }

        // ---- primary attack (hold LMB or J)
        let attacking = self.player.roll <= 0.0 && !self.player.guard.up && (thumbs.attack
            || is_key_down(key(Act::Attack))
            || (!thumbs.active && is_mouse_button_down(MouseButton::Left)));
        if attacking && self.player.attack_cd <= 0.0 {
            self.primary_attack(aim, nearest.map(|(d, _)| d));
        }
        let busy = attacking || self.player.guard.up || self.player.roll > 0.0 || want.length() > 0.2;
        self.tick_recall(busy, dt);

        // ---- skills / ultimate / potion
        // Skills on keys go to the mouse, or to whoever is locked on to.
        let mouse_world = self.locked_at().unwrap_or(mouse_world);
        if self.struck(key(Act::Skill1)) { self.try_skill(0, mouse_world); }
        if self.struck(key(Act::Skill2)) { self.try_skill(1, mouse_world); }
        if self.struck(key(Act::Skill3)) { self.try_skill(2, mouse_world); }
        if self.struck(key(Act::Skill4)) { self.try_skill(3, mouse_world); }
        for slot in 0..4 {
            if thumbs.pressed[slot + 1] {
                let at = self.thumb_target(slot);
                self.try_skill(slot, at);
            }
        }
        if let Some((slot, aim)) = thumbs.loosed {
            let at = aim.map_or_else(|| self.thumb_target(slot), |a| self.aimed_at(slot, a));
            self.try_skill(slot, at);
        }
        if let Some((slot, left, aimed)) = self.queued.take() {
            if self.player.skill_cds[slot] <= 0.0 && self.player.roll <= 0.0 {
                let at = aimed.unwrap_or_else(|| if thumbs.active { self.thumb_target(slot) } else { mouse_world });
                self.cast_skill(slot, at);
            } else if left > dt {
                self.queued = Some((slot, left - dt, aimed));
            }
        }
        if self.struck(key(Act::Fatal)) || thumbs.pressed[touch::FATAL] {
            self.fatal_blow();
        }
        self.update_blessings(dt);
        self.regrow(dt);
        if (self.struck(key(Act::Ultimate)) || thumbs.pressed[touch::ULT]) && self.player.ult >= 100.0 {
            self.player.ult = 0.0;
            self.player.ult_timer = self.player.ult_secs();
            self.sfx.push(Sfx::Ultimate);
            self.banner = "ULTIMATE!".to_owned();
            self.banner_timer = 1.5;
            burst(&mut self.particles, self.player.pos, GOLD, 60, 420.0);
            self.effects.push(Effect::new(Shape::Nova { radius: 260.0 }, self.player.pos, GOLD));
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GOLD));
        }
        if self.player.ult_timer > 0.0 && rand::gen_range(0.0, 1.0) < dt * 3.0 {
            // Ultimate pulse
            let ppos = self.player.pos;
            let dmg = self.player.damage() * 0.7;
            let crit = self.player.crit();
            self.effects.push(Effect::new(Shape::Nova { radius: 150.0 }, ppos, GOLD));
            for e in self.enemies.iter_mut() {
                if e.pos.distance(ppos) < 150.0 + e.radius {
                    hurt_enemy(e, dmg, crit, ppos, 90.0, &mut self.texts, &mut self.particles);
                }
            }
        }
        if (self.struck(key(Act::Potion)) || thumbs.pressed[touch::POTION])
            && self.player.potions > 0
            && self.player.potion_cd <= 0.0
            && self.player.hp < self.player.max_hp
        {
            self.sfx.push(Sfx::Potion);
            self.player.potions -= 1;
            self.player.potion_cd = 8.0;
            self.player.heal(45.0);
            burst(&mut self.particles, self.player.pos, GREEN, 24, 160.0);
            self.effects.push(Effect::new(Shape::Pillar, self.player.pos, GREEN));
        }

        if !self.in_match() {
            self.update_quest(dt);
            self.update_tale(dt);
        }
        if self.counter_open() {
            return;
        }
        self.update_boons(dt);
        self.update_powers(dt);
        self.update_works(dt);

        // ---- projectiles
        for p in self.projectiles.iter_mut() {
            p.pos += p.vel * dt;
            p.life -= dt;
            if self.map.wall(p.pos) < 0.5 && p.life > 0.0 {
                p.life = 0.0;
                self.effects.push(Effect::new(Shape::Impact { heavy: false }, p.pos, p.color));
            }
        }
        let crit = self.player.crit();
        let mut landed = Vec::new();
        let mut bursts = Vec::new();
        for i in 0..self.projectiles.len() {
            if self.projectiles[i].life <= 0.0 {
                continue;
            }
            let (ppos, pdmg, pierce) = (
                self.projectiles[i].pos,
                self.projectiles[i].damage,
                self.projectiles[i].pierce,
            );
            // Piercing bolts hit every frame they overlap, so they keep the old push.
            let knock = if pierce { 60.0 } else { 90.0 };
            for e in self.enemies.iter_mut() {
                if e.hp > 0.0 && e.pos.distance(ppos) < e.radius + 8.0 {
                    // A piercing bolt strikes the boss once, not on every frame it overlaps.
                    if pierce && e.boss {
                        if self.projectiles[i].hit_boss {
                            continue;
                        }
                        self.projectiles[i].hit_boss = true;
                    }
                    hurt_enemy(e, pdmg, crit, ppos - self.projectiles[i].vel.normalize_or_zero() * 10.0,
                        knock, &mut self.texts, &mut self.particles);
                    self.sfx.push(Sfx::Hit);
                    if !pierce {
                        landed.push(e.pos);
                    }
                    if !e.boss && !e.elite {
                        e.stagger = e.stagger.max(0.1);
                    }
                    if !pierce {
                        let spark = Shape::Impact { heavy: false };
                        self.effects.push(Effect::new(spark, e.pos, self.projectiles[i].color));
                        self.projectiles[i].life = 0.0;
                        if self.projectiles[i].big > 1.5 {
                            bursts.push((e.pos, pdmg * 0.5, self.projectiles[i].color));
                        }
                        break;
                    }
                }
            }
            self.smash(|at| at.distance(ppos) < 24.0);
        }
        self.projectiles.retain(|p| p.life > 0.0);
        // A great orb bursts among those beside the one it struck.
        for (at, damage, c) in bursts {
            self.effects.push(Effect::new(Shape::Blast { radius: 95.0 }, at, c));
            self.sfx.push(Sfx::Nova);
            for e in self.enemies.iter_mut().filter(|e| e.pos.distance(at) < 95.0 + e.radius) {
                if e.pos.distance(at) > 1.0 {
                    hurt_enemy(e, damage, crit, at, 160.0, &mut self.texts, &mut self.particles);
                }
                e.launch(230.0);
            }
        }
        for at in landed {
            self.boon_hit(at);
        }

        if self.in_match() {
            self.follow_online(dt);
        } else {
            self.update_foes(dt);
            self.crowd();
        }
        self.tick_gaits(dt);
        self.update_stones(dt);
        self.announce_peril();
        self.update_adorn(dt);
        if self.dead {
            return;
        }

        // ---- deaths -> xp / loot / orbs
        if !self.in_match() {
            self.reap();
        }

        // ---- pickups: loot auto-equips if stronger, else salvages to gold
        let mut i = 0;
        while i < self.loot.len() {
            if self.loot[i].pos.distance(self.player.pos) < 54.0 {
                let item = self.loot.remove(i).item;
                self.sfx.push(match item.rarity {
                    Rarity::Legendary => Sfx::Legendary,
                    Rarity::Rare => Sfx::Rare,
                    _ => Sfx::Equip,
                });
                let (text, color) = self.take_item(item);
                let pos = self.player.pos + vec2(0.0, -58.0);
                match text.strip_prefix("Salvaged +").and_then(|t| t.strip_suffix(" gold")).and_then(|t| t.parse().ok()) {
                    Some(gold) => FloatText::earn(&mut self.texts, pos, "Salvaged ", gold, color),
                    None => self.texts.push(FloatText { pos, text, life: 1.6, color }),
                }
                self.save_wanted = true;
            } else {
                i += 1;
            }
        }
        self.update_coins(dt);
        // Health drifts towards a wounded hero.
        let reach = 150.0 + 90.0 * self.player.boonf(Boon::Lodestone);
        if self.player.hp < self.player.max_hp {
            for o in &mut self.orbs {
                let to = self.player.pos - o.pos;
                if to.length() < reach {
                    o.pos += to.normalize_or_zero() * 330.0 * dt;
                }
            }
        }
        let mut i = 0;
        while i < self.orbs.len() {
            if self.orbs[i].pos.distance(self.player.pos) < 44.0 {
                self.orbs.remove(i);
                self.sfx.push(Sfx::Potion);
                self.player.heal(15.0);
                burst(&mut self.particles, self.player.pos, RED, 12, 140.0);
            } else {
                i += 1;
            }
        }

        self.age_effects(dt);
    }

    /// Sparks, words, dust and the fallen fade.
    fn age_effects(&mut self, dt: f32) {
        for p in self.particles.iter_mut() {
            p.pos += p.vel * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for t in self.texts.iter_mut() {
            t.pos.y -= 42.0 * dt;
            t.life -= dt;
        }
        self.texts.retain(|t| t.life > 0.0);
        for f in self.effects.iter_mut() {
            f.age += dt;
        }
        self.effects.retain(|f| f.age < f.life);
        for d in self.dust.iter_mut() {
            d.0 += d.1 * dt;
            d.2 += dt;
        }
        self.dust.retain(|d| d.2 < 0.6);
        for t in self.trail.iter_mut() {
            t.2 += dt;
        }
        self.trail.retain(|t| t.2 < 0.28);
        self.gibs.retain_mut(|g| g.update(dt));
        self.corpses.retain_mut(|c| c.update(dt));
        for d in self.decals.iter_mut() {
            d.age += dt;
        }
        self.decals.retain(|d| d.age < Decal::LIFE);
    }

    /// The pale part of a life bar catches up with the real one after a blow.
    fn follow_bars(&mut self, dt: f32) {
        let ease = |ghost: f32, real: f32| if real >= ghost { real } else { (ghost - dt * (0.10 + (ghost - real) * 1.6)).max(real) };
        self.ghost_hp = ease(self.ghost_hp, self.player.hp / self.player.max_hp);
        let boss = self.enemies.iter().find(|e| e.boss).map_or(1.0, |e| e.hp / e.max_hp);
        self.ghost_boss = ease(self.ghost_boss, boss);
    }
}
