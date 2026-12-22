# HELLRIFT

Original isometric ARPG vertical slice in Rust, built around the systems
of mobile action RPGs: cooldown skills instead of mana,
primary + 4 skills + Ultimate, potion charges, health orbs, rarity loot,
elites/bosses, and escalating Rift waves. No Blizzard assets or names.

## Run
```sh
cargo run --release
```
Requires Rust stable (`rustup update stable`). One dependency: macroquad.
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
| Hold the big sword button | Primary attack |
| The four round buttons around it | The Q, E, R and F skills |
| Blue orb | Ultimate, when full |
| Flask | Potion |
| Pause button (top right) | Pause; tap anywhere to resume |

On a phone the dash follows the stick, and the big slam lands on the nearest
monster.

## Controls
| Input | Action |
|---|---|
| 1-6 / click | Pick class (Barbarian, Wizard, Monk, Necromancer, Demon Hunter, Crusader) |
| WASD | Move |
| Right-click (hold) | Click-to-move |
| Hold Left-click / J | Primary attack: 3-hit combo, the third is a finisher (auto-aims nearest enemy in range) |
| Q | Nova around you (slows) |
| E | Dash toward mouse, damages what you pass |
| R | Radial volley |
| F | Big slam at mouse cursor |
| Space | Ultimate at 100% (6s: 2x damage, faster attacks, damage pulses). Takes about 45s of fighting to charge |
| H | Potion (+45% HP, limited charges, +1 per cleared Rift) |
| P | Pause |
| Enter / Esc (on death) | New run / class select |

## The dungeon
Five areas: the Summoning Hall in the middle, the Flooded Crypt (north-west),
Ember Forge (north-east), Venom Grotto (south-west) and Blood Shrine
(south-east). Lava is decoration and does not burn. Hit barrels, crates and
urns for a little gold; they do not block movement.

## Loop
Clear Rift waves -> elites drop Rare/Legendary, boss every 5th Rift always
drops Legendary -> loot auto-equips if stronger, otherwise salvages to gold
-> level up -> waves scale. Health orbs drop from kills.
