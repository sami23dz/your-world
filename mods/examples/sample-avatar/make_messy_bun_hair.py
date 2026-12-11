#!/usr/bin/env python3
"""Writes the messy-bun hair as a Blockbench file (.bbmodel) and a game piece (.glb + .toml).

Run:  python3 make_messy_bun_hair.py
Units are Blockbench units: Minecraft pixels, head = 8 wide (x -4..4, y 24..32, z -4..4), face towards -Z.
Open messy_bun_hair.bbmodel in Blockbench to edit it, export as glTF, put the .glb in outfits/ with
`scale = "0.9"` in the toml (Blockbench's 16 units = 1 m).
"""
import base64, io, json, math, random, struct, uuid, zlib

random.seed(11)
TEX = 64
GROUPS = {"head": [], "back": []}   # "back" is the long hair that sways in the wind


def cube(group, a, b, rot=None, name="hair"):
    """a, b: opposite corners. rot: (axis 'x'|'y'|'z', degrees, origin) - one axis only, like Minecraft."""
    lo = [min(a[i], b[i]) for i in range(3)]
    hi = [max(a[i], b[i]) for i in range(3)]
    GROUPS[group].append({"name": name, "from": lo, "to": hi, "rot": rot})


def mirror(group, a, b, rot=None, name="hair"):
    cube(group, a, b, rot, name)
    ma, mb = (-a[0], a[1], a[2]), (-b[0], b[1], b[2])
    mrot = (rot[0], -rot[1] if rot[0] in "yz" else rot[1], (-rot[2][0], rot[2][1], rot[2][2])) if rot else None
    cube(group, ma, mb, mrot, name)


# --- the head hair ---------------------------------------------------------------------------
cube("head", (-4.6, 31.6, -4.6), (4.6, 32.9, 4.6), name="cap")
cube("head", (-4.7, 30.4, -4.6), (4.7, 31.8, -3.9), name="brow band")
mirror("head", (-4.9, 24.6, -3.4), (-4.0, 31.8, 4.7), name="side")
cube("head", (-4.6, 26.0, 4.0), (4.6, 31.8, 4.8), name="nape top")
# parting fringe: two sweeps meeting at x=0, tips flicking outwards
mirror("head", (-4.5, 28.6, -5.0), (-0.3, 31.4, -4.3), ("z", -7, (-0.3, 31.4, -4.6)), "fringe")
mirror("head", (-3.9, 27.8, -5.5), (-2.3, 30.2, -4.8), ("z", -10, (-2.3, 30.2, -5.2)), "fringe tuft")
mirror("head", (-1.9, 28.9, -5.4), (-0.5, 30.6, -4.9), ("z", -5, (-0.5, 30.6, -5.2)), "fringe tuft")
# curtains that frame the face
mirror("head", (-5.2, 22.4, -4.7), (-3.9, 30.4, -3.9), ("z", -4, (-3.9, 30.4, -4.3)), "curtain")
mirror("head", (-5.7, 20.2, -4.2), (-4.9, 27.0, -3.5), ("z", -6, (-4.9, 27.0, -3.9)), "curtain strand")
mirror("head", (-4.4, 21.6, -5.2), (-3.8, 27.0, -4.7), ("z", 5, (-3.8, 27.0, -5.0)), "curtain strand")

# loose strands sticking out (thin sticks, tilted one way)
strands = [
    ((-3.2, 32.6, -1.0), 2.6, ("z", 28)), ((1.6, 32.7, -2.0), 2.4, ("z", -24)),
    ((3.6, 32.2, 0.0), 2.6, ("z", -40)), ((-4.5, 31.6, 0.5), 2.6, ("z", 52)),
    ((-2.8, 32.8, 3.4), 2.2, ("x", 38)), ((3.0, 32.8, 3.6), 2.4, ("x", 40)),
    ((-4.9, 28.6, -2.4), 2.4, ("z", 40)), ((4.9, 28.0, -1.8), 2.4, ("z", -42)),
    ((-1.8, 31.8, -5.4), 2.0, ("x", -30)), ((2.2, 31.2, -5.3), 2.2, ("x", -35)),
]
for (x, y, z), length, (axis, deg) in strands:
    cube("head", (x - 0.25, y, z - 0.25), (x + 0.25, y + length, z + 0.25), (axis, deg, (x, y, z)), "stray strand")

