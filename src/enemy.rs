//! Enemies: stats, spawning and taking damage.

use macroquad::prelude::*;

use crate::actors::{vary, Foe};
use crate::gait::Gait;
use crate::stones::Peril;
use crate::art::mix;
use crate::foes::Mood;
use crate::fx::{burst, FloatText, Particle};
use crate::game::Game;
use crate::zones::Zone;

/// What sets one elite apart from the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Affix {
    /// Fast on its feet.
    Swift,
    /// Leaves fire behind it and bursts when it falls.
    Molten,
    /// Calls lightning down on the hero.
    Stormcaller,
    /// Heals from the blows it lands.
    Bloodfed,
    /// Carries a shield that has to be broken first.
    Warded,
    /// Falls apart into imps.
    Teeming,
}

impl Affix {
    pub const ALL: [Affix; 6] = [Affix::Swift, Affix::Molten, Affix::Stormcaller, Affix::Bloodfed, Affix::Warded, Affix::Teeming];

    pub fn name(self) -> &'static str {
        ["Swift", "Molten", "Stormcaller", "Bloodfed", "Warded", "Teeming"][self as usize]
    }
    pub fn color(self) -> Color {
        match self {
            Affix::Swift => Color::new(0.55, 1.0, 0.65, 1.0),
            Affix::Molten => Color::new(1.0, 0.50, 0.12, 1.0),
            Affix::Stormcaller => Color::new(0.50, 0.75, 1.0, 1.0),
            Affix::Bloodfed => Color::new(1.0, 0.20, 0.28, 1.0),
            Affix::Warded => Color::new(1.0, 0.88, 0.45, 1.0),
            Affix::Teeming => Color::new(0.85, 0.45, 1.0, 1.0),
        }
    }
}

/// The group a monster belongs to. Waking one wakes them all.
pub const LONE: usize = usize::MAX;
/// The group that guards a vault, one number per vault.
pub const GUARDS: usize = 10_000;

pub struct Enemy {
    pub pos: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub radius: f32,
    pub kind: Foe,
    pub elite: bool,
    pub boss: bool,
    pub affixes: Vec<Affix>,
    /// What is left of a shield, and how strong it was.
    pub shield: (f32, f32),
    /// The gilded imp: runs away, spilling gold.
    pub thief: Option<f32>,
    pub awake: bool,
    pub pack: usize,
    /// Which way a sleeper lies facing.
    pub rest: Vec2,
    pub tint: Color,
    pub attack_cd: f32,
    pub knockback: Vec2,
    pub slow: f32,
    /// Seconds left of the white flash shown after a hit.
    pub flash: f32,
    /// Seconds left reeling from a blow: no walking or attacking.
    pub stagger: f32,
    pub vel: Vec2,
    pub gait: Gait,
    /// Where it is walking to, and when it next thinks about that.
    pub step: Vec2,
    pub think: f32,
    pub mood: Mood,
    /// Seconds until the next special attack.
    pub special_cd: f32,
    /// Seconds until an affix acts.
    pub affix_cd: f32,
    /// Counts special attacks, so a boss takes its patterns in turn.
    pub pattern: u32,
    /// The way a charge is aimed.
    pub aim: Vec2,
    /// How far off the floor it has been thrown, and how fast it is rising.
    pub air: f32,
    pub rise: f32,
    /// How much more than usual a blow hurts it.
    pub frail: f32,
    /// Struck since the gems last looked, and whether critically.
    pub struck: (bool, bool),
    /// The peril it was met in, which decides what it leaves behind.
    pub peril: Peril,
    /// Set for those the tale knows by name.
    pub name: Option<&'static str>,
    /// The hero is locked on to them.
    pub locked: bool,
}

impl Enemy {
    pub fn is(&self, a: Affix) -> bool {
        self.affixes.contains(&a)
    }
    /// How much it adds to the Rift's progress.
    pub fn worth(&self) -> f32 {
        if self.boss { 0.0 } else if self.elite { 6.0 } else { 1.0 }
    }
    pub fn title(&self) -> String {
        if let Some(name) = self.name {
            return name.to_owned();
        }
        let names: Vec<&str> = self.affixes.iter().map(|a| a.name()).collect();
        format!("{} {}", names.join(" "), self.kind.rank()).trim_start().to_owned()
    }
}

