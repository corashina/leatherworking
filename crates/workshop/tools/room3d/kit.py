"""Simple shapes and paints for the room, in Blender.

Space: 1 unit = 1 m. x is to the right, y is to the back wall, z is up. The bench top is at z = 0.
Each point has two values for its paint: `grain` (the place in the wood, x is along the grain) and
`part` (a random number, one for each part). Thus all parts can become one mesh before the bake.
"""

import math
import random

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

RNG = random.Random(7)
PARTS = []


def rand(low, high):
    return RNG.uniform(low, high)


# ---------------------------------------------------------------- paints

PAINTS = {}


class Nodes:
    """A short way to write shader nodes."""

    def __init__(self, tree):
        self.tree = tree

    def new(self, kind, _in=None, **values):
        node = self.tree.nodes.new(kind)
        for key, value in values.items():
            setattr(node, key, value)
        for key, value in (_in or {}).items():
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[key])
            else:
                node.inputs[key].default_value = value
        return node

    def grain(self):
        return self.new("ShaderNodeAttribute", attribute_name="grain").outputs["Vector"]

    def part(self):
        return self.new("ShaderNodeAttribute", attribute_name="part").outputs["Fac"]

    def stretch(self, vector, scale):
        return self.new("ShaderNodeVectorMath", {0: vector, 1: scale}, operation="MULTIPLY").outputs[0]

    def noise(self, vector, scale, detail=6.0, rough=0.6, bend=0.0):
        inputs = {"Vector": vector, "Scale": scale, "Detail": detail, "Roughness": rough, "Distortion": bend}
        return self.new("ShaderNodeTexNoise", inputs).outputs["Fac"]

    def ramp(self, value, stops):
        node = self.new("ShaderNodeValToRGB", {"Fac": value})
        ends = node.color_ramp.elements
        while len(ends) < len(stops):
            ends.new(0.5)
        for end, (at, color) in zip(ends, stops):
            end.position, end.color = at, rgba(color)
        return node.outputs["Color"]

    def mix(self, a, b, share, how="MIX"):
        node = self.new("ShaderNodeMix", data_type="RGBA", blend_type=how, clamp_result=False)
        sockets = [s for s in node.inputs if s.enabled]
        for socket, value in zip(sockets, (share, a, b)):
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, socket)
            else:
                socket.default_value = value if socket.type == "VALUE" else rgba(value)
        return next(s for s in node.outputs if s.enabled)

    def math(self, a, b, how):
        return self.new("ShaderNodeMath", {0: a, 1: b}, operation=how).outputs[0]

    def range(self, value, low, high, to_low, to_high):
        inputs = {"Value": value, "From Min": low, "From Max": high, "To Min": to_low, "To Max": to_high}
        return self.new("ShaderNodeMapRange", inputs).outputs[0]

    def bump(self, height, mm, strength=1.0):
        return self.new("ShaderNodeBump", {"Height": height, "Distance": mm / 1000, "Strength": strength}).outputs[0]


def rgba(color):
    return (*color[:3], 1.0)


# The game adds small detail from a texture. Each kind is one of its colours.
FIBRES, PORES, WEAVE = 0, 1, 2


def paint(name, make, gloss=0.0, metal=0.0, detail=(PORES, 0.0)):
    """Makes a paint one time. `gloss` and `metal` are for the reflections in the game."""
    if name not in PAINTS:
        material = bpy.data.materials.new(name)
        material.use_nodes = True
        nodes = Nodes(material.node_tree)
        base = material.node_tree.nodes["Principled BSDF"]
        base.inputs["Roughness"].default_value = 0.8
        base.inputs["Specular IOR Level"].default_value = 0.2
        make(nodes, base)
        material["finish"] = [gloss, metal, float(detail[0]), detail[1]]
        PAINTS[name] = material
    return PAINTS[name]


def link(nodes, socket, base, name):
    nodes.tree.links.new(socket, base.inputs[name])


