//! Puts the small parts on the complete item: the loops that hold the end of a strap, the long
//! strap of a bag, and the strap of a luggage tag. All lengths are in mm.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use leather_core::Point;
use leather_data::{Fitting, Job, catalog, shape::bounds};

use crate::arrange::{PieceDrawing, Together, surface};
use crate::assembly::{on_bench, path_mm, span_at};
use crate::closed::stands;
use crate::fold::{mm, world};
use crate::form::{Stand, Wrap};
use crate::hardware::Fitted;

/// The space between a loop and the strap in it.
const FREE_MM: f32 = 0.3;

/// Joins the loose groups to the item, where the maker puts them. `rings`: the places of the two
/// rings for a long strap. Empty: the long strap stays loose.
pub fn dress(job: &Job, item: &mut Together, others: &mut Vec<Together>, rings: &[Isometry3d]) {
    keepers(job, item, others);
    tag_strap(item, others);
    collar(job, item);
    rolled_belt(job, item);
    if let [a, b] = rings {
        long_strap(job, item, others, [*a, *b]);
    }
}

fn is_buckle(fitting: &&Fitting) -> bool {
    fitting.hardware.contains("buckle")
}

fn half_width(piece: &PieceDrawing) -> f32 {
    let ys = piece.view.outline.iter().map(|p| p.y);
    ys.fold(f32::NEG_INFINITY, f32::max)
}

fn long_side(outline: &[Point], x: f32) -> f32 {
    let (low, high) = bounds(outline);
    if high.x - x > x - low.x { 1.0 } else { -1.0 }
}

/// Puts each strap loop around its strap, near the buckle.
fn keepers(job: &Job, item: &mut Together, others: &mut Vec<Together>) {
    let buckles: Vec<(&str, f32)> = job
        .fittings()
        .filter(is_buckle)
        .filter_map(|f| Some((f.on.as_deref()?, f.at?[0])))
        .collect();
    let is_keeper = |group: &Together| group.0.iter().all(|d| d.id.contains("keeper"));
    let (loops, rest): (Vec<_>, Vec<_>) = others.drain(..).partition(is_keeper);
    *others = rest;
    for (n, mut keeper) in loops.into_iter().enumerate() {
        let id = keeper.0[0].id.clone();
        let side = id.rsplit_once('_').map(|(_, side)| side).filter(|s| s.len() == 1);
        let fits = |host: &&(&str, f32)| match side {
            Some(side) => host.0.rsplit_once('_').is_some_and(|h| h.1 == side),
            None => !id.contains("strap") || host.0.contains("strap"),
        };
        let Some((host, x)) = buckles.iter().find(fits) else {
            others.push(keeper);
            continue;
        };
        let has_host = |group: &&mut Together| group.0.iter().any(|d| d.id == *host);
        let Some(home) = std::iter::once(&mut *item).chain(others.iter_mut()).find(has_host) else {
            continue;
        };
        // A watch strap has a fixed loop and a free loop.
        let far = if id.ends_with("free") { 1.2 } else { 0.75 };
        around(&home.0, host, *x, far, &mut keeper.0[0], n);
        home.0.append(&mut keeper.0);
    }
}

