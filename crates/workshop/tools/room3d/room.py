"""What is in the room and where it is. See `kit.py` for the space and the shapes."""

import math

import bmesh
import bpy
from mathutils import Vector, noise

from kit import (add, box, bright, curve, cushion, group, lathe, leaf, paint, painted, rand, RNG, rod, rough, sheet,
                 span, STACK, torus, tube, FIBRES, PORES, WEAVE, wood)

LEFT, RIGHT, FRONT, BACK, FLOOR, TOP = -2.5, 2.6, -3.1, 2.3, -0.86, 1.95
# The window openings: from, to (along the wall), low, high.
BACK_WINDOW = (-1.86, -0.22, 0.12, 1.58)
LEFT_WINDOW = (0.05, 1.35, 0.12, 1.58)
DEEP = 0.24  # The thickness of the outer walls.
# The sun comes from here. It is the direction of the window light of the bench in the game.
SUN = Vector((-8.0, 6.5, 6.0)).normalized()

FLOOR_WOOD = wood("floor", (0.36, 0.19, 0.095), (0.115, 0.052, 0.024), 0.5, 0.42, 0.25)
OAK = wood("oak", (0.42, 0.25, 0.125), (0.2, 0.1, 0.045), 0.3)
WALNUT = wood("walnut", (0.2, 0.1, 0.052), (0.066, 0.031, 0.016), 0.4)
PINE = wood("pine", (0.55, 0.36, 0.19), (0.34, 0.185, 0.082), 0.25, 0.25)
BEAM = wood("beam", (0.17, 0.092, 0.05), (0.052, 0.027, 0.015), 0.12, 0.3)
GREEN = painted("green", (0.066, 0.108, 0.075), 0.35, 0.2)
CREAM = painted("cream", (0.62, 0.53, 0.39), 0.3, 0.2)
BLUE = painted("blue", (0.075, 0.13, 0.17), 0.35, 0.3)
PLASTER = rough("plaster", (0.7, 0.575, 0.42), (0.56, 0.44, 0.305), 3.0, 0.0, 1.2, 0.0)
MORTAR = rough("mortar", (0.5, 0.42, 0.33), None, 14.0, 0.0, 3.0)
BRICK = rough("brick", (0.42, 0.165, 0.092), (0.2, 0.075, 0.045), 16.0, 0.0, 2.5, 0.4)
STONE = rough("stone", (0.36, 0.325, 0.28), (0.2, 0.18, 0.155), 7.0, 0.1, 3.0, 0.2)
IRON = rough("iron", (0.045, 0.043, 0.042), (0.022, 0.021, 0.021), 24.0, 0.45, 0.4, 0.1)
STEEL = rough("steel", (0.36, 0.36, 0.36), (0.22, 0.215, 0.21), 30.0, 0.9, 0.1, 0.1, 1.0, detail=(PORES, 0.12))
BRASS = rough("brass", (0.55, 0.36, 0.12), (0.33, 0.19, 0.055), 18.0, 0.9, 0.1, 0.1, 1.0, detail=(PORES, 0.12))
COPPER = rough("copper", (0.56, 0.24, 0.12), (0.46, 0.185, 0.09), 12.0, 0.95, 0.1, 0.05, 1.0, detail=(PORES, 0.12))
CLAY = rough("clay", (0.5, 0.21, 0.115), (0.33, 0.135, 0.075), 20.0, 0.05, 0.6)
SOIL = rough("soil", (0.045, 0.028, 0.018), None, 60.0, 0.0, 6.0)
LINEN = rough("linen", (0.72, 0.62, 0.47), (0.62, 0.52, 0.38), 5.0, 0.0, 0.3, 0.06, fine=420.0, detail=(WEAVE, 0.45))
CANVAS = rough("canvas", (0.36, 0.28, 0.18), (0.27, 0.2, 0.125), 7.0, 0.0, 0.4, 0.1, fine=380.0, detail=(WEAVE, 0.45))
WOOL_RED = rough("wool red", (0.34, 0.07, 0.045), (0.23, 0.045, 0.032), 26.0, 0.0, 1.5, fine=240.0, detail=(WEAVE, 0.45))
WOOL_CREAM = rough("wool cream", (0.62, 0.53, 0.4), (0.48, 0.4, 0.29), 26.0, 0.0, 2.0, fine=240.0, detail=(WEAVE, 0.45))
PAPER = rough("paper", (0.72, 0.63, 0.47), (0.6, 0.5, 0.35), 5.0, 0.0, 0.1, 0.12, fine=200.0, detail=(PORES, 0.12))
ROPE = rough("rope", (0.45, 0.33, 0.19), (0.3, 0.21, 0.115), 60.0, 0.0, 1.0)
BARK = rough("bark", (0.19, 0.115, 0.07), (0.075, 0.043, 0.027), 22.0, 0.0, 5.0, 0.35)
CUT_WOOD = rough("cut wood", (0.55, 0.36, 0.19), (0.38, 0.22, 0.11), 12.0, 0.0, 1.0, 0.25)
WAX = rough("wax", (0.75, 0.62, 0.4), None, 6.0, 0.3, 0.2, 0.05, detail=(PORES, 0.12))
DARK = rough("dark", (0.02, 0.018, 0.016), None, 6.0, 0.0, 0.2)
GLAZES = [
    rough("glaze blue", (0.075, 0.16, 0.2), (0.05, 0.1, 0.13), 6.0, 0.8, 0.1, detail=(PORES, 0.08)),
    rough("glaze cream", (0.68, 0.58, 0.42), (0.56, 0.45, 0.3), 6.0, 0.8, 0.1, detail=(PORES, 0.08)),
    rough("glaze green", (0.13, 0.19, 0.095), (0.075, 0.11, 0.06), 6.0, 0.8, 0.1, detail=(PORES, 0.08)),
    rough("glaze ochre", (0.5, 0.27, 0.07), (0.36, 0.17, 0.04), 6.0, 0.8, 0.1, detail=(PORES, 0.08)),
    rough("glaze brown", (0.17, 0.075, 0.035), (0.09, 0.04, 0.02), 6.0, 0.85, 0.1, detail=(PORES, 0.08)),
]
LEATHERS = [
    rough(f"leather {i}", c, [k * 0.68 for k in c], 5.0, 0.35, 0.5, 0.12, fine=260.0)
    for i, c in enumerate(
        [(0.58, 0.365, 0.2), (0.4, 0.17, 0.062), (0.24, 0.092, 0.038), (0.115, 0.047, 0.026), (0.21, 0.036, 0.026),
         (0.03, 0.026, 0.025), (0.06, 0.1, 0.055), (0.045, 0.08, 0.13), (0.5, 0.29, 0.09)]
    )
]
SUEDE = rough("suede", (0.52, 0.37, 0.235), (0.44, 0.3, 0.185), 5.0, 0.0, 0.6, 0.1, fine=500.0)
BOOKS = [
    rough(f"book {i}", c, None, 14.0, 0.15, 0.3, 0.2)
    for i, c in enumerate([(0.25, 0.05, 0.04), (0.06, 0.1, 0.14), (0.09, 0.13, 0.07), (0.36, 0.22, 0.08), (0.14, 0.07, 0.045), (0.5, 0.42, 0.3), (0.2, 0.1, 0.13)])
]
THREADS = [
    rough(f"thread {i}", c, None, 80.0, 0.1, 0.6)
    for i, c in enumerate([(0.68, 0.58, 0.42), (0.4, 0.07, 0.05), (0.07, 0.13, 0.2), (0.45, 0.25, 0.06), (0.05, 0.045, 0.04), (0.12, 0.2, 0.1), (0.24, 0.11, 0.05)])
]
FERN = leaf("fern", (0.1, 0.2, 0.045))
IVY = leaf("ivy", (0.085, 0.185, 0.05), (0.3, 0.36, 0.14))
FIG = leaf("fig", (0.055, 0.135, 0.035), (0.22, 0.3, 0.1))
SAGE = leaf("sage", (0.19, 0.235, 0.14), (0.3, 0.34, 0.2))
DRY = leaf("dry", (0.33, 0.24, 0.1), (0.42, 0.3, 0.15))
LAVENDER = leaf("lavender", (0.2, 0.13, 0.3), (0.2, 0.13, 0.3))
BULB = bright("bulb", (1.0, 0.62, 0.27), 60.0)


def _fire(n, base):
    """Tall flames that are bright near the wood."""
    xyz = n.new("ShaderNodeSeparateXYZ", {0: n.new("ShaderNodeNewGeometry").outputs["Position"]}).outputs
    place = n.new("ShaderNodeCombineXYZ", {0: xyz[0], 1: 0.0, 2: n.math(xyz[2], 0.35, "MULTIPLY")}).outputs[0]
    shape = n.noise(place, 26.0, 3.0, 0.55, 0.9)
    up = n.range(xyz[2], FLOOR + 0.36, FLOOR + 0.62, 0.3, -0.32)
    hot = n.math(shape, up, "ADD")
    color = n.ramp(hot, [(0.4, (0.03, 0.004, 0.001)), (0.52, (0.8, 0.12, 0.01)), (0.66, (1.0, 0.42, 0.06)), (0.85, (1.0, 0.75, 0.3))])
    n.tree.links.new(color, base.inputs["Emission Color"])
    base.inputs["Base Color"].default_value = (0, 0, 0, 1)
    base.inputs["Emission Strength"].default_value = 3.2


FIRE = paint("fire", _fire)
FLAME = bright("flame", (1.0, 0.6, 0.2), 40.0)


def pick(things):
    return RNG.choice(things)


# ---------------------------------------------------------------- the room itself


def floor():
    y = FRONT
    x = LEFT
    while x < RIGHT:
        wide = rand(0.13, 0.19)
        y = FRONT - rand(0, 1.2)
        while y < BACK:
            long = rand(1.3, 2.4)
            low, high = max(y, FRONT), min(y + long, BACK)
            if high - low > 0.02:
                box((min(wide, RIGHT - x) - 0.0025, high - low - 0.0025, 0.03), FLOOR_WOOD,
                    (x + min(wide, RIGHT - x) / 2, (low + high) / 2, FLOOR - 0.015 + rand(-0.0008, 0.0008)), round_=0.003, steps=1, grain=1)
            y += long
        x += wide
    span((LEFT, FRONT, FLOOR - 0.06), (RIGHT, BACK, FLOOR - 0.035), DARK, dense=0.05)


def plate(corners, toward):
    """A flat piece of plaster. Its front looks to the point `toward`."""
    bm = bmesh.new()
    face = bm.faces.new([bm.verts.new(p) for p in corners])
    face.normal_update()
    if face.normal.dot(toward - face.calc_center_median()) < 0:
        face.normal_flip()
    add(bm, PLASTER, grain=0)


def wall(low, high, holes, on):
    """A plaster wall with openings. `on(along, up, deep)` gives the place."""
    edges = sorted({low[0], high[0], *(h[0] for h in holes), *(h[1] for h in holes)})
    ups = sorted({low[1], high[1], *(h[2] for h in holes), *(h[3] for h in holes)})
    middle_of_room = Vector(((LEFT + RIGHT) / 2, (FRONT + BACK) / 2, (FLOOR + TOP) / 2))
    for a, b in zip(edges, edges[1:]):
        for c, d in zip(ups, ups[1:]):
            middle = ((a + b) / 2, (c + d) / 2)
            if any(h[0] < middle[0] < h[1] and h[2] < middle[1] < h[3] for h in holes):
                continue
            plate([on(*p, 0) for p in [(a, c), (b, c), (b, d), (a, d)]], middle_of_room)
    for a, b, c, d in holes:
        for p, q in [((a, c), (b, c)), ((b, c), (b, d)), ((b, d), (a, d)), ((a, d), (a, c))]:
            plate([on(*p, 0), on(*q, 0), on(*q, DEEP), on(*p, DEEP)], on((a + b) / 2, (c + d) / 2, DEEP / 2))


def boards(start, end, height, material, on):
    """Boards on the lower part of a wall, with a rail."""
    a = start
    while a < end - 0.01:
        wide = min(0.115, end - a)
        p, q = on(a + 0.002, FLOOR, 0.0), on(a + wide - 0.002, height, -0.018)
        span([min(*k) for k in zip(p, q)], [max(*k) for k in zip(p, q)], material, round_=0.004, grain=2)
        a += wide
    for low, high, deep in [(FLOOR, FLOOR + 0.13, 0.034), (height - 0.01, height + 0.035, 0.045)]:
        p, q = on(start, low, 0.0), on(end, high, -deep)
        span([min(*k) for k in zip(p, q)], [max(*k) for k in zip(p, q)], material, round_=0.007)


