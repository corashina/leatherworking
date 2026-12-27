//! Finds the moments in the work of the player: hits, holes, stitches, strokes, a piece that is
//! free, a step that is complete. Each moment gets its own bits and an `Impact`.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput, HeldTool};
use craft::{Change, Gesture, ItemWork};
use game_ui::Settings;
use leather_core::ecs::{Burst, Impact, MM_TO_WORLD, Tier, ToolPose, to_world};
use leather_core::{FULL_PUNCH_FORCE, Point};
use leather_data::{Action, ColorUse, Edge, Step, StepKind};
use leather_render::Drawings;

use crate::bits::{Bits, Kind, Spray, scale};
use crate::kick::{Kick, is_struck};
use crate::{Eye, bits};

/// Water and glue on a brush.
const WATER: Vec3 = Vec3::new(0.62, 0.72, 0.78);
const GLUE: Vec3 = Vec3::new(0.82, 0.76, 0.6);
/// The light of a good stitch and of a warm edge.
const WARM: Vec3 = Vec3::new(1.5, 0.82, 0.32);
const STEEL: [Vec3; 2] = [Vec3::new(2.4, 1.9, 1.1), Vec3::new(2.6, 1.3, 0.4)];
/// A pull near to the correct tension makes a ring.
const GOOD_PULL: std::ops::RangeInclusive<f32> = 0.8..=1.25;

/// The surface and the inner side of the leather, as linear colours. The inner side is lighter.
pub fn leather_colors(drawings: &Drawings) -> [Vec3; 2] {
    const RAW: Vec3 = Vec3::new(0.6, 0.4, 0.24);
    let color = drawings.pieces.first().map_or(RAW, |piece| {
        let color = piece.look.color.to_linear();
        Vec3::new(color.red, color.green, color.blue)
    });
    [color, color.lerp(RAW, 0.65)]
}

/// What the work was until the last frame.
#[derive(Default)]
pub struct Before {
    /// The step and the number of its part.
    unit: Option<(&'static str, usize)>,
    /// The complete part of this unit.
    progress: f32,
    /// The active piece has a line without a cut.
    open_cut: bool,
    outline: Vec<Point>,
    /// The last place of a stroke, and the way since the last bits.
    stroke: Option<Point>,
    way_mm: f32,
    /// The last place of any work.
    last: Option<Vec3>,
    /// The number and the place of each open pull, and the next one.
    pulls: Vec<(usize, Point)>,
    next: Option<Point>,
}

/// Sends bits and impacts to the correct places.
struct Out<'a, 'w> {
    bits: &'a mut Bits,
    impacts: &'a mut MessageWriter<'w, Impact>,
    colors: [Vec3; 2],
    /// See `bits::scale`.
    scale: f32,
    /// `Settings::fewer_flashes`.
    less_light: bool,
}

impl Out<'_, '_> {
    fn spray(&mut self, spray: Spray) {
        self.bits.spray(Spray { scale: self.scale, ..spray });
    }

    /// Bits in the colour of the leather.
    fn leather(&mut self, spray: Spray) {
        self.spray(Spray { colors: self.colors, ..spray });
    }

    fn dust(&mut self, at: Vec3, count: f32, fan: f32) {
        self.leather(Spray { at, count, fan, up: 6.0, life: 0.7, ..Spray::new(Kind::Puff) });
    }

    fn ring(&mut self, at: Vec3, size: f32, color: Vec3) {
        let at = at + Vec3::Y * 0.03;
        self.spray(Spray { at, size, colors: [color; 2], life: 0.35, ..Spray::new(Kind::Ring) });
    }

    /// A ring with a short light in it.
    fn flash(&mut self, at: Vec3, size: f32, color: Vec3) {
        self.ring(at, size, color);
        if !self.less_light {
            let at = at + Vec3::Y * 0.05;
            let colors = [color * 1.6; 2];
            let glow = Spray { at, size: size * 0.9, colors, life: 0.22, ..Spray::new(Kind::Glow) };
            self.spray(glow);
        }
    }

    /// The reward for a full hit: a light, and sparks to all sides.
    fn full_hit(&mut self, at: Vec3, size: f32) {
        self.flash(at, size, WARM);
        let sparks = Spray { at, colors: bits::GOLD, life: 0.45, ..Spray::new(Kind::Spark) };
        self.spray(Spray { count: 9.0, up: 48.0, fan: 62.0, ..sparks });
    }

