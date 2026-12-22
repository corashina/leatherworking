# Stage 1 Craft Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The player makes a key fob, a card holder and a folding wallet from start to end, in three leathers.

**Architecture:** A new crate, `craft`, follows the steps of a `leather_data::Job`. It turns each gesture into a record and a score. All 16 kinds of step use six kinds of gesture. `bench`, `leather_render`, `game_ui` and `game_audio` read the same records.

**Tech Stack:** as stage 0.

**Spec:** `docs/superpowers/specs/2026-12-22-leatherworking-game-design.md`, sections 6 to 9 and 15.

## Global Constraints

All constraints of the stage 0 plan apply. Also:
- Items: `key_fob`, `card_holder`, `folding_wallet`. Leathers: `veg_tan`, `pull_up`, `carpincho`.
- Help appears only when the player asks for it.
- The game sets the order. Optional steps can be skipped. The player can go back until the piece is glued.
- After five good stitches or holes in a row, the player can finish the row. "Good" is a score of 70 or more.
- The game saves after each complete action.
- Quality weights: stitches 30, cuts 20, edges 20, holes 15, assembly 10, surface 5. Use `shop::PartWeights`.
- No money, prices or tool levels in stage 1.

## Gestures

| Gesture | Steps | Measured |
|---|---|---|
| Place | Choose leather | Flaws and waste |
| Follow | Mark, cut, skive, mark stitch line, bevel | Distance from the line, speed |
| Hit | Punch seam, punch round, stamp, set hardware | Place, angle, force |
| Pull | Stitch, secure thread | Tension |
| Cover | Dye, glue, sand, finish edge | Part covered, evenness, number of coats |
| Press | Fold | Place, pressure |

## Review Focus

- The player leaves in the middle of a step and opens the game again: the work continues at the same place. (Task 1)
- The player skips an optional step that another step needs: the second step is skipped also. (Task 1)
- The player goes back and changes an earlier step: later records of the same piece are removed, not kept. (Task 1)
- A drag starts on the leather and goes over a sheet of the interface: the tool continues. (Task 3)
- A saved item from an older version opens, or shows a clear message. It never stops the game. (Tasks 1, 5)

## Files

| Path | Owner |
|---|---|
| `crates/craft/**` | Base |
| `crates/app/src/{main,flow,save,views}.rs` | Base |
| `crates/bench/src/**` | Gameplay |
| `crates/leather_render/src/**` | Graphics |
| `crates/tool_models/**`, `crates/game_audio/**`, `crates/game_ui/**`, `crates/leather_data/**` | Their own threads |
| `tests/web/stage1.mjs` | Testing |

Order: 1 → (2, 3 and 4 at the same time) → 5 → 6.

---

### Task 1: The craft engine (base agent)

**Files:** create `crates/craft/`. It depends on `leather_core`, `leather_data` and `serde`. It has no Bevy, except the feature `bevy` for the two contract types.

**Interfaces — Produces:**

```rust
pub enum Gesture {
    Place { piece: String, at: Point, turn_deg: f32 },
    Follow { at: Point }, Lift,                       // Lift ends one stroke
    Hit { at: Point, angle_rad: f32, force: f32 },    // 0..=1
    Pull { tension: f32 },                            // 1.0 is correct
    Cover { at: Point, pressure: f32 },
    Press { at: Point, pressure: f32 },
    FinishRow, NextStep, Skip, Back,
}
pub enum Target {                                     // what the current step wants, in piece space
    Layout { pieces: Vec<String> },
    Paths(Vec<PathTarget>), Hits(Vec<HitTarget>), Stitches { seam: String, line: usize, count: usize },
    Edge(Vec<PathTarget>), Area { piece: String, outline: Vec<Point> }, Press { piece: String, line: [Point; 2] },
}
pub struct PathTarget { pub piece: String, pub path: Vec<Point>, pub closed: bool }
pub struct HitTarget { pub piece: String, pub at: Point, pub angle_rad: f32 }

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemWork { /* item, leather, initials, step index, log for each step, version */ }
impl ItemWork {
    pub fn start(item: &str, leather: &str, initials: &str) -> Result<Self, String>;
    pub fn apply(&mut self, g: Gesture) -> Result<Change, Refused>;
    pub fn step(&self) -> Option<&'static leather_data::model::Step>;
    pub fn active_piece(&self) -> Option<&str>;
    pub fn target(&self) -> Target;
    pub fn next_hit(&self) -> Option<HitTarget>;
    pub fn progress(&self) -> f32;                    // current step, 0..=1
    pub fn can_finish_row(&self) -> bool;
    pub fn step_score(&self, step_id: &str) -> Option<u8>;
    pub fn part_scores(&self) -> PartScores;          // None for a part that the item does not use
    pub fn advice(&self) -> (Option<StepKind>, Option<StepKind>);  // best, needs practice
    pub fn piece_view(&self, piece: &str) -> PieceView;
    pub fn to_text(&self) -> String;
    pub fn from_text(text: &str) -> Result<Self, String>;
}
/// Everything that the graphics need for one piece. It is calculated from the records.
pub struct PieceView {
    pub outline: Vec<Point>, pub thickness_mm: f32, pub cut_so_far: Vec<Vec<Point>>, pub cut_free: bool,
    pub lines: Vec<(StepKind, Vec<Point>)>, pub holes: Vec<Hole>, pub round_holes: Vec<(Point, f32)>,
    pub stitches: Vec<(Point, Point, f32)>, pub dabs: Vec<(StepKind, Point, f32)>, pub edge_finish: Vec<EdgeState>,
    pub stamp: Option<(String, Point, f32, f32)>, pub skived: Vec<(Vec<Point>, f32)>,
}
pub struct EdgeState { pub path: Vec<Point>, pub sanded: f32, pub beveled: f32, pub finished: f32, pub method: Edge }
pub enum Change { None, Marked, HoleMade(f32), StitchMade(f32), StepDone(u8), ItemDone }
pub enum Refused { WrongGesture, NotFinite, TooEarly(&'static str), NotOptional, CannotGoBack }
```

