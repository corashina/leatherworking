"""The things that the player gets with stars: python things.py <assets/things> [samples] [names]
For a test picture: python things.py look <folder> <names of the views> [width] [samples]

Each thing is one small mesh, and each of its points holds its light. A second mesh, the patch, lies on the
surface below the thing or behind it. It holds the shadow and the added light of the thing.
"""

import math
import os
import sys
import time

import bpy
import bmesh
import numpy as np
from mathutils import Vector

import finish
import kit
import light
import room
import unwrap
from kit import add, box, curve, group, lathe, rod, sheet, torus, tube
from room import BACK, BRASS, FLOOR, GLAZES, LEFT, RIGHT, rand

COUNTER = -0.06
CELL = 0.012  # The step between the points of a patch, m.
LONGEST = 0.022  # The longest side of a triangle, m. Shorter sides show the light better.
LONGEST_LARGE = 0.06  # The same for a large thing.
LARGE = {"record_player"}
# Brass in a dark place gets more light, because it reflects the windows.
BRIGHTER = {"record_player": 1.3, "golden_star": 1.7}
ALPHA_STEPS = 880  # `detail` in `room.wesl` is 1.0 for this number. It is DETAIL_CM / DETAIL_STEP in `room.rs`.
OAK_COLOR, PLASTER_COLOR, FLOOR_COLOR = (0.33, 0.19, 0.09), (0.64, 0.52, 0.37), (0.24, 0.125, 0.06)
WARM = (1.0, 0.6, 0.28)

ROSE = kit.leaf("rose", (0.6, 0.1, 0.075), (0.62, 0.16, 0.1))
CREAM_FLOWER = kit.leaf("cream flower", (0.78, 0.63, 0.42), (0.72, 0.5, 0.25))
SUN_FLOWER = kit.leaf("sun flower", (0.8, 0.4, 0.05), (0.7, 0.3, 0.04))
TEA = kit.rough("tea", (0.12, 0.035, 0.01), None, 4.0, 0.8, 0.0, 0.0)
GOLD = kit.rough("gold", (0.85, 0.52, 0.13), (0.7, 0.4, 0.09), 9.0, 0.95, 0.1, 0.0, 1.0)
SKY = [kit.rough(f"sea {i}", c, [k * 0.88 for k in c], 9.0) for i, c in enumerate(
    [(0.8, 0.52, 0.27), (0.9, 0.68, 0.36), (0.12, 0.22, 0.25), (0.075, 0.15, 0.18), (0.78, 0.68, 0.5), (0.2, 0.07, 0.04), (0.17, 0.2, 0.13)])]


def flower(at, way, size, material, middle, petals=9, rows=2):
    """Petals around the direction `way`."""
    at, way = Vector(at), Vector(way).normalized()
    side = way.cross(Vector((0, 0, 1)) if abs(way.z) < 0.9 else Vector((1, 0, 0))).normalized()
    other = way.cross(side)
    for row in range(rows):
        for k in range(petals):
            a = 2 * math.pi * (k + row * 0.5) / petals + rand(-0.1, 0.1)
            out = side * math.cos(a) + other * math.sin(a)
            long, up = size * (1 - 0.25 * row) * rand(0.88, 1.1), 0.18 + 0.4 * row
            points = [at + out * long * t + way * long * (up * t - 0.35 * t * t) for t in (0.08, 0.35, 0.65, 0.88, 1.0)]
            room.blade(points, lambda t: size * 0.26 * math.sin(math.pi * (0.1 + 0.82 * t)) ** 0.7, material, 0.15)
    with group(at, [math.degrees(a) for a in way.to_track_quat("Z", "Y").to_euler()]):
        lathe([(size * 0.24, 0), (size * 0.22, size * 0.09), (size * 0.12, size * 0.16), (0, size * 0.17)], middle, sides=14)


def cup(at, radius, high, glaze, turn=0, saucer=False):
    r, h = radius, high
    with group(at, (0, 0, turn)):
        lathe([(0, 0), (r * 0.7, 0), (r * 0.76, 0.003), (r * 0.98, h * 0.3), (r, h * 0.6), (r * 1.02, h - 0.002), (r * 0.99, h), (r * 0.94, h - 0.002), (r * 0.92, h * 0.84)], glaze, sides=40, smooth=60)
        lathe([(r * 0.925, h * 0.84), (0, h * 0.84)], TEA, sides=40)
        tube(curve([(r * 0.94, 0, h * 0.82), (r * 1.38, 0, h * 0.8), (r * 1.5, 0, h * 0.5), (r * 1.3, 0, h * 0.25), (r * 0.92, 0, h * 0.24)], 6), 0.0052, glaze, 10)
        if saucer:
            lathe([(0, -0.006), (r * 0.8, -0.006), (r * 1.55, 0.004), (r * 1.52, 0.006), (r * 0.8, -0.002), (0, -0.002)], glaze, sides=40)