    fn impact(&mut self, tier: Tier, at: Vec3, burst: Burst) {
        self.impacts.write(Impact::new(tier).at(at).burst(burst));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn read_work(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageReader<CraftOutput>,
    mut impacts: MessageWriter<Impact>,
    bench: Option<Res<Bench>>,
    held: Res<HeldTool>,
    pose: Res<ToolPose>,
    drawings: Res<Drawings>,
    eye: Eye,
    settings: Option<Res<Settings>>,
    mut bits: ResMut<Bits>,
    mut kick: ResMut<Kick>,
    mut before: Local<Before>,
) {
    let before = &mut *before;
    let Some(bench) = bench else {
        inputs.clear();
        outputs.clear();
        // The last sparks stay until they are over.
        *before = Before::default();
        return;
    };
    let work = &bench.0;
    // The actions of this frame belong to the step before them.
    let old = before.unit;
    let step = old.and_then(|(id, _)| work.job().steps().find(|step| step.id == id));
    let tool = held.0.as_deref().unwrap_or_default();
    let place = |p: Point| to_world(p, drawings.top_mm(p));
    let mut out = Out {
        colors: leather_colors(&drawings),
        scale: scale(eye.height_at(place(pose.at))),
        less_light: settings.is_some_and(|s| s.fewer_flashes),
        bits: &mut bits,
        impacts: &mut impacts,
    };
    let mut marked = false;
    let mut ends = None;
    for (CraftInput(gesture), CraftOutput(result)) in inputs.read().zip(outputs.read()) {
        let change = result.unwrap_or(Change::None);
        if let Gesture::GoTo { place } = gesture {
            before.next = before.pulls.iter().find(|(n, _)| n == place).map(|(_, at)| *at);
        }
        if let Change::StepDone(_) | Change::ItemDone = change {
            ends = Some(change);
        }
        let Some(step) = step.filter(|_| change != Change::None) else {
            if *gesture == Gesture::Lift {
                before.stroke = None;
            }
            continue;
        };
        marked = true;
        match gesture {
            Gesture::Hit { at, angle_rad, force } => {
                let at = place(*at);
                before.last = Some(at);
                if is_struck(tool) {
                    kick.hit(*force);
                }
                hit(&mut out, step, tool, at, *angle_rad, *force);
            }
            Gesture::Pull { tension } => {
                let at = place(before.next.take().unwrap_or(pose.at));
                before.last = Some(at);
                pull(&mut out, at, *tension);
            }
            Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
                let last = before.stroke.replace(*at);
                before.last = Some(place(*at));
                let Some(last) = last else { continue };
                before.way_mm += last.distance(*at);
                let Some((every_mm, sprays)) = stroke(work, step, tool) else { continue };
                // In a far view, the player sees more of the line, and needs fewer bits.
                let every_mm = every_mm * out.scale;
                if before.way_mm >= every_mm {
                    let times = (before.way_mm / every_mm).min(3.0);
                    before.way_mm = 0.0;
                    let back = Vec3::new(last.x - at.x, 0.0, at.y - last.y).normalize_or_zero();
                    for spray in sprays.into_iter().flatten() {
                        let way = back * spray.way.x;
                        let count = spray.count * times;
                        let spray = Spray { at: place(*at), way, count, ..spray };
                        if spray.colors == [Vec3::ONE; 2] {
                            out.leather(spray);
                        } else {
                            out.spray(spray);
                        }
                    }
                }
            }
            Gesture::FinishRow => {
                let at = before.last.unwrap_or_else(|| place(pose.at));
                out.impact(Tier::Medium, at, Burst::Leather);
            }
            _ => {}
        }
    }
    if !bench.is_changed() {
        return;
    }

    let unit = work.step().zip(work.part()).map(|(step, part)| (step.id.as_str(), part.index));
    let same = unit == old;
    let kind = work.step().map(|step| step.action.kind());
    before.next = work.next_place().map(|next| next.at);
    before.pulls.clear();
    if matches!(kind, Some(StepKind::Stitch | StepKind::SecureThread)) {
        let open = work.open_places().into_iter();
        before.pulls.extend(open.map(|open| (open.place, open.target.at)));
    }
    // The last cut around a piece: the leather beside it flies away.
    let open_cut = kind == Some(StepKind::Cut) && !work.open_lines().is_empty();
    if same && marked && before.open_cut && !open_cut {
        piece_is_free(&mut out, &before.outline, &drawings);
        let at = before.last.unwrap_or_else(|| eye.centre());
        out.impact(Tier::Large, at, Burst::None);
    }
    if open_cut && (!before.open_cut || !same) || !same {
        before.outline = active_outline(work);
    }
    before.open_cut = open_cut;

    // The work of a step is complete. The player sees it here, not when the next step comes.
    let progress = work.progress();
    let at = before.last.unwrap_or_else(|| eye.centre());
    let is_new = marked && if same { progress >= 1.0 } else { ends.is_some() };
    if ends == Some(Change::ItemDone) {
        out.impact(Tier::Large, middle(&drawings).unwrap_or(at), Burst::Gold);
    } else if is_new && before.progress < 1.0 {
        out.impact(Tier::Medium, at, Burst::Gold);
    }
    before.progress = if unit.is_none() { 1.0 } else { progress };
    if !same {
        (before.unit, before.stroke, before.way_mm) = (unit, None, 0.0);
    }
}

fn middle(drawings: &Drawings) -> Option<Vec3> {
    drawings
        .bounds()
        .map(|(low, high)| Vec3::new(0.0, high.y, 0.0) + (low + high) * Vec3::new(0.5, 0.0, 0.5))
}

/// The first point is also the last one.
fn active_outline(work: &ItemWork) -> Vec<Point> {
    let job = work.job();
    let piece = work.active_piece().and_then(|id| job.piece(id));
    let outline = piece.map_or(&[][..], |piece| job.cut_outline(piece));
    outline.iter().chain(outline.first()).copied().collect()
}

/// One hit on a chisel, a punch, a stamp or a rivet, and one push of a clip or a corner.
fn hit(out: &mut Out, step: &Step, tool: &str, at: Vec3, angle_rad: f32, force: f32) {
    let full = force >= FULL_PUNCH_FORCE;
    let power = force.clamp(0.2, 1.0);
    let crumbs = Spray { at, up: 70.0 * power, fan: 34.0 * power, ..Spray::new(Kind::Crumb) };
    let tier = if full { Tier::Medium } else { Tier::Small };
    match step.action.kind() {
        StepKind::PunchSeam => {
            // The slit throws its crumbs to its two sides.
            let side = Quat::from_rotation_y(angle_rad) * Vec3::Z * 26.0 * power;
            for way in [side, -side] {
                out.leather(Spray { count: 10.0 * power, way, ..crumbs });
            }
            out.dust(at, 3.0 * power, 18.0);
            if full {
                out.full_hit(at, 0.55);
            }
        }
        StepKind::PunchRound => {
            if full {
                let up = 95.0;
                out.leather(Spray { at, up, fan: 24.0, life: 0.8, ..Spray::new(Kind::Plug) });
                out.full_hit(at, 0.75);
            }
            out.leather(Spray { count: 17.0 * power, ..crumbs });
            out.dust(at, 4.0 * power, 22.0);
        }
        StepKind::Stamp | StepKind::Decorate => {
            // The stamp presses air and dust out at all sides.
            out.dust(at, 7.0 * power, 40.0);
            out.leather(Spray { count: 5.0 * power, up: 25.0, ..crumbs });
            out.flash(at, 0.8 * power, WARM);
        }
        StepKind::SetHardware if is_struck(tool) => {
            let sparks = Spray { at, colors: STEEL, life: 0.5, ..Spray::new(Kind::Spark) };
            out.spray(Spray { count: 18.0 * power, up: 45.0, fan: 95.0 * power, ..sparks });
            out.flash(at, 0.9 * power, WARM);
        }
        _ => {
            out.dust(at, 2.0 * power, 16.0);
            if full {
                out.ring(at, 0.6, WARM * 0.6);
            }
            return out.impact(Tier::Small, at, Burst::None);
        }
    }
    out.impact(tier, at, Burst::None);
}

/// One stitch, one strand of a braid, or one pull over the last.
fn pull(out: &mut Out, at: Vec3, tension: f32) {
    out.leather(Spray { at, count: 2.0, up: 30.0, fan: 16.0, ..Spray::new(Kind::Crumb) });
    if GOOD_PULL.contains(&tension) {
        out.ring(at, 0.4, WARM);
        let spark = Spray { at, colors: bits::GOLD, life: 0.35, ..Spray::new(Kind::Spark) };
        out.spray(Spray { count: 2.0, up: 22.0, fan: 26.0, ..spray_small(spark) });
    }
    out.impact(Tier::Small, at, Burst::None);
}

fn spray_small(spray: Spray) -> Spray {
    Spray { size: spray.size * 0.7, ..spray }
}

/// The bits of a tool that moves, and the way in mm between two groups of them. `way.x` is the
/// speed back along the line. A white colour becomes the colour of the leather.
fn stroke(work: &ItemWork, step: &Step, tool: &str) -> Option<(f32, [Option<Spray>; 2])> {
    let spray = |kind, count, up, back, fan| Spray {
        count,
        up,
        fan,
        way: Vec3::X * back,
        ..Spray::new(kind)
    };
    let one = |every_mm, spray| Some((every_mm, [Some(spray), None]));
    let color = |what| {
        let rgb = work.color_for(what).rgb.unwrap_or([120, 80, 50]);
        let color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]).to_linear();
        // A black drop needs some light to be seen.
        Vec3::new(color.red, color.green, color.blue) + 0.02
    };
    let drops = |color: Vec3| {
        let drop = spray(Kind::Drop, 1.0, 34.0, 8.0, 24.0);
        Spray { colors: [color, color * 1.4], life: 0.45, ..drop }
    };
    let crumbs = spray(Kind::Crumb, 1.0, 30.0, 26.0, 16.0);
    let curl = |size: f32| Spray { size, life: 0.85, ..spray(Kind::Curl, 1.0, 46.0, 30.0, 20.0) };
    match (&step.action, tool) {
        (_, "glue_brush") => one(16.0, drops(GLUE)),
        (_, "water_sponge") => one(14.0, drops(WATER)),
        (Action::Mark { .. }, "silver_pen") => None,
        (Action::Mark { .. }, _) => one(7.0, Spray { size: 0.045, ..crumbs }),
        (Action::Cut { .. }, _) => {
            let dust = spray(Kind::Puff, 0.5, 5.0, 10.0, 8.0);
            Some((3.0, [Some(crumbs), Some(Spray { size: 0.25, ..dust })]))
        }
        (Action::Skive { .. }, _) => one(3.5, curl(0.4)),
        (Action::MarkStitchLine { .. }, "stitch_groover") => one(3.5, curl(0.22)),
        (Action::MarkStitchLine { .. }, _) => one(6.0, Spray { size: 0.045, ..crumbs }),
        (Action::Bevel { .. }, _) => one(2.5, curl(0.3)),
        (Action::Sand { .. }, _) => {
            let dust = spray(Kind::Puff, 1.0, 14.0, 10.0, 16.0);
            Some((4.0, [Some(dust), Some(Spray { size: 0.04, ..crumbs })]))
        }
        (Action::Dye { .. }, _) => one(20.0, drops(color(ColorUse::Dye))),
        (Action::Glue { .. }, _) => one(16.0, drops(GLUE)),
        (Action::FinishEdge { method, .. }, _) => match method {
            // The wood makes the edge warm.
            Edge::Burnish => {
                let spark = spray(Kind::Spark, 1.0, 26.0, 20.0, 22.0);
                one(12.0, spray_small(Spray { colors: bits::GOLD, life: 0.4, ..spark }))
            }
            Edge::Paint => one(14.0, drops(color(ColorUse::Edge))),
            _ => None,
        },
        (Action::Decorate { .. }, "swivel_knife") => one(4.0, crumbs),
        _ => None,
    }
}

