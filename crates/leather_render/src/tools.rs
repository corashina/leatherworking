//! The knife, the chisel and the needle.

use bevy::prelude::*;
use leather_core::Step;
use leather_core::ecs::{BenchSet, MM_TO_WORLD, ToolPose, Work, to_world, world_rotation};

use crate::piece_mesh::Builder;

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_tools).add_systems(Update, draw_tool.in_set(BenchSet::Draw));
    }
}

/// The tool for this step. Its point is at the origin and its long side goes along x.
#[derive(Component)]
struct Tool(Step);

/// A ring of a tool: height, then the middle, half length and half width at that height. In mm.
type Ring = (f32, f32, f32, f32);

fn spawn_tools(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let steel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.79, 0.77),
        metallic: 0.75,
        perceptual_roughness: 0.30,
        ..default()
    });
    let brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.62, 0.32),
        metallic: 1.0,
        perceptual_roughness: 0.36,
        ..default()
    });
    let handle = materials.add(StandardMaterial {
        base_color: Color::srgb(0.27, 0.13, 0.065),
        perceptual_roughness: 0.42,
        ..default()
    });
    // The blade leans back, so the player sees the line in front of it.
    let knife = [
        (
            steel.clone(),
            4,
            vec![
                (0.0, 0.0, 0.05, 0.02),
                (4.0, -2.8, 2.6, 0.18),
                (13.0, -8.5, 5.0, 0.42),
                (26.0, -16.0, 5.0, 0.55),
            ],
        ),
        (brass.clone(), 20, vec![(25.0, -15.5, 5.6, 3.6), (31.0, -19.0, 5.8, 3.9)]),
        (
            handle,
            20,
            vec![
                (31.0, -19.0, 4.4, 3.2),
                (48.0, -29.0, 5.2, 4.2),
                (90.0, -54.0, 5.4, 4.4),
                (122.0, -73.0, 4.8, 3.9),
                (128.0, -76.5, 3.0, 2.4),
            ],
        ),
    ];
    let chisel = [
        (
            steel.clone(),
            4,
            vec![
                (0.0, 0.0, 1.15, 0.05),
                (1.6, 0.0, 1.3, 0.30),
                (9.0, 0.0, 1.5, 0.75),
                (13.0, 0.0, 3.2, 2.6),
            ],
        ),
        (
            steel.clone(),
            24,
            vec![
                (13.0, 0.0, 4.2, 4.2),
                (14.0, 0.0, 4.8, 4.8),
                (84.0, 0.0, 4.8, 4.8),
                (85.5, 0.0, 4.0, 4.0),
            ],
        ),
    ];
    let needle = [(
        steel,
        12,
        vec![
            (0.0, 0.0, 0.05, 0.05),
            (4.0, -1.6, 0.34, 0.34),
            (36.0, -14.4, 0.42, 0.42),
            (42.0, -16.8, 0.50, 0.26),
            (44.0, -17.6, 0.2, 0.12),
        ],
    )];
    let groups = [
        (Step::Cut, knife.to_vec()),
        (Step::Punch, chisel.to_vec()),
        (Step::Stitch, needle.to_vec()),
    ];
    for (step, parts) in groups {
        commands.spawn((Tool(step), Transform::default(), Visibility::Hidden)).with_children(
            |tool| {
                for (material, sides, rings) in parts {
                    tool.spawn((
                        Mesh3d(meshes.add(ring_mesh(&rings, sides))),
                        MeshMaterial3d(material),
                    ));
                }
            },
        );
    }
}

fn draw_tool(
    work: Res<Work>,
    pose: Res<ToolPose>,
    mut tools: Query<(&Tool, &mut Transform, &mut Visibility)>,
) {
    let finite = pose.at.is_finite() && pose.lift_mm.is_finite() && pose.angle_rad.is_finite();
    for (tool, mut place, mut visibility) in &mut tools {
        let show = pose.visible && finite && tool.0 == work.0.step;
        visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            place.translation = to_world(pose.at, work.0.spec.thickness_mm + pose.lift_mm);
            place.rotation = world_rotation(pose.angle_rad);
        }
    }
}

/// Joins rings into a closed solid. Four sides make a flat blade, more sides make a round part.
fn ring_mesh(rings: &[Ring], sides: usize) -> Mesh {
    let mut mesh = Builder::default();
    let flat = sides == 4;
    let at = |ring: Ring, s: usize| {
        let turn = s as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(ring.1 + ring.2 * turn.cos(), ring.0, -ring.3 * turn.sin()) * MM_TO_WORLD
    };
    for pair in rings.windows(2) {
        for s in 0..sides {
            let p = [at(pair[0], s), at(pair[0], s + 1), at(pair[1], s + 1), at(pair[1], s)];
            let face = (p[2] - p[0]).cross(p[3] - p[1]);
            let k = [0, 1, 2, 3].map(|i| {
                let turn = (s + usize::from(i == 1 || i == 2)) as f32 / sides as f32
                    * std::f32::consts::TAU;
                let r = pair[0];
                let round = Vec3::new(turn.cos() / r.2.max(0.01), 0.0, -turn.sin() / r.3.max(0.01));
                let slope = face.normalize_or(Vec3::Y).y;
                let normal =
                    if flat { face } else { round.normalize_or(Vec3::X) + Vec3::Y * slope };
                mesh.add(p[i], normal, [0.0; 2], [0.0; 2])
            });
            mesh.quad(k[0], k[1], k[2], k[3]);
        }
    }
    for (ring, normal) in [(rings[0], Vec3::NEG_Y), (rings[rings.len() - 1], Vec3::Y)] {
        let k: Vec<u32> =
            (0..sides).map(|s| mesh.add(at(ring, s), normal, [0.0; 2], [0.0; 2])).collect();
        for s in 1..sides - 1 {
            if normal.y > 0.0 {
                mesh.triangle(k[0], k[s], k[s + 1]);
            } else {
                mesh.triangle(k[0], k[s + 1], k[s]);
            }
        }
    }
    mesh.build()
}