def small_plant():
    """A plant with flowers in a painted pot."""
    at = (-0.83, BACK - 0.14, COUNTER)
    top = room.pot(at, 0.068, 0.105, GLAZES[3])
    for k in range(3):
        torus(0.0675 + 0.0012 * k, 0.0022, GLAZES[1], (at[0], at[1], at[2] + 0.045 + 0.014 * k), sides=36)
    for k in range(26):
        a, r = rand(0, 2 * math.pi), rand(0.03, 0.1)
        out = Vector((math.cos(a), math.sin(a), 0))
        end = top + out * r + Vector((0, 0, rand(0.05, 0.15) - r * 0.25))
        path = curve([top + out * 0.012, (top + end) / 2 + Vector((0, 0, 0.025)), end], 5)
        tube(path, 0.0014, room.FERN, 5, kind="leaf")
        if k % 3 == 0:
            flower(end + Vector((0, 0, 0.012)), out * 0.5 + Vector((0, -0.35, 0.8)), 0.027, ROSE, GLAZES[3], 7)
        else:
            long = rand(0.05, 0.07)
            way = (out + Vector((0, 0, rand(-0.1, 0.35)))).normalized()
            room.blade([end + way * long * t - Vector((0, 0, 0.3 * long * t * t)) for t in (0, 0.25, 0.5, 0.75, 1.0)], room.heart(long), pick_leaf(k))


def pick_leaf(k):
    return (room.FIG, room.IVY, room.FERN)[k % 3]


def mug():
    """A large mug of tea on a piece of leather."""
    at = (-0.42, BACK - 0.33, COUNTER)
    lathe([(0, 0), (0.062, 0), (0.063, 0.0015), (0.062, 0.004), (0, 0.004)], room.LEATHERS[1], at, sides=40)
    cup((at[0], at[1], at[2] + 0.0045), 0.044, 0.1, GLAZES[0], -35)
    torus(0.0448, 0.0016, GLAZES[1], (at[0], at[1], at[2] + 0.078), sides=40)


def brass_lamp():
    """A small table lamp with a round brass shade."""
    x, y, z = -0.2, BACK - 0.13, COUNTER
    lathe([(0, 0), (0.075, 0), (0.08, 0.006), (0.076, 0.014), (0.05, 0.022), (0.022, 0.034), (0.011, 0.06), (0.009, 0.1), (0.015, 0.108), (0.015, 0.116), (0.0085, 0.124), (0.0075, 0.22), (0.013, 0.226), (0.013, 0.236), (0.0085, 0.242), (0.0085, 0.3), (0, 0.3)], BRASS, (x, y, z), sides=40, smooth=50)
    dome = [(0.112 * math.cos(a), 0.095 * math.sin(a)) for a in [math.pi / 2 * k / 12 for k in range(12)]]
    lathe([(0.114, -0.004), (0.116, 0.0), *[(r, h) for r, h in dome], (0.016, 0.097), (0.012, 0.112), (0, 0.118)], BRASS, (x, y, z + 0.255), sides=48, smooth=50)
    lathe([(r * 0.965, h * 0.96 - 0.003) for r, h in dome] + [(0, 0.09)], room.CREAM, (x, y, z + 0.255), sides=48)
    lathe([(0, -0.024), (0.014, -0.02), (0.02, -0.006), (0.016, 0.008), (0.008, 0.018), (0, 0.018)], room.BULB, (x, y, z + 0.275), sides=20)
    lamp((x, y, z + 0.235), 5.0, 0.025)


