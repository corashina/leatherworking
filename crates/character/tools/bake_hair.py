#!/usr/bin/env python3
"""Makes assets/hair.bin and assets/hair/*.png from CC0 hair for MakeHuman. See assets/SOURCES.md.

Use: python3 tools/bake_hair.py <makehuman>/makehuman/data <system assets>.zip <hair01>.zip assets
Needs numpy and Pillow. Run it after tools/bake.py. The game does not run this script.

A hair point keeps its place beside the nearest points of `body.bin`, so the hair follows the sliders.
Only files with CC0 in their own header are used. Some files in the packs have other licences.
"""

import io
import json
import struct
import sys
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

CM = 10.0
NEAR = 6

data, system, extra, out = Path(sys.argv[1]), zipfile.ZipFile(sys.argv[2]), zipfile.ZipFile(sys.argv[3]), Path(sys.argv[4])

# The name in the game, the folder in the pack, and the picture. Some styles share a picture.
STYLES = [
    ("combed_back", system, "short04"),
    ("quiff", system, "short01"),
    ("short", system, "short02"),
    ("side_part", system, "short03"),
    ("bob", system, "bob02"),
    ("layered_bob", system, "bob01"),
    ("inverted_bob", extra, "toigo_inverted_bob"),
    ("fringe_bob", extra, "toigo_blunt_bob_with_bangs"),
    ("curled_bob", extra, "toigo_curled_under_bob_with_bangs"),
    ("shoulder", system, "long01"),
    ("long", system, "long01"),
    ("waves", system, "long01"),
    ("ponytail", system, "ponytail01"),
    ("braid", system, "braid01"),
]
# A finer mesh for forms that the source mesh is too coarse for.
FINER = {"waves": 1}
PICTURE_OF = {
    "fringe_bob": "bob_strands", "curled_bob": "bob_strands", "inverted_bob": "bob_strands",
    "shoulder": "long", "waves": "long",
}


def shoulder(P):
    """Shorter below the chin. The long hair lies on the shoulders, so the wide part comes in."""
    low = np.clip(63 - P[:, 1], 0, None)
    P = P.copy()
    P[:, 1] += low * 0.82
    middle = np.array([0, 2.5])
    side = P[:, [0, 2]] - middle
    wide = np.linalg.norm(side, axis=1)
    most = 10.5
    narrow = np.where(wide > most, most + (wide - most) * 0.15, wide) / np.maximum(wide, 0.1)
    part = np.clip((70 - P[:, 1]) / 8, 0, 1)
    P[:, [0, 2]] = middle + side * (1 + (narrow - 1) * part)[:, None]
    return P


def waves(P):
    """Waves that start at the eyes and become larger."""
    around = np.arctan2(P[:, 0], P[:, 2] - 3)
    size = np.clip((76 - P[:, 1]) / 12, 0, 1) * 0.75
    turn = P[:, 1] * 0.95 + np.sin(around * 5) * 1.1
    P = P.copy()
    out = 0.8 * np.sin(turn) + 0.7
    P[:, 0] += size * (np.sin(around) * out + np.cos(around) * np.cos(turn))
    P[:, 2] += size * (np.cos(around) * out - np.sin(around) * np.cos(turn))
    P[:, 1] += np.clip(60 - P[:, 1], 0, None) * 0.25
    return P


CHANGED = {"shoulder": shoulder, "waves": waves}


def points_of(lines):
    return np.array([[float(x) for x in l.split()[1:4]] for l in lines if l.startswith("v ")]) * CM


# The same start shape as in bake.py.
V = points_of(open(data / "3dobjs/base.obj"))
for gender in ("female", "male"):
    for face in ("african", "asian", "caucasian"):
        for line in open(data / "targets/macrodetails" / f"{face}-{gender}-young.target"):
            if line[0] not in "#\n":
                p = line.split()
                V[int(p[0])] += np.array([float(x) for x in p[1:4]]) * CM / 6

raw = (out / "body.bin").read_bytes()
length = struct.unpack("<I", raw[4:8])[0]
body = json.loads(raw[8 : 8 + length])
body_points = np.frombuffer(raw, "<f4", body["used"] * 3, 8 + length + body["position"]).reshape(-1, 3)


