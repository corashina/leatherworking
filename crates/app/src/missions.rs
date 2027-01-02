//! An order is a small mission: the customer stands beside the bench, looks at the work and smiles
//! when the player reaches the goal. A goal is one kind of wish. The rules are in `shop::Goal`.
//!
//! A customer says only good things. A goal that is not possible now has no line.

use bevy::prelude::*;
use craft::ecs::{Bench, Gained, LiveScore};
use craft::{Gain, ItemWork, Run};
use game_ui::guide::{CustomerSays, CustomerView};
use game_ui::view::{Bust, Face, Stages};
use leather_core::ecs::{BenchSet, Burst, Impact, ImpactSet, Tier, ToolPose, to_world};
use leather_data::{ColorUse, StepKind, catalog as data};
use shop::ecs::Save;
use shop::{Answer, CleanWork, Details, Feats, Goal, Order, customers};

use crate::orders::{color_text, design_text, plain_wishes};
use crate::pictures::read_picture;
use crate::trade::Trade;

pub struct MissionsPlugin;

impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Faces>()
            .add_systems(Update, follow.after(BenchSet::Record).in_set(ImpactSet));
    }
}

/// The pictures of all customers, in the order of `customers.json`.
#[derive(Resource)]
pub struct Faces {
    faces: Handle<Image>,
    busts: Handle<Image>,
}

const FACES: &[u8] = include_bytes!("../pictures/customers.webp");
const BUSTS: &[u8] = include_bytes!("../pictures/busts.webp");

impl FromWorld for Faces {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self { faces: images.add(read_picture(FACES)), busts: images.add(read_picture(BUSTS)) }
    }
}

impl Faces {
    pub fn get(&self, customer: &str) -> Option<Face> {
        let column = customers().index(customer)?;
        Some(Face { image: self.faces.clone(), column })
    }

    pub fn bust(&self, customer: &str) -> Option<Bust> {
        let number = customers().index(customer)?;
        Some(Bust { image: self.busts.clone(), number })
    }
}

/// What the live score knows about the item, for the goals of the customers.
pub fn feats(run: &Run) -> Feats {
    let clean = |kind: &StepKind| match kind {
        StepKind::Cut => Some(CleanWork::Cut),
        StepKind::Stitch => Some(CleanWork::Stitches),
        _ => None,
    };
    Feats {
        row: run.best_combo,
        perfect: run.grades[craft::Grade::Perfect as usize],
        clean: run.clean.iter().filter_map(clean).collect(),
    }
}

/// For example `20 in a row`. `met`: the item is finished, so a riddle has its answer.
pub fn goal_text(goal: &Goal, met: Option<bool>) -> String {
    let only = |work: &str| format!("{work} with only Great and Perfect");
    match goal {
        Goal::Row(count) => format!("{count} in a row"),
        Goal::Perfect(count) => format!("{count} times Perfect"),
        Goal::Clean(CleanWork::Cut) => only("Cut"),
        Goal::Clean(CleanWork::Stitches) => only("Stitch"),
        Goal::Surprise(what) => surprise_text(*what),
        Goal::Riddle(answer) => {
            let riddle = goal.riddle().unwrap_or_default();
            match met {
                None => format!("{}? {riddle}", riddle_word(answer)),
                Some(true) => format!("{riddle} {}!", answer_text(answer)),
                Some(false) => format!("{riddle} {}.", answer_text(answer)),
            }
        }
    }
}

/// What the player must find.
fn riddle_word(answer: &Answer) -> &'static str {
    match answer {
        Answer::Color(ColorUse::Dye, _) => "Which dye",
        Answer::Color(ColorUse::Thread, _) => "Which thread",
        Answer::Color(ColorUse::Edge, _) => "Which edge paint",
        Answer::Color(ColorUse::Metal, _) => "Which metal",
        Answer::Design(_) => "Which design",
    }
}

fn answer_text(answer: &Answer) -> String {
    match answer {
        Answer::Color(what, id) => color_text(*what, id),
        Answer::Design(id) => design_text(id),
    }
}

