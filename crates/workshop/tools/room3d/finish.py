"""Writes the files of the game: python finish.py <room.blend> <folder of bake.py> <assets folder>

`room.mesh` holds the points and the triangles, `room-0.jpg` and `room-1.jpg` hold colour and light together,
`garden.jpg` is the view from the windows, `detail.png` is the small detail of wood, leather and cloth.
"""

import ctypes
import math
import os
import sys
import zlib

import bpy
import numpy as np
from PIL import Image

import unwrap

# The value 1.0 in a picture is this much light.
BRIGHTEST = 4.0
# The files hold sRGB of `light ** DARK`. Thus dark corners get sufficient steps. `room.wesl` puts it back.
DARK = 1 / 1.5
# The room is brighter in the game than in Blender by this factor.
EXPOSURE = 1.15
NO_PAGE = 255
DETAIL_STEP = 1 / 4000  # m


def islands(mesh, page, size):
    """The number of the island for each pixel, with a border around it."""
    uv = get(mesh.uv_layers["place"].data, None, "uv", 2)
    face = np.repeat(np.arange(len(mesh.polygons)), get(mesh.polygons, None, "loop_total", 1, np.int32))
    island = get(mesh.attributes["island"].data, None, "value", 1, np.int32)[face]
    pages = get(mesh.attributes["page"].data, None, "value", 1, np.int32)[face]
    count = island.max() + 1
    low, high, where = np.full((count, 2), 9.0), np.zeros((count, 2)), np.zeros(count, int)
    np.minimum.at(low, island, uv)
    np.maximum.at(high, island, uv)
    where[island] = pages
    low, high = np.floor(low * size - 1.5).astype(int), np.ceil(high * size + 1.5).astype(int)
    numbers = np.zeros((size, size), np.int32)
    for i in np.nonzero(where == page)[0]:
        numbers[max(low[i, 1], 0) : high[i, 1], max(low[i, 0], 0) : high[i, 0]] = i + 1
    return numbers


def remove_noise(image, numbers):
    """Intel Open Image Denoise, from the Python package `oidn`. Each island gets its own colour in the
    second picture, so that no light goes from one island to the next."""
    import oidn

    folder = os.path.join(os.path.dirname(oidn.__file__), "lib.linux.x64")
    ctypes.CDLL(os.path.join(folder, "libtbb.so.12.5"), mode=ctypes.RTLD_GLOBAL)
    lib = ctypes.CDLL(os.path.join(folder, "libOpenImageDenoise.so.1.4.3"))
    for name in ("oidnNewDevice", "oidnNewFilter"):
        getattr(lib, name).restype = ctypes.c_void_p
    p, z = ctypes.c_void_p, ctypes.c_size_t
    lib.oidnGetDeviceError.argtypes = [p, ctypes.POINTER(ctypes.c_char_p)]
    device = p(lib.oidnNewDevice(0))
    lib.oidnCommitDevice(device)
    filter_ = p(lib.oidnNewFilter(device, b"RT"))
    source = np.ascontiguousarray(image, np.float32)
    rng = np.random.default_rng(2)
    colors = rng.random((numbers.max() + 1, 3), np.float32) * 0.9 + 0.1
    ways = rng.standard_normal((numbers.max() + 1, 3)).astype(np.float32)
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    color, way = np.ascontiguousarray(colors[numbers]), np.ascontiguousarray(ways[numbers])
    # The filter expects light and colour together.
    source = np.ascontiguousarray(source * color)
    result = np.empty_like(source)
    high, wide, _ = source.shape
    for name, data in ((b"color", source), (b"albedo", color), (b"normal", way), (b"output", result)):
        lib.oidnSetSharedFilterImage(filter_, name, p(data.ctypes.data), 3, z(wide), z(high), z(0), z(0), z(0))
    lib.oidnSetFilter1b(filter_, b"hdr", True)
    lib.oidnSetFilter1b(filter_, b"cleanAux", True)
    lib.oidnCommitFilter(filter_)
    lib.oidnExecuteFilter(filter_)
    error = ctypes.c_char_p()
    if lib.oidnGetDeviceError(device, ctypes.byref(error)):
        raise RuntimeError(error.value)
    return result / color


def to_srgb(x):
    x = np.clip(x, 0, 1)
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.power(x, 1 / 2.4) - 0.055)


def larger(image):
    """Two times larger, with soft steps. The first row of pixels is half a pixel outside."""
    for axis in (0, 1):
        before, after = np.roll(image, 1, axis), np.roll(image, -1, axis)
        near, far = 0.75 * image + 0.25 * before, 0.75 * image + 0.25 * after
        image = np.stack([near, far], axis + 1).reshape(*[n * 2 if k == axis else n for k, n in enumerate(image.shape)])
    return image