def wood(name, light, dark, gloss=0.25, spread=0.35, worn=0.0):
    def make(n, base):
        place, part = n.grain(), n.part()
        rings = n.noise(n.stretch(place, (0.5, 7.0, 7.0)), 1.6, 3.0, 0.5, 1.2)
        rings = n.math(n.math(rings, 9.0, "MULTIPLY"), 1.0, "PINGPONG")
        fibre = n.noise(n.stretch(place, (4.0, 130.0, 130.0)), 1.0, 3.0, 0.6)
        large = n.noise(n.stretch(place, (0.8, 4.0, 4.0)), 2.0, 4.0)
        value = n.math(n.math(rings, 0.42, "MULTIPLY"), n.math(fibre, 0.5, "MULTIPLY"), "ADD")
        value = n.math(value, n.math(large, 0.3, "MULTIPLY"), "ADD")
        color = n.ramp(value, [(0.28, dark), (0.78, light)])
        shade = n.range(part, 0.0, 1.0, 1.0 - spread, 1.0 + spread * 0.6)
        color = n.mix(color, n.new("ShaderNodeCombineColor", {0: shade, 1: shade, 2: shade}).outputs[0], 1.0, "MULTIPLY")
        if worn:
            spots = n.range(n.noise(n.stretch(place, (1.0, 2.0, 2.0)), 3.0, 8.0, 0.7), 0.5, 0.72, 0.0, worn)
            color = n.mix(color, [c * 1.5 + 0.03 for c in light], spots)
        link(n, color, base, "Base Color")
        link(n, n.bump(n.math(fibre, rings, "ADD"), 0.5, 0.6), base, "Normal")

    return paint(name, make, gloss, detail=(FIBRES, 0.6))


def painted(name, color, gloss=0.3, worn=0.25, under=(0.32, 0.2, 0.11)):
    """Paint on wood. The wood shows where hands touch it."""

    def make(n, base):
        place, part = n.grain(), n.part()
        fibre = n.noise(n.stretch(place, (3.0, 60.0, 60.0)), 1.0, 4.0)
        spots = n.noise(n.stretch(place, (2.0, 9.0, 9.0)), 2.2, 9.0, 0.72)
        shade = n.range(part, 0.0, 1.0, 0.82, 1.1)
        color_ = n.mix(color, n.new("ShaderNodeCombineColor", {0: shade, 1: shade, 2: shade}).outputs[0], 1.0, "MULTIPLY")
        dirt = n.range(spots, 0.3, 0.7, 0.8, 1.12)
        color_ = n.mix(color_, n.new("ShaderNodeCombineColor", {0: dirt, 1: dirt, 2: dirt}).outputs[0], 1.0, "MULTIPLY")
        color_ = n.mix(color_, under, n.range(spots, 0.665, 0.69, 0.0, worn * 3))
        link(n, color_, base, "Base Color")
        link(n, n.bump(n.math(fibre, spots, "ADD"), 0.4, 0.5), base, "Normal")

    return paint(name, make, gloss, detail=(FIBRES, 0.28))


def rough(name, color, second=None, scale=9.0, gloss=0.0, bump_mm=1.5, spread=0.15, metal=0.0, fine=90.0, detail=(PORES, 0.4)):
    """Plaster, stone, clay, cloth, leather and iron: two colours in soft spots, and small bumps."""
    second = second or [c * 0.72 for c in color]

    def make(n, base):
        place, part = n.grain(), n.part()
        spots = n.noise(place, scale, 8.0, 0.65)
        small = n.noise(place, fine, 5.0, 0.6)
        color_ = n.ramp(n.math(n.math(spots, 0.8, "MULTIPLY"), n.math(small, 0.2, "MULTIPLY"), "ADD"), [(0.36, second), (0.64, color)])
        shade = n.range(part, 0.0, 1.0, 1.0 - spread, 1.0 + spread)
        color_ = n.mix(color_, n.new("ShaderNodeCombineColor", {0: shade, 1: shade, 2: shade}).outputs[0], 1.0, "MULTIPLY")
        link(n, color_, base, "Base Color")
        link(n, n.bump(n.math(spots, small, "ADD"), bump_mm, 0.7), base, "Normal")

    return paint(name, make, gloss, metal, detail)


def bright(name, color, strength):
    def make(n, base):
        base.inputs["Base Color"].default_value = rgba(color)
        base.inputs["Emission Color"].default_value = rgba(color)
        base.inputs["Emission Strength"].default_value = strength

    return paint(name, make)