# the bun, top-back, made of three tilted cubes so it reads round, plus thin wrapped strands
cx, cy, cz, r = 0.0, 34.9, 1.8, 2.6
cube("head", (cx - r, cy - r, cz - r), (cx + r, cy + r, cz + r), None, "bun")
cube("head", (cx - r, cy - r, cz - r), (cx + r, cy + r, cz + r), ("y", 45, (cx, cy, cz)), "bun")
cube("head", (cx - r + 0.2, cy - r + 0.2, cz - r + 0.2), (cx + r - 0.2, cy + r - 0.2, cz + r - 0.2), ("x", 45, (cx, cy, cz)), "bun")
cube("head", (cx - r + 0.2, cy - r + 0.2, cz - r + 0.2), (cx + r - 0.2, cy + r - 0.2, cz + r - 0.2), ("z", 45, (cx, cy, cz)), "bun")
for i, y in enumerate((cy - 1.2, cy + 0.6)):
    cube("head", (cx - r - 0.3, y, cz - r - 0.3), (cx + r + 0.3, y + 0.4, cz + r + 0.3), ("y", 20 * (i + 1), (cx, y, cz)), "bun wrap")
for dx, dy, dz, deg, axis in ((-2.9, 0.4, 0.0, 70, "z"), (2.9, 0.8, 0.4, -65, "z"), (0.6, 0.6, 2.8, 65, "x"), (-0.8, 0.2, -2.8, -60, "x")):
    cube("head", (cx + dx - 0.2, cy + dy, cz + dz - 0.2), (cx + dx + 0.2, cy + dy + 2.0, cz + dz + 0.2), (axis, deg, (cx + dx, cy + dy, cz + dz)), "bun strand")

# --- long back hair that sways -----------------------------------------------------------------
x = -4.6
widths = [1.6, 1.4, 1.8, 1.5, 1.7, 1.3, 1.6]
bottoms = [18.4, 14.6, 17.2, 12.8, 16.0, 14.0, 19.0]
for w, bottom in zip(widths, bottoms):
    cube("back", (x, bottom, 4.0), (x + w, 31.4, 5.3), ("x", -4, (x, 31.4, 4.0)), "back lock")
    x += w
x = -3.6
for w, bottom in zip([1.5, 1.8, 1.4, 1.7, 1.6], [12.0, 15.8, 11.2, 13.4, 16.2]):
    cube("back", (x, bottom, 5.2), (x + w, 30.2, 6.3), ("x", -9, (x, 30.2, 5.2)), "back layer")
    x += w
mirror("back", (-5.8, 18.0, 0.8), (-4.7, 29.6, 4.9), ("z", -5, (-4.7, 29.6, 3.0)), "side lock")
mirror("back", (-5.4, 15.0, 1.8), (-4.5, 24.0, 4.6), ("z", -9, (-4.4, 24.0, 4.0)), "side tip")

# --- texture: dark brown streaks ---------------------------------------------------------------
TONES = [(24, 16, 16), (32, 24, 24), (40, 32, 32), (48, 40, 32), (56, 48, 40)]


