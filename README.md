# HELLRIFT

Original isometric ARPG vertical slice in Rust, built around the systems
of mobile action RPGs: cooldown skills instead of mana,
primary + 4 skills + Ultimate, potion charges, health orbs, rarity loot,
elites/bosses, and escalating Rift waves. No Blizzard assets or names.

## Where it plays
One address, https://257digital-owner.github.io/Hellrift/ , for every device:

| Device | How |
|---|---|
| Android | In the browser; "Install Hellrift" puts it on the home screen; or the app from `/download/` |
| iPhone, iPad | In Safari; Share, then Add to Home Screen, opens it full screen |
| Windows PC | In the browser, or `hellrift.exe` from `/download/` |
| Legion Go, ROG Ally and other handheld PCs | The same `hellrift.exe`: it fills the screen when it finds the built-in controller |
| Steam Deck, Linux, macOS | In the browser, or built from source |

Once it has been opened, the browser version also opens without a network (`web/sw.js`). `android/` holds
the Android app: one activity that shows the site from its own files, built without Gradle.

## Cut scenes

A new hero gets an opening; each painted level, the Crimson Warden and the ending have their own, once per hero.
Tap (or Space) goes on; Skip (or Esc) leaves.

## Run
```sh
cargo run --release
```
Requires Rust stable (`rustup update stable`). Dependencies: macroquad with
its audio feature, and serde + serde_json for saving. On Linux that needs ALSA's headers (`libasound2-dev`).
Works on Windows/macOS/Linux; macroquad also targets WASM/Android/iOS.

