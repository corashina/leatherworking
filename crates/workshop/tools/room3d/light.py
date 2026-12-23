"""The light of the room: a low sun, the sky, the lamps and the fire."""

import bpy
from mathutils import Vector

import room


def empty():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    import importlib

    import kit

    # The paints are gone with the old file.
    kit.PARTS.clear()
    kit.PAINTS.clear()
    importlib.reload(kit)
    importlib.reload(room)


def lights():
    scene = bpy.context.scene
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.color, sun.angle = 26.0, (1.0, 0.68, 0.38), 0.012
    thing = bpy.data.objects.new("sun", sun)
    thing.rotation_euler = room.SUN.to_track_quat("Z", "Y").to_euler()
    scene.collection.objects.link(thing)
    thing["kind"] = "light"

    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    tree = world.node_tree
    back = tree.nodes["Background"]
    # Warm near the sun and near the ground, soft blue above.
    place = tree.nodes.new("ShaderNodeTexCoord").outputs["Generated"]
    split = tree.nodes.new("ShaderNodeSeparateXYZ")
    tree.links.new(place, split.inputs[0])
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    ends = ramp.color_ramp.elements
    ends[0].position, ends[0].color = 0.0, (1.0, 0.66, 0.34, 1)
    ends[1].position, ends[1].color = 0.7, (0.42, 0.56, 0.75, 1)
    tree.links.new(split.outputs[2], ramp.inputs[0])
    near = tree.nodes.new("ShaderNodeVectorMath")
    near.operation = "DOT_PRODUCT"
    tree.links.new(place, near.inputs[0])
    near.inputs[1].default_value = room.SUN
    glow = tree.nodes.new("ShaderNodeMapRange")
    tree.links.new(near.outputs["Value"], glow.inputs[0])
    for i, value in enumerate((0.55, 1.0, 2.2, 9.0)):
        glow.inputs[i + 1].default_value = value
    tree.links.new(ramp.outputs[0], back.inputs[0])
    tree.links.new(glow.outputs[0], back.inputs[1])

    # The bulbs are small, so a lamp beside each one gives less noise.
    def lamp(at, watt, color, size):
        data = bpy.data.lights.new("lamp", "POINT")
        data.energy, data.color, data.shadow_soft_size = watt, color, size
        thing = bpy.data.objects.new("lamp", data)
        thing.location = at
        thing["kind"] = "light"
        scene.collection.objects.link(thing)

    warm, fire = (1.0, 0.6, 0.28), (1.0, 0.36, 0.09)
    lamp((-0.95, 1.55, 1.1), 14, warm, 0.03)
    lamp((0.75, 1.55, 1.1), 14, warm, 0.03)
    lamp((2.35, 0.95, room.FLOOR + 1.42), 16, warm, 0.04)
    lamp((1.93, 1.16, room.FLOOR + 0.42), 9, fire, 0.09)
    for at in [(-1.47, 2.08, 0.09), (1.62, 1.92, 0.84), (1.74, 1.94, 0.78), (-0.6, room.FRONT + 0.22, 0.24)]:
        lamp(at, 0.8, warm, 0.012)
    for x in (-2.0, -1.2, -0.4, 0.4, 1.2):
        lamp((x, 1.8, 1.6), 1.6, warm, 0.05)
    for y in (1.3, 0.5, -0.4, -1.3):
        lamp((room.LEFT + 0.12, y, 1.6), 1.6, warm, 0.05)
    for x in (-1.8, -0.6, 0.6, 1.8):
        lamp((x, room.FRONT + 0.34, 1.58), 1.8, warm, 0.05)
    # The lamp on the bench of the game.
    lamp((0.3, -0.142, 0.33), 6, warm, 0.03)


def quality(samples):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    cycles = scene.cycles
    cycles.device, cycles.samples, cycles.use_denoising = "CPU", samples, True
    cycles.max_bounces, cycles.diffuse_bounces, cycles.glossy_bounces = 8, 6, 2
    cycles.transmission_bounces, cycles.transparent_max_bounces = 4, 4
    cycles.sample_clamp_indirect = 6.0
    cycles.use_adaptive_sampling, cycles.adaptive_threshold = True, 0.03
    scene.render.use_persistent_data = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.35
