//! What is in the room. The picture is out of focus, so simple shapes are sufficient.

use crate::trace::{Form, Lamp, Paint, Rng, Scene, Thing, V, Window, v};
use crate::walls::{HIGH, LOW};

const PLASTER: V = v(0.58, 0.49, 0.37);
const DARK_WOOD: V = v(0.12, 0.066, 0.038);
const WOOD: V = v(0.27, 0.155, 0.083);
const STEEL: V = v(0.34, 0.35, 0.36);
const FRAME: V = v(0.20, 0.12, 0.07);

/// Colours of leather: undyed, tan, brown, red brown, black, green, dark blue.
const LEATHERS: [V; 8] = [
    v(0.62, 0.42, 0.26),
    v(0.46, 0.22, 0.09),
    v(0.30, 0.13, 0.055),
    v(0.17, 0.075, 0.04),
    v(0.24, 0.045, 0.03),
    v(0.035, 0.03, 0.03),
    v(0.07, 0.115, 0.065),
    v(0.045, 0.07, 0.12),
];

#[derive(Default)]
struct List(Vec<Thing>);

impl List {
    fn add(&mut self, form: Form, paint: Paint) {
        self.0.push(Thing { form, paint, shown: true });
    }

    fn block(&mut self, low: [f32; 3], high: [f32; 3], color: V) {
        self.add(Form::Box { low: low.into(), high: high.into() }, Paint::Plain(color));
    }

    fn boards(&mut self, low: [f32; 3], high: [f32; 3], color: V, axis: usize, wide: f32) {
        let form = Form::Box { low: low.into(), high: high.into() };
        self.add(form, Paint::Boards { color, axis, wide });
    }

    fn rod(&mut self, middle: [f32; 3], axis: usize, radius: f32, half: f32, color: V) {
        let form = Form::Cylinder { middle: middle.into(), axis, radius, half };
        self.add(form, Paint::Plain(color));
    }

    fn ball(&mut self, middle: [f32; 3], half: [f32; 3], color: V) {
        self.add(Form::Ball { middle: middle.into(), half: half.into() }, Paint::Plain(color));
    }
}

