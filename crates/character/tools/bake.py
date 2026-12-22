#!/usr/bin/env python3
"""Makes assets/body.bin from the MakeHuman files. The files are CC0. See assets/SOURCES.md.

Use: python3 tools/bake.py <makehuman>/makehuman/data assets/body.bin
Needs numpy. The game does not run this script. Run it again only to change the body data.

Only adult shapes go into the file. The chest and pelvis of the body also stay out:
the base layer (vest and shorts) is always there instead.
"""

import json
import struct
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

CM = 10.0  # MakeHuman uses 1 dm. The game uses 1 cm.
MIN_DELTA = 0.004  # cm. A smaller move is not visible.

data, out = Path(sys.argv[1]), Path(sys.argv[2])


def read_obj(path):
    verts, uvs = [], []
    faces, face_uvs = defaultdict(list), defaultdict(list)
    group = None
    for line in open(path):
        p = line.split()
        if not p:
            continue
        if p[0] == "v":
            verts.append([float(x) for x in p[1:4]])
        elif p[0] == "vt":
            uvs.append([float(x) for x in p[1:3]])
        elif p[0] == "g":
            group = p[1]
        elif p[0] == "f":
            corners = [c.split("/") for c in p[1:]]
            faces[group].append([int(c[0]) - 1 for c in corners])
            face_uvs[group].append([int(c[1]) - 1 for c in corners])
    pack = lambda d: {k: np.array(v) for k, v in d.items()}
    return np.array(verts) * CM, np.array(uvs), pack(faces), pack(face_uvs)


V, UV, F, FT = read_obj(data / "3dobjs/base.obj")


def target(name):
    move = np.zeros_like(V)
    for line in open(data / "targets" / f"{name}.target"):
        if line[0] in "#\n":
            continue
        p = line.split()
        move[int(p[0])] = [float(x) * CM for x in p[1:4]]
    return move


# ---------------------------------------------------------------- the shape at the start
# The middle of all adult faces.
for gender in ("female", "male"):
    for face in ("african", "asian", "caucasian"):
        V += target(f"macrodetails/{face}-{gender}-young") / 6

targets = {}
for gender in ("female", "male"):
    # The difference between the two body types.
    targets[gender] = sum(target(f"macrodetails/{f}-{gender}-young") for f in ("african", "asian", "caucasian")) / 3
middle = (targets["female"] + targets["male"]) / 2
for gender in ("female", "male"):
    targets[gender] -= middle
    for muscle in ("min", "average", "max"):
        for weight in ("min", "average", "max"):
            if muscle == weight == "average":
                continue
            name = f"{gender}-{muscle}muscle-{weight}weight"
            targets[name] = target(f"macrodetails/universal-{gender}-young-{muscle}muscle-{weight}weight")
    for end in ("min", "max"):
        targets[f"{gender}-{end}height"] = target(
            f"macrodetails/height/{gender}-young-averagemuscle-averageweight-{end}height"
        )
for cup in ("min", "max"):
    targets[f"{cup}cup"] = target(f"breast/female-young-averagemuscle-averageweight-{cup}cup-averagefirmness")

