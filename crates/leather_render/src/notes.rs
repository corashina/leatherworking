//! The feedback after an exercise, drawn on the leather: a thick light line at a good part, red marks
//! with a number at the places to change, and a thin light line where the exact work is.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use craft::{ItemWork, MarkKind};
use leather_core::Point;
use leather_core::ecs::{BenchSet, to_world};
use leather_data::catalog;

use crate::arrange::{Drawings, PieceDrawing, extent};
use crate::piece_mesh::{Builder, add_band};

/// One mark on the leather, in the space of the bench.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub kind: MarkKind,
    pub line: Vec<Point>,
    pub height_mm: f32,
    /// The number of the change in the text. It starts at 1. 0 for a good part or an exact line.
    pub number: usize,
}

impl Note {
    /// The place for a number: beside the middle of a line, or above a ring. It does not cover them.
    fn number_at(&self) -> Point {
        const BESIDE_MM: f32 = 3.0;
        let line = &self.line;
        let (Some(first), Some(last)) = (line.first(), line.last()) else { return default() };
        let length = first.distance(*last);
        if length < 0.1 {
            let top = line.iter().max_by(|a, b| a.y.total_cmp(&b.y)).copied().unwrap_or_default();
            return Point { y: top.y + BESIDE_MM, ..top };
        }
        let middle = line[line.len() / 2];
        // To the side where the centre of the piece is.
        let side = Point { x: (first.y - last.y) / length, y: (last.x - first.x) / length };
        let sign = if side.x * middle.x + side.y * middle.y > 0.0 { -BESIDE_MM } else { BESIDE_MM };
        Point { x: middle.x + side.x * sign, y: middle.y + side.y * sign }
    }
}

/// Numbers that are nearer than this cover each other.
const NUMBER_MM: f32 = 6.0;

/// Each number once, at a mark of its change. Two changes can be at the same place.
/// The number 0 is at the good part.
pub fn number_places(notes: &[Note]) -> Vec<(usize, Vec3)> {
    let last = notes.iter().map(|note| note.number).max().unwrap_or(0);
    let mut used: Vec<Point> = Vec::new();
    let mut places = Vec::new();
    for number in 0..=last {
        let has = |note: &&Note| note.number == number && note.kind != MarkKind::Exact;
        let mut marks = notes.iter().filter(has).peekable();
        let Some(first) = marks.peek().copied() else { continue };
        let is_free = |note: &&Note| used.iter().all(|p| p.distance(note.number_at()) > NUMBER_MM);
        let note = marks.find(is_free).unwrap_or(first);
        used.push(note.number_at());
        places.push((number, to_world(note.number_at(), note.height_mm)));
    }
    places
}

/// The marks of a finished exercise. A usual item has its 3D form, so it has no marks.
pub fn notes(work: &ItemWork, drawn: &[PieceDrawing]) -> Vec<Note> {
    let is_exercise = catalog().exercises.iter().any(|exercise| exercise.item.id == work.item());
    let Some(piece) = drawn.first().filter(|_| is_exercise && work.step().is_none()) else {
        return Vec::new();
    };
    let feedback = work.feedback();
    let best = feedback.best().into_iter().map(|finding| (0, finding));
    let changes = feedback.first_changes().iter().enumerate().map(|(i, f)| (i + 1, f));
    let height_mm = extent(piece).1;
    best.chain(changes)
        .flat_map(|(number, finding)| finding.marks.iter().map(move |mark| (number, mark)))
        .filter(|(_, mark)| mark.piece == piece.id)
        .map(|(number, mark)| Note {
            kind: mark.kind,
            line: mark.line.clone(),
            height_mm,
            number: if mark.kind == MarkKind::Change { number } else { 0 },
        })
        .collect()
}

pub struct NotesPlugin;

impl Plugin for NotesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare).add_systems(
            Update,
            draw.after(crate::pieces::read_bench)
                .in_set(BenchSet::Draw)
                .run_if(resource_changed::<Drawings>),
        );
    }
}

#[derive(Component)]
struct NoteDrawing(MarkKind);

fn prepare(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    // The red pencil and the white paper of the screens.
    for (kind, color) in [
        (MarkKind::Exact, Color::srgba_u8(247, 248, 246, 190)),
        (MarkKind::Good, Color::srgba_u8(247, 248, 246, 235)),
        (MarkKind::Change, Color::srgba_u8(194, 42, 34, 245)),
    ] {
        commands.spawn((
            NoteDrawing(kind),
            NotShadowCaster,
            Visibility::Hidden,
            Mesh3d::default(),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })),
        ));
    }
}

fn draw(
    drawings: Res<Drawings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: Query<(&NoteDrawing, &mut Mesh3d, &mut Visibility)>,
) {
    for (part, mut mesh, mut visibility) in &mut parts {
        let mut notes = drawings.notes.iter().filter(|note| note.kind == part.0).peekable();
        let any = notes.peek().is_some();
        visibility.set_if_neq(if any { Visibility::Inherited } else { Visibility::Hidden });
        if !any {
            continue;
        }
        // The width, and a height that keeps the red marks on top.
        let (width_mm, lift_mm) = match part.0 {
            MarkKind::Exact => (0.15, 0.03),
            MarkKind::Good => (0.4, 0.05),
            MarkKind::Change => (0.3, 0.07),
        };
        let mut shape = Builder::default();
        for note in notes {
            add_band(&mut shape, &note.line, width_mm, note.height_mm + lift_mm);
        }
        mesh.0 = meshes.add(shape.build());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::robot::{Player, finish};

    use crate::arrange::arrange;

    fn marks(item: &str, player: &Player) -> Vec<Note> {
        let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
        assert!(arrange(&work).notes.is_empty(), "no feedback before the end");
        finish(&mut work, player);
        arrange(&work).notes
    }

    #[test]
    fn a_wrong_exercise_has_numbered_red_marks_on_the_leather() {
        let player = Player { error_mm: 0.8, tension: 0.7 };
        for item in ["practice_straight_cut", "practice_stitch", "practice_round_holes"] {
            let notes = marks(item, &player);
            let red: Vec<_> = notes.iter().filter(|n| n.kind == MarkKind::Change).collect();
            assert!(!red.is_empty() && red.iter().all(|n| n.number > 0), "{item}");
            assert!(notes.iter().all(|n| n.height_mm == 2.0), "{item}: the top of the leather");
            let numbers: Vec<_> = number_places(&notes).iter().map(|(n, _)| *n).collect();
            assert!(numbers.contains(&1), "{item}: {numbers:?}");
        }
    }

    #[test]
    fn a_perfect_exercise_and_a_usual_item_have_no_red_marks() {
        let notes = marks("practice_straight_cut", &Player::PERFECT);
        assert!(notes.iter().all(|n| n.kind == MarkKind::Good) && !notes.is_empty());
        assert!(marks("key_fob", &Player { error_mm: 1.0, tension: 1.0 }).is_empty());
    }
}