pub fn scene() -> Scene {
    let mut l = List::default();
    let mut rng = Rng::new(5);
    let [x0, y0, z0] = LOW;
    let [x1, y1, z1] = HIGH;
    // The walls, then the floor and the ceiling as thin boxes in front of them.
    l.block([x0 - 1.0, y0 - 1.0, z0 - 1.0], [x1 + 1.0, y1 + 1.0, z1 + 1.0], PLASTER);
    l.boards([x0 - 0.5, y0 - 0.5, z0 - 0.5], [x1 + 0.5, y0, z1 + 0.5], v(0.23, 0.135, 0.075), 0, 14.0);
    // Dark boards on the lower part of the walls.
    let green = v(0.085, 0.115, 0.08);
    l.boards([x0 - 0.5, y0, z0 - 0.5], [x1, -2.0, z0], green, 0, 11.0);
    l.boards([x0 - 0.5, y0, z0], [x0, -2.0, z1], green, 2, 11.0);
    l.boards([x1, y0, z0], [x1 + 0.5, -2.0, z1], green, 2, 11.0);
    l.boards([x0, y0, z1], [x1, -2.0, z1 + 0.5], green, 0, 11.0);
    l.block([x0, -2.0, z0], [x1, 1.0, z0 + 1.6], green);
    l.block([x0, -2.0, z0], [x0 + 1.6, 1.0, z1], green);
    // Beams on the ceiling.
    for i in 0..5 {
        let z = -150.0 + 105.0 * i as f32;
        l.block([x0, y1 - 15.0, z - 7.0], [x1, y1, z + 7.0], DARK_WOOD);
    }

    let mut windows = Vec::new();
    // The window in the back wall and the window in the left wall.
    let light = v(9.6, 9.4, 8.8);
    let back = (v(-190.0, 14.0, z0 + 0.6), v(-74.0, 146.0, z0 + 0.6));
    let left = (v(x0 + 0.6, 14.0, -170.0), v(x0 + 0.6, 146.0, -40.0));
    for ((low, high), normal) in [(back, v(0.0, 0.0, 1.0)), (left, v(1.0, 0.0, 0.0))] {
        let thin = normal * 0.3;
        l.add(Form::Box { low: low - thin, high: high + thin }, Paint::Outside);
        windows.push(Window { low: low + thin * 1.5, high: high + thin * 1.5, normal, light });
        let along = v(normal.z, 0.0, normal.x);
        let size = high - low;
        let long = size.dot(along);
        let mut bar = |from: f32, to: f32, y: (f32, f32), deep: f32| {
            let a = low + along * from + v(0.0, y.0, 0.0) - normal * 0.2;
            let b = low + along * to + v(0.0, y.1, 0.0) + normal * deep;
            l.add(Form::Box { low: a, high: b }, Paint::Plain(FRAME));
        };
        bar(-6.0, 0.0, (-5.0, size.y + 6.0), 5.0);
        bar(long, long + 6.0, (-5.0, size.y + 6.0), 5.0);
        bar(-6.0, long + 6.0, (size.y, size.y + 6.0), 5.0);
        bar(-9.0, long + 9.0, (-5.0, 0.0), 20.0);
        bar(long / 2.0 - 3.2, long / 2.0 + 3.2, (0.0, size.y), 3.0);
        for k in [1.0, 2.0] {
            bar(0.0, long, (size.y * k / 3.0 - 2.3, size.y * k / 3.0 + 2.3), 2.6);
        }
    }
    plant(&mut l, &mut rng, [-168.0, 14.0, z0 + 12.0], 1.0);
    plant(&mut l, &mut rng, [x0 + 13.0, 14.0, -62.0], 0.75);
    for (x, high, color) in [
        (-126.0, 15.0, v(0.33, 0.15, 0.05)),
        (-114.0, 11.0, v(0.09, 0.14, 0.10)),
        (-100.0, 18.0, v(0.40, 0.33, 0.22)),
    ] {
        l.rod([x, 14.0 + high / 2.0, z0 + 11.0], 1, 4.4, high / 2.0, color);
        l.rod([x, 15.5 + high, z0 + 11.0], 1, 2.0, 2.0, DARK_WOOD);
    }

    tool_wall(&mut l, &mut rng, z0);
    leather_rolls(&mut l, &mut rng, z0);

    // Hides on a rail at the left wall.
    l.rod([x0 + 16.0, 118.0, 105.0], 2, 1.6, 78.0, STEEL);
    for i in 0..7 {
        let z = 36.0 + 23.0 * i as f32;
        let color = LEATHERS[[0, 2, 1, 5, 4, 3, 6][i]];
        let low = rng.range(-20.0, 25.0);
        let half = rng.range(8.0, 11.5);
        l.block([x0 + 12.0, low, z - half], [x0 + 15.0, 118.0, z + half], color);
        l.block([x0 + 17.0, low + 22.0, z - half + 2.0], [x0 + 20.0, 118.0, z + half - 1.0], color);
    }
    l.block([x0, y0, 40.0], [x0 + 46.0, -40.0, 170.0], WOOD);
    for i in 0..4 {
        let z = 56.0 + 32.0 * i as f32;
        l.rod([x0 + 24.0, -31.0, z], 0, 9.0, 20.0, rng.pick(&LEATHERS));
    }

    // A door, an apron and a shelf with bags at the right wall.
    l.boards([x1 - 3.0, y0, 120.0], [x1, 122.0, 212.0], WOOD, 2, 15.0);
    l.block([x1 - 5.0, y0, 113.0], [x1, 129.0, 120.0], DARK_WOOD);
    l.block([x1 - 5.0, y0, 212.0], [x1, 129.0, 219.0], DARK_WOOD);
    l.block([x1 - 5.0, 122.0, 120.0], [x1, 129.0, 212.0], DARK_WOOD);
    l.ball([x1 - 7.0, 12.0, 128.0], [3.0; 3], v(0.5, 0.36, 0.14));
    l.block([x1 - 6.0, -10.0, 66.0], [x1 - 2.0, 78.0, 98.0], LEATHERS[2]);
    for (y, z, color) in [(48.0, -84.0, 1), (48.0, -42.0, 5), (48.0, 2.0, 4), (100.0, -70.0, 0)] {
        l.block([x1 - 27.0, y, z - 16.0], [x1 - 6.0, y + 24.0, z + 16.0], LEATHERS[color]);
        l.ball([x1 - 17.0, y + 24.0, z], [3.0, 13.0, 11.0], LEATHERS[color] * 0.8);
    }
    for i in 0..5 {
        let z = -36.0 + 13.0 * i as f32;
        l.rod([x1 - 16.0, 108.0, z], 1, 4.6, 8.0, rng.pick(&LEATHERS) * 0.9);
    }
    for y in [47.0, 99.0] {
        l.block([x1 - 30.0, y - 3.0, -110.0], [x1, y, 30.0], WOOD);
    }

    // A cabinet and a chair at the wall behind the player.
    l.boards([-150.0, y0, z1 - 48.0], [-10.0, 104.0, z1], DARK_WOOD, 0, 35.0);
    l.block([40.0, y0 + 26.0, z1 - 78.0], [122.0, y0 + 48.0, z1 - 10.0], LEATHERS[3]);
    l.block([40.0, y0 + 26.0, z1 - 24.0], [122.0, 10.0, z1 - 8.0], LEATHERS[3]);
    l.ball([42.0, y0 + 56.0, z1 - 44.0], [9.0, 8.0, 32.0], LEATHERS[3]);
    l.ball([120.0, y0 + 56.0, z1 - 44.0], [9.0, 8.0, 32.0], LEATHERS[3]);
    l.block([30.0, 50.0, z1 - 3.0], [76.0, 108.0, z1], DARK_WOOD);
    l.block([34.0, 54.0, z1 - 3.5], [72.0, 104.0, z1], v(0.45, 0.42, 0.34));
    l.block([92.0, 58.0, z1 - 3.0], [128.0, 104.0, z1], DARK_WOOD);
    l.block([96.0, 62.0, z1 - 3.5], [124.0, 100.0, z1], v(0.30, 0.36, 0.34));

    // The bench stops light, but the game draws it.
    let mut hidden = List::default();
    hidden.block([-70.0, -4.2, -33.0], [70.0, 0.0, 33.0], WOOD * 0.6);
    for (x, z) in [(-60.0, -26.0), (60.0, -26.0), (-60.0, 26.0), (60.0, 26.0)] {
        hidden.block([x - 4.0, y0, z - 4.0], [x + 4.0, -4.2, z + 4.0], WOOD * 0.6);
    }
    l.0.extend(hidden.0.into_iter().map(|t| Thing { shown: false, ..t }));

    let lamp_at = v(19.0, 21.0, 9.0);
    let lamp = Lamp {
        at: lamp_at,
        to: (V::ZERO - lamp_at).unit(),
        edge: 0.62f32.cos(),
        light: v(1.0, 0.62, 0.3) * 2600.0,
    };
    Scene::new(l.0, windows, lamp)
}