def window(opening, on, panes=(4, 4)):
    a, b, c, d = opening
    deep = DEEP - 0.07

    def bar(p, q, low, high, material=CREAM, **more):
        s, t = on(p[0], p[1], low), on(q[0], q[1], high)
        return span([min(*k) for k in zip(s, t)], [max(*k) for k in zip(s, t)], material, round_=0.005, **more)

    w = 0.052
    for p, q in [((a, c), (a + w, d)), ((b - w, c), (b, d))]:
        bar(p, q, deep, deep + 0.06)
    for p, q in [((a + w - 0.004, c), (b - w + 0.004, c + w)), ((a + w - 0.004, d - w), (b - w + 0.004, d))]:
        bar(p, q, deep + 0.003, deep + 0.057)
    middle = (a + b) / 2
    bar((middle - 0.04, c + 0.002), (middle + 0.04, d - 0.002), deep - 0.012, deep + 0.055)
    nx, nz = panes
    for i in range(1, nx):
        if i * 2 == nx:
            continue
        s = a + (b - a) * i / nx
        bar((s - 0.012, c), (s + 0.012, d), deep + 0.012, deep + 0.042)
    for k in range(1, nz):
        s = c + (d - c) * k / nz
        bar((a, s - 0.012), (b, s + 0.012), deep + 0.012, deep + 0.042)
    # The frame on the wall, and the sill.
    f = 0.085
    bar((a - f, c - 0.02), (a, d + f), -0.022, 0.0, OAK)
    bar((b, c - 0.02), (b + f, d + f), -0.022, 0.0, OAK)
    bar((a - f - 0.02, d), (b + f + 0.02, d + f + 0.01), -0.03, 0.0, OAK)
    bar((a - f - 0.03, c - 0.033), (b + f + 0.03, c + 0.004), -0.075, 0.002, OAK)
    bar((a, c - 0.03), (b, c + 0.0035), 0.0, deep + 0.01, OAK)
    with_handle = on(middle + 0.0, (c + d) / 2 - 0.1, deep - 0.03)
    span([k - 0.012 for k in with_handle], [k + 0.012 for k in with_handle], BRASS)


def curtain(on, a, b, low, high, waves):
    def surface(u, v):
        pull = 1.0 - 0.32 * math.exp(-(((v - 0.36) / 0.2) ** 2))
        along = a + (b - a) * u * pull
        fold = math.sin(u * waves * 2 * math.pi + 0.5 * math.sin(v * 4)) * (0.028 + 0.012 * (1 - v))
        return on(along, low + (high - low) * v, -0.075 + fold)

    sheet(surface, LINEN, waves * 12, 32, 0.002)
    # The band that holds it.
    p, q = on(a, low + (high - low) * 0.36, -0.075), on(a + (b - a) * 0.68, low + (high - low) * 0.36, -0.075)
    out = (on(0, 0, -0.05) - on(0, 0, 0))
    tube(curve([p - out, p + out * 0.4, (p + q) / 2 + out * 1.1, q + out * 0.4, q - out], 6), 0.012, LEATHERS[1], 8, flat=0.5)


def on_back(along, up, deep=0.0):
    return Vector((along, BACK + deep, up))


def on_left(along, up, deep=0.0):
    return Vector((LEFT - deep, along, up))


def on_right(along, up, deep=0.0):
    return Vector((RIGHT + deep, along, up))


def on_front(along, up, deep=0.0):
    return Vector((along, FRONT - deep, up))


def shell():
    floor()
    rail = 0.02
    wall((LEFT, FLOOR), (RIGHT, TOP), [BACK_WINDOW], on_back)
    wall((FRONT, FLOOR), (BACK, TOP), [LEFT_WINDOW], on_left)
    wall((FRONT, FLOOR), (BACK, TOP), [], on_right)
    wall((LEFT, FLOOR), (RIGHT, TOP), [], on_front)
    boards(LEFT, 1.42, rail, GREEN, on_back)
    boards(FRONT, BACK, rail, GREEN, on_left)
    boards(FRONT, -2.35, rail, GREEN, on_right)
    boards(-1.35, BACK, rail, GREEN, on_right)
    boards(LEFT, RIGHT, rail, GREEN, on_front)
    window(BACK_WINDOW, on_back)
    window(LEFT_WINDOW, on_left)
    for opening, on in [(BACK_WINDOW, on_back), (LEFT_WINDOW, on_left)]:
        a, b, c, d = opening
        rod(on(a - 0.28, d + 0.16, -0.075), on(b + 0.28, d + 0.16, -0.075), 0.011, BRASS)
        for end in (a - 0.29, b + 0.29):
            lathe([(0, -0.024), (0.017, -0.017), (0.024, 0), (0.017, 0.017), (0, 0.024)], BRASS, on(end, d + 0.16, -0.075), sides=16)
        curtain(on, a - 0.25, a + 0.1, c - 0.06, d + 0.15, 5)
        curtain(on, b + 0.25, b - 0.1, c - 0.06, d + 0.15, 5)
    # A strip of wood closes the edge between the walls and the ceiling.
    w = 0.055
    for low, high in [((LEFT, BACK - w), (RIGHT, BACK)), ((LEFT, FRONT), (RIGHT, FRONT + w)),
                      ((LEFT, FRONT + w), (LEFT + w, BACK - w)), ((RIGHT - w, FRONT + w), (RIGHT, BACK - w))]:
        span((*low, TOP - 0.06), (*high, TOP + 0.004), OAK, round_=0.012)
    # The ceiling: boards and beams.
    x = LEFT
    while x < RIGHT:
        box((0.168, BACK - FRONT, 0.02), PINE, (x + 0.085, (BACK + FRONT) / 2, TOP + 0.01), round_=0.004, steps=1, dense=0.7)
        x += 0.17
    for y in (-2.45, -1.35, -0.25, 0.85, 1.9):
        box((RIGHT - LEFT, 0.15, 0.17), BEAM, ((LEFT + RIGHT) / 2, y, TOP - 0.085), round_=0.012, wild=0.004)
    box((0.17, BACK - FRONT, 0.2), BEAM, (0.45, (BACK + FRONT) / 2, TOP - 0.03), round_=0.012, dense=0.7)


def cover():
    """Thick walls around the room, so that no light comes through its edges."""
    t = 0.3
    a, b = LEFT - DEEP, RIGHT + 0.001
    c, d = FRONT - 0.001, BACK + DEEP
    parts = [((a - t, c - t, TOP + 0.021), (b + t, d + t, TOP + 0.3)), ((b + 0.03, c - t, FLOOR - 0.5), (b + t, d + t, TOP + 0.2)),
             ((a - t, c - t, FLOOR - 0.5), (b + t, c, TOP + 0.2)), ((a - t, c - t, FLOOR - 0.6), (b + t, d + t, FLOOR - 0.1))]

    def around(opening, make):
        """Fills a wall, but not its window."""
        p, q, low, high = opening
        far = 0.001
        make(-9, p - far, FLOOR - 0.5, TOP + 0.2)
        make(q + far, 9, FLOOR - 0.5, TOP + 0.2)
        make(p - far, q + far, FLOOR - 0.5, low - far)
        make(p - far, q + far, high + far, TOP + 0.2)

    around(BACK_WINDOW, lambda p, q, low, high: parts.append(((max(p, a - t), BACK + 0.001, low), (min(q, b + t), d, high))))
    around(LEFT_WINDOW, lambda p, q, low, high: parts.append(((a, max(p, c - t), low), (LEFT - 0.001, min(q, d), high))))
    for low, high in parts:
        span(low, high, DARK, round_=0, kind="cover")


def outside():
    """The garden. It is only a picture in the game."""
    grass = rough("grass", (0.13, 0.19, 0.045), (0.06, 0.1, 0.025), 1.5, 0.0, 20.0)
    trees = [leaf("tree a", (0.17, 0.2, 0.04)), leaf("tree b", (0.28, 0.2, 0.04)), leaf("tree c", (0.08, 0.13, 0.035))]

    def ground(u, v):
        x, y = -30 + 60 * u, -8 + 60 * v
        return Vector((x - 8, y, -1.3 + 0.9 * noise.noise(Vector((x, y, 0)) * 0.12) + max(y - 12, 0) * 0.05))

    sheet(ground, grass, 60, 60, kind="outside")
    for i in range(64):
        far = rand(5, 34)
        angle = rand(-0.2, 2.4)
        x, y = -1.2 - far * math.sin(angle) * 0.9 + rand(-1, 1), 4 + far * math.cos(angle) * 0.9
        if abs(math.atan2(x + 1.0, y) - math.atan2(SUN.x, SUN.y)) < 0.2 and far < 22:
            continue
        high = rand(2.4, 5.0)
        tube(curve([(x, y, -1.6), (x + rand(-0.2, 0.2), y, high * 0.4), (x + rand(-0.4, 0.4), y, high)], 5), lambda t: 0.16 * (1 - 0.8 * t), BARK, kind="outside")
        paint_ = pick(trees)
        for _ in range(9):
            size = rand(0.5, 1.1)
            crown(Vector((x + rand(-1.1, 1.1), y + rand(-1.1, 1.1), high + rand(-1.1, 0.9))), size, paint_, 420)
    for i in range(46):
        crown(Vector((rand(-9, 3), rand(3.8, 7.5), rand(-1.2, -0.75))), rand(0.25, 0.65), pick(trees), 500, 0.05)
    for i in range(30):
        crown(Vector((rand(-9, -4.2), rand(-3, 4), rand(-1.2, -0.75))), rand(0.25, 0.65), pick(trees), 500, 0.05)
    for i in range(150):
        angle = rand(-0.9, 2.4)
        far = rand(11, 26)
        crown(Vector((-1 - far * math.sin(angle), 2 + far * math.cos(angle), rand(-1.0, 0.6 + 0.05 * far))), rand(0.8, 1.8), pick(trees), 420, 0.13)
    # Flowers near the window, and a fence.
    colors = [rough(f"flower {k}", c, None, 5.0) for k, c in enumerate([(0.7, 0.16, 0.12), (0.8, 0.6, 0.15), (0.5, 0.25, 0.6), (0.8, 0.7, 0.6)])]
    for i in range(70):
        crown(Vector((rand(-5, 2), rand(3.4, 5.5), rand(-0.6, -0.1))), rand(0.05, 0.12), pick(colors), 30, 0.03)
    for i in range(46):
        x = -7 + 0.24 * i
        box((0.09, 0.025, 1.0), CREAM, (x, 7.9 + 0.1 * math.sin(i), -0.75), kind="outside")
    for h in (-0.95, -0.55):
        box((11.2, 0.03, 0.07), CREAM, (-1.5, 7.94, h), kind="outside")


def crown(middle, size, material, count, leaf_size=0.085):
    bm = bmesh.new()
    for _ in range(count):
        way = Vector((RNG.gauss(0, 1), RNG.gauss(0, 1), RNG.gauss(0, 1))).normalized()
        at = middle + way * size * rand(0.7, 1.0)
        a = Vector((rand(-1, 1), rand(-1, 1), rand(-1, 1))).normalized() * leaf_size
        b = a.cross(way).normalized() * leaf_size * 0.6
        bm.faces.new([bm.verts.new(p) for p in (at - a, at + b, at + a, at - b)])
    add(bm, material, kind="outside")


# ---------------------------------------------------------------- plants


def blade(points, wide, material, fold=0.25, columns=2):
    """A leaf along a path. `wide(t)` is half of its width."""
    points = [Vector(p) for p in points]
    bm, rows, n = bmesh.new(), [], len(points)
    ahead = (points[-1] - points[0]).normalized()
    side = ahead.cross(Vector((0, 0, 1)))
    side = side.normalized() if side.length > 0.05 else Vector((1, 0, 0))
    for i, p in enumerate(points):
        w = max(wide(i / (n - 1)), 0.0004)
        way = (points[min(i + 1, n - 1)] - points[max(i - 1, 0)]).normalized()
        up = side.cross(way).normalized()
        rows.append([bm.verts.new(p + side * (w * k / columns * 1.0) + up * (abs(k) / columns * w * fold)) for k in range(-columns, columns + 1)])
    for a, b in zip(rows, rows[1:]):
        for k in range(2 * columns):
            bm.faces.new((a[k], a[k + 1], b[k + 1], b[k]))
    thing = add(bm, material, smooth=80, kind="leaf")
    # The distance to the middle of the leaf, for its vein.
    values = thing.data.attributes["grain"].data
    for r in range(n):
        for k in range(2 * columns + 1):
            values[r * (2 * columns + 1) + k].vector = (r / n, abs(k - columns) / columns, 0)
    return thing