fn surprise_text(what: ColorUse) -> String {
    let usual = data().colors_for(what).first().map_or("", |color| color.name.as_str());
    match what {
        ColorUse::Metal => "Select a colour for the metal".into(),
        _ => {
            let work = match what {
                ColorUse::Dye => "dye",
                ColorUse::Thread => "thread",
                _ => "edge paint",
            };
            format!("Any {work}, but not {}", usual.to_lowercase())
        }
    }
}

/// The line for the step where the player selects what the customer wants to see.
/// `what` is `None` at a step with a design.
pub fn choice_line(order: &Order, what: Option<ColorUse>) -> Option<String> {
    let name = &order.customer()?.name;
    match (order.goal()?, what) {
        (Goal::Surprise(wanted), Some(what)) if *wanted == what => {
            Some(format!("{name}: \"Surprise me!\""))
        }
        (goal @ Goal::Riddle(Answer::Color(wanted, _)), Some(what)) if *wanted == what => {
            Some(format!("{name}: \"{}\"", goal.riddle()?))
        }
        (goal @ Goal::Riddle(Answer::Design(_)), None) => {
            Some(format!("{name}: \"{}\"", goal.riddle()?))
        }
        _ => None,
    }
}

/// The number until now, the number to reach, and the words after it. A riddle stays open until
/// the customer has the item.
fn progress(goal: &Goal, run: &Run, work: &ItemWork) -> (u32, u32, bool) {
    let details = || {
        let color = |what| Some((what, work.color(what)?.to_owned()));
        let colors = ColorUse::ALL.into_iter().filter_map(color).collect();
        Details { colors, feats: feats(run), ..default() }
    };
    match goal {
        // The best row counts, but the player must see the row of now grow.
        Goal::Row(all) if run.best_combo < *all => (run.combo, *all, false),
        Goal::Row(all) => (*all, *all, true),
        Goal::Perfect(all) => {
            let done = run.grades[craft::Grade::Perfect as usize];
            (done, *all, done >= *all)
        }
        Goal::Clean(_) | Goal::Surprise(_) => (0, 0, goal.is_met(&details())),
        Goal::Riddle(_) => (0, 0, false),
    }
}

/// The player selected an answer, and the work with it started.
fn has_answered(goal: &Goal, work: &ItemWork) -> bool {
    match goal {
        Goal::Riddle(Answer::Color(what, _)) => work.color(*what).is_some(),
        Goal::Riddle(Answer::Design(_)) => !work.decorations().is_empty(),
        _ => false,
    }
}

/// A combo with this multiplier gets a line.
const CHEER_FROM: u32 = 3;
/// The time between two lines. The bonus goal does not wait.
const QUIET_SECONDS: f32 = 14.0;

/// What the customer already said about the item on the bench.
#[derive(Default)]
pub struct Talk {
    /// The order, the item and its leather.
    about: Option<(u32, String)>,
    /// Seconds since the last line.
    quiet: f32,
    cheers: usize,
    /// The highest multiplier that got a line.
    multiplier: u32,
    met: bool,
    answered: bool,
}