fn plant(l: &mut List, rng: &mut Rng, [x, y, z]: [f32; 3], size: f32) {
    l.rod([x, y + 6.0 * size, z], 1, 7.0 * size, 6.0 * size, v(0.42, 0.17, 0.09));
    for _ in 0..70 {
        let (turn, out) = (rng.range(0.0, 6.28), rng.range(1.0, 15.0) * size);
        let up = (12.0 + rng.range(2.0, 30.0) * (1.0 - out / (24.0 * size))) * size;
        let leaf = [rng.range(1.2, 3.6) * size, rng.range(1.0, 3.6) * size, 2.4 * size];
        let color = v(0.07, 0.16, 0.045) * rng.range(0.7, 1.8);
        l.ball([x + out * turn.cos(), y + up, z + out * turn.sin() * 0.6], leaf, color);
    }
}

/// A dark board with tools on hooks, and a shelf with jars above it.
fn tool_wall(l: &mut List, rng: &mut Rng, z0: f32) {
    l.boards([-44.0, 12.0, z0], [112.0, 92.0, z0 + 3.0], WOOD * 0.62, 1, 13.0);
    let z = z0 + 5.5;
    let handles = [WOOD * 1.7, v(0.42, 0.25, 0.11), v(0.10, 0.05, 0.03), v(0.45, 0.06, 0.03)];
    for (row, count) in [(80.0, 15), (46.0, 12)] {
        for i in 0..count {
            let wide = 150.0 / count as f32;
            let x = -38.0 + wide * (i as f32 + 0.5) + rng.range(-1.5, 1.5);
            let (handle, blade) = (rng.range(8.0, 12.0), rng.range(6.0, 15.0));
            let color = rng.pick(&handles);
            l.rod([x, row - handle / 2.0, z], 1, rng.range(1.0, 1.7), handle / 2.0, color);
            match i % 5 {
                // Hammers and mallets.
                1 => l.rod([x, row + 2.0, z], 0, 2.7, 5.0, rng.pick(&[STEEL, WOOD * 1.5])),
                // Round knives.
                3 => l.rod([x, row - handle - 6.0, z], 2, 6.5, 0.4, STEEL * 1.6),
                _ => {
                    let half = rng.range(0.6, 1.6);
                    let top = row - handle;
                    l.block([x - half, top - blade, z - 0.4], [x + half, top, z + 0.4], STEEL * 1.5);
                }
            }
        }
    }
    l.block([-50.0, 107.0, z0], [118.0, 110.0, z0 + 25.0], WOOD);
    let mut x = -44.0;
    while x < 108.0 {
        let wide = rng.range(5.0, 11.0);
        let high = rng.range(8.0, 21.0);
        let middle = [x + wide / 2.0, 110.0 + high / 2.0, z0 + 13.0];
        let jars =
            [v(0.45, 0.38, 0.27), v(0.38, 0.16, 0.05), v(0.10, 0.16, 0.12), v(0.55, 0.50, 0.42)];
        if rng.unit() < 0.6 {
            l.rod(middle, 1, wide / 2.0, high / 2.0, rng.pick(&jars));
            l.rod([middle[0], 111.0 + high, middle[2]], 1, wide * 0.36, 1.2, DARK_WOOD);
        } else {
            let color = rng.pick(&LEATHERS);
            l.block([x, 110.0, z0 + 3.0], [x + wide, 110.0 + high, z0 + 20.0], color);
        }
        x += wide + rng.range(0.6, 6.0);
    }
}

