"""Brings a pack of GLB models into the game: python3 -I tools/models_import.py <unpacked pack>

Only the names are changed: the game's own for files and characters. Every mesh, material and part
stays as it was.
"""
import json, pathlib, struct, sys

NAMES = {
    "heroes/barbarian": ("heroes/barbarian", "Barbarian"), "heroes/wizard": ("heroes/wizard", "Wizard"),
    "heroes/monk": ("heroes/monk", "Monk"), "heroes/necromancer": ("heroes/necromancer", "Necromancer"),
    "heroes/demon_hunter": ("heroes/hunter", "Hunter"), "heroes/crusader": ("heroes/crusader", "Crusader"),
    "enemies/fallen_imp": ("enemies/imp", "Imp"), "enemies/venom_spider": ("enemies/spider", "Spider"),
    "enemies/skeleton_warrior": ("enemies/skeleton", "Skeleton"), "enemies/zombie_brute": ("enemies/brute", "Brute"),
    "enemies/treasure_goblin": ("enemies/thief", "Thief"), "enemies/khazra_goatman": ("enemies/goatman", "Goatman"),
    "enemies/dark_cultist": ("enemies/cultist", "Cultist"), "heroes/blood_knight": ("enemies/guardian", "Guardian"),
    "npcs/guard_captain": ("npcs/maren", "Maren"), "npcs/blacksmith": ("npcs/tovin", "Tovin"),
    "npcs/healer_priestess": ("npcs/ysolde", "Ysolde"), "npcs/innkeeper": ("npcs/bram", "Bram"),
    "npcs/alchemist": ("npcs/fizz", "Fizz"), "npcs/merchant": ("npcs/silas", "Silas"),
    "npcs/town_elder": ("npcs/corwin", "Corwin"), "npcs/crypt_keeper": ("npcs/mort", "Mort"),
}
pack, out = pathlib.Path(sys.argv[1]), pathlib.Path(__file__).resolve().parents[1] / "models"
for old, (new, title) in NAMES.items():
    data = (pack / (old + ".glb")).read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    j, rest = json.loads(data[20:20 + size]), data[20 + size:]
    for n in j["nodes"]:
        extras = n.get("extras", {}).get("hellrift")
        if extras:
            n["name"], extras["id"] = title, new.split("/")[1]
    for scene in j.get("scenes", []):
        scene["name"] = title
    text = json.dumps(j, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path = out / (new + ".glb")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 20 + len(text) + len(rest)) + struct.pack("<II", len(text), 0x4E4F534A) + text + rest)
    print(new, path.stat().st_size)