# Each entry is one side of a slider. `*` is the left and the right side together.
SHAPES = """
measure/measure-shoulder-dist- decr incr
measure/measure-bust-circ- decr incr
measure/measure-waist-circ- decr incr
measure/measure-hips-circ- decr incr
measure/measure-thigh-circ- decr incr
measure/measure-calf-circ- decr incr
measure/measure-upperarm-circ- decr incr
measure/measure-neck-circ- decr incr
armslegs/upperlegs-height- decr incr
armslegs/lowerlegs-height- decr incr
buttocks/buttocks-volume- decr incr
head/head- oval round rectangular square triangular invertedtriangular diamond
head/head-scale-horiz- decr incr
head/head-fat- decr incr
forehead/forehead-scale-vert- decr incr
cheek/*-cheek-volume- decr incr
cheek/*-cheek-bones- decr incr
chin/chin-width- decr incr
chin/chin-height- decr incr
chin/chin-prominent- decr incr
chin/chin-bones- decr incr
chin/chin-jaw-drop- decr incr
chin/chin-cleft- decr incr
eyes/*-eye-scale- decr incr
eyes/*-eye-trans- in out down up
eyes/*-eye-corner1- down up
eyes/*-eye-corner2- down up
eyes/*-eye-height2- decr incr
eyes/*-eye-eyefold- down up
eyes/*-eye-epicanthus- in out
eyebrows/eyebrows-trans- down up backward forward
eyebrows/eyebrows-angle- down up
nose/nose-scale-horiz- decr incr
nose/nose-scale-vert- decr incr
nose/nose-scale-depth- decr incr
nose/nose-trans- down up
nose/nose-hump- decr incr
nose/nose-curve- concave convex
nose/nose-point- down up
nose/nose-point-width- decr incr
nose/nose-nostrils-width- decr incr
mouth/mouth-scale-horiz- decr incr
mouth/mouth-trans- down up
mouth/mouth-upperlip-volume- decr incr
mouth/mouth-lowerlip-volume- decr incr
mouth/mouth-upperlip-height- decr incr
mouth/mouth-lowerlip-height- decr incr
mouth/mouth-angles- down up
mouth/mouth-cupidsbow- decr incr
ears/*-ear-scale- decr incr
ears/*-ear-wing- decr incr
ears/*-ear-lobe- decr incr
ears/*-ear-shape- pointed round
ears/*-ear-rot- backward forward
"""
for line in SHAPES.split("\n"):
    if not line:
        continue
    stem, *ends = line.split()
    short = stem.split("/")[1].replace("*-", "")
    for end in ends:
        sides = ("l", "r") if "*" in stem else ("",)
        targets[short + end] = sum(target(stem.replace("*", s) + end) for s in sides)

# ---------------------------------------------------------------- bones
rig = json.load(open(data / "rigs/default.mhskel"))
weights = json.load(open(data / "rigs/default_weights.mhw"))["weights"]
# A point follows four bones at most. With more bones, the clothes get folds at the shoulder.
KEEP = ["root", "spine05", "spine04", "spine03", "spine02", "spine01", "neck01", "neck02", "neck03", "head"]
for s in "LR":
    KEEP += [f"eye.{s}", f"orbicularis03.{s}", f"orbicularis04.{s}", f"clavicle.{s}"]
    KEEP += [f"upperarm01.{s}", f"lowerarm01.{s}", f"lowerarm02.{s}", f"wrist.{s}"]
    KEEP += [f"finger{a}-{b}.{s}" for a in range(1, 6) for b in range(1, 4)]
    KEEP += [f"pelvis.{s}", f"upperleg01.{s}", f"lowerleg01.{s}", f"foot.{s}"]


def kept(bone):
    """The nearest bone that stays, from this bone up."""
    while bone not in KEEP:
        bone = rig["bones"][bone]["parent"]
    return bone


bones, todo = [], list(KEEP)
while todo:  # A parent comes before its children.
    b = todo.pop(0)
    parent = rig["bones"][b]["parent"]
    parent = kept(parent) if parent else None
    if parent is not None and parent not in bones:
        todo.append(b)
    else:
        bones.append(b)
parents = [bones.index(kept(rig["bones"][b]["parent"])) if rig["bones"][b]["parent"] else -1 for b in bones]
heads = [rig["joints"][rig["bones"][b]["head"]] for b in bones]
tails = [rig["joints"][rig["bones"][b]["tail"]] for b in bones]

W = np.zeros((len(V), len(bones)))
for b, pairs in weights.items():
    column = bones.index(kept(b))
    for index, value in pairs:
        W[index, column] += value
W /= np.maximum(W.sum(1, keepdims=True), 1e-9)