def make_texture():
    px = [[(0, 0, 0)] * TEX for _ in range(TEX)]
    level = 2.0
    for u in range(TEX):
        level = min(4.0, max(0.0, level + random.uniform(-1.3, 1.3)))
        for v in range(TEX):
            t = level + random.uniform(-0.8, 0.8) + (0.8 if (v // 5 + u // 3) % 7 == 0 else 0)
            px[v][u] = TONES[int(min(4, max(0, round(t))))]
    return px


def png(px):
    raw = b"".join(b"\x00" + bytes(c for p in row for c in p) for row in px)

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", TEX, TEX, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


# --- faces -------------------------------------------------------------------------------------
# corners seen from outside: top-left, top-right, bottom-right, bottom-left
def corners(face, lo, hi):
    (x1, y1, z1), (x2, y2, z2) = lo, hi
    return {
        "north": [(x2, y2, z1), (x1, y2, z1), (x1, y1, z1), (x2, y1, z1)],
        "south": [(x1, y2, z2), (x2, y2, z2), (x2, y1, z2), (x1, y1, z2)],
        "east": [(x2, y2, z2), (x2, y2, z1), (x2, y1, z1), (x2, y1, z2)],
        "west": [(x1, y2, z1), (x1, y2, z2), (x1, y1, z2), (x1, y1, z1)],
        "up": [(x1, y2, z1), (x2, y2, z1), (x2, y2, z2), (x1, y2, z2)],
        "down": [(x1, y1, z2), (x2, y1, z2), (x2, y1, z1), (x1, y1, z1)],
    }[face]


NORMAL = {"north": (0, 0, -1), "south": (0, 0, 1), "east": (1, 0, 0), "west": (-1, 0, 0), "up": (0, 1, 0), "down": (0, -1, 0)}


def face_size(face, lo, hi):
    dx, dy, dz = (hi[i] - lo[i] for i in range(3))
    return {"north": (dx, dy), "south": (dx, dy), "east": (dz, dy), "west": (dz, dy), "up": (dx, dz), "down": (dx, dz)}[face]


def assign_uvs():
    for els in GROUPS.values():
        for e in els:
            e["uv"] = {}
            for f in NORMAL:
                w, h = face_size(f, e["from"], e["to"])
                w, h = max(1, min(16, round(w))), max(1, min(16, round(h)))
                u0, v0 = random.randint(0, TEX - w), random.randint(0, TEX - h)
                e["uv"][f] = [u0, v0, u0 + w, v0 + h]


def rotate(p, rot):
    if not rot:
        return p
    axis, deg, o = rot
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    x, y, z = (p[0] - o[0], p[1] - o[1], p[2] - o[2])
    if axis == "x":
        y, z = y * c - z * s, y * s + z * c
    elif axis == "y":
        x, z = x * c + z * s, -x * s + z * c
    else:
        x, y = x * c - y * s, x * s + y * c
    return (x + o[0], y + o[1], z + o[2])


def spin(n, rot):
    return tuple(round(a - b, 6) for a, b in zip(rotate(n, (rot[0], rot[1], (0, 0, 0))), (0, 0, 0))) if rot else n


def mesh(els):
    pos, nor, uvs, idx = [], [], [], []
    for e in els:
        for f in NORMAL:
            base = len(pos)
            u1, v1, u2, v2 = e["uv"][f]
            tex = [(u1, v1), (u2, v1), (u2, v2), (u1, v2)]
            for c, (u, v) in zip(corners(f, e["from"], e["to"]), tex):
                p = rotate(c, e["rot"])
                pos.append(tuple(a / 16 for a in p))
                nor.append(spin(NORMAL[f], e["rot"]))
                uvs.append((u / TEX, v / TEX))
            idx += [base, base + 3, base + 2, base, base + 2, base + 1]
    return pos, nor, uvs, idx


def glb(nodes, image):
    blob, views, accessors, meshes, jn = bytearray(), [], [], [], []

    def add(data, target, ctype, kind, count, extra=None):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), "target": target})
        blob.extend(data)
        a = {"bufferView": len(views) - 1, "componentType": ctype, "count": count, "type": kind}
        a.update(extra or {})
        accessors.append(a)
        return len(accessors) - 1

    for i, (name, (pos, nor, uvs, idx)) in enumerate(nodes):
        flat = [c for p in pos for c in p]
        a_pos = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC3", len(pos),
                    {"min": [min(p[k] for p in pos) for k in range(3)], "max": [max(p[k] for p in pos) for k in range(3)]})
        flat = [c for p in nor for c in p]
        a_nor = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC3", len(nor))
        flat = [c for p in uvs for c in p]
        a_uv = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC2", len(uvs))
        a_idx = add(struct.pack(f"<{len(idx)}I", *idx), 34963, 5125, "SCALAR", len(idx))
        meshes.append({"primitives": [{"attributes": {"POSITION": a_pos, "NORMAL": a_nor, "TEXCOORD_0": a_uv},
                                       "indices": a_idx, "material": 0, "mode": 4}]})
        jn.append({"name": name, "mesh": i})
    while len(blob) % 4:
        blob.append(0)
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(image)})
    blob.extend(image)
    doc = {
        "asset": {"version": "2.0", "generator": "make_messy_bun_hair.py"},
        "scene": 0, "scenes": [{"nodes": list(range(len(jn)))}], "nodes": jn, "meshes": meshes,
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}, "alphaMode": "MASK"}],
        "textures": [{"source": 0, "sampler": 0}], "samplers": [{"magFilter": 9728, "minFilter": 9728}],
        "images": [{"bufferView": len(views) - 1, "mimeType": "image/png"}],
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    total = 12 + 8 + len(js) + 8 + len(blob)
    return (struct.pack("<III", 0x46546C67, 2, total) + struct.pack("<II", len(js), 0x4E4F534A) + js
            + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob))