def pot(at, radius, high, material=CLAY, saucer=True):
    r = radius
    lathe([(0, 0), (r * 0.7, 0), (r * 0.74, 0.004), (r * 0.94, high * 0.78), (r * 1.05, high * 0.78), (r * 1.08, high * 0.8), (r * 1.08, high * 0.98), (r * 1.05, high), (r * 0.94, high), (r * 0.9, high * 0.86)],
          material, at, smooth=35)
    lathe([(0, 0), (r * 0.92, 0), (r * 0.6, 0.01), (0, 0.014)], SOIL, (at[0], at[1], at[2] + high * 0.86))
    if saucer:
        lathe([(0, 0), (r * 0.9, 0), (r * 1.15, 0.016), (r * 1.1, 0.018), (r * 0.85, 0.006), (0, 0.006)], material, (at[0], at[1], at[2] - 0.002))
    return Vector((at[0], at[1], at[2] + high * 0.88))


def heart(size):
    return lambda t: size * 0.55 * (math.sin(math.pi * min(t * 1.0 + 0.12, 1.0)) ** 0.75) * (1.15 - 0.55 * t)


def trailing(at, stems, long, material=IVY, size=0.035, wall_y=None):
    """A plant that hangs down."""
    at = Vector(at)
    for _ in range(stems):
        a = rand(0, 2 * math.pi)
        out = Vector((math.cos(a), math.sin(a), 0))
        reach, down = rand(0.06, 0.13), rand(0.35, 1.0) * long
        points = [at, at + out * reach * 0.6 + Vector((0, 0, 0.05)), at + out * reach + Vector((0, 0, -0.02))]
        for k in range(1, 5):
            points.append(at + out * (reach + rand(-0.01, 0.025)) + Vector((rand(-0.03, 0.03), rand(-0.02, 0.02), -0.02 - down * k / 4)))
        if wall_y is not None:
            points = [Vector((p.x, min(p.y, wall_y), p.z)) for p in points]
        path = curve(points, 7)
        tube(path, 0.0014, material, 5, kind="leaf")
        for i in range(2, len(path), 2):
            p = path[i]
            way = Vector((rand(-1, 1), rand(-1, 0.4), rand(-0.9, 0.1))).normalized()
            s = size * rand(0.7, 1.25)
            blade([p + way * s * t + Vector((0, 0, -0.35 * s * t * t)) for t in (0.05, 0.25, 0.5, 0.75, 1.0)], heart(s), material)


def fern(at, count, long, material=FERN):
    at = Vector(at)
    for _ in range(count):
        a, rise = rand(0, 2 * math.pi), rand(0.5, 1.25)
        out = Vector((math.cos(a), math.sin(a), 0))
        l = long * rand(0.6, 1.1)
        path = curve([at, at + out * l * 0.3 + Vector((0, 0, l * 0.5 * rise)), at + out * l * 0.7 + Vector((0, 0, l * 0.55 * rise)), at + out * l + Vector((0, 0, l * 0.25 * rise))], 5)
        tube(path, 0.0012, material, 4, kind="leaf")
        side = out.cross(Vector((0, 0, 1)))
        for i in range(2, len(path)):
            t = i / len(path)
            s = l * 0.23 * math.sin(math.pi * (0.12 + 0.86 * t)) ** 0.8
            for k in (-1, 1):
                way = (side * k + out * 0.35 + Vector((0, 0, 0.15))).normalized()
                blade([path[i] + way * s * u + Vector((0, 0, -0.3 * s * u * u)) for u in (0, 0.35, 0.7, 1.0)], lambda u, s=s: s * 0.15 * (1 - u) ** 0.5, material, columns=1)


def swords(at, count, high):
    """A snake plant."""
    at = Vector(at)
    for _ in range(count):
        a, h = rand(0, 2 * math.pi), high * rand(0.55, 1.0)
        out = Vector((math.cos(a), math.sin(a), 0))
        start = at + out * rand(0.0, 0.03)
        lean = out * rand(0.02, 0.09)
        blade([start + lean * t * t + Vector((0, 0, h * t)) for t in [k / 7 for k in range(8)]], lambda t: 0.021 * (0.75 + 0.5 * t) * (1 - t**5), FIG, 0.5)


def tree(at, high):
    """A fig in a large pot."""
    at = Vector(at)
    for s in range(3):
        a = s * 2.1 + rand(-0.3, 0.3)
        out = Vector((math.cos(a), math.sin(a), 0))
        path = curve([at, at + out * 0.05 + Vector((0, 0, high * 0.35)), at + out * 0.13 + Vector((0, 0, high * 0.7)), at + out * 0.2 + Vector((0, 0, high * rand(0.85, 1.0)))], 8)
        tube(path, lambda t: 0.011 * (1 - 0.6 * t), BARK, 8)
        for i in range(8, len(path)):
            for _ in range(2):
                b = rand(0, 2 * math.pi)
                way = Vector((math.cos(b), math.sin(b), rand(0.1, 0.7))).normalized()
                l = rand(0.12, 0.2)
                blade([path[i] + way * l * t + Vector((0, 0, -0.5 * l * t * t)) for t in (0.02, 0.15, 0.35, 0.55, 0.75, 0.9, 1.0)],
                      lambda t, l=l: l * 0.33 * math.sin(math.pi * (0.06 + 0.93 * t)) ** 0.6 * (0.7 + 0.45 * t), FIG, 0.2)


def herbs(at, material, count=26, long=0.24):
    """A dry bunch that hangs down."""
    at = Vector(at)
    tube([at + Vector((0, 0, 0.12)), at], 0.0016, ROPE, 5)
    torus(0.011, 0.004, ROPE, at + Vector((0, 0, -0.03)), sides=12)
    for _ in range(count):
        a, r = rand(0, 2 * math.pi), rand(0.02, 0.07)
        end = at + Vector((math.cos(a) * r, math.sin(a) * r, -long * rand(0.75, 1.05)))
        path = curve([at, at + (end - at) * 0.3 + Vector((0, 0, -0.01)), end], 4)
        tube(path, 0.001, DRY, 4, kind="leaf")
        for i in range(3, len(path)):
            for _ in range(3):
                way = Vector((rand(-1, 1), rand(-1, 1), rand(-1.2, 0.2))).normalized()
                s = rand(0.012, 0.022)
                blade([path[i] + way * s * t for t in (0, 0.5, 1.0)], lambda t, s=s: s * 0.32 * (1 - t) ** 0.5, material, columns=1)


# ---------------------------------------------------------------- things


def jar(at, radius, high, material=None, lid=None):
    r, material = radius, material or pick(GLAZES)
    lathe([(0, 0), (r * 0.82, 0), (r * 0.9, 0.004), (r, high * 0.25), (r, high * 0.72), (r * 0.78, high * 0.88), (r * 0.8, high * 0.95), (r * 0.86, high), (r * 0.74, high), (r * 0.7, high * 0.9), (0, high * 0.88)], material, at)
    if lid:
        lathe([(0, 0), (r * 0.72, 0), (r * 0.72, 0.012), (r * 0.9, 0.013), (r * 0.9, 0.024), (r * 0.2, 0.032), (r * 0.16, 0.04), (r * 0.2, 0.052), (0, 0.058)], lid, (at[0], at[1], at[2] + high - 0.008))


def mug_with_tools(at, radius=0.045, high=0.11, count=7):
    """A pot with brushes, awls and pencils."""
    r, at = radius, Vector(at)
    lathe([(0, 0), (r * 0.92, 0), (r, 0.006), (r, high), (r * 0.88, high), (r * 0.86, 0.02), (0, 0.02)], pick(GLAZES + [COPPER, CLAY]), at)
    for _ in range(count):
        a = rand(0, 2 * math.pi)
        out = Vector((math.cos(a), math.sin(a), 0))
        foot, top = at - out * r * 0.4 + Vector((0, 0, 0.022)), at + out * r * rand(0.6, 1.25) + Vector((0, 0, high + rand(0.05, 0.11)))
        way = (top - foot).normalized()
        thick = rand(0.0035, 0.006)
        rod(foot, top, thick, pick([PINE, OAK, WALNUT, pick(BOOKS)]), 8)
        kind = RNG.random()
        if kind < 0.45:
            rod(top, top + way * 0.02, thick * 1.35, BRASS, 8)
            rod(top + way * 0.02, top + way * 0.055, thick * 1.35, pick([DARK, BARK, CUT_WOOD]), 8, top=thick * 0.7)
        elif kind < 0.7:
            rod(top, top + way * 0.05, thick * 0.45, STEEL, 8, top=thick * 0.15)


def spool(at, turn=(0, 0, 0), size=1.0):
    r, h = 0.021 * size, 0.058 * size
    with group(at, turn):
        lathe([(0, 0), (r, 0), (r, 0.004), (r * 0.5, 0.007), (r * 0.5, h - 0.007), (r, h - 0.004), (r, h), (0, h)], pick([PINE, OAK]), sides=20)
        steps = 12
        body = [(r * 0.45, 0.007)]
        for k in range(steps):
            z = 0.008 + (h - 0.016) * (k + 0.5) / steps
            body += [(r * 0.86, z - 0.0012), (r * 0.9, z), (r * 0.86, z + 0.0012)]
        lathe([*body, (r * 0.45, h - 0.007)], pick(THREADS), sides=20)


def book(at, high, wide, deep, turn=(0, 0, 0)):
    """The back of the book looks to -y."""
    cover = pick(BOOKS)
    with group(at, turn):
        box((wide - 0.005, deep - 0.006, high - 0.007), PAPER, (0, 0.003, high / 2), round_=0.0005, steps=1)
        for side in (-1, 1):
            box((0.0025, deep, high), cover, (side * (wide / 2 - 0.00125), 0, high / 2), round_=0.0008, steps=1)
        box((wide, 0.004, high), cover, (0, -deep / 2, high / 2), round_=0.0018)
        for z in (0.16, 0.8):
            box((wide + 0.0006, 0.001, 0.003), BRASS, (0, -deep / 2 - 0.0021, high * z), round_=0.0, steps=1)


def books(x, y, z, end, up_y=0.0):
    while x < end:
        wide = rand(0.017, 0.042)
        high = rand(0.16, 0.24)
        lean = 0 if RNG.random() < 0.85 else -8
        book((x + wide / 2, y + rand(-0.008, 0.008), z), high, wide, rand(0.12, 0.15), (0, lean, 0))
        x += wide + 0.0015 + (0.03 if lean else 0)


def roll(at, long, radius, material, turn=(0, 0, 0), turns=3.2, tie=True):
    """Rolled leather. It lies along x."""
    count = 90
    thick = min(0.0032, radius / (turns * 1.7))
    gap = (radius - radius * 0.35) / turns

    def on(u, v):
        a = u * turns * 2 * math.pi
        r = radius * 0.35 + gap * a / (2 * math.pi)
        wave = 0.004 * math.sin(a * 1.7 + 2 * v)
        return Vector((long * (v - 0.5) + wave * (1 if v > 0.5 else -1), r * math.cos(a), r * math.sin(a)))

    with group(at, turn):
        sheet(on, material, count, 6, thick)
        if tie:
            for x in (-long * 0.27, long * 0.27):
                torus(radius + 0.003, 0.0028, pick([ROPE, LEATHERS[3]]), (x, 0, 0), (0, 90, 0), 24)


def crate(at, size, material=PINE, turn=(0, 0, 0)):
    x, y, z = size
    with group(at, turn):
        rows = max(2, round(z / 0.08))
        for k in range(rows):
            h = z / rows
            for side in (-1, 1):
                box((x, 0.012, h - 0.008), material, (0, side * (y / 2 - 0.006), h * (k + 0.5)), wild=0.0008)
                box((0.012, y - 0.024, h - 0.008), material, (side * (x / 2 - 0.006), 0, h * (k + 0.5)), wild=0.0008)
        for sx in (-1, 1):
            for sy in (-1, 1):
                box((0.022, 0.022, z - 0.004), material, (sx * (x / 2 - 0.024), sy * (y / 2 - 0.024), z / 2), grain=2)
        box((x - 0.02, y - 0.02, 0.01), material, (0, 0, 0.012))


def basket(at, radius, high):
    at = Vector(at)
    with group(at):
        rows = round(high / 0.016)
        for k in range(rows):
            t = k / rows
            r = radius * (0.8 + 0.2 * math.sin(t * 1.9))
            points = [((r + 0.005 * (1 if (i + k) % 2 else -1)) * math.cos(a), (r + 0.005 * (1 if (i + k) % 2 else -1)) * math.sin(a), 0.01 + k * 0.016)
                      for i, a in enumerate([2 * math.pi * j / 36 for j in range(36)])]
            tube(points, 0.0085, ROPE, 6, closed=True)
        torus(radius, 0.013, ROPE, (0, 0, high + 0.004), sides=36)
        lathe([(0, 0), (radius * 0.8, 0), (radius * 0.8, 0.01), (0, 0.012)], ROPE)