def leaf(name, color, vein=(0.35, 0.45, 0.16)):
    def make(n, base):
        place, part = n.grain(), n.part()
        cross = n.new("ShaderNodeSeparateXYZ", {0: place}).outputs[1]
        middle = n.range(n.math(cross, 0.0, "ABSOLUTE") if False else n.math(cross, 2.0, "MULTIPLY"), 0.0, 0.12, 0.55, 0.0)
        shade = n.range(part, 0.0, 1.0, 0.65, 1.35)
        color_ = n.mix(color, n.new("ShaderNodeCombineColor", {0: shade, 1: shade, 2: shade}).outputs[0], 1.0, "MULTIPLY")
        link(n, n.mix(color_, vein, middle), base, "Base Color")
        # Light goes through a leaf.
        clear = n.new("ShaderNodeBsdfTranslucent", {"Color": rgba([c * 1.6 for c in color])}).outputs[0]
        out = n.tree.nodes["Material Output"]
        both = n.new("ShaderNodeMixShader", {0: 0.35, 1: base.outputs[0], 2: clear}).outputs[0]
        n.tree.links.new(both, out.inputs["Surface"])

    return paint(name, make, 0.15)


# ---------------------------------------------------------------- shapes


def place(at=(0, 0, 0), turn=(0, 0, 0), size=(1, 1, 1)):
    """`turn` is in degrees, around x, then y, then z."""
    x, y, z = (math.radians(a) for a in turn)
    rotation = Matrix.Rotation(z, 4, "Z") @ Matrix.Rotation(y, 4, "Y") @ Matrix.Rotation(x, 4, "X")
    return Matrix.Translation(at) @ rotation @ Matrix.Diagonal((*size, 1))


# A group moves all parts that are made inside it.
STACK = [Matrix.Identity(4)]


class group:
    def __init__(self, at=(0, 0, 0), turn=(0, 0, 0), size=(1, 1, 1)):
        self.matrix = place(at, turn, size)

    def __enter__(self):
        STACK.append(STACK[-1] @ self.matrix)

    def __exit__(self, *_):
        STACK.pop()


def add(bm, material, at=(0, 0, 0), turn=(0, 0, 0), size=(1, 1, 1), grain=None, smooth=40.0, dense=1.0, kind="room"):
    """Makes a part. `grain`: the axis of the wood, else the longest. `dense`: pixels for this part."""
    mesh = bpy.data.meshes.new("part")
    bm.to_mesh(mesh)
    bm.free()
    count = len(mesh.vertices)
    points = np.empty(count * 3, np.float32)
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    if grain is None:
        grain = int(np.argmax(np.ptp(points * np.array(size), axis=0)))
    order = [grain, (grain + 1) % 3, (grain + 2) % 3]
    local = (points * np.array(size))[:, order] + np.array([rand(0, 40) for _ in range(3)])
    if kind == "leaf":
        local = points.copy()
        local[:, 1] = np.abs(local[:, 1])
    mesh.attributes.new("grain", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", local.astype(np.float32).ravel())
    mesh.attributes.new("part", "FLOAT", "POINT").data.foreach_set("value", np.full(count, rand(0, 1), np.float32))
    mesh.attributes.new("dense", "FLOAT", "FACE").data.foreach_set("value", np.full(len(mesh.polygons), dense, np.float32))
    mesh.materials.append(material)
    mesh.shade_smooth()
    mesh.set_sharp_from_angle(angle=math.radians(smooth))
    mesh.transform(STACK[-1] @ place(at, turn, size))
    if (STACK[-1] @ place(at, turn, size)).determinant() < 0:
        mesh.flip_normals()
    thing = bpy.data.objects.new("part", mesh)
    thing["kind"] = kind
    bpy.context.scene.collection.objects.link(thing)
    PARTS.append(thing)
    return thing


def rounded(bm, by, steps=2):
    if by > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=by, segments=steps, profile=0.6, affect="EDGES", clamp_overlap=True)
    return bm