def bbmodel(image):
    face_names = list(NORMAL)
    elements, outliner = [], []
    for gname, els in GROUPS.items():
        ids = []
        for e in els:
            uid = str(uuid.UUID(int=random.getrandbits(128)))
            ids.append(uid)
            rot = [0, 0, 0]
            if e["rot"]:
                rot["xyz".index(e["rot"][0])] = e["rot"][1]
            origin = list(e["rot"][2]) if e["rot"] else [(e["from"][i] + e["to"][i]) / 2 for i in range(3)]
            elements.append({
                "name": e["name"], "box_uv": False, "rescale": False, "locked": False, "light_emission": 0,
                "render_order": "default", "allow_mirror_modeling": False,
                "from": [round(v, 4) for v in e["from"]], "to": [round(v, 4) for v in e["to"]],
                "autouv": 0, "color": 0, "origin": [round(v, 4) for v in origin], "rotation": rot,
                "faces": {f: {"uv": e["uv"][f], "texture": 0} for f in face_names},
                "type": "cube", "uuid": uid})
        outliner.append({"name": "head" if gname == "head" else "head swing=0.5 hinge=0,1.94,0.25", "origin": [0, 24, 0], "color": 0,
                         "uuid": str(uuid.UUID(int=random.getrandbits(128))), "export": True, "isOpen": True,
                         "locked": False, "visibility": True, "autouv": 0, "children": ids})
    return {
        "meta": {"format_version": "4.10", "model_format": "free", "box_uv": False},
        "name": "messy_bun_hair", "model_identifier": "", "visible_box": [1, 1, 0], "variable_placeholders": "",
        "variable_placeholder_buttons": [], "unhandled_root_fields": {}, "resolution": {"width": TEX, "height": TEX},
        "elements": elements, "outliner": outliner,
        "textures": [{"path": "", "name": "hair.png", "folder": "", "namespace": "", "id": "0", "width": TEX, "height": TEX,
                      "uv_width": TEX, "uv_height": TEX, "particle": False, "use_as_default": False, "layers_enabled": False,
                      "sync_to_project": "", "render_mode": "default", "render_sides": "auto", "frame_time": 1,
                      "frame_order_type": "loop", "frame_order": "", "frame_interpolate": False, "visible": True,
                      "internal": True, "saved": False, "uuid": str(uuid.UUID(int=random.getrandbits(128))),
                      "source": "data:image/png;base64," + base64.b64encode(image).decode()}],
    }


if __name__ == "__main__":
    import os
    here = os.path.dirname(os.path.abspath(__file__))
    image = png(make_texture())
    assign_uvs()
    nodes = [("head", mesh(GROUPS["head"])), ("head swing=0.5 hinge=0,1.94,0.25", mesh(GROUPS["back"]))]
    with open(os.path.join(here, "outfits", "messy_bun_hair.glb"), "wb") as f:
        f.write(glb(nodes, image))
    with open(os.path.join(here, "outfits", "messy_bun_hair.toml"), "w") as f:
        f.write('name = "Messy bun"\nslot = "hair"\nscale = "0.9"\n')
    with open(os.path.join(here, "messy_bun_hair.bbmodel"), "w") as f:
        json.dump(bbmodel(image), f)
    n = sum(len(m[3]) // 3 for _, m in nodes)
    print("cubes", sum(len(v) for v in GROUPS.values()), "triangles", n)
