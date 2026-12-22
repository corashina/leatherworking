use craft::ecs::{Bench, CraftInput, CraftOutput, HeldTool};
use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork};
use leather_core::Point;
use leather_core::ecs::ToolPose;
use leather_data::StepKind;

use super::*;

/// Does the work of `app`.
fn record(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageWriter<CraftOutput>,
    bench: Option<ResMut<Bench>>,
) {
    let Some(mut bench) = bench else { return };
    for CraftInput(gesture) in inputs.read() {
        outputs.write(CraftOutput(bench.0.apply(gesture.clone())));
    }
}

struct Game {
    app: App,
    sounds: MessageCursor<PlaySound>,
}

impl Game {
    fn with(work: ItemWork) -> Self {
        let mut app = App::new();
        add_audio(&mut app);
        app.insert_resource(Bench(work)).add_systems(Update, record.in_set(BenchSet::Record));
        app.update();
        Self { app, sounds: default() }
    }

    /// Opens an item at its first step of this kind.
    fn at(item: &str, leather: &str, kind: StepKind) -> Self {
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        while work.step().unwrap().action.kind() != kind {
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        Self::with(work)
    }

    fn wallet(kind: StepKind) -> Self {
        Self::at("card_holder", "veg_tan", kind)
    }

    fn fob(kind: StepKind) -> Self {
        Self::at("key_fob", "veg_tan", kind)
    }

    fn work(&self) -> &ItemWork {
        &self.app.world().resource::<Bench>().0
    }

    fn send(&mut self, gesture: Gesture) {
        self.app.world_mut().write_message(CraftInput(gesture));
    }

    /// Runs one frame and gives the sounds that started.
    fn frame(&mut self) -> Vec<PlaySound> {
        self.app.update();
        let messages = self.app.world().resource::<Messages<PlaySound>>();
        self.sounds.read(messages).copied().collect()
    }

    fn heard(&mut self) -> Vec<Sound> {
        self.frame().into_iter().map(|play| play.sound).collect()
    }

    fn after(&mut self, gesture: Gesture) -> Vec<Sound> {
        self.send(gesture);
        self.heard()
    }

    fn pose(&mut self, at: Point, lift_mm: f32, effort: f32) {
        *self.app.world_mut().resource_mut::<ToolPose>() =
            ToolPose { visible: true, at, angle_rad: 0.0, lift_mm, effort };
    }

    fn hold(&mut self, tool: Option<&str>) -> Vec<Sound> {
        self.app.world_mut().resource_mut::<HeldTool>().0 = tool.map(Into::into);
        self.heard()
    }

    /// The robot makes one gesture in each frame. Gives all short sounds, and the loops that it hears.
    fn play(&mut self) -> (Vec<Sound>, Vec<Sound>) {
        let (mut sounds, mut loops) = (Vec::new(), Vec::new());
        for _ in 0..100 {
            if self.work().progress() >= 1.0 {
                return (sounds, loops);
            }
            for gesture in gestures(self.work(), &Player::PERFECT) {
                sounds.extend(self.after(gesture));
                if let Some((sound, _)) = self.app.world().resource::<Loop>().0
                    && !loops.contains(&sound)
                {
                    loops.push(sound);
                }
            }
        }
        panic!("no progress");
    }

    /// Hits the next place, with an error.
    fn hit(&mut self, off_mm: f32, turn_rad: f32, force: f32) -> Vec<Sound> {
        let target = self.work().next_hit().unwrap();
        let at = Point { x: target.at.x + off_mm, y: target.at.y };
        self.pose(at, -2.0 * force, 0.0);
        self.after(Gesture::Hit { at, angle_rad: target.angle_rad + turn_rad, force })
    }
}

#[test]
fn each_tool_has_its_own_moving_sound() {
    let (fob, wallet) = ("key_fob", "card_holder");
    for (item, leather, kind, sound) in [
        (fob, "veg_tan", StepKind::Mark, Sound::AwlScratch),
        (fob, "veg_tan", StepKind::Cut, Sound::KnifeCut),
        (fob, "veg_tan", StepKind::Dye, Sound::Dauber),
        (fob, "veg_tan", StepKind::Bevel, Sound::Bevel),
        (fob, "veg_tan", StepKind::FinishEdge, Sound::Burnish),
        (fob, "nubuck", StepKind::FinishEdge, Sound::EdgePaint),
        (fob, "carpincho", StepKind::Skive, Sound::Skive),
        (fob, "carpincho", StepKind::Glue, Sound::GlueBrush),
        (fob, "carpincho", StepKind::FinishEdge, Sound::BoneRub),
        (fob, "veg_tan", StepKind::Fold, Sound::BoneRub),
        (wallet, "veg_tan", StepKind::MarkStitchLine, Sound::DividerLine),
        (wallet, "veg_tan", StepKind::Sand, Sound::Sand),
    ] {
        assert_eq!(Game::at(item, leather, kind).play().1, [sound], "{leather} {kind:?}");
    }
}

#[test]
fn a_cut_goes_in_moves_and_comes_out() {
    let mut game = Game::fob(StepKind::Cut);
    let mut stroke = gestures(game.work(), &Player::PERFECT).into_iter();
    assert_eq!(game.after(stroke.next().unwrap()), [Sound::KnifeIn]);
    for gesture in stroke.by_ref().take(20) {
        assert_eq!(game.after(gesture), []);
    }
    let moving = level(&game.app, Sound::KnifeCut);
    assert!(moving.volume > 0.6, "{moving:?}");
    // The player holds the knife still.
    for _ in 0..32 {
        game.app.update();
    }
    assert_eq!(level(&game.app, Sound::KnifeCut).volume, 0.0);
    assert_eq!(game.after(stroke.next().unwrap()), [], "the same stroke continues");
    assert!(level(&game.app, Sound::KnifeCut).volume > 0.0);
    assert_eq!(game.after(Gesture::Lift), [Sound::KnifeOut]);
    assert_eq!(level(&game.app, Sound::KnifeCut).volume, 0.0);
    assert_eq!(game.after(Gesture::Lift), [], "the knife is already out");
}

#[test]
fn a_movement_that_changes_nothing_is_silent() {
    let mut game = Game::fob(StepKind::Cut);
    for x in 0..20 {
        let far = Point { x: 500.0 + 3.0 * x as f32, y: 0.0 };
        assert_eq!(game.after(Gesture::Follow { at: far }), []);
        assert_eq!(*game.app.world().resource::<Loop>(), Loop(None));
    }
    let wrong = Gesture::Cover { at: Point::default(), pressure: 1.0 };
    assert_eq!(game.after(wrong), []);
}

#[test]
fn a_brush_is_not_silent_on_a_place_that_is_ready() {
    let mut game = Game::fob(StepKind::Dye);
    game.play();
    assert_eq!(game.work().progress(), 1.0);
    let rub = |game: &mut Game, x: f32| {
        for i in 0..40 {
            let at = Point { x, y: (i % 8) as f32 };
            game.after(Gesture::Cover { at, pressure: 0.8 });
        }
        level(&game.app, Sound::Dauber).volume
    };
    assert!(rub(&mut game, 0.0) > 0.6);
    assert_eq!(rub(&mut game, 500.0), 0.0, "not on the leather");
}

#[test]
fn a_chisel_hit_tells_force_and_angle() {
    let mut game = Game::wallet(StepKind::PunchSeam);
    assert_eq!(game.hit(0.0, 0.0, 0.3), [Sound::ChiselHitSoft]);
    assert_eq!(game.hit(0.0, 0.0, 0.6), [Sound::ChiselHitMedium]);
    assert_eq!(game.hit(0.0, 0.0, 1.0), [Sound::ChiselHitHard]);
    assert_eq!(game.hit(0.3, 0.4, 1.0), [Sound::ChiselHitTilted]);
    let at = Point::default();
    game.pose(at, 0.5, 0.0);
    assert_eq!(game.heard(), [Sound::ChiselPull]);
    game.pose(at, 0.0, 0.2);
    assert_eq!(game.heard(), [Sound::ChiselPlace]);
    assert_eq!(game.hit(200.0, 0.0, 1.0), [], "too far away");
}

#[test]
fn a_stamp_tells_the_angle() {
    let mut game = Game::fob(StepKind::Stamp);
    assert_eq!(game.hit(0.0, 0.0, 1.0), [Sound::StampHit]);
    assert_eq!(game.hit(0.0, 0.4, 1.0), [Sound::StampHitTilted]);
    game.pose(Point::default(), 1.0, 0.0);
    assert_eq!(game.heard(), [], "a stamp makes no hole");
}

#[test]
fn a_round_punch_tells_the_force() {
    let mut game = Game::fob(StepKind::PunchRound);
    assert_eq!(game.hit(0.0, 1.0, 1.0), [Sound::HolePunchHit], "a round tool has no angle");
    let mut game = Game::fob(StepKind::PunchRound);
    assert_eq!(game.hit(0.0, 0.0, 0.3), [Sound::ChiselHitSoft]);
}

#[test]
fn a_rivet_closes_bends_or_stays_open() {
    let hit = |off_mm, force| Game::fob(StepKind::SetHardware).hit(off_mm, 0.0, force);
    assert_eq!(hit(0.0, 1.0), [Sound::RivetSet]);
    assert_eq!(hit(0.0, 0.4), [Sound::RivetHit]);
    assert_eq!(hit(1.5, 1.0), [Sound::RivetBent]);
}

#[test]
fn a_stitch_pulls_and_becomes_tight() {
    let mut game = Game::wallet(StepKind::Stitch);
    let mut heard = Vec::new();
    for i in 0..=30 {
        let part = i as f32 / 30.0;
        game.pose(Point { x: 0.0, y: 15.0 * part }, 6.0, part);
        heard.extend(game.heard());
        if i == 20 {
            assert!(level(&game.app, Sound::ThreadPull).volume > 0.6);
        }
    }
    assert_eq!(heard, [Sound::NeedleIn, Sound::ThreadTight]);
    assert_eq!(level(&game.app, Sound::ThreadPull).volume, 0.0, "a tight thread does not run");
    game.pose(Point::default(), 6.0, 0.0);
    assert_eq!(game.after(Gesture::Pull { tension: 1.0 }), [], "it was already tight");
    assert_eq!(game.after(Gesture::Pull { tension: 1.4 }), [Sound::ThreadTooTight]);
    assert_eq!(game.after(Gesture::Pull { tension: 0.3 }), []);
}

#[test]
fn a_finished_row_is_a_short_series() {
    let mut game = Game::wallet(StepKind::PunchSeam);
    for _ in 0..5 {
        game.hit(0.0, 0.0, 1.0);
    }
    game.send(Gesture::FinishRow);
    let row = game.frame();
    assert_eq!(row.iter().map(|p| p.sound).collect::<Vec<_>>(), [Sound::ChiselHitHard; 3]);
    assert!(row.windows(2).all(|pair| pair[1].delay_s > pair[0].delay_s));

    let mut game = Game::wallet(StepKind::Stitch);
    for _ in 0..5 {
        game.after(Gesture::Pull { tension: 1.0 });
    }
    assert_eq!(game.after(Gesture::FinishRow), [Sound::ThreadTight; 3]);
}

#[test]
fn the_end_of_a_step_and_the_next_step_have_a_sound() {
    let end = |item, kind| {
        let mut game = Game::at(item, "veg_tan", kind);
        game.play();
        game.after(Gesture::NextStep)
    };
    assert_eq!(
        end("card_holder", StepKind::PunchSeam),
        [Sound::PonyClose],
        "the next step is `Stitch`"
    );
    assert_eq!(end("card_holder", StepKind::Mark), [Sound::RulerPlace], "the next step is `Cut`");
    assert_eq!(end("card_holder", StepKind::SecureThread), [Sound::ThreadSnip]);
    assert_eq!(end("key_fob", StepKind::Fold), [Sound::LeatherPress]);
    assert_eq!(end("key_fob", StepKind::SetHardware), [Sound::LeatherPlace], "the item is ready");
}

#[test]
fn patterns_land_and_slide_on_the_hide() {
    let mut game = Game::wallet(StepKind::ChooseLeather);
    let places = gestures(game.work(), &Player::PERFECT);
    let first = places[0].clone();
    assert_eq!(game.after(first.clone()), [Sound::LeatherPlace]);
    let mut heard = Vec::new();
    for _ in 0..64 {
        heard.extend(game.after(first.clone()));
    }
    assert_eq!(heard, [Sound::LeatherSlide], "one second of movement");
    assert_eq!(game.after(places[1].clone()), [Sound::LeatherPlace]);
}

#[test]
fn tools_go_up_and_down() {
    let mut game = Game::fob(StepKind::Cut);
    assert_eq!(game.hold(Some("craft_knife")), [Sound::ToolUp]);
    assert_eq!(game.hold(Some("craft_knife")), []);
    assert_eq!(game.hold(None), []);
    assert_eq!(game.hold(Some("craft_knife")), [], "it is the same tool");
    assert_eq!(game.hold(Some("mallet")), [Sound::ToolDown, Sound::ToolUp]);
    game.app.world_mut().remove_resource::<Bench>();
    assert_eq!(game.heard(), [Sound::ToolDown]);
    assert_eq!(game.heard(), []);
}

#[test]
fn a_saved_item_opens_in_silence() {
    for kind in [StepKind::Cut, StepKind::Stitch] {
        let mut game = Game::wallet(kind);
        assert_eq!(game.heard(), []);
    }
}

/// The robot plays each first item. All sounds of the game come, and none of the bad ones.
#[test]
fn a_perfect_player_hears_only_good_sounds() {
    let mut all = Vec::new();
    for (item, leather) in
        [("key_fob", "carpincho"), ("key_fob", "nubuck"), ("card_holder", "veg_tan")]
    {
        let mut game = Game::with(ItemWork::start(item, leather, "AB").unwrap());
        while game.work().step().is_some() {
            let (sounds, loops) = game.play();
            all.extend(sounds);
            all.extend(loops);
            all.extend(game.after(Gesture::NextStep));
        }
    }
    use Sound::*;
    for bad in [ChiselHitSoft, ChiselHitMedium, ChiselHitTilted, ThreadTooTight] {
        assert!(!all.contains(&bad), "{bad:?}");
    }
    for bad in [StampHitTilted, RivetBent, RivetHit] {
        assert!(!all.contains(&bad), "{bad:?}");
    }
    // These need the hand of a real player: the needle, the tools, and a pattern that slides.
    let by_hand = [NeedleIn, ThreadPull, ChiselPlace, ToolUp, ToolDown, LeatherSlide];
    let missing: Vec<_> = Sound::ALL
        .iter()
        .filter(|s| !all.contains(s) && !by_hand.contains(s))
        .filter(|s| ![ChiselHitSoft, ChiselHitMedium, ChiselHitTilted, ThreadTooTight].contains(s))
        .filter(|s| ![StampHitTilted, RivetBent, RivetHit].contains(s))
        .collect();
    assert_eq!(missing, Vec::<&Sound>::new());
}