def lamp(at, long, shade=GREEN, radius=0.15):
    """A lamp that hangs from the ceiling."""
    x, y, z = at
    rod((x, y, z + 0.1), (x, y, z + long), 0.003, DARK, 6)
    r = radius
    lathe([(r, 0), (r * 0.97, 0.004), (r * 0.72, 0.055), (r * 0.36, 0.088), (r * 0.2, 0.1), (r * 0.2, 0.128), (0, 0.13)], shade, (x, y, z), smooth=50)
    lathe([(r * 0.985, 0.001), (r * 0.7, 0.051), (r * 0.34, 0.084), (0.0, 0.09)], CREAM, (x, y, z))
    lathe([(0, -0.034), (0.022, -0.026), (0.031, -0.004), (0.026, 0.018), (0.013, 0.04), (0.013, 0.06), (0, 0.06)], BULB, (x, y, z + 0.022), sides=20)


def lights(points, count):
    """Small warm lights on a wire."""
    path = curve(points, 10)
    tube(path, 0.0018, DARK, 5)
    for k in range(count):
        p = path[min(int((k + 0.5) / count * len(path)), len(path) - 1)]
        rod(p, p + Vector((0, 0, -0.022)), 0.0055, DARK, 8)
        lathe([(0, -0.047), (0.007, -0.043), (0.0115, -0.032), (0.008, -0.019), (0, -0.018)], BULB, p, sides=12)


def candle(at, high):
    lathe([(0, 0), (0.045, 0), (0.052, 0.012), (0.046, 0.013), (0.026, 0.008), (0, 0.008)], BRASS, at, sides=24)
    lathe([(0, 0), (0.021, 0), (0.021, high), (0.018, high + 0.002), (0.012, high - 0.004), (0, high - 0.005)], WAX, (at[0], at[1], at[2] + 0.008), sides=20)
    lathe([(0, 0), (0.0045, 0.008), (0.0055, 0.015), (0.003, 0.028), (0, 0.04)], FLAME, (at[0], at[1], at[2] + high + 0.012), sides=10)


def kettle(at, material=COPPER, size=1.0, turn=(0, 0, 0)):
    with group(at, turn, (size,) * 3):
        lathe([(0, 0), (0.085, 0), (0.098, 0.008), (0.104, 0.04), (0.094, 0.085), (0.066, 0.115), (0.05, 0.124), (0.05, 0.13), (0.045, 0.133), (0.03, 0.142), (0.01, 0.147), (0.008, 0.155), (0.014, 0.165), (0.01, 0.175), (0, 0.177)], material, smooth=50)
        tube(curve([(0.085, 0, 0.05), (0.125, 0, 0.068), (0.145, 0, 0.105), (0.17, 0, 0.128)], 5), lambda t: 0.019 - 0.009 * t, material, 12)
        tube(curve([(-0.068, 0, 0.113), (-0.075, 0, 0.17), (-0.04, 0, 0.215), (0.04, 0, 0.215), (0.075, 0, 0.17), (0.068, 0, 0.113)], 5), 0.0062, WALNUT, 10)


# Tools that hang on a wall. The wall is at y = 0, and the place is the nail.


def nail(z=0.0):
    rod((0, 0.0, z), (0, -0.045, z + 0.004), 0.003, IRON, 8)


def hammer(size=1.0, head=STEEL, wide=0.1, thick=0.027):
    with group((0, -0.03, 0), size=(size,) * 3):
        tube(curve([(0, 0, 0.012), (0, 0, -0.08), (0, 0, -0.2), (0, 0, -0.29)], 5), lambda t: 0.0095 + 0.0045 * t, OAK, 10, flat=0.75)
        if head is STEEL:
            rod((-wide * 0.42, 0, 0), (0.02, 0, 0), thick / 2, head, 16)
            box((wide * 0.5, thick * 0.8, thick * 0.8), head, (wide * 0.27, 0, 0), round_=0.004)
        else:
            rod((-wide / 2, 0, 0), (wide / 2, 0, 0), thick, head, 20, end=0.005)


def round_knife():
    """The knife of a leather worker."""
    with group((0, -0.012, 0)):
        bm = bmesh.new()
        outline = [(0.065 * math.sin(a), -0.012 - 0.05 * (1 - math.cos(a) * 1.0) - 0.0) for a in [math.radians(-100 + 200 * k / 24) for k in range(25)]]
        points = [(x, -0.05 - 0.05 * math.cos(math.radians(-100 + 200 * k / 24))) for k, (x, _) in enumerate(outline)] + [(0.018, -0.02), (-0.018, -0.02)]
        face = bm.faces.new([bm.verts.new((x, 0, z - 0.06)) for x, z in points])
        out = bmesh.ops.extrude_face_region(bm, geom=[face])
        for v in out["geom"]:
            if isinstance(v, bmesh.types.BMVert):
                v.co.y -= 0.0018
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        add(bm, STEEL)
        lathe([(0, 0), (0.008, 0), (0.0095, 0.02), (0.016, 0.05), (0.0135, 0.085), (0.007, 0.095), (0, 0.097)], WALNUT, (0, -0.001, -0.082), sides=14)


def scissors(size=1.0):
    with group((0, -0.012, 0), size=(size,) * 3):
        for side in (-1, 1):
            torus(0.021, 0.0045, pick([IRON]), (side * 0.024, -0.002 * side, -0.02), (90, 0, 0), 20)
            tube(curve([(side * 0.02, 0, -0.04), (side * 0.006, 0, -0.075), (0, 0, -0.095)], 4), 0.005, IRON, 8)
            box((0.013, 0.0022, 0.13), STEEL, (-side * 0.006, 0.0015 * side, -0.155), (0, side * 5, 0), round_=0.001)
        rod((0, -0.006, -0.1), (0, 0.004, -0.1), 0.005, BRASS, 10)


def pliers():
    with group((0, -0.014, 0)):
        for side in (-1, 1):
            tube(curve([(side * 0.006, 0, -0.045), (side * 0.024, 0, -0.08), (side * 0.024, 0, -0.13), (side * 0.013, 0, -0.18)], 5), 0.0058, pick([LEATHERS[4], IRON]), 8)
            box((0.011, 0.012, 0.055), STEEL, (side * 0.0055, 0, -0.022), (0, side * 4, 0), round_=0.002)
        rod((0, -0.009, -0.047), (0, 0.008, -0.047), 0.009, STEEL, 14)


def awl():
    with group((0, -0.014, 0)):
        lathe([(0, 0), (0.006, 0.001), (0.0145, 0.018), (0.012, 0.045), (0.0085, 0.07), (0.0105, 0.078), (0.007, 0.082), (0, 0.082)], pick([OAK, WALNUT, PINE]), (0, 0, 0.0), (180, 0, 0), 14)
        rod((0, 0, -0.08), (0, 0, -0.145), 0.0025, STEEL, 8, top=0.0006)


def try_square():
    with group((0, -0.01, 0)):
        box((0.028, 0.014, 0.13), WALNUT, (0, 0, -0.06), round_=0.002)
        box((0.18, 0.002, 0.03), STEEL, (0.1, 0, -0.012), round_=0.0005)


def tool_wall(x0, x1, low, high):
    """A board with tools."""
    span((x0, BACK - 0.02, low), (x1, BACK, high), PINE, round_=0.004)
    for k in range(1, 4):
        z = low + (high - low) * k / 4
        span((x0, BACK - 0.0215, z - 0.0015), (x1, BACK - 0.019, z + 0.0015), DARK, round_=0)
    span((x0 - 0.02, BACK - 0.03, high), (x1 + 0.02, BACK, high + 0.035), OAK)
    span((x0 - 0.02, BACK - 0.03, low - 0.035), (x1 + 0.02, BACK, low), OAK)
    top = [lambda: hammer(1.0), lambda: hammer(0.95, WALNUT, 0.12, 0.034), lambda: hammer(0.8, LEATHERS[0], 0.085, 0.025), round_knife, lambda: scissors(1.15), try_square]
    x = x0 + 0.09
    for make in top:
        with group((x, BACK - 0.02, high - 0.07), (0, rand(-2, 2), 0)):
            nail()
            make()
        x += (x1 - x0 - 0.13) / len(top)
    x = x0 + 0.06
    for make in [awl, awl, awl, awl, pliers, pliers, lambda: scissors(0.8), awl, awl]:
        with group((x, BACK - 0.02, low + 0.2), (0, rand(-2, 2), 0)):
            nail()
            make()
        x += (x1 - x0 - 0.06) / 9


def shelf(x0, x1, z, deep=0.24, material=OAK):
    span((x0, BACK - deep, z - 0.028), (x1, BACK, z), material, round_=0.004)
    for x in (x0 + 0.12, x1 - 0.12):
        box((0.022, 0.018, 0.17), IRON, (x, BACK - 0.009, z - 0.113), round_=0.002)
        box((0.022, deep * 0.85, 0.012), IRON, (x, BACK - deep * 0.43, z - 0.034), round_=0.002)
        tube(curve([(x, BACK - 0.016, z - 0.185), (x, BACK - 0.06, z - 0.115), (x, BACK - deep * 0.8, z - 0.042)], 5), 0.006, IRON, 8)


def shelves():
    """The shelves on the right of the window: books, threads, jars and rolls."""
    x0, x1 = 0.12, 1.38
    shelf(x0, x1, 0.95)
    shelf(x0, x1, 1.33)
    y = BACK - 0.13
    books(x0 + 0.02, y, 0.95, 0.42)
    book((0.515, y, 0.95), 0.2, 0.03, 0.14, (0, 0, 80))
    jar((0.6, y - 0.01, 0.95), 0.045, 0.13, lid=OAK)
    jar((0.705, y + 0.02, 0.95), 0.036, 0.1)
    for i in range(5):
        for k in range(3 if i < 4 else 2):
            spool((0.79 + 0.047 * i, y - 0.05 + 0.05 * k, 0.95))
    for i in range(4):
        spool((0.81 + 0.047 * i, y - 0.03, 1.009))
    top = pot((1.18, y, 0.95), 0.062, 0.105, GLAZES[1])
    trailing(top, 11, 0.5, IVY, 0.036, BACK - 0.03)
    mug_with_tools((1.31, y, 0.95), 0.036, 0.09, 6)
    # The top shelf: rolls of leather, a box and a basket.
    for i, (dy, dz, k) in enumerate([(-0.05, 0.045, 4), (0.045, 0.045, 0), (0.0, 0.125, 6)]):
        roll((0.32 + rand(-0.02, 0.02), y + dy, 1.33 + dz), rand(0.3, 0.38), 0.044, LEATHERS[k])
    crate((0.68, y, 1.33), (0.24, 0.18, 0.14), WALNUT)
    for i in range(5):
        roll((0.6 + 0.04 * i, y + rand(-0.03, 0.03), 1.42 + rand(0, 0.02)), rand(0.16, 0.22), 0.018, pick(LEATHERS), (0, 90 + rand(-8, 8), 0), 2.0, False)
    books(0.84, y, 1.33, 1.0)
    jar((1.07, y, 1.33), 0.05, 0.16, GLAZES[0], OAK)
    fern(pot((1.24, y, 1.33), 0.055, 0.09, CLAY), 15, 0.2)


