//! The split ring: a steel wire that goes around two times.

use std::f32::consts::TAU;

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;

use crate::piece_mesh::Builder;

/// All split rings are 3 mm high, and the wire is half as high as the ring.
pub const WIRE_MM: f32 = 1.5;

/// The circle in the middle of the wire. `None`: this is not a split ring.
pub fn ring_radius_mm(hardware: &str) -> Option<f32> {
    let outside: f32 = hardware.strip_prefix("split_ring_")?.parse().ok()?;
    Some((outside - WIRE_MM) / 2.0)
}

const STEPS: usize = 192;
const SIDES: usize = 10;

/// The ring lies flat. Its centre is 0,0,0.
pub fn ring_mesh(radius_mm: f32) -> Mesh {
    let mut mesh = Builder::default();
    let tube = WIRE_MM / 2.0 * 0.96;
    for i in 0..=STEPS {
        let part = i as f32 / STEPS as f32;
        // A small gap between the two ends of the wire.
        let turn = part * TAU * 1.985;
        // The wire goes from the lower round to the upper round in a short part.
        let up = ((part - 0.5) / 0.05 + 0.5).clamp(0.0, 1.0);
        let up = up * up * (3.0 - 2.0 * up) - 0.5;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        // The two ends are round.
        let end = (part.min(1.0 - part) * STEPS as f32 / 3.0).min(1.0);
        let size = tube * (1.0 - (1.0 - end) * (1.0 - end)).max(0.0).sqrt();
        for s in 0..=SIDES {
            let (sin, cos) = (s as f32 / SIDES as f32 * TAU).sin_cos();
            let normal = out * cos + Vec3::Y * sin;
            let at = out * radius_mm + Vec3::Y * up * WIRE_MM + normal * size;
            mesh.add(at * MM_TO_WORLD, normal, [part, s as f32 / SIDES as f32], [0.0; 2]);
        }
    }
    let row = SIDES as u32 + 1;
    for i in 0..STEPS as u32 {
        for s in 0..SIDES as u32 {
            let k = i * row + s;
            mesh.quad(k, k + 1, k + row + 1, k + row);
        }
    }
    mesh.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_has_its_size_and_looks_out() {
        let mesh = ring_mesh(ring_radius_mm("split_ring_32").unwrap());
        let read = |id| mesh.attribute(id).unwrap().as_float3().unwrap().to_vec();
        let (p, n) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        let size = |k: usize| {
            let values = p.iter().map(|p| p[k]);
            values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
        };
        assert!((size(0) - 3.2).abs() < 0.02 && (size(1) - 0.3).abs() < 0.02);
        let i: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let good = i.chunks(3).filter(|t| {
            let [a, b, c] = [p[t[0]], p[t[1]], p[t[2]]].map(Vec3::from_array);
            (b - a).cross(c - a).dot(Vec3::from_array(n[t[0]])) > 0.0
        });
        assert!(good.count() * 100 > i.len() / 3 * 97);
    }
}
