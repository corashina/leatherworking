//! Checks that the data files agree with each other and with real work.

use std::collections::{BTreeMap, BTreeSet};

use leather_core::{Point, distance_to_path, path_length, polygon_contains};

use crate::model::*;
use crate::shape::{bounds, crosses_itself};
use crate::{Catalog, DESIGNS, Job};

/// A round hole needs this much leather around it.
const HOLE_MARGIN_MM: f32 = 2.0;
/// A stitch needs this much leather between it and the edge.
const STITCH_MARGIN_MM: f32 = 1.5;
/// Two lines of one seam can differ this much in length. A curve can take up a small difference.
const EASE_LIMIT: f32 = 0.08;
const MAX_WORDS: usize = 20;

/// Gives one line for each problem. No line means that the data is correct.
pub fn problems(c: &Catalog) -> Vec<String> {
    let mut out = Vec::new();
    ids("leather", c.leathers.iter().map(|x| &x.id), &mut out);
    ids("tool", c.tools.iter().map(|x| &x.id), &mut out);
    ids("hardware", c.hardware.iter().map(|x| &x.id), &mut out);
    let exercises = || c.exercises.iter().chain(&c.rush).map(|x| &x.item);
    ids("item", c.items.iter().chain(exercises()).map(|x| &x.id), &mut out);
    for kind in StepKind::ALL {
        match c.help.get(&kind) {
            None => out.push(format!("help: {kind:?} is missing")),
            Some(h) => {
                for text in [&h.what, &h.why, &h.mistake, &h.too_early] {
                    language(&format!("help {kind:?}"), text, &mut out);
                }
            }
        }
    }
    for what in ColorUse::ALL {
        let colors = c.colors_for(what);
        ids("color", colors.iter().map(|x| &x.id), &mut out);
        // Only a metal can keep its own colour.
        if colors.is_empty() || (what != ColorUse::Metal && colors.iter().any(|x| x.rgb.is_none()))
        {
            out.push(format!("{what:?} has no colour"));
        }
    }
    for l in &c.leathers {
        let at = format!("leather {}", l.id);
        for text in [&l.look, &l.used_for, &l.tip] {
            language(&at, text, &mut out);
        }
        if l.thickness_mm[0] <= 0.0 || l.thickness_mm[0] >= l.thickness_mm[1] || l.edges.is_empty()
        {
            out.push(format!("{at}: bad thickness or no edge"));
        }
        for fact in [Fact::Tan, Fact::Thickness, Fact::Stamp, Fact::Edge, Fact::Look] {
            let sourced = l.sources.iter().any(|s| s.fact == fact);
            if sourced == l.open_facts.contains(&fact) {
                out.push(format!(
                    "{at}: {fact:?} needs a source or a place in open_facts, not both"
                ));
            }
        }
        if l.sources.iter().any(|s| !s.url.starts_with("https://")) {
            out.push(format!("{at}: a source is not an https address"));
        }
    }
    for t in &c.tools {
        for text in [&t.purpose, &t.real_use, &t.mistake] {
            language(&format!("tool {}", t.id), text, &mut out);
        }
        let first =
            c.items.iter().filter(|i| item_tools(i).contains(t.id.as_str())).map(|i| i.tier).min();
        if first.is_some_and(|tier| tier < t.tier) {
            out.push(format!(
                "tool {}: tier {} but an item of tier {first:?} needs it",
                t.id, t.tier
            ));
        }
    }
    for item in c.items.iter().chain(exercises()) {
        let mut own = Vec::new();
        check_item(c, item, &mut own);
        if let Some(exercise) = c.exercise(&item.id) {
            check_exercise(exercise, &mut own);
        }
        own.sort();
        own.dedup();
        out.extend(own.into_iter().map(|p| format!("{}: {p}", item.id)));
    }
    out
}

fn item_tools(item: &Item) -> BTreeSet<&str> {
    item.steps.iter().flat_map(|s| &s.tools).map(String::as_str).collect()
}

fn ids<'a>(what: &str, ids: impl Iterator<Item = &'a String>, out: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    for id in ids {
        let ok = |ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_';
        if id.is_empty() || !id.chars().all(ok) {
            out.push(format!("{what} id {id:?} is not snake_case"));
        }
        if !seen.insert(id) {
            out.push(format!("{what} {id} is there two times"));
        }
    }
}