/// The loop goes around all layers of the strap.
fn around(
    home: &[PieceDrawing],
    host: &str,
    x: f32,
    far: f32,
    keeper: &mut PieceDrawing,
    _n: usize,
) {
    let Some(strap) = home.iter().find(|d| d.id == host) else { return };
    let half = half_width(strap);
    let side = long_side(&strap.view.outline, x);
    let at = Vec3::new(x + side * far * 2.0 * half, strap.view.thickness_mm, 0.0);
    let place = on_bench(strap, at);
    // The heights of all layers at this place.
    let to_place = place.inverse();
    let (mut low, mut high) = (0.0f32, 0.0f32);
    for piece in home {
        let own = piece.id == host;
        if !own && !piece.id.starts_with(host) && !same_strap(piece, strap) {
            continue;
        }
        let (a, b) = bounds(&piece.view.outline);
        let count = (b.x - a.x).ceil().max(1.0) as usize;
        for i in 0..=count {
            let x = a.x + (b.x - a.x) * i as f32 / count as f32;
            for height in [0.0, piece.view.thickness_mm] {
                let p = to_place * on_bench(piece, Vec3::new(x, height, 0.0));
                let p = Vec3::from(p.translation);
                if p.x.abs() < 1.5 && p.z.abs() < 2.0 && p.y > -30.0 {
                    (low, high) = (low.min(p.y), high.max(p.y));
                }
            }
        }
    }
    let (low, high, wide) = (low - FREE_MM, high + FREE_MM, half + 2.0 * FREE_MM);
    let on = |y: f32, z: f32| place * Vec3::new(0.0, y, z);
    // The ends of the loop meet below the strap.
    let path = [
        on(low, 0.0),
        on(low, wide),
        on(high, wide),
        on(high, -wide),
        on(low, -wide),
        on(low, 0.0),
    ];
    let axis = place.rotation * Vec3::X;
    let (from, to) = bounds(&keeper.view.outline);
    let wrap = Wrap::along(&path, [from.x, to.x], |ahead| axis.cross(ahead) * -1.0);
    keeper.place = Isometry3d::IDENTITY;
    keeper.extra.form = default();
    keeper.extra.form.wrap(Isometry3d::IDENTITY, wrap);
}

/// True for a back layer that has the form of the strap.
fn same_strap(piece: &PieceDrawing, strap: &PieceDrawing) -> bool {
    let ((a, b), (c, d)) = (bounds(&piece.view.outline), bounds(&strap.view.outline));
    a.distance(c) < 4.0 && b.distance(d) < 4.0
}

/// The strap of a luggage tag goes through the slot. Its arrow end goes through the cut in its
/// other end.
fn tag_strap(item: &mut Together, others: &mut Vec<Together>) {
    /// The slot is this far from the end of the tag.
    const END_MM: f32 = 14.0;
    let slot = others.iter().position(|g| g.0.len() == 1 && g.0[0].id == "strap");
    let is_tag = |d: &&PieceDrawing| d.id == "front" && d.extra.form.is_flat();
    let (Some(slot), Some(tag)) = (slot, item.0.iter().find(is_tag)) else { return };
    let (_, end) = bounds(&tag.view.outline);
    let slot_x = end.x - END_MM;
    let near: Vec<&PieceDrawing> = item.0.iter().collect();
    let (low, high) = span_at(tag, &near, Point { x: slot_x + 6.0, y: 0.0 });
    let place = mm(tag.place);
    let mut strap = others.remove(slot).0;
    let drawing = &mut strap[0];
    let thick = drawing.view.thickness_mm;
    let middle = (low + high) / 2.0;
    let (_, tip) = bounds(&drawing.view.outline);
    let soft = |from: f32, to: f32, x: f32| {
        let s = ((x - from) / (to - from)).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    };
    // One run of the strap, from the slot outward: x and the distance from the middle of the tag.
    let run = |side: f32| -> Vec<Vec2> {
        let surface = (high - low) / 2.0 + FREE_MM;
        let count = 60;
        let point = |i: usize| {
            let x = (tip.x + 6.0) * i as f32 / count as f32;
            let close = soft(END_MM + 1.0, END_MM + 26.0, x);
            let through = if side > 0.0 { soft(88.0, 102.0, x) * (2.0 * thick + 2.5) } else { 0.0 };
            Vec2::new(slot_x + 1.5 + x, side * (surface * (1.0 - close) + 0.1) - through)
        };
        (0..=count).map(point).collect()
    };
    let mut line = run(-1.0);
    line.reverse();
    line.push(Vec2::new(slot_x + 0.9, 0.0));
    let centre = line.len() - 1;
    line.extend(run(1.0));
    let path: Vec<(Vec3, Vec3)> = (0..line.len())
        .map(|i| {
            let ahead = line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)];
            let out = ahead.normalize_or(Vec2::X).perp();
            let at = Vec3::new(line[i].x, middle + line[i].y, 0.0);
            (place * at, place.rotation * Vec3::new(out.x, out.y, 0.0))
        })
        .collect();
    drawing.place = Isometry3d::IDENTITY;
    drawing.extra.form = default();
    drawing.extra.form.wrap(Isometry3d::IDENTITY, stands(&path, centre, 0.0));
    item.0.append(&mut strap);
}

