# tool_models

3D models of the stage 1 tools, the one-tooth chisel and the bench. All shapes and surfaces are made in code. There are no texture files.

## Use

```rust
app.add_plugins(ToolModelsPlugin);
commands.spawn((Model::Tool(ToolKind::CraftKnife), Transform::default()));
commands.spawn(Model::Bench);
```

- `ToolKind::from_id` takes the tool ids of `leather_data`.
- The plugin makes one new model in each frame. The parts are children of the entity.
- `RestPose` is added to the entity. It is the place that makes the tool lie on y = 0.
- 1 unit is 1 cm.

## Space of a tool

- The origin is the working point: the tip, or the middle of the working edge.
- The tool stands as it does in work. +Y is up. The tool moves to +X.
- A thing that stays on the bench has its origin in the middle of its lower face.
- The top of the bench is at y = 0. It is 140 x 66 cm.

## Joints

A moving part is a child with `ToolJoint`. Change `value`, and the part moves.

| Tool | Joint | Range | Note |
|---|---|---|---|
| `wing_divider` | `left_leg`, `right_leg` | 0.41 to 12.3° | Give both the same value: `asin(d / 2 / 14.1)`, `d` = distance of the tips in cm. Move the tool down by `14.1 * (1 - cos(value))`. |
| `craft_knife` | `handle` | 0 to 360° | Opens the blade holder. |
| `thread_scissors` | `upper_half`, `lower_half` | 0 to 20° | At 0 the tips touch at the origin. |
| `stitching_pony` | `jaw` | 0 to 10° | Opens the jaws. |
| `stitching_pony` | `wing_nut` | 0 to 2.5 cm | `13.9 * tan(jaw)`. |
| `edge_paint_tool` | `roller` | 0 to 360° | Turns when the tool moves. |

## Notes for each tool

- `steel_ruler`: the zero is at x = -15.7. The top is at y = 0.19.
- `cutting_mat`: the printed area is 42 x 27 cm.
- `stone_slab`: the top is at y = 3.35.
- `craft_knife`: it leans to +X, and the player pulls it.
- `edge_beveler`: turn it 45° around X to cut a corner.
- `wood_burnisher`: the origin is in the lower groove. The leather edge looks to +Z.
- `mallet`: it strikes to -Y. The handle goes to -X.
- `stitching_chisel_4mm`: `TOOTH_COUNT`, `TOOTH_PITCH_CM` and `TOOTH_SLANT_DEG` give the holes.
- `letter_stamps` is the full set. `Model::Stamp('A')` is one stamp. The letter reads to +X.
- `harness_needles` is the full set with thread. `Model::Needle` is one needle.
- `rivet_setter` works with `Model::RivetAnvil` below the rivet.

- `one_tooth_chisel`: its tooth is at the origin. It has the same slant as the 4 mm chisel.

## Speed of the bench

The bench fills the picture, so it must be cheap.

- `bake.wesl` draws the wood of the top into three textures, one time, on the graphics card. `surface.wesl` only reads them.
- Changed a wood pattern? Change `pattern.wesl`. `bake.wesl` uses the same functions.
- The bench draws no shadow. The legs and the shelf are hidden when the camera sees only the top.

Measure one frame with `cargo run -p leather_render --example frame_time`.

## Pictures

This makes pictures without a window. It uses the light of the game.

```sh
cargo run -q -p tool_models --example preview -- craft_knife bench --out /tmp/tools --only rest,blade
cargo run -q -p tool_models --example preview -- all --out /tmp/tools
# All tools together on the bench:
cargo run -q -p tool_models --example preview -- table --out /tmp/tools
```

A `View` in the model gives each close picture.

## Tool book

`picture(id)` gives a small PNG picture of a tool. Make the pictures again after a change to a tool:

    python3 crates/tool_models/pictures/make.py mallet craft_knife

For a new tool, make the picture first. Then add its id to `src/pictures.rs`.
