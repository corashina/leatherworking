# Quick play

Goal: the player works in the first seconds, and learns in play. The flag is `Stages::quick`. It is on in the game. With `?test=1` it is off, and `quick=1` turns it on.

## Rules

1. A new player starts on the bench with a key fob. The pattern and the line are ready. The first work is a cut.
2. One click on a level starts it in the leather that is ready. "Change the leather" opens the leather screen. When leather or a tool is missing, one button buys the cheapest set and starts the work.
3. A complete step goes on by itself. The setting "Fast steps" stops this. A carved design always waits.
4. Known patterns go to their places by themselves. A pattern on a scar waits when a better place is near.
5. The key F does the rest of a step that the player knows. It works with the error of the player, so the quality stays the same. It does not work in exercises.
6. A sign beside the work shows the movement, for example "Hold and trace". The see-through tool shows a new kind of step one time.
7. The player selects the tool. "Show me" and the help stay.

## Key F: how much the player does first

| Times done well | Part | Or length | Or places |
| --- | --- | --- | --- |
| 1 | 50% | 600 mm | 12 |
| 2 | 30% | 400 mm | 8 |
| 3 or more | 15% | 250 mm | 5 |

The score of this part must be 70 or more.

## Where

- Rules: `crates/craft/src/quick.rs`.
- Time and keys: `crates/app/src/quick.rs`.
- Skill of the player: `Progress::skill` in `crates/app/src/levels.rs`.
- Signs: `Sign` in `crates/game_ui/src/guide.rs`, drawn in `follow.rs`.