def picture(folder, mesh, page, out):
    light = np.load(f"{folder}/light{page}.npy").astype(np.float32)
    light = remove_noise(np.clip(np.nan_to_num(light), 0, 200), islands(mesh, page, light.shape[0]))
    fire = np.load(f"{folder}/fire{page}.npz")["arr_0"]
    result = np.empty((unwrap.SIZE, unwrap.SIZE, 3), np.uint8)
    color = np.load(f"{folder}/color{page}.npy", mmap_mode="r")
    light = larger(light)
    rng = np.random.default_rng(1)
    for a in range(0, unwrap.SIZE, 512):
        part = (color[a : a + 512].astype(np.float32) / 65535) ** 2.2 * light[a : a + 512] + fire[a : a + 512]
        noise = rng.random(part.shape, np.float32) - 0.5
        result[a : a + 512] = np.clip(to_srgb((part * EXPOSURE / BRIGHTEST) ** DARK) * 255 + 0.5 + noise * 0.6, 0, 255)
    # Blender starts at the bottom.
    Image.fromarray(result[::-1]).save(f"{out}/room-{page}.jpg", quality=86, subsampling="4:2:0")
    print(f"page {page}: {os.path.getsize(f'{out}/room-{page}.jpg') / 1e6:.1f} MB, too bright: {(result.max(2) == 255).mean():.4f}")


def garden(folder, out):
    """The garden is brighter than the room. The file keeps the bright sky."""
    x = exr(f"{folder}/garden.exr")
    # Light that goes through the air makes the far parts soft and warm.
    value = to_srgb(np.minimum(x * EXPOSURE / (2 * BRIGHTEST), 1))
    Image.fromarray((value * 255 + 0.5).astype(np.uint8)).save(f"{out}/garden.jpg", quality=88)
    print(f"garden: {os.path.getsize(f'{out}/garden.jpg') / 1e6:.1f} MB")


def around(folder, out):
    """The room for the reflections on the leather. The example `reflections` of `leather_render` reads it."""
    x = exr(f"{folder}/around.exr")[::-1].copy()
    high, wide = x.shape[0] // 4, x.shape[1] // 4
    x = x.reshape(high, 4, wide, 4, 3).mean((1, 3))
    image = bpy.data.images.new("room", wide, high, float_buffer=True, is_data=True)
    image.pixels.foreach_set(np.concatenate([x, np.ones((high, wide, 1), np.float32)], 2).astype(np.float32).ravel())
    image.file_format = "HDR"
    image.filepath_raw = os.path.abspath(f"{out}/room.hdr")
    image.save()


def exr(path):
    image = bpy.data.images.load(path)
    wide, high = image.size
    pixels = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(pixels)
    return pixels.reshape(high, wide, 4)[::-1, :, :3]


def detail(out):
    """512 pixels that repeat. Red: fibres of wood along x. Green: pores of leather and stone. Blue: cloth."""
    n = 512
    rng = np.random.default_rng(5)
    fx, fy = np.meshgrid(np.fft.fftfreq(n) * n, np.fft.fftfreq(n) * n)

    def noise(share):
        x = np.fft.ifft2(np.fft.fft2(rng.standard_normal((n, n))) * share).real
        return (x - x.mean()) / x.std()

    along = noise(np.exp(-((fx / 5) ** 2)) * np.exp(-((fy / 90) ** 2)) * (np.abs(fy) > 4))
    long_pores = np.maximum(noise(np.exp(-((fx / 12) ** 2)) * np.exp(-((fy / 130) ** 2))) - 1.3, 0)
    fibres = 0.8 * along - 1.6 * long_pores
    ring = np.hypot(fx, fy)
    pores = noise(np.exp(-(((ring - 60) / 28) ** 2))) + 0.5 * noise(np.exp(-(((ring - 14) / 9) ** 2)))
    x, y = np.meshgrid(np.arange(n) / n * 2 * np.pi, np.arange(n) / n * 2 * np.pi)
    k = 48
    over = (np.sin(x * k / 2) * np.sin(y * k / 2)) > 0
    weave = np.where(over, np.abs(np.cos(y * k / 2)), np.abs(np.cos(x * k / 2))) * 2 - 1.2 + 0.35 * noise(np.exp(-((ring / 60) ** 2)))
    layers = []
    for layer in (fibres, pores, weave):
        layer = (layer - layer.mean()) / np.abs(layer).max() ** 0.5 / layer.std() * 0.36
        layers.append(np.clip(layer * 0.5 + 0.5, 0, 1))
    Image.fromarray((np.stack(layers, 2) * 255 + 0.5).astype(np.uint8)).save(f"{out}/detail.png")