/// Closes a collar to a ring that stands on its edge. The end of the strap lies outside.
fn collar(job: &Job, item: &mut Together) {
    let [wide, long, high] = job.item.size_mm;
    let is_round = (wide - long).abs() < 1.0 && high < wide / 2.0;
    let Some(strap) = item.0.iter().find(|d| d.id == "strap").filter(|_| is_round) else { return };
    let Some(buckle) = job.fittings().find(is_buckle).and_then(|f| f.at) else { return };
    let holes = job.piece("strap").map_or(&[][..], |p| &p.holes[..]);
    let Some(hole) = holes.get(holes.len() / 2).map(|h| h.at[0]) else { return };
    let (start, thick) = (buckle[0], strap.view.thickness_mm);
    let radius = (hole - start) / TAU;
    let (_, tip) = bounds(&strap.view.outline);
    let turned = |x: f32| {
        let angle = (x - start) / radius;
        // The end goes through the buckle and over the start.
        let over = ((x - hole + 25.0) / 25.0).clamp(0.0, 1.0) * (2.6 * thick + 2.0);
        let (sin, cos) = angle.sin_cos();
        let out = Vec3::new(sin, 0.0, cos);
        (out * (radius + over), out)
    };
    let count = 90;
    let stand = |i: usize| {
        let x = start - 20.0 + (tip.x + 20.0 - start) * i as f32 / count as f32;
        let (at, _) = turned(x);
        let ahead = (turned(x + 0.5).0 - turned(x - 0.5).0).normalize_or(Vec3::X);
        let out = turned(x).1.reject_from(ahead).normalize_or(Vec3::Z);
        let turn = Quat::from_mat3(&Mat3::from_cols(ahead, out, ahead.cross(out)));
        Stand { x, at, turn }
    };
    let wrap = Wrap((0..=count).map(stand).collect());
    wrap_all(item, &wrap);
}

/// Rolls a belt or a dog lead. Its end is at the centre, and its buckle or hook is outside.
fn rolled_belt(job: &Job, item: &mut Together) {
    const INSIDE_MM: f32 = 32.0;
    const FREE_MM: f32 = 1.6;
    /// The part where the strap has two layers.
    const DOUBLE_MM: f32 = 130.0;
    let is_long = job.item.size_mm[0] > 800.0;
    let Some(strap) = item.0.iter().find(|d| d.id == "strap").filter(|_| is_long) else { return };
    let is_first = |f: &&Fitting| is_buckle(f) || f.hardware.contains("hook");
    let Some(buckle) = job.fittings().find(is_first).and_then(|f| f.at) else { return };
    let thick = strap.view.thickness_mm;
    let outline = bounds(&strap.view.outline);
    // The end can be a fold: the handle of a dog lead.
    let tip = mm(strap.place).inverse()
        * surface(strap).into_iter().reduce(Vec3::max).unwrap_or_default();
    const STEP_MM: f32 = 4.0;
    let count = ((tip.x - buckle[0] + 10.0) / STEP_MM) as usize;
    let mut angle = 0.0f32;
    let mut path: Vec<(f32, Vec3, Vec3)> = Vec::new();
    for i in 0..=count {
        let x = tip.x - i as f32 * STEP_MM;
        let double = ((buckle[0] + DOUBLE_MM - x) / 40.0).clamp(0.0, 1.0);
        let radius = INSIDE_MM + (thick + FREE_MM) * angle / TAU + double * (thick + 1.0);
        let out = Vec3::new(angle.sin(), 0.0, angle.cos());
        path.push((x, out * radius, out));
        angle += STEP_MM / radius;
    }
    // The buckle looks to the front.
    let turn = Quat::from_rotation_y(-angle);
    let stand = |i: usize| {
        let (x, at, out) = path[i];
        let ahead = path[i.saturating_sub(1)].1 - path[(i + 1).min(count)].1;
        let ahead = ahead.normalize_or(Vec3::X);
        let out = out.reject_from(ahead).normalize_or(Vec3::Z);
        let to = Quat::from_mat3(&Mat3::from_cols(ahead, out, ahead.cross(out)));
        Stand { x, at: turn * at, turn: turn * to }
    };
    let mut stands: Vec<Stand> = (0..=count).rev().map(stand).collect();
    // The folded ends are longer than the path. They lie on it, but their mesh needs points too.
    let (low, high) = outline;
    let more = |from: f32, to: f32, stand: Stand| {
        let count = ((to - from) / STEP_MM).max(0.0) as i32;
        (1..=count).map(move |i| Stand { x: from + i as f32 * STEP_MM, ..stand })
    };
    let (first, last) = (stands[0], stands[count]);
    let before: Vec<Stand> = more(low.x - STEP_MM, first.x - STEP_MM, first).collect();
    stands.extend(more(last.x, high.x, last));
    stands.splice(0..0, before);
    wrap_all(item, &Wrap(stands));
}