def box(size, material, at=(0, 0, 0), turn=(0, 0, 0), round_=0.003, steps=2, wild=0.0, **more):
    """`at` is the middle. `wild` moves the points a little, as with hand work."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector(a * b for a, b in zip(v.co, size))
        if wild:
            v.co += Vector(rand(-wild, wild) for _ in range(3))
    rounded(bm, min(round_, min(size) * 0.45), steps)
    return add(bm, material, at, turn, **more)


def span(low, high, material, **more):
    """A box from corner to corner."""
    size = [b - a for a, b in zip(low, high)]
    return box(size, material, [(a + b) / 2 for a, b in zip(low, high)], **more)


def lathe(profile, material, at=(0, 0, 0), turn=(0, 0, 0), sides=32, wave=None, **more):
    """`profile`: radius and height of each ring, from the bottom to the top."""
    bm = bmesh.new()
    rings = []
    for radius, high in profile:
        if radius < 1e-5:
            rings.append([bm.verts.new((0, 0, high))])
            continue
        ring = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            r = radius * (wave(a, high) if wave else 1.0)
            ring.append(bm.verts.new((r * math.cos(a), r * math.sin(a), high)))
        rings.append(ring)
    for low, up in zip(rings, rings[1:]):
        for k in range(sides):
            j = (k + 1) % sides
            corners = [low[k % len(low)], low[j % len(low)], up[j % len(up)], up[k % len(up)]]
            corners = list(dict.fromkeys(corners))
            if len(corners) > 2:
                bm.faces.new(corners)
    for ring, down in ((rings[0], True), (rings[-1], False)):
        if len(ring) > 2:
            bm.faces.new(ring[::-1] if down else ring)
    return add(bm, material, at, turn, **{"grain": 2, **more})


def rod(a, b, radius, material, sides=16, end=0.0015, top=None, **more):
    """A round rod between two points. `top` is the radius at `b`."""
    a, b = Vector(a), Vector(b)
    long, top = (b - a).length, radius if top is None else top
    end = min(end, long / 3, radius * 0.5)
    turn = (b - a).to_track_quat("Z", "Y").to_euler()
    profile = [(radius - end, 0), (radius, end), (top, long - end), (top - end, long)]
    return lathe(profile, material, a, [math.degrees(t) for t in turn], sides, **more)


def tube(points, radius, material, sides=8, closed=False, flat=1.0, **more):
    """A tube along a path. `radius` is a number, or a function of the share of the path."""
    points = [Vector(p) for p in points]
    bm, rings, n = bmesh.new(), [], len(points)
    up = Vector((0, 0, 1))
    side = None
    for i, p in enumerate(points):
        before = points[(i - 1) % n] if closed or i > 0 else p
        after = points[(i + 1) % n] if closed or i < n - 1 else p
        ahead = (after - before).normalized()
        if side is None:
            side = ahead.cross(up if abs(ahead.z) < 0.95 else Vector((1, 0, 0))).normalized()
        side = (side - ahead * side.dot(ahead)).normalized()
        other = ahead.cross(side)
        r = radius(i / max(n - 1, 1)) if callable(radius) else radius
        ring = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            ring.append(bm.verts.new(p + side * (r * math.cos(a)) + other * (r * flat * math.sin(a))))
        rings.append(ring)
    pairs = list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else [])
    for a, b in pairs:
        for k in range(sides):
            j = (k + 1) % sides
            bm.faces.new((a[k], a[j], b[j], b[k]))
    if not closed:
        bm.faces.new(rings[0][::-1])
        bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return add(bm, material, **more)


def curve(points, steps=8):
    """More points on a smooth line through the points."""
    p = [Vector(q) for q in points]
    p = [p[0] * 2 - p[1], *p, p[-1] * 2 - p[-2]]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(steps):
            t = k / steps
            a, b, c, d = p[i - 1 : i + 3]
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return [*out, p[-2]]


def sheet(on, material, columns, rows, thick=0.0, **more):
    """A surface: `on(u, v)` gives the place for u and v from 0 to 1. It can have a thickness."""
    bm = bmesh.new()
    grid = [[bm.verts.new(on(i / columns, k / rows)) for i in range(columns + 1)] for k in range(rows + 1)]
    for k in range(rows):
        for i in range(columns):
            bm.faces.new((grid[k][i], grid[k][i + 1], grid[k + 1][i + 1], grid[k + 1][i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if thick:
        bmesh.ops.solidify(bm, geom=list(bm.faces), thickness=thick)
    return add(bm, material, smooth=60, **more)


def cushion(size, material, at=(0, 0, 0), turn=(0, 0, 0), power=0.35, **more):
    """A soft block."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=2.0)
    bmesh.ops.subdivide_edges(bm, edges=list(bm.edges), cuts=9, use_grid_fill=True)
    offset = Vector((rand(0, 50), 0, 0))
    for v in bm.verts:
        ball = v.co.normalized() * 1.25
        soft = v.co.lerp(ball, power)
        soft += soft.normalized() * noise.noise(v.co * 1.3 + offset) * 0.05
        v.co = Vector(a * b / 2 for a, b in zip(soft, size))
    return add(bm, material, at, turn, smooth=80, **more)


def torus(radius, thick, material, at=(0, 0, 0), turn=(0, 0, 0), sides=28, **more):
    points = [(radius * math.cos(a), radius * math.sin(a), 0) for a in np.linspace(0, 2 * math.pi, sides, endpoint=False)]
    with group(at, turn):
        return tube(points, thick, material, closed=True, **more)