/// Which lesser monsters haunt a region, as chances in this order; the rest are skeletons.
fn haunts(zone: Zone) -> [(Foe, f32); 5] {
    let [imp, spider, cultist, goat] = match zone {
        Zone::Hall => [0.28, 0.14, 0.16, 0.14],
        Zone::Crypt => [0.05, 0.22, 0.20, 0.08],
        Zone::Forge => [0.42, 0.06, 0.10, 0.24],
        Zone::Grotto => [0.14, 0.50, 0.08, 0.14],
        Zone::Shrine => [0.20, 0.10, 0.34, 0.16],
        Zone::Frost => [0.05, 0.14, 0.24, 0.10],
        Zone::Crater => [0.12, 0.36, 0.14, 0.18],
        Zone::Throne => [0.30, 0.04, 0.24, 0.24],
        Zone::Bone => [0.08, 0.24, 0.16, 0.08],
        Zone::Coast => [0.10, 0.26, 0.26, 0.06],
        Zone::Glass => [0.24, 0.18, 0.12, 0.26],
        Zone::Sky => [0.34, 0.04, 0.26, 0.16],
        Zone::Heath => [0.12, 0.10, 0.20, 0.24],
        Zone::Mire => [0.10, 0.34, 0.18, 0.12],
        Zone::Chalk => [0.08, 0.14, 0.24, 0.12],
        Zone::Cinder => [0.40, 0.06, 0.18, 0.18],
        Zone::Isle => [0.40, 0.06, 0.18, 0.18],
        Zone::Sand => [0.12, 0.26, 0.22, 0.20],
        Zone::Storm => [0.24, 0.08, 0.30, 0.10],
        Zone::Marrow => [0.06, 0.10, 0.14, 0.16],
        Zone::Library => [0.10, 0.24, 0.40, 0.04],
        Zone::Mine => [0.18, 0.36, 0.08, 0.20],
    };
    // Orcs go everywhere, and like it best out under the sky and by a fire.
    let orc = if zone.wild() || matches!(zone, Zone::Forge | Zone::Crater) { 0.13 } else { 0.08 };
    [(Foe::Imp, imp), (Foe::Spider, spider), (Foe::Cultist, cultist), (Foe::Goatman, goat), (Foe::Orc, orc)]
}

/// How a region stains the monsters that live there.
fn stain(zone: Zone) -> Color {
    match zone {
        Zone::Hall => Color::new(0.92, 0.80, 1.0, 1.0),
        Zone::Crypt => Color::new(0.70, 1.0, 1.0, 1.0),
        Zone::Forge => Color::new(1.0, 0.78, 0.62, 1.0),
        Zone::Grotto => Color::new(0.80, 1.0, 0.70, 1.0),
        Zone::Shrine => Color::new(1.0, 0.70, 0.72, 1.0),
        Zone::Frost => Color::new(0.74, 0.88, 1.0, 1.0),
        Zone::Crater => Color::new(0.88, 0.76, 1.0, 1.0),
        Zone::Throne => Color::new(1.0, 0.70, 0.62, 1.0),
        Zone::Bone => Color::new(1.0, 0.80, 0.74, 1.0),
        Zone::Coast => Color::new(0.68, 0.96, 1.0, 1.0),
        Zone::Glass => Color::new(1.0, 0.90, 0.66, 1.0),
        Zone::Sky => Color::new(0.90, 0.82, 1.0, 1.0),
        Zone::Heath | Zone::Mire | Zone::Chalk | Zone::Cinder | Zone::Marrow => Color::new(0.94, 0.95, 0.98, 1.0),
        Zone::Sand => Color::new(1.0, 0.90, 0.72, 1.0),
        Zone::Storm => Color::new(0.80, 0.86, 1.0, 1.0),
        Zone::Library => Color::new(0.80, 1.0, 0.86, 1.0),
        Zone::Mine | Zone::Isle => Color::new(0.80, 0.90, 1.0, 1.0),
    }
}

/// Life on the first floor. A lesser monster takes three to five blows, an elite 20 to 30 seconds
/// and a boss 60 to 90.
const TRASH_HP: f32 = 140.0;
const ELITE_HP: f32 = 5400.0;
const BOSS_HP: f32 = 21000.0;

/// How much tougher and how much stronger monsters are on a floor than on the first one. Heroes
/// find more in the early Rifts than later on, so the curve is steep at first and then settles.
fn depth(wave: u32) -> (f32, f32) {
    let w = wave as f32 - 1.0;
    (1.0 + 0.95 * w + 0.030 * w * w, 1.0 + 0.26 * w)
}

impl Game {
    /// What the next elite is: the kinds that haunt the land, with skeletons and now and then a brute,
    /// but never the same as either of the last two.
    fn elite_kind(&mut self, zone: Zone) -> Foe {
        let last: Vec<Foe> = self.enemies.iter().rev().filter(|e| e.elite).take(2).map(|e| e.kind).collect();
        let mut pool = haunts(zone).to_vec();
        pool.extend([(Foe::Skeleton, 0.20), (if self.rng.chance(0.5) { Foe::Brute } else { Foe::RiftBrute }, 0.12)]);
        pool.retain(|(k, _)| !last.iter().any(|l| l == k || (l.brute() && k.brute())));
        let mut luck = self.rng.unit() * pool.iter().map(|p| p.1).sum::<f32>();
        pool.iter().find(|p| { luck -= p.1; luck < 0.0 }).map_or(Foe::Skeleton, |p| p.0)
    }

