# Stage 0 Proof Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One real-looking piece of veg-tan leather in the browser, which the player can cut, punch and stitch.

**Architecture:** `leather_core` holds records and rules, without graphics. `bench` turns mouse input into events. `leather_render` draws the records. `app` joins them and shows the state to tests.

**Tech Stack:** Rust 1.100.1, edition 2024, Bevy 0.20.1, WebGPU, wasm-bindgen, Playwright.

**Spec:** `docs/superpowers/specs/2026-12-22-leatherworking-game-design.md`

## Global Constraints

- WebGPU only. Without WebGPU, the page shows: `This game needs WebGPU. Use a current version of Chrome or Edge.`
- 60 frames per second at 2560 x 1440 on an RTX 4070 Ti.
- The nearest view shows 5 cm of leather across the full screen.
- The cut follows the player's path. The error limit is 3 mm.
- Stitch spacing is 4 mm. Thread is 0.6 mm thick. Leather is 2.0 mm thick.
- Records are the truth. The picture and the score come from them.
- Units: millimetres in `leather_core`. In Bevy, 1 unit = 1 cm. Convert only with `MM_TO_WORLD = 0.1`.
- Free files only: CC0, or made by us. No personal details in the repository.
- Follow `AGENTS.md`. Custom shaders are `.wesl` files.
- An agent changes only the files of its own task.

## Review Focus

- The player releases the mouse in the middle of a cut: the cut stays, and the player can continue from its end. (Task 5)
- The player drags outside the leather or the window: no panic, no jump of more than 3 mm. (Tasks 1, 5)
- The browser has no WebGPU: the message appears, not a blank page. (Task 2)
- The player clicks punch or stitch very fast: each click counts once, and never past the last hole. (Tasks 1, 5)
- The window changes size or loses focus: the picture stays correct and the tool stops. (Tasks 2, 5)

## Files

| Path | Owner | Content |
|---|---|---|
| `Cargo.toml`, `rust-toolchain.toml` | Base | Workspace |
| `crates/leather_core/src/{lib,geom,record,score}.rs` | Base | Geometry, records, scores |
| `crates/app/src/main.rs`, `crates/app/src/probe.rs` | Base | Start, plugins, test state |
| `web/index.html`, `scripts/build-web.sh`, `scripts/serve.mjs` | Base | Page, build, local server |
| `crates/leather_render/src/{lib,material,piece_mesh,thread,scene}.rs` | Graphics | All drawing |
| `crates/leather_render/src/shaders/*.wesl` | Graphics | Leather, edge, wood |
| `crates/bench/src/{lib,camera,cut,punch,stitch}.rs` | Gameplay | Input and camera |
| `tests/web/stage0.mjs`, `scripts/pack-single.mjs` | Testing | Browser test, one-file build |

Order: 1 → 2 → (3 then 4) at the same time as 5 → 6 → 7.

---

### Task 1: Records and rules (base agent)