/// Moves all parts of a flat group with a wrap. The wrap is in the space of the bench.
fn wrap_all(group: &mut Together, wrap: &Wrap) {
    for drawing in &mut group.0 {
        let own = mm(drawing.place);
        drawing.extra.form.wrap(own, wrap.clone());
    }
    for part in &mut group.1 {
        let own = mm(part.place);
        let moved = wrap.place(own.translation.into()).0;
        part.place = world(Isometry3d::new(moved.translation, moved.rotation * own.rotation));
    }
}

/// Joins the two parts of a long strap at the buckle, and hangs them from the rings. The strap
/// falls behind the bag. The bag stands with its front to +z.
fn long_strap(job: &Job, item: &mut Together, others: &mut Vec<Together>, rings: [Isometry3d; 2]) {
    let find =
        |others: &[Together], id: &str| others.iter().position(|g| g.0.iter().any(|d| d.id == id));
    let (Some(short), Some(long)) = (find(others, "strap_short"), find(others, "strap_long"))
    else {
        return;
    };
    // Where the strap folds around its ring or its hook, and around the buckle.
    let buckle = job.fittings().filter(is_buckle).find(|f| f.on.as_deref() == Some("strap_short"));
    let Some(buckle_x) = buckle.and_then(|f| f.at).map(|at| at[0]) else { return };
    let ring_x = |id: &str| {
        let folds = job.folds().filter(|f| f.piece == id).map(|f| f.line[0][0]);
        folds.max_by(|a, b| (a - buckle_x).abs().total_cmp(&(b - buckle_x).abs()))
    };
    let ring_of = |id: &str| if id == "strap_long" { long_ring(job) } else { ring_x(id) };
    let (Some(short_x), Some(long_x)) = (ring_of("strap_short"), ring_of("strap_long")) else {
        return;
    };
    let holes = job.piece("strap_long").map_or(&[][..], |p| &p.holes[..]);
    let sizes: Vec<f32> =
        holes.iter().filter(|h| h.id.starts_with("size")).map(|h| h.at[0]).collect();
    let Some(hole_x) = sizes.get(sizes.len() / 2) else { return };
    let hook = |id: &str| {
        let on = job.fittings().filter(|f| f.on.as_deref() == Some(id));
        let hook = on
            .filter(|f| f.hardware.contains("hook"))
            .find_map(|f| catalog().hardware(&f.hardware).map(|h| h.size_mm[1]));
        hook.map_or(0.0, |mm| mm - 8.0)
    };
    let (hook_a, hook_b) = (hook("strap_short"), hook("strap_long"));
    let short_mm = (buckle_x - short_x).abs();
    let long_mm = (hole_x - long_x).abs();
    let total = hook_a + short_mm + long_mm + hook_b;
    let path = behind(item, rings, total);
    let whole = path_mm(&path);
    let mut along = vec![0.0; path.len()];
    for i in 1..path.len() {
        along[i] = along[i - 1] + path[i].distance(path[i - 1]) * total / whole;
    }
    let wrap = |is_short: bool| {
        let stand = |i: usize| {
            let ahead = path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)];
            let ahead = ahead.normalize_or(Vec3::NEG_Y);
            // The strip stands on its edge behind the bag: its width goes away from the bag.
            let out = Vec3::Z.cross(ahead).normalize_or(Vec3::X);
            let (x, dir, up) = if is_short {
                let side = (buckle_x - short_x).signum();
                (short_x + side * (along[i] - hook_a), ahead * side, 0.0)
            } else {
                let side = (hole_x - long_x).signum();
                // The end of the long part lies below the short part.
                let below = ((hook_a + short_mm + 40.0 - along[i]) / 40.0).clamp(0.0, 1.0);
                (long_x + side * (total - along[i] - hook_b), -ahead * side, -4.0 * below)
            };
            let turn = Quat::from_mat3(&Mat3::from_cols(dir, out, dir.cross(out)));
            Stand { x, at: path[i] + out * up, turn }
        };
        let mut all: Vec<Stand> = (0..path.len()).map(stand).collect();
        all.sort_by(|a, b| a.x.total_cmp(&b.x));
        Wrap(all)
    };
    for (home, is_short) in [(short, true), (long, false)] {
        let wrap = wrap(is_short);
        wrap_all(&mut others[home], &wrap);
    }
    let (first, second) = (short.max(long), short.min(long));
    for home in [first, second] {
        let (mut pieces, mut fitted) = others.remove(home);
        item.0.append(&mut pieces);
        item.1.append(&mut fitted);
    }
}

