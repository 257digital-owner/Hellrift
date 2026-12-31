//! How far the game has been taken, as the start menu shows it. Every quest and task there is to finish is counted here.

use crate::save::Hero;
use crate::sites::Site;
use crate::story::{Story, CHAPTERS};

/// Each part of the game: what it is called, how much of it is done, how much there is, and its share of the whole.
pub type Part = (&'static str, u32, u32, f32);

/// The level at which a hero counts towards the whole.
const RAISED: u32 = 10;
/// The Rift has no bottom: its Guardians are counted every fifth floor, down to where the last peril opens.
const GUARDIANS: u32 = 4;
/// The maps behind the Companion's Gate, then those behind the Oblivion Gate, Malachor's last.
pub const ROADS: u32 = crate::map::lands::MAPS as u32;
/// The Reach's altars, treasure vaults, and waystones beyond the town's own.
const ALTARS: u32 = 3;
const VAULTS: u32 = 4;
const WAYSTONES: u32 = 4;

/// How many of the five lands of the tale have been won.
pub fn story_lands(story: &Story) -> u32 {
    (crate::map::lands::MAPS..crate::map::lands::ISLE).filter(|n| story.roads & (1 << n) != 0).count() as u32
}

/// One hero's own way through it. `depth` is the floor of the Rift they have reached.
pub fn parts(story: &Story, sites: &[u32], depth: u32) -> Vec<Part> {
    let tale = CHAPTERS.len() as u32 - 1;
    let won = sites.iter().take(Site::ALL.len()).filter(|&&w| w > 0).count() as u32;
    let mask = u32::from(story.golden.min(crate::gold::GRANTED));
    let quests = u32::from(story.errand).min(crate::errands::COUNT);
    let roads = (story.roads & ((1 << ROADS) - 1)).count_ones();
    let guardians = (depth.saturating_sub(1) / 5).max(u32::from(story.fifth_rift)).min(GUARDIANS);
    let count = |n: u32, is: &dyn Fn(usize) -> bool| (0..n as usize).filter(|&i| is(i)).count() as u32;
    let altars = count(ALTARS, &|i| story.altar_done(i));
    let vaults = count(VAULTS, &|i| story.chest_open(i));
    let stones = count(WAYSTONES, &|i| story.stone_woken(i + 1));
    // The three hidden rooms, and the isle.
    let doors = (story.secrets & 0b111).count_ones() + (story.roads >> crate::map::lands::ISLE & 1);
    vec![
        // Every chapter of all four acts.
        ("Chapters", u32::from(story.chapter).min(tale), tale, 36.0),
        ("Story lands", story_lands(story), 5, 8.0),
        ("Levels", won, Site::ALL.len() as u32, 25.0),
        ("Gate maps", roads, ROADS, 12.0),
        ("Rift Guardians", guardians, GUARDIANS, 8.0),
        ("Golden Mask", mask, u32::from(crate::gold::GRANTED), 6.0),
        ("Golden Quests", quests, crate::errands::COUNT, 5.0),
        ("Storm Quests", u32::from(story.storm).min(crate::errands::STORMS), crate::errands::STORMS, 3.0),
        ("Duce's Quests", u32::from(story.duce).min(crate::errands::DUCES), crate::errands::DUCES, 2.0),
        // Its altars, vaults and waystones.
        ("The Reach", altars + vaults + stones, ALTARS + VAULTS + WAYSTONES, 7.0),
        ("Secrets", doors, crate::secrets::DOORS.len() as u32 + 1, 4.0),
    ]
}

/// The whole game, as far as all the heroes together have taken it, and how many of the twelve have been raised to a
/// level worth the name. What is opened or won adds up between heroes; a tale told in order counts its furthest.
pub fn whole(heroes: &[Hero]) -> Vec<Part> {
    let mut story = Story::default();
    let mut sites = vec![0; Site::ALL.len()];
    let mut depth = 0;
    for h in heroes {
        let s = &h.story;
        story.chapter = story.chapter.max(s.chapter);
        story.golden = story.golden.max(s.golden);
        story.errand = story.errand.max(s.errand);
        story.storm = story.storm.max(s.storm);
        story.duce = story.duce.max(s.duce);
        story.done |= s.done;
        story.secrets |= s.secrets;
        story.roads |= s.roads;
        story.fifth_rift |= s.fifth_rift;
        depth = depth.max(h.rift);
        for (best, &won) in sites.iter_mut().zip(&h.sites) {
            *best = (*best).max(won);
        }
    }
    let mut all = parts(&story, &sites, depth);
    // The Golden Mask is what all of it is for, and not part of it; nor are Duce The Maker and Dea O'Duble, whose quests are.
    let classes = &crate::player::CLASSES[..12];
    let raised = classes.iter().filter(|&&c| heroes.iter().any(|h| h.class == c && h.level >= RAISED)).count();
    all.push(("Heroes", raised as u32, classes.len() as u32, 4.0));
    all
}

/// Whether the Golden Mask may be worn: once any hero has felled Malachor, at the end of the Oblivion Gate.
pub fn mask_earned(heroes: &[Hero]) -> bool {
    heroes.iter().any(|h| h.class == crate::player::Class::Mask) || heroes.iter().any(|h| h.story.isle_open())
}

/// Whether El Figre may be played: once any hero has finished the Oblivion Gate, by felling Malachor at its end.
pub fn figre_earned(heroes: &[Hero]) -> bool {
    heroes.iter().any(|h| h.class == crate::player::Class::Figre || h.story.isle_open())
}

/// Whether Dea O'Duble may be played: once any hero has done all of his storm quests.
pub fn dea_earned(heroes: &[Hero]) -> bool {
    heroes.iter().any(|h| h.class == crate::player::Class::Dea || u32::from(h.story.storm) >= crate::errands::STORMS)
}

/// Whether Duce The Maker may be played: once any hero has done all of his quests.
pub fn duce_earned(heroes: &[Hero]) -> bool {
    heroes.iter().any(|h| h.class == crate::player::Class::Duce || u32::from(h.story.duce) >= crate::errands::DUCES)
}

/// The whole of it in hundredths, rounded down, so that 100 is only ever seen when nothing is left.
pub fn percent(parts: &[Part]) -> u32 {
    if parts.iter().all(|p| p.1 >= p.2) {
        return 100;
    }
    let whole: f32 = parts.iter().map(|p| p.3).sum();
    let done: f32 = parts.iter().map(|p| p.3 * p.1 as f32 / p.2.max(1) as f32).sum();
    ((done * 100.0 / whole) as u32).min(99)
}

#[cfg(test)]
mod tests {
    use macroquad::prelude::vec2;
    use super::*;

    #[test]
    fn felling_malachor_is_what_unlocks_the_golden_mask() {
        let mut g = crate::game::Game::new(crate::player::Class::Monk);
        g.story.roads = 0b11_1111_1111;
        assert!(!mask_earned(&[]) && !g.story.isle_open());
        g.story.roads |= 1 << crate::map::lands::FORTRESS;
        assert!(g.story.isle_open());
        g.enter_reach(None);
        g.enter_rift(crate::story::Door::Region(crate::map::lands::FORTRESS));
        g.story.roads = 0;
        (g.enemies, g.quest.toll) = (Vec::new(), g.quest.whole());
        g.raise_warden();
        assert!(g.banner.contains("MALACHOR"));
        g.pay_toll(1.0, true);
        assert!(g.banner.contains("GOLDEN MASK IS UNLOCKED") && g.story.isle_open());
    }

    #[test]
    fn a_new_hero_has_come_nowhere_and_a_finished_one_all_the_way() {
        let new = Story::default();
        assert_eq!(percent(&parts(&new, &[], 1)), 0);
        assert_eq!(percent(&whole(&[])), 0);
        let mut done = Story { chapter: 37, golden: 6, errand: 10, storm: 6, duce: 5, secrets: 7, roads: 0x1ffff, ..Default::default() };
        for i in 0..4 {
            done.open_chest(i);
            done.wake_stone(i + 1);
        }
        (0..3).for_each(|i| done.cleanse(i));
        let all = vec![1; Site::ALL.len()];
        assert_eq!(percent(&parts(&done, &all, 21)), 100);
        // One level, or one Guardian, short is not yet the whole.
        assert!(percent(&parts(&done, &all[1..], 21)) < 100);
        assert!(percent(&parts(&done, &all, 20)) < 100);
    }

    #[test]
    fn el_figre_steps_out_after_the_golden_gate_and_is_earned_by_the_oblivion() {
        use crate::story::Who;
        let mut g = crate::game::Game::new(crate::player::Class::Monk);
        g.enter_reach(None);
        assert!(!g.map.who.contains(&Who::Figre) && !g.story.figre_came && !figre_earned(&[]));
        g.story.golden = crate::gold::GRANTED;
        g.enter_reach(None);
        assert!(g.story.figre_came && g.pending_talk.is_some_and(|t| t.1 == crate::story::FIGRE_ARRIVES));
        let at = g.map.folk[g.map.who.iter().position(|&w| w == Who::Figre).expect("he is in town")];
        assert!(g.map.free(at + vec2(0.0, 60.0)) > 30.0, "he can be walked up to");
        assert!(g.map.portals.iter().all(|p| p.0.distance(at) > 140.0), "clear of every gate");
        assert!(g.map.folk.iter().filter(|f| f.distance(at) < 120.0).count() == 1, "clear of the others");
        assert!(!g.story.isle_open());
        g.story.roads |= 1 << crate::map::lands::FORTRESS;
        assert!(g.story.isle_open() && figre_earned(&[g.to_save()]) );
    }
}
