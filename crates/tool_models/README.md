# tool_models

3D models of all 65 tools and the bench. All shapes and surfaces are made in code. There are no texture files.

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
| `thickness_gauge` | `spindle` | 0 to 1 cm | The thickness of the leather, `t`. |
| `thickness_gauge` | `needle` | 0 to 360° | `360 * t`. |
| `thickness_gauge` | `thumb_lever` | 0 to 39° | `asin(t / 1.6)`. |
| `overstitch_wheel` | `wheel` | 0 to 360° | It has 12 teeth, 4 mm from tooth to tooth. One tooth is 30°. |
| `stitch_groover` | `guide` | 0.2 to 1.5 cm | From the groove to the edge of the leather. |
| `rotary_cutter` | `blade` | 0 to 360° | Turns when the tool moves. The blade is 4.5 cm wide. |
| `rotary_cutter` | `guard` | 0 to 0.62 cm | 0.62 covers the edge. |
| `strap_cutter` | `fence` | 0.6 to 11 cm | The width of the strap. |
| `leather_shears` | `upper_half`, `lower_half` | 0 to 25° | Give both the same value. At 0 the tips are at the origin. |
| `splitter` | `roller` | 0 to 360° | Turns when the strap moves. |
| `splitter` | `blade` | 0.05 to 0.6 cm | The thickness that stays. |
| `splitter` | `lever` | 0 to 60° | Move it together with `blade`. |
| `v_gouge` | `sole` | 0.05 to 0.28 cm | The depth of the groove. |
| `revolving_punch` | `turret` | 0 to 360° | It stops each 60°. From 0, the holes are 3, 3.5, 4, 4.5, 2 and 2.5 mm. |
| `revolving_punch` | `anvil_handle` | 0 to 12° | At 0 the punch is closed. |
| `revolving_punch` | `spring` | 0 to 20.4° | `1.7 * anvil_handle`. |
| `swivel_knife` | `barrel` | -180 to 180° | Turns the blade. The yoke stays. |
| `stitching_horse` | `jaw` | 0 to 8° | Opens the jaws. |
| `stitching_horse` | `treadle` | 0 to 4° | 4 is down. The jaw closes then: `jaw = 2 * (4 - treadle)`. |
| `stitching_horse` | `strap` | 0 to 4.7 cm | `66.3 * sin(treadle)`. |
| `edge_creaser` | `guide` | 0 to 5° | The line is `0.15 + 4.4 * sin(guide)` cm from the edge. |
| `heated_edge_iron` | `dial` | 0 to 208° | 52° for each step, from 1 to 5. |
| `lasting_pliers` | `upper_half`, `lower_half` | 0 to 16° | Give both the same value. At 0 the jaws are closed. |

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
- `steel_square`: the origin is the outer corner. The long arm goes to +X, the short arm to -Z.
- `thickness_gauge`: the origin is on the lower measuring face. The leather comes from +X.
- `stitch_groover`, `strap_cutter`: the player pulls them to +X.
- `stitch_groover`, `edge_creaser`, `heated_edge_iron`: the edge of the leather looks to +Z.
- `pattern_weights`: the model is a group of four weights.
- `round_knife`: the origin is the lowest point of the round edge.
- `strap_cutter`: the strap is on the -Z side. The fence goes 1.2 cm below the leather, so work at the edge of the bench.
- `french_skiver`, `v_gouge`: the player pushes them to +X.
- `splitter`: pull the strap to +Z. The cutting edge is at y = 5.1 - `blade`.
- `strap_end_punch`: the point of the strap goes to +X. The strap is 38 mm wide.
- `oblong_punch`: the slot is 25 x 5 mm. Its long side is X.
- `revolving_punch`: the origin is the end of the tube that cuts. The handles go to -X.
- `stitching_chisel_3mm`, `stitching_chisel_5mm`, `two_tooth_chisel`, `pricking_iron`: `CHISEL_3MM_*`, `CHISEL_5MM_*`, `TWO_TOOTH_*` and `PRICKING_*` give the holes. The slant is `TOOTH_SLANT_DEG`.
- `diamond_awl`: turn it by `TOOTH_SLANT_DEG` around Y to follow the holes of a chisel.
- `swivel_knife`: the origin is the front corner of the blade, 0.4 cm from the axis of `barrel`.
- `bevel_stamp`: the deep edge is at z = 0.34. Put it on the cut line.
- `basketweave_stamp`: the face is 1.24 x 0.8 cm.
- `modelling_tool`: the origin is the spoon. The ball is at the other end.
- `hot_foil_tool`: hide `cable`, `tie`, `plug` and `plug_pin` when the tool is in the hand.
- `stitching_horse`: it stands on the floor. It is 88.3 cm high, and the seat is at 50 cm.
- `curved_needle`: turn it around (3, 0, 0) to follow its curve.
- `stitch_hammer`: it strikes to -Y. The handle goes to -X.
- `snap_setter` has no anvil of its own.
- `boot_last`: right foot, size 42. The toe goes to +X.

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
# All stage 1 tools together on the bench, or all later tools:
cargo run -q -p tool_models --example preview -- table --out /tmp/tools
cargo run -q -p tool_models --example preview -- later --out /tmp/tools
```

A `View` in the model gives each close picture.

## Tool book

`picture(id)` gives a small PNG picture of a tool. Make the pictures again after a change to a tool:

    python3 crates/tool_models/pictures/make.py mallet craft_knife

For a new tool, make the picture first. Then add its id to `src/pictures.rs`.
