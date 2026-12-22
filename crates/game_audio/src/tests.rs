use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::input::mouse::MouseButtonInput;
use bevy::time::TimeUpdateStrategy;
use leather_core::ecs::*;
use leather_core::*;

use super::*;

const FRAME_S: f32 = 1.0 / 64.0;

/// Does the work of `app`.
fn record(mut inputs: MessageReader<BenchInput>, mut work: ResMut<Work>) {
    for BenchInput(event) in inputs.read() {
        let _ = work.0.apply(*event);
    }
}

struct Game {
    app: App,
    sounds: MessageCursor<PlaySound>,
    music: MessageCursor<PlayMusic>,
}

impl Game {
    fn new() -> Self {
        Self::with(PieceRecord::new(PieceSpec::sample()))
    }

    fn with(piece: PieceRecord) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, ContractPlugin, GameAudioPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)))
            .insert_resource(Work(piece))
            .add_systems(Update, record.in_set(BenchSet::Record));
        app.update();
        Self { app, sounds: default(), music: default() }
    }

    fn at_punch() -> Self {
        Self::with(after_cut())
    }

    fn at_stitch() -> Self {
        Self::with(after_punch())
    }

    fn send(&mut self, event: BenchEvent) {
        self.app.world_mut().write_message(BenchInput(event));
    }

    fn pose(&mut self, at: Point, lift_mm: f32, effort: f32) {
        *self.app.world_mut().resource_mut::<ToolPose>() =
            ToolPose { visible: true, at, angle_rad: 0.0, lift_mm, effort };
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

    fn loops(&self) -> Loops {
        *self.app.world().resource::<Loops>()
    }

    /// Moves the tool along x at this speed for half a second.
    fn drag(&mut self, mm_per_s: f32, effort: f32) {
        for i in 0..32 {
            self.pose(Point { x: i as f32 * mm_per_s * FRAME_S, y: 0.0 }, -2.0, effort);
            self.app.update();
        }
    }

    fn punch(&mut self, force: f32, turn_rad: f32) -> Vec<Sound> {
        let record = &self.app.world().resource::<Work>().0;
        let at = record.next_hole().unwrap();
        let angle_rad = record.next_hole_angle() + turn_rad;
        self.send(BenchEvent::Punch { at, angle_rad, force });
        self.pose(at, -2.0 * force, 0.0);
        self.heard()
    }

    fn click(&mut self) {
        self.app.world_mut().write_message(WindowEvent::from(MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window: Entity::PLACEHOLDER,
        }));
    }

    fn music_in(&mut self, seconds: f32) -> Vec<usize> {
        // Longer frames make this test fast.
        let frame_s = 0.2;
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(frame_s)));
        let mut pieces = Vec::new();
        for _ in 0..(seconds / frame_s) as usize {
            self.app.update();
            let messages = self.app.world().resource::<Messages<PlayMusic>>();
            pieces.extend(self.music.read(messages).map(|play| play.0));
        }
        pieces
    }
}

fn after_cut() -> PieceRecord {
    let mut record = PieceRecord::new(PieceSpec::sample());
    for p in record.spec.cut_line.clone() {
        record.apply(BenchEvent::CutTo(p)).unwrap();
    }
    record.apply(BenchEvent::CutDone).unwrap();
    record
}

fn after_punch() -> PieceRecord {
    let mut record = after_cut();
    while let Some(at) = record.next_hole() {
        let angle_rad = record.next_hole_angle();
        record.apply(BenchEvent::Punch { at, angle_rad, force: 1.0 }).unwrap();
    }
    record
}

const START: Point = Point { x: 0.0, y: 0.0 };

#[test]
fn a_tool_that_does_not_work_is_silent() {
    for mut game in [Game::new(), Game::at_punch(), Game::at_stitch()] {
        for x in 0..20 {
            game.pose(Point { x: x as f32, y: 0.0 }, 1.5, 0.0);
            assert_eq!(game.heard(), []);
            assert_eq!(game.loops(), Loops::default());
        }
    }
}

#[test]
fn the_knife_goes_in_and_out() {
    let mut game = Game::new();
    game.pose(START, -0.5, 1.0);
    assert_eq!(game.heard(), [Sound::KnifeIn]);
    assert_eq!(game.heard(), [], "only one time");
    game.pose(START, -0.5, 0.0);
    game.send(BenchEvent::CutDone);
    assert_eq!(game.heard(), [Sound::KnifeOut]);
}