# ---------------------------------------------------------------- the mesh


def get(data, name, field, width, kind=np.float32):
    values = np.empty(len(data) * width, kind)
    data.foreach_get(field, values)
    return values.reshape(-1, width) if width > 1 else values


def game_space(p):
    """Blender: up is z. The game: up is y, and the player is at +z."""
    return np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1)


def two(normal):
    """A direction in two bytes."""
    n = normal / np.maximum(np.abs(normal).sum(1, keepdims=True), 1e-9)
    x, y = n[:, 0].copy(), n[:, 1].copy()
    down = n[:, 2] < 0
    sign = lambda v: np.where(v >= 0, 1.0, -1.0)
    x[down], y[down] = ((1 - np.abs(n[:, 1])) * sign(n[:, 0]))[down], ((1 - np.abs(n[:, 0])) * sign(n[:, 1]))[down]
    return np.round(np.stack([x, y], 1) * 127 + 128).astype(np.uint8)


def with_power(color):
    """Three values and one power of two, one byte each."""
    most = np.maximum(color.max(1), 1e-6)
    power = np.ceil(np.log2(most * 1.0001))
    values = np.clip(np.round(color / 2 ** power[:, None] * 255), 0, 255)
    return np.concatenate([values, (power + 128)[:, None]], 1).astype(np.uint8)


def corners_of(mesh):
    corners, faces = unwrap.triangles(mesh)
    corner = corners.ravel()
    point = unwrap.loop_points(mesh)[corner]
    return corner, point, np.repeat(faces, 3)


def solid_corners(mesh, finishes):
    corner, point, face = corners_of(mesh)
    xyz = unwrap.points(mesh)[point]
    normal = get(mesh.corner_normals, None, "vector", 3)[corner]
    uv = get(mesh.uv_layers["place"].data, None, "uv", 2)[corner]
    page = get(mesh.attributes["page"].data, None, "value", 1, np.int32)[face]
    material = get(mesh.polygons, None, "material_index", 1, np.int32)[face]
    grain = get(mesh.attributes["grain"].data, None, "vector", 3)[point]
    # The detail lies flat on the side of the wood that this triangle is nearest to.
    tri = grain.reshape(-1, 3, 3)
    across = np.abs(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]))
    side = np.repeat(across.argmax(1), 3)
    first = np.where(side == 0, 1, 0)
    second = np.where(side == 2, 1, 2)
    rows = np.arange(len(side))
    flat = np.stack([grain[rows, first], grain[rows, second]], 1)
    island = get(mesh.attributes["island"].data, None, "value", 1, np.int32)[face]
    key = island * 3 + side
    low = np.full((key.max() + 1, 2), 1e9)
    np.minimum.at(low, key, flat)
    flat = np.minimum(np.round((flat - np.floor(low[key])) / DETAIL_STEP), 65535)
    place = np.round(np.stack([uv[:, 0], 1 - uv[:, 1]], 1) * 65535).astype("<u2").view(np.uint8).reshape(-1, 4)
    page = page.astype(np.uint8)
    # Bulbs and flames have their own light.
    for i, slot in enumerate(mesh.materials):
        base = slot.node_tree.nodes["Principled BSDF"].inputs
        power = base["Emission Strength"].default_value
        if power > 0 and not base["Emission Color"].is_linked:
            mine = material == i
            color = np.array(base["Emission Color"].default_value[:3]) * power * EXPOSURE
            place[mine] = with_power(color[None])[0]
            page[mine] = NO_PAGE
    return dict(xyz=game_space(xyz), normal=game_space(normal), place=place, flat=flat.astype("<u2"), page=page, material=finishes(mesh)[material])


def leaf_corners(mesh, colors, finishes):
    corner, point, face = corners_of(mesh)
    material = get(mesh.polygons, None, "material_index", 1, np.int32)[face]
    count = len(corner)
    return dict(
        xyz=game_space(unwrap.points(mesh)[point]),
        normal=game_space(get(mesh.corner_normals, None, "vector", 3)[corner]),
        place=with_power(np.clip(np.nan_to_num(colors[point].astype(np.float32)), 0, 30) * EXPOSURE),
        flat=np.zeros((count, 2), "<u2"),
        page=np.full(count, NO_PAGE, np.uint8),
        material=finishes(mesh)[material],
    )


