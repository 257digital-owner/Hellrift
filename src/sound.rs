//! Sound effects, music and the sound of places. Every file is computed by `tools/sound`.

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;

use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;

use crate::art::unit;
use crate::zones::Zone;

macro_rules! sounds {
    ($($name:ident $volume:literal $gap:literal [$($file:literal)*],)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Sfx { $($name,)* }
        /// For each sound its takes, one of which is chosen whenever it is played so that no two
        /// blows sound quite the same; its volume; and the shortest gap between two plays, so
        /// that a crowd is not a roar of static.
        static EFFECTS: &[(&[&[u8]], f32, f64)] = &[
            $((&[$(include_bytes!(concat!("../assets/sound/", $file, ".ogg"))),*], $volume, $gap),)*
        ];
    };
}

sounds![
    // Weapons through the air, and shots.
    Swing 0.62 0.07 ["swing1" "swing2" "swing3"],
    Heavy 0.72 0.10 ["heavy1" "heavy2" "heavy3"],
    Claw 0.62 0.07 ["claw1" "claw2" "claw3"],
    Flail 0.66 0.09 ["flail1" "flail2" "flail3"],
    Arrow 0.52 0.07 ["arrow1" "arrow2" "arrow3"],
    Orb 0.55 0.07 ["orb1" "orb2" "orb3"],
    Soul 0.58 0.08 ["soul1" "soul2" "soul3"],
    Bolt 0.46 0.09 ["bolt1" "bolt2" "bolt3"],
    // Blows landing.
    Hit 0.60 0.06 ["hit1" "hit2" "hit3" "hit4" "hit5"],
    Crunch 0.70 0.09 ["crunch1" "crunch2" "crunch3" "crunch4"],
    Smash 0.60 0.08 ["smash1" "smash2" "smash3"],
    Bottle 0.74 0.20 ["bottle1" "bottle2" "bottle3"],
    Hurt 0.72 0.26 ["hurt1" "hurt2" "hurt3"],
    // Skills.
    Nova 0.72 0.15 ["nova1" "nova2"],
    Frost 0.74 0.15 ["frost1" "frost2"],
    Holy 0.72 0.15 ["holy1" "holy2"],
    Blood 0.72 0.15 ["blood1" "blood2"],
    Dash 0.66 0.10 ["dash1" "dash2" "dash3"],
    Volley 0.62 0.15 ["volley1" "volley2"],
    Slam 0.82 0.14 ["slam1" "slam2" "slam3"],
    Ultimate 0.85 0.50 ["ultimate"],
    // The dying.
    Bones 0.60 0.09 ["bones1" "bones2" "bones3"],
    Imp 0.50 0.11 ["imp1" "imp2" "imp3"],
    Bug 0.50 0.11 ["bug1" "bug2"],
    Beast 0.55 0.13 ["beast1" "beast2" "beast3"],
    Brute 0.68 0.16 ["brute1" "brute2" "brute3"],
    Cultist 0.55 0.12 ["cult1" "cult2" "cult3"],
    Roar 0.90 1.00 ["roar1" "roar2"],
    Fallen 0.90 1.00 ["fallen"],
    Thunder 0.62 4.00 ["thunder1" "thunder2"],
    // Fortune.
    Gold 0.60 0.07 ["gold1" "gold2" "gold3" "gold4"],
    Rare 0.62 0.20 ["rare"],
    Legendary 0.80 0.30 ["legendary"],
    Level 0.80 0.30 ["level"],
    Quest 0.72 0.30 ["quest"],
    Gem 0.72 0.10 ["gem"],
    Equip 0.66 0.08 ["equip1" "equip2"],
    Potion 0.70 0.20 ["potion"],
    Bless 0.74 0.25 ["bless"],
    Gate 0.80 0.60 ["gate"],
    Click 0.50 0.05 ["click1" "click2"],
    // Feet.
    StepStone 0.16 0.10 ["stone1" "stone2" "stone3" "stone4" "stone5"],
    StepWet 0.16 0.10 ["wet1" "wet2" "wet3" "wet4"],
    StepIron 0.16 0.10 ["iron1" "iron2" "iron3" "iron4"],
    StepSoft 0.16 0.10 ["soft1" "soft2" "soft3" "soft4"],
];