**Files:** create `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `crates/leather_core/**`. Tests are in each module.

**Interfaces — Produces:**

```rust
// geom.rs
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point { pub x: f32, pub y: f32 }              // mm, piece space, +y up
pub fn distance_to_path(p: Point, path: &[Point]) -> f32;
pub fn clamp_to_path(raw: Point, path: &[Point], max_error_mm: f32) -> Point;
pub fn point_along(path: &[Point], distance_mm: f32) -> Point;
pub fn path_length(path: &[Point]) -> f32;

// record.rs
pub const MAX_CUT_ERROR_MM: f32 = 3.0;
pub struct PieceSpec { pub outline: Vec<Point>, pub thickness_mm: f32,
                       pub cut_line: Vec<Point>, pub stitch_line: Vec<Point>, pub spacing_mm: f32 }
pub struct Hole { pub at: Point, pub angle_rad: f32, pub open: f32 }       // open: 0..=1
pub struct Stitch { pub from: usize, pub to: usize, pub tension: f32 }     // 1.0 is correct
#[derive(Clone, Debug)]
pub enum BenchEvent { CutTo(Point), CutDone, Punch { at: Point, angle_rad: f32, force: f32 }, Stitch { tension: f32 } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step { Cut, Punch, Stitch, Done }
#[derive(Debug, PartialEq)]
pub enum RecordError { WrongStep, NotFinite, OffLeather, NoMoreHoles }
pub struct PieceRecord { pub spec: PieceSpec, pub cut: Vec<Point>, pub holes: Vec<Hole>, pub stitches: Vec<Stitch>, pub step: Step }
impl PieceSpec { pub fn sample() -> Self; pub fn hole_count(&self) -> usize; }
impl PieceRecord {
    pub fn new(spec: PieceSpec) -> Self;
    pub fn apply(&mut self, event: BenchEvent) -> Result<(), RecordError>;
    pub fn outline_after_cut(&self) -> Vec<Point>;   // kept part, counter-clockwise
}
// score.rs
pub fn cut_score(r: &PieceRecord) -> u8;     // 100 at 0 mm mean error, 0 at 3 mm
pub fn hole_score(r: &PieceRecord) -> u8;    // 100 at exact spacing, 0 at 2 mm mean error
pub fn stitch_score(r: &PieceRecord) -> u8;  // 100 at tension 1.0, 0 at a mean difference of 0.5
```

Sample: outline is 80 x 60 mm, centred at 0,0. The cut line goes from (-40, -20) to (40, -20) in a soft curve, 2 mm high at the centre. The stitch line is 4 mm above it. The part above the cut stays. There are 18 holes.

Rules:
- `CutTo` moves only forward along the cut line. It adds a point when the knife moved 0.25 mm or more.
- `CutDone` changes the step only when the cut reached the last 1 mm. If not, it does nothing and returns `Ok`.
- `Punch` makes one hole. A force of 0.8 or more makes `open = 1.0`. The last hole changes the step to `Stitch`.
- `Stitch` joins the next two holes. The last pair changes the step to `Done`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn cut_error_is_limited() {
    let mut r = PieceRecord::new(PieceSpec::sample());
    r.apply(BenchEvent::CutTo(Point { x: -40.0, y: -20.0 })).unwrap();
    r.apply(BenchEvent::CutTo(Point { x: 0.0, y: 25.0 })).unwrap();
    let p = *r.cut.last().unwrap();
    assert!(distance_to_path(p, &r.spec.cut_line) <= MAX_CUT_ERROR_MM + 1e-3);
}
#[test] fn cut_can_stop_and_continue() {
    let mut r = PieceRecord::new(PieceSpec::sample());
    let line = r.spec.cut_line.clone(); let len = path_length(&line);
    r.apply(BenchEvent::CutTo(line[0])).unwrap();
    r.apply(BenchEvent::CutTo(point_along(&line, len * 0.5))).unwrap();
    r.apply(BenchEvent::CutDone).unwrap(); assert_eq!(r.step, Step::Cut);
    r.apply(BenchEvent::CutTo(point_along(&line, len))).unwrap();
    r.apply(BenchEvent::CutDone).unwrap(); assert_eq!(r.step, Step::Punch);
}
#[test] fn bad_numbers_are_refused() {
    let mut r = PieceRecord::new(PieceSpec::sample());
    assert_eq!(r.apply(BenchEvent::CutTo(Point { x: f32::NAN, y: 0.0 })), Err(RecordError::NotFinite));
}
#[test] fn steps_must_be_in_order() {
    let mut r = PieceRecord::new(PieceSpec::sample());
    assert_eq!(r.apply(BenchEvent::Stitch { tension: 1.0 }), Err(RecordError::WrongStep));
}
#[test] fn exact_work_scores_100_and_ends() {
    let r = perfect_sample();                       // test helper: follows both lines exactly
    assert_eq!((r.holes.len(), r.stitches.len(), r.step), (18, 17, Step::Done));
    assert_eq!((cut_score(&r), hole_score(&r), stitch_score(&r)), (100, 100, 100));
}
#[test] fn careless_cut_scores_less() { /* cut 1.5 mm off the line */ assert!((45..=55).contains(&cut_score(&r))); }
#[test] fn extra_stitch_is_refused() { let mut r = perfect_sample();
    assert_eq!(r.apply(BenchEvent::Stitch { tension: 1.0 }), Err(RecordError::WrongStep)); }