# The tights bend as the skin below them bends. Then the skin does not come through.
skin_points = np.unique(F["body"])
for i in np.unique(F["helper-tights"]):
    d = np.linalg.norm(V[skin_points] - V[i], axis=1)
    close = np.argsort(d)[:6]
    share = 1 / (d[close] + 0.2) ** 2
    W[i] = (W[skin_points[close]] * share[:, None]).sum(0) / share.sum()

# ---------------------------------------------------------------- clothes
# Clothes are cut from the MakeHuman helper shapes (tights and skirt), so they follow each slider.
# A cut is one number for each point: more than 0 stays. The unit is about 1 cm.
tights, skirt, body = F["helper-tights"], F["helper-skirt"], F["body"]
X, Y, Z = np.abs(V[:, 0]), V[:, 1], V[:, 2]
part = lambda *names: W[:, [i for i, b in enumerate(bones) if b.startswith(names)]].sum(1)
arm = part("upperarm", "lowerarm", "wrist", "finger")


def along(first, last):
    """cm from the head of the first bone toward the head of the last bone."""
    a, b = (V[heads[bones.index(f"{n}.L")]].mean(0) for n in (first, last))
    return (np.stack([X, Y, Z], 1) - a) @ (b - a) / np.linalg.norm(b - a), np.linalg.norm(b - a)


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


arm_cm, arm_length = along("upperarm01", "wrist")
leg_cm, leg_length = along("upperleg01", "foot")


def neck(width, front, back):
    """A round neck hole. `front` and `back` are the heights of its lowest points."""
    top = 61.5
    low = back + (front - back) * step(-3, 5, Z)
    r = np.sqrt((X / width) ** 2 + (np.maximum(top - Y, 0) / (top - low)) ** 2)
    return (r - 1) * width


def sleeve(share):
    return np.where(arm > 0.1, share * arm_length - arm_cm, 9)


def armhole(strap):
    """No sleeve. `strap` is the distance from the middle of the body to the edge on the shoulder."""
    r = np.hypot((X - strap - 8) / 8, (Y - 53) / 11.5)
    return np.minimum((r - 1) * 8, (0.5 - arm) * 12)


no_arms = (0.5 - arm) * 12
above = lambda height: Y - height
below = lambda height: height - Y
legs = lambda share: share * leg_length - leg_cm
TOPS = {
    "vest": [neck(8.0, 49.5, 54.0), armhole(12.0)],
    "tee": [neck(8.0, 55.0, 58.5), sleeve(0.36)],
    "long_sleeve": [neck(7.4, 56.0, 59.0), sleeve(0.96)],
    "scoop": [neck(10.5, 48.5, 54.0), sleeve(0.24)],
}
PICK = {
    "base_top": [neck(9.0, 48.0, 52.5), armhole(11.5), above(13.0)],
    "base_shorts": [no_arms, below(18.0), legs(0.27)],
    "shorts": [no_arms, below(17.0), legs(0.40)],
    "trousers": [no_arms, below(17.0), legs(0.96)],
    "shoe": [below(-74.0)],
    # Open above the foot.
    "flat_shoe": [below(-75.5), np.maximum((np.hypot((X - 22.2) / 3.9, (Z - 3.6) / 8.6) - 1) * 5, below(-80.0))],
    "boot": [below(-60.0)],
}
for name, cuts in TOPS.items():
    PICK[name] = cuts + [above(4.0)]
    PICK[f"{name}_in"] = cuts + [above(15.0)]
PICK_SKIRT = {"skirt_short": -28, "skirt_knee": -45, "skirt_long": -100}

# A point of the game is a mix of points of MakeHuman: {index: share}.
mixes = [{i: 1.0} for i in range(len(V))]
uv_mixes = [{i: 1.0} for i in range(len(UV))]
known = {}


def mix(store, a, b, t):
    key = (id(store), *((a, b, round(t, 6)) if a < b else (b, a, round(1 - t, 6))))
    if key not in known:
        total = defaultdict(float)
        for source, share in ((a, 1 - t), (b, t)):
            for i, w in store[source].items():
                total[i] += w * share
        known[key] = len(store)
        store.append(dict(total))
    return known[key]


