"""feet.py <in.glb> <out.glb> : gives a figure feet that turn at the ankle.

The models have no joints below the knee. This hands what is under the ankle over from each shin to
a new joint, as `with_feet` in the 2D game's `src/solid.rs` does. Only the standard library is used.
"""
import json
import struct
import sys

HIGH, ANKLE = 1.9, 0.050


def ease(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def main(source, target):
    data = open(source, "rb").read()
    size = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + size])
    blob = bytearray(data[28 + size:28 + size + struct.unpack_from("<I", data, 20 + size)[0]])
    nodes, skin = doc["nodes"], doc["skins"][0]
    kinds = {5121: ("B", 1), 5123: ("H", 2), 5126: ("f", 4)}
    wide = {"VEC3": 3, "VEC4": 4, "MAT4": 16}

    def reach(index):
        """Where each entry of an accessor begins, and how to read it."""
        a = doc["accessors"][index]
        v = doc["bufferViews"][a["bufferView"]]
        letter, one = kinds[a["componentType"]]
        n = wide[a["type"]]
        start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return a, start, v.get("byteStride", one * n), f"<{n}{letter}"

    a, start, step, form = reach(skin["inverseBindMatrices"])
    binds = [struct.unpack_from(form, blob, start + i * step) for i in range(a["count"])]
    feet = {}
    for side in "lr":
        shin = next(i for i, j in enumerate(skin["joints"]) if nodes[j].get("name") == f"shin_{side}")
        x, y, z = (-v for v in binds[shin][12:15])
        up = ANKLE * HIGH
        node = nodes[skin["joints"][shin]]
        nodes.append({"name": f"foot_{side}", "translation": [0.0, up - y, 0.0]})
        node.setdefault("children", []).append(len(nodes) - 1)
        skin["joints"].append(len(nodes) - 1)
        binds.append((1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -up, -z, 1))
        feet[shin] = len(skin["joints"]) - 1
    while len(blob) % 4:
        blob.append(0)
    doc["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": 64 * len(binds)})
    doc["accessors"].append({"bufferView": len(doc["bufferViews"]) - 1, "componentType": 5126, "count": len(binds), "type": "MAT4"})
    skin["inverseBindMatrices"] = len(doc["accessors"]) - 1
    for b in binds:
        blob += struct.pack("<16f", *b)

    moved = 0
    for mesh in doc["meshes"]:
        for piece in mesh["primitives"]:
            a, at, at_step, at_form = reach(piece["attributes"]["POSITION"])
            _, js, j_step, j_form = reach(piece["attributes"]["JOINTS_0"])
            w, ws, w_step, w_form = reach(piece["attributes"]["WEIGHTS_0"])
            assert w["componentType"] == 5126
            for i in range(a["count"]):
                y = struct.unpack_from(at_form, blob, at + i * at_step)[1]
                share = 1 - ease((y / HIGH - ANKLE * 0.75) / (ANKLE * 0.75))
                if share <= 0:
                    continue
                pull = {}
                for j, k in zip(struct.unpack_from(j_form, blob, js + i * j_step), struct.unpack_from(w_form, blob, ws + i * w_step)):
                    if k > 0:
                        for to, part in ((feet[j], share), (j, 1 - share)) if j in feet else ((j, 1.0),):
                            pull[to] = pull.get(to, 0) + k * part
                best = sorted(pull.items(), key=lambda p: -p[1])[:4]
                whole = sum(k for _, k in best)
                best += [(0, 0.0)] * (4 - len(best))
                struct.pack_into(j_form, blob, js + i * j_step, *(j for j, _ in best))
                struct.pack_into(w_form, blob, ws + i * w_step, *(k / whole for _, k in best))
                moved += 1
    assert moved, "no feet were found"
    doc["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(target, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
        f.write(struct.pack("<I4s", len(text), b"JSON") + text)
        f.write(struct.pack("<I4s", len(blob), b"BIN\0") + blob)
    print(f"{target}: feet of {moved} points")


main(*sys.argv[1:])
