//! Checks on every model: the tools, a stamp, the needle, the anvil and the bench.

use std::collections::HashSet;

use bevy::math::{Mat3, Vec3};
use tool_models::{Model, Motion, ToolKind, ToolModel, build, picture};

/// The most triangles for one model. All models together must stay below `MAX_ALL`.
/// The game never draws all of them at the same time.
const MAX_ONE: usize = 150_000;
const MAX_ALL: usize = 3_000_000;

fn all() -> Vec<Model> {
    let mut models: Vec<Model> = ToolKind::ALL.map(Model::Tool).to_vec();
    models.extend([Model::Stamp('A'), Model::Needle, Model::RivetAnvil, Model::Bench]);
    models
}

/// Makes every model, four at the same time, and collects what `check` finds.
fn check_all(check: impl Fn(Model, &ToolModel) -> Vec<String> + Sync) {
    let models = all();
    let faults: Vec<String> = std::thread::scope(|s| {
        let work: Vec<_> = (0..4)
            .map(|n| {
                let (models, check) = (&models, &check);
                s.spawn(move || {
                    models
                        .iter()
                        .skip(n)
                        .step_by(4)
                        .flat_map(|&m| {
                            check(m, &build(m)).into_iter().map(move |f| format!("{}: {f}", m.id()))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn ids_are_the_ids_of_the_tool_data() {
    let tools = leather_data::Catalog::load().expect("the tool data must load").tools;
    for tool in tools.iter().filter(|t| t.stage == 1) {
        assert!(ToolKind::from_id(&tool.id).is_some(), "{} has no model", tool.id);
    }
    for kind in ToolKind::ALL {
        assert!(tools.iter().any(|t| t.id == kind.id()), "{} is not in the data", kind.id());
    }
    for m in all() {
        assert_eq!(Model::from_id(&m.id()), Some(m));
    }
    assert_eq!(Model::from_id("spoon"), None);
}

#[test]
fn meshes_are_good() {
    check_all(|_, model| {
        let mut faults = Vec::new();
        for (part, _) in model.placed_parts() {
            let f = part.shape.finish();
            let n = f.positions.len();
            let mut check = |good: bool, text: &str| {
                if !good {
                    faults.push(format!("{} {text}", part.name));
                }
            };
            check(!f.triangles.is_empty(), "has no triangles");
            check(f.normals.len() == n && f.uvs.len() == n && f.marks.len() == n, "has bad lists");
            check(f.positions.iter().all(|p| p.is_finite()), "has a point that is not a number");
            check(f.normals.iter().all(|v| (v.length() - 1.0).abs() < 1e-3), "has a bad normal");
            check(f.triangles.iter().flatten().all(|&i| (i as usize) < n), "has a bad index");
        }
        faults
    });
}

#[test]
fn models_stay_small_enough() {
    let count = std::sync::atomic::AtomicUsize::new(0);
    check_all(|_, model| {
        let n = model.triangle_count();
        count.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
        if n > MAX_ONE { vec![format!("{n} triangles")] } else { vec![] }
    });
    let count = count.into_inner();
    assert!(count < MAX_ALL, "{count} triangles in all");
}

/// The bench is always in the picture.
#[test]
fn the_bench_has_few_triangles() {
    assert!(build(Model::Bench).triangle_count() < 25_000);
}

#[test]
fn tools_lie_on_the_bench() {
    check_all(|kind, model| {
        if kind == Model::Bench {
            return vec![];
        }
        let place = model.rest();
        let points = model.placed_parts().flat_map(|(part, t)| {
            part.shape.clone().placed(place * t).finish().positions.into_iter()
        });
        let low = points.fold(f32::MAX, |low, p| low.min(p.y));
        if low.abs() > 0.01 { vec![format!("the lowest point is at {low} cm")] } else { vec![] }
    });
}

#[test]
fn joints_and_views_are_good() {
    check_all(|_, model| {
        let mut faults = Vec::new();
        for j in &model.joints {
            let (low, high) = j.range;
            if !(low < high && low <= j.start && j.start <= high) {
                faults.push(format!("joint {} has a bad range", j.name));
            }
            if (j.axis.length() - 1.0).abs() > 1e-3 {
                faults.push(format!("joint {} has a bad axis", j.name));
            }
        }
        let names: HashSet<_> = model.joints.iter().map(|j| j.name).collect();
        if names.len() < model.joints.len() {
            faults.push("two joints have the same name".into());
        }
        if model.views.is_empty() {
            faults.push("no view for the tool book".into());
        }
        for v in &model.views {
            if !(v.width > 0.0 && v.from.length() > 0.0 && v.at.is_finite()) {
                faults.push(format!("view {} is bad", v.name));
            }
        }
        faults
    });
}

/// The tips of the divider must open to the distance that the player sets.
#[test]
fn divider_opens_to_the_set_distance() {
    let model = build(Model::Tool(ToolKind::WingDivider));
    let leg = |name: &str| model.joints.iter().find(|j| j.name == name).unwrap();
    let length = leg("left_leg").origin.y;
    for distance in [0.4_f32, 1.0, 3.0, 5.0] {
        let angle = (distance / 2.0 / length).asin().to_degrees();
        let tip = |name: &str| {
            let j = leg(name);
            assert_eq!(j.motion, Motion::Turn);
            let place = j.motion.place(j.origin, j.axis, angle);
            let turn = Mat3::from_quat(place.rotation);
            place.translation + turn * (Vec3::ZERO - j.origin)
        };
        let open = tip("left_leg").distance(tip("right_leg"));
        assert!((open - distance).abs() < 0.01, "set {distance} cm, got {open} cm");
    }
}

#[test]
fn each_tool_has_a_small_picture() {
    for kind in ToolKind::ALL {
        let file = picture(kind.id()).unwrap_or_else(|| panic!("{} has no picture", kind.id()));
        // The first block of a PNG file starts with the width and the height.
        let number = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!((number(16), number(20)), (480, 320), "{}", kind.id());
        assert!(file.len() < 110_000, "{}: {} bytes", kind.id(), file.len());
    }
    assert!(picture("no_tool").is_none());
}