def text(pack, folder, ending):
    name = next(n for n in pack.namelist() if n.startswith(f"hair/{folder}/") and n.endswith(ending))
    return pack.read(name).decode("utf8", "replace").splitlines()


def place(pack, folder):
    """The points of the hair on the start shape."""
    for ending in (".mhclo", ".obj", ".mhmat"):
        top = " ".join(l for l in text(pack, folder, ending)[:40] if l.startswith("#")).upper()
        top = top.replace("CC-0", "CC0")
        # The material file of some styles has no licence line. The other two must have one.
        if any(w in top for w in ("AGPL", "CC BY", "CC_BY", "CC-BY")) or "CC0" not in top and ending != ".mhmat":
            raise SystemExit(f"{folder}{ending} is not CC0")
    lines = text(pack, folder, ".mhclo")
    scale, points = np.ones(3), []
    for line in lines:
        p = line.split()
        if not p or p[0].startswith("#"):
            continue
        if p[0] in ("x_scale", "y_scale", "z_scale"):
            axis = "xyz".index(p[0][0])
            scale[axis] = abs(V[int(p[1]), axis] - V[int(p[2]), axis]) / CM / float(p[3])
        elif p[0] == "delete_verts":
            break
        elif p[0].isdigit():
            if len(p) == 1:
                points.append(V[int(p[0])])
            else:
                ids, w = [int(x) for x in p[:3]], [float(x) for x in p[3:6]]
                offset = np.array([float(x) for x in p[6:9]]) if len(p) >= 9 else np.zeros(3)
                points.append(sum(V[i] * a for i, a in zip(ids, w)) + offset * scale * CM)
    return np.array(points)


blob, header = bytearray(), {}


def add(array, kind):
    while len(blob) % 4:
        blob.append(0)
    start = len(blob)
    blob.extend(np.ascontiguousarray(array).astype(kind).tobytes())
    return start


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-9)


def finer(P, faces):
    """One step of Catmull and Clark. A face is a list of (point, (u, v))."""
    edges = {}
    for f, face in enumerate(faces):
        for k, (a, _) in enumerate(face):
            b = face[(k + 1) % len(face)][0]
            edges.setdefault((min(a, b), max(a, b)), []).append(f)
    middle = np.array([P[[a for a, _ in face]].mean(0) for face in faces])
    around = [[] for _ in P]
    for f, face in enumerate(faces):
        for a, _ in face:
            around[a].append(f)
    near, border = [[] for _ in P], [[] for _ in P]
    for (a, b), fs in edges.items():
        for p, q in ((a, b), (b, a)):
            near[p].append(q)
            if len(fs) != 2:
                border[p].append(q)
    new = P.copy()
    for i in range(len(P)):
        n = len(near[i])
        if len(border[i]) == 2:
            new[i] = P[i] * 0.75 + P[border[i]].mean(0) * 0.25
        elif n and not border[i]:
            new[i] = P[i] * (n - 2) / n + P[near[i]].mean(0) / n + middle[around[i]].mean(0) / n
    number = {}
    edge_points = []
    for (a, b), fs in edges.items():
        number[a, b] = len(P) + len(faces) + len(edge_points)
        half = (P[a] + P[b]) / 2
        edge_points.append((half + middle[fs].mean(0)) / 2 if len(fs) == 2 else half)
    out_faces = []
    for f, face in enumerate(faces):
        uv = np.array([t for _, t in face])
        for k in range(len(face)):
            before, (a, _), after = face[k - 1][0], face[k], face[(k + 1) % len(face)][0]
            half = lambda i, j: tuple((uv[i] + uv[j]) / 2)
            out_faces.append([
                (a, tuple(uv[k])),
                (number[min(a, after), max(a, after)], half(k, (k + 1) % len(face))),
                (len(P) + f, tuple(uv.mean(0))),
                (number[min(a, before), max(a, before)], half(k - 1, k)),
            ])
    return np.concatenate([new, middle, edge_points]), out_faces