    /// Adds a monster and returns its place in the list.
    pub fn spawn_at(&mut self, pos: Vec2, boss: bool, elite: bool, pack: usize) -> usize {
        let (tough, strong) = depth(self.wave);
        let (more_life, more_harm) = self.peril.foes();
        let (tough, strong) = (tough * more_life, strong * more_harm);
        let (hp, dmg, mut speed, radius) = if boss {
            (BOSS_HP * tough, 12.5 * strong, 95.0, 58.0)
        } else if elite {
            (ELITE_HP * tough, 9.2 * strong, 125.0, 28.0)
        } else {
            (TRASH_HP * tough, 3.8 * strong, self.rng.range(105.0, 155.0), 20.0)
        };
        let zone = self.map.zone_at(pos);
        let mut luck = self.rng.unit();
        // The Golden Mask's trolls take their share first, and the rest is dealt out as ever.
        let share = if boss || elite { 0.0 } else { self.trolls() };
        let troll = luck < share;
        luck = (luck - share) / (1.0 - share);
        let kind = if boss {
            Foe::guard_of(self.floor_seed)
        } else if elite {
            self.elite_kind(zone)
        } else {
            self.map.site.and_then(|s| s.roster()).map_or_else(|| haunts(zone).to_vec(), <[_]>::to_vec)
                .into_iter()
                .find(|&(_, share)| {
                    luck -= share;
                    luck < 0.0
                })
                .map_or(Foe::Skeleton, |(kind, _)| kind)
        };
        let mut affixes = Vec::new();
        if elite {
            let n = if self.wave >= 6 { 2 } else { 1 };
            let mut left = Affix::ALL.to_vec();
            affixes = (0..n).map(|_| left.swap_remove(self.rng.below(left.len()))).collect();
        }
        if affixes.contains(&Affix::Swift) {
            speed *= 1.32;
        }
        let ward = if affixes.contains(&Affix::Warded) { hp * 0.22 } else { 0.0 };
        let tint = match affixes.first() {
            Some(a) => mix(WHITE, a.color(), 0.45),
            None if boss => WHITE,
            None => {
                let (a, b) = (vary(speed), stain(zone));
                Color::new(a.r * b.r, a.g * b.g, a.b * b.b, 1.0)
            }
        };
        let a = self.rng.range(0.0, crate::game::TAU);
        self.enemies.push(Enemy {
            pos: self.map.slide(pos, radius * 0.7), hp, max_hp: hp, speed, damage: dmg, radius, kind,
            elite, boss, affixes, shield: (ward, ward), thief: None, awake: true, pack, rest: vec2(a.cos(), a.sin()), tint,
            locked: false, attack_cd: 0.0, knockback: Vec2::ZERO, slow: 0.0, flash: 0.0, stagger: 0.0,
            vel: Vec2::ZERO, gait: Gait { solid: true, ..Gait::new(vec2(a.cos(), a.sin()), a * 5.0) }, step: pos, think: 0.0, mood: Mood::Chase, special_cd: if boss { 2.0 } else { 1.0 }, affix_cd: 2.0, pattern: 0, aim: Vec2::ZERO, air: 0.0, rise: 0.0, name: None,
            frail: 1.0, struck: (false, false), peril: self.peril,
        });
        let i = self.enemies.len() - 1;
        if troll {
            crate::gold::make_troll(&mut self.enemies[i]);
        }
        i
    }

    /// `n` monsters around a place. Returns where the list of them begins.
    pub fn spawn_group(&mut self, centre: Vec2, n: usize, elite: bool, pack: usize) -> usize {
        let from = self.enemies.len();
        for i in 0..n {
            let spread = 34.0 + 15.0 * n as f32;
            let jitter = vec2(self.rng.range(-spread, spread), self.rng.range(-spread, spread) * 0.8);
            let pos = self.map.trace(self.map.slide(centre, 20.0), centre + jitter, 16.0);
            self.spawn_at(pos, false, elite && i == 0, pack);
        }
        from
    }