#[test]
fn a_faster_cut_is_louder_and_higher() {
    let level = |speed| {
        let mut game = Game::new();
        game.drag(speed, 1.0);
        game.loops().cut
    };
    let (slow, fast, faster) = (level(20.0), level(100.0), level(1000.0));
    assert!(slow.volume > 0.3 && slow.volume < fast.volume && slow.speed < fast.speed);
    assert_eq!(faster, Level { volume: 1.6, speed: 1.2 });
}

#[test]
fn the_cut_sound_stops_with_the_knife() {
    let mut game = Game::new();
    game.drag(100.0, 1.0);
    // The player holds the knife still.
    for _ in 0..32 {
        game.app.update();
    }
    assert_eq!(game.loops().cut.volume, 0.0);

    game.drag(100.0, 1.0);
    assert!(game.loops().cut.volume > 0.0);
    game.pose(START, -2.0, 0.0);
    game.app.update();
    assert_eq!(game.loops().cut.volume, 0.0, "silent in the frame of the release");
}

#[test]
fn a_new_stroke_far_away_is_not_a_fast_cut() {
    let mut game = Game::new();
    game.pose(START, 1.5, 0.0);
    game.app.update();
    game.pose(Point { x: 40.0, y: 0.0 }, 1.0, 1.0);
    game.app.update();
    assert_eq!(game.loops().cut.volume, 0.0);
}

#[test]
fn the_hit_tells_the_force() {
    let mut game = Game::at_punch();
    assert_eq!(game.punch(0.2, 0.0), [Sound::ChiselHitSoft]);
    assert_eq!(game.punch(0.6, 0.0), [Sound::ChiselHitMedium]);
    assert_eq!(game.punch(0.79, 0.0), [Sound::ChiselHitMedium], "not a full hole");
    assert_eq!(game.punch(0.8, 0.0), [Sound::ChiselHitHard], "a full hole");
}

#[test]
fn a_wrong_angle_sounds_dull() {
    let mut game = Game::at_punch();
    assert_eq!(game.punch(1.0, 0.1), [Sound::ChiselHitHard]);
    assert_eq!(game.punch(1.0, -0.3), [Sound::ChiselHitTilted]);
    assert_eq!(game.punch(1.0, 0.3), [Sound::ChiselHitTilted]);
    let half_turn = std::f32::consts::PI;
    assert_eq!(game.punch(1.0, half_turn + 0.05), [Sound::ChiselHitHard]);
    assert_eq!(game.punch(1.0, half_turn - 0.05), [Sound::ChiselHitHard]);
}

#[test]
fn the_chisel_stands_hits_and_comes_out() {
    let mut game = Game::at_punch();
    game.pose(START, 0.5, 0.2);
    assert_eq!(game.heard(), [Sound::ChiselPlace]);
    assert_eq!(game.punch(1.0, 0.0), [Sound::ChiselHitHard]);
    assert_eq!(game.heard(), [], "the chisel is still in the leather");
    game.pose(START, -0.1, 0.0);
    assert_eq!(game.heard(), [Sound::ChiselPull]);
    assert_eq!(game.heard(), []);
}

#[test]
fn an_ignored_event_is_silent() {
    let mut game = Game::at_punch();
    let far = Point { x: 500.0, y: 0.0 };
    game.send(BenchEvent::Punch { at: far, angle_rad: 0.0, force: 1.0 });
    assert_eq!(game.heard(), []);
}

#[test]
fn the_thread_tells_when_it_is_tight() {
    let mut game = Game::at_stitch();
    let mut heard = Vec::new();
    for tension in [0.1, 0.5, 0.89, 0.9, 1.0, 1.2, 1.25, 1.5, 1.0, 1.5] {
        game.pose(START, 6.0, tension);
        heard.push(game.heard());
    }
    let none = Vec::new;
    assert_eq!(heard[0], [Sound::NeedleIn]);
    assert_eq!(heard[1..3], [none(), none()]);
    assert_eq!(heard[3], [Sound::ThreadTight]);
    assert_eq!(heard[4..6], [none(), none()]);
    assert_eq!(heard[6], [Sound::ThreadTooTight]);
    assert_eq!(heard[7..], [none(), none(), none()], "one pull creaks one time");
}

