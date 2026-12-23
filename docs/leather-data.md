# Leather data

The crate `leather_data` holds the facts of the game: leathers, tools, hardware, help text and items.
It has no graphics and no prices. All lengths are in mm.

## Use

```rust
use leather_data::catalog;

let job = catalog().job("folding_wallet", "carpincho")?; // the error is a line for the player
for step in job.steps() {}       // correct order, only the steps for this leather
for piece in job.pieces() {}     // only the pieces for this leather
job.cut_outline(piece);          // closed, counter-clockwise, grain side up
job.cut_strokes(piece);          // the outline as single pulls of the knife
job.holes(seam, line);           // exact place and direction of each hole
job.tools();                     // tools for this item in this leather
job.sheet();                     // smallest sheet, and the place of each pattern on it
job.amount();                    // pieces with sizes and areas, waste, thickness
DESIGNS;                          // the designs to carve or stamp, in `src/design.rs`
job.space(&step.action);          // the free place for a design, from a `decorate` step
job.color_use(&step.action);     // the dye, thread, edge paint or metal that the player selects
catalog().colors_for(ColorUse::Thread); // the colours to select, the usual one is first
catalog().help[&step.action.kind()]; // what, why, motion, mistake, too_early
```

- A step without `optional` cannot be skipped. If the player skips a step, also skip each step that `needs` it.
- `step.note` is help for this item. Show it before the general help.
- The first tool in `step.tools` is the tool in use. The others must be on the bench.
- `open_facts` of a leather have no source yet. Do not show them as facts.

## Files

| File in `crates/leather_data/data` | Content |
|---|---|
| `leathers.json` | 24 leathers with sources |
| `tools.json` | 65 tools |
| `hardware.json` | Rings, rivets, buckles, zips |
| `colors.json` | Colours of dye, thread, edge paint and metal |
| `help.json` | Help for each kind of step |
| `items/<id>.json` | Pieces, seams, folds, fittings, pockets and steps of one item |
| `exercises/<name>.json` | One exercise for one technique: `practise`, `goal` and an item |

The types are in `src/model.rs`. A file with an unknown field does not load.

## Shapes

| Notation | Meaning |
|---|---|
| `[x, y]` | Sharp corner |
| `[x, y, r]` | Corner with radius `r` |
| `[c1x, c1y, c2x, c2y, x, y]` | Cubic curve from the node before to `x, y` |
| `[node, node, ...]` | Closed outline, counter-clockwise |
| `{"rect": [w, h]}`, `{"rect": [w, h, r]}` | Rectangle |
| `{"circle": d}` | Circle |
| `{"half": [...]}` | Right half, from the lowest to the highest point at x = 0. The left half is mirrored |

- The centre of the box around each piece is 0,0.
- `turned_outline` is the shape to cut when the edge is folded.
- `{"piece", "inset", "from", "to"}` is a line at a constant distance from the edge. It goes counter-clockwise from `from` to `to`.
- `{"piece", "path"}` is a free line.
- `{"piece", "cutout"}` is the full edge of a window or slot.

## Seams

- One line: the pieces lie flat on each other and are glued. `layers` names the other pieces below the holes.
- Two or more lines: hole 5 of one line meets hole 5 of the others. The lines are on different pieces.
  If one piece folds on itself, the two lines are on that piece.
- `mirrored_copy`: cut the piece and its mirrored copy. Do each step and each seam on the two sides.
  A seam between such a piece and a single piece is also on the two sides.
- `place` gives the position of a flat piece on the base piece. `flipped` means that the grain side is down.
  `on` names a different piece below, for example a hat band on the wall of a hat.
- `ease_mm` of a fold: the outer piece is longer. In the closed item, the inner layers move `ease_mm / 2` away from the fold line, on each side.

## Closed form

Folds and seams close most items. The field `closed` closes the others:

| Form | Meaning |
|---|---|
| `rolled` | `piece` rolls from its left side, around the piece `around`. Below `fringe_from`, its strips hang free |
| `tray` | The sides of `piece` go up around a base of `base_mm`. Its corners are pinched |
| `gathered` | The lace `lace` pulls the holes of the disc `piece` together |
| `ring` | The strap `piece` closes to a ring. Its two `holes` meet |
| `straps` | The long straps `pieces` turn over the top edge and lie on the item |

A fitting with hardware `leather_lace_...` goes through its holes in sequence, down and up. One hit pulls it through one hole.
A seam of the kind `lace` goes around the edge. The game draws a leather lace in place of the thread.
A `braid` step on one piece with long cutouts makes a braid of the strands between them.

## Leather changes the work

`when` limits a piece, seam, fold, fitting or step to some leathers: `edge`, `tan`, `core`, `stamp`, `carve`, `leather`.

A `decorate` step gives a free area of one piece. `check` finds an area that is too near to other work. Use
`"when": {"carve": true}`, because only veg-tan keeps the lines. `turn_deg` is 180 on a flap that folds over.
Chrome-tanned leather gets no bevel. The check refuses it.
Hardware with `lengths` comes in more than one post length. `Job::grip_mm` gives the leather thickness, and `Hardware::length_for` gives the length.
Soft leather has `core: true`: it gets a thin veg-tan layer inside.

## Exercises

- The player does only the steps in `practise`. They are the last steps of the item. The game does the steps before them.
- `catalog().item(id)` and `job(id, leather)` also find exercises. `catalog().items` does not have them.
- To add one, make the file and add its name to `exercise_files!` in `src/catalog.rs`.

## Add or change an item

1. Edit `data/items/<id>.json`. For a new item, add its id to `item_files!` in `src/catalog.rs`.
2. Run `cargo run -p leather_data --example check -- <file>`. It follows each step in each leather and lists all problems.
3. Run `cargo run -p leather_data --example draw -- <file> <leather> > item.svg`. Look at the picture.
4. Run `cargo test -p leather_data`.
5. Write the source of the pattern in `docs/pattern-sources.md`.
6. For a new item, also change the lists in `crates/shop/data/prices.json`, `crates/app/src/views.rs`, `crates/app/src/pictures.rs` and `tests/web/one-file.mjs`.
