//! Raised letters and numbers: ruler numbers, stamp faces and maker's marks.
//! We drew this simple letter form for the game, so no font file is necessary.

use bevy::math::{Vec2, Vec3};

use crate::outline::smooth;
use crate::shape::Shape;

/// Lines on a grid of 4 wide and 6 high. `~` starts a curve, and `|` starts a new line.
fn strokes(c: char) -> &'static str {
    match c {
        '0' => "~2,6 3.5,5.2 4,3 3.5,.8 2,0 .5,.8 0,3 .5,5.2 2,6",
        '1' => ".6,4.8 2.2,6 2.2,0|.8,0 3.6,0",
        '2' => "~.2,4.6 .7,5.6 2,6 3.4,5.6 3.8,4.4 3.2,3.1 1.6,1.5 .2,0|.2,0 4,0",
        '3' => {
            "~.3,5.2 1.1,5.9 2.2,6 3.4,5.5 3.6,4.5 3.1,3.5 1.8,3.2|~1.8,3.2 3.3,2.9 4,1.7 3.5,.5 2.1,0 .9,.1 0,.9"
        }
        '4' => "3,0 3,6 0,1.8 4,1.8",
        '5' => "3.6,6 .7,6 .4,3.3|~.4,3.3 1.4,3.8 2.6,3.7 3.7,2.9 3.9,1.7 3.2,.4 1.9,0 .8,.2 0,.9",
        '6' => {
            "~3.4,5.6 2.4,6 1.1,5.4 .3,3.8 .1,2 .7,.5 2,0 3.4,.5 3.9,1.9 3.4,3.2 2.1,3.7 .8,3.2 .1,2"
        }
        '7' => "0,6 4,6 1.4,0",
        '8' => {
            "~2,3.2 .7,3.7 .4,4.7 .9,5.7 2,6 3.1,5.7 3.6,4.7 3.3,3.7 2,3.2 .6,2.7 0,1.6 .6,.4 2,0 3.4,.4 4,1.6 3.4,2.7 2,3.2"
        }
        '9' => {
            "~.6,.4 1.6,0 2.9,.6 3.7,2.2 3.9,4 3.3,5.5 2,6 .6,5.5 .1,4.1 .6,2.8 1.9,2.3 3.2,2.8 3.9,4"
        }
        'A' => "0,0 2,6 4,0|.7,2 3.3,2",
        'B' => {
            "0,0 0,6 2,6|~2,6 3.3,5.7 3.7,4.6 3.3,3.5 2,3.2|0,3.2 2,3.2|~2,3.2 3.5,2.8 4,1.6 3.5,.4 2,0|0,0 2,0"
        }
        'C' => "~4,4.9 3.2,5.7 2.1,6 .7,5.2 0,3 .7,.8 2.1,0 3.2,.3 4,1.1",
        'D' => "0,0 0,6 1.7,6|~1.7,6 3.3,5.3 4,3 3.3,.7 1.7,0|0,0 1.7,0",
        'E' => "3.8,6 0,6 0,0 3.8,0|0,3.1 3,3.1",
        'F' => "3.8,6 0,6 0,0|0,3.1 3,3.1",
        'G' => "~4,4.9 3.2,5.7 2.1,6 .7,5.2 0,3 .7,.8 2.1,0 3.4,.4 4,1.2|2.4,2.7 4,2.7 4,1.2",
        'H' => "0,0 0,6|4,0 4,6|0,3.1 4,3.1",
        'I' => "2,0 2,6|1,0 3,0|1,6 3,6",
        'J' => "3.4,6 3.4,1.8|~3.4,1.8 3,.5 1.8,0 .6,.5 .2,1.7",
        'K' => "0,0 0,6|3.9,6 0,2.4|1.3,3.6 4,0",
        'L' => "0,6 0,0 3.7,0",
        'M' => "0,0 0,6 2,1.8 4,6 4,0",
        'N' => "0,0 0,6 4,0 4,6",
        'Ñ' => "0,0 0,5 4,0 4,5|~.8,5.9 1.4,6.4 2,6.1 2.6,5.8 3.2,6.3",
        'O' => "~2,6 3.5,5.2 4,3 3.5,.8 2,0 .5,.8 0,3 .5,5.2 2,6",
        'P' => "0,0 0,6 2.1,6|~2.1,6 3.5,5.6 4,4.4 3.5,3.2 2.1,2.8|0,2.8 2.1,2.8",
        'Q' => "~2,6 3.5,5.2 4,3 3.5,.8 2,0 .5,.8 0,3 .5,5.2 2,6|2.5,1.6 4.1,-.3",
        'R' => "0,0 0,6 2.1,6|~2.1,6 3.5,5.6 4,4.5 3.5,3.4 2.1,3|0,3 2.1,3|2,3 4,0",
        'S' => {
            "~3.8,5.1 3.1,5.8 2,6 .8,5.6 .3,4.6 .8,3.7 2,3.2 3.4,2.6 3.9,1.6 3.3,.4 2,0 .8,.2 0,1"
        }
        'T' => "0,6 4,6|2,6 2,0",
        'U' => "0,6 0,2|~0,2 .5,.6 2,0 3.5,.6 4,2|4,2 4,6",
        'V' => "0,6 2,0 4,6",
        'W' => "0,6 1,0 2,4.2 3,0 4,6",
        'X' => "0,0 4,6|0,6 4,0",
        'Y' => "0,6 2,2.9 4,6|2,2.9 2,0",
        'Z' => "0,6 4,6 0,0 4,0",
        '-' => ".8,3 3.2,3",
        '.' => "2,0 2,.35",
        '/' => ".4,-.4 3.6,6.4",
        _ => "",
    }
}