/// `AGENTS.md`: short sentences.
fn language(at: &str, text: &str, out: &mut Vec<String>) {
    if text.trim().is_empty() || !text.trim_end().ends_with(['.', '?', '!']) {
        out.push(format!("{at}: this text is not a full sentence: {text:?}"));
    }
    for sentence in text.split_inclusive(['.', '?', '!']).flat_map(|s| s.split(". ")) {
        if sentence.split_whitespace().count() > MAX_WORDS {
            out.push(format!("{at}: more than {MAX_WORDS} words: {sentence:?}"));
        }
    }
}

fn check_item(c: &Catalog, item: &Item, out: &mut Vec<String>) {
    language("about", &item.about, out);
    language("new_skill", &item.new_skill, out);
    for note in item.steps.iter().filter_map(|s| s.note.as_ref()) {
        language("note", note, out);
    }

    let mut named = BTreeMap::new();
    let suitable = item.leathers.iter().map(|s| &s.leather);
    for id in suitable.chain(item.unsuitable.iter().flat_map(|u| &u.leathers)) {
        *named.entry(id.as_str()).or_insert(0) += 1;
    }
    for l in &c.leathers {
        match named.remove(l.id.as_str()) {
            Some(1) => {}
            Some(_) => out.push(format!("leather {} is named more than one time", l.id)),
            // The game selects the scrap.
            None if c.exercise(&item.id).is_some() => {}
            None => out.push(format!("leather {} is not named", l.id)),
        }
    }
    out.extend(named.keys().map(|id| format!("leather {id} does not exist")));
    for u in &item.unsuitable {
        language("unsuitable", &u.why, out);
    }
    for p in &item.pockets {
        if let Some([w, h]) = p.holds.size_mm()
            && (p.inside_mm[0] < w + 1.0 || p.inside_mm[1] < h * 0.5)
        {
            out.push(format!("pocket {}: the {:?} does not fit", p.name, p.holds));
        }
    }
    for piece in &item.pieces {
        check_piece(piece, out);
        if let Material::Leather { id, .. } = &piece.material
            && c.leather(id).is_none()
        {
            out.push(format!("piece {}: leather {id} does not exist", piece.id));
        }
    }
    for suits in &item.leathers {
        if let Ok(job) = c.job(&item.id, &suits.leather) {
            let mut own = Vec::new();
            check_job(c, &job, &mut own);
            out.extend(own.into_iter().map(|p| format!("[{}] {p}", suits.leather)));
        }
    }
}

/// The player does the last steps.
fn check_exercise(exercise: &Exercise, out: &mut Vec<String>) {
    language("goal", &exercise.goal, out);
    let steps = &exercise.item.steps;
    let first = steps.len().saturating_sub(exercise.practise.len());
    let last = steps[first..].iter().map(|s| &s.id);
    if exercise.practise.is_empty() || !last.eq(&exercise.practise) {
        out.push("`practise` must name the last steps".into());
    }
}

fn closed(points: &[Point]) -> Vec<Point> {
    points.iter().chain(points.first()).copied().collect()
}

fn check_piece(piece: &Piece, out: &mut Vec<String>) {
    let at = format!("piece {}", piece.id);
    let outline = &piece.outline.0;
    let edge = closed(outline);
    if crosses_itself(outline) {
        out.push(format!("{at}: the outline crosses itself"));
    }
    let (low, high) = bounds(outline);
    let middle = low.lerp(high, 0.5);
    if middle.distance(Point::default()) > 0.06 {
        out.push(format!("{at}: the centre of the box is {middle:?}, not 0,0"));
    }
    if let Some(turned) = &piece.turned_outline {
        if crosses_itself(&turned.0) {
            out.push(format!("{at}: the turned outline crosses itself"));
        }
        if !outline.iter().all(|p| polygon_contains(&turned.0, *p)) {
            out.push(format!("{at}: the turned outline is smaller than the outline"));
        }
        if turned.0.iter().map(|p| distance_to_path(*p, &edge)).fold(0.0, f32::max) < 5.0 {
            out.push(format!("{at}: a turned edge needs 5 mm or more"));
        }
    }
    ids(
        "hole or cutout",
        piece.holes.iter().map(|h| &h.id).chain(piece.cutouts.iter().map(|c| &c.id)),
        out,
    );
    let shapes: Vec<_> = piece.cutouts.iter().map(|cut| (&cut.id, cut.points())).collect();
    for (id, points) in &shapes {
        if points
            .iter()
            .any(|p| !polygon_contains(outline, *p) || distance_to_path(*p, &edge) < 1.9)
        {
            out.push(format!("{at}: cutout {id} is too near to the edge"));
        }
    }
    for hole in &piece.holes {
        let p = point(hole.at);
        let need = hole.mm / 2.0 + HOLE_MARGIN_MM;
        let near = shapes.iter().any(|(_, points)| distance_to_path(p, &closed(points)) < need);
        if !polygon_contains(outline, p) || distance_to_path(p, &edge) < need || near {
            out.push(format!("{at}: hole {} is too near to the edge", hole.id));
        }
    }
}

