# The 3D room

These scripts build the workshop in Blender, calculate its light one time, and write the files in `assets`.
All shapes and paints are ours.

1. Install: `python3 -m venv /tmp/bl && /tmp/bl/bin/pip install bpy embreex scipy pillow oidn`. Python must be the version that `bpy` needs.
2. See the room: `python look.py <folder> back,left,right,front,chair 960 24`.
3. Build it: `python unwrap.py room.blend`. This removes the parts that no camera sees. It takes 2 to 5 minutes.
4. Calculate the light: `python bake.py room.blend <folder> 48 color fire light leaves around garden`. 4 samples make a quick test. 48 samples take about 30 minutes on 4 cores.
5. Write the files: `python finish.py room.blend <folder> ../../assets`.
6. Make the reflections on the leather again: `cargo run -p leather_render --example reflections`.
7. The things that the player gets with stars: `python things.py ../../assets/things 160`. Add names with commas to make only some of them.

| File | What it does |
| --- | --- |
| `kit.py` | Shapes and paints |
| `room.py` | All things in the room and their places |
| `light.py` | Sun, sky, lamps and fire |
| `unwrap.py` | Removes parts, and gives each surface its place in the pictures |
| `bake.py` | Calculates colour and light |
| `finish.py` | Writes the files for the game |
| `things.py` | The things for the stars, with their light and shadows |

Keep these numbers equal: the windows and lamps in `room.py`, `light.py` and `src/air.rs`; the garden in `bake.py` and `src/room.rs`; `BRIGHTEST` in `finish.py` and `src/room.rs`.