`PartScores` moves from `shop` to `craft`, and `shop` uses it from there. The score rules of stage 0 stay: cut error 0 mm is 100, and 3 mm is 0. Hole error 2 mm is 0. A tension difference of 0.5 is 0.

- [ ] **Step 1: Write the failing tests**
  - `a_perfect_player_finishes_each_item`: a test robot follows each target exactly. For the 3 items x 3 leathers, `ItemDone` comes and each used part scores 95 or more.
  - `a_careless_player_scores_less`: the same robot with 1.5 mm of error scores 30 to 70 for cuts.
  - `skip_also_skips_the_steps_that_need_it`.
  - `a_required_step_cannot_be_skipped`: `Refused::NotOptional`.
  - `back_removes_later_records_of_the_piece` and `back_stops_at_glue`: `Refused::CannotGoBack`.
  - `finish_row_uses_the_players_quality`: after five stitches of score 80, the row scores 75 to 85.
  - `finish_row_needs_five_good_stitches`.
  - `text_round_trip_in_the_middle_of_each_step`: the same work continues to the same score.
  - `damaged_text_gives_an_error`: cut text, wrong version, unknown item. No panic.
  - `carpincho_gets_no_bevel_and_no_direct_stamp`.
  - `bad_numbers_are_refused` for each gesture.
- [ ] **Step 2:** Run `cargo test -p craft`. Expected: it does not compile.
- [ ] **Step 3:** Implement one gesture at a time, in this order: follow, hit, pull, cover, press, place.
- [ ] **Step 4:** Run `cargo test -p craft -p shop` and `cargo clippy -p craft -- -D warnings`. Expected: all pass, no warning.
- [ ] **Step 5:** Commit: `add craft engine for all stage 1 steps`.

### Task 2: Leather and assembly graphics (graphics agent)

**Interfaces:** consumes `PieceView`, `Job`. Produces `LeatherLook::for_leather(&Leather) -> LeatherLook` and one entity for each piece.

- [ ] **Step 1:** Draw pieces from `PieceView` instead of the stage 0 record. The stage 0 browser test must pass with the new code.
- [ ] **Step 2:** Add pull-up: waxy, darker, light where it bends. The light part fades back. Add carpincho: sanded nap, brown speckle, pores in groups of 5 or 6.
- [ ] **Step 3:** Draw wet leather, dye, glue, stamped letters, skived edges, and sanded, burnished, painted and folded edges.
- [ ] **Step 4:** Place glued pieces with `Job` data. Draw folds with a real bend. Draw the rivet and the ring.
- [ ] **Step 5:** Make holes and stitches fast: put marks into a grid, so each pixel reads only near marks. A wallet with 150 holes must cost less than 2 ms more than one with none.
- [ ] **Step 6:** Examine pictures of each leather and each item, near and far. Commit after each step.

### Task 3: Hand control for all gestures (gameplay agent)

**Interfaces:** consumes `ItemWork::target`, `next_hit`, `MouseOnUi`, `Screens`. Produces `Gesture` messages and `ToolPose` with the active `ToolKind`.

- [ ] **Step 1:** Write tests for each gesture with a false mouse: one full step of each kind gives the expected gestures.
- [ ] **Step 2:** Keep the stage 0 feel for follow, hit and pull. Add cover, press and place.
- [ ] **Step 3:** Move the camera to a good view at each new step and piece. The player can change it immediately.
- [ ] **Step 4:** Ignore the mouse only when the button goes down on a sheet. Commit: `add control for all stage 1 gestures`.

### Task 4: Tools, sounds and screens (their own threads)

- [ ] **Step 1:** `tool_models`: 24 tools and the bench. `leather_render/src/tools.rs` is removed after that.
- [ ] **Step 2:** `game_audio`: sounds for each `Change` and each tool movement.
- [ ] **Step 3:** `game_ui`: item and leather choice, step bar, help, tool book, result, shelf.

### Task 5: Join the game (base agent)

- [ ] **Step 1:** `flow.rs`: shelf → choice → bench → result → shelf. `views.rs` fills the resources of `game_ui`.
- [ ] **Step 2:** `save.rs`: writes `ItemWork::to_text` after each complete action. It reads it at the start. A damaged save shows a message and keeps the old text.
- [ ] **Step 3:** Photo: the item without the interface, saved with its quality.
- [ ] **Step 4:** Headless test: the test robot plays all 3 items through the real plugins. Commit: `join the stage 1 game`.

### Task 6: Test the full game (testing agent)

- [ ] **Step 1:** `stage1.mjs`: a real mouse makes one key fob. A test hook starts the other items near their end.
- [ ] **Step 2:** Save, close and open the browser in the middle of a wallet. The work continues.
- [ ] **Step 3:** Compare pictures and scores of a careful and a careless card holder. They must be different.
- [ ] **Step 4:** Measure the speed on the target PC with the finished wallet. **Stop.** The owner plays stage 1 and accepts it.