impl Sfx {
    /// A footfall on the floor of a region.
    pub fn step(zone: Zone) -> Self {
        match zone {
            Zone::Hall | Zone::Shrine | Zone::Frost | Zone::Throne | Zone::Bone | Zone::Glass | Zone::Sky | Zone::Chalk | Zone::Cinder | Zone::Sand | Zone::Marrow | Zone::Mine | Zone::Isle => Sfx::StepStone,
            Zone::Crypt | Zone::Coast | Zone::Storm | Zone::Library => Sfx::StepWet,
            Zone::Forge => Sfx::StepIron,
            Zone::Crater => Sfx::StepSoft,
            Zone::Grotto | Zone::Heath | Zone::Mire => Sfx::StepSoft,
        }
    }
    /// The great moments, for which the music steps back.
    fn grand(self) -> bool {
        matches!(self, Sfx::Ultimate | Sfx::Roar | Sfx::Fallen | Sfx::Legendary | Sfx::Level | Sfx::Gate)
    }
}

/// What can go on and on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Loop {
    Theme,
    Town,
    Wilds,
    /// Drums and bows, bar for bar the same length as `Wilds`, for laying over it.
    Battle,
    Boss,
    Companions,
    InHall,
    InCrypt,
    InForge,
    InGrotto,
    InShrine,
    InTown,
}

macro_rules! loops {
    ($($file:literal)*) => { [$(include_bytes!(concat!("../assets/sound/", $file, ".ogg")) as &[u8]),*] };
}
static LOOPS: [&[u8]; 12] = loops!["theme" "town" "wilds" "battle" "boss" "companions" "in_hall" "in_crypt" "in_forge" "in_grotto" "in_shrine" "in_town"];

const MUSIC: f32 = 0.62;
const PLACES: f32 = 0.85;

/// Where the game is, as far as the ear is concerned.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scene {
    Menu,
    Town,
    /// Behind the Companion's Gate.
    Lobby,
    /// Out among monsters. `heat` is 1 in the thick of a fight and 0 far from one.
    Wilds { zone: Zone, heat: f32 },
    Boss(Zone),
    Silence,
}

impl Scene {
    /// How loud a loop belongs in this scene, from 0 to 1.
    fn wants(self, l: Loop) -> f32 {
        let home = |zone| match zone {
            Zone::Hall | Zone::Crater | Zone::Glass | Zone::Sky => Loop::InHall,
            Zone::Crypt | Zone::Frost | Zone::Coast | Zone::Storm | Zone::Library => Loop::InCrypt,
            Zone::Forge | Zone::Throne => Loop::InForge,
            Zone::Grotto => Loop::InGrotto,
            Zone::Shrine | Zone::Bone => Loop::InShrine,
            Zone::Mire | Zone::Heath | Zone::Chalk | Zone::Marrow | Zone::Mine | Zone::Isle | Zone::Sand => Loop::InGrotto,
            Zone::Cinder => Loop::InForge,
        };
        let on = |yes: bool| f32::from(u8::from(yes));
        match self {
            Scene::Silence => 0.0,
            Scene::Menu => on(l == Loop::Theme),
            Scene::Town => on(l == Loop::Town || l == Loop::InTown),
            Scene::Lobby => on(l == Loop::Companions || l == Loop::InHall),
            Scene::Wilds { zone, heat } => match l {
                Loop::Wilds => 1.0,
                Loop::Battle => heat,
                _ => on(l == home(zone)),
            },
            Scene::Boss(zone) => if l == Loop::Boss { 1.0 } else { 0.5 * on(l == home(zone)) },
        }
    }
}