#[test] fn outline_after_cut_is_smaller_and_ccw() { /* signed area > 0 and < 80*60 */ }
#[test] fn record_survives_json() { /* serde_json round trip is equal */ }
```

- [ ] **Step 2:** Run `cargo test -p leather_core`. Expected: it does not compile, because the items do not exist.
- [ ] **Step 3:** Implement the interface. Dependencies: `serde` only. `serde_json` is for tests.
- [ ] **Step 4:** Run `cargo test -p leather_core`. Expected: all tests pass. Run `cargo clippy -p leather_core -- -D warnings`. Expected: no warning.
- [ ] **Step 5:** Commit: `add leather records, rules and scores`.

### Task 2: App shell and web build (base agent)

**Files:** create `crates/app/**`, `web/index.html`, `scripts/build-web.sh`, `scripts/serve.mjs`. Create `crates/bench` and `crates/leather_render` as empty plugins.

**Interfaces**
- Consumes: Task 1.
- Produces:

```rust
// leather_core::ecs, behind the cargo feature "bevy"
#[derive(Message, Clone, Debug)] pub struct BenchInput(pub BenchEvent);   // bench -> app
#[derive(Resource)] pub struct Work(pub PieceRecord);                      // changed only by app
#[derive(Component)] pub struct BenchCamera;                              // app spawns, bench moves, render adds effects
#[derive(Resource, Default)] pub struct ToolPose { pub visible: bool, pub at: Point, pub angle_rad: f32, pub lift_mm: f32 } // bench writes, render draws
pub const MM_TO_WORLD: f32 = 0.1;
pub fn to_world(p: Point, height_mm: f32) -> Vec3;                        // (x, height, -y) * MM_TO_WORLD
pub struct BenchPlugin;          // crate bench
pub struct LeatherRenderPlugin;  // crate leather_render
```

The leather lies flat. The top surface is at height 2.0 mm. The bench surface is at height 0.

Test state: each frame, `probe.rs` writes these attributes to `<body>`: `data-ready`, `data-step` (`cut`, `punch`, `stitch`, `done`), `data-cut`, `data-holes`, `data-stitches`, `data-score-cut`, `data-score-hole`, `data-score-stitch`, `data-fps`. FPS is the average of the last 60 frames.

- [ ] **Step 1:** Write a headless Bevy test: send `BenchInput(CutTo(..))`, run `app.update()`, assert that `Work.cut` has one point. A second test: a wrong-step event changes nothing and does not panic.
- [ ] **Step 2:** Run `cargo test -p app`. Expected: fail.
- [ ] **Step 3:** Implement the shell. The canvas fills the window. `Msaa` and light are the graphics agent's work.
- [ ] **Step 4:** `web/index.html` checks `navigator.gpu` and requests an adapter before it loads the game. If either fails, it shows the text from Global Constraints in `#no-webgpu`.
- [ ] **Step 5:** `scripts/build-web.sh` builds the release WASM, runs `wasm-bindgen --target web`, and writes to `dist/`. It installs nothing. If a tool is missing, it prints the install command.
- [ ] **Step 6:** Run the tests and the build. Expected: tests pass, and `dist/index.html`, `.js`, `.wasm` exist. Record the WASM size.
- [ ] **Step 7:** Open `dist/` in Chromium. Expected: `data-ready="true"`. With `navigator.gpu` removed, `#no-webgpu` is visible.
- [ ] **Step 8:** Commit: `add app shell and web build`.

### Task 3: Leather surface and light (graphics agent)

**Files:** `crates/leather_render/src/{lib,material,scene}.rs`, `shaders/leather.wesl`, `shaders/wood.wesl`.

**Interfaces**
- Consumes: `Work`, `BenchCamera`, `to_world`.
- Produces: `pub type LeatherMaterial = ExtendedMaterial<StandardMaterial, LeatherExt>;` and `pub struct LeatherExt { pub params: LeatherParams, pub holes: Handle<ShaderBuffer> }`. `LeatherParams` has colour, grain size in mm, pore density, roughness and seed.

Values: undyed veg-tan. Base colour is about sRGB (201, 160, 118). Roughness is 0.45 to 0.65. Grain cells are 0.3 to 1.2 mm. Pores are about 0.1 mm wide. Colour changes softly over 10 to 40 mm.

- [ ] **Step 1:** Draw the uncut sample as a flat piece with the material. Calculate the grain in piece space in the shader, so it stays sharp at the 5 cm view.
- [ ] **Step 2:** Add light: one soft window light and one warm lamp, environment reflections, soft shadows and contact shadows. Add the wood bench. Add filmic tone mapping.
- [ ] **Step 3:** Remove sparkle: reduce fine grain detail when it is smaller than one pixel, and increase roughness by the same amount.
- [ ] **Step 4:** Take screenshots at the full view, the 5 cm view and a low side view. Look at them. Compare them with real veg-tan: no plastic shine, no visible repeat, no regular cells. Correct and repeat, three times at most.
- [ ] **Step 5:** Run `cargo clippy --workspace -- -D warnings`. Commit: `add leather surface and bench light`.

### Task 4: Cut edge, holes, thread and tools (graphics agent)

**Files:** `crates/leather_render/src/{piece_mesh,thread,scene}.rs`, `shaders/edge.wesl`, `shaders/thread.wesl`.

**Interfaces**
- Consumes: `outline_after_cut()`, `Work.holes`, `Work.stitches`, `ToolPose`.
- Produces:

```rust
pub fn piece_mesh(outline: &[Point], thickness_mm: f32) -> Mesh;  // top, side and bottom, with UV in mm
pub fn stitch_mesh(a: Point, b: Point, tension: f32) -> Mesh;     // twisted thread, ends inside the holes
```

- [ ] **Step 1: Write the failing tests:** the mesh of the sample is closed (each edge has two triangles). All positions are finite. The top area equals the outline area within 1%. A stitch of 4 mm has both ends below the top surface.
- [ ] **Step 2:** Run `cargo test -p leather_render`. Expected: fail.
- [ ] **Step 3:** Implement both functions. The top edge has a small round of 0.1 mm.
- [ ] **Step 4:** Draw the cut as a dark, thin gap behind the knife. After `CutDone`, the waste strip moves 15 mm away.
- [ ] **Step 5:** Draw the edge: a thin dark grain layer, pale fibres, a loose flesh side. Draw each hole as a slanted slit with a dark inside and a pressed rim. `open < 1.0` gives a smaller slit.
- [ ] **Step 6:** Draw waxed linen thread: three visible strands and soft shine. The thread presses into the leather. Low tension makes it lie higher.
- [ ] **Step 7:** Draw a simple craft knife and a one-tooth chisel at `ToolPose`.
- [ ] **Step 8:** Take and examine screenshots of each step at the 5 cm view. Run the tests. Commit: `add cut edge, holes and thread`.

### Task 5: Hand control (gameplay agent)

**Files:** `crates/bench/src/{lib,camera,cut,punch,stitch}.rs`.

**Interfaces**
- Consumes: `Work`, `BenchInput`, `BenchCamera`, `ToolPose`, `to_world`.
- Produces: `pub fn pointer_on_leather(ray: Ray3d) -> Option<Point>;` and `pub fn stitch_tension(pull_mm: f32) -> f32;` (15 mm gives 1.0, 0 mm gives 0.0, limit 1.5).

Controls: hold the left button and move to cut. Hold and release to punch: 0.6 s gives full force. For a stitch, hold, pull away from the line, and release. The right button turns the camera. The wheel zooms. A and D turn the tool.

Camera limits: the nearest view shows 5 cm across the screen. The camera cannot go below the bench. Movement is smooth and does not depend on frame rate.

- [ ] **Step 1: Write the failing tests:** a ray from above gives the correct point, and a parallel ray gives `None`. `stitch_tension` gives 0.0, 1.0 and 1.5 at 0, 15 and 60 mm. One press and release sends one `Punch`. Loss of window focus during a cut hides the tool and sends no more `CutTo`. The camera height stays above the bench at all inputs.
- [ ] **Step 2:** Run `cargo test -p bench`. Expected: fail.
- [ ] **Step 3:** Implement. Send at most one `CutTo` for each 0.25 mm. Add points between two frames, so a fast move has no gap.
- [ ] **Step 4:** Show the next hole position as a faint mark. The tool moves to the line, but keeps up to 1 mm of the player's error.
- [ ] **Step 5:** Run the tests. Commit: `add cut, punch and stitch control`.

### Task 6: Browser test and one-file build (testing agent)

**Files:** `tests/web/stage0.mjs`, `tests/web/README.md`, `scripts/pack-single.mjs`.

- [ ] **Step 1:** Write `stage0.mjs` with real mouse input: wait for `data-ready`, cut, punch 18 holes, make 17 stitches. Assert `data-step="done"`, `data-holes="18"`, `data-stitches="17"`.
- [ ] **Step 2:** Add a careless run: cut with 2 mm of error. Assert that `data-score-cut` is at least 30 lower than in the first run.
- [ ] **Step 3:** Add the Review Focus cases: stop in the middle of a cut, drag outside the window, 60 fast clicks, change of window size, no WebGPU.
- [ ] **Step 4:** Fail on any page error or console error. Save a screenshot for each step.
- [ ] **Step 5:** `pack-single.mjs` puts the page, script, WASM and files into one `dist/leather-sample.html`. It must open without a server.
- [ ] **Step 6:** Run all tests. Report each fault to its owner. Do not correct another agent's code. Commit: `add stage 0 browser test`.

### Task 7: Check on the target PC (lead)

- [ ] **Step 1:** Put the repository and `leather-sample.html` in the project folder on the PC.
- [ ] **Step 2:** Open the sample in the PC browser. Read `data-fps` at full view and at the 5 cm view, at 2560 x 1440. Expected: 60 or more.
- [ ] **Step 3:** Compare the sample with three real photos of undyed veg-tan. Correct up to three times.
- [ ] **Step 4:** Send the sample to the owner. **Stop.** Stage 1 starts only after the owner accepts the look.
