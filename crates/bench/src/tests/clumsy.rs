//! A player who makes mistakes. The item must be possible to complete after each mistake.

use craft::ecs::Picked;

use super::*;

/// Numbers that look random. The same seed gives the same numbers.
struct Dice(u64);

impl Dice {
    /// A number from 0 to `count - 1`.
    fn roll(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963);
        ((self.0 >> 33) % count as u64) as usize
    }

    fn part(&mut self) -> f32 {
        self.roll(1001) as f32 / 1000.0
    }

    /// From `-size` to `size`.
    fn error(&mut self, size: f32) -> f32 {
        (self.part() * 2.0 - 1.0) * size
    }

    fn place(&mut self) -> Vec2 {
        Vec2::new(self.part(), self.part()) * VIEW
    }
}

const MISTAKES: [&str; 17] = [
    "click at a random place",
    "drag between random places",
    "drag from the next place in a wrong direction",
    "work on a part of a line, beside it",
    "short click at the next place",
    "Enter too early",
    "back",
    "finish the row",
    "zoom",
    "move the view",
    "wrong tool",
    "leave the window in a stroke",
    "turn the tool",
    "close the game and open it again",
    "strong pull",
    "rub a small area",
    "fast clicks at the next place",
];

impl Game {
    fn take(&mut self, tool: Option<&str>) {
        *self.0.world_mut().resource_mut::<Picked>() =
            Picked { on: true, tool: tool.map(Into::into) };
        self.frames(1);
    }

    fn take_correct(&mut self) {
        let tool = self.work().tool();
        self.take(tool);
    }

    fn drag_on_window(&mut self, places: &[Vec2]) {
        self.cursor(places[0]);
        self.press();
        self.frames(1);
        for pair in places.windows(2) {
            for i in 1..=6 {
                self.cursor(pair[0].lerp(pair[1], i as f32 / 6.0));
                self.frames(1);
            }
        }
        self.release();
        self.frames(1);
    }

    fn make_mistake(&mut self, mistake: usize, dice: &mut Dice) {
        let next = self.work().next_place();
        match MISTAKES[mistake] {
            "click at a random place" => {
                let place = dice.place();
                self.drag_on_window(&[place]);
            }
            "drag between random places" => {
                let places = [dice.place(), dice.place(), dice.place()];
                self.drag_on_window(&places);
            }
            "drag from the next place in a wrong direction" => {
                let Some(next) = next else { return };
                let to = shifted(next.at, dice.error(60.0), dice.error(60.0));
                self.drag(&[next.at, to], 3.0);
            }
            "work on a part of a line, beside it" => {
                let lines = self.work().open_lines();
                if lines.is_empty() {
                    return;
                }
                let line = &lines[dice.roll(lines.len())];
                let length = path_length(line);
                let (from, to) = (dice.part() * length, dice.part() * length);
                let (x, y) = (dice.error(3.0), dice.error(3.0));
                let path: Vec<Point> = (0..=20)
                    .map(|i| point_along(line, from + (to - from) * i as f32 / 20.0))
                    .map(|p| shifted(p, x, y))
                    .collect();
                self.drag(&path, 3.0);
            }
            "short click at the next place" => {
                let Some(next) = next else { return };
                self.point(shifted(next.at, dice.error(3.0), dice.error(3.0)));
                self.press();
                self.frames(1 + dice.roll(6));
                self.release();
                self.frames(1);
            }
            "Enter too early" => self.key(KeyCode::Enter),
            "back" => {
                self.0.world_mut().write_message(CraftInput(Gesture::Back));
                self.frames(1);
            }
            "finish the row" => self.key(KeyCode::KeyF),
            "zoom" => {
                self.cursor(dice.place());
                self.wheel(dice.error(12.0));
                self.frames(3);
            }
            "move the view" => {
                let keys = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
                hold(self, keys[dice.roll(4)], 1 + dice.roll(60));
                if dice.roll(3) == 0 {
                    self.key(KeyCode::KeyC);
                }
            }
            "wrong tool" => {
                let tools = [None, Some("craft_knife"), Some("glue_brush"), Some("scratch_awl")];
                self.take(tools[dice.roll(tools.len())]);
                let Some(next) = next else { return };
                self.drag(&[next.at, shifted(next.at, dice.error(30.0), dice.error(30.0))], 3.0);
            }
            "leave the window in a stroke" => {
                let Some(next) = next else { return };
                self.point(next.at);
                self.press();
                self.frames(1 + dice.roll(20));
                self.cursor(dice.place());
                self.frames(1);
                self.lose_focus();
                self.frames(1);
                // Some browsers do not send the release.
                if dice.roll(2) == 0 {
                    self.release();
                }
                self.event(WindowFocused { window: Entity::PLACEHOLDER, focused: true });
                self.frames(1);
            }
            "turn the tool" => {
                let keys = [KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyR];
                hold(self, keys[dice.roll(3)], 1 + dice.roll(60));
            }
            "close the game and open it again" => {
                let text = self.work().to_text();
                let work = ItemWork::from_text(&text).expect("the saved text is correct");
                self.0.insert_resource(Bench(work));
                self.frames(1);
            }
            "strong pull" => {
                let Some(next) = next else { return };
                self.point(next.at);
                self.press();
                self.frames(1);
                self.point(shifted(next.at, dice.error(80.0), dice.error(80.0)));
                self.release();
                self.frames(1);
            }
            "rub a small area" => {
                let Some(next) = next else { return };
                let path: Vec<Point> =
                    (0..8).map(|_| shifted(next.at, dice.error(25.0), dice.error(25.0))).collect();
                self.drag(&path, 8.0);
            }
            "fast clicks at the next place" => {
                let Some(next) = next else { return };
                self.point(next.at);
                for _ in 0..4 {
                    self.press();
                    self.frames(1);
                    self.release();
                    self.frames(1);
                }
            }
            other => panic!("{other}"),
        }
    }