def record_player():
    """A record player with a brass horn, on a small cupboard below the left window."""
    with group((LEFT + 0.29, 0.62, FLOOR), (0, 0, 78)):
        # Here the front looks to -y.
        w, d, h = 0.56, 0.4, 0.56
        for sx in (-1, 1):
            for sy in (-1, 1):
                rod((sx * (w / 2 - 0.035), sy * (d / 2 - 0.035), 0), (sx * (w / 2 - 0.035), sy * (d / 2 - 0.035), 0.13), 0.013, room.WALNUT, 14, top=0.02)
        box((w, d, 0.02), room.WALNUT, (0, 0, h - 0.01), round_=0.004)
        box((w, d, 0.02), room.WALNUT, (0, 0, 0.14), round_=0.004)
        for sx in (-1, 0, 1):
            box((0.018, d - 0.01, h - 0.16), room.WALNUT, (sx * (w / 2 - 0.009), 0, 0.14 + (h - 0.16) / 2), round_=0.003)
        box((w - 0.03, 0.012, h - 0.17), room.WALNUT, (0, d / 2 - 0.02, 0.14 + (h - 0.16) / 2), round_=0.002)
        # Records.
        x = -w / 2 + 0.024
        while x < w / 2 - 0.05:
            thick = rand(0.006, 0.012)
            if abs(x + thick / 2) > 0.016:
                box((thick * 0.9, 0.3, rand(0.3, 0.315)), room.BOOKS[int(rand(0, 6.99))], (x + thick / 2, rand(-0.025, -0.01), 0.15 + 0.157), (0, rand(-1, 3), 0), round_=0, steps=1)
            x += thick
        # The player.
        with group((-0.02, 0, h)):
            box((0.34, 0.32, 0.018), room.OAK, (0, 0, 0.009), round_=0.005)
            box((0.31, 0.29, 0.085), room.OAK, (0, 0, 0.06), round_=0.006)
            box((0.34, 0.32, 0.014), room.OAK, (0, 0, 0.108), round_=0.005)
            for sx in (-1, 1):
                box((0.1, 0.004, 0.045), room.WALNUT, (sx * 0.075, -0.146, 0.058), round_=0.001)
            lathe([(0, 0), (0.132, 0), (0.134, 0.004), (0.132, 0.008), (0, 0.008)], room.WOOL_RED, (0, -0.01, 0.116), sides=48)
            lathe([(0, 0), (0.125, 0), (0.125, 0.003), (0.044, 0.003)], RECORD, (0, -0.01, 0.1245), sides=56)
            lathe([(0.044, 0), (0.006, 0), (0.005, 0.008), (0, 0.009)], GLAZES[3], (0, -0.01, 0.1276), sides=32)
            # The arm, the horn and the handle.
            rod((0.12, 0.13, 0.112), (0.12, 0.13, 0.2), 0.012, BRASS, 16)
            tube(curve([(0.12, 0.13, 0.195), (0.13, 0.08, 0.2), (0.11, 0.02, 0.18), (0.075, -0.045, 0.15)], 6), 0.0065, BRASS, 10)
            rod((0.079, -0.042, 0.158), (0.07, -0.055, 0.132), 0.017, BRASS, 18)
            path = curve([(0.12, 0.13, 0.195), (0.12, 0.165, 0.25), (0.11, 0.17, 0.32), (0.08, 0.12, 0.38), (0.035, 0.03, 0.41), (-0.02, -0.08, 0.425)], 7)
            horn(path)
            tube(curve([(0.155, 0, 0.06), (0.2, 0, 0.06), (0.205, 0, 0.05), (0.205, 0, 0.0)], 5), 0.004, BRASS, 8)
            rod((0.2, 0, 0.0), (0.24, 0, 0.0), 0.008, room.WALNUT, 12)


RECORD = kit.rough("record", (0.02, 0.018, 0.017), None, 5.0, 0.75, 0.0, 0.0)


def horn(path):
    """A brass flower that opens at the end of the path."""
    n, sides = len(path), 48
    wide = lambda t: 0.011 + 0.03 * t**2 + 0.125 * t**7
    for inner in (False, True):
        bm, rings, side = bmesh.new(), [], None
        for i, p in enumerate(path):
            ahead = (path[min(i + 1, n - 1)] - path[max(i - 1, 0)]).normalized()
            side = ahead.cross(Vector((0, 0, 1))).normalized() if side is None else (side - ahead * side.dot(ahead)).normalized()
            other, t = ahead.cross(side), i / (n - 1)
            ring = []
            for k in range(sides):
                a = 2 * math.pi * k / sides
                r = (wide(t) - 0.0015 * inner) * (1 + 0.07 * t**5 * abs(math.sin(4 * a)))
                ring.append(bm.verts.new(p + (side * math.cos(a) + other * math.sin(a)) * r - ahead * 0.028 * t**9 * (1 - abs(math.sin(4 * a)))))
            rings.append(ring)
        for a, b in zip(rings, rings[1:]):
            for k in range(sides):
                j = (k + 1) % sides
                bm.faces.new((a[j], a[k], b[k], b[j]) if inner else (a[k], a[j], b[j], b[k]))
        add(bm, BRASS, smooth=70)