def value(cut, point):
    return sum(cut[i] * w for i, w in mixes[point].items())


def clip(polygons, cut):
    result = []
    for points, uvs in polygons:
        values = [value(cut, p) for p in points]
        keep_p, keep_uv = [], []
        for k in range(len(points)):
            j = (k + 1) % len(points)
            if values[k] > 0:
                keep_p.append(points[k])
                keep_uv.append(uvs[k])
            if (values[k] > 0) != (values[j] > 0):
                t = values[k] / (values[k] - values[j])
                keep_p.append(mix(mixes, points[k], points[j], t))
                keep_uv.append(mix(uv_mixes, uvs[k], uvs[j], t))
        if len(keep_p) > 2:
            result.append((keep_p, keep_uv))
    return result


whole = lambda faces, uvs: [(list(p), list(t)) for p, t in zip(faces, uvs)]


def center(faces):
    return V[faces].mean(1)


def normal(faces):
    q = V[faces]
    n = np.cross(q[:, 2] - q[:, 0], q[:, 3] - q[:, 1])
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)


def nearest(faces):
    """For each face, the face of the tights that covers it, and the distance."""
    c, n = center(tights), normal(tights)
    index, distance = np.empty(len(faces), int), np.empty(len(faces))
    for i, (p, m) in enumerate(zip(center(faces), normal(faces))):
        d = np.linalg.norm(c - p, axis=1) + 3.0 * (n @ m < 0.2)
        index[i] = d.argmin()
        distance[i] = d.min()
    return index, distance


def hidden(name, margin):
    """Faces of the tights that are inside the clothes, away from the edges."""
    return np.min([c[tights].min(1) for c in PICK[name]], axis=0) > margin


under, distance = nearest(body)
close = distance < 5
# The skin goes some cm below the clothes, so its edge is never visible. Single faces do not stay.
# These body faces are always below the base layer, so they are not in the file.
waist = (Y[tights].max(1) < 22) & (Y[tights].min(1) > 9) & (arm[tights].max(1) < 0.1)
core = hidden("base_top", 3.0) | hidden("base_shorts", 3.0) | waist
removed = core[under] & close
for _ in range(6):
    count = np.zeros((len(V), 2), int)
    np.add.at(count, (body.ravel(), np.repeat(removed.astype(int), 4)), 1)
    removed = count[body, 1].sum(1) > count[body, 0].sum(1)
body_keep = np.flatnonzero(~removed)
under, close = under[body_keep], close[body_keep]

# The head has its own picture: x is the direction around the head, y is the height. The face is in the middle.
HEAD_LOW, HEAD_HIGH, HEAD_Z = 58.0, 86.0, 4.5
is_head = center(body[body_keep])[:, 1] > 60
turn = np.arctan2(V[:, 0], V[:, 2] - HEAD_Z) / (2 * np.pi) + 0.5
rise = (HEAD_HIGH - V[:, 1]) / (HEAD_HIGH - HEAD_LOW)
body_polygons = whole(body[body_keep], FT["body"][body_keep])
for face in np.flatnonzero(is_head):
    corners, _ = body_polygons[face]
    u = turn[corners]
    if u.max() - u.min() > 0.5:  # This face crosses the back of the head.
        u = np.where(u < 0.5, u + 1, u)
    head_uvs = []
    for a, i in zip(u, corners):
        head_uvs.append(len(uv_mixes))
        uv_mixes.append((float(a), float(rise[i])))
    body_polygons[face] = (corners, head_uvs)

meshes = {
    "body": body_polygons,
    "eye_l": whole(F["helper-l-eye"], FT["helper-l-eye"]),
    "eye_r": whole(F["helper-r-eye"], FT["helper-r-eye"]),
}
for s in "lr":
    parts = [f"helper-{s}-eyelashes-{i}" for i in (1, 2)]
    meshes[f"lashes_{s}"] = sum((whole(F[p], FT[p]) for p in parts), [])