/// How far the next letter is, in parts of the height.
const ADVANCE: f32 = 0.95;

/// The width of a line of text, in cm.
pub fn width(text: &str, height: f32) -> f32 {
    let n = text.chars().count() as f32;
    if n == 0.0 { 0.0 } else { height * (ADVANCE * (n - 1.0) + 4.0 / 6.0) }
}

/// Text in the x-y plane, centred on the origin, readable from +z. It is `raise` cm high,
/// starting at z = 0. `line` is the width of each line of a letter.
///
/// For ink, use a `raise` of 0.002. For a stamp face, turn the text over to get a mirror image.
pub fn raised(text: &str, height: f32, line: f32, raise: f32) -> Shape {
    let scale = (height - line).max(line) / 6.0;
    let mut x = -width(text, height) / 2.0;
    let mut all = Shape::default();
    for c in text.chars() {
        let offset = Vec2::new(x + line / 2.0, -height / 2.0 + line / 2.0);
        for stroke in strokes(c).split('|').filter(|s| !s.is_empty()) {
            let curve = stroke.starts_with('~');
            let mut points: Vec<Vec2> = stroke
                .trim_start_matches('~')
                .split(' ')
                .filter_map(|p| p.split_once(','))
                .filter_map(|(a, b)| Some(Vec2::new(a.parse().ok()?, b.parse().ok()?)))
                .map(|p| p * scale + offset)
                .collect();
            if curve {
                points = smooth(&points, 8, false);
            }
            all.add(stroke_solid(&points, line, raise));
        }
        x += height * ADVANCE;
    }
    all
}

/// One line with round ends, sloped sides and a flat top.
fn stroke_solid(points: &[Vec2], line: f32, raise: f32) -> Shape {
    let closed = points.len() > 3 && points[0].distance(points[points.len() - 1]) < 1e-5;
    let points = if closed { &points[..points.len() - 1] } else { points };
    let n = points.len();
    // Both sides of the line, then the ends.
    let side = |i: usize, sign: f32, half: f32| {
        let before = if i > 0 {
            points[i - 1]
        } else if closed {
            points[n - 1]
        } else {
            points[0] * 2.0 - points[1]
        };
        let after = if i + 1 < n {
            points[i + 1]
        } else if closed {
            points[0]
        } else {
            points[i] * 2.0 - points[i - 1]
        };
        let (a, b) = ((points[i] - before).normalize(), (after - points[i]).normalize());
        let m = (a.perp() + b.perp()).normalize_or(a.perp());
        points[i] + m * (sign * half / m.dot(a.perp()).max(0.45))
    };
    let slope = (raise * 0.35).min(line * 0.2);
    let ring = |i: usize| -> Vec<Vec3> {
        let half = line / 2.0;
        vec![
            side(i, 1.0, half).extend(0.0),
            side(i, 1.0, half - slope).extend(raise),
            side(i, -1.0, half - slope).extend(raise),
            side(i, -1.0, half).extend(0.0),
        ]
    };
    let rings: Vec<_> = (0..n).map(ring).collect();
    if closed {
        return Shape::closed_loft(&rings);
    }
    let mut all = Shape::loft(&rings);
    for end in [points[0], points[n - 1]] {
        let r = line / 2.0;
        let cap = [
            Vec2::new(0.0, 0.0),
            Vec2::new(r, 0.0),
            Vec2::new(r - slope, raise),
            Vec2::new(0.0, raise),
        ];
        all.add(Shape::lathe(&cap, 20).turned_x(90.0).moved(end.x, end.y, 0.0));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_letters_and_numbers_have_a_form() {
        for c in ('A'..='Z').chain('0'..='9').chain(['Ñ', '-', '.', '/']) {
            let s = raised(&c.to_string(), 0.6, 0.08, 0.05);
            assert!(!s.is_empty(), "{c}");
            let (low, high) = s.bounds();
            assert!(low.is_finite() && high.is_finite(), "{c}");
            assert!((high.z - 0.05).abs() < 1e-4 && low.z.abs() < 1e-4, "{c}: {low} {high}");
            assert!(high.y < 0.36 && low.y > -0.36, "{c}: {low} {high}");
        }
    }
}
