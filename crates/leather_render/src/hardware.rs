//! The parts that the player does not make: rings, buckles, rivets, snaps, zips and clips.
//!
//! A part that hangs in a fold has its bar at 0,0,0 along z. It goes to +x, and +y is its front.
//! A part that lies on the leather has 0,0,0 on the leather, and +y goes out of the leather.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_data::{ColorUse, catalog};

use crate::arrange::Drawings;
use crate::piece_mesh::Builder;
use crate::ring::{ring_mesh, ring_radius_mm};
use crate::tint::{MetalTint, Tint};
use crate::zip::{Zip, zip_meshes};

/// A part at its place on the bench, in world units.
/// The radius of a leather lace.
pub const LACE_MM: f32 = 1.4;

#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub what: What,
    pub place: Isometry3d,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// An id of `hardware.json`.
    Hardware(String),
    /// A clip that holds two edges together. It goes to +x, and is open to -x.
    Clip,
    Zip(Zip),
    /// The lines of a lace, in mm.
    Lace(Vec<Vec<Vec3>>),
    /// The lines of a round leather lace, in mm.
    LeatherLace(Vec<Vec<Vec3>>),
}

impl Fitted {
    pub fn hardware(id: &str, place: Isometry3d) -> Self {
        Self { what: What::Hardware(id.into()), place }
    }

    pub fn is(&self, id: &str) -> bool {
        matches!(&self.what, What::Hardware(own) if own == id)
    }
}

/// True for the parts that go into a fold, not on the leather.
pub fn hangs_in_fold(id: &str) -> bool {
    ["ring", "buckle", "hook", "slider", "bar"].iter().any(|word| id.contains(word))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metal {
    Brass,
    Steel,
    Horn,
    Cloth,
    Dark,
    Leather,
}

impl Metal {
    const ALL: [Metal; 6] =
        [Metal::Brass, Metal::Steel, Metal::Horn, Metal::Cloth, Metal::Dark, Metal::Leather];

    fn material(self) -> StandardMaterial {
        let (color, metallic, perceptual_roughness) = match self {
            Metal::Brass => (Color::srgb(0.80, 0.62, 0.32), 1.0, 0.32),
            Metal::Steel => (Color::srgb(0.72, 0.72, 0.73), 1.0, 0.22),
            Metal::Horn => (Color::srgb(0.13, 0.085, 0.055), 0.0, 0.28),
            Metal::Cloth => (Color::srgb(0.10, 0.085, 0.075), 0.0, 0.95),
            Metal::Dark => (Color::srgb(0.06, 0.06, 0.065), 0.3, 0.45),
            Metal::Leather => (Color::srgb(0.33, 0.19, 0.11), 0.0, 0.6),
        };
        StandardMaterial { base_color: color, metallic, perceptual_roughness, ..default() }
    }
}

/// The meshes that are ready, and the materials.
#[derive(Resource, Default)]
pub struct Stock {
    meshes: HashMap<String, Vec<(Handle<Mesh>, Metal)>>,
    materials: HashMap<Metal, Handle<StandardMaterial>>,
    /// The metals that the player can select.
    selected: HashMap<[u8; 3], Handle<StandardMaterial>>,
}

impl Stock {
    /// The meshes and materials of a part.
    pub fn models(
        &mut self,
        part: &Fitted,
        tint: &Tint,
        meshes: &mut Assets<Mesh>,
    ) -> Vec<(Mesh3d, MeshMaterial3d<StandardMaterial>)> {
        let mut add = |list: Vec<(Mesh, Metal)>| -> Vec<(Handle<Mesh>, Metal)> {
            list.into_iter().map(|(mesh, metal)| (meshes.add(mesh), metal)).collect()
        };
        let models = match &part.what {
            What::Zip(zip) => add(zip_meshes(zip)),
            What::Lace(lines) => {
                let mut mesh = Builder::default();
                lines.iter().for_each(|line| wire(&mut mesh, line, |_| 1.4, false));
                add(vec![(mesh.build(), Metal::Cloth)])
            }
            What::LeatherLace(lines) => {
                let mut mesh = Builder::default();
                lines.iter().for_each(|line| wire(&mut mesh, line, |_| LACE_MM, false));
                add(vec![(mesh.build(), Metal::Leather)])
            }
            What::Clip => self.meshes.entry("clip".into()).or_insert_with(|| add(clip())).clone(),
            What::Hardware(id) => {
                self.meshes.entry(id.clone()).or_insert_with(|| add(model(id))).clone()
            }
        };
        // A clip is a tool, so it keeps its metal.
        let selected = tint.metal.filter(|_| part.what != What::Clip);
        let selected = selected.and_then(|metal| self.selected.get(&metal.rgb));
        let material = |metal: Metal| {
            let selected = selected.filter(|_| matches!(metal, Metal::Brass | Metal::Steel));
            MeshMaterial3d(selected.unwrap_or(&self.materials[&metal]).clone())
        };
        models.into_iter().map(|(mesh, metal)| (Mesh3d(mesh), material(metal))).collect()
    }
}

#[derive(Component)]
pub struct FittedPart;

pub struct HardwarePlugin;

impl Plugin for HardwarePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stock>().add_systems(PreStartup, prepare);
    }
}

