"""Makes the mesh for the game: removes faces that no camera sees, and gives each face its place in the pictures."""

import math
import multiprocessing
import os
import time

import bpy
import numpy as np
from mathutils import Vector

import room

SIZE = 4096  # One picture. The game reads a stack of them.
PAGES = 2
PAD = 4
CORES = os.cpu_count() or 1
# The camera of the player is in this box: right, back, up.
SEES = ((-1.7, -1.75, 0.03), (1.7, 1.15, 1.25))
EYE = np.array([0.0, -0.1, 0.3])


def join(kinds, name):
    """Makes one object from all parts of these kinds."""
    things = [o for o in bpy.context.scene.objects if o.type == "MESH" and o.get("kind") in kinds]
    with bpy.context.temp_override(active_object=things[0], object=things[0], selected_editable_objects=things, selected_objects=things):
        bpy.ops.object.join()
    things[0].name = name
    things[0]["kind"] = kinds[0]
    return things[0]


def triangles(mesh):
    mesh.calc_loop_triangles()
    count = len(mesh.loop_triangles)
    corners, faces = np.empty(count * 3, np.int32), np.empty(count, np.int32)
    mesh.loop_triangles.foreach_get("loops", corners)
    mesh.loop_triangles.foreach_get("polygon_index", faces)
    return corners.reshape(-1, 3), faces


def points(mesh):
    values = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", values)
    return values.reshape(-1, 3)


def loop_points(mesh):
    values = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", values)
    return values


def visible(mesh, blockers):
    """True for each face that one of the cameras sees."""
    from embreex import rtcore_scene
    from embreex.mesh_construction import TriangleMesh

    parts = []
    for other in blockers:
        corners, _ = triangles(other)
        parts.append(points(other)[loop_points(other)[corners]])
    scene = rtcore_scene.EmbreeScene()
    keep = TriangleMesh(scene, np.concatenate(parts).astype(np.float32))
    low, high = np.array(SEES[0]), np.array(SEES[1])
    grid = np.stack(np.meshgrid(*[np.linspace(0, 1, n) for n in (5, 5, 4)], indexing="ij"), -1).reshape(-1, 3)
    cameras = low + (high - low) * grid

    corners, faces = triangles(mesh)
    tri = points(mesh)[loop_points(mesh)[corners]]
    normal = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    area = np.linalg.norm(normal, axis=1) / 2
    normal /= np.maximum(area[:, None] * 2, 1e-12)
    # Large triangles get more test points.
    tests = np.clip((area / 0.004).astype(int), 1, 24)

    def look(share, results):
        rng = np.random.default_rng(3 + share)
        seen = np.zeros(len(tri), bool)
        mine = np.arange(len(tri)) % CORES == share
        for round_ in range(24):
            some = np.nonzero((tests > round_) & ~seen & mine)[0]
            if len(some) == 0:
                break
            a, b = rng.random(len(some)), rng.random(len(some))
            over = a + b > 1
            a[over], b[over] = 1 - a[over], 1 - b[over]
            if round_ == 0:
                a[:] = b[:] = 1 / 3
            t = tri[some]
            at = t[:, 0] + (t[:, 1] - t[:, 0]) * a[:, None] + (t[:, 2] - t[:, 0]) * b[:, None] + normal[some] * 4e-4
            for camera in cameras:
                way = camera - at
                todo = ~seen[some] & ((way * normal[some]).sum(1) > 0)
                if todo.any():
                    hit = scene.run(at[todo].astype(np.float32), way[todo].astype(np.float32), query="DISTANCE")
                    seen[some[todo][hit > 0.999]] = True
        results.put(np.nonzero(seen)[0])

    # Each process looks at a part of the triangles.
    fork = multiprocessing.get_context("fork")
    results = fork.Queue()
    workers = [fork.Process(target=look, args=(k, results)) for k in range(CORES)]
    for worker in workers:
        worker.start()
    found = np.concatenate([results.get() for _ in workers])
    for worker in workers:
        worker.join()
    del keep
    seen = np.zeros(len(mesh.polygons), bool)
    seen[faces[found]] = True
    return seen


