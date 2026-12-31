# HELLRIFT: remaster prep

Status as of 31 December 2026. Nothing in the assets has been changed or removed. This document is a snapshot to start the remaster from.

## Where the code is

- Repo: `257digital-owner/Hellrift`, on `main`.
- The three new story lands are in play, each as the last side quest of one giver: The Whispering Pines (Golden Quest 6 of 6), The Saltwatch Cliffs (Storm Quest 4 of 4) and The Drowned Depths (Duce's Quest 3 of 3).
- Dea O'Duble can be played once all four storm quests are done. He is the fifteenth hero.
- El Figre The Annunaki is the sixteenth hero, playable once Malachor has fallen. He stands in town from the time the Golden Gate is entered. His Fatal Blow is the Star Bomb.
- The Star Rift behind him is locked. What unlocks it, and what lies past it, are not decided.
- The three new lands are walked alone: `server/lands.json` is unchanged, and online play still uses the original 17 lands (`SHARED` in `src/map_lands.rs`).
- Last full test run: 156 passed, with 3 known local-only failures.

## Assets

The folder `assets/maps/story_art/` holds the art for the three new story lands and some raw sheets. It has duplicates, and they're kept on purpose:

- `pines_walls.png` and `pines_wall.png`, `saltwatch_walls.png` and `saltwatch_wall.png`: the wall pictures appear twice, with different sources.
- `batch3_*.png`: the nine raw files from the last pack, with their sender IDs kept.
- Clean land art: `story_pines.jpg`, `story_saltwatch.jpg` and `story_drowned.jpg` in `assets/maps/`.

The packs for the other maps are not started. The handoff file lists them: 7 maps need flooring, walls and atmosphere, and 34 need walls and atmosphere.

## Open items

1. The bosses of the new lands are stand-ins: the Ancient Treant has the Rift Brute's shape, The Drowned King has the Drowned God's, and the Saltwatch Cliffs has an unnamed Valkyrie.
2. Dea O'Duble fights with the Stormcaller's four skills and evolves under existing names, until he is given his own.
3. Saltwatch Cliffs still needs a sea-mist atmosphere.
4. The 41 remaining map packs.
5. Screenshots for each map, with a prompt for each.
6. El Figre's model was built from one front view, so his back is made up. Side and back views would improve him in a remaster.

- Earned heroes (Mask, Duce, Dea, Figre, shown as Father Annunaki) are level-40 Gods (`Player::ascend`, evolve.rs): own look, no LOOK tab, own four skills and Fatal Blow. New skill kinds: Hush, Pull, Chain, Rain.
- Quests on realm maps give the map a second name, another way in and a coloured light (`again` in errands.rs).

- Weapons temper to +20 (other gear +10). Six earned powers in src/powers.rs, listed on the bag POWERS tab; nothing new is saved.
- Campaign levels: each has its own floor plan (`SHAPES` in src/map_sites.rs, a 3x3 grid; Cathedral keeps the first shape). Art unchanged. Quests still revisit realm maps.