/// The fold of the long strap around its ring.
fn long_ring(job: &Job) -> Option<f32> {
    job.folds().find(|f| f.piece == "strap_long").map(|f| f.line[0][0])
}

/// A path of this length from one ring to the other. It goes down and up behind the bag.
fn behind(item: &Together, rings: [Isometry3d; 2], length: f32) -> Vec<Vec3> {
    const STEPS: usize = 160;
    /// The lowest place of the strap, and its place behind the bag.
    const LOW_MM: f32 = 5.0;
    const BEHIND_MM: f32 = 18.0;
    let mut ends = rings.map(|ring| mm(ring) * (Vec3::X * 14.0));
    if ends[0].x > ends[1].x {
        ends.swap(0, 1);
    }
    let back = item.0.iter().find(|d| d.id == "back");
    let back = back.map_or(ends[0].z - 40.0, |d| mm(d.place).translation.z - d.view.thickness_mm);
    let z = back.min(ends[0].z) - BEHIND_MM;
    let high = ends[0].y.min(ends[1].y) - LOW_MM;
    let points = |waves: usize, inner: f32| -> Vec<Vec3> {
        let point = |i: usize| {
            let t = i as f32 / STEPS as f32;
            let turn = waves as f32 * PI * t;
            let edge = t.min(1.0 - t) * waves as f32;
            let top = if edge < 1.0 { 1.0 } else { inner };
            let y = LOW_MM + high * top * (turn.cos() + 1.0) / 2.0;
            let soft = (edge * 2.0).min(1.0);
            let soft = soft * soft * (3.0 - 2.0 * soft);
            let at = ends[0].lerp(ends[1], t);
            Vec3::new(at.x, y, at.z + (z - at.z) * soft)
        };
        (0..=STEPS).map(point).collect()
    };
    let waves = (1..6).map(|n| 2 * n).find(|n| path_mm(&points(*n, 1.0)) > length).unwrap_or(10);
    let (mut low, mut top) = (0.0, 1.0);
    for _ in 0..24 {
        let inner = (low + top) / 2.0;
        if path_mm(&points(waves, inner)) < length { low = inner } else { top = inner }
    }
    points(waves, low)
}

/// The rings at the sides of a bag.
pub fn side_rings(fitted: &[Fitted]) -> Vec<Isometry3d> {
    use crate::hardware::What;
    let is_ring = |f: &&Fitted| matches!(&f.what, What::Hardware(id) if id.contains("d_ring"));
    fitted.iter().filter(is_ring).map(|f| f.place).collect()
}