/// Rolls of leather in a rack. The player sees their round ends.
fn leather_rolls(l: &mut List, rng: &mut Rng, z0: f32) {
    let (left, right, top) = (132.0, 244.0, 104.0);
    let front = z0 + 52.0;
    l.block([left, LOW[1], z0], [right, top, z0 + 2.0], DARK_WOOD * 0.7);
    for i in 0..=4 {
        let x = left + (right - left) * i as f32 / 4.0;
        l.block([x - 1.3, LOW[1], z0], [x + 1.3, top, front], WOOD);
    }
    for row in 0..=6 {
        let y = LOW[1] + (top - LOW[1]) * row as f32 / 6.0;
        l.block([left, y - 1.3, z0], [right, y + 1.3, front], WOOD);
        if row == 6 {
            continue;
        }
        for column in 0..4 {
            let x = left + (right - left) * (column as f32 + 0.5) / 4.0;
            for (dx, dy) in [(-6.4, 7.4), (6.4, 7.4), (-5.8, 20.0), (6.2, 20.2)] {
                if rng.unit() < 0.86 {
                    let radius = rng.range(4.6, 6.2);
                    let color = rng.pick(&LEATHERS);
                    let end = front + rng.range(-9.0, 5.0);
                    let half = (end - z0 - 3.0) / 2.0;
                    let at = [x + dx, y + dy, z0 + 3.0 + half];
                    l.rod(at, 2, radius, half, color);
                    // The dark middle of the roll.
                    l.rod([at[0], at[1], end], 2, radius * 0.3, 0.4, v(0.02, 0.015, 0.01));
                }
            }
        }
    }
}