fn prepare(mut stock: ResMut<Stock>, mut materials: ResMut<Assets<StandardMaterial>>) {
    stock.materials = Metal::ALL.into_iter().map(|m| (m, materials.add(m.material()))).collect();
    let metals = catalog().colors_for(ColorUse::Metal).iter().filter_map(MetalTint::new);
    stock.selected = metals.map(|m| (m.rgb, materials.add(m.material()))).collect();
}

pub fn draw_hardware(
    mut commands: Commands,
    drawings: Res<Drawings>,
    mut stock: ResMut<Stock>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<FittedPart>>,
    mut last: Local<(Vec<Fitted>, Tint)>,
) {
    if last.0 == drawings.fitted && last.1.metal == drawings.tint.metal {
        return;
    }
    old.iter().for_each(|part| commands.entity(part).despawn());
    for part in &drawings.fitted {
        for model in stock.models(part, &drawings.tint, &mut meshes) {
            commands.spawn((FittedPart, model, Transform::from_isometry(part.place)));
        }
    }
    *last = (drawings.fitted.clone(), drawings.tint);
}

/// The model of a part of `hardware.json`.
fn model(id: &str) -> Vec<(Mesh, Metal)> {
    let size = catalog().hardware(id).map_or([20.0, 20.0, 3.0], |h| h.size_mm);
    let [wide, long, high] = size;
    match id {
        "split_ring_25" | "split_ring_32" => {
            let radius_mm = ring_radius_mm(id).unwrap_or_default();
            vec![(ring_mesh(radius_mm), Metal::Steel)]
        }
        _ if id.contains("belt_buckle") => vec![(buckle(long, wide, high, false), Metal::Brass)],
        _ if id.contains("roller_buckle") => vec![(buckle(long, wide, high, true), Metal::Brass)],
        "watch_buckle_18" => vec![(buckle(wide, long, high, false), Metal::Steel)],
        _ if id.contains("d_ring") => vec![(d_ring(wide, long, high / 2.0), Metal::Brass)],
        _ if id.contains("o_ring") => vec![(o_ring(wide, high / 2.0), Metal::Brass)],
        "slider_25" => vec![(slider(wide, long, high / 2.0), Metal::Brass)],
        "swivel_hook_25" => vec![(hook(wide, long), Metal::Brass)],
        "spring_bar_20" => vec![(bar(wide, high), Metal::Steel)],
        "rivet_8" => vec![(turned(&dome(4.0, 1.3)), Metal::Brass)],
        "snap_12" => vec![(turned(&cap(wide / 2.0, 2.2)), Metal::Brass)],
        "chicago_screw_10" => vec![(screw(), Metal::Brass)],
        "bag_foot_12" => vec![(turned(&dome(wide / 2.0, 7.0)), Metal::Brass)],
        "magnet_snap_18" => vec![(turned(&cap(wide / 2.0, 3.0)), Metal::Brass)],
        "lace_eyelet_5" => vec![(turned(&eyelet()), Metal::Brass)],
        "button_20" => vec![(button(wide / 2.0), Metal::Horn)],
        "tuck_lock_plate" => vec![(plate(wide, long, 1.6, false), Metal::Brass)],
        "tuck_lock" => vec![(plate(wide, long, 2.0, true), Metal::Brass)],
        "elastic_band_40" => vec![(plate(wide, long, high, false), Metal::Cloth)],
        "heel_nails" => vec![(nails(), Metal::Steel)],
        // The lace has its own drawing on the boot.
        _ => Vec::new(),
    }
}

