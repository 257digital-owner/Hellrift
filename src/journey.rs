//! How far a hero has come through the game, as the start menu shows it.

use crate::sites::Site;
use crate::story::{Story, CHAPTERS};

/// Each part of the game: what it is called, how much of it is done, how much there is, and its share of the whole in
/// hundredths.
pub type Part = (&'static str, u32, u32, f32);

pub fn parts(story: &Story, sites: &[u32]) -> [Part; 5] {
    let tale = CHAPTERS.len() as u32 - 1;
    let won = sites.iter().take(Site::ALL.len()).filter(|&&w| w > 0).count() as u32;
    let mask = u32::from(story.golden.min(crate::gold::GRANTED));
    let doors = (story.secrets & 0b111).count_ones();
    [
        ("Story", u32::from(story.chapter).min(tale), tale, 40.0),
        ("Levels", won, Site::ALL.len() as u32, 35.0),
        ("Golden Mask", mask, u32::from(crate::gold::GRANTED), 10.0),
        ("Golden Quests", u32::from(story.errand).min(crate::errands::COUNT), crate::errands::COUNT, 10.0),
        ("Secrets", doors, crate::secrets::DOORS.len() as u32, 5.0),
    ]
}

/// The whole of it in hundredths, rounded down, so that 100 is only ever seen when nothing is left.
pub fn percent(parts: &[Part]) -> u32 {
    if parts.iter().all(|p| p.1 >= p.2) {
        return 100;
    }
    (parts.iter().map(|p| p.3 * p.1 as f32 / p.2.max(1) as f32).sum::<f32>() as u32).min(99)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_hero_has_come_nowhere_and_a_finished_one_all_the_way() {
        let new = Story::default();
        assert_eq!(percent(&parts(&new, &[])), 0);
        let done = Story { chapter: 9, golden: 6, errand: 10, secrets: 7, ..Default::default() };
        let all = vec![1; Site::ALL.len()];
        assert_eq!(percent(&parts(&done, &all)), 100);
        // One level short is not yet the whole.
        assert!(percent(&parts(&done, &all[1..])) < 100);
        assert_eq!(percent(&parts(&Story { chapter: 9, ..Default::default() }, &[])), 40);
    }
}