def counter():
    """The low bench along the back wall, below the window."""
    x0, x1, z, deep = -2.2, 1.36, -0.06, 0.5
    y0 = BACK - deep
    for k in range(3):
        span((x0, y0 + deep * k / 3 + 0.001, z - 0.045), (x1, y0 + deep * (k + 1) / 3 - 0.001, z), OAK, round_=0.004, wild=0.001)
    for x in (x0 + 0.05, -1.0, 0.2, x1 - 0.05):
        for y in (y0 + 0.06, BACK - 0.08):
            box((0.075, 0.075, z - 0.045 - FLOOR), BLUE, (x, y, (z - 0.045 + FLOOR) / 2), round_=0.006)
    span((x0 + 0.05, y0 + 0.03, FLOOR + 0.16), (x1 - 0.05, BACK - 0.05, FLOOR + 0.185), OAK, round_=0.004)
    span((x0 + 0.03, y0 + 0.045, z - 0.21), (x1 - 0.03, y0 + 0.07, z - 0.046), BLUE, round_=0.004)
    # Drawers.
    count = 6
    for i in range(count):
        a = x0 + 0.1 + (x1 - x0 - 0.2) * i / count
        b = x0 + 0.1 + (x1 - x0 - 0.2) * (i + 1) / count
        span((a + 0.012, y0 + 0.027, z - 0.195), (b - 0.012, y0 + 0.05, z - 0.06), BLUE, round_=0.005)
        span((a + 0.035, y0 + 0.022, z - 0.175), (b - 0.035, y0 + 0.03, z - 0.08), BLUE, round_=0.004)
        m = (a + b) / 2
        tube(curve([(m - 0.04, y0 + 0.024, z - 0.125), (m - 0.034, y0 - 0.004, z - 0.128), (m + 0.034, y0 - 0.004, z - 0.128), (m + 0.04, y0 + 0.024, z - 0.125)], 4), 0.0042, BRASS, 8)
    # Below: crates, baskets and rolls.
    low = FLOOR + 0.185
    crate((-1.85, BACK - 0.27, low), (0.42, 0.3, 0.26))
    for i in range(7):
        roll((-2.0 + 0.05 * i, BACK - 0.27 + rand(-0.08, 0.08), low + 0.24), 0.36, 0.026, pick(LEATHERS), (0, 90 + rand(-12, 12), rand(0, 90)), 2.0, False)
    basket((-1.3, BACK - 0.27, low), 0.17, 0.2)
    for i in range(6):
        cushion((0.13, 0.1, 0.07), pick([*LEATHERS, SUEDE]), (-1.3 + rand(-0.08, 0.08), BACK - 0.27 + rand(-0.08, 0.08), low + 0.19 + rand(0, 0.03)), (rand(-30, 30), rand(-30, 30), rand(0, 180)), 0.3)
    for i, (dx, dz) in enumerate([(0, 0), (0.115, 0), (0.23, 0), (0.345, 0), (0.0575, 0.1), (0.1725, 0.1), (0.2875, 0.1), (0.115, 0.2), (0.23, 0.2)]):
        roll((-0.75 + dx, BACK - 0.27, low + 0.057 + dz), 0.4, 0.055, LEATHERS[(i * 5 + 1) % 9], (0, 0, 90))
    crate((0.02, BACK - 0.27, low), (0.3, 0.3, 0.2), WALNUT)
    crate((0.55, BACK - 0.27, low), (0.46, 0.32, 0.24))
    for i in range(3):
        box((0.36 - 0.02 * i, 0.26, 0.006), LEATHERS[i], (0.55, BACK - 0.27, low + 0.246 + 0.007 * i), (0, 0, rand(-6, 6)), round_=0.002)
    jar((0.95, BACK - 0.25, low), 0.09, 0.27, GLAZES[4], OAK)
    jar((1.14, BACK - 0.25, low), 0.075, 0.2, GLAZES[1], OAK)

    # On the top, from the left.
    top = pot((-2.02, BACK - 0.2, z), 0.095, 0.15, GLAZES[0])
    swords(top, 13, 0.5)
    mug_with_tools((-1.74, BACK - 0.16, z), 0.048, 0.115, 9)
    mug_with_tools((-1.62, BACK - 0.2, z), 0.038, 0.09, 6)
    candle((-1.47, BACK - 0.22, z), 0.09)
    # A cutting board with a wallet that is not finished.
    box((0.42, 0.28, 0.014), GREEN, (-1.12, BACK - 0.29, z + 0.007), (0, 0, -6), round_=0.003)
    box((0.22, 0.1, 0.0035), LEATHERS[1], (-1.12, BACK - 0.27, z + 0.016), (0, 0, 9), round_=0.0015)
    box((0.1, 0.075, 0.0035), LEATHERS[0], (-1.0, BACK - 0.33, z + 0.017), (0, 0, -14), round_=0.0015)
    rod((-1.3, BACK - 0.36, z + 0.022), (-1.17, BACK - 0.385, z + 0.022), 0.008, WALNUT, 12)
    rod((-1.17, BACK - 0.385, z + 0.022), (-1.13, BACK - 0.392, z + 0.02), 0.004, STEEL, 8)
    # An iron vise.
    with group((-0.62, y0 + 0.1, z)):
        box((0.12, 0.13, 0.025), IRON, (0, 0, 0.0125), round_=0.005)
        lathe([(0.05, 0), (0.045, 0.04), (0.035, 0.05), (0, 0.05)], IRON, (0, 0, 0.02))
        box((0.13, 0.11, 0.06), IRON, (0, 0.02, 0.095), round_=0.012)
        box((0.13, 0.035, 0.05), IRON, (0, -0.075, 0.1), round_=0.01)
        box((0.12, 0.012, 0.025), STEEL, (0, -0.052, 0.128), round_=0.002)
        box((0.12, 0.012, 0.025), STEEL, (0, -0.03, 0.128), round_=0.002)
        rod((0, -0.16, 0.085), (0, -0.05, 0.085), 0.012, STEEL)
        rod((-0.07, -0.15, 0.115), (0.07, -0.15, 0.055), 0.005, STEEL, 10)
    # Leather that lies over the edge.
    def hang(u, v):
        x = -0.34 + 0.34 * u
        far = 0.46 * v
        flat = 0.2
        if far < flat:
            return Vector((x, y0 + flat - far, z + 0.004 + 0.003 * math.sin(u * 7)))
        down = far - flat
        return Vector((x + 0.01 * math.sin(v * 9), y0 - 0.012 - 0.012 * math.sin(u * 9 + 1) * min(down * 8, 1), z + 0.002 - down))

    sheet(hang, LEATHERS[8], 24, 40, 0.0028)
    roll((0.2, BACK - 0.2, z + 0.05), 0.34, 0.048, LEATHERS[2], (0, 0, 14))
    jar((0.5, BACK - 0.17, z), 0.05, 0.13, GLAZES[3], OAK)
    jar((0.63, BACK - 0.2, z), 0.04, 0.1, GLAZES[1], OAK)
    for i in range(6):
        spool((0.76 + 0.05 * (i % 3), BACK - 0.15 - 0.055 * (i // 3), z), size=1.1)
    for i in range(3):
        box((0.24 - 0.02 * i, 0.17, 0.028), pick(BOOKS), (1.08, BACK - 0.19, z + 0.014 + 0.029 * i), (0, 0, rand(-14, 14)), round_=0.003)
    lathe([(0, 0), (0.028, 0), (0.036, 0.02), (0.037, 0.07), (0.033, 0.07), (0.03, 0.02), (0, 0.012)], GLAZES[0], (1.08, BACK - 0.19, z + 0.087))
    torus(0.02, 0.0045, GLAZES[0], (1.123, BACK - 0.19, z + 0.125), (90, 0, 0), 16)


def sill():
    """Plants in the window."""
    y, z = BACK + 0.05, BACK_WINDOW[2]
    fern(pot((-1.66, y, z), 0.07, 0.11), 20, 0.26)
    top = pot((-1.42, y + 0.02, z), 0.045, 0.075, GLAZES[2])
    herbs_up(top, SAGE, 24, 0.17)
    top = pot((-0.42, y, z), 0.075, 0.12, CLAY)
    swords(top, 8, 0.36)
    top = pot((-0.62, y + 0.02, z), 0.048, 0.08, CLAY)
    herbs_up(top, LAVENDER, 30, 0.2)
    lathe([(0, 0), (0.03, 0), (0.042, 0.03), (0.043, 0.07), (0.022, 0.11), (0.018, 0.15), (0.022, 0.16), (0.015, 0.16), (0.014, 0.12), (0, 0.11)], GLAZES[3], (-0.92, y, z))
    x = LEFT - 0.05
    top = pot((x, 0.3, LEFT_WINDOW[2]), 0.07, 0.115, CLAY)
    trailing(top, 14, 0.45, IVY, 0.04)
    fern(top, 6, 0.2)
    top = pot((x, 1.1, LEFT_WINDOW[2]), 0.075, 0.12, GLAZES[1])
    fern(top, 20, 0.27)
    herbs_up(pot((x, 0.72, LEFT_WINDOW[2]), 0.045, 0.075), SAGE, 26, 0.16)


def herbs_up(at, material, count, high):
    at = Vector(at)
    for _ in range(count):
        a, r = rand(0, 2 * math.pi), rand(0.01, 0.07)
        end = at + Vector((math.cos(a) * r, math.sin(a) * r, high * rand(0.6, 1.0)))
        path = curve([at + Vector((math.cos(a), math.sin(a), 0)) * r * 0.2, (at + end) / 2 + Vector((0, 0, 0.01)), end], 5)
        tube(path, 0.0011, FERN, 4, kind="leaf")
        for i in range(2, len(path)):
            for _ in range(3 if material is LAVENDER and i > 6 else 2):
                m = material if material is not LAVENDER or i > 6 else SAGE
                way = Vector((rand(-1, 1), rand(-1, 1), rand(0.1, 1))).normalized()
                s = rand(0.014, 0.026) * (0.5 if m is LAVENDER else 1)
                blade([path[i] + way * s * t for t in (0, 0.35, 0.7, 1.0)], lambda t, s=s: s * 0.3 * math.sin(math.pi * (0.1 + 0.88 * t)), m, columns=1)


def chimney():
    """The brick chimney with the stove in front of it."""
    x0, x1, y0 = 1.48, RIGHT, 1.98
    span((x0 + 0.012, y0 + 0.012, FLOOR), (x1, BACK, TOP), MORTAR, round_=0)
    long, high, gap = 0.215, 0.062, 0.011
    rows = int((TOP - FLOOR) / (high + gap)) + 1
    for k in range(rows):
        z = FLOOR + k * (high + gap) + high / 2
        if z + high / 2 > TOP:
            break
        x = x0 - (long + gap) / 2 * (k % 2)
        while x < x1:
            a, b = max(x, x0), min(x + long, x1)
            if b - a > 0.03:
                box((b - a, 0.05, high), BRICK, ((a + b) / 2, y0 + 0.025 + rand(-0.0035, 0.0035), z), (0, rand(-0.5, 0.5), rand(-0.7, 0.7)), round_=0.006, wild=0.002, steps=1)
            x += long + gap
        # The left side.
        y = y0 + 0.055 + ((long + gap) / 2 if k % 2 else 0)
        while y < BACK:
            b = min(y + long, BACK)
            if b - y > 0.03:
                box((0.05, b - y, high), BRICK, (x0 + 0.025 + rand(-0.003, 0.003), (y + b) / 2, z), round_=0.006, wild=0.002, steps=1)
            y += long + gap
    # A stone plate below the stove, and a shelf above it.
    for i in range(4):
        for k in range(3):
            a, b = 1.34 + 0.315 * i, 1.12 + 0.29 * k
            box((0.31, 0.285, 0.035), STONE, (a + 0.157, b + 0.143, FLOOR + 0.0175 + rand(-0.002, 0.002)), round_=0.008, wild=0.004)
    box((1.16, 0.2, 0.07), BEAM, ((x0 + x1) / 2 - 0.01, y0 - 0.05, 0.62), round_=0.012, wild=0.004)
    candle((1.62, y0 - 0.06, 0.655), 0.13)
    candle((1.74, y0 - 0.04, 0.655), 0.07)
    # A clock.
    with group((2.22, y0 - 0.05, 0.655), (0, 0, 8)):
        box((0.23, 0.09, 0.03), WALNUT, (0, 0, 0.015), round_=0.005)
        lathe([(0.1, 0), (0.1, 0.07), (0, 0.07)], WALNUT, (0, 0.035, 0.13), (90, 0, 0), 40)
        torus(0.083, 0.006, BRASS, (0, -0.036, 0.13), (90, 0, 0), 40)
        lathe([(0.08, 0), (0.08, 0.002), (0, 0.002)], PAPER, (0, -0.035, 0.13), (90, 0, 0), 40)
        for k in range(12):
            a = math.radians(30 * k)
            box((0.004, 0.0015, 0.013), DARK, (0.066 * math.sin(a), -0.0385, 0.13 + 0.066 * math.cos(a)), (0, 30 * k, 0), round_=0)
        for turn, l in ((132, 0.04), (0, 0.058)):
            a = math.radians(turn)
            box((0.004, 0.0015, l), DARK, (l / 2 * math.sin(a), -0.04, 0.13 + l / 2 * math.cos(a)), (0, turn, 0), round_=0)
    jar((2.45, y0 - 0.05, 0.655), 0.05, 0.15, GLAZES[2])
    # A picture.
    picture((2.06, y0 - 0.012, 1.26), 0.52, 0.4, what="hills")


def flat(points, material, y=-0.0002):
    """A flat shape in a picture. The points are x and z."""
    bm = bmesh.new()
    face = bm.faces.new([bm.verts.new((x, y, z)) for x, z in points])
    face.normal_update()
    if face.normal.y > 0:
        face.normal_flip()
    add(bm, material)


def picture(at, wide, high, turn=(0, 0, 0), what="hide"):
    """A picture in a frame. It looks to -y."""
    with group(at, turn):
        for sx in (-1, 1):
            box((0.035, 0.024, high), WALNUT, (sx * (wide / 2 - 0.0175), 0, 0), round_=0.005)
            box((wide - 0.068, 0.022, 0.035), WALNUT, (0, 0, sx * (high / 2 - 0.0175)), round_=0.004)
        box((wide - 0.05, 0.006, high - 0.05), PAPER, (0, 0.004, 0), round_=0, steps=1)
        s = min(wide, high) * 0.33
        x0, z0 = wide / 2 - 0.075, high / 2 - 0.075
        if what == "hide":
            points = []
            for k in range(48):
                a = 2 * math.pi * k / 48
                r = 0.72 + 0.2 * math.cos(4 * a + math.pi) + 0.06 * math.sin(3 * a)
                points.append((s * 1.25 * r * math.cos(a), s * r * math.sin(a)))
            flat(points, LEATHERS[2])
        elif what == "hills":
            flat([(-x0, -z0), (x0, -z0), (x0, z0), (-x0, z0)], HILLS[0])
            flat([(0.3 * x0 + 0.22 * s * math.cos(a), 0.42 * z0 + 0.22 * s * math.sin(a)) for a in [2 * math.pi * k / 28 for k in range(28)]], HILLS[1], -0.0006)
            for i in range(3):
                line = [(x0 * (2 * k / 24 - 1), z0 * (0.18 - 0.36 * i + 0.17 * math.sin(k * 0.27 + i * 2.1) + 0.07 * math.sin(k * 0.71 + i))) for k in range(25)]
                flat([(-x0, -z0), *line, (x0, -z0)], HILLS[2 + i], -0.0010 - 0.0004 * i)
        else:
            stem = [(0.10 * s * math.sin(t * 2.5), 0, -1.25 * s + 2.4 * s * t) for t in [k / 10 for k in range(11)]]
            tube([(x, -0.0012, z) for x, _, z in stem], 0.0016, HILLS[4], 5)
            for k in range(2, 11):
                for side in (-1, 1):
                    x, _, z = stem[k]
                    long, a = s * (0.75 - 0.045 * k), math.radians(38 + 3 * k)
                    way, over = (side * math.cos(a), math.sin(a)), (-side * math.sin(a), math.cos(a))
                    half = [(t, 0.17 * math.sin(math.pi * t) ** 0.8) for t in [i / 8 for i in range(9)]]
                    points = half + [(t, -w) for t, w in half[-2:0:-1]]
                    flat([(x + long * (way[0] * t + over[0] * w), z + long * (way[1] * t + over[1] * w)) for t, w in points], HILLS[3 + (k + side) % 2], -0.0008)


HILLS = [rough(f"hill {i}", c, [k * 0.85 for k in c], 9.0, detail=(PORES, 0.15))
         for i, c in enumerate([(0.72, 0.5, 0.29), (0.85, 0.42, 0.14), (0.4, 0.33, 0.2), (0.2, 0.24, 0.12), (0.085, 0.125, 0.07)])]


def stove():
    x, y, z = 1.93, 1.5, FLOOR + 0.035
    w, d, h = 0.54, 0.42, 0.56
    for sx in (-1, 1):
        for sy in (-1, 1):
            tube(curve([(x + sx * (w / 2 - 0.05), y + sy * (d / 2 - 0.05), z + 0.16), (x + sx * (w / 2 - 0.01), y + sy * (d / 2 - 0.01), z + 0.08), (x + sx * (w / 2 + 0.005), y + sy * (d / 2 + 0.005), z)], 4), lambda t: 0.024 - 0.008 * t, IRON, 10)
    low = z + 0.14
    box((w, d, h), IRON, (x, y, low + h / 2), round_=0.018)
    box((w + 0.07, d + 0.07, 0.03), IRON, (x, y, low + h + 0.015), round_=0.01)
    box((w + 0.04, d + 0.04, 0.028), IRON, (x, y, low + 0.01), round_=0.009)
    front = y - d / 2
    # The door is a frame around the fire.
    dw, dh, m = 0.38, 0.32, low + h * 0.54
    for sx in (-1, 1):
        box((0.045, 0.028, dh), IRON, (x + sx * (dw / 2 - 0.022), front - 0.012, m), round_=0.007)
        box((dw - 0.084, 0.025, 0.045), IRON, (x, front - 0.0115, m + sx * (dh / 2 - 0.022)), round_=0.006)
    box((dw - 0.08, 0.004, dh - 0.08), FIRE, (x, front - 0.003, m), round_=0, steps=1)
    for sx in (-0.33, 0.33):
        box((0.008, 0.008, dh - 0.08), IRON, (x + sx * (dw - 0.09), front - 0.01, m), round_=0.002)
    for k in range(3):
        rod((x - 0.11 + 0.02 * k, front - 0.006, m - 0.08 + 0.028 * k), (x + 0.1 - 0.015 * k, front - 0.006, m - 0.092 + 0.03 * k), 0.017, DARK, 8)
    torus(0.017, 0.004, BRASS, (x + dw / 2 - 0.022, front - 0.036, m), (90, 0, 0), 16)
    box((0.3, 0.02, 0.035), IRON, (x, front - 0.01, low + 0.055), round_=0.005)
    # The pipe goes up, and then into the chimney.
    top = low + h + 0.03
    path = curve([(x, y + 0.08, top), (x, y + 0.08, top + 0.4), (x, y + 0.08, top + 0.92), (x, y + 0.13, top + 1.03), (x, y + 0.27, top + 1.06), (x, y + 0.52, top + 1.06)], 6)
    tube(path, 0.062, IRON, 24)
    for k in (0.03, 0.45, 0.85):
        torus(0.064, 0.006, IRON, (x, y + 0.08, top + k), sides=28)
    kettle((x - 0.14, y - 0.06, top), COPPER, 1.0, (0, 0, 200))
    lathe([(0, 0), (0.07, 0), (0.076, 0.01), (0.076, 0.1), (0.07, 0.1), (0.068, 0.012), (0, 0.012)], IRON, (x + 0.16, y - 0.08, top), sides=28)
    # Wood for the fire.
    crate((2.4, 1.36, FLOOR + 0.035), (0.34, 0.42, 0.26), OAK)
    for i in range(9):
        log((2.3 + 0.1 * (i % 3), 1.36, FLOOR + 0.12 + 0.085 * (i // 3) + 0.0), 0.36, rand(0.04, 0.05))
    # A poker and a brush.
    for i, end in enumerate((0, 1)):
        rod((1.56 + 0.05 * i, 1.93, FLOOR + 0.04), (1.57 + 0.05 * i, 1.965, FLOOR + 0.6), 0.006, IRON, 8)
        lathe([(0, 0), (0.012, 0.01), (0.014, 0.03), (0, 0.045)], BRASS, (1.57 + 0.05 * i, 1.965, FLOOR + 0.59), sides=12)


def log(at, long, radius):
    x, y, z = at
    bend = rand(0, 6)
    lathe([(radius, -long / 2), (radius, -long / 4), (radius, 0), (radius, long / 4), (radius, long / 2)], BARK, at, (90, 0, rand(-4, 4)), 14,
          lambda a, h: 1 + 0.07 * math.sin(3 * a + bend) + 0.03 * math.sin(7 * a + h * 20))
    for s in (-1, 1):
        lathe([(0, 0), (radius * 0.93, 0), (radius * 0.93, 0.002), (0, 0.002)], CUT_WOOD, (x, y + s * (long / 2 + 0.001), z), (90, 0, 0), 14)


def chair():
    """An old leather chair near the stove. It looks to the bench."""
    skin = LEATHERS[2]
    with group((2.02, 0.28, FLOOR), (0, 0, -62)):
        for sx in (-1, 1):
            for sy in (-1, 1):
                lathe([(0, 0), (0.013, 0), (0.02, 0.05), (0.026, 0.1), (0.022, 0.13)], WALNUT, (sx * 0.3, sy * 0.28, 0), sides=16)
            cushion((0.17, 0.72, 0.36), skin, (sx * 0.34, 0.0, 0.33), power=0.22)
            rod((sx * 0.34, -0.36, 0.5), (sx * 0.34, 0.3, 0.5), 0.088, skin, 24, end=0.03)
            for k in range(9):
                a = math.pi * k / 8
                lathe([(0, -0.003), (0.006, -0.002), (0.007, 0), (0, 0.001)], BRASS, (sx * 0.34 + 0.07 * math.cos(a), -0.365, 0.5 + 0.07 * math.sin(a)), (90, 0, 0), 8)
        cushion((0.6, 0.66, 0.2), skin, (0, 0, 0.23), power=0.15)
        cushion((0.54, 0.6, 0.17), skin, (0, -0.045, 0.385), power=0.3)
        cushion((0.68, 0.2, 0.72), skin, (0, 0.32, 0.6), (-12, 0, 0), power=0.3)
        cushion((0.52, 0.13, 0.5), skin, (0, 0.2, 0.68), (-14, 0, 0), power=0.4)
        cushion((0.36, 0.13, 0.36), WOOL_RED, (0.09, 0.12, 0.66), (-20, 8, 6), power=0.5)

        def throw(u, v):
            x = -0.36 - 0.0 + 0.3 * (u - 0.5)
            far = v * 0.95
            wave = 0.008 * math.sin(u * 14 + v * 3)
            r = 0.108 + wave
            if far < 0.3:
                return Vector((-0.34 - r, -0.12 + (u - 0.5) * 0.36, 0.5 - 0.3 + far))
            if far < 0.3 + math.pi * r:
                a = (far - 0.3) / r
                return Vector((-0.34 - r * math.cos(a), -0.12 + (u - 0.5) * 0.36, 0.5 + r * math.sin(a)))
            return Vector((-0.34 + r, -0.12 + (u - 0.5) * 0.36, 0.5 - (far - 0.3 - math.pi * r) * 0.3))

        sheet(throw, WOOL_CREAM, 24, 48, 0.008)
        cat((0.02, -0.13, 0.462), -8)


def side_table():
    x, y = 2.28, -0.45
    lathe([(0, 0), (0.22, 0), (0.228, 0.006), (0.228, 0.02), (0.22, 0.026), (0, 0.026)], OAK, (x, y, FLOOR + 0.5), sides=40, grain=0)
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.4
        rod((x + 0.2 * math.cos(a), y + 0.2 * math.sin(a), FLOOR), (x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), FLOOR + 0.5), 0.012, OAK, 12, top=0.017)
    z = FLOOR + 0.526
    box((0.15, 0.21, 0.022), BOOKS[1], (x - 0.05, y + 0.04, z + 0.011), (0, 0, 20), round_=0.003)
    box((0.14, 0.2, 0.018), BOOKS[0], (x - 0.05, y + 0.04, z + 0.031), (0, 0, 8), round_=0.003)
    lathe([(0, 0), (0.026, 0), (0.036, 0.02), (0.037, 0.075), (0.033, 0.075), (0.03, 0.055), (0, 0.055)], GLAZES[3], (x + 0.1, y - 0.06, z), sides=28)
    torus(0.021, 0.0045, GLAZES[3], (x + 0.143, y - 0.06, z + 0.04), (90, 0, 0), 16)
    # A standing lamp behind the chair.
    lathe([(0, 0), (0.14, 0), (0.145, 0.008), (0.05, 0.02), (0.012, 0.035), (0, 0.035)], BRASS, (2.35, 0.95, FLOOR), sides=32)
    rod((2.35, 0.95, FLOOR + 0.03), (2.35, 0.95, FLOOR + 1.42), 0.009, BRASS, 12)
    shade = [(0.19, 0), (0.115, 0.23)]
    lathe([*shade, (0.112, 0.23), (0.187, 0.0)], LAMPSHADE, (2.35, 0.95, FLOOR + 1.3), sides=40)
    lathe([(0, 0), (0.025, 0.01), (0.03, 0.03), (0.015, 0.06), (0, 0.065)], BULB, (2.35, 0.95, FLOOR + 1.37), sides=14)


def _lampshade(n, base):
    base.inputs["Base Color"].default_value = (0.8, 0.6, 0.35, 1)
    clear = n.new("ShaderNodeBsdfTranslucent", {"Color": (1.0, 0.72, 0.4, 1)}).outputs[0]
    both = n.new("ShaderNodeMixShader", {0: 0.55, 1: base.outputs[0], 2: clear}).outputs[0]
    n.tree.links.new(both, n.tree.nodes["Material Output"].inputs["Surface"])


LAMPSHADE = paint("lampshade", _lampshade)


def hides():
    """Hides on a rail at the left wall, and rolls in a rack."""
    x, z = LEFT + 0.2, 1.38
    y0, y1 = -1.75, -0.3
    rod((x, y0, z), (x, y1, z), 0.014, IRON, 12)
    for y in (y0 + 0.08, y1 - 0.08):
        rod((LEFT, y, z), (x, y, z), 0.01, IRON, 10)
    colors = [LEATHERS[0], LEATHERS[2], SUEDE, LEATHERS[4], LEATHERS[1], LEATHERS[6], LEATHERS[8]]
    for i, material in enumerate(colors):
        y = y0 + 0.14 + (y1 - y0 - 0.28) * i / (len(colors) - 1)
        long, wide, seed = rand(0.75, 1.1), rand(0.32, 0.4), rand(0, 90)

        def hide(u, v, y=y, long=long, wide=wide, seed=seed):
            down = v * long
            edge = 1.0 + 0.28 * noise.noise(Vector((seed, v * 3.2, 0.0 if u < 0.5 else 9.0))) + 0.18 * math.cos(v * 2 * math.pi)
            across = (u - 0.5) * wide * edge
            fold = 0.028 * math.sin(u * 11 + seed) * (0.35 + v) + 0.02 * noise.noise(Vector((u * 4, v * 3, seed)))
            return Vector((x + across * 0.5 + fold * 0.8, y + fold * 0.5 - across * 0.72, z + 0.016 - down - (0.05 * math.sin(u * math.pi) if v > 0.95 else 0)))

        sheet(hide, material, 26, 40, 0.003)
        for u in (-0.08, 0.08):
            box((0.018, 0.03, 0.04), STEEL, (x + u, y, z - 0.005), round_=0.003)
    # The rack.
    with group((LEFT + 0.24, -1.05, FLOOR)):
        for sy in (-0.62, 0.0, 0.62):
            for sx in (-0.16, 0.16):
                box((0.04, 0.04, 0.5), OAK, (sx, sy, 0.25), round_=0.004)
        for h in (0.06, 0.45):
            for sx in (-0.16, 0.16):
                box((0.03, 1.28, 0.04), OAK, (sx, 0, h), round_=0.004)
        box((0.34, 1.26, 0.015), OAK, (0, 0, 0.09))
        for i in range(13):
            r = rand(0.032, 0.05)
            l = rand(0.55, 0.85)
            sy = -0.54 + 0.09 * i
            roll((rand(-0.07, 0.07), sy, 0.1 + l / 2), l, r, pick([*LEATHERS, SUEDE, CANVAS]), (0, 90 + rand(-4, 4), rand(0, 360)), 2.6)


def door():
    """The door is in the right wall."""
    x, a, b, h = RIGHT, -2.35, -1.35, 1.24
    span((x - 0.03, a, FLOOR), (x, a + 0.1, h), OAK)
    span((x - 0.03, b - 0.1, FLOOR), (x, b, h), OAK)
    span((x - 0.034, a - 0.02, h), (x, b + 0.02, h + 0.11), OAK)
    n = 6
    for i in range(n):
        p = a + 0.1 + (b - a - 0.2) * i / n
        q = a + 0.1 + (b - a - 0.2) * (i + 1) / n
        span((x - 0.02, p + 0.0015, FLOOR + 0.01), (x + 0.02, q - 0.0015, h), BLUE, round_=0.004)
    for z in (FLOOR + 0.3, h - 0.3):
        span((x - 0.026, a + 0.1, z - 0.02), (x - 0.018, b - 0.35, z + 0.02), IRON, round_=0.002)
    lathe([(0, 0), (0.026, 0), (0.026, 0.004), (0.01, 0.008), (0.01, 0.03), (0.024, 0.042), (0.024, 0.055), (0, 0.064)], BRASS, (x - 0.02, b - 0.17, 0.14), (0, -90, 0), 24)
    # Hooks with an apron and a bag.
    y = -1.12
    span((x - 0.02, y - 0.12, 0.98), (x, y + 0.62, 1.06), OAK)
    for k in range(4):
        tube(curve([(x - 0.02, y + 0.17 * k, 1.03), (x - 0.06, y + 0.17 * k, 1.02), (x - 0.075, y + 0.17 * k, 1.05)], 4), 0.005, IRON, 8)

    def apron(u, v):
        wide = 0.2 if v < 0.25 else 0.2 + 0.2 * min((v - 0.25) * 5, 1)
        fold = 0.02 * math.sin(u * 15) * v
        return Vector((x - 0.05 - fold - 0.01 * v, y + (u - 0.5) * wide, 1.0 - 0.85 * v))

    sheet(apron, LEATHERS[1], 26, 40, 0.003)
    with group((x - 0.07, y + 0.42, 0.62), (0, 0, 90)):
        cushion((0.32, 0.09, 0.26), LEATHERS[3], power=0.25)
        box((0.3, 0.008, 0.15), LEATHERS[3], (0, 0.05, 0.05), round_=0.003)
        tube(curve([(-0.15, 0, 0.1), (-0.12, 0, 0.3), (0, 0, 0.42), (0.12, 0, 0.3), (0.15, 0, 0.1)], 6), 0.007, LEATHERS[3], 8, flat=0.4)


def dresser():
    """The cupboard behind the player."""
    x0, x1, y, z = -1.6, 0.7, FRONT, FLOOR
    d = 0.45
    span((x0, y, z + 0.08), (x1, y + d, 0.0), WALNUT, round_=0.006)
    span((x0 - 0.03, y, 0.0), (x1 + 0.03, y + d + 0.03, 0.035), OAK, round_=0.006)
    n = 4
    for i in range(n):
        a = x0 + (x1 - x0) * i / n
        b = x0 + (x1 - x0) * (i + 1) / n
        span((a + 0.015, y + d, z + 0.12), (b - 0.015, y + d + 0.018, -0.2), WALNUT, round_=0.004)
        span((a + 0.07, y + d + 0.016, z + 0.18), (b - 0.07, y + d + 0.024, -0.26), WALNUT, round_=0.004)
        span((a + 0.015, y + d, -0.185), (b - 0.015, y + d + 0.018, -0.02), WALNUT, round_=0.004)
        lathe([(0, 0), (0.007, 0), (0.007, 0.012), (0.015, 0.02), (0, 0.028)], BRASS, ((a + b) / 2, y + d + 0.018, -0.1), (-90, 0, 0), 16)
    # Shelves with leather lasts, boxes and books.
    for h in (0.62, 1.05):
        span((x0 + 0.1, y, h - 0.03), (x1 - 0.1, y + 0.25, h), OAK, round_=0.004)
    for h in (0.62, 1.05):
        x = x0 + 0.2
        while x < x1 - 0.3:
            kind = RNG.randrange(4)
            if kind == 0:
                for k in range(RNG.randrange(3, 7)):
                    wide = rand(0.02, 0.04)
                    with group((x + wide / 2, y + 0.12, h), (0, 0, 180)):
                        book((0, 0, 0), rand(0.17, 0.24), wide, 0.14)
                    x += wide + 0.002
                x += 0.05
            elif kind == 1:
                jar((x + 0.06, y + 0.12, h), rand(0.045, 0.06), rand(0.11, 0.18), lid=OAK)
                x += 0.16
            elif kind == 2:
                crate((x + 0.13, y + 0.12, h), (0.24, 0.18, 0.14), pick([PINE, WALNUT]))
                x += 0.3
            else:
                for dz in (0.045, 0.13):
                    roll((x + 0.17, y + 0.12, h + dz), 0.3, 0.043, pick(LEATHERS))
                x += 0.38
    top = 0.035
    fern(pot((x0 + 0.2, y + 0.2, top), 0.085, 0.13, GLAZES[0]), 22, 0.3)
    for i, high in enumerate((0.1, 0.15, 0.07)):
        candle((-0.7 + 0.11 * i, y + 0.2 + 0.05 * (i % 2), top), high)
    kettle((0.1, y + 0.22, top), GLAZES[1], 0.9, (0, 0, 40))
    for i in range(4):
        lathe([(0, 0), (0.026, 0), (0.036, 0.02), (0.037, 0.075), (0.033, 0.075), (0.03, 0.02), (0, 0.012)], GLAZES[i], (0.32 + 0.09 * i, y + 0.2 + 0.04 * (i % 2), top), sides=24)
    picture((1.5, y + 0.012, 0.85), 0.5, 0.65, (0, 0, 180))
    tree(pot((2.15, y + 0.42, FLOOR), 0.17, 0.28, CLAY), 1.3)


def rug():
    """A woven rug below the bench, with bands of colour."""
    x0, x1, y0, y1, z = -1.45, 1.45, -1.25, 0.95, FLOOR + 0.002

    def make(n, base):
        place = n.new("ShaderNodeNewGeometry").outputs["Position"]
        xyz = n.new("ShaderNodeSeparateXYZ", {0: place}).outputs
        # Zigzag bands along x.
        zig = n.math(n.math(xyz[1], 9.0, "MULTIPLY"), 0.5, "PINGPONG")
        band = n.math(n.math(xyz[0], 4.4, "MULTIPLY"), n.math(zig, 0.8, "MULTIPLY"), "ADD")
        share = n.new("ShaderNodeMath", {0: band}, operation="FRACT").outputs[0]
        ramp = n.new("ShaderNodeValToRGB", {"Fac": share})
        ramp.color_ramp.interpolation = "CONSTANT"
        ends = ramp.color_ramp.elements
        colors = [(0.0, (0.3, 0.055, 0.04)), (0.34, (0.55, 0.45, 0.32)), (0.4, (0.06, 0.1, 0.13)), (0.55, (0.5, 0.27, 0.08)), (0.62, (0.55, 0.45, 0.32)), (0.68, (0.2, 0.04, 0.032))]
        while len(ends) < len(colors):
            ends.new(0.9)
        for end, (at, color) in zip(ends, colors):
            end.position, end.color = at, (*color, 1)
        weave = n.new("ShaderNodeTexWave", {"Vector": place, "Scale": 60.0, "Distortion": 0.8, "Detail": 1.0}, bands_direction="Y").outputs[1]
        wear = n.noise(place, 3.0, 8.0, 0.7)
        color = n.mix(ramp.outputs[0], (0.4, 0.31, 0.22), n.range(wear, 0.45, 0.75, 0.0, 0.5))
        color = n.mix(color, n.ramp(weave, [(0.0, (0.62, 0.62, 0.62)), (1.0, (1.1, 1.1, 1.1))]), 1.0, "MULTIPLY")
        n.tree.links.new(color, base.inputs["Base Color"])
        n.tree.links.new(n.bump(weave, 2.0, 0.8), base.inputs["Normal"])

    cloth = paint("rug", make, detail=(WEAVE, 0.5))

    def on(u, v):
        x, y = x0 + (x1 - x0) * u, y0 + (y1 - y0) * v
        return Vector((x, y, z + 0.008 + 0.004 * noise.noise(Vector((x * 2.5, y * 2.5, 3)))))

    sheet(on, cloth, 50, 40, 0.009)
    for side, x in ((-1, x0), (1, x1)):
        y = y0 + 0.01
        while y < y1:
            tube([(x, y, z + 0.007), (x + side * 0.03, y + rand(-0.005, 0.005), z + 0.004), (x + side * 0.06, y + rand(-0.01, 0.01), z + 0.002)], 0.003, WOOL_CREAM, 4)
            y += 0.022


def stool(at):
    x, y = at
    lathe([(0, 0), (0.16, 0), (0.17, 0.008), (0.168, 0.028), (0.15, 0.036), (0, 0.03)], WALNUT, (x, y, FLOOR + 0.52), sides=40, grain=0)
    for k in range(4):
        a = math.pi / 4 + math.pi / 2 * k
        rod((x + 0.19 * math.cos(a), y + 0.19 * math.sin(a), FLOOR), (x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), FLOOR + 0.525), 0.016, WALNUT, 14)
    torus(0.158, 0.009, WALNUT, (x, y, FLOOR + 0.18), sides=32)


def above():
    """What hangs from the ceiling."""
    lamp((-0.95, 1.55, 1.12), 0.68, IRON)
    lamp((0.75, 1.55, 1.12), 0.68, IRON)
    lights([(LEFT + 0.05, 1.83, 1.72), (-1.6, 1.82, 1.63), (-0.8, 1.82, 1.72), (0.1, 1.82, 1.63), (0.9, 1.82, 1.71), (1.44, 1.84, 1.68)], 26)
    lights([(LEFT + 0.1, 1.8, 1.72), (LEFT + 0.08, 0.9, 1.64), (LEFT + 0.08, 0.0, 1.72), (LEFT + 0.08, -0.9, 1.64), (LEFT + 0.08, -1.8, 1.72)], 22)
    for i, material in enumerate([SAGE, LAVENDER, DRY, SAGE, LAVENDER]):
        herbs((-0.15 + 0.17 * i, 1.83, 1.62), material)
    # A plant that hangs near the left window.
    x, y, z = -2.1, -0.05, 1.05
    top = pot((x, y, z), 0.095, 0.13, GLAZES[1], False)
    for k in range(3):
        a = 2 * math.pi * k / 3
        tube([(x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), z + 0.12), (x, y, 1.75)], 0.002, ROPE, 5)
        tube([(x + 0.1 * math.cos(a), y + 0.1 * math.sin(a), z + 0.12), (x + 0.06 * math.cos(a), y + 0.06 * math.sin(a), z), (x, y, z - 0.03)], 0.002, ROPE, 5)
    trailing(top, 20, 0.75, IVY, 0.045)


def corner():
    """A tall plant and a basket in the corner behind the player."""
    tree(pot((-2.18, -2.55, FLOOR), 0.18, 0.3, GLAZES[2]), 1.45)
    basket((-2.15, -1.98, FLOOR), 0.17, 0.3)
    for i in range(5):
        roll((-2.15 + rand(-0.07, 0.07), -1.98 + rand(-0.07, 0.07), FLOOR + 0.4), rand(0.6, 0.75), 0.036, pick([PAPER, CANVAS, *LEATHERS]), (0, 90 + rand(-9, 9), rand(0, 360)), 2.2, False)


def walls():
    """Pictures, a wreath and a shelf, so that no wall is empty."""
    # The right wall, above the chair: a shelf with books, a plant and a radio.
    with group((RIGHT, 0, 0), (0, 0, -90)):
        # Here x goes to the front of the room, and the wall is at y = 0.
        for a, b, h in [(-1.0, 0.5, 0.98), (-0.85, 0.35, 1.36)]:
            span((a, -0.22, h - 0.028), (b, 0, h), OAK, round_=0.004)
            for x in (a + 0.12, b - 0.12):
                tube(curve([(x, -0.012, h - 0.17), (x, -0.05, h - 0.1), (x, -0.18, h - 0.034)], 5), 0.008, IRON, 8)
        books(-0.96, -0.11, 0.98, -0.55)
        with group((-0.36, -0.11, 0.98)):
            box((0.28, 0.13, 0.18), WALNUT, (0, 0, 0.09), round_=0.02, steps=4)
            box((0.13, 0.004, 0.13), CANVAS, (-0.055, -0.065, 0.09), round_=0.002)
            lathe([(0, 0), (0.033, 0), (0.033, 0.003), (0, 0.003)], PAPER, (0.075, -0.064, 0.115), (90, 0, 0), 28)
            for x in (0.05, 0.1):
                lathe([(0, 0), (0.011, 0), (0.01, 0.014), (0, 0.014)], BRASS, (x, -0.064, 0.045), (90, 0, 0), 16)
        jar((-0.1, -0.11, 0.98), 0.05, 0.14, GLAZES[3], OAK)
        jar((0.02, -0.1, 0.98), 0.038, 0.1, GLAZES[0], OAK)
        trailing(pot((0.32, -0.11, 0.98), 0.065, 0.105, GLAZES[2]), 13, 0.5, IVY, 0.04, -0.03)
        crate((-0.68, -0.11, 1.36), (0.22, 0.17, 0.13), PINE)
        fern(pot((-0.42, -0.11, 1.36), 0.06, 0.1, CLAY), 16, 0.2)
        for dy, dz, k in [(-0.045, 0.043, 1), (0.045, 0.043, 7), (0.0, 0.12, 0)]:
            roll((-0.08, -0.115 + dy, 1.36 + dz), 0.32, 0.042, LEATHERS[k])
        jar((0.22, -0.11, 1.36), 0.05, 0.16, GLAZES[1])
        picture((-1.42, -0.012, 1.0), 0.36, 0.46, what="leaves")
        # Boots below the hooks.
        for k, (x, turn) in enumerate([(0.62, 6), (0.76, -4), (1.02, 12), (1.16, 3)]):
            boot((x, -0.17, FLOOR), LEATHERS[1 if k < 2 else 3], turn)
    # The front wall: small pictures and a wreath.
    with group((0, FRONT, 0), (0, 0, 180)):
        for x, z, w, h, what in [(-1.98, 1.02, 0.3, 0.38, "leaves"), (1.98, 0.62, 0.26, 0.34, "leaves"), (1.98, 1.05, 0.34, 0.26, "hills")]:
            picture((x, -0.012, z), w, h, what=what)
        for k in range(150):
            a = rand(0, 2 * math.pi)
            r = 0.17 + rand(-0.025, 0.025)
            at = Vector((0.45 + r * math.cos(a), -0.03 + rand(-0.02, 0.01), 1.52 + r * math.sin(a)))
            way = Vector((-math.sin(a) + rand(-0.8, 0.8), rand(-0.8, 0), math.cos(a) + rand(-0.8, 0.8))).normalized()
            s = rand(0.04, 0.07)
            blade([at + way * s * t for t in (0, 0.3, 0.65, 1.0)], lambda t, s=s: s * 0.24 * math.sin(math.pi * (0.1 + 0.88 * t)), pick([SAGE, IVY, DRY]), columns=1)
    lights([(LEFT + 0.1, FRONT + 0.3, 1.7), (-1.2, FRONT + 0.28, 1.6), (0.0, FRONT + 0.28, 1.7), (1.2, FRONT + 0.28, 1.6), (RIGHT - 0.1, FRONT + 0.3, 1.7)], 24)


def boot(at, material, turn=0):
    """The front of the boot looks to -y."""
    with group(at, (0, 0, turn)):
        def on(u, v):
            a = 2 * math.pi * u
            if v < 0.5:
                t = v / 0.5
                r = 0.044 * (1 - 0.1 * t)
                return Vector((r * math.cos(a), 0.05 + 1.1 * r * math.sin(a), 0.3 - 0.2 * t))
            t = (v - 0.5) / 0.5
            long = 0.055 + 0.075 * min(t * 1.7, 1)
            shape = 1 - max(t - 0.85, 0) * 1.2
            y = 0.05 - (long - 0.05) * 0.9 + long * math.sin(a) * shape
            return Vector((0.042 * math.cos(a) * shape * (1 + 0.1 * t), y, max(0.1 - 0.085 * t - 0.03 * max(-math.sin(a), 0) * t, 0.022)))

        sheet(on, material, 28, 22, 0.004)
        cushion((0.092, 0.27, 0.024), DARK, (0, -0.02, 0.012), power=0.12)
        for k in range(5):
            rod((-0.018, -0.002 - 0.004 * k, 0.24 - 0.028 * k), (0.018, -0.002 - 0.004 * k, 0.232 - 0.028 * k), 0.003, ROPE, 6)


def cat(at, turn=0):
    """A cat that sleeps in a circle. Its head looks to -y."""

    def soft(balls):
        data = bpy.data.metaballs.new("cat")
        data.resolution, data.threshold = 0.009, 0.4
        for x, y, z, r in balls:
            e = data.elements.new()
            e.co, e.radius = (x, y, z), r
        thing = bpy.data.objects.new("cat", data)
        bpy.context.scene.collection.objects.link(thing)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(thing)
        bpy.data.metaballs.remove(data)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        part = add(bm, FUR, smooth=180, grain=0)
        # The stripes go around the body, so the paint needs the place without a random start.
        inside = STACK[-1].inverted()
        for v, value in zip(part.data.vertices, part.data.attributes["grain"].data):
            value.vector = inside @ v.co

    body = []
    for k in range(20):
        t = k / 19
        a = math.radians(-20 + 262 * t)
        wide = 0.074 + 0.034 * math.sin(math.pi * min(t * 1.15, 1)) ** 0.8
        body.append((0.112 * math.cos(a), 0.1 * math.sin(a), 0.058 + 0.02 * math.sin(math.pi * t), wide))
    tail = []
    for k in range(26):
        t = k / 25
        a = math.radians(236 + 118 * t)
        tail.append(((0.182 - 0.01 * t) * math.cos(a), (0.168 + 0.006 * t) * math.sin(a), 0.024, 0.031 - 0.007 * t))
    with group(at, (0, 0, turn)):
        soft(body + [(0.0, 0.0, 0.05, 0.08)])
        soft(tail)
        # The head lies on the tail.
        with group((0.085, -0.098, 0.078), (14, 0, 24)):
            soft([(0, 0, 0, 0.071), (0.026, -0.018, -0.008, 0.045), (-0.026, -0.018, -0.008, 0.045), (0, -0.04, -0.014, 0.034)])
            for side in (-1, 1):
                lathe([(0.021, 0), (0.0165, 0.014), (0.0085, 0.03), (0.002, 0.039), (0, 0.04)], FUR, (side * 0.029, 0.002, 0.03), (6, side * 20, 0), 14, size=(1, 0.42, 1), smooth=80)
                lathe([(0.013, 0), (0.0105, 0.011), (0.005, 0.024), (0, 0.03)], NOSE, (side * 0.029, -0.0045, 0.032), (6, side * 20, 0), 12, size=(1, 0.38, 1), smooth=80)
                # A closed eye.
                tube([(side * (0.021 + 0.011 * math.cos(b)), -0.054 + 0.004 * abs(math.cos(b)), 0.001 + 0.006 * math.sin(b)) for b in [math.radians(200 + 14 * k) for k in range(11)]], 0.0013, DARK, 5)
                for k in range(3):
                    tube([(side * 0.014, -0.058, -0.013 - 0.003 * k), (side * 0.045, -0.062, -0.009 - 0.007 * k), (side * 0.068, -0.055, -0.01 - 0.012 * k)], 0.0005, PAPER, 4)
            cushion((0.011, 0.007, 0.007), NOSE, (0, -0.0655, -0.006), power=0.6)


NOSE = rough("nose", (0.5, 0.2, 0.15), None, 30.0)


def _fur(n, base):
    place = n.grain()
    x = n.new("ShaderNodeSeparateXYZ", {0: place}).outputs
    angle = n.math(x[1], x[0], "ARCTAN2")
    bend = n.noise(place, 16.0, 3.0)
    way = n.math(n.math(angle, 4.6, "MULTIPLY"), n.math(bend, 2.6, "MULTIPLY"), "ADD")
    bands = n.math(way, 1.0, "PINGPONG")
    hair = n.noise(place, 420.0, 3.0, 0.7)
    # No stripes at the point where they all come together.
    middle = n.range(n.new("ShaderNodeVectorMath", {0: place}, operation="LENGTH").outputs["Value"], 0.03, 0.11, 0.6, 0.0)
    bands = n.math(n.math(bands, 1.0, "MULTIPLY"), middle, "MAXIMUM")
    value = n.math(n.math(bands, 0.75, "MULTIPLY"), n.math(hair, 0.45, "MULTIPLY"), "ADD")
    color = n.ramp(value, [(0.3, (0.27, 0.105, 0.034)), (0.55, (0.6, 0.3, 0.115)), (0.95, (0.72, 0.45, 0.22))])
    # The lower side is white.
    low = n.range(n.math(x[2], n.math(bend, 0.02, "MULTIPLY"), "ADD"), 0.018, 0.04, 0.75, 0.0)
    n.tree.links.new(n.mix(color, (0.78, 0.68, 0.54), low), base.inputs["Base Color"])
    n.tree.links.new(n.bump(hair, 2.0, 0.8), base.inputs["Normal"])


FUR = paint("fur", _fur, detail=(PORES, 0.5))


def bench_block():
    """A simple bench in the place of the bench of the game. It gives its shadow only."""
    span((-0.7, -0.33, -0.042), (0.7, 0.33, -0.004), OAK, kind="bench")
    for sx in (-0.62, 0.62):
        for sy in (-0.26, 0.26):
            box((0.09, 0.09, 0.82), OAK, (sx, sy, FLOOR + 0.41), kind="bench")
    span((-0.6, -0.28, FLOOR + 0.2), (0.6, 0.28, FLOOR + 0.23), OAK, kind="bench")


def build(with_outside=True):
    for make in [shell, counter, sill, shelves, lambda: tool_wall(0.14, 1.36, 0.22, 0.72), chimney, stove, chair, side_table, hides, door, dresser, rug,
                 lambda: stool((-1.25, 0.75)), above, corner, walls, bench_block, cover]:
        make()
    if with_outside:
        outside()
