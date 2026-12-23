# HELLRIFT

Original isometric ARPG vertical slice in Rust, built around the systems
of mobile action RPGs: cooldown skills instead of mana,
primary + 4 skills + Ultimate, potion charges, health orbs, rarity loot,
elites/bosses, and escalating Rift waves. No Blizzard assets or names.

## Run
```sh
cargo run --release
```
Requires Rust stable (`rustup update stable`). Dependencies: macroquad with
its audio feature, and serde + serde_json for saving. On Linux that needs ALSA's headers (`libasound2-dev`).
Works on Windows/macOS/Linux; macroquad also targets WASM/Android/iOS.

## Play in a browser
`.github/workflows/pages.yml` builds the web version and publishes it with
GitHub Pages. In the repository, set Settings > Pages > Source to
"GitHub Actions", then push. It works with a keyboard and mouse, or by touch
on a phone held sideways.

## Touch controls
| Touch | Action |
|---|---|
| Tap a class card | Pick class |
| Drag on the left side | Move (a small drag walks) |
| Hold the big attack button | The three-blow combo; the button shows the blow that comes next |
| The four round buttons around it | The Q, E, R and F skills, each with its own picture and name |
| Blue orb | Ultimate, when full |
| Flask | Potion |
| Winged boot | Dodge roll the way you are moving |
| Pause button (top right) | Pause menu: resume, save, save and quit |
| Pouch button | Hero screen: gear, growth and look |
| Tap the mini-map | Full map |

On a phone dashes follow the stick, and aimed skills go to the nearest monster.

## Controls
| Input | Action |
|---|---|
| 1-6 / click | Pick class (Barbarian, Wizard, Monk, Necromancer, Demon Hunter, Crusader) |
| WASD | Move |
| Right-click (hold) | Click-to-move |
| Hold Left-click / J | Primary attack: 3-hit combo, the third is a finisher (auto-aims nearest enemy in range) |
| Q, E, R, F | The class's four skills, aimed at the mouse |
| Tab | Hero screen: gear, growth and look |
| Space | Ultimate at 100% (6s: 2x damage, faster attacks, damage pulses). Takes about 45s of fighting to charge |
| H | Potion (+45% HP, limited charges, +1 per cleared Rift) |
| Shift / C | Dodge roll: nothing can hit you while rolling |
| P | Pause menu: resume, save, save and quit |
| M | Full map |
| N | Sound on or off |
| Enter / Esc (on death) | Try again / class select |

## Skills
| Class | Q | E | R | F |
|---|---|---|---|---|
| Barbarian | Iron Gale (whirl) | Boar Charge (dash) | Axe Wheel (volley) | Quake Blow (slam) |
| Wizard | Rime Ring (slowing burst) | Blink Step (dash) | Prism Ray (beam) | Sky Ember (slam) |
| Monk | Gale Circle (burst) | Heron Rush (dash) | Dawn Ward (heal, half damage) | Lotus Crash (slam) |
| Necromancer | Raise Bones (3 skeletons) | Shade Slip (dash) | Shard Ring (volley) | Rib Cage (storm) |
| Demon Hunter | Jaw Traps (3 traps) | Shadow Hop (dash) | Bolt Fan (cone) | Night Barrage (storm) |
| Crusader | Holy Ground (damage and healing) | Lancer Rush (dash) | Judging Mauls (volley) | Heaven Blade (slam) |

They are data in `src/skills.rs`. Slams take a moment to come down.

Each class has its own three-blow combo:

| Class | First | Second | Finisher |
|---|---|---|---|
| Barbarian | Cut | Back cut | Overhead smash |
| Wizard | Bolt | Twin bolts | Great orb that bursts |
| Monk | Straight punch | Back cut | Spinning strike, all round |
| Necromancer | Shard | Twin shards | Fan of three |
| Demon Hunter | Bolt | Twin bolts | Fan of three |
| Crusader | Flail cut | Shield thrust | Overhead smash |

Slams, Gale Circle, the melee finishers and the Wizard's great orb throw lesser monsters into the air, where they
cannot act and take 20% more damage. The combos and the look of each attack are in `src/blows.rs`.

## The Ashen Reach
A new game starts in Lastlight, the town in the middle of an open world of four
lands: the Drowned March (north-west), the Rotwood (south-west), the Cinderlands
(north-east) and the Red Moor (south-east). The line at the top of the screen says
what to do next, and an arrow by the hero's feet points the way.

- The tale has eleven chapters and an epilogue: kill, gather, cleanse altars, hunt three named
  champions, go down the Furnace Gate, and face the Crimson Warden behind the sealed gate.
- Walk up to Captain Maren to hear it. Stop beside Tovin to buy gear, or Sister Ysolde
  to heal and refill potions for nothing, or buy a blessing.
- Walk up to a waystone to wake it, then tap it on the full map to travel there.
- The Deep Gate in the town leads to the endless Rifts. Stand in a gate for a moment to enter it.
  "Return to town" in the pause menu leads back out.
- The town is safe and heals. Monsters of the lands come back after a while.

The words and chapters are in `src/story.rs`, the world's layout in `src/map_world.rs`.

## Growing
Every level gives a point for Might, Vigor, Grace or Focus. At levels 5, 10 and
16 the hero evolves: a new title and aura, a new model from the second
evolution, and a choice of one power out of three. See `src/evolve.rs`.

## Looks
A new hero starts at the character screen: name, colours for eight parts in
seven shades, headgear, weapon glow, wings, aura, footsteps, companion and
build. All of it can be changed later on the Look tab. Drag the hero to turn
them.

All six heroes are shown as paintings, whatever colours or headgear are chosen.
They are painted from the front, the side and behind, and turn to face where
they walk or strike. Clothing colours and headgear show on the older sculpted model, which you get
only by tapping the PAINTED switch at the foot of the list.

## Monsters
Imps throw fire, spiders pounce or spit poison pools, goatmen lunge with spears,
cultists stand off and throw three green bolts, brutes slam the ground, and the
boss takes three attacks in turn. Heavy blows are drawn on the floor in red before they land.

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
- The six heroes, every monster and the boss are paintings
  supplied by the project owner. Their cut-outs are in
  `tools/sprites/painted/`, and `tools/sprites/painted.py` animates them.
  Each hero has three (`monk`, `monk_side`, `monk_back`). A `.bare.png` beside one is
  the same figure without what the arm holds.
- The dressable hero models, companions and props are modelled and rendered by code:
  `tools/sprites` (`make.sh`, about 40 minutes).
- `tools/icons/make_icons.py` paints the pictures on the attack buttons.
- `tools/sound/make_sound.py` synthesises the effects and the three music
  loops: class select, dungeon and boss.

## Loop
Follow the tale through the four lands, or go down the Deep Gate and clear Rifts -> elites drop Rare/Legendary, boss every 5th Rift always
drops Legendary -> loot auto-equips if better, otherwise goes to the bag (plain items become gold)
-> level up -> waves scale. Health orbs drop from kills.

## Font
Crimson Text, under the SIL Open Font License (`assets/fonts/OFL.txt`).