/// Follows all steps of one item in one leather.
fn check_job(c: &Catalog, job: &Job, out: &mut Vec<String>) {
    let (item, suits, leather) = (job.item, job.suits, job.leather);
    // An id can come back with a different `when`, but not in the same leather.
    ids("piece", job.pieces().map(|x| &x.id), out);
    ids("seam", job.seams().map(|x| &x.id), out);
    ids("step", job.steps().map(|x| &x.id), out);
    ids("fold", job.folds().map(|x| &x.id), out);
    ids("fitting", job.fittings().map(|x| &x.id), out);
    if !leather.edges.contains(&suits.edge) {
        out.push(format!("the edge {:?} is not possible in this leather", suits.edge));
    }
    for mm in [suits.outer_mm, suits.inner_mm] {
        if mm < leather.thickness_mm[0] - 0.01 || mm > leather.thickness_mm[1] + 0.01 {
            out.push(format!("{mm} mm is not a work thickness of this leather"));
        }
    }
    if job.piece(&item.base).is_none() {
        out.push(format!("the base piece {} does not exist", item.base));
    }
    let sheet = job.sheet();
    if !(sheet.width_mm > 0.0 && sheet.height_mm > 0.0) {
        out.push("no piece uses the selected leather".into());
    }
    for seam in job.seams() {
        check_seam(job, seam, out);
    }
    Walk::new(c, job, out).run();
}

fn check_seam(job: &Job, seam: &Seam, out: &mut Vec<String>) {
    let at = format!("seam {}", seam.id);
    if seam.lines.is_empty() {
        out.push(format!("{at}: needs a line"));
        return;
    }
    let count = job.hole_count(seam);
    if count < 2 {
        out.push(format!("{at}: only {count} holes"));
    }
    for (i, line) in seam.lines.iter().enumerate() {
        let id = line.piece();
        let (Some(piece), Some(points)) = (job.piece(id), job.line(line)) else {
            out.push(format!("{at}: piece {id} does not exist"));
            continue;
        };
        let edge = closed(&piece.outline.0);
        for hole in job.holes(seam, i) {
            if !polygon_contains(&piece.outline.0, hole.at)
                || distance_to_path(hole.at, &edge) < STITCH_MARGIN_MM - 0.02
            {
                out.push(format!(
                    "{at}: a hole is outside {id} or too near to its edge: {:?}",
                    hole.at
                ));
                break;
            }
        }
        let first = job.line(&seam.lines[0]).unwrap_or_default();
        let (length, first) = (path_length(&points), path_length(&first));
        if (length - first).abs() > first * EASE_LIMIT {
            out.push(format!("{at}: line {i} is {length:.1} mm, but line 0 is {first:.1} mm"));
        }
    }
}

impl Line {
    pub fn piece(&self) -> &str {
        match self {
            Line::AlongEdge(edge) => &edge.piece,
            Line::Free(free) => &free.piece,
        }
    }
}

struct Walk<'a, 'b> {
    c: &'a Catalog,
    job: &'a Job<'a>,
    out: &'b mut Vec<String>,
    chosen: BTreeSet<&'a str>,
    marked: BTreeSet<&'a str>,
    cut: BTreeSet<&'a str>,
    /// The group number of each piece. Glued pieces have the same number.
    group: BTreeMap<&'a str, usize>,
    glued: BTreeSet<&'a str>,
    skived: BTreeSet<&'a str>,
    beveled: BTreeSet<&'a str>,
    finished: BTreeSet<&'a str>,
    line_marked: BTreeSet<&'a str>,
    punched: BTreeSet<&'a str>,
    stitched: BTreeSet<&'a str>,
    secured: BTreeSet<&'a str>,
    folded: BTreeSet<&'a str>,
    holes: BTreeSet<&'a str>,
    fitted: BTreeSet<&'a str>,
    methods: BTreeSet<&'static str>,
}

/// Adds `id` to a list of work that is done. It must be done one time only.
fn once<'a>(done: &mut BTreeSet<&'a str>, id: &'a str, at: &str, out: &mut Vec<String>) {
    if !done.insert(id) {
        out.push(format!("{at}: {id} is done two times"));
    }
}

