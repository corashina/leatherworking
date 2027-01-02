//! Commands for the browser tests. They work only with `?test=1` in the address of the page.
//!
//! A test writes one command to the attribute `data-do` of the body. The game removes the
//! attribute when it takes the command. `data-busy` is `true` while the robot plays.
//!
//! | Command | Effect |
//! |---|---|
//! | `start <item> <leather>` | Opens the bench with this item, or continues it |
//! | `play [error_mm] [tension]` | The robot completes the current step. It stays at this step |
//! | `play_to <step id> [error_mm] [tension]` | The robot plays until this step is open. `end`: until the item is finished |
//! | `next`, `skip`, `back`, `finish_row` | The buttons on the bench |
//! | `color <id>` | Selects a colour for the thread, dye, paint or metal of this step |
//! | `tool <id>` | Takes a tool. `data-tool` has the id of the correct one |
//! | `ruler` | Takes the ruler, or puts it away |
//! | `design <id>` | Selects a design to carve or stamp |
//! | `scene <on or off>` | Without the 3D scene, a computer without a graphics card is much faster |
//! | `exercise <id>` | Starts an exercise |
//! | `go <choose, shelf, shop, photo, character, exercises, items, leather or plan>` | Leaves the bench. `photo` needs a finished item |
//! | `pick <item> <leather>` | Selects them on the first screen. Then `go plan` shows their sheets |
//! | `sheet <size>` | Selects a sheet on the page `plan` |
//! | `practice <item> <leather>` | Opens the bench in practice mode. Only with the shop |
//! | `rush` | Starts a round of rush mode. `go rush` opens its screen |
//! | `daily` | Starts the challenge of today |
//! | `aim` | Writes the places for the mouse to `data-aim`. See `aim.rs` |
//! | `screen` | Writes the buttons and the texts of the screen to `data-screen`. See `screen.rs` |
//! | `buy <offer>`, `sell` | The buttons of the shop and of the result. See `trade::tool_offer` |
//! | `free <on or off>` | Goes to free mode, or back to the normal game |
//! | `make_order <id>` | Buys the tools that are missing, then starts or continues the order. `data-orders` has all of them |
//! | `order <id>` | Opens the card of this order |

use bevy::prelude::*;
use craft::Gesture;
use craft::ecs::{Bench, CraftInput};
use craft::robot::{self, Player};
use game_ui::amount::SheetPick;
use game_ui::nav::OpenOrder;
use game_ui::view::Choice;
use game_ui::{Panel, Place, Screens, UiAction};
use leather_core::ecs::BenchSet;

use crate::aim::aim;
use crate::flow::FlowSet;
use crate::probe::{read_body_attribute, remove_body_attribute, set_body_attributes};
use crate::screen::read_screen;

/// A step that needs more passes than this has an error.
const MAX_PASSES: usize = 100;

pub struct TestHookPlugin;

impl Plugin for TestHookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Robot>()
            .init_resource::<NoScene>()
            .add_message::<Command>()
            .add_message::<AimNow>()
            .add_message::<ReadScreen>()
            .add_systems(
                Update,
                (
                    (read_page.run_if(is_test), act).chain().before(FlowSet::Act),
                    aim.pipe(show_aim).run_if(on_message::<AimNow>).after(BenchSet::Input),
                    play.after(FlowSet::Act).before(BenchSet::Record),
                ),
            )
            .add_systems(Last, read_screen.pipe(show_screen).run_if(on_message::<ReadScreen>));
    }
}

#[derive(Message, Clone, Debug, PartialEq)]
pub enum Command {
    Start {
        item: String,
        leather: String,
    },
    /// `until`: the id of a step, or `end`. `None`: only the current step.
    Play {
        until: Option<String>,
        player: Player,
    },
    Do(UiAction),
    Practice {
        item: String,
        leather: String,
    },
    Go(Place),
    Scene(bool),
    /// Selects an item and a leather on the first screen.
    Pick {
        item: String,
        leather: String,
    },
    /// Selects a sheet on the page that plans the leather.
    Sheet(String),
    /// The id of an exercise.
    Exercise(String),
    Order(String),
    ShowOrder(String),
    Aim,
    ReadScreen,
}