## The painted levels
Ten, one leading to the next, each with its own floor, landmark and Guardian: the Frozen Helheim Cathedral,
the Ashen Muspelheim Forge, the Sunken Temple, the Bloodroot Ruins, the Bloodroot Catacombs (the Thornbound
Executioner), the Obsidian Coast (Vesskar, the Drowned God), the Cinderlands Crater (Vharghul), the Glasswaste
Expanse (the Shard-Crowned Revenant), the Shattered Sky Bridges (Azh'Gorath, the Rift Dragon) and the Rift
Throne (Malachor). `src/sites.rs` lists them; a hero saved before a level was added is led to it.

## The Painted Gate in 3D
In a browser the Painted Gate opens on `3d/`, a page of its own made from `proto3d/` (Rust and Bevy).
Six of the levels are there so far, as islands built after the paintings of them; the four later ones are played from above. All twelve heroes fight there with
their own combo, skills, Ultimate, Fatal Blow and block. The 2D game hands over who is coming and how
strong they are, and pays them for what they did when they come back (`src/spoils.rs`). "Play this level
in 2D instead" keeps the gate in 2D until the pause menu's "Play this level in 3D" is chosen. The Windows
program has no 3D and plays every level from above.

- `proto3d/src/place.rs` lays the levels out; `tools/maps3d` makes their surfaces, floors and statues.
- `proto3d/src/heroes.rs` has the heroes, with the numbers of `src/player.rs` and `src/skills.rs`.
- `proto3d/models/hd` has the figures, made by `tools/sculpt/hd.py` from the owner's sheets.

## On Windows, and from a Godot game
Download: https://257digital-owner.github.io/Hellrift/download/

`hellrift.exe` is the whole game in one file. `hellrift.exe --arcade` fills the
screen, and Esc on the hero screen closes it. `godot-arcade/` is a Godot 4.3+ project with an arcade
cabinet that starts it that way and waits for it: see `godot-arcade/README.txt`.

## Play in a browser
`.github/workflows/pages.yml` builds the web version and publishes it with
GitHub Pages. In the repository, set Settings > Pages > Source to
"GitHub Actions", then push. It works with a keyboard and mouse, or by touch
on a phone held sideways.

## Touch controls
| Touch | Action |
|---|---|
| Tap a class card | Pick class; the arrows at the sides turn to the other six |
| Drag on the left side | Move (a small drag walks) |
| Hold the big attack button | The three-blow combo; the button shows the blow that comes next |
| The four round buttons around it | The Q, E, R and F skills, each with its own picture and name |
| Blue orb | Ultimate, when full |
| FATAL BLOW, when it appears | The Fatal Blow: see below |
| BLESSING, when any is carried | Calls down a blessing from Sister Ysolde; with several kinds, choose one |
| Flask | Potion. It flashes when life is low |
| Winged boot (ROLL) | Tumble the way you are moving |
| Shield (BLOCK) | Hold to block; press just before a hit to counterattack |
| House | Recall to town: stand still for 2 seconds |
| Pause button (top right) | Pause menu: resume, sound, vibration, graphics, peril, save, save and quit |
| Pouch button | Hero screen: gear, growth and look |
| Tap the mini-map | Full map |

On a phone dashes follow the stick, and aimed skills go to the nearest monster.

## Checkpoints

The game saves by itself every couple of seconds. Come back after closing it and pick your hero:
you stand where you were, on the same floor, with the beaten packs still beaten. A hero who has
fallen wakes in town.

## Controls
| Input | Action |
|---|---|
| 1-6 / click | Pick class; Left and Right turn the page |
| WASD | Move |
| Right-click (hold) | Click-to-move |
| Hold Left-click / J | Primary attack: 3-hit combo, the third is a finisher (auto-aims nearest enemy in range) |
| Q, E, R, F | The class's four skills, aimed at the mouse |
| Tab | Hero screen: gear, growth and look |
| Space | Ultimate at 100% (6s: 2x damage, faster attacks, damage pulses). Takes about 45s of fighting to charge |
| X | Fatal Blow, when charged |
| B | A blessing you carry; with several kinds, 1 to 3 choose |
| F11 | Full screen or window (Windows program) |
| H | Potion (+45% HP, limited charges, +1 per cleared Rift) |
| Shift / C | Roll: the hero tumbles, and nothing can hit them while rolling |
| Hold G | Block: blows do about a third; raise it just before a hit to counterattack |
| T | Recall to town (2 seconds; moving, fighting or being hit breaks it) |
| P | Pause menu: resume, sound, vibration, graphics, peril, save, save and quit |
| M | Full map |
| N | Sound: everything, no music, or nothing |
| Enter / Esc (on death) | Try again / class select |

## Skills
| Class | Q | E | R | F |
|---|---|---|---|---|
| Ravager | Iron Gale (whirl that gives back life as it cuts) | Boar Charge (dash) | Axe Wheel (volley) | Quake Blow (slam) |
| Stormcaller | Rime Ring (slowing burst) | Blink Step (dash) | Prism Ray (beam) | Sky Ember (slam) |
| Sunfist | Gale Circle (burst) | Heron Rush (dash) | Dawn Ward (heal, half damage) | Lotus Crash (slam) |
| Gravewright | Raise Bones (3 skeletons) | Shade Slip (dash) | Shard Ring (volley) | Rib Cage (storm) |
| Duskstalker | Jaw Traps (3 traps) | Shadow Hop (dash) | Bolt Fan (cone) | Night Barrage (storm) |
| Aegisborn | Holy Ground (damage and healing) | Lancer Rush (dash) | Judging Mauls (volley) | Heaven Blade (slam) |
| Briarkin | Briar Ring (slowing burst) | Stag Rush (dash) | Old Grove (damage and healing) | Root Quake (slam) |
| Pyrewitch | Cinder Spray (cone) | Ember Step (dash) | Furnace Breath (beam) | Falling Sun (slam) |
| Dawnsworn | Sunlit Aegis (heal, half damage) | Dawn Charge (dash) | Morning Stars (volley) | Zenith Hammer (slam) |
| Bogweaver | Bog Thralls (3 skeletons) | Mire Slip (dash) | Hex Burst (slowing burst) | Rot Cloud (storm) |
| Longspear | Snare Spikes (3 traps) | Long Stride (dash) | Hawk Volley (cone) | Javelin Rain (storm) |
| Veilblade | Trap Orbs (3 traps) | Veil Step (dash) | Blade Gyre (whirl that gives back life as it cuts) | Shadowfall (slam) |

They are data in `src/skills.rs`. Slams take a moment to come down.

Each class has its own three-blow combo:

| Class | First | Second | Finisher |
|---|---|---|---|
| Ravager | Cut | Back cut | Overhead smash |
| Stormcaller | Bolt | Twin bolts | Great orb that bursts |
| Sunfist | Straight punch | Back cut | Spinning strike, all round |
| Gravewright | Shard | Twin shards | Fan of three |
| Duskstalker | Bolt | Twin bolts | Fan of three |
| Aegisborn | Flail cut | Shield thrust | Overhead smash |
| Briarkin | Staff cut | Back cut | Overhead smash |
| Pyrewitch | Bolt | Twin bolts | Great orb that bursts |
| Dawnsworn | Mace cut | Thrust | Overhead smash |
| Bogweaver | Shard | Twin shards | Great orb that bursts |
| Longspear | Javelin | Twin javelins | Fan of three |
| Veilblade | Cut | Back cut | Spinning strike, all round |

Slams, Gale Circle, the melee finishers and the Wizard's great orb throw lesser monsters into the air, where they
cannot act and take 20% more damage. The combos and the look of each attack are in `src/blows.rs`.

A blow lands when the weapon arrives, about a tenth of a second after the press, not on the press itself.
Each kind of blow has its own movement (the back cut answers the other way, the thrust lunges, the smash
comes from overhead, the spin goes all round), and walking and running are separate gaits. A small push of
the stick walks.

## The combo and the Fatal Blow
Every blow that lands lengthens the chain, and the chain fills the ring round the attack button, faster
the longer it runs; it takes at least 22 seconds of fighting. When the ring is full the Fatal Blow is
ready, and stays ready. It kills any lesser monster it touches, and takes 40% of an elite's life or 7% of
a Guardian's. Three seconds without landing a blow end the chain. It is all in `src/fatal.rs`.

## Controller
Any controller a browser knows, or one Windows treats as an Xbox controller. In menus the left stick moves
a pointer, A taps and B goes back.

| Button | Action |
|---|---|
| Left stick | Move |
| A (hold) | Attack |
| B | Roll |
| X, Y, RB, RT | The four skills; lean on the right stick to aim them |
| LT (hold) | Block |
| LB | Potion |
| D-pad up, right, left, down | Ultimate, Fatal Blow, blessing, map |
| View, Menu | Hero screen, pause menu |
| Press the right stick | Camera |

## The Ashen Reach
A new game starts in Lastlight, the town in the middle of an open world of four
lands: the Drowned March (north-west), the Rotwood (south-west), the Cinderlands
(north-east) and the Red Moor (south-east). The line at the top of the screen says
what to do next, and an arrow by the hero's feet points the way.

- The tale has eleven chapters and an epilogue: kill, gather, cleanse altars, hunt three named
  champions, go down the Furnace Gate, and face the Crimson Warden behind the sealed gate.
- Walk up to Captain Maren to hear it. Stop beside Tovin to buy gear, or Sister Ysolde
  to heal and refill potions for nothing, or buy a blessing: Wrath, Gales, Stone, Fortune or Storms. Up to
  three are carried, and each lasts 45 seconds from when it is called (`src/blessings.rs`).
- Walk up to a waystone to wake it, then tap it on the full map to travel there.
- The Deep Gate in the town leads to the endless Rifts. Stand in a gate for a moment to enter it.
  "Return to town" in the pause menu leads back out.
- The town is safe and heals. Monsters of the lands come back after a while.

The words and chapters are in `src/story.rs`, the world's layout in `src/map_world.rs`.

## Growing
Every level gives a point for Might, Vigor, Grace or Focus, heals the hero and adds a potion. At levels 5,
10, 16 and 24 the hero evolves: a new title and aura, a new model from the second evolution, a choice of
one power out of three, and a blessing to carry. See `src/evolve.rs`.

- Kills in a combo teach more: 1% for every blow of the chain, up to half again. The first win in a painted
  level is worth 30% of a level.
- Life comes back by itself: 2% a second and more once nothing has hurt the hero for 4 seconds, and a
  little during a fight for those who have evolved or put points in Vigor.

## Gems
Eight legendary gems, each with a power of its own. Rift Guardians always drop one; elites sometimes
do, and so do guarded chests. A gem is set with one of the six pieces of gear and stays there when
the gear changes. The first of each kind sets itself in an empty place. Finding more of the same
kind raises its rank: 3, 6, 10 and 15 of them make ranks 2 to 5. To change them, open the hero
screen, tap a worn piece and tap a gem.

| Gem | Power, rank 1 to rank 5 |
|---|---|
| Cinderheart | The third blow bursts into flame for 60-160% damage |
| Rimeglass | Blows have a 12-32% chance to chill for 2 seconds |
| Vulture Eye | +12-36% damage to foes below a third of their life |
| Widow's Ruby | Critical blows restore 0.40-1.00% of life, at most twice a second |
| Stormknot | Every 4.0-2.4 seconds lightning finds a foe for 180% damage |
| Dancer's Pearl | +15-35% damage for 3 seconds after a dodge |
| Barrow Moss | 10-22% less damage taken while below half life |
| Oathstone | +8-20% damage to elites and Guardians |

## Peril
How dangerous the world is, chosen in the pause menu. It counts for monsters that appear from then on.

| Peril | Opens at | Foes' life | Foes' damage | XP and gold | Loot strength | Legendary: elite / lesser | Gem from an elite |
|---|---|---|---|---|---|---|---|
| Ashen | the start | x1 | x1 | x1 | x1 | 35% / 2% | 8% |
| Grim | Rift 5 | x1.55 | x1.3 | x1.4 | x1.15 | 45% / 3% | 12% |
| Merciless | Rift 12 | x2.4 | x1.7 | x2 | x1.35 | 55% / 4% | 17% |
| Hellforged | Rift 20 | x3.8 | x2.2 | x2.8 | x1.6 | 65% / 6% | 24% |

No single blow takes more than 18% of a hero's life in any peril. Both are in `src/stones.rs`.

## Looks
A new hero starts at the character screen: name, outfit colour in seven shades, magic colour, build, weapon
glow, wings, aura, footsteps and companion, and trim for those who wear gold. All of it can be changed
later on the Look tab. Drag the hero to turn them. `src/dye.rs` says which paint in each painting is cloth.

## Monsters
Imps throw fire, spiders pounce or spit poison pools, goatmen lunge with spears,
cultists stand off and throw three green bolts, brutes slam the ground, and the
boss takes three attacks in turn. Heavy blows are drawn on the floor in red before they land.

Any monster can lead a pack as an elite, with that kind's own attacks and one or two powers: Arch Imps,
Broodmothers, Bone Reavers, Horned Warlords and High Cultists, by the land they are in. Brutes and
Ogres lead about one pack in nine.

Every fifth Rift has a Guardian, one of eight picked by chance: the Hag, the Maw, the Valkyrie, the Rift
Guardian, the Bone Colossus, the Brood Queen, the Horned Tyrant or the Arch Cultist, each with its own
order of attacks. Brutes never guard a Rift. A new attempt may meet another one.

## Saving
The pause menu saves on demand. One hero per class is also saved at each new Rift, on pickups and gear changes, and
on death: level, gear, bag, gold, growth, looks and Rift. On a computer it goes to `save.json`
in the folder the game runs from; in a browser, to that browser's storage.
The chapter, waystones, chests and explored map are saved too. After dying you keep the hero: in a Rift
"Try again" faces it once more, in the open world you wake in the town. "Start over" under a
class card erases that hero.

## The Rifts
Five areas: the Summoning Hall in the middle, the Flooded Crypt (north-west),
Ember Forge (north-east), Venom Grotto (south-west) and Blood Shrine
(south-east). Lava is decoration and does not burn. Hit barrels, crates and
urns for a little gold; they do not block movement.

## Art and sound
- The six champions, the Hag, the Maw, the Valkyrie and the Ogre are 3D models in `models/painted/`, made by
  `tools/sculpt` from the project owner's sheets (front, side and back): the outlines and paint are
  the sheets' own, the depth comes from the side view, and the skin bends over joints.
  `src/glb.rs` reads them and `src/solid.rs` poses and draws them.
- `models/heroes`, `models/enemies` and `models/npcs` are an earlier, plainer set the game does not use.
- The first six heroes, the monsters and the old Guardian are paintings
  supplied by the project owner. Their cut-outs are in
  `tools/sprites/painted/`. `tools/sprites/painted.py` takes each apart into layers on a mesh
  with joints, and the game bends them live on every frame: `src/gait.rs` says how they move and
  `src/rig.rs` draws them.
  Each hero has three (`monk`, `monk_side`, `monk_back`). A `.bare.png` beside one is
  the same figure without what the arm holds.
- The companions and props (and older hero pictures no longer built into the game) are modelled and rendered by code:
  `tools/sprites` (`make.sh`, about 40 minutes).
- `tools/icons/make_icons.py` paints the pictures on the attack buttons.
- `tools/sound/make_sound.py` computes every sound; there are no samples. It needs numpy, scipy and
  ffmpeg. There are 109 takes of 43 effects, five pieces of music (class select, the town, the wilds,
  drums that join them when there is a fight, and the Guardian) and the sound of six places.

## Loop
Follow the tale through the four lands, or go down the Deep Gate and clear Rifts -> elites drop Rare/Legendary, boss every 5th Rift always
drops Legendary -> loot auto-equips if better, otherwise goes to the bag (plain items become gold)
-> level up -> waves scale. Health orbs drop from kills.

## Font
Crimson Text, under the SIL Open Font License (`assets/fonts/OFL.txt`).