covers = {}
for name, cuts in PICK.items():
    polygons = whole(tights, FT["helper-tights"])
    for cut in cuts:
        polygons = clip(polygons, cut)
    meshes[name] = polygons
    if not name.startswith("base"):
        covers[name] = np.flatnonzero(hidden(name, 2.0)[under] & close)
for name, height in PICK_SKIRT.items():
    chosen = center(skirt)[:, 1] > height
    meshes[name] = whole(skirt[chosen], FT["helper-skirt"][chosen])

# ---------------------------------------------------------------- points
used = sorted({p for m in meshes.values() for points, _ in m for p in points})
first = {}
for i, m in enumerate(uv_mixes):  # Corners with the same place in the picture share it.
    if isinstance(m, tuple):
        first.setdefault(m, i)
same = lambda i: first[uv_mixes[i]] if isinstance(uv_mixes[i], tuple) else i
meshes = {n: [(p, [same(i) for i in uvs]) for p, uvs in m] for n, m in meshes.items()}
used_uv = sorted({p for m in meshes.values() for _, uvs in m for p in uvs})
new = {old: i for i, old in enumerate(used)}
new_uv = {old: i for i, old in enumerate(used_uv)}
middle_of = lambda group: {i: 1 / len(group) for i in group}
points = [mixes[i] for i in used] + [middle_of(g) for g in heads + tails]


def gather(a, chosen=None):
    return np.array([sum(a[i] * w for i, w in p.items()) for p in (points if chosen is None else chosen)])


# ---------------------------------------------------------------- the file
blob, header = bytearray(), {"points": len(points), "used": len(used), "uvs": len(used_uv)}


def add(array, kind):
    while len(blob) % 4:
        blob.append(0)
    start = len(blob)
    blob.extend(np.ascontiguousarray(array).astype(kind).tobytes())
    return start


uv = [m if isinstance(m, tuple) else gather(UV, [m])[0] for m in (uv_mixes[i] for i in used_uv)]
header["position"] = add(gather(V), "<f4")
header["uv"] = add(uv, "<f4")
w = gather(W)[: len(used)]
order = np.argsort(-w, axis=1)[:, :4]
top = np.take_along_axis(w, order, 1)
top /= top.sum(1, keepdims=True)
header["joint_index"] = add(order, "u1")
header["joint_weight"] = add(top, "<f4")
header["bones"] = [{"name": b, "parent": p} for b, p in zip(bones, parents)]
header["meshes"] = {}
for name, polygons in meshes.items():
    header["meshes"][name] = {
        "faces": len(polygons),
        "sides": add([len(p) for p, _ in polygons], "u1"),
        "corners": sum(len(p) for p, _ in polygons),
        "corner": add([new[i] for p, _ in polygons for i in p], "<u2"),
        "corner_uv": add([new_uv[i] for _, uvs in polygons for i in uvs], "<u2"),
        "hides": add(covers.get(name, []), "<u2"),
        "hides_count": len(covers.get(name, [])),
    }
header["head_faces"] = add(is_head, "u1")
header["head_picture"] = {"low": HEAD_LOW, "high": HEAD_HIGH, "z": HEAD_Z}
header["targets"] = {}
for name, move in targets.items():
    move = gather(move)
    index = np.flatnonzero(np.abs(move).max(1) > MIN_DELTA)
    if len(index) == 0:
        raise SystemExit(f"{name} moves nothing")
    scale = float(np.abs(move[index]).max() / 32767)
    header["targets"][name] = {
        "count": len(index), "scale": scale,
        "index": add(index, "<u2"), "move": add(np.round(move[index] / scale), "<i2"),
    }

text = json.dumps(header, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
out.write_bytes(b"LWCH" + struct.pack("<I", len(text)) + text + blob)
print(f"{out}: {out.stat().st_size / 1e6:.2f} MB, {len(points)} points, {len(bones)} bones, {len(targets)} targets")
for name, info in header["meshes"].items():
    print(f"  {name}: {info['faces']} faces, hides {info['hides_count']} body faces")