/// Fills the card of the customer, and lets the customer talk.
#[expect(clippy::too_many_arguments, reason = "the customer looks at all of the work")]
fn follow(
    time: Res<Time>,
    bench: Option<Res<Bench>>,
    save: Res<Save>,
    stages: Res<Stages>,
    live: Res<LiveScore>,
    faces: Res<Faces>,
    pose: Res<ToolPose>,
    trade: Trade,
    mut gained: MessageReader<Gained>,
    mut view: ResMut<CustomerView>,
    mut says: MessageWriter<CustomerSays>,
    mut impacts: MessageWriter<Impact>,
    mut talk: Local<Talk>,
) {
    let work = bench.as_ref().map(|bench| &bench.0).filter(|_| stages.orders && !live.chain);
    let order = work.and_then(|work| {
        let order = trade.order_of(&save.0, work)?;
        Some((work, order, order.customer()?, order.goal()))
    });
    let Some((work, order, customer, goal)) = order else {
        gained.clear();
        view.set_if_neq(CustomerView::default());
        *talk = Talk::default();
        return;
    };
    talk.quiet += time.delta_secs();
    let is_new =
        talk.about.as_ref().is_none_or(|(id, item)| (*id, &**item) != (order.id, work.item()));
    if !(is_new || live.is_changed() || bench.as_ref().is_some_and(|bench| bench.is_changed())) {
        gained.clear();
        return;
    }
    let (done, all, met) = goal.map_or((0, 0, false), |goal| progress(goal, &live.run, work));
    view.set_if_neq(CustomerView {
        on: work.step().is_some(),
        name: customer.name.clone(),
        face: faces.get(&customer.id),
        wishes: plain_wishes(&trade.catalog.0, order),
        goal: goal.map_or(String::new(), |goal| goal_text(goal, None)),
        done,
        all,
        met,
    });
    let answered = goal.is_some_and(|goal| has_answered(goal, work));
    let mut say = |talk: &mut Talk, text: &str, happy: bool| {
        says.write(CustomerSays { text: text.into(), happy });
        talk.quiet = 0.0;
    };
    let lines = &customer.lines;
    if is_new {
        // After a load, the customer does not say old things again.
        let about = Some((order.id, work.item().to_owned()));
        *talk = Talk { about, met, answered, ..default() };
        say(&mut talk, &lines.hello, false);
        gained.clear();
        return;
    }
    // `Go back` can take the colour away.
    let (now_met, now_answered) = (met && !talk.met, answered && !talk.answered);
    (talk.met, talk.answered) = (met, answered);
    let mut good_work = false;
    for Gained(gain) in gained.read() {
        match gain {
            Gain::Beat(beat) if beat.ended > 0 => talk.multiplier = 0,
            Gain::Beat(beat) if !beat.auto && beat.multiplier > talk.multiplier => {
                talk.multiplier = beat.multiplier;
                good_work |= beat.multiplier >= CHEER_FROM;
            }
            Gain::Clear(clear) => good_work |= clear.clean,
            Gain::Beat(_) => {}
        }
    }
    if now_met {
        say(&mut talk, &lines.happy, true);
        let piece = work.active_piece().and_then(|piece| work.job().piece(piece));
        let height = piece.map_or(0.0, |piece| work.job().thickness_mm(piece));
        let place = to_world(pose.at, height);
        impacts.write(Impact::new(Tier::Medium).at(place).burst(Burst::Gold).note(14));
    } else if now_answered {
        say(&mut talk, "Is that your answer? We will see!", false);
    } else if good_work && talk.quiet > QUIET_SECONDS && !lines.cheer.is_empty() {
        let line = &lines.cheer[talk.cheers % lines.cheer.len()];
        talk.cheers += 1;
        say(&mut talk, line, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_customer_has_two_faces() {
        let picture = read_picture(FACES);
        let count = customers().customers.len() as f32;
        assert_eq!(picture.size_f32(), Vec2::new(count, 2.0) * Face::SIZE);
        let rows = customers().customers.len().div_ceil(Bust::COLUMNS) * 2;
        let size = Vec2::new(Bust::COLUMNS as f32, rows as f32) * Bust::SIZE;
        assert_eq!(read_picture(BUSTS).size_f32(), size);
    }

    #[test]
    fn a_riddle_keeps_its_answer_until_the_end() {
        for what in ColorUse::ALL {
            for color in &data().colors_for(what)[1..] {
                let goal = Goal::Riddle(Answer::Color(what, color.id.clone()));
                let text = |met| goal_text(&goal, met).to_lowercase();
                let name = color.name.to_lowercase();
                assert!(!text(None).contains(&name), "{}", text(None));
                assert!(text(Some(false)).contains(&name) && text(Some(true)).contains(&name));
            }
        }
        for design in leather_data::DESIGNS {
            let goal = Goal::Riddle(Answer::Design(design.id.into()));
            let text = goal_text(&goal, None).to_lowercase();
            assert!(!text.contains(&design.name.to_lowercase()), "{text}");
        }
    }
}