#[derive(Message)]
struct AimNow;

#[derive(Message)]
struct ReadScreen;

fn show_screen(In(text): In<String>) {
    set_body_attributes(&[("data-screen", text)]);
}

fn show_aim(In(text): In<String>) {
    set_body_attributes(&[("data-aim", text)]);
}

/// `true`: do not draw the 3D scene.
#[derive(Resource, Default)]
pub struct NoScene(pub bool);

/// The robot that plays now.
#[derive(Resource, Default)]
pub struct Robot(Option<Job>);

struct Job {
    until: Option<String>,
    player: Player,
    passes: usize,
}

impl Robot {
    pub fn is_busy(&self) -> bool {
        self.0.is_some()
    }
}

/// The page sets this attribute before the game starts.
fn is_test(mut known: Local<Option<bool>>) -> bool {
    *known.get_or_insert_with(|| read_body_attribute("data-test").is_some())
}

fn read_page(mut commands: MessageWriter<Command>) {
    let Some(text) = read_body_attribute("data-do") else { return };
    remove_body_attribute("data-do");
    match parse(&text) {
        Some(command) => drop(commands.write(command)),
        None => error!("unknown test command: {text}"),
    }
}

fn parse(text: &str) -> Option<Command> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let player = |words: &[&str]| {
        let number = |i: usize, standard: f32| match words.get(i) {
            Some(word) => word.parse().ok().filter(|n: &f32| n.is_finite()),
            None => Some(standard),
        };
        Some(Player { error_mm: number(0, 0.0)?, tension: number(1, 1.0)? })
    };
    Some(match words[..] {
        ["start", item, leather] => Command::Start { item: item.into(), leather: leather.into() },
        ["play", ref rest @ ..] => Command::Play { until: None, player: player(rest)? },
        ["play_to", step, ref rest @ ..] => {
            Command::Play { until: Some(step.into()), player: player(rest)? }
        }
        ["scene", "on"] => Command::Scene(true),
        ["scene", "off"] => Command::Scene(false),
        ["aim"] => Command::Aim,
        ["screen"] => Command::ReadScreen,
        ["next"] => Command::Do(UiAction::NextStep),
        ["skip"] => Command::Do(UiAction::SkipStep),
        ["color", id] => Command::Do(UiAction::SelectColor(id.into())),
        ["tool", id] => Command::Do(UiAction::TakeTool(id.into())),
        ["design", id] => Command::Do(UiAction::SelectDesign(id.into())),
        ["rush"] => Command::Do(UiAction::StartRush),
        ["daily"] => Command::Do(UiAction::StartDaily),
        ["go", "rush"] => Command::Go(Place::Rush),
        ["ruler"] => Command::Do(UiAction::UseRuler),
        ["back"] => Command::Do(UiAction::StepBack),
        ["finish_row"] => Command::Do(UiAction::FinishRow),
        ["go", "choose"] => Command::Go(Place::Choose),
        ["go", "shelf"] => Command::Go(Place::Shelf),
        ["go", "shop"] => Command::Go(Place::Shop),
        ["go", "plan"] => Command::Go(Place::Plan),
        ["pick", item, leather] => Command::Pick { item: item.into(), leather: leather.into() },
        ["sheet", size] => Command::Sheet(size.into()),
        ["go", "items"] => Command::Go(Place::Items),
        ["practice", item, leather] => {
            Command::Practice { item: item.into(), leather: leather.into() }
        }
        ["make_order", id] => Command::Order(id.into()),
        ["order", id] => Command::ShowOrder(id.into()),
        ["buy", offer] => Command::Do(UiAction::Buy(offer.into())),
        ["free", "on"] => Command::Do(UiAction::SetFreeMode(true)),
        ["free", "off"] => Command::Do(UiAction::SetFreeMode(false)),
        ["sell"] => Command::Do(UiAction::Sell),
        ["go", "photo"] => Command::Go(Place::Photo),
        ["go", "character"] => Command::Go(Place::Character),
        ["go", "exercises"] => Command::Go(Place::Exercises),
        ["go", "leather"] => Command::Go(Place::Leather),
        ["exercise", id] => Command::Exercise(id.into()),
        _ => return None,
    })
}

