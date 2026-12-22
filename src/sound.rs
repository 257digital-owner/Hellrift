//! Sound effects and music. Every file is synthesised by `tools/sound`.

use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Swing, Heavy, Hit, Crunch, Bolt, Nova, Dash, Volley, Slam, Ultimate, Potion, Gold,
    Legendary, Level, Hurt, Death1, Death2, Death3, Roar, Smash, Fallen, Click,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tune {
    Theme,
    Dungeon,
    Boss,
}

/// File, volume, and the shortest gap between two plays, so a crowd is not a roar of static.
macro_rules! sounds {
    ($($file:literal $volume:literal $gap:literal,)*) => {
        [$((include_bytes!(concat!("../assets/sound/", $file, ".wav")) as &[u8], $volume, $gap),)*]
    };
}
const EFFECTS: [(&[u8], f32, f64); 22] = sounds![
    "swing" 0.55 0.08, "heavy" 0.70 0.10, "hit" 0.60 0.07, "crunch" 0.70 0.10, "bolt" 0.55 0.08,
    "nova" 0.75 0.15, "dash" 0.70 0.10, "volley" 0.60 0.15, "slam" 0.85 0.15, "ultimate" 0.90 0.50,
    "potion" 0.70 0.20, "gold" 0.55 0.09, "legendary" 0.80 0.30, "level" 0.80 0.30, "hurt" 0.65 0.28,
    "death1" 0.42 0.11, "death2" 0.42 0.11, "death3" 0.42 0.11, "roar" 0.95 1.00, "smash" 0.60 0.08,
    "fallen" 0.90 1.00, "click" 0.60 0.05,
];
const TUNES: [&[u8]; 3] = [
    include_bytes!("../assets/sound/theme.wav"),
    include_bytes!("../assets/sound/dungeon.wav"),
    include_bytes!("../assets/sound/boss.wav"),
];
const MUSIC: f32 = 0.50;

pub struct Audio {
    effects: Vec<(Sound, f32, f64, f64)>,
    tunes: Vec<Sound>,
    playing: Option<Tune>,
    level: f32,
    pub muted: bool,
}

impl Audio {
    /// Loads everything. A sound that fails to load is an error in the build, not the player's machine.
    pub async fn new() -> Self {
        let mut effects = Vec::new();
        for (bytes, volume, gap) in EFFECTS {
            let sound = load_sound_from_bytes(bytes).await.expect("a sound effect is damaged");
            effects.push((sound, volume, gap, -1.0));
        }
        let mut tunes = Vec::new();
        for bytes in TUNES {
            tunes.push(load_sound_from_bytes(bytes).await.expect("a music file is damaged"));
        }
        Self { effects, tunes, playing: None, level: 0.0, muted: false }
    }

    pub fn play(&mut self, which: Sfx) {
        let now = get_time();
        let (sound, volume, gap, last) = &mut self.effects[which as usize];
        if self.muted || now - *last < *gap {
            return;
        }
        *last = now;
        play_sound(sound, PlaySoundParams { looped: false, volume: *volume });
    }

    /// Call every frame with what should be playing; it only acts on a change.
    pub fn music(&mut self, want: Option<Tune>, quiet: bool) {
        let level = if self.muted { 0.0 } else if quiet { MUSIC * 0.35 } else { MUSIC };
        if self.playing != want {
            if let Some(old) = self.playing {
                stop_sound(&self.tunes[old as usize]);
            }
            if let Some(new) = want {
                play_sound(&self.tunes[new as usize], PlaySoundParams { looped: true, volume: level });
            }
            self.playing = want;
            self.level = level;
        } else if let (Some(now), true) = (self.playing, level != self.level) {
            set_sound_volume(&self.tunes[now as usize], level);
            self.level = level;
        }
    }
}
