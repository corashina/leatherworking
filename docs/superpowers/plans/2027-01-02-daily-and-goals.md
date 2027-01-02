# Daily challenge and goals

Two reasons to play one more round and to come back. No goal has a time limit, and no points or badges go away.

## Today's challenge

- It is one Rush round with the same pieces for the full day. See `2026-12-27-rush-mode.md` for the round.
- The local date of the player selects the pieces. There is no server and no list of players.
- Each day has two rules, for example Gold rush and Fast hands. The ten pairs are in `DAILY`. After ten days they start again.
- The challenge has its own best score and stars for the day. It does not change the best score of the usual rounds.
- During the round, the words at the right show how far the player is in front of the best round of the day.
- The player can play it many times each day. The first full round of a day gives one stamp and 10 coins.
- Five stamps fill the card. The first full card gives the look "White ice". Each later card gives 60 coins.
- A day without a round changes nothing. The card keeps its stamps, and the game says nothing about the missed day.
- The card shows the two rules of the next day.

## The goals

There are 12 goals in three groups. Each goal has four steps, so there are 48 badges.

| Goal | Steps |
|---|---|
| Finish levels | 3, 8, 20, 40 |
| Earn stars | 6, 25, 60, 120 |
| All 3 stars in levels | 2, 6, 15, 40 |
| Use different leathers | 3, 8, 16, 24 |
| Make a combo | 30, 120, 400, 1000 |
| Perfect moves | 100, 1000, 5000, 20000 |
| Clean steps | 10, 40, 150, 400 |
| Points with one item | 60000, 250000, 1000000, 3000000 |
| Points in one round | 5000, 50000, 300000, 1000000 |
| Complete pieces | 20, 100, 400, 1000 |
| Complete gold pieces | 3, 20, 75, 200 |
| Play the challenge on days | 1, 5, 15, 40 |

- The steps give 10, 20, 40 and 80 coins.
- 6, 16 and 30 badges give the looks "Ocean blue", "Ruby red" and "Sunset orange". These looks never come as a surprise.
- A note shows a new badge. During a round it waits, because the player has no time to read.
- The Rush card and the result of an item show the nearest goal.
- An old save has the numbers of its levels, stars, leathers and best round. So it gets those badges when it loads.

## Free mode and practice

Free mode does not change the normal game. Its items and combos do not count.
Rush rounds and stamps count in both modes. Their badges and coins wait for the normal game.
Practice and exercises cost nothing and leave nothing, so they do not count.

## The code

| Place | What it has |
|---|---|
| `craft/src/rush.rs` | `DAILY`, `daily_twists`, `Round::daily` |
| `app/src/daily.rs` | The day, the best score, the card, the save part `daily` |
| `app/src/goals.rs` | `GOALS`, the counts, the badges, the save part `goals` |
| `app/src/finds.rs` | `EARNED`: the looks that are not surprises |
| `game_ui/src/goals.rs` | `GoalsView`, the badge, the note |
| `game_ui/src/screens/goals.rs` | The page with all goals |
| `game_ui/src/screens/rush.rs` | The card "Today's challenge" |
| `tool_models/src/finish.rs` | The colours of the four new looks |

To add a goal, add one line to `GOALS` and count its number in `goals.rs`. Do not change the name of a goal, because the save uses it.

## Tests

- The test command `daily` starts today's challenge. It needs `?test=1`.
- `ONLY=rush,rush_daily,goals,goal_note` with the example `preview` of game_ui gives pictures.