#[test]
fn a_stitch_does_not_repeat_the_sound_of_its_pull() {
    let mut game = Game::at_stitch();
    for _ in 0..2 {
        game.pose(START, 6.0, 1.0);
        assert_eq!(game.heard(), [Sound::NeedleIn, Sound::ThreadTight]);
        game.pose(START, 6.0, 0.0);
        game.send(BenchEvent::Stitch { tension: 1.0 });
        assert_eq!(game.heard(), []);
    }
}

#[test]
fn a_stitch_without_a_pull_has_its_own_sound() {
    let mut game = Game::at_stitch();
    game.send(BenchEvent::Stitch { tension: 1.0 });
    game.send(BenchEvent::Stitch { tension: 1.4 });
    game.send(BenchEvent::Stitch { tension: 0.4 });
    assert_eq!(game.heard(), [Sound::ThreadTight, Sound::ThreadTooTight]);
}

#[test]
fn the_thread_runs_only_while_it_is_not_tight() {
    let mut game = Game::at_stitch();
    game.drag(40.0, 0.5);
    assert!(game.loops().thread.volume > 0.3);
    assert_eq!(game.loops().cut.volume, 0.0);
    game.drag(40.0, 1.2);
    assert_eq!(game.loops().thread.volume, 0.0);
}

#[test]
fn the_last_stitch_cuts_the_thread() {
    let mut game = Game::at_stitch();
    let count = game.app.world().resource::<Work>().0.holes.len() - 1;
    for _ in 0..count - 1 {
        game.send(BenchEvent::Stitch { tension: 0.5 });
        assert_eq!(game.heard(), []);
    }
    game.send(BenchEvent::Stitch { tension: 0.5 });
    let last = game.frame();
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].sound, Sound::ThreadSnip);
    assert!(last[0].delay_s > 0.0);
    assert_eq!(game.heard(), []);
}

#[test]
fn a_ready_piece_is_silent_when_the_game_opens() {
    let mut record = after_punch();
    while record.step != Step::Done {
        record.apply(BenchEvent::Stitch { tension: 1.0 }).unwrap();
    }
    let mut game = Game::with(record);
    // The cursor of the test also sees the first frame.
    assert_eq!(game.heard(), []);
}

#[test]
fn each_hit_is_a_little_different() {
    let mut game = Game::at_punch();
    let mut last = None;
    for _ in 0..10 {
        let at = game.app.world().resource::<Work>().0.next_hole().unwrap();
        let angle_rad = game.app.world().resource::<Work>().0.next_hole_angle();
        game.send(BenchEvent::Punch { at, angle_rad, force: 1.0 });
        let hit = game.frame()[0];
        assert!((0.96..=1.04).contains(&hit.speed));
        assert_ne!(Some(hit.file), last);
        last = Some(hit.file);
    }
}

#[test]
fn music_waits_for_the_first_click() {
    let mut game = Game::new();
    assert_eq!(game.music_in(20.0), []);
    game.click();
    assert_eq!(game.music_in(3.0), []);
    assert_eq!(game.music_in(2.0).len(), 1);
}

#[test]
fn pieces_change_and_have_silence_between_them() {
    let mut game = Game::new();
    game.click();
    let mut last = game.music_in(5.0)[0];
    for _ in 0..4 {
        let mut waited_s = 0.0;
        let next = loop {
            waited_s += 1.0;
            assert!(waited_s < 300.0, "no more music");
            if let [next] = game.music_in(1.0)[..] {
                break next;
            }
        };
        let silence_s = waited_s - PIECES[last].seconds;
        assert!((18.0..62.0).contains(&silence_s), "{silence_s}");
        assert_ne!(next, last);
        last = next;
    }
}

#[test]
fn volumes_are_safe() {
    let gains = |sound, music| {
        let v = Volumes { sound, music };
        (v.sound_gain(), v.music_gain())
    };
    assert_eq!(gains(0.0, 0.0), (0.0, 0.0));
    assert_eq!(gains(1.0, 1.0), (1.0, 1.0));
    assert_eq!(gains(0.5, 0.5), (0.25, 0.25));
    assert_eq!(gains(7.0, -1.0), (1.0, 0.0));
    assert_eq!(gains(f32::NAN, f32::INFINITY), (0.0, 0.0));
}