fn act(
    mut commands: MessageReader<Command>,
    mut robot: ResMut<Robot>,
    mut screens: ResMut<Screens>,
    mut no_scene: ResMut<NoScene>,
    (mut choice, mut sheet): (ResMut<Choice>, ResMut<SheetPick>),
    mut open_order: ResMut<OpenOrder>,
    mut actions: MessageWriter<UiAction>,
    (mut aim_now, mut read_screen): (MessageWriter<AimNow>, MessageWriter<ReadScreen>),
) {
    for command in commands.read().cloned() {
        match command {
            Command::Start { item, leather } => {
                screens.go(Place::Bench);
                actions.write(UiAction::Start { item, leather });
            }
            Command::Practice { item, leather } => {
                screens.go(Place::Bench);
                actions.write(UiAction::StartPractice { item, leather });
            }
            Command::Play { until, player } => robot.0 = Some(Job { until, player, passes: 0 }),
            Command::Do(action) => drop(actions.write(action)),
            Command::Go(place) => screens.go(place),
            Command::Pick { item, leather } => {
                *choice = Choice { item: Some(item), leather: Some(leather) };
            }
            Command::Sheet(size) => sheet.pick(size),
            Command::Scene(on) => no_scene.0 = !on,
            Command::Aim => drop(aim_now.write(AimNow)),
            Command::ReadScreen => drop(read_screen.write(ReadScreen)),
            Command::Exercise(id) => {
                screens.go(Place::Bench);
                actions.write(UiAction::StartExercise(id));
            }
            Command::Order(id) => {
                screens.go(Place::Bench);
                actions.write(UiAction::MakeOrder(id));
            }
            Command::ShowOrder(id) => {
                open_order.0 = Some(id);
                screens.open(Panel::Order);
            }
        }
    }
}

/// One pass over the work in each frame.
fn play(
    mut robot: ResMut<Robot>,
    bench: Option<Res<Bench>>,
    mut inputs: MessageWriter<CraftInput>,
) {
    let Some(job) = &mut robot.0 else { return };
    let work = bench.as_ref().map(|b| &b.0);
    let Some((work, step)) = work.and_then(|w| Some((w, w.step()?))) else {
        robot.0 = None;
        return;
    };
    let comes = |until: &String| {
        *until == "end"
            || work.job().steps().skip_while(|s| s.id != step.id).any(|s| s.id == *until)
    };
    if !job.until.as_ref().is_none_or(comes) {
        error!("this step does not come: {:?}", job.until);
        robot.0 = None;
        return;
    }
    let complete = work.progress() >= 1.0;
    if job.until.as_ref().map_or(complete, |until| *until == step.id) {
        robot.0 = None;
    } else if complete {
        job.passes = 0;
        inputs.write(CraftInput(Gesture::NextStep));
    } else if job.passes == MAX_PASSES {
        error!("the robot cannot complete the step {}", step.id);
        robot.0 = None;
    } else {
        job.passes += 1;
        inputs.write_batch(robot::gestures(work, &job.player).into_iter().map(CraftInput));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commands_can_be_read() {
        let start = Command::Start { item: "key_fob".into(), leather: "veg_tan".into() };
        assert_eq!(parse("start key_fob veg_tan"), Some(start));
        assert_eq!(parse("play"), Some(Command::Play { until: None, player: Player::PERFECT }));
        let player = Player { error_mm: 0.5, tension: 1.2 };
        let until = Some("punch_rim".into());
        assert_eq!(parse(" play_to punch_rim 0.5 1.2 "), Some(Command::Play { until, player }));
        assert_eq!(parse("next"), Some(Command::Do(UiAction::NextStep)));
        assert_eq!(parse("scene off"), Some(Command::Scene(false)));
        assert_eq!(parse("go shelf"), Some(Command::Go(Place::Shelf)));
        let exercise = Command::Exercise("practice_holes".into());
        assert_eq!(parse("exercise practice_holes"), Some(exercise));
    }

    #[test]
    fn a_wrong_command_is_not_used() {
        for text in ["", "start key_fob", "play fast", "play NaN", "go moon", "next step"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