    /// The player gets the correct tool and goes to the work with Space.
    fn look_at_the_work(&mut self) -> bool {
        self.take_correct();
        self.release();
        self.frames(2);
        self.settle();
        let is_visible = |b: &mut Self| {
            let next = b.work().next_place().map(|next| next.at);
            let next = next.or_else(|| b.work().open_surface());
            let next = next.or_else(|| b.work().open_pattern(&b.work().sheet()));
            next.is_none_or(|next| is_free(b, next))
        };
        for _ in 0..2 {
            if is_visible(self) {
                return true;
            }
            self.key(KeyCode::Space);
            self.settle();
        }
        is_visible(self)
    }
}

/// Makes the item with mistakes in each step. Gives the places where the player cannot go on.
fn make_with_mistakes(item: &str, leather: &str, seed: u64) -> Vec<String> {
    let mut dice = Dice(seed.wrapping_mul(7919).wrapping_add(item.len() as u64));
    let mut faults = Vec::new();
    let mut b = Game::empty();
    b.0.insert_resource(free_space());
    b.0.insert_resource(Bench(ItemWork::start(item, leather, "AB").unwrap()));
    b.0.world_mut().resource_mut::<Ruler>().on = std::env::var("RULER").is_ok();
    b.settle();
    // `Back` can open earlier steps again, so a step can come more than one time.
    for _ in 0..400 {
        let Some(id) = b.work().step().map(|step| step.id.clone()) else { return faults };
        let mut made = Vec::new();
        for _ in 0..dice.roll(6) {
            let mistake = dice.roll(MISTAKES.len());
            made.push(MISTAKES[mistake]);
            b.make_mistake(mistake, &mut dice);
            if b.work().step().is_none() {
                return faults;
            }
        }
        let fault = |b: &Game, what: &str| {
            let step = b.work().step().map_or("", |step| &step.id);
            let (part, progress) = (b.work().part(), b.work().progress());
            format!(
                "{item} {leather} seed {seed}, {step} (was {id}), {part:?}, {progress}: {what}, after {made:?}"
            )
        };
        let mut without_progress = 0;
        while b.work().step().is_some() && !b.work().can_go_next() {
            // The other steps show an area, or have no fixed place.
            let has_places = matches!(
                b.work().target(),
                Target::Paths(_) | Target::Hits(_) | Target::Stitches { .. } | Target::Pulls { .. }
            );
            if has_places && b.work().next_place().is_none() {
                faults.push(fault(&b, "the game shows no next place"));
                return faults;
            }
            if !b.look_at_the_work() {
                faults.push(fault(&b, "Space does not show the next place"));
            }
            let before = b.work().progress();
            match b.work().open_surface() {
                // The other end of a line can be outside the picture. The player works at the place
                // that the game shows.
                Some(open) if without_progress > 0 => {
                    b.point(open);
                    b.press();
                    b.frames(40);
                    b.release();
                    b.frames(1);
                }
                _ => b.work_on_piece(),
            }
            without_progress = if b.work().progress() > before { 0 } else { without_progress + 1 };
            if without_progress > 12 {
                faults.push(fault(&b, "no progress"));
                return faults;
            }
        }
        let before = b.work().to_text();
        b.key(KeyCode::Enter);
        b.settle();
        if b.work().to_text() == before {
            faults.push(fault(&b, "Enter does not go on"));
            return faults;
        }
    }
    faults.push(format!("{item} {leather} seed {seed}: too many steps"));
    faults
}

#[test]
fn a_player_with_mistakes_can_complete_a_key_fob_and_a_card_holder() {
    for (item, seed) in [("key_fob", 1), ("key_fob", 2), ("card_holder", 3)] {
        let faults = make_with_mistakes(item, "veg_tan", seed);
        assert!(faults.is_empty(), "{faults:#?}");
    }
}

/// It is slow. Run four parts at the same time, with `PART=0` to `PART=3`:
/// `cargo test -p bench with_mistakes_can_complete_every -- --ignored --nocapture`.
/// `ITEMS=vest,boots` makes only these items. `SEED=5` makes different mistakes.
#[test]
#[ignore]
fn a_player_with_mistakes_can_complete_every_item() {
    let number = |name| std::env::var(name).ok().and_then(|text| text.parse::<usize>().ok());
    let only = std::env::var("ITEMS").unwrap_or_default();
    let seed = number("SEED").unwrap_or(1);
    let catalog = leather_data::catalog();
    let mut faults = Vec::new();
    for (n, item) in catalog.items.iter().enumerate() {
        let is_in = if only.is_empty() {
            number("PART").is_none_or(|part| n % 4 == part)
        } else {
            only.split(',').any(|id| id == item.id)
        };
        if !is_in {
            continue;
        }
        let can_use = |leather: &str| ItemWork::start(&item.id, leather, "AB").is_ok();
        let leathers: Vec<_> = catalog.leathers.iter().filter(|l| can_use(&l.id)).collect();
        let leather = &leathers[(n + seed) % leathers.len()].id;
        let new = make_with_mistakes(&item.id, leather, seed as u64);
        println!("{} {leather}: {} faults {new:#?}", item.id, new.len());
        faults.extend(new);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