const ALL_LOOPS: [Loop; 12] = [
    Loop::Theme, Loop::Town, Loop::Wilds, Loop::Battle, Loop::Boss, Loop::Companions,
    Loop::InHall, Loop::InCrypt, Loop::InForge, Loop::InGrotto, Loop::InShrine, Loop::InTown,
];

/// What the player wants to hear.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hear {
    #[default]
    All,
    Effects,
    Nothing,
}

impl Hear {
    pub fn from_save(n: u8) -> Self {
        match n {
            1 => Hear::Effects,
            2 => Hear::Nothing,
            _ => Hear::All,
        }
    }
    pub fn next(self) -> Self {
        match self {
            Hear::All => Hear::Effects,
            Hear::Effects => Hear::Nothing,
            Hear::Nothing => Hear::All,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Hear::All => "SOUND: ON",
            Hear::Effects => "SOUND: NO MUSIC",
            Hear::Nothing => "SOUND: OFF",
        }
    }
}

/// A file on its way to being a sound, or nothing if it cannot be read.
type File = Pin<Box<dyn Future<Output = Option<Sound>>>>;

/// Everything being decoded, a few files at a time.
pub struct Loading {
    waiting: Vec<(usize, &'static [u8])>,
    busy: Vec<(usize, File)>,
    done: Vec<Option<Sound>>,
    all: usize,
    /// Frames since anything was last finished.
    stuck: u32,
}

impl Loading {
    /// More at once than this has crashed some phones.
    const AT_ONCE: usize = 6;
    /// A browser that cannot read a file never says so; after this long the game goes on without.
    const PATIENCE: u32 = 480;

    pub fn new() -> Self {
        let files = EFFECTS.iter().flat_map(|e| e.0.iter().copied()).chain(LOOPS);
        let mut waiting: Vec<_> = files.enumerate().collect();
        waiting.reverse();
        let all = waiting.len();
        Self { waiting, busy: Vec::new(), done: (0..all).map(|_| None).collect(), all, stuck: 0 }
    }

    /// Goes on for one frame. Returns the share that is done.
    pub async fn step(&mut self) -> f32 {
        while self.busy.len() < Self::AT_ONCE {
            let Some((i, bytes)) = self.waiting.pop() else { break };
            self.busy.push((i, Box::pin(async move { load_sound_from_bytes(bytes).await.ok() })));
        }
        let (busy, done, stuck) = (&mut self.busy, &mut self.done, &mut self.stuck);
        *stuck += 1;
        std::future::poll_fn(|cx| {
            busy.retain_mut(|(i, file)| match file.as_mut().poll(cx) {
                Poll::Ready(sound) => {
                    done[*i] = sound;
                    *stuck = 0;
                    false
                }
                Poll::Pending => true,
            });
            Poll::Ready(())
        })
        .await;
        if self.stuck > Self::PATIENCE {
            self.waiting.clear();
            self.busy.clear();
        }
        1.0 - (self.waiting.len() + self.busy.len()) as f32 / self.all as f32
    }
}

struct Voice {
    sound: Option<Sound>,
    now: f32,
    /// The volume last told to the machine, or nothing while it is silent.
    told: Option<f32>,
}

pub struct Audio {
    /// The takes of each effect, when it was last heard, and which take that was.
    effects: Vec<(Vec<Sound>, f64, usize)>,
    voices: Vec<Voice>,
    pub hear: Hear,
    /// How far the music has stepped back.
    hush: f32,
    count: u32,
}

impl Audio {
    pub fn new(loading: Loading, hear: Hear) -> Self {
        let mut sounds = loading.done.into_iter();
        let effects = EFFECTS.iter().map(|e| (sounds.by_ref().take(e.0.len()).flatten().collect(), -1.0, 0)).collect();
        let voices = sounds.map(|sound| Voice { sound, now: 0.0, told: None }).collect();
        Self { effects, voices, hear, hush: 0.0, count: 0 }
    }

