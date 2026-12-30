//! What the Golden Mask knows: ask him for a hint and he names something still to be found, and where it is. Asked again,
//! he names the next.

use crate::game::Game;
use crate::gold::GRANTED;
use crate::story::{Line, Who, CHAPTERS};

macro_rules! says {
    ($($text:literal),+) => { &[$((Who::Mask, $text)),+] };
}

/// The way on through the tale, one for each chapter.
const TALE: [&[Line]; 9] = [
    says!("The tale begins with Captain Maren. She stands by the circle in the middle of Lastlight."),
    says!("The restless dead are in the Drowned March, north-west of the town walls. Thin them out."),
    says!("The Toll Collector waits at the furthest corner of the Drowned March, north-west."),
    says!("Ysolde needs venom sacs. What lives in the Rotwood carries them, south-west."),
    says!("Mother Skitter's nest is in the far south-western corner of the Rotwood."),
    says!("The third seal went down into the furnaces. The Furnace Gate stands in the Cinderlands, north-east."),
    says!("Three altars stand on the Red Moor, south-east. Cleanse them all."),
    says!("The Red Prophet preaches from the far south-eastern corner of the Red Moor. He holds the last seal."),
    says!("You have all four seals. Take them to Captain Maren, by the circle in Lastlight.")
];

impl Game {
    /// Everything still to be found, in the order it is best looked for.
    fn still_hidden(&self) -> Vec<&'static [Line]> {
        let s = &self.story;
        let part = |name: &str| crate::journey::parts(s, &self.sites_won, self.depth).iter().any(|p| p.0 == name && p.1 < p.2);
        let mut out: Vec<&'static [Line]> = Vec::new();
        let mut add = |hidden: bool, says: &'static [Line]| {
            if hidden {
                out.push(says);
            }
        };
        add((1..GRANTED).contains(&s.golden), says!("My riddles come first. Follow the golden arrow at your feet. Silence, then dawn, then friendship."));
        let tale = usize::from(s.chapter);
        if tale < CHAPTERS.len() - 1 {
            add(true, TALE.get(tale).copied().unwrap_or_else(|| crate::realm::hint_lines(tale, Who::Mask)));
        }
        let fifth = s.fifth_defeated || s.fifth_rift;
        add(!fifth, says!("Win five levels behind the Pilgrim's Gate, or go down the Deep Gate past its fifth floor. Then the Oblivion Gate opens, and my Golden Quests with it."));
        add(fifth && s.golden < GRANTED, says!("My Golden Quests wait behind my riddles. Finish those first."));
        add(fifth && part("Golden Quests"), says!("There are Golden Quests left. Speak to me and I will send you. Clear the halls and slay the Guardian, or the quest is not done."));
        add(part("Storm Quests"), says!("Dea O'Duble has storm quests. He stands north-east of the circle in Lastlight, before the Oblivion Gate."));
        add(part("Levels"), says!("There are levels left behind the Pilgrim's Gate. Each opens when the one before it is won."));
        add(fifth && part("Gate maps"), says!("There are gate maps left. Five lie behind the Companion's Gate, and the rest behind the Oblivion Gate, north-east of the circle. Each is sealed until the Guardian before it falls, and Malachor stands at the end."));
        add(part("Rift Guardians"), says!("Rift Guardians stand on every fifth floor under the Deep Gate, north-west in Lastlight. Go down past the twentieth."));
        add(part("Secrets"), says!("Some shelves in Lastlight are doors. Walk along the north wall, look for a thin blue light under one, and stand before it. One stays shut until the tale is nearly told."));
        add((0..3).any(|i| !s.altar_done(i)), says!("The three altars are on the Red Moor, south-east of Lastlight."));
        add((0..4).any(|i| !s.chest_open(i)), says!("Four treasure vaults lie in the lands around Lastlight. Open each and beat what guards it."));
        add((1..5).any(|i| !s.stone_woken(i)), says!("Each of the four lands has a waystone. Walk up to it and it wakes. Then the map will carry you there."));
        out
    }

    /// He tells the hero of one of them, and of the next when asked again.
    pub fn give_hint(&mut self) {
        let left = self.still_hidden();
        let says = match left.len() {
            0 => says!("Nothing is hidden from you any more. Raise the other heroes, and see it all with their eyes."),
            n => left[self.hunt.hints % n],
        };
        self.hunt.hints += 1;
        self.open_talk(says, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Class;

    #[test]
    fn he_always_knows_what_is_left_and_never_says_what_is_done() {
        let mut g = Game::new(Class::Monk);
        g.enter_reach(None);
        g.story.golden = 1;
        let first = g.still_hidden();
        assert!(first.len() > 6 && first[0][0].1.contains("riddles"));
        g.give_hint();
        assert!(g.talk.as_ref().is_some_and(|t| t.lines[0].0 == Who::Mask));
        g.talk = None;
        g.give_hint();
        assert_eq!(g.talk.as_ref().expect("he speaks").lines, first[1], "the next one when asked again");
        // With everything done there is nothing left to say.
        g.story.chapter = 37;
        (g.story.golden, g.story.errand, g.story.storm, g.story.secrets, g.story.roads) = (6, 10, 6, 7, u32::MAX);
        (g.story.fifth_rift, g.depth, g.sites_won) = (true, 21, vec![1; crate::sites::Site::ALL.len()]);
        g.story.done = u32::MAX;
        assert!(g.still_hidden().is_empty());
    }
}
