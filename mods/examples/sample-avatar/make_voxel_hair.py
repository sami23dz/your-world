#!/usr/bin/env python3
"""Writes outfits/voxel_hair.glb: hair made of small cubes, as a tutorial for avatar pieces.

Run:  python3 make_voxel_hair.py
It shows the idea, not the tool: make real pieces in Blockbench or MagicaVoxel and export glTF.
Rules are at the top of src/avatar.rs. Units are metres, the character is 1.8 tall and faces +Z.
"""
import json, random, struct

V = 0.028                      # cube size, about half a body pixel
random.seed(7)
HEAD_BOTTOM, HEAD_TOP, HEAD_HALF = 1.294, 1.8, 0.253


def grid(x0, x1, y0, y1, z0, z1):
    n = lambda a, b: range(int(round(a / V)), int(round(b / V)))
    return {(i, j, k) for i in n(x0, x1) for j in n(y0, y1) for k in n(z0, z1)}


H = HEAD_HALF
still = set()
still |= grid(-H - V, H + V, HEAD_TOP - V, HEAD_TOP + 2 * V, -H - V, H + V)          # cap
still |= grid(-H - V, H + V, HEAD_BOTTOM + 0.12, HEAD_TOP, -H - V, -H)                # back (glTF back is -Z)
still |= grid(-H - V, -H, HEAD_BOTTOM + 0.15, HEAD_TOP, -H, H - 0.05)                 # sides
still |= grid(H, H + V, HEAD_BOTTOM + 0.15, HEAD_TOP, -H, H - 0.05)
still |= grid(-H - V, H + V, HEAD_TOP - 0.11, HEAD_TOP, H, H + V)                     # fringe
for x in (-0.14, -0.04, 0.08):
    still |= grid(x, x + 2 * V, HEAD_TOP - 0.17, HEAD_TOP - 0.1, H, H + V)
hanging = set()
for x0, drop in ((-0.2, 0.2), (-0.1, 0.28), (0.0, 0.22), (0.1, 0.3), (0.18, 0.2)):
    hanging |= grid(x0, x0 + 3 * V, HEAD_BOTTOM + 0.12 - drop, HEAD_BOTTOM + 0.15, -H - 2 * V, -H - V)

FACES = [((1, 0, 0), [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)]),
         ((-1, 0, 0), [(0, 0, 1), (0, 1, 1), (0, 1, 0), (0, 0, 0)]),
         ((0, 1, 0), [(0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)]),
         ((0, -1, 0), [(0, 0, 1), (0, 0, 0), (1, 0, 0), (1, 0, 1)]),
         ((0, 0, 1), [(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]),
         ((0, 0, -1), [(1, 0, 0), (0, 0, 0), (0, 1, 0), (1, 1, 0)])]


def mesh(cells):
    pos, nor, col, idx = [], [], [], []
    for (i, j, k) in sorted(cells):
        tone = random.choice([0.10, 0.13, 0.16, 0.115])
        for (nx, ny, nz), corners in FACES:
            if (i + nx, j + ny, k + nz) in cells:
                continue
            base = len(pos)
            for (a, b, c) in corners:
                pos.append(((i + a) * V, (j + b) * V, (k + c) * V))
                nor.append((nx, ny, nz))
                col.append((tone * 1.2, tone * 0.85, tone * 0.7, 1.0))
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    return pos, nor, col, idx


def glb(nodes):
    """nodes: list of (name, (pos, nor, col, idx))."""
    blob, views, accessors, meshes, jn = bytearray(), [], [], [], []

    def add(data, target, ctype, ncomp, count, extra=None):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), "target": target})
        blob.extend(data)
        a = {"bufferView": len(views) - 1, "componentType": ctype, "count": count, "type": ncomp}
        a.update(extra or {})
        accessors.append(a)
        return len(accessors) - 1

    for n, (name, (pos, nor, col, idx)) in enumerate(nodes):
        flat = [c for p in pos for c in p]
        a_pos = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC3", len(pos),
                    {"min": [min(p[i] for p in pos) for i in range(3)], "max": [max(p[i] for p in pos) for i in range(3)]})
        flat = [c for p in nor for c in p]
        a_nor = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC3", len(nor))
        flat = [c for p in col for c in p]
        a_col = add(struct.pack(f"<{len(flat)}f", *flat), 34962, 5126, "VEC4", len(col))
        a_idx = add(struct.pack(f"<{len(idx)}I", *idx), 34963, 5125, "SCALAR", len(idx))
        meshes.append({"primitives": [{"attributes": {"POSITION": a_pos, "NORMAL": a_nor, "COLOR_0": a_col}, "indices": a_idx, "mode": 4}]})
        jn.append({"name": name, "mesh": n})
    doc = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(jn)))}], "nodes": jn,
           "meshes": meshes, "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}]}
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    blob.extend(b"\0" * (-len(blob) % 4))
    body = struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    return struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body


out = glb([("head", mesh(still)), ("head swing=0.4 hinge=0,1.75,-0.2", mesh(hanging))])
open("outfits/voxel_hair.glb", "wb").write(out)
print(len(out), "bytes")
