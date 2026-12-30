# HELLRIFT handoff (read first)

Plan: owner's "overall game enhancement" master prompt (skill hellrift-overall-enhancement). Next phase after it: sound effect remastering.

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