    /// A place `lo` to `hi` steps' walk from the hero, out of sight if one can be found.
    pub fn far_place(&mut self, lo: f32, hi: f32) -> Option<Vec2> {
        let (w, h) = self.map.nav_size();
        let mut second = None;
        for _ in 0..160 {
            let i = self.rng.below(w * h);
            if !self.map.is_open(i) {
                continue;
            }
            let p = self.map.cell_mid(i);
            let Some(d) = self.map.trek(&self.flow, p) else { continue };
            if (lo..hi).contains(&d) {
                if !self.map.sight(p, self.player.pos) {
                    return Some(p);
                }
                second = Some(p);
            }
        }
        second
    }
}

fn roll_damage(base: f32, chance: f32) -> (f32, bool) {
    let crit = rand::gen_range(0.0, 1.0) < chance;
    let variance = rand::gen_range(0.85, 1.15);
    (base * variance * if crit { 2.0 } else { 1.0 }, crit)
}

pub fn hurt_enemy(
    e: &mut Enemy, base: f32, crit: f32, from: Vec2, knock: f32,
    texts: &mut Vec<FloatText>, particles: &mut Vec<Particle>,
) {
    // Nothing can brace itself in mid-air.
    let base = if e.air > 4.0 { base * 1.2 } else { base } * e.frail;
    let (dmg, crit) = roll_damage(base, crit);
    e.struck = (true, e.struck.1 || crit);
    e.awake = true;
    e.flash = 0.11;
    let dir = (e.pos - from).normalize_or_zero();
    let spot = e.pos + vec2(rand::gen_range(-12.0, 12.0), -e.radius - 6.0);
    if e.shield.0 > 0.0 {
        // The shield takes the blow, and the push with it.
        e.shield.0 -= dmg;
        FloatText::put(texts, FloatText { pos: spot, text: format!("{}", dmg as i32), life: 0.8, color: Affix::Warded.color() });
        burst(particles, e.pos, Affix::Warded.color(), if e.shield.0 <= 0.0 { 40 } else { 4 }, 240.0);
        return;
    }
    crate::pilot::dealt(dmg.min(e.hp.max(0.0)));
    e.hp -= dmg;
    e.knockback += dir * knock;
    FloatText::put(texts, FloatText { pos: spot, text: format!("{}", dmg as i32), life: 0.62, color: if crit { ORANGE } else { WHITE } });
    burst(particles, e.pos, Color::new(0.8, 0.15, 0.15, 1.0), if crit { 10 } else { 4 }, 160.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many floors at one depth: how often each kind led a pack, and how often each was the Guardian.
    fn census(wave: u32) -> [Vec<(Foe, usize)>; 2] {
        let mut met = [Vec::<(Foe, usize)>::new(), Vec::new()];
        for seed in 0..120u64 {
            let mut g = Game::new(crate::player::CLASSES[0]);
            g.rng = crate::rng::Rng::new(seed);
            g.wave = wave;
            g.place = crate::story::Place::Rift(crate::story::Door::Deep);
            g.lay_floor(seed.wrapping_mul(0x5851_F42D_4C95_7F2D));
            census_of(&mut met, &g);
            // The Guardian comes once the halls are clear.
            g.enemies.clear();
            g.raise_warden();
            census_of(&mut met, &g);
        }
        met
    }

    /// Counts the elites and the Guardians on a floor by their kind.
    fn census_of(met: &mut [Vec<(Foe, usize)>; 2], g: &Game) {
        for e in g.enemies.iter().filter(|e| e.boss || e.elite) {
            let list = &mut met[usize::from(e.boss)];
            match list.iter_mut().find(|(k, _)| *k == e.kind) {
                Some((_, n)) => *n += 1,
                None => list.push((e.kind, 1)),
            }
        }
    }

    #[test]
    fn brutes_are_rare_and_never_guard_a_rift() {
        let [elites, guards] = census(5);
        println!("elites {elites:?}\nguardians {guards:?}");
        assert!(guards.iter().all(|(k, _)| !k.brute()));
        assert_eq!(guards.len(), Foe::GUARDIANS.len(), "every Guardian should turn up");
        let all: usize = elites.iter().map(|(_, n)| n).sum();
        let brutes: usize = elites.iter().filter(|(k, _)| k.brute()).map(|(_, n)| n).sum();
        assert!(brutes * 5 < all, "{brutes} of {all} elites are brutes");
        assert!(elites.len() >= 6);
    }

    #[test]
    fn a_floor_come_back_to_has_the_same_guardian() {
        let mut g = Game::new(crate::player::CLASSES[0]);
        g.wave = 5;
        g.place = crate::story::Place::Rift(crate::story::Door::Deep);
        let mut meet = || {
            g.lay_floor(77);
            g.quest.boss = true;
            g.enemies.clear();
            g.raise_warden();
            g.enemies.iter().find(|e| e.boss).map(|e| e.kind)
        };
        assert_eq!(meet(), meet());
        assert!(meet().is_some());
    }
}
