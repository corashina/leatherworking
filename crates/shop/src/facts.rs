use leather_data::shape::bounds;
use leather_data::{ColorUse, DESIGNS, Item, Job, Material, StepKind};

use crate::catalog::{Facts, ItemFacts, LeatherNeeds, SizeMm};
use crate::goals::CleanWork;
use crate::orders::WorkPart;

impl Facts {
    /// Takes what the shop needs from the item data. A thin inner layer of a second leather is free.
    pub fn from_data(data: &leather_data::Catalog) -> Self {
        Self {
            items: data
                .items
                .iter()
                .map(|item| (item.id.clone(), item_facts(data, item)))
                .collect(),
            leathers: data.leathers.iter().map(|l| (l.id.clone(), l.tier)).collect(),
        }
    }
}

fn item_facts(data: &leather_data::Catalog, item: &Item) -> ItemFacts {
    let mut facts = ItemFacts { tier: item.tier, ..Default::default() };
    for suits in &item.leathers {
        // The item lists this leather, so there is always a job.
        let Ok(job) = data.job(&item.id, &suits.leather) else { continue };
        let needs = LeatherNeeds {
            pieces_mm: pieces(&job),
            tools: tools(&job, false),
            letters: job.steps().any(|step| step.action.stamps_letters()),
            parts: work_parts(&job),
            colors: color_uses(&job),
            designs: designs(&job),
            clean: clean_work(&job),
        };
        facts.leathers.insert(suits.leather.clone(), needs);
        facts.optional_tools.extend(tools(&job, true));
    }
    facts.optional_tools.sort();
    facts.optional_tools.dedup();
    facts
}

/// The size of each shape to cut from the selected leather.
fn pieces(job: &Job) -> Vec<SizeMm> {
    let main = job.pieces().filter(|piece| matches!(piece.material, Material::Main(_)));
    main.flat_map(|piece| {
        let (low, high) = bounds(job.cut_outline(piece));
        let count = if piece.mirrored_copy { 2 } else { 1 };
        std::iter::repeat_n([high.x - low.x, high.y - low.y], count)
    })
    .collect()
}

/// The parts of the work that this item always has.
fn work_parts(job: &Job) -> Vec<WorkPart> {
    use StepKind::*;
    let has = |kinds: &[StepKind]| {
        job.steps().any(|step| !step.optional && kinds.contains(&step.action.kind()))
    };
    let stitches = has(&[Stitch]).then_some(WorkPart::Stitches);
    stitches.into_iter().chain(has(&[Sand, Bevel, FinishEdge]).then_some(WorkPart::Edges)).collect()
}

/// The work that this item always has. Clean holes are too difficult for a bonus.
fn clean_work(job: &Job) -> Vec<CleanWork> {
    let has = |kind| job.steps().any(|step| !step.optional && step.action.kind() == kind);
    let all = [(StepKind::Cut, CleanWork::Cut), (StepKind::Stitch, CleanWork::Stitches)];
    all.into_iter().filter(|(kind, _)| has(*kind)).map(|(_, work)| work).collect()
}

fn color_uses(job: &Job) -> Vec<ColorUse> {
    let has = |what: &ColorUse| job.steps().any(|s| job.color_use(&s.action) == Some(*what));
    ColorUse::ALL.into_iter().filter(has).collect()
}

/// The designs that are not too large for the item. Many leathers cannot have a design.
fn designs(job: &Job) -> Vec<String> {
    let spaces: Vec<_> = job.steps().filter_map(|step| job.space(&step.action)).collect();
    let fits = DESIGNS.iter().filter(|design| spaces.iter().any(|space| design.fits(space)));
    fits.map(|design| design.id.to_owned()).collect()
}

/// The tools of all optional steps, or of all other steps. Each tool is in the list one time.
fn tools(job: &Job, optional: bool) -> Vec<String> {
    let steps = || job.steps().filter(|step| step.optional == optional);
    let mut tools: Vec<_> = steps().flat_map(|step| step.tools.iter().cloned()).collect();
    // The player selects the design at the bench, so its tools are not in the step.
    if steps().any(|step| step.action.kind() == StepKind::Decorate) {
        tools.extend(DESIGNS.iter().flat_map(|design| design.tools()).map(String::from));
    }
    tools.sort();
    tools.dedup();
    tools
}