def teapot():
    """A teapot and two cups on a tray."""
    with group((0.64, BACK - 0.385, COUNTER), (0, 0, -7)):
        box((0.36, 0.21, 0.01), room.WALNUT, (0, 0, 0.005), round_=0.003)
        for sy in (-1, 1):
            box((0.36, 0.012, 0.024), room.WALNUT, (0, sy * 0.1, 0.015), round_=0.004)
        for sx in (-1, 1):
            box((0.012, 0.21, 0.024), room.WALNUT, (sx * 0.176, 0, 0.015), round_=0.004)
        with group((0.075, 0.015, 0.01), (0, 0, 200)):
            glaze = GLAZES[1]
            lathe([(0, 0), (0.04, 0), (0.043, 0.005), (0.066, 0.03), (0.073, 0.058), (0.064, 0.088), (0.043, 0.106), (0.036, 0.109), (0.037, 0.113), (0.022, 0.121), (0.007, 0.125), (0.0065, 0.13), (0.012, 0.138), (0.009, 0.146), (0, 0.148)], glaze, sides=44, smooth=50)
            tube(curve([(0.06, 0, 0.045), (0.092, 0, 0.055), (0.104, 0, 0.085), (0.124, 0, 0.108)], 6), lambda t: 0.0165 - 0.0085 * t, glaze, 14)
            tube(curve([(-0.056, 0, 0.092), (-0.095, 0, 0.1), (-0.114, 0, 0.07), (-0.098, 0, 0.038), (-0.064, 0, 0.036)], 6), 0.0062, glaze, 12)
            for z, r in ((0.05, 0.0728), (0.056, 0.0735)):
                torus(r, 0.0014, GLAZES[0], (0, 0, z), sides=44)
        cup((-0.075, -0.045, 0.017), 0.03, 0.05, GLAZES[1], 215, True)
        cup((-0.105, 0.05, 0.017), 0.03, 0.05, GLAZES[1], 160, True)


def wall_picture():
    """The sea with a small boat, in a wide frame, above the chair."""
    wide, high = 0.72, 0.46
    with group((RIGHT - 0.012, 0.3, 0.62), (0, 0, -90)):
        for sx in (-1, 1):
            box((0.045, 0.03, high), room.OAK, (sx * (wide / 2 - 0.0225), 0, 0), round_=0.007)
            box((wide - 0.088, 0.028, 0.045), room.OAK, (0, 0, sx * (high / 2 - 0.0225)), round_=0.006)
        box((wide - 0.06, 0.006, high - 0.06), room.PAPER, (0, 0.006, 0), round_=0, steps=1)
        x0, z0 = wide / 2 - 0.085, high / 2 - 0.085
        disc = lambda x, z, r, k=36: [(x + r * math.cos(2 * math.pi * i / k), z + r * math.sin(2 * math.pi * i / k)) for i in range(k)]
        room.flat([(-x0, -z0), (x0, -z0), (x0, z0), (-x0, z0)], SKY[0])
        room.flat(disc(0.1, 0.035, 0.042), SKY[1], -0.0006)
        room.flat([(-x0, -0.02), *[(-x0 + 0.3 * t, -0.02 + 0.055 * math.sin(math.pi * t) ** 0.7 * (1 - 0.4 * t)) for t in [k / 16 for k in range(1, 16)]], (-x0 + 0.3, -0.02)], SKY[6], -0.0009)
        for i, z in enumerate((-0.02, -0.075)):
            line = [(x0 * (2 * k / 40 - 1), z + 0.004 * i * math.sin(k * 0.9)) for k in range(41)]
            room.flat([(-x0, -z0), *line, (x0, -z0)], SKY[2 + i], -0.0012 - 0.0004 * i)
        for k in range(6):
            w = 0.045 - 0.005 * k + 0.012 * (k % 2)
            room.flat([(0.1 - w, -0.03 - 0.013 * k), (0.1 + w, -0.03 - 0.013 * k), (0.1 + w * 0.9, -0.0335 - 0.013 * k), (0.1 - w * 0.9, -0.0335 - 0.013 * k)], SKY[1], -0.002)
        room.flat([(-0.055, -0.052), (0.02, -0.052), (0.004, -0.07), (-0.042, -0.07)], SKY[5], -0.0024)
        room.flat([(-0.014, -0.046), (-0.014, 0.062), (0.026, -0.046)], SKY[4], -0.0024)
        room.flat([(-0.02, -0.046), (-0.05, -0.046), (-0.02, 0.045)], SKY[4], -0.0024)