def without(thing, faces, name):
    """Moves these faces to a new object. They stay in the room, because they stop light."""
    import bmesh

    other = thing.copy()
    other.data = thing.data.copy()
    other.name = name
    other["kind"] = "hidden"
    bpy.context.scene.collection.objects.link(other)
    for target, remove in ((thing, faces), (other, ~faces)):
        bm = bmesh.new()
        bm.from_mesh(target.data)
        bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.faces[i] for i in np.nonzero(remove)[0]], context="FACES")
        bm.to_mesh(target.data)
        bm.free()
    return other


def islands(mesh):
    """The number of the island for each face. Faces are together when they share points and places."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components

    uv = np.empty(len(mesh.loops) * 2, np.float32)
    mesh.uv_layers.active.data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    start, total = np.empty(len(mesh.polygons), np.int32), np.empty(len(mesh.polygons), np.int32)
    mesh.polygons.foreach_get("loop_start", start)
    mesh.polygons.foreach_get("loop_total", total)
    face = np.repeat(np.arange(len(start)), total)
    key = np.concatenate([loop_points(mesh)[:, None], np.round(uv * 1e5).astype(np.int64)], 1)
    _, corner = np.unique(key, axis=0, return_inverse=True)
    corner = corner.ravel()
    n = len(start)
    graph = coo_matrix((np.ones(len(face), bool), (face, corner + n)), shape=(n + corner.max() + 1,) * 2)
    _, label = connected_components(graph, directed=False)
    _, label = np.unique(label[:n], return_inverse=True)
    return uv, face, label.ravel()


def unwrap(thing):
    """Writes the attributes `page` (of each face) and the place in the picture."""
    mesh = thing.data
    start = time.time()
    bpy.context.view_layer.objects.active = thing
    for o in bpy.context.selected_objects:
        o.select_set(False)
    thing.select_set(True)
    mesh.uv_layers.new(name="place")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.0, scale_to_bounds=False, area_weight=0.5)
    bpy.ops.object.mode_set(mode="OBJECT")
    print(f"places: {time.time() - start:.0f} s")

    uv, face, label = islands(mesh)
    count = label.max() + 1
    of = label[face]
    xyz = points(mesh)[loop_points(mesh)]
    corners, faces = triangles(mesh)
    t3, t2 = xyz[corners], uv[corners]
    real = np.linalg.norm(np.cross(t3[:, 1] - t3[:, 0], t3[:, 2] - t3[:, 0]), axis=1) / 2
    a, b = t2[:, 1] - t2[:, 0], t2[:, 2] - t2[:, 0]
    flat = np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]) / 2
    real_sum = np.bincount(label[faces], real, count)
    flat_sum = np.bincount(label[faces], flat, count)
    metres = np.sqrt(real_sum / np.maximum(flat_sum, 1e-14))
    middle = np.stack([np.bincount(of, xyz[:, k], count) for k in range(3)], 1) / np.bincount(of, minlength=count)[:, None]
    # A large face is nearer than its middle, so use its nearest corner too.
    gap = np.linalg.norm(xyz - EYE, axis=1)
    near = np.full(count, 1e9)
    np.minimum.at(near, of, gap)
    far = np.linalg.norm(middle - EYE, axis=1)
    weight = 1 / np.clip(0.6 * near + 0.4 * far, 1.1, None)
    weight *= np.where(middle[:, 1] < -0.6, 0.62, 1.0)  # Behind the player.
    weight *= np.where(middle[:, 2] < -0.5, 0.75, 1.0) * np.where(middle[:, 2] > 1.7, 0.6, 1.0)
    dense = np.empty(len(mesh.polygons), np.float32)
    mesh.attributes["dense"].data.foreach_get("value", dense)
    share = np.zeros(count)
    np.maximum.at(share, label, dense)
    weight *= share

    # Turn each island so that its box is small.
    order = np.argsort(of, kind="stable")
    cuts = np.searchsorted(of[order], np.arange(count + 1))
    flat_place = np.empty_like(uv)
    box = np.empty((count, 2))
    loops_next = np.arange(len(uv)) + 1
    starts = np.empty(len(mesh.polygons), np.int32)
    mesh.polygons.foreach_get("loop_start", starts)
    totals = np.empty(len(mesh.polygons), np.int32)
    mesh.polygons.foreach_get("loop_total", totals)
    loops_next[starts + totals - 1] = starts
    for i in range(count):
        loops = order[cuts[i] : cuts[i + 1]]
        p = uv[loops] * metres[i]
        edge = (uv[loops_next[loops]] - uv[loops]) * metres[i]
        long = np.argsort(-np.linalg.norm(edge, axis=1))[:5]
        best = None
        for e in [np.array([1.0, 0.0]), *edge[long]]:
            size = np.hypot(*e)
            if size < 1e-9:
                continue
            c, s = e / size
            q = p @ np.array([[c, -s], [s, c]])
            low, wide = q.min(0), np.ptp(q, axis=0)
            if best is None or wide[0] * wide[1] < best[0] - 1e-12:
                best = (wide[0] * wide[1], q - low, wide)
        _, q, wide = best
        if wide[1] > wide[0]:
            q, wide = np.stack([wide[1] - q[:, 1], q[:, 0]], 1), wide[::-1]
        flat_place[loops], box[i] = q, wide
    print(f"{count} islands, {real.sum():.0f} m2, {time.time() - start:.0f} s")

    def pack(scale):
        size = np.ceil(box * (weight * scale)[:, None] / 2).astype(int) * 2 + 2 + PAD
        size = np.minimum(size, SIZE)
        page = np.zeros(count, int)
        at = np.zeros((count, 2), int)
        # Free boxes: page, x, y, width, height. An island goes in the smallest one that is sufficient.
        free = np.array([[p, 0, 0, SIZE, SIZE] for p in range(PAGES)])
        for i in np.argsort(-size[:, 1] * 4 - size[:, 0], kind="stable"):
            w, h = size[i]
            fits = (free[:, 3] >= w) & (free[:, 4] >= h)
            if not fits.any():
                return None
            k = np.argmin(np.where(fits, np.minimum((free[:, 4] - h) * 8, free[:, 3] - w) + free[:, 3] * free[:, 4] * 1e-6, 1e18))
            p, x, y, wide, high = free[k]
            page[i], at[i] = p, (x, y)
            right = [p, x + w, y, wide - w, h]
            below = [p, x, y + h, wide, high - h]
            rest = [r for r in (right, below) if r[3] >= 8 and r[4] >= 8]
            free = np.concatenate([np.delete(free, k, 0), np.array(rest).reshape(-1, 5)]).astype(int)
        return page, at, size

    low, high = 50.0, 6000.0
    for _ in range(11):
        middle_scale = (low + high) / 2
        if pack(middle_scale) is None:
            high = middle_scale
        else:
            low = middle_scale
    page, at, size = pack(low)
    print(f"pixels for each metre at 2 m: {low / 2:.0f}, {time.time() - start:.0f} s")
    inside = np.minimum(flat_place * (weight * low)[of][:, None], (size - PAD - 1)[of]) 
    place = (at[of] + PAD / 2 + 1 + inside) / SIZE
    mesh.uv_layers.active.data.foreach_set("uv", place.astype(np.float32).ravel())
    mesh.attributes.new("page", "INT", "FACE").data.foreach_set("value", page[label].astype(np.int32))
    mesh.attributes.new("island", "INT", "FACE").data.foreach_set("value", label.astype(np.int32))


def prepare():
    start = time.time()
    solid, leaves = join(["room"], "solid"), join(["leaf"], "leaves")
    cover, bench = join(["cover"], "cover"), join(["bench"], "bench")
    seen = visible(solid.data, [solid.data, leaves.data, cover.data])
    print(f"{seen.sum()} of {len(seen)} faces, {time.time() - start:.0f} s")
    without(solid, ~seen, "hidden")
    unwrap(solid)
    corners, _ = triangles(solid.data)
    print(f"{len(corners)} triangles, leaves {len(triangles(leaves.data)[0])}")
    return solid, leaves


if __name__ == "__main__":
    import sys

    import light

    light.empty()
    room.build()
    light.lights()
    prepare()
    bpy.ops.wm.save_as_mainfile(filepath=sys.argv[1])