/// A round wire along a path in mm. `closed`: the end meets the start.
pub fn wire(mesh: &mut Builder, path: &[Vec3], radius: impl Fn(usize) -> f32, closed: bool) {
    const SIDES: usize = 10;
    let n = path.len();
    if n < 2 {
        return;
    }
    let at = |i: isize| {
        if closed {
            path[i.rem_euclid(n as isize) as usize]
        } else {
            path[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let count = if closed { n + 1 } else { n };
    let first = mesh.len();
    let mut side = (at(1) - at(0)).any_orthonormal_vector();
    for i in 0..count {
        let k = i as isize;
        let ahead = (at(k + 1) - at(k - 1)).normalize_or(Vec3::X);
        side = side.reject_from(ahead).normalize_or(ahead.any_orthonormal_vector());
        let up = ahead.cross(side);
        for s in 0..=SIDES {
            let (sin, cos) = (s as f32 / SIDES as f32 * TAU).sin_cos();
            let normal = side * cos + up * sin;
            let p = at(k) + normal * radius(i % n);
            mesh.add(p * MM_TO_WORLD, normal, [0.0; 2], [0.0; 2]);
        }
    }
    let row = SIDES as u32 + 1;
    for i in 0..count as u32 - 1 {
        for s in 0..SIDES as u32 {
            let k = first + i * row + s;
            mesh.quad(k, k + 1, k + row + 1, k + row);
        }
    }
    if !closed {
        for (row_start, end, out) in [
            (first, at(0), at(0) - at(1)),
            (
                first + (count as u32 - 1) * row,
                at(n as isize),
                at(n as isize - 1) - at(n as isize - 2),
            ),
        ] {
            let centre = mesh.add(end * MM_TO_WORLD, out, [0.0; 2], [0.0; 2]);
            for s in 0..SIDES as u32 {
                let (a, b) = (row_start + s, row_start + s + 1);
                if row_start == first {
                    mesh.triangle(centre, b, a)
                } else {
                    mesh.triangle(centre, a, b)
                }
            }
        }
    }
}

/// A block between two corners, in mm.
pub fn block(mesh: &mut Builder, place: Isometry3d, size: Vec3) {
    for (normal, a, b) in
        [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)]
    {
        for side in [1.0, -1.0] {
            let corner = |x: f32, y: f32| {
                let p = (normal * side + a * x * side + b * y) * size / 2.0;
                (place * p) * MM_TO_WORLD
            };
            let first = mesh.len();
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.add(corner(x, y), place.rotation * normal * side, [0.0; 2], [0.0; 2]);
            }
            mesh.quad(first, first + 1, first + 2, first + 3);
        }
    }
}

/// A shape that a lathe makes: radius and height, from the outside at the leather to the centre.
fn turned(line: &[Vec2]) -> Mesh {
    let mut mesh = Builder::default();
    lathe(&mut mesh, line);
    mesh.build()
}

fn lathe(mesh: &mut Builder, line: &[Vec2]) {
    const SIDES: u32 = 32;
    let first = mesh.len();
    let last = line.len() - 1;
    for (i, p) in line.iter().enumerate() {
        let ahead = line[(i + 1).min(last)] - line[i.saturating_sub(1)];
        // The line goes up and to the centre, so the outside is on its right.
        let out = Vec2::new(ahead.y, -ahead.x).normalize_or(Vec2::Y);
        for s in 0..=SIDES {
            let (sin, cos) = (s as f32 / SIDES as f32 * TAU).sin_cos();
            let at = Vec3::new(p.x * cos, p.y, p.x * sin);
            let normal = Vec3::new(out.x * cos, out.y, out.x * sin);
            mesh.add(at * MM_TO_WORLD, normal, [0.0; 2], [0.0; 2]);
        }
    }
    for i in 0..last as u32 {
        for s in 0..SIDES {
            let k = first + i * (SIDES + 1) + s;
            mesh.quad(k, k + SIDES + 1, k + SIDES + 2, k + 1);
        }
    }
}

fn dome(radius: f32, high: f32) -> Vec<Vec2> {
    (0..=10)
        .map(|i| (i as f32 / 10.0 * FRAC_PI_2).sin_cos())
        .map(|(s, c)| Vec2::new(radius * c, high * s))
        .collect()
}

/// A flat cap with a round edge.
fn cap(radius: f32, high: f32) -> Vec<Vec2> {
    let round = high * 0.6;
    let mut line = vec![Vec2::new(radius, 0.0)];
    line.extend(
        (0..=6)
            .map(|i| (i as f32 / 6.0 * FRAC_PI_2).sin_cos())
            .map(|(s, c)| Vec2::new(radius - round * (1.0 - c), high - round * (1.0 - s))),
    );
    line.extend([Vec2::new(radius * 0.4, high * 1.08), Vec2::new(0.0, high * 1.1)]);
    line
}

fn eyelet() -> Vec<Vec2> {
    let round = |i: i32| (i as f32 / 8.0 * PI).sin_cos();
    let mut line: Vec<Vec2> =
        (0..=8).map(round).map(|(s, c)| Vec2::new(3.5 + c * 1.0, 0.9 * s)).collect();
    line.push(Vec2::new(2.5, -2.0));
    line
}

/// A frame with round corners in the plane y = 0: x from 0 to `long`, and `wide` in z.
fn frame(long: f32, wide: f32, round: f32) -> Vec<Vec3> {
    let (x, z) = (long / 2.0 - round, wide / 2.0 - round);
    let corner = |i: usize| {
        let turn = (i / 7 * 6 + i % 7) as f32 / 6.0 * FRAC_PI_2;
        let (cx, cz) = [(x, z), (-x, z), (-x, -z), (x, -z)][i / 7];
        Vec3::new(long / 2.0 + cx + round * turn.cos(), 0.0, cz + round * turn.sin())
    };
    (0..28).map(corner).collect()
}

fn buckle(long: f32, wide: f32, high: f32, roller: bool) -> Mesh {
    let mut mesh = Builder::default();
    let thick = high * 0.28;
    wire(&mut mesh, &frame(long * 0.8, wide, wide * 0.16), |_| thick, true);
    // The prong lies on the far side of the frame.
    let end = long * 0.8;
    let prong = [
        Vec3::new(0.0, thick * 0.4, 0.0),
        Vec3::new(2.0, thick * 1.7, 0.0),
        Vec3::new(end * 0.5, thick * 1.6, 0.0),
        Vec3::new(end, thick * 2.0, 0.0),
        Vec3::new(end + thick * 1.4, thick * 1.5, 0.0),
    ];
    wire(&mut mesh, &prong, |i| if i == 4 { thick * 0.35 } else { thick * 0.62 }, false);
    if roller {
        let half = wide / 2.0 - thick * 2.2;
        let tube = [Vec3::new(end, 0.0, -half), Vec3::new(end, 0.0, half)];
        wire(&mut mesh, &tube, |_| thick * 1.35, false);
    }
    mesh.build()
}

fn d_ring(wide: f32, long: f32, thick: f32) -> Mesh {
    let mut mesh = Builder::default();
    let half = wide / 2.0 - thick;
    let mut path = vec![Vec3::new(0.0, 0.0, half)];
    path.extend((0..=18).map(|i| i as f32 / 18.0 * PI).map(|a| {
        Vec3::new((long - thick * 2.0) * a.sin().max(0.0).powf(0.8), 0.0, half * a.cos())
    }));
    path.push(Vec3::new(0.0, 0.0, -half));
    path.extend([-0.5, 0.0, 0.5].map(|z| Vec3::new(0.0, 0.0, half * z)));
    path.dedup_by(|a, b| a.distance(*b) < 0.01);
    wire(&mut mesh, &path, |_| thick, true);
    mesh.build()
}

fn o_ring(wide: f32, thick: f32) -> Mesh {
    let mut mesh = Builder::default();
    let r = wide / 2.0 - thick;
    let path: Vec<Vec3> = (0..40)
        .map(|i| (i as f32 / 40.0 * TAU).sin_cos())
        .map(|(s, c)| Vec3::new(r - r * c, 0.0, r * s))
        .collect();
    wire(&mut mesh, &path, |_| thick, true);
    mesh.build()
}

fn slider(wide: f32, long: f32, thick: f32) -> Mesh {
    let mut mesh = Builder::default();
    wire(&mut mesh, &frame(long, wide, 3.0), |_| thick, true);
    let half = wide / 2.0 - thick;
    let middle = [Vec3::new(long / 2.0, 0.0, -half), Vec3::new(long / 2.0, 0.0, half)];
    wire(&mut mesh, &middle, |_| thick, false);
    mesh.build()
}

fn bar(wide: f32, high: f32) -> Mesh {
    let mut mesh = Builder::default();
    let ends = [-0.5, 0.5].map(|z| Vec3::new(0.0, 0.0, z * (wide + 1.0)));
    wire(&mut mesh, &ends, |_| high / 2.0, false);
    mesh.build()
}

fn hook(wide: f32, long: f32) -> Mesh {
    let mut mesh = Builder::default();
    wire(&mut mesh, &frame(10.0, wide, 3.5), |_| 1.8, true);
    let neck = [Vec3::new(10.0, 0.0, 0.0), Vec3::new(18.0, 0.0, 0.0)];
    wire(&mut mesh, &neck, |_| 3.4, false);
    let (start, end) = (18.0, long);
    let (middle, r) = ((start + end) / 2.0, (end - start) / 2.0);
    let path: Vec<Vec3> = (0..=30)
        .map(|i| (PI + i as f32 / 30.0 * TAU * 0.99).sin_cos())
        .map(|(s, c)| Vec3::new(middle + r * c, 0.0, r * 0.62 * s))
        .collect();
    wire(&mut mesh, &path, |i| if i > 16 { 1.5 } else { 2.2 }, false);
    mesh.build()
}

fn screw() -> Mesh {
    let mut mesh = Builder::default();
    lathe(&mut mesh, &cap(5.0, 1.6));
    mesh.build()
}

fn button(radius: f32) -> Mesh {
    let mut mesh = Builder::default();
    // A thick rim, and a lower middle.
    let mut line = vec![Vec2::new(radius * 0.9, 0.0), Vec2::new(radius, 1.2)];
    line.extend(
        [(0.97, 2.6), (0.88, 3.3), (0.78, 3.1), (0.68, 2.4), (0.0, 2.2)]
            .map(|(r, y)| Vec2::new(radius * r, y)),
    );
    lathe(&mut mesh, &line);
    // The thread goes over the middle two times.
    mesh.build()
}

fn plate(wide: f32, long: f32, high: f32, knob: bool) -> Mesh {
    let mut mesh = Builder::default();
    let place = Isometry3d::from_translation(Vec3::Y * high / 2.0);
    block(&mut mesh, place, Vec3::new(wide, high, long));
    if knob {
        let on_top = Isometry3d::from_translation(Vec3::Y * (high + 2.5));
        block(&mut mesh, on_top, Vec3::new(wide * 0.42, 5.0, long * 0.26));
    }
    mesh.build()
}

/// The heads of the nails in a heel.
fn nails() -> Mesh {
    let mut mesh = Builder::default();
    for i in 0..5 {
        let (sin, cos) = (i as f32 / 5.0 * TAU).sin_cos();
        let place = Isometry3d::from_translation(Vec3::new(20.0 * cos, 0.2, 20.0 * sin));
        block(&mut mesh, place, Vec3::new(2.4, 0.6, 2.4));
    }
    mesh.build()
}

/// A small spring clip, seen from its side: two jaws, two handles.
fn clip() -> Vec<(Mesh, Metal)> {
    const WIDE: f32 = 11.0;
    let mut body = Builder::default();
    let mut grips = Builder::default();
    for side in [1.0, -1.0] {
        // The jaw leans to the leather. The handle leans away from it.
        let jaw = Quat::from_rotation_z(side * 0.24);
        let at = Vec3::new(1.0, side * 2.9, 0.0);
        block(&mut body, Isometry3d::new(at, jaw), Vec3::new(13.0, 1.3, WIDE));
        let handle = Quat::from_rotation_z(side * 0.42);
        let at = Vec3::new(13.0, side * 6.4, 0.0);
        block(&mut grips, Isometry3d::new(at, handle), Vec3::new(13.0, 1.6, WIDE * 0.8));
    }
    let back = Isometry3d::from_translation(Vec3::new(7.0, 0.0, 0.0));
    block(&mut body, back, Vec3::new(1.4, 9.0, WIDE));
    vec![(body.build(), Metal::Dark), (grips.build(), Metal::Steel)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faces must look out, else they are not visible.
    fn assert_looks_out(mesh: &Mesh, name: &str) {
        let read = |id| mesh.attribute(id).unwrap().as_float3().unwrap().to_vec();
        let (p, n) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        assert!(p.iter().flatten().all(|v| v.is_finite()), "{name}");
        let i: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let mut good = 0;
        let mut all = 0;
        for t in i.chunks(3) {
            let [a, b, c] = [p[t[0]], p[t[1]], p[t[2]]].map(Vec3::from_array);
            let face = (b - a).cross(c - a);
            if face.length() > 1e-7 {
                all += 1;
                let normal = Vec3::from_array(n[t[0]]) + Vec3::from_array(n[t[1]]);
                good += usize::from(face.dot(normal + Vec3::from_array(n[t[2]])) > 0.0);
            }
        }
        assert!(all > 0 && good * 100 >= all * 97, "{name}: {good} of {all}");
    }

    #[test]
    fn each_part_has_a_model_that_looks_out() {
        for hardware in &catalog().hardware {
            let models = model(&hardware.id);
            let own_drawing = hardware.id.contains("zip") || hardware.id.contains("_lace_");
            assert!(own_drawing || !models.is_empty(), "{}", hardware.id);
            for (mesh, _) in &models {
                assert_looks_out(mesh, &hardware.id);
            }
        }
        for (mesh, _) in clip() {
            assert_looks_out(&mesh, "clip");
        }
    }
}
