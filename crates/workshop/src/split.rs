//! Cuts the room into parts. The camera at the bench sees only some of them, and the graphics card
//! has no work with the others.

use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

/// The size of a part, in cm.
const PART_CM: f32 = 160.0;
/// The parts of a wall or of the floor can be large. A part with one of them would be too large.
const LARGE_CM: f32 = 60.0;

/// All triangles of the mesh, in some smaller meshes.
pub(crate) fn split(mesh: &Mesh) -> Vec<Mesh> {
    let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3());
    let (Some(places), Some(order)) = (places, mesh.indices()) else {
        return vec![mesh.clone()];
    };
    let order: Vec<u32> = order.iter().map(|i| i as u32).collect();
    // `None` has the large triangles.
    let mut parts: BTreeMap<Option<[i32; 3]>, Vec<u32>> = BTreeMap::new();
    for triangle in order.as_chunks::<3>().0 {
        let corners = triangle.map(|i| Vec3::from(places[i as usize]));
        let (low, high) = corners
            .iter()
            .fold((corners[0], corners[0]), |(low, high), p| (low.min(*p), high.max(*p)));
        let cell = ((low + high) / 2.0 / PART_CM).floor().as_ivec3().to_array();
        let part = ((high - low).max_element() < LARGE_CM).then_some(cell);
        parts.entry(part).or_default().extend(triangle);
    }
    let mut numbers = vec![u32::MAX; places.len()];
    parts.into_values().map(|order| part(mesh, order, &mut numbers)).collect()
}

/// The part with these triangles, and only the points that they use. All `numbers` are `u32::MAX`
/// before and after.
fn part(mesh: &Mesh, mut order: Vec<u32>, numbers: &mut [u32]) -> Mesh {
    let mut points = Vec::new();
    for i in &mut order {
        let number = &mut numbers[*i as usize];
        if *number == u32::MAX {
            *number = points.len() as u32;
            points.push(*i as usize);
        }
        *i = *number;
    }
    for point in &points {
        numbers[*point] = u32::MAX;
    }
    let mut part = Mesh::new(mesh.primitive_topology(), RenderAssetUsages::RENDER_WORLD);
    for (attribute, values) in mesh.attributes() {
        part.insert_attribute(*attribute, some(values, &points));
    }
    part.with_inserted_indices(Indices::U32(order))
}

fn some(values: &VertexAttributeValues, points: &[usize]) -> VertexAttributeValues {
    use VertexAttributeValues::{Float32x2, Float32x3, Float32x4, Unorm8x4};
    fn pick<T: Copy>(values: &[T], points: &[usize]) -> Vec<T> {
        points.iter().map(|i| values[*i]).collect()
    }
    match values {
        Float32x2(values) => Float32x2(pick(values, points)),
        Float32x3(values) => Float32x3(pick(values, points)),
        Float32x4(values) => Float32x4(pick(values, points)),
        Unorm8x4(values) => Unorm8x4(pick(values, points)),
        _ => unreachable!("`read_mesh` makes only these four"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::{MESH, read_mesh};

    /// The corners of all triangles, with all their values, in a fixed sequence.
    fn corners(mesh: &Mesh) -> Vec<String> {
        let order: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let bytes: Vec<(usize, &[u8])> = mesh
            .attributes()
            .map(|(a, values)| (a.format.size() as usize, values.get_bytes()))
            .collect();
        let corner = |i: &usize| {
            let values = bytes.iter().map(|(size, all)| &all[i * size..(i + 1) * size]);
            format!("{:?}", values.collect::<Vec<_>>())
        };
        let triangle = |t: &[usize]| t.iter().map(corner).collect::<String>();
        order.chunks(3).map(triangle).collect()
    }

    #[test]
    fn the_parts_have_all_triangles() {
        // The walls and all things of a corner of the room are enough here.
        let room = read_mesh(MESH);
        let order: Vec<u32> = room.indices().unwrap().iter().map(|i| i as u32).collect();
        let points = room.count_vertices();
        let some = part(&room, order[..60_000].to_vec(), &mut vec![u32::MAX; points]);
        let parts = split(&some);
        let (mut before, mut after) =
            (corners(&some), parts.iter().flat_map(corners).collect::<Vec<_>>());
        before.sort();
        after.sort();
        assert!(before == after);
    }

    #[test]
    fn the_room_has_some_small_parts() {
        let parts = split(&read_mesh(MESH));
        assert!((20..=70).contains(&parts.len()), "{}", parts.len());
        // The first part has the large triangles.
        let large = parts[0].indices().unwrap().len();
        assert!(large < 60_000, "{large}");
        for part in &parts[1..] {
            let places = part.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let (low, high) = places.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
                (low.min(Vec3::from(*p)), high.max(Vec3::from(*p)))
            });
            assert!((high - low).max_element() <= PART_CM + LARGE_CM);
        }
    }
}
