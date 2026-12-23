"""Takes test pictures: python look.py <folder> <names> [width] [samples]"""

import math
import sys
import time

import bpy
from mathutils import Vector

import light
import room

VIEWS = {
    # From, to, angle of the picture.
    "result": ((0.12, -0.42, 0.18), (0, 0.4, 0.06), 45),
    "back": ((0.3, -1.5, 0.62), (-0.1, 2.3, 0.32), 55),
    "left": ((1.4, -0.9, 0.55), (-2.4, 0.9, 0.25), 60),
    "right": ((-1.3, -1.0, 0.5), (2.2, 1.6, 0.05), 60),
    "front": ((0.3, 1.5, 0.6), (0.2, -3.0, 0.2), 65),
    "chair": ((0.6, -0.9, 0.5), (2.3, -0.1, -0.1), 60),
    "cat": ((0.9, -0.3, 0.25), (1.95, 0.2, -0.3), 34),
    "mantel": ((1.2, 0.3, 0.8), (2.0, 2.0, 0.95), 50),
    "window": ((-0.7, 0.4, 0.4), (-1.1, 2.4, 0.6), 60),
    "shelf": ((0.75, 0.75, 0.6), (0.75, 2.3, 0.6), 60),
}


def main():
    folder, names = sys.argv[1], sys.argv[2].split(",")
    width = int(sys.argv[3]) if len(sys.argv) > 3 else 960
    samples = int(sys.argv[4]) if len(sys.argv) > 4 else 48
    start = time.time()
    light.empty()
    room.build()
    light.lights()
    scene = bpy.context.scene
    faces = sum(len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH" and o["kind"] not in ("outside", "bench"))
    print(f"{len(bpy.data.objects)} parts, {faces} faces, {time.time() - start:.0f} s")
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    light.quality(samples)
    scene.render.resolution_x, scene.render.resolution_y = width, width * 9 // 16
    for name in names:
        at, to, angle = VIEWS[name]
        camera.location = at
        camera.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
        camera.data.sensor_fit, camera.data.angle, camera.data.clip_start = "VERTICAL", math.radians(angle), 0.01
        scene.render.filepath = f"{folder}/{name}.png"
        start = time.time()
        bpy.ops.render.render(write_still=True)
        print(f"{name}: {time.time() - start:.0f} s")


main()
