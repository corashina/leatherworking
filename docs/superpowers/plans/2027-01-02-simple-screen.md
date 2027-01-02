# Simple screen and navigation

Request: fewer buttons, less text at the same time, and an easy way between the screens.
The look "Stitched leather and brass" stays.

## Rules

1. A screen shows one main button, one line of text and one way back.
2. A thing that the player does not need now is in the menu or behind "More".
3. "More" closes when the player goes to a different screen (`ShowsMore`).
4. A text tells one thing. The bench shows only the most important line.
5. Escape and "Back" go to the same place (`Place::back`).

## Navigation

- First screen: Rush, Shop, Shelf, Menu. `place_buttons` in `screens.rs` makes them.
- All other screens: "Back".
- Menu on the first screen: Exercises, Tool book, Goals, Collection, Character, Free mode, Settings.
- Menu on the bench: Go back one step, Help, Settings, Start again, Leave the bench.
- Menu in Rush: Go on, New round, Settings, Leave the round.

## Bench

- One paper: the name of the step, one line, one bar.
- The line is the first of these: wrong tool, help, job, task, note (`job_line`).
- Two round buttons: menu and "?" (Show me, key H).
- "Auto tools" at the bottom right. With it, the tool roll goes away.
- The tool roll has 5 tools (`craft::TRAY`), not 9. Keys 1 to 5.
- The points show after the first points, not before.

## Other screens

- Settings: five rows. "More settings" has the others.
- Result: stars, quality, "Sell", the main button. "More" has the numbers and the other buttons.
- Leather: one paper and "Start work". "More" has the second paper, practice, the cutting list and the plan.
- Shop and Rush: less text. Nothing that changes a choice went away.

## For a new button

Use the menu or "More" first. A new button on the bench needs a reason: the player uses it in most steps.
The test `the_bench_shows_two_buttons_and_one_line` counts the buttons.
