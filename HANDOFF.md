# HELLRIFT handoff (read first)

Plan: owner's "overall game enhancement" master prompt (skill hellrift-overall-enhancement). Next phase after it: sound effect remastering.

## Done, 31 Dec 2026 (El Figre The Annunaki)
- Townsman `Who::Figre`: in town once `story.golden >= GRANTED` (Golden Gate entered), at `gold::FIGRE`; first time home he steps out of the Star Rift (`story.figre_came`, `realm_ui::star_rift`).
- The Star Rift is scenery and says it is locked. The owner has not decided what unlocks it; do not invent it.
- Class::Figre: unlocked by `journey::figre_earned` (Malachor felled). Aegisborn's skills; Fatal Blow is the Star Bomb (fatal.rs, fx.rs StarFall/StarBomb; same damage and reach as other Fatal Blows).
- Model: tools/sculpt/figre.py, from the standing pose of the owner's sprite sheet (page made by enlarging it six times). The face is the painted figure's, not the portrait card's photo.

## Done, 30 Dec 2026 (new quest lands, Dea playable)
- Lands 17-19 (`PINES`, `SALTWATCH`, `DROWNED`) are the last Golden, storm and Duce quest. `SHARED` is what co-op and `server/lands.json` cover; `EVERY` is all lands.
- Class::Dea: unlocked by `journey::dea_earned` (all storm quests). Stormcaller's skills; the townsfolk figure; 3D entry in proto3d/src/heroes.rs.
- Stand-in bosses: RiftBrute (Ancient Treant), Valkyrie (cliffs, unnamed), Vesskar (The Drowned King).

## Done, 30 Dec 2026 (first slice, test route A)
- Grotto floor: inlaid border tiles replaced by plain stone (they read as seam lines). Files: assets/tiles/grotto*.jpg
- Grotto colour: greyer floor, less green ambient and lamp light (zones.rs, dungeon.rs)
- Guide chevrons laid out on the floor in ground perspective (hud.rs)
- Heroes: contact shadow, colour pool, four-part ground ring, smaller and fainter during a roll (adorn::footing, scene.rs)
- Wizard: flame light on floor and surroundings; blue/violet body shell, brighter in a fight (scene.rs, gpu.rs HALO, actors.rs hero_shell)

## Done, 30 Dec 2026 (second slice)
- draw_void: nothing past the floor is black any more (scene.rs)

## Not done
- Black void past the floor: fixed by a zone-coloured haze drawn behind the world (scene.rs draw_void). Dark teal now, not black. Still dark: a lighter far edge could come later.
- World beyond the map, atmosphere system, boss atmosphere, reflections, trails, UI, settings (passes 2-10 otherwise untouched)
- Frame rate on a real phone: not measured. Video captures: only still screenshots were taken.
- Online peers do not yet show the footing or the Wizard shell.

## Next step
Find the void's cause in the draw order / lighting, then carry on with pass 2.

## Menus slice (loading screen, world map)
- Loading screen: `web/loading.jpg` replaced with the newest owner picture (the download page and the phone test read the same file).
- World map: land not yet won is painted out of focus (averaged over a wider patch) and comes clear as its region is known. `paint` now calls `shade` per point; `known_slot` decides focus.
- World map corners: the top-left ornament cut from the owner's world map mockup, drawn turned in all four corners (`assets/ui/world_corner.png`, `draw_corners`).
- Not done: the title font (the picture has no font file; the game's Crimson Text stays), the rest of the frame (edges and the top rune band), and a screenshot check of the blurred map on a phone.

- Earned heroes (Mask, Duce, Dea, Figre, shown as Father Annunaki) are level-40 Gods (`Player::ascend`, evolve.rs): own look, no LOOK tab, own four skills and Fatal Blow. New skill kinds: Hush, Pull, Chain, Rain.
- Quests on realm maps give the map a second name, another way in and a coloured light (`again` in errands.rs).

- Weapons temper to +20 (other gear +10). Six earned powers in src/powers.rs, listed on the bag POWERS tab; nothing new is saved.
- Campaign levels: each has its own floor plan (`SHAPES` in src/map_sites.rs, a 3x3 grid; Cathedral keeps the first shape). Art unchanged. Quests still revisit realm maps.