    pub fn play(&mut self, which: Sfx) {
        let now = get_time();
        let (_, volume, gap) = EFFECTS[which as usize];
        let (takes, last, take) = &mut self.effects[which as usize];
        if self.hear == Hear::Nothing || takes.is_empty() || now - *last < gap {
            return;
        }
        *last = now;
        self.count = self.count.wrapping_add(1);
        // Any take but the one just heard, now a little louder and now a little softer.
        let n = takes.len();
        if n > 1 {
            *take = (*take + 1 + (unit(self.count, 1) * (n - 1) as f32) as usize % (n - 1)) % n;
        }
        play_sound(&takes[*take], PlaySoundParams { looped: false, volume: volume * (0.86 + 0.20 * unit(self.count, 2)) });
        if which.grand() {
            self.hush = 1.0;
        }
    }

    /// Call every frame with where the game is; music and places fade into each other.
    pub fn listen(&mut self, scene: Scene, quiet: bool, dt: f32) {
        self.hush = (self.hush - dt * 0.8).max(0.0);
        for (l, voice) in ALL_LOOPS.into_iter().zip(&mut self.voices) {
            let Some(sound) = &voice.sound else { continue };
            let music = (l as usize) < Loop::InHall as usize;
            let allowed = match self.hear {
                Hear::All => true,
                Hear::Effects => !music,
                Hear::Nothing => false,
            };
            let want = scene.wants(l);
            let loud = if music { MUSIC * (1.0 - 0.45 * self.hush.min(1.0)) } else { PLACES } * if quiet { 0.38 } else { 1.0 };
            let goal = if allowed { want * loud } else { 0.0 };
            // Drums come up quickly and die away slowly.
            let pace = if goal > voice.now { if l == Loop::Battle { 2.4 } else { 1.6 } } else if l == Loop::Battle { 0.55 } else { 2.0 };
            voice.now += (goal - voice.now) * (1.0 - (-dt * pace).exp());
            // The battle runs along unheard under the wilds, or the two would not be in step.
            let needed = allowed && (want > 0.0 || (l == Loop::Battle && matches!(scene, Scene::Wilds { .. })));
            match voice.told {
                None if needed => {
                    voice.now = voice.now.max(0.0);
                    play_sound(sound, PlaySoundParams { looped: true, volume: voice.now });
                    voice.told = Some(voice.now);
                }
                Some(_) if !needed && voice.now < 0.006 => {
                    stop_sound(sound);
                    voice.told = None;
                    voice.now = 0.0;
                }
                Some(told) if (told - voice.now).abs() > 0.004 => {
                    set_sound_volume(sound, voice.now);
                    voice.told = Some(voice.now);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_a_sound() {
        for (takes, volume, gap) in EFFECTS {
            assert!(!takes.is_empty() && (0.0..=1.0).contains(volume) && *gap > 0.0);
            assert!(takes.iter().all(|t| t.starts_with(b"OggS")));
        }
        assert!(LOOPS.iter().all(|l| l.starts_with(b"OggS")));
    }

    #[test]
    fn every_scene_has_its_own_music() {
        let wilds = Scene::Wilds { zone: Zone::Crypt, heat: 0.5 };
        assert_eq!(wilds.wants(Loop::Battle), 0.5);
        assert_eq!((wilds.wants(Loop::InCrypt), wilds.wants(Loop::InForge)), (1.0, 0.0));
        for scene in [Scene::Menu, Scene::Town, Scene::Lobby, wilds, Scene::Boss(Zone::Forge)] {
            let tunes = ALL_LOOPS[..6].iter().filter(|l| **l != Loop::Battle && scene.wants(**l) > 0.0).count();
            assert_eq!(tunes, 1, "{scene:?}");
        }
        assert!(ALL_LOOPS.iter().all(|l| Scene::Silence.wants(*l) == 0.0));
    }
}