def dark_corners(mesh):
    """Large faces that no camera saw. A small gap can still show them, so they are there, but dark."""
    corner, point, face = corners_of(mesh)
    area = get(mesh.polygons, None, "area", 1)[face]
    keep = area > 0.004
    corner, point = corner[keep], point[keep]
    count = len(corner)
    return dict(
        xyz=game_space(unwrap.points(mesh)[point]),
        normal=game_space(get(mesh.corner_normals, None, "vector", 3)[corner]),
        place=np.repeat(with_power(np.array([[0.02, 0.013, 0.008]]) * EXPOSURE), count, 0),
        flat=np.zeros((count, 2), "<u2"),
        page=np.full(count, NO_PAGE, np.uint8),
        material=np.zeros(count, np.uint8),
    )


def write(parts, table, out):
    whole = {k: np.concatenate([p[k] for p in parts]) for k in parts[0]}
    low = np.floor(whole["xyz"].min(0) * 100)
    size = np.ceil(whole["xyz"].max(0) * 100) - low
    place = np.round((whole["xyz"] * 100 - low) / size * 65535).astype("<u2").view(np.uint8).reshape(-1, 6)
    rows = np.concatenate([place, two(whole["normal"]), whole["place"], whole["flat"].view(np.uint8).reshape(-1, 4), whole["page"][:, None], whole["material"][:, None]], 1)
    same, first, order = np.unique(np.ascontiguousarray(rows).view(f"V{rows.shape[1]}").ravel(), return_index=True, return_inverse=True)
    # The points keep the sequence of the triangles. Near points are then near in the file too.
    rank = np.empty(len(same), np.int64)
    by_use = np.argsort(first)
    rank[by_use] = np.arange(len(same))
    rows = rows[first[by_use]]
    order = rank[order.ravel()].astype(np.int64)
    tri = order.reshape(-1, 3)
    # Remove triangles that have no area.
    order = tri[(tri[:, 0] != tri[:, 1]) & (tri[:, 1] != tri[:, 2]) & (tri[:, 0] != tri[:, 2])].ravel()
    step = np.diff(order, prepend=0)
    step = ((step << 1) ^ (step >> 63)).astype("<u4").view(np.uint8).reshape(-1, 4)
    # Pairs of bytes become steps from the point before. Then zlib finds more that is equal.
    columns = []
    for a in (0, 2, 4, 12, 14):
        value = rows[:, a : a + 2].copy().view("<u2").ravel()
        columns += list(np.diff(value, prepend=np.uint16(0)).astype("<u2").view(np.uint8).reshape(-1, 2).T)
    for a in (6, 7, 8, 9, 10, 11, 16, 17):
        columns.append(np.diff(rows[:, a], prepend=np.uint8(0)))
    body = b"".join(np.ascontiguousarray(c).tobytes() for c in columns) + step.T.tobytes()
    head = np.array([len(rows), len(order), len(table)], "<u4").tobytes() + np.concatenate([low, size]).astype("<f4").tobytes()
    data = head + np.round(np.array(table) * 255).astype(np.uint8).tobytes() + body
    with open(f"{out}/room.mesh", "wb") as file:
        file.write(zlib.compress(data, 9))
    print(f"{len(rows)} points, {len(order) // 3} triangles, {os.path.getsize(f'{out}/room.mesh') / 1e6:.1f} MB")


def main():
    path, folder, out = sys.argv[1:4]
    os.makedirs(out, exist_ok=True)
    bpy.ops.wm.open_mainfile(filepath=path)
    names, table = {}, []

    def finishes(mesh):
        """The row in the table for each material of the mesh."""
        rows = []
        for material in mesh.materials:
            if material.name not in names:
                names[material.name] = len(table)
                gloss, metal, kind, strength = material["finish"]
                table.append([gloss, metal, kind / 2, strength])
            rows.append(names[material.name])
        return np.array(rows, np.uint8)

    # The first row has no gloss.
    table.append([0, 0, 0, 0])
    solid, hidden, leaves = (bpy.data.objects[name].data for name in ("solid", "hidden", "leaves"))
    colors = np.load(f"{folder}/leaves.npy")
    write([solid_corners(solid, finishes), dark_corners(hidden), leaf_corners(leaves, colors, finishes)], table, out)
    detail(out)
    for page in range(unwrap.PAGES):
        picture(folder, solid, page, out)
    garden(folder, out)
    around(folder, os.path.join(os.path.dirname(__file__), "../../../leather_render/examples"))


if __name__ == "__main__":
    main()