impl<'a, 'b> Walk<'a, 'b> {
    fn new(c: &'a Catalog, job: &'a Job<'a>, out: &'b mut Vec<String>) -> Self {
        let group = job.pieces().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        macro_rules! empty { ($($f:ident),*) => { Walk { c, job, out, group, $($f: BTreeSet::new()),* } } }
        empty!(
            chosen,
            marked,
            cut,
            glued,
            skived,
            beveled,
            finished,
            line_marked,
            punched,
            stitched,
            secured,
            folded,
            holes,
            fitted,
            methods
        )
    }

    fn say(&mut self, step: &Step, text: String) {
        self.out.push(format!("step {}: {text}", step.id));
    }

    /// A piece must exist in this job and must be cut before other work.
    fn need_cut(&mut self, step: &Step, id: &str) -> Option<&'a Piece> {
        let piece = self.job.piece(id);
        if piece.is_none() {
            self.say(step, format!("piece {id} does not exist in this leather"));
        } else if !self.cut.contains(id) {
            self.say(step, format!("piece {id} is not cut"));
        }
        piece
    }

    fn need_edges(&mut self, step: &'a Step, edges: &'a [EdgeSpan]) {
        if edges.is_empty() {
            self.say(step, "no edges".into());
        }
        for edge in edges {
            let Some(piece) = self.need_cut(step, &edge.piece) else { continue };
            if edge.from.is_some() != edge.to.is_some() {
                self.say(step, "an edge needs both `from` and `to`".into());
            }
            if let Some(id) = &edge.cutout
                && (edge.from.is_some() || !piece.cutouts.iter().any(|c| c.id == *id))
            {
                self.say(step, format!("{} has no cutout {id}, or the edge has `from`", piece.id));
            }
            for p in [edge.from, edge.to].into_iter().flatten() {
                if distance_to_path(point(p), &closed(&piece.outline.0)) > 6.0 {
                    self.say(step, format!("{p:?} is not on the edge of {}", piece.id));
                }
            }
        }
    }

    fn join(&mut self, ids: &[&'a str]) {
        let Some(first) = ids.first().and_then(|id| self.group.get(id)).copied() else { return };
        let old: Vec<usize> = ids.iter().filter_map(|id| self.group.get(id)).copied().collect();
        self.group.values_mut().filter(|g| old.contains(g)).for_each(|g| *g = first);
        self.glued.extend(ids);
    }

    fn need_seams(&mut self, step: &Step, seams: &'a [String]) -> Vec<&'a Seam> {
        if seams.is_empty() {
            self.say(step, "no seams".into());
        }
        let mut found = Vec::new();
        for id in seams {
            match self.job.seam(id) {
                Some(seam) => found.push(seam),
                None => self.say(step, format!("seam {id} does not exist in this leather")),
            }
        }
        for seam in &found {
            for id in
                seam.lines.iter().map(|l| l.piece()).chain(seam.layers.iter().map(String::as_str))
            {
                self.need_cut(step, id);
            }
        }
        found
    }

    fn run(mut self) {
        let steps: Vec<&'a Step> = self.job.steps().collect();
        for piece in self.job.pieces().filter(|p| p.ready_cut) {
            self.chosen.insert(&piece.id);
            self.marked.insert(&piece.id);
            self.cut.insert(&piece.id);
        }
        for (i, step) in steps.iter().enumerate() {
            if let Some(needs) = &step.needs
                && !steps[..i].iter().any(|s| s.id == *needs && s.optional)
            {
                self.say(step, format!("{needs} is not an optional step before this step"));
            }
            self.step(step);
        }
        if steps.first().is_none_or(|s| s.action.kind() != StepKind::ChooseLeather) {
            self.out.push("the first step must be choose_leather".into());
        }
        // An exercise stops after its technique.
        if self.c.exercise(&self.job.item.id).is_some() {
            return;
        }
        let mut missing = Vec::new();
        let mut all = |what: &str, done: &BTreeSet<&str>, ids: Vec<&str>| {
            missing.extend(
                ids.iter().filter(|id| !done.contains(*id)).map(|id| format!("{id} is not {what}")),
            );
        };
        let pieces = || self.job.pieces().map(|p| p.id.as_str()).collect::<Vec<_>>();
        all("chosen", &self.chosen, pieces());
        all("marked", &self.marked, pieces());
        all("cut", &self.cut, pieces());
        let seams = || self.job.seams().map(|s| s.id.as_str()).collect::<Vec<_>>();
        all("stitched", &self.stitched, seams());
        all("secured", &self.secured, seams());
        all("folded", &self.folded, self.job.folds().map(|f| f.id.as_str()).collect());
        all("set", &self.fitted, self.job.fittings().map(|f| f.id.as_str()).collect());
        self.out.extend(missing);
        for piece in self.job.pieces() {
            for hole in &piece.holes {
                let id = format!("{}.{}", piece.id, hole.id);
                if !self.holes.contains(id.as_str()) {
                    self.out.push(format!("hole {id} is not punched"));
                }
            }
        }
        let edge = self.job.suits.edge;
        if edge != Edge::Raw && !self.methods.contains(format!("{edge:?}").as_str()) {
            self.out.push(format!("no step finishes an edge with {edge:?}"));
        }
    }

    fn step(&mut self, step: &'a Step) {
        for id in &step.tools {
            match self.c.tool(id) {
                None => self.say(step, format!("tool {id} does not exist")),
                Some(t) if t.stage > self.job.item.stage => {
                    self.say(step, format!("tool {id} comes in stage {}", t.stage));
                }
                Some(t) if t.tier > self.job.item.tier => {
                    self.say(step, format!("tool {id} comes in tier {}", t.tier));
                }
                _ => {}
            }
        }
        let by_hand = matches!(
            step.action.kind(),
            StepKind::ChooseLeather
                | StepKind::Fold
                | StepKind::Braid
                | StepKind::TurnOut
                | StepKind::JoinPanel
                | StepKind::SetHardware
        );
        if step.tools.is_empty() && !by_hand {
            self.say(step, "no tool".into());
        }
        if step.optional
            && !matches!(
                step.action.kind(),
                StepKind::Stamp | StepKind::Decorate | StepKind::Dye | StepKind::Skive
            )
        {
            self.say(step, "only stamp, decorate, dye and skive can be optional".into());
        }
        let at = format!("step {}", step.id);
        match &step.action {
            Action::ChooseLeather { pieces } => {
                pieces.iter().for_each(|id| once(&mut self.chosen, id, &at, self.out));
                self.exist(step, pieces);
            }
            Action::Mark { pieces } => {
                self.exist(step, pieces);
                for id in pieces {
                    if !self.chosen.contains(id.as_str()) {
                        self.say(step, format!("{id} has no leather yet"));
                    }
                    once(&mut self.marked, id, &at, self.out);
                }
            }
            Action::Cut { pieces } => {
                self.exist(step, pieces);
                for id in pieces {
                    if !self.marked.contains(id.as_str()) {
                        self.say(step, format!("{id} is not marked"));
                    }
                    once(&mut self.cut, id, &at, self.out);
                }
            }
            Action::Skive { edges, width_mm, to_mm } => {
                self.need_edges(step, edges);
                for edge in edges {
                    let thick =
                        self.job.piece(&edge.piece).map_or(0.0, |p| self.job.thickness_mm(p));
                    if *to_mm >= thick || *to_mm < 0.2 || *width_mm < 3.0 {
                        self.say(
                            step,
                            format!("{} is {thick} mm. {to_mm} mm is not possible", edge.piece),
                        );
                    }
                    self.skived.insert(&edge.piece);
                }
            }
            Action::Stamp { piece: id, at, area_mm, .. } => {
                let Some(piece) = self.need_cut(step, id) else { return };
                let stamp = match &piece.material {
                    Material::Main(_) => self.job.leather.stamp,
                    Material::Leather { id, .. } => {
                        self.c.leather(id).map_or(Stamp::No, |l| l.stamp)
                    }
                    Material::Fabric { .. } => Stamp::No,
                };
                if stamp == Stamp::No {
                    self.say(step, format!("{id} cannot be stamped"));
                }
                if self.glued.contains(id.as_str()) {
                    self.say(step, format!("stamp {id} before you glue it"));
                }
                for (sx, sy) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    let p = Point { x: at[0] + sx * area_mm[0], y: at[1] + sy * area_mm[1] };
                    if !polygon_contains(&piece.outline.0, p) {
                        self.say(step, "the stamp is not fully on the piece".into());
                        break;
                    }
                }
            }
            Action::Decorate { piece: id, .. } => {
                let Some(piece) = self.need_cut(step, id) else { return };
                if !step.optional {
                    self.say(step, "a design must be optional".into());
                }
                if !matches!(piece.material, Material::Main(_))
                    || self.job.leather.stamp != Stamp::Yes
                {
                    self.say(step, format!("{id} cannot be carved"));
                }
                if self.glued.contains(id.as_str()) {
                    self.say(step, format!("decorate {id} before you glue it"));
                }
                self.check_space(step, piece);
            }
            Action::Dye { pieces, coats } => {
                for id in pieces {
                    self.need_cut(step, id);
                    if self.glued.contains(id.as_str()) {
                        self.say(step, format!("dye {id} before you glue it"));
                    }
                }
                if *coats == 0 {
                    self.say(step, "no coats".into());
                }
            }
            Action::Glue { join, edges, .. } => {
                join.iter().for_each(|id| {
                    self.need_cut(step, id);
                });
                self.need_edges(step, edges);
                if edges.iter().any(|e| !join.contains(&e.piece)) {
                    self.say(step, "a glued edge is not on a piece in `join`".into());
                }
                self.join(&join.iter().map(String::as_str).collect::<Vec<_>>());
            }
            Action::AddLining { piece, lining, .. } => {
                self.need_cut(step, piece);
                self.need_cut(step, lining);
                self.join(&[piece, lining]);
            }
            Action::JoinPanel { panel, to } => {
                self.need_cut(step, panel);
                self.need_cut(step, to);
                self.join(&[panel, to]);
            }
            Action::Fold { fold } => {
                match self.job.folds().find(|f| f.id == *fold) {
                    None => self.say(step, format!("fold {fold} does not exist")),
                    Some(f) => {
                        self.need_cut(step, &f.piece);
                        let outer = |p: &Piece| matches!(p.material, Material::Main(Layer::Outer));
                        if f.angle_deg > 170.0 && self.job.piece(&f.piece).is_some_and(outer) {
                            self.say(step, format!("fold {fold} has the grain on the inside"));
                        }
                    }
                }
                once(&mut self.folded, fold, &at, self.out);
            }
            Action::MarkStitchLine { seams } => {
                for seam in self.need_seams(step, seams) {
                    once(&mut self.line_marked, &seam.id, &at, self.out);
                }
            }
            Action::PunchSeam { seams } => {
                for seam in self.need_seams(step, seams) {
                    if !self.line_marked.contains(seam.id.as_str()) {
                        self.say(step, format!("{} has no stitch line yet", seam.id));
                    }
                    self.check_layers(step, seam);
                    once(&mut self.punched, &seam.id, &at, self.out);
                }
            }
            Action::Stitch { seams } => {
                for seam in self.need_seams(step, seams) {
                    let running = seam.kind == StitchKind::Running;
                    if running == self.punched.contains(seam.id.as_str()) {
                        let holes = if running { "needs no holes" } else { "has no holes yet" };
                        self.say(step, format!("{} {holes}", seam.id));
                    }
                    if running != step.tools.iter().any(|t| t == "glovers_needle") {
                        self.say(
                            step,
                            format!("{}: use a glover's needle only for a running stitch", seam.id),
                        );
                    }
                    once(&mut self.stitched, &seam.id, &at, self.out);
                    let ids: Vec<&'a str> = seam.lines.iter().map(|l| l.piece()).collect();
                    self.join(&ids);
                }
            }
            Action::SecureThread { seams, back_stitches } => {
                for seam in self.need_seams(step, seams) {
                    if !self.stitched.contains(seam.id.as_str()) {
                        self.say(step, format!("{} is not stitched yet", seam.id));
                    }
                    once(&mut self.secured, &seam.id, &at, self.out);
                }
                if *back_stitches < 2 {
                    self.say(step, "the thread needs 2 back stitches".into());
                }
            }
            Action::Sand { edges } => self.need_edges(step, edges),
            Action::Bevel { edges } => {
                self.need_edges(step, edges);
                for edge in edges {
                    if self.finished.contains(edge.piece.as_str()) && edge.from.is_none() {
                        self.say(step, format!("bevel {} before you finish its edge", edge.piece));
                    }
                    let material = self.job.piece(&edge.piece).map(|p| &p.material);
                    let main = matches!(material, Some(Material::Main(_)));
                    let leather = match material {
                        Some(Material::Main(_)) => Some(self.job.leather),
                        Some(Material::Leather { id, .. }) => self.c.leather(id),
                        _ => None,
                    };
                    if leather.is_some_and(|l| l.tan == Tan::Chrome) {
                        self.say(
                            step,
                            format!("{}: do not bevel chrome-tanned leather", edge.piece),
                        );
                    }
                    if main && self.job.suits.edge == Edge::Fold {
                        self.say(step, "a folded edge has no bevel".into());
                    }
                    self.beveled.insert(&edge.piece);
                }
            }
            Action::FinishEdge { edges, method, .. } => {
                self.need_edges(step, edges);
                self.methods.insert(match method {
                    Edge::Burnish => "Burnish",
                    Edge::Paint => "Paint",
                    Edge::Fold => "Fold",
                    Edge::Raw => "Raw",
                    Edge::Bind => "Bind",
                });
                for edge in edges {
                    let Some(piece) = self.job.piece(&edge.piece) else { continue };
                    let possible = match &piece.material {
                        Material::Main(_) => self.job.leather.edges.contains(method),
                        Material::Leather { id, .. } => {
                            self.c.leather(id).is_some_and(|l| l.edges.contains(method))
                        }
                        Material::Fabric { .. } => *method == Edge::Fold,
                    };
                    if !possible {
                        self.say(step, format!("{method:?} is not possible on {}", piece.id));
                    }
                    if *method == Edge::Fold {
                        if piece.turned_outline.is_none() {
                            self.say(step, format!("{} has no turned_outline", piece.id));
                        }
                        let thick = self.job.thickness_mm(piece) > 0.6;
                        if thick && !self.skived.contains(piece.id.as_str()) {
                            self.say(step, format!("skive {} before you fold its edge", piece.id));
                        }
                    }
                    self.finished.insert(&edge.piece);
                }
            }
            Action::PunchRound { holes } => {
                for id in holes {
                    let found = id.split_once('.').and_then(|(piece, hole)| {
                        self.job.piece(piece)?.holes.iter().find(|h| h.id == hole).map(|_| piece)
                    });
                    match found {
                        None => self.say(step, format!("hole {id} does not exist")),
                        Some(piece) => {
                            self.need_cut(step, piece);
                        }
                    }
                    once(&mut self.holes, id, &at, self.out);
                }
            }
            Action::SetHardware { fittings } => {
                fittings.iter().for_each(|id| self.fit(step, id));
            }
            Action::SetZip { fitting, pieces } => {
                pieces.iter().for_each(|id| {
                    self.need_cut(step, id);
                });
                self.fit(step, fitting);
            }
            Action::WetForm { pieces, .. } => {
                for id in pieces {
                    let Some(piece) = self.need_cut(step, id) else { continue };
                    let leather = match &piece.material {
                        Material::Main(_) => Some(self.job.leather),
                        Material::Leather { id, .. } => self.c.leather(id),
                        Material::Fabric { .. } => None,
                    };
                    if !leather.is_some_and(|l| l.reactions.contains(&Reaction::WetForm)) {
                        self.say(step, format!("{id} does not keep a wet shape"));
                    }
                }
            }
            Action::Braid { pieces, strands, .. } => {
                pieces.iter().for_each(|id| {
                    self.need_cut(step, id);
                });
                if *strands < 3 {
                    self.say(step, "a braid needs 3 strands or more".into());
                }
            }
            Action::TurnOut { pieces } | Action::LastShape { pieces } => {
                pieces.iter().for_each(|id| {
                    self.need_cut(step, id);
                });
            }
        }
    }

    /// A design needs free leather. It must stay away from all other work.
    fn check_space(&mut self, step: &Step, piece: &Piece) {
        let Some(space) = self.job.space(&step.action) else { return };
        if DESIGNS.iter().filter(|d| d.fits(&space)).count() < 5 {
            self.say(step, "a player needs five designs or more for this space".into());
        }
        for what in space.used_near(self.job, piece) {
            self.say(step, format!("the space for the design is too near to {what}"));
        }
    }

    fn exist(&mut self, step: &Step, pieces: &[String]) {
        for id in pieces {
            if self.job.piece(id).is_none() {
                self.say(step, format!("piece {id} does not exist in this leather"));
            }
        }
    }

    fn fit(&mut self, step: &Step, id: &'a str) {
        let Some(fitting) = self.job.fittings().find(|f| f.id == id) else {
            return self.say(step, format!("fitting {id} does not exist"));
        };
        let Some(hardware) = self.c.hardware(&fitting.hardware) else {
            return self.say(step, format!("hardware {} does not exist", fitting.hardware));
        };
        if fitting.holes.is_empty() && fitting.on.is_none() {
            self.say(step, format!("fitting {id} needs `holes` or `on`"));
        }
        if let Some(on) = &fitting.on {
            self.need_cut(step, on);
        }
        for hole_id in &fitting.holes {
            let found = hole_id.split_once('.').and_then(|(piece, hole)| {
                let piece = self.job.piece(piece)?;
                Some((piece, piece.holes.iter().find(|h| h.id == hole)?))
            });
            let Some((_, hole)) = found else {
                self.say(step, format!("hole {hole_id} does not exist"));
                continue;
            };
            if !self.holes.contains(hole_id.as_str()) {
                self.say(step, format!("hole {hole_id} is not punched yet"));
            }
            if (hole.mm - hardware.hole_mm).abs() > 0.01 {
                self.say(
                    step,
                    format!(
                        "{hole_id} is {} mm. {} needs {} mm",
                        hole.mm, hardware.id, hardware.hole_mm
                    ),
                );
            }
        }
        let grip = self.job.grip_mm(fitting);
        if !hardware.lengths.is_empty()
            && !fitting.holes.is_empty()
            && hardware.length_for(grip).is_none()
        {
            self.say(step, format!("{id}: {} does not hold {grip:.1} mm of leather", hardware.id));
        }
        let at = format!("step {}", step.id);
        once(&mut self.fitted, id, &at, self.out);
    }

    /// The pieces that a one-line seam goes through must be glued. No other glued piece can be there.
    fn check_layers(&mut self, step: &Step, seam: &'a Seam) {
        if seam.lines.len() != 1 {
            return;
        }
        let id = seam.lines[0].piece();
        let Some(piece) = self.job.piece(id) else { return };
        let group = self.group.get(id).copied();
        for layer in &seam.layers {
            if self.group.get(layer.as_str()).copied() != group {
                self.say(step, format!("{layer} is not glued to {id} yet"));
            }
        }
        let base = &self.job.item.base;
        let place = |p: &Piece| {
            p.place.or_else(|| {
                (p.id == *base).then_some(Place {
                    at: [0.0; 2],
                    turn_deg: 0.0,
                    layer: 0,
                    flipped: false,
                })
            })
        };
        let Some(own) = place(piece) else { return };
        let holes: Vec<Point> = self.job.holes(seam, 0).iter().map(|h| own.to_base(h.at)).collect();
        for other in self.job.pieces().filter(|p| p.id != id) {
            let Some(there) = place(other) else { continue };
            let inside = |p: &&Point| {
                let p = there.from_base(**p);
                let edge = closed(&other.outline.0);
                polygon_contains(&other.outline.0, p) && distance_to_path(p, &edge) > 0.5
            };
            let count = holes.iter().filter(inside).count();
            let listed = seam.layers.contains(&other.id);
            let joined = self.group.get(other.id.as_str()).copied() == group;
            if listed && count == 0 {
                self.say(step, format!("{} does not go through {}", seam.id, other.id));
            }
            if !listed && joined && count > 0 {
                self.say(
                    step,
                    format!("{} also goes through {}. Add it to `layers`", seam.id, other.id),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_has_no_problems() {
        let catalog = Catalog::load().unwrap_or_else(|e| panic!("{e}"));
        let found = problems(&catalog);
        assert!(found.is_empty(), "{} problems:\n{}", found.len(), found.join("\n"));
    }

    /// The check must find a fault that we make on purpose.
    #[test]
    fn faults_are_found() {
        type Fault = fn(&mut Item);
        let faults: [(&str, Fault); 7] = [
            ("is not glued to", |i| i.steps.retain(|s| s.id != "glue_pockets")),
            ("has no holes yet", |i| i.steps.retain(|s| s.id != "punch_rim")),
            ("is not secured", |i| i.steps.retain(|s| s.id != "secure_rim")),
            ("is not marked", |i| i.steps.swap(2, 4)),
            ("also goes through", |i| i.seams.iter_mut().for_each(|s| drop(s.layers.pop()))),
            ("do not bevel chrome-tanned", |i| {
                i.steps.iter_mut().for_each(|s| s.when.tan.clear());
            }),
            ("leather harness is not named", |i| {
                i.unsuitable.iter_mut().for_each(|u| u.leathers.retain(|l| l != "harness"));
            }),
        ];
        for (expected, make_fault) in faults {
            let mut catalog = Catalog::load().unwrap();
            catalog.items.retain(|i| i.id == "card_holder");
            make_fault(&mut catalog.items[0]);
            let found = problems(&catalog);
            assert!(found.iter().any(|p| p.contains(expected)), "{expected}: {found:?}");
        }
    }

    #[test]
    fn an_exercise_practises_its_last_steps() {
        let mut catalog = Catalog::load().unwrap();
        catalog.exercises[0].practise = vec!["mark".into()];
        let found = problems(&catalog);
        assert_eq!(found, ["practice_straight_cut: `practise` must name the last steps"]);
    }

    #[test]
    fn a_rivet_length_follows_the_thickness() {
        let catalog = Catalog::load().unwrap();
        let rivet = catalog.hardware("rivet_8").unwrap();
        let post = |mm| rivet.length_for(mm).map(|l| l.post_mm);
        assert_eq!(post(3.6), Some(6.0));
        assert_eq!(post(5.4), Some(7.5));
        assert_eq!(post(6.4), Some(9.0));
        assert_eq!(post(9.0), None);
    }
}
