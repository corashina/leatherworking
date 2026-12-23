# The leather screen

A click on a level opens the leathers for it (`Place::Leather`). The finished item stands in the middle, in 3D. The player can turn it and come near.

- `game_ui/src/screens/leather.rs` shows the texts, the measures and the list of leathers. `model_space` gives the free part of the window for the item.
- `app/src/model.rs` makes the item. The robot plays all steps, for some milliseconds in each frame.
- A new leather shows immediately on the old shape. Then the exact model takes its place.
- The model does not have dye or decoration, because the player selects them later.
- `workshop/src/stand.rs` puts the item on the stand. A flat item leans, and shows its front.
- `workshop/src/orbit.rs` turns the camera around the item. The item turns by itself until the player drags it. The setting for less movement stops this.
- `leather_render::SlowChange` makes one new mesh in each frame at most.

## Rules

- Unfinished work continues immediately. Its leather is already cut.
- The list has the leathers for this item first. "All leathers" also shows the others, with the reason.
- A fact without a source does not show (`Leather::open_facts`).
- `Catalog::amount` is one line about the quantity of leather. The plan of the sheet fills it.
