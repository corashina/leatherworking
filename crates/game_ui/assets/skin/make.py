"""Makes grain.png, the leather grain of the screens. It repeats without a visible line.

Red: the light on the small pebbles. Green: large soft spots. 128 is the middle.
Usage: python3 make.py
"""

from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from scipy.spatial import cKDTree

SIZE = 512
random = np.random.default_rng(7)
y, x = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)


def soft(sigma):
    noise = gaussian_filter(random.normal(size=(SIZE, SIZE)), sigma, mode="wrap")
    return noise / noise.std()


def pebbles(count):
    """The distance to the crease between two pebbles, 0 to 1."""
    points = random.uniform(0, SIZE, (count, 2))
    # Bent lines look more natural than straight ones.
    place = np.stack([x + soft(6) * 1.6, y + soft(6) * 1.6], -1) % SIZE
    near = cKDTree(points, boxsize=SIZE).query(place, 2)[0]
    size = SIZE / count**0.5
    return np.clip((near[..., 1] - near[..., 0]) / (size * 0.5), 0, 1)


height = np.sqrt(pebbles(5200)) + 0.55 * np.sqrt(pebbles(1500)) + 0.10 * soft(0.8)
height = gaussian_filter(height, 0.7, mode="wrap")
light = height - np.roll(height, (1, 1), (0, 1))
light = light / light.std() * 0.72 + (height - height.mean()) / height.std() * 0.55
spots = soft(38) * 0.75 + soft(13) * 0.5


def channel(values, strength):
    # Few levels make a small file.
    return (np.clip(128 + values * strength, 0, 255) // 4 * 4 + 2).astype(np.uint8)


image = np.stack([channel(light, 34), channel(spots, 44), np.zeros((SIZE, SIZE), np.uint8)], -1)
Image.fromarray(image).save(Path(__file__).with_name("grain.png"), optimize=True)