for name, pack, folder in STYLES:
    P = place(pack, folder)
    uvs, corners, faces, polygons = [], {}, [], []
    for line in text(pack, folder, ".obj"):
        p = line.split()
        if p and p[0] == "vt":
            uvs.append([float(p[1]), 1 - float(p[2])])
        elif p and p[0] == "f":
            pairs = [[int(x) - 1 for x in c.split("/")[:2]] for c in p[1:]]
            polygons.append([(a, uvs[b]) for a, b in pairs])
    polygons = [[(a, tuple(uv)) for a, uv in face] for face in polygons]
    for _ in range(FINER.get(name, 0)):
        P, polygons = finer(P, polygons)
    P = CHANGED.get(name, lambda P: P)(P)
    for polygon in polygons:
        face = [corners.setdefault(key, len(corners)) for key in polygon]
        faces += [[face[0], face[k], face[k + 1]] for k in range(1, len(face) - 1)]
    keys, T = list(corners), np.array(faces)
    point = np.array([k[0] for k in keys])
    uv = np.array([k[1] for k in keys])
    normal = np.zeros_like(P)
    t = point[T]
    area = np.cross(P[t[:, 1]] - P[t[:, 0]], P[t[:, 2]] - P[t[:, 0]])
    for k in range(3):
        np.add.at(normal, t[:, k], area)
    # Hair is thin strips. Normals that also look away from the head make them one soft form.
    middle = np.stack([P[:, 0] * 0, np.clip(P[:, 1], 30, 77), P[:, 0] * 0 + 3.5], 1)
    away = unit(P - middle)
    normal = unit(normal)
    normal *= np.where((normal * away).sum(1, keepdims=True) < 0, -1, 1)
    normal = unit(normal * 0.6 + away * 0.4)

    near = np.empty((len(P), NEAR), int)
    share = np.empty((len(P), NEAR))
    for start in range(0, len(P), 512):
        d = np.linalg.norm(P[start : start + 512, None] - body_points[None], axis=2)
        order = np.argpartition(d, NEAR, axis=1)[:, :NEAR]
        near[start : start + 512] = order
        share[start : start + 512] = 1 / (np.take_along_axis(d, order, 1) + 1.0) ** 2
    share /= share.sum(1, keepdims=True)
    header[name] = {
        "points": len(P), "position": add(P, "<f4"), "normal": add(np.round(normal * 127), "i1"),
        "near": add(near, "<u2"), "share": add(np.round(share * 255), "u1"),
        "corners": len(keys), "point": add(point, "<u2"), "uv": add(uv, "<f4"),
        "triangles": len(T), "triangle": add(T, "<u2"), "picture": PICTURE_OF.get(name, name),
    }
    print(f"{name}: {len(P)} points, {len(T)} triangles, y {P[:, 1].min():.0f} to {P[:, 1].max():.0f}")

text_ = json.dumps(header, separators=(",", ":")).encode()
text_ += b" " * (-len(text_) % 4)
(out / "hair.bin").write_bytes(b"LWHR" + struct.pack("<I", len(text_)) + text_ + blob)

# The pictures: only light and cover. The game adds the colour.
(out / "hair").mkdir(exist_ok=True)
done = set()
for name, pack, folder in STYLES:
    picture = PICTURE_OF.get(name, name)
    if picture in done:
        continue
    done.add(picture)
    line = next(l for l in text(pack, folder, ".mhmat") if l.startswith("diffuseTexture"))
    image = Image.open(io.BytesIO(pack.read(f"hair/{folder}/{line.split(maxsplit=1)[1].strip()}"))).convert("RGBA")
    image.thumbnail((1024, 1024), Image.LANCZOS)
    a = np.asarray(image).astype(float) / 255
    # Almost clear places show as thin lines, so make them fully clear.
    cover = np.clip((a[..., 3] - 0.15) / 0.85, 0, 1)
    light = (a[..., :3] @ [0.3, 0.59, 0.11])
    solid = cover > 0.5
    middle, spread = light[solid].mean(), light[solid].std()
    light = np.where(cover > 0.05, 0.66 + (light - middle) / max(spread, 0.02) * 0.13, 0.62).clip(0.15, 1)
    pixels = np.stack([np.round(light * 31) * 8.2, np.round(cover * 15) * 17], 2).clip(0, 255).astype(np.uint8)
    path = out / "hair" / f"{picture}.png"
    Image.fromarray(pixels, "LA").save(path, optimize=True)
    print(f"{path}: {pixels.shape[1]} x {pixels.shape[0]}, {path.stat().st_size // 1000} kB, clear {1 - solid.mean():.2f}, spread {spread:.3f}")
print(f"hair.bin: {(out / 'hair.bin').stat().st_size / 1e6:.2f} MB")
