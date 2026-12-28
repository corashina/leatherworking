# Quick play

Goal: the player works in the first seconds, and learns in play. The flag is `Stages::quick`. It is on in the game. With `?test=1` it is off, and `quick=1` turns it on.

## Rules

1. A new player starts on the bench with a key fob. The pattern and the line are ready. The first work is a cut.
2. One click on a level starts it in the leather that is ready. "Change the leather" opens the leather screen. When leather or a tool is missing, one button buys the cheapest set and starts the work.
3. A complete step goes on by itself. The setting "Fast steps" stops this. A carved design always waits.
4. Known patterns go to their places by themselves. A pattern on a scar waits when a better place is near.
   A known line to mark and a known stitch line draw themselves. This gives the combo a start of 15 at most.
   "Go back" gives the pattern or the line to the player.
5. After a good first coat (score 70 or more), the other coats of the piece come by themselves, with the error of the player. They count for the combo.
6. The key F does the rest of a step that the player knows. It works with the error of the player, so the quality stays the same. It does not work in exercises.
7. A sign beside the work shows the movement, for example "Hold and trace". The see-through tool shows a new kind of step one time.
8. The player selects the tool. "Show me" and the help stay.

## Key F: how much the player does first

| Times done well | Part | Or length of a line | Or places | Or way of a brush |
| --- | --- | --- | --- | --- |
| 0 | - | 900 mm | 20 | 1200 mm |
| 1 | 50% | 600 mm | 12 | 900 mm |
| 2 | 30% | 400 mm | 8 | 600 mm |
| 3 or more | 15% | 250 mm | 5 | 400 mm |

The score of this part must be 70 or more. A line to mark needs the same hand as a cut, so a player who knows the cut has 1 or more here.

## The next level

"Next" shows a level that the player can start with the coins after the sale. The newest group is first. When it costs too much, an older level comes.

## Where

- Rules: `crates/craft/src/quick.rs`.
- Time and keys: `crates/app/src/quick.rs`.
- Skill of the player: `Progress::skill` in `crates/app/src/levels.rs`.
- Signs: `Sign` in `crates/game_ui/src/guide.rs`, drawn in `follow.rs`.
