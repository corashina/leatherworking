"""Calculates the light: python bake.py <room.blend> <out folder> <samples> <part>...

Parts: `color`, `light`, `fire`, `leaves`, `garden`, `around`. Each part writes its own files, so that you can do only one again.
"""

import math
import os
import sys
import time

import bpy
import numpy as np

import light
import room
import unwrap

LIGHT_SIZE = unwrap.SIZE // 2
# The garden picture: degrees from the back wall (left is negative), and degrees up.
GARDEN = (-128.0, 52.0, -28.0, 38.0)
GARDEN_AT = (-0.35, 0.2, 0.4)


def split(solid):
    """One object for each page."""
    page = np.empty(len(solid.data.polygons), np.int32)
    solid.data.attributes["page"].data.foreach_get("value", page)
    things = [solid]
    for p in range(1, unwrap.PAGES):
        solid.data.attributes["page"].data.foreach_get("value", page := np.empty(len(solid.data.polygons), np.int32))
        things.append(unwrap.without(solid, page == p, f"page {p}"))
    return things


def select(thing):
    for o in bpy.context.selected_objects:
        o.select_set(False)
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing


def bake(thing, size, samples, parts, kind="DIFFUSE"):
    image = bpy.data.images.new("bake", size, size, alpha=False, float_buffer=True, is_data=True)
    nodes = []
    for material in thing.data.materials:
        tree = material.node_tree
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        tree.nodes.active = node
        nodes.append((tree, node))
    select(thing)
    bpy.context.scene.cycles.samples = samples
    bpy.ops.object.bake(type=kind, pass_filter=parts, margin=6, margin_type="EXTEND", target="IMAGE_TEXTURES")
    pixels = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(pixels)
    for tree, node in nodes:
        tree.nodes.remove(node)
    bpy.data.images.remove(image)
    return pixels.reshape(size, size, 4)[:, :, :3]


def camera(at, turn, span, name, wide, samples, out):
    """`span`: degrees left, right, down and up."""
    scene = bpy.context.scene
    data = bpy.data.cameras.new(name)
    thing = bpy.data.objects.new(name, data)
    scene.collection.objects.link(thing)
    thing.location, thing.rotation_euler = at, (math.pi / 2, 0, math.radians(turn))
    data.type, data.clip_start = "PANO", 0.01
    data.panorama_type = "EQUIRECTANGULAR"
    data.longitude_min, data.longitude_max = math.radians(span[0]), math.radians(span[1])
    data.latitude_min, data.latitude_max = math.radians(span[2]), math.radians(span[3])
    scene.camera = thing
    scene.cycles.samples = samples
    scene.render.resolution_x, scene.render.resolution_y = wide, round(wide * (span[3] - span[2]) / (span[1] - span[0]))
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.exposure = 0
    scene.render.filepath = f"{out}/{name}.exr"
    bpy.ops.render.render(write_still=True)


def main():
    path, out, samples, parts = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:]
    os.makedirs(out, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=path)
    light.quality(samples)
    scene = bpy.context.scene
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    solid, leaves = bpy.data.objects["solid"], bpy.data.objects["leaves"]
    start = time.time()

    def done(what):
        print(f"{what}: {time.time() - start:.0f} s", flush=True)

    if {"color", "light", "fire"} & set(parts):
        for p, thing in enumerate(split(solid)):
            if "color" in parts:
                color = bake(thing, unwrap.SIZE, 6, {"COLOR"})
                np.save(f"{out}/color{p}.npy", np.round(np.clip(color, 0, 1) ** (1 / 2.2) * 65535).astype(np.uint16))
                done(f"color {p}")
            if "fire" in parts:
                # The fire has its own light. All other parts are black here.
                np.savez_compressed(f"{out}/fire{p}.npz", bake(thing, unwrap.SIZE, 1, set(), "EMIT").astype(np.float16))
                done(f"fire {p}")
            if "light" in parts:
                np.save(f"{out}/light{p}.npy", bake(thing, LIGHT_SIZE, samples, {"DIRECT", "INDIRECT"}).astype(np.float16))
                done(f"light {p}")
    if "leaves" in parts:
        mesh = leaves.data
        mesh.color_attributes.new("light", "FLOAT_COLOR", "POINT")
        mesh.color_attributes.active_color = mesh.color_attributes["light"]
        select(leaves)
        scene.cycles.samples = samples
        bpy.ops.object.bake(type="COMBINED", pass_filter={"DIRECT", "INDIRECT", "DIFFUSE", "TRANSMISSION", "EMIT"}, target="VERTEX_COLORS")
        values = np.empty(len(mesh.vertices) * 4, np.float32)
        mesh.color_attributes["light"].data.foreach_get("color", values)
        np.save(f"{out}/leaves.npy", values.reshape(-1, 4)[:, :3])
        done("leaves")
    scene.cycles.use_denoising = True
    if "around" in parts:
        bpy.data.objects["bench"].hide_render = True
        camera((0, 0, 0.12), 0, (-180, 180, -90, 90), "around", 1024, 64, out)
        done("around")
    if "garden" in parts:
        for o in scene.objects:
            o.hide_render = o.type == "MESH" and o.get("kind") != "outside"
        camera(GARDEN_AT, 0, GARDEN, "garden", 4096, min(samples, 24), out)
        done("garden")


if __name__ == "__main__":
    main()