def wall_clock():
    """A clock with a pendulum, left of the window."""
    with group((-2.275, BACK - 0.06, 0.93)):
        box((0.23, 0.11, 0.62), room.WALNUT, (0, 0.005, 0), round_=0.006)
        box((0.27, 0.12, 0.022), room.WALNUT, (0, 0, 0.318), round_=0.006)
        box((0.27, 0.12, 0.022), room.WALNUT, (0, 0, -0.318), round_=0.006)
        for sx in (-1, 1):
            lathe([(0.014, 0), (0.014, 0.012), (0.009, 0.02), (0.012, 0.29), (0.009, 0.56), (0.014, 0.568), (0.014, 0.58), (0, 0.58)], room.WALNUT, (sx * 0.098, -0.055, -0.29), sides=16)
            lathe([(0.013, 0), (0.018, 0.012), (0.012, 0.03), (0.005, 0.04), (0.008, 0.052), (0, 0.062)], BRASS, (sx * 0.112, -0.03, 0.329), sides=18)
        bm = bmesh.new()
        for y in (-0.055, -0.03):
            points = [(-0.09, 0.329), (0.09, 0.329), *[(0.09 * math.cos(a), 0.329 + 0.07 * math.sin(a) ** 0.8) for a in [math.pi * k / 16 for k in range(1, 16)]]]
            bm.faces.new([bm.verts.new((x, y, z)) for x, z in points])
        a, b = list(bm.faces)
        for k in range(len(a.verts)):
            j = (k + 1) % len(a.verts)
            bm.faces.new((a.verts[k], a.verts[j], b.verts[j], b.verts[k]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        add(bm, room.WALNUT)
        lathe([(0.084, 0), (0.084, 0.004), (0, 0.004)], room.PAPER, (0, -0.05, 0.19), (90, 0, 0), 48)
        torus(0.086, 0.006, BRASS, (0, -0.054, 0.19), (90, 0, 0), 48)
        for k in range(12):
            a = math.radians(30 * k)
            long = 0.02 if k % 3 == 0 else 0.012
            box((0.004, 0.0015, long), room.DARK, (0.068 * math.sin(a), -0.0545, 0.19 + 0.068 * math.cos(a)), (0, 30 * k, 0), round_=0)
        for turn, long, wide in ((305, 0.04, 0.006), (60, 0.06, 0.004)):
            a = math.radians(turn)
            box((wide, 0.0015, long), room.DARK, (long / 2 * math.sin(a), -0.056, 0.19 + long / 2 * math.cos(a)), (0, turn, 0), round_=0)
        lathe([(0.006, 0), (0.005, 0.003), (0, 0.004)], BRASS, (0, -0.0545, 0.19), (90, 0, 0), 14)
        # The dark box with the pendulum.
        box((0.15, 0.003, 0.32), room.DARK, (0, -0.0505, -0.11), round_=0)
        rod((0.012, -0.056, 0.05), (-0.018, -0.056, -0.17), 0.0028, BRASS, 8)
        lathe([(0.038, 0), (0.034, 0.006), (0, 0.009)], BRASS, (-0.021, -0.052, -0.19), (90, 0, 0), 32)


def small_lights():
    """Small lights on a wire along the two shelves."""
    y = BACK - 0.252
    for z, start in ((0.925, 0.1), (1.305, 0.1)):
        points = [Vector((start + 1.3 * k / 10, y - 0.006, z - (0.045 if k % 2 else 0.004))) for k in range(11)]
        path = curve(points, 8)
        tube(path, 0.0014, room.DARK, 5)
        for k in range(20):
            p = path[int((k + 0.5) / 20 * (len(path) - 1))]
            rod(p, p + Vector((0, 0, -0.014)), 0.0036, room.DARK, 8)
            lathe([(0, -0.034), (0.0055, -0.031), (0.0085, -0.022), (0.006, -0.0125), (0, -0.012)], room.BULB, p, sides=10)
        for x in (0.3, 0.75, 1.2):
            lamp((x, y - 0.02, z - 0.04), 0.7, 0.05)


def flowers():
    """Flowers from the garden in a jug, on the window sill."""
    at = Vector((-1.17, BACK + 0.045, room.BACK_WINDOW[2]))
    lathe([(0, 0), (0.036, 0), (0.04, 0.004), (0.054, 0.04), (0.05, 0.075), (0.034, 0.11), (0.033, 0.125), (0.042, 0.142), (0.039, 0.143), (0.03, 0.125), (0, 0.12)], GLAZES[1], at, sides=36, smooth=60)
    tube(curve([(at.x + 0.034, at.y, at.z + 0.128), (at.x + 0.075, at.y, at.z + 0.12), (at.x + 0.08, at.y, at.z + 0.075), (at.x + 0.05, at.y, at.z + 0.05)], 6), 0.005, GLAZES[1], 10)
    top = at + Vector((0, 0, 0.13))
    for k in range(19):
        a = k * 2.4
        r = 0.02 + 0.115 * math.sqrt(k / 19)
        out = Vector((math.cos(a), 0.62 * math.sin(a) - 0.12, 0))
        end = top + out * r + Vector((0, 0, 0.2 - 0.62 * r + rand(-0.02, 0.02)))
        tube(curve([top + out * 0.012, (top + end) / 2 + out * 0.004, end], 5), 0.0016, room.FERN, 5, kind="leaf")
        material, middle, size = [(SUN_FLOWER, room.BARK, 0.042), (CREAM_FLOWER, GLAZES[3], 0.034), (ROSE, GLAZES[3], 0.032)][k % 3]
        flower(end, out * 0.9 + Vector((0, -0.55, 0.55)), size, material, middle, 11)
        way = (out + Vector((0, 0, 0.6))).normalized()
        long = rand(0.05, 0.075)
        start = top + (end - top) * 0.45
        room.blade([start + way * long * t for t in (0, 0.3, 0.6, 1.0)], room.heart(long * 0.7), room.SAGE)
    room.herbs_up(top, room.LAVENDER, 12, 0.23)


def golden_star():
    """A star that hangs in front of the window."""
    at = Vector((-1.04, BACK - 0.2, 1.27))
    big, small, thick = 0.105, 0.046, 0.026
    bm = bmesh.new()
    ring = [bm.verts.new(((big if k % 2 == 0 else small) * math.sin(math.pi * k / 5), 0, (big if k % 2 == 0 else small) * math.cos(math.pi * k / 5))) for k in range(10)]
    for y in (-thick, thick):
        middle = bm.verts.new((0, y, 0))
        for k in range(10):
            bm.faces.new((middle, ring[k], ring[(k + 1) % 10]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    add(bm, GOLD, at, (0, 0, 14), smooth=1)
    torus(0.008, 0.0016, GOLD, at + Vector((0, 0, big + 0.006)), (90, 0, 0), 16)
    tube([at + Vector((0, 0, big + 0.012)), (at.x, at.y, room.TOP)], 0.001, room.ROPE, 5)


# The surface of a patch: corner, two sides, the direction out of the surface, and its colour.
X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))
UP = 0.0012


def on_counter(x, y, wide, deep):
    return (Vector((x - wide / 2, max(y - deep / 2, BACK - 0.497), COUNTER + UP)), X * wide, Y * (min(y + deep / 2, BACK - 0.004) - max(y - deep / 2, BACK - 0.497)), OAK_COLOR)


THINGS = {
    "small_plant": (small_plant, [on_counter(-0.76, BACK - 0.16, 0.5, 0.34)]),
    "mug": (mug, [on_counter(-0.38, BACK - 0.35, 0.3, 0.3)]),
    "brass_lamp": (brass_lamp, [on_counter(-0.2, BACK - 0.25, 1.1, 0.5)]),
    "record_player": (record_player, [(Vector((LEFT + 0.02, 0.1, FLOOR + 0.002)), X * 1.1, Y * 1.1, FLOOR_COLOR)]),
    "teapot": (teapot, [on_counter(0.68, BACK - 0.36, 0.62, 0.3)]),
    "wall_picture": (wall_picture, [(Vector((RIGHT - UP, 0.78, 0.26)), Y * -0.96, Z * 0.7, PLASTER_COLOR)]),
    "wall_clock": (wall_clock, [(Vector((LEFT + 0.004, BACK - UP, 0.42)), X * 0.5, Z * 1.05, PLASTER_COLOR)]),
    "small_lights": (small_lights, [(Vector((0.0, BACK - UP, 0.62)), X * 1.46, Z * 0.98, PLASTER_COLOR)]),
    "flowers": (flowers, []),
    "golden_star": (golden_star, []),
}


def lamp(at, watt, size):
    data = bpy.data.lights.new("lamp", "POINT")
    data.energy, data.color, data.shadow_soft_size = watt, WARM, size
    thing = bpy.data.objects.new("lamp", data)
    thing.location = at
    bpy.context.scene.collection.objects.link(thing)
    LAMPS.append(thing)


LAMPS = []


def build():
    """The full room, and one object and some lamps for each thing."""
    room.build()
    light.lights()
    things = {}
    for name, (make, _) in THINGS.items():
        kit.RNG.seed(name)
        before, lamps = len(kit.PARTS), len(LAMPS)
        make()
        parts = kit.PARTS[before:]
        with bpy.context.temp_override(active_object=parts[0], object=parts[0], selected_editable_objects=parts, selected_objects=parts):
            bpy.ops.object.join()
        parts[0].name, parts[0]["kind"] = name, "thing"
        things[name] = [parts[0], *LAMPS[lamps:]]
    return things


def shorter(mesh, longest):
    """Cuts long sides, so that there are sufficient points for the light."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    for _ in range(5):
        long = [e for e in bm.edges if e.calc_length() > longest]
        if not long:
            break
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=True)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.to_mesh(mesh)
    bm.free()


def bake(thing, kind, parts, domain, samples):
    mesh = thing.data
    if "light" in mesh.color_attributes:
        mesh.color_attributes.remove(mesh.color_attributes["light"])
    mesh.color_attributes.new("light", "FLOAT_COLOR", domain)
    mesh.color_attributes.active_color = mesh.color_attributes["light"]
    for o in bpy.context.selected_objects:
        o.select_set(False)
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing
    bpy.context.scene.cycles.samples = samples
    bpy.ops.object.bake(type=kind, pass_filter=parts, target="VERTEX_COLORS")
    colors = mesh.color_attributes["light"].data
    values = np.empty(len(colors) * 4, np.float32)
    colors.foreach_get("color", values)
    return np.clip(np.nan_to_num(values.reshape(-1, 4)[:, :3]), 0, 100)


def thing_corners(mesh, colors, finishes):
    corner, point, face = finish.corners_of(mesh)
    normal = finish.get(mesh.corner_normals, None, "vector", 3)
    # Corners with the same point and the same direction get the same light. This makes less noise.
    key = np.concatenate([unwrap.loop_points(mesh)[:, None], np.round(normal * 20).astype(np.int32)], 1)
    _, same = np.unique(key, axis=0, return_inverse=True)
    same = same.ravel()
    total = np.stack([np.bincount(same, colors[:, k]) for k in range(3)], 1) / np.bincount(same)[:, None]
    material = finish.get(mesh.polygons, None, "material_index", 1, np.int32)[face]
    count = len(corner)
    return dict(
        xyz=finish.game_space(unwrap.points(mesh)[point]),
        normal=finish.game_space(normal[corner]),
        place=finish.with_power(total[same][corner] * finish.EXPOSURE),
        flat=np.zeros((count, 2), "<u2"),
        page=np.full(count, finish.NO_PAGE, np.uint8),
        material=finishes(mesh)[material],
    )


def patch_object(patch, name):
    start, u, v, _ = patch
    columns, rows = (max(round(s.length / CELL), 2) for s in (u, v))
    mesh = bpy.data.meshes.new(name)
    points = [start + u * (i / columns) + v * (k / rows) for k in range(rows + 1) for i in range(columns + 1)]
    faces = [(a, a + 1, a + columns + 2, a + columns + 1) for k in range(rows) for a in [k * (columns + 1) + i for i in range(columns)]]
    mesh.from_pydata(points, [], faces)
    material = bpy.data.materials.new("white")
    material.use_nodes = True
    material.node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value = 0
    mesh.materials.append(material)
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    return thing, columns, rows


def soft(values):
    """Removes noise: the mean of each point and its 8 neighbours."""
    for axis in (0, 1):
        wide = np.concatenate([np.take(values, [0], axis), values, np.take(values, [-1], axis)], axis)
        n = values.shape[axis]
        values = sum(w * np.take(wide, range(k, k + n), axis) for k, w in ((0, 0.25), (1, 0.5), (2, 0.25)))
    return values


def patch_corners(patch, columns, rows, without, with_):
    start, u, v, color = patch
    shape = (rows + 1, columns + 1, 3)
    before, after = soft(without.reshape(shape)), soft(with_.reshape(shape))
    gray = lambda x: x.mean(2)
    shadow = np.clip(1 - gray(after) / np.maximum(gray(before), 1e-3), 0, 1)
    added = np.clip(after - before, 0, None)
    # Noise is not a shadow. The sides end softly.
    shadow = np.clip((shadow - 0.03) / 0.97, 0, 1)
    added = np.clip(added - 0.03 * before, 0, None)
    side = lambda n: np.clip(np.minimum(np.arange(n), np.arange(n)[::-1]) / 5, 0, 1)
    edge = side(rows + 1)[:, None] * side(columns + 1)[None]
    edge = edge * edge * (3 - 2 * edge)
    shadow, added = shadow * edge, added * edge[:, :, None] * np.array(color)
    points = np.array([start + u * (i / columns) + v * (k / rows) for k in range(rows + 1) for i in range(columns + 1)], np.float32)
    order = np.array([q for k in range(rows) for a in [k * (columns + 1) + i for i in range(columns)] for q in (a, a + 1, a + columns + 2, a, a + columns + 2, a + columns + 1)])
    out = np.array(u.cross(v).normalized(), np.float32)
    count = len(order)
    return dict(
        xyz=finish.game_space(points[order]),
        normal=finish.game_space(np.repeat(out[None], count, 0)),
        place=finish.with_power(added.reshape(-1, 3)[order] * finish.EXPOSURE),
        flat=np.stack([np.round(shadow.ravel()[order] * ALPHA_STEPS), np.zeros(count)], 1).astype("<u2"),
        page=np.full(count, finish.NO_PAGE, np.uint8),
        material=np.zeros(count, np.uint8),
    )


def write(folder, names, samples):
    things = build()
    light.quality(samples)
    scene = bpy.context.scene
    scene.cycles.use_adaptive_sampling = scene.cycles.use_denoising = False
    show = lambda name, on: [setattr(o, "hide_render", not on) for o in things[name]]
    for name in things:
        show(name, False)
        shorter(things[name][0].data, LONGEST_LARGE if name in LARGE else LONGEST)
    for name in names or things:
        start = time.time()
        table, rows = [[0, 0, 0, 0]], {}

        def finishes(mesh):
            for material in mesh.materials:
                if material.name not in rows:
                    rows[material.name] = len(table)
                    gloss, metal, kind, strength = material["finish"]
                    table.append([gloss, metal, kind / 2, strength])
            return np.array([rows[m.name] for m in mesh.materials], np.uint8)

        patches = []
        for i, patch in enumerate(THINGS[name][1]):
            surface, columns, count = patch_object(patch, f"patch {i}")
            surface.visible_shadow = surface.visible_diffuse = False
            without = bake(surface, "DIFFUSE", {"DIRECT", "INDIRECT"}, "POINT", samples * 2)
            show(name, True)
            with_ = bake(surface, "DIFFUSE", {"DIRECT", "INDIRECT"}, "POINT", samples * 2)
            show(name, False)
            patches.append(patch_corners(patch, columns, count, without, with_))
            bpy.data.objects.remove(surface)
        show(name, True)
        thing = things[name][0]
        colors = bake(thing, "COMBINED", {"DIRECT", "INDIRECT", "DIFFUSE", "TRANSMISSION", "EMIT"}, "CORNER", samples) * BRIGHTER.get(name, 1.0)
        show(name, False)
        finish.write([thing_corners(thing.data, colors, finishes)], table, f"{folder}/{name}.mesh")
        if patches:
            finish.write(patches, [[0, 0, 0, 0]], f"{folder}/{name}.patch")
        print(f"{name}: {time.time() - start:.0f} s", flush=True)


VIEWS = {
    # From, to, angle of the picture.
    "all": ((0.1, -1.0, 0.6), (-0.4, 2.3, 0.35), 58),
    "counter": ((-0.4, 0.75, 0.35), (-0.4, 2.3, 0.02), 42),
    "right": ((0.2, 0.9, 0.35), (0.7, 2.3, 0.3), 55),
    "left": ((-0.4, 0.0, 0.3), (-2.4, 0.75, -0.15), 45),
    "chair": ((0.6, 0.0, 0.5), (2.6, 0.25, 0.4), 50),
    "clock": ((-1.6, 0.8, 0.8), (-2.2, 2.3, 0.85), 50),
    "window": ((-1.0, 1.0, 0.7), (-1.05, 2.4, 0.7), 60),
}


def look(folder, names, width=800, samples=32):
    build()
    light.quality(int(samples))
    scene = bpy.context.scene
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = int(width), int(width) * 9 // 16
    for name in names.split(","):
        at, to, angle = VIEWS[name]
        camera.location = at
        camera.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        camera.data.sensor_fit, camera.data.angle, camera.data.clip_start = "VERTICAL", math.radians(angle), 0.01
        scene.render.filepath = f"{folder}/things-{name}.png"
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    # `light.empty` would load `room` again, so that its paints are not the paints of this file.
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    if sys.argv[1] == "look":
        look(*sys.argv[2:])
    else:
        folder = sys.argv[1]
        os.makedirs(folder, exist_ok=True)
        write(folder, sys.argv[3].split(",") if len(sys.argv) > 3 else None, int(sys.argv[2]) if len(sys.argv) > 2 else 256)