/// Strips and dust fly away from all sides of the piece.
fn piece_is_free(out: &mut Out, outline: &[Point], drawings: &Drawings) {
    const PLACES: usize = 28;
    let length = leather_core::path_length(outline);
    if outline.len() < 3 || length <= 0.0 {
        return;
    }
    let floor = drawings.table_mm * MM_TO_WORLD + 0.02;
    let sum = outline.iter().fold(Vec2::ZERO, |sum, p| sum + Vec2::new(p.x, p.y));
    let middle = sum / outline.len() as f32;
    for i in 0..PLACES {
        let p = leather_core::point_along(outline, length * i as f32 / PLACES as f32);
        let at = to_world(p, drawings.top_mm(p));
        let away = Vec2::new(p.x - middle.x, p.y - middle.y).normalize_or_zero();
        let way = Vec3::new(away.x, 0.0, -away.y) * 46.0;
        let scrap =
            Spray { at, way, up: 48.0, fan: 22.0, floor: Some(floor), ..Spray::new(Kind::Scrap) };
        out.leather(Spray { life: 0.9, ..scrap });
        out.leather(Spray { kind: Kind::Crumb, size: 0.08, count: 1.5, ..scrap });
        if i % 2 == 0 {
            out.leather(Spray {
                kind: Kind::Puff,
                count: 1.0,
                size: 0.5,
                up: 8.0,
                way: way * 0.4,
                life: 0.8,
                ..scrap
            });
        }
    }
}
