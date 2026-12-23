//! Decoration: pictures that the player carves, and patterns that the player stamps.
//!
//! A design is made for the space that it gets. The player cuts its lines, presses one side of the
//! lines down, presses the ground around the picture down, or hits a stamp many times. A design
//! does not need all of this.

use std::f32::consts::{PI, TAU};

use leather_core::{Point, polygon_contains};

use crate::model::{Action, Piece, Place, point};
use crate::{Job, shape::bounds};

/// What the player does for a design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignKind {
    /// Lines with a pressed side. It keeps its form when it changes size.
    Picture,
    /// Equal parts that fill the space.
    Pattern,
}

#[derive(Clone, Copy, Debug)]
pub struct Design {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: DesignKind,
    /// A picture: width and height as drawn. A pattern: the largest space that it fills.
    size_mm: [f32; 2],
    /// The longest side of a picture, or the shortest side of a pattern, is not smaller than this.
    least_mm: f32,
    draw: fn(Point) -> Drawn,
}

/// One line for the swivel knife.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The first point is also the last point when the line is closed.
    pub path: Vec<Point>,
    /// The bevel stamp presses down the leather on the right of the line.
    pub pressed: bool,
}

/// The place of one hit with a stamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampPlace {
    pub at: Point,
    pub angle_rad: f32,
}

/// The area around a picture that the background stamp presses down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    pub outline: Vec<Point>,
    /// The parts of the picture. The stamp must not touch them.
    pub islands: Vec<Vec<Point>>,
}

/// A design at its place on a piece, in mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub cuts: Vec<Cut>,
    pub ground: Option<Ground>,
    /// The tool for `stamps`.
    pub stamp: Option<&'static str>,
    /// In rows from the upper left.
    pub stamps: Vec<StampPlace>,
}

/// The free space for a design on a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub at: Point,
    pub size_mm: [f32; 2],
    /// Which way is up, counter-clockwise in quarter turns. A flap that folds over has 180.
    pub turn_deg: f32,
}

/// What the player selected: the place, the turn and the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// The centre of the design on the piece.
    pub at: Point,
    /// Added to the turn of the space. A pattern does not turn.
    pub turn_deg: f32,
    /// The part of the largest possible size, 0..=1.
    pub scale: f32,
}

pub const BASKETWEAVE: &str = "basketweave_stamp";
pub const VEINER: &str = "veiner";
pub const BACKGROUND: &str = "background_stamp";
pub const BEVELER: &str = "bevel_stamp";
pub const SWIVEL_KNIFE: &str = "swivel_knife";

/// The distance between two hits of the basketweave stamp, and between two rows.
const WEAVE_MM: [f32; 2] = [11.4, 7.2];
/// The same for the veiner.
const SCALE_MM: [f32; 2] = [13.2, 6.0];

use DesignKind::{Pattern, Picture};

/// All designs, the easy ones first.
pub const DESIGNS: [Design; 13] = [
    design("heart", "Heart", Picture, [44.0, 40.0], 13.0, heart),
    design("star", "Star", Picture, [54.0, 54.0], 15.0, star),
    design("horseshoe", "Horseshoe", Picture, [44.0, 47.0], 16.0, horseshoe),
    design("branch", "Branch", Picture, [58.0, 38.0], 24.0, branch),
    design("carpincho", "Carpincho", Picture, [60.0, 40.0], 22.0, carpincho),
    design("mate_cup", "Mate cup", Picture, [36.0, 58.0], 24.0, mate_cup),
    design("mountains", "Mountains", Picture, [58.0, 58.0], 28.0, mountains),
    design("sun", "Sun", Picture, [62.0, 62.0], 28.0, sun),
    design("flower", "Flower", Picture, [70.0, 70.0], 30.0, flower),
    design("basket", "Basket weave", Pattern, [280.0, 56.0], 7.0, basket),
    design("scales", "Fish scales", Pattern, [280.0, 56.0], 7.0, scales),
    design("diamonds", "Diamonds", Pattern, [280.0, 56.0], 11.0, diamonds),
    design("steps", "Stepped border", Pattern, [280.0, 24.0], 11.0, steps),
];

const fn design(
    id: &'static str,
    name: &'static str,
    kind: DesignKind,
    size_mm: [f32; 2],
    least_mm: f32,
    draw: fn(Point) -> Drawn,
) -> Design {
    Design { id, name, kind, size_mm, least_mm, draw }
}

pub fn find_design(id: &str) -> Option<&'static Design> {
    DESIGNS.iter().find(|d| d.id == id)
}

impl Space {
    /// The size as the design sees it.
    fn turned_size(&self) -> [f32; 2] {
        let [w, h] = self.size_mm;
        if (self.turn_deg / 90.0).round() as i32 % 2 == 0 { [w, h] } else { [h, w] }
    }

    /// The lower left and the upper right corner on the piece.
    pub fn corners(&self) -> (Point, Point) {
        let [w, h] = self.size_mm.map(|mm| mm / 2.0);
        (p(self.at.x - w, self.at.y - h), p(self.at.x + w, self.at.y + h))
    }
}

impl Design {
    /// The tools for this design, without the sponge and the mallet.
    pub fn tools(&self) -> Vec<&'static str> {
        let drawn = self.sample();
        let mut tools = Vec::new();
        if !drawn.cuts.is_empty() {
            tools.push(SWIVEL_KNIFE);
        }
        if drawn.cuts.iter().any(|cut| cut.pressed) {
            tools.push(BEVELER);
        }
        if drawn.ground.is_some() {
            tools.push(BACKGROUND);
        }
        tools.extend(drawn.stamp);
        tools
    }

    /// The design alone, for a small picture. Its centre is 0,0.
    pub fn sample(&self) -> Drawn {
        let [w, h] = self.size_mm;
        match self.kind {
            Picture => (self.draw)(p(w, h)),
            Pattern => (self.draw)(p(44.0, h.min(44.0))),
        }
    }

    /// True when the space is large enough.
    pub fn fits(&self, space: &Space) -> bool {
        let [w, h] = space.turned_size();
        match self.kind {
            Picture => {
                let [own_w, own_h] = self.size_mm;
                (w / own_w).min(h / own_h) * own_w.max(own_h) >= self.least_mm
            }
            Pattern => w.min(h) >= self.least_mm,
        }
    }

    /// The first place that the player gets.
    pub fn first_place(&self, space: &Space) -> Laid {
        self.settle(space, Laid { at: space.at, turn_deg: 0.0, scale: 1.0 })
    }

    /// The nearest place that is fully in the space.
    pub fn settle(&self, space: &Space, laid: Laid) -> Laid {
        let scale = laid.scale.clamp(0.0, 1.0);
        let turn_deg = if self.kind == Pattern { 0.0 } else { laid.turn_deg.rem_euclid(360.0) };
        let mut laid = Laid { at: laid.at, turn_deg, scale };
        let (low, high) = self.around(space, &laid);
        let (from, to) = space.corners();
        let inside = |at: f32, low: f32, high: f32, from: f32, to: f32| {
            let (least, most) = (at + from - low, at + to - high);
            if least > most { (least + most) / 2.0 } else { at.clamp(least, most) }
        };
        laid.at.x = inside(laid.at.x, low.x, high.x, from.x, to.x);
        laid.at.y = inside(laid.at.y, low.y, high.y, from.y, to.y);
        laid
    }

    /// One size larger or smaller. `None` when it is the last size.
    pub fn resized(&self, space: &Space, laid: &Laid, larger: bool) -> Option<Laid> {
        const PART: f32 = 0.125;
        let size = |laid: &Laid| {
            let (low, high) = self.around(space, laid);
            low.distance(high)
        };
        let mut new = *laid;
        // Small numbers can all give the smallest size.
        for _ in 0..8 {
            new.scale = (new.scale + if larger { PART } else { -PART }).clamp(0.0, 1.0);
            if (size(&new) - size(laid)).abs() > 0.2 {
                return Some(self.settle(space, new));
            }
        }
        None
    }

    /// The box around the lines and the stamps.
    fn around(&self, space: &Space, laid: &Laid) -> (Point, Point) {
        let drawn = self.lay(space, laid);
        let stamps = drawn.stamps.iter().map(|s| s.at);
        let points: Vec<Point> =
            drawn.cuts.iter().flat_map(|c| c.path.iter().copied()).chain(stamps).collect();
        bounds(&points)
    }

    /// Draws the design on the piece.
    pub fn lay(&self, space: &Space, laid: &Laid) -> Drawn {
        let [w, h] = space.turned_size();
        let mut drawn = match self.kind {
            Picture => {
                let [own_w, own_h] = self.size_mm;
                let mut drawn = (self.draw)(p(own_w, own_h));
                // A turned picture needs more space.
                let turn = laid.turn_deg.to_radians();
                let points = drawn.cuts.iter().flat_map(|c| &c.path);
                let turned: Vec<Point> = points.map(|q| rotate(*q, turn)).collect();
                let (low, high) = bounds(&turned);
                let fit = (w / (high.x - low.x)).min(h / (high.y - low.y));
                // A large piece does not make a picture larger than this.
                const LARGEST: f32 = 1.25;
                let least = self.least_mm / own_w.max(own_h);
                let scale = (fit.min(LARGEST) * laid.scale).max(least).min(fit);
                drawn.change(|q| p(q.x * scale, q.y * scale), 0.0);
                drawn
            }
            Pattern => {
                let [most_w, most_h] = self.size_mm;
                let part = |space: f32, most: f32| {
                    (space.min(most) * laid.scale).max(self.least_mm).min(space)
                };
                (self.draw)(p(part(w, most_w), part(h, most_h)))
            }
        };
        let turn = (space.turn_deg + laid.turn_deg).to_radians();
        drawn.change(
            |q| {
                let q = rotate(q, turn);
                p(q.x + laid.at.x, q.y + laid.at.y)
            },
            turn,
        );
        drawn
    }
}

impl Drawn {
    /// Moves all points. `turn` is added to the angle of each stamp.
    fn change(&mut self, to: impl Fn(Point) -> Point, turn: f32) {
        let all = |line: &mut Vec<Point>| line.iter_mut().for_each(|q| *q = to(*q));
        self.cuts.iter_mut().for_each(|cut| all(&mut cut.path));
        if let Some(ground) = &mut self.ground {
            all(&mut ground.outline);
            ground.islands.iter_mut().for_each(all);
        }
        for stamp in &mut self.stamps {
            stamp.at = to(stamp.at);
            stamp.angle_rad += turn;
        }
    }

    /// Adds a closed part of a picture. The leather around it goes down.
    fn part(&mut self, outline: Vec<Point>) {
        self.cuts.push(Cut { path: closed(outline), pressed: true });
    }

    fn line(&mut self, path: Vec<Point>) {
        self.cuts.push(Cut { path, pressed: false });
    }

    /// A frame around the picture. Its inner side goes down, and the ground is inside it.
    fn frame(&mut self, outline: Vec<Point>, islands: Vec<Vec<Point>>) {
        let mut path = closed(outline.clone());
        path.reverse();
        self.cuts.push(Cut { path, pressed: true });
        self.ground = Some(Ground { outline, islands });
    }
}

// ---------------------------------------------------------------- lines

fn p(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn polar(r: f32, angle: f32) -> Point {
    p(r * angle.cos(), r * angle.sin())
}

fn rotate(q: Point, turn: f32) -> Point {
    let (sin, cos) = turn.sin_cos();
    p(q.x * cos - q.y * sin, q.x * sin + q.y * cos)
}

fn moved(line: &[Point], to: Point, turn: f32) -> Vec<Point> {
    let place = |q: &Point| {
        let q = rotate(*q, turn);
        p(q.x + to.x, q.y + to.y)
    };
    line.iter().map(place).collect()
}

fn closed(mut outline: Vec<Point>) -> Vec<Point> {
    outline.extend(outline.first().copied());
    outline
}

/// An open arc of an ellipse, counter-clockwise when `to` is larger than `from`.
fn arc(centre: Point, rx: f32, ry: f32, from: f32, to: f32) -> Vec<Point> {
    let count = ((to - from).abs() * rx.max(ry) / 1.0).ceil().max(6.0) as usize;
    let at = |i: usize| from + (to - from) * i as f32 / count as f32;
    (0..=count).map(|i| p(centre.x + rx * at(i).cos(), centre.y + ry * at(i).sin())).collect()
}

/// A counter-clockwise ellipse. The first point is there only one time.
fn ellipse(centre: Point, rx: f32, ry: f32) -> Vec<Point> {
    let mut points = arc(centre, rx, ry, 0.0, TAU);
    points.pop();
    points
}

/// A smooth line through all these points.
fn smooth(points: &[[f32; 2]], is_closed: bool) -> Vec<Point> {
    const PARTS: usize = 8;
    let n = points.len();
    let at = |i: isize| {
        let i = if is_closed {
            i.rem_euclid(n as isize) as usize
        } else {
            i.clamp(0, n as isize - 1) as usize
        };
        points[i]
    };
    let spans = if is_closed { n } else { n - 1 };
    let mut line = Vec::with_capacity(spans * PARTS + 1);
    for i in 0..spans as isize {
        let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        for part in 0..PARTS {
            let t = part as f32 / PARTS as f32;
            let axis = |k: usize| {
                let (a, b, c, d) = (a[k], b[k], c[k], d[k]);
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            line.push(p(axis(0), axis(1)));
        }
    }
    if !is_closed {
        let [x, y] = points[n - 1];
        line.push(p(x, y));
    }
    line
}

/// A leaf from 0,0 to `length`,0. Counter-clockwise.
fn leaf(length: f32, width: f32) -> Vec<Point> {
    const PARTS: usize = 12;
    let half = |t: f32| width / 2.0 * (PI * t.powf(0.8)).sin().max(0.0).powf(0.9);
    let at = |i: usize| i as f32 / PARTS as f32;
    let below = (0..PARTS).map(|i| p(length * at(i), -half(at(i))));
    let above = (1..=PARTS).rev().map(|i| p(length * at(i), half(at(i))));
    below.chain(above).collect()
}

/// The middle line of the same leaf.
fn midrib(length: f32) -> Vec<Point> {
    vec![p(length * 0.12, 0.0), p(length * 0.82, 0.0)]
}

// ---------------------------------------------------------------- pictures

fn heart(_: Point) -> Drawn {
    let line = |size: f32| -> Vec<Point> {
        const COUNT: usize = 72;
        let at = |i: usize| {
            // It starts at the lower tip and goes counter-clockwise.
            let t = PI - i as f32 / COUNT as f32 * TAU;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            p(x * size, (y + 2.5) * size)
        };
        (0..COUNT).map(at).collect()
    };
    let mut drawn = Drawn::default();
    drawn.part(line(1.36));
    drawn.line(closed(line(1.05)));
    drawn
}

fn star(_: Point) -> Drawn {
    const LONG: f32 = 27.0;
    const SHORT: f32 = 16.0;
    let tip = |i: usize| if i.is_multiple_of(2) { LONG } else { SHORT };
    let angle = |half: usize| half as f32 * PI / 8.0;
    let outline = (0..8).flat_map(|i| [polar(tip(i), angle(2 * i)), polar(8.0, angle(2 * i + 1))]);
    let mut drawn = Drawn::default();
    drawn.part(outline.collect());
    for i in 0..4 {
        let (r, a) = (tip(i) * 0.96, angle(2 * i));
        drawn.line(vec![polar(r, a), polar(r, a + PI)]);
    }
    drawn
}

fn horseshoe(_: Point) -> Drawn {
    // The open side is up.
    let (from, to) = (112f32.to_radians(), 428f32.to_radians());
    let side = |r: f32| arc(p(0.0, 0.0), r, r * 1.08, from, to);
    let mut outline = side(22.0);
    let mut inner = side(12.6);
    inner.reverse();
    outline.extend(inner);
    let mut drawn = Drawn::default();
    drawn.part(outline);
    let groove = |from: f32, to: f32| {
        arc(p(0.0, 0.0), 17.4, 17.4 * 1.08, from.to_radians(), to.to_radians())
    };
    drawn.line(groove(140.0, 250.0));
    drawn.line(groove(290.0, 400.0));
    for degrees in [160.0f32, 194.0, 228.0, 312.0, 346.0, 380.0] {
        let at = |r: f32| {
            let q = polar(r, degrees.to_radians());
            p(q.x, q.y * 1.08)
        };
        drawn.line(vec![at(15.8), at(19.0)]);
    }
    drawn
}

fn branch(_: Point) -> Drawn {
    const STEM: [[f32; 2]; 5] =
        [[-28.0, -15.0], [-15.0, -8.0], [-1.0, -2.0], [10.0, 5.0], [16.0, 12.0]];
    let stem = smooth(&STEM, false);
    let mut drawn = Drawn::default();
    // Place on the stem, direction, length.
    for ([x, y], degrees, length) in [
        ([-17.0, -8.4], 112.0f32, 15.0),
        ([-11.0, -7.2], -42.0, 16.0),
        ([-2.0, -1.6], 104.0, 17.0),
        ([5.0, 0.6], -30.0, 17.0),
        ([16.4, 12.6], 26.0, 14.0),
    ] {
        let (at, turn) = (p(x, y), degrees.to_radians());
        drawn.part(moved(&leaf(length, length * 0.46), at, turn));
        drawn.line(moved(&midrib(length), at, turn));
    }
    drawn.cuts.push(Cut { path: stem, pressed: true });
    drawn
}

fn carpincho(_: Point) -> Drawn {
    let body = smooth(
        &[
            [-23.5, -17.0],
            [-17.0, -17.2],
            [-15.6, -13.0],
            [-8.0, -11.6],
            [2.0, -11.8],
            [7.4, -13.0],
            [8.2, -17.0],
            [14.0, -17.2],
            [14.8, -11.0],
            [17.6, -5.4],
            [22.0, -3.6],
            [27.6, -3.0],
            [30.4, 0.6],
            [30.6, 6.0],
            [28.0, 9.4],
            [22.6, 12.4],
            [19.0, 15.4],
            [17.0, 18.6],
            [14.2, 17.8],
            [13.0, 15.0],
            [6.0, 14.4],
            [-6.0, 15.0],
            [-17.0, 12.0],
            [-24.6, 4.6],
            [-27.0, -4.0],
            [-25.4, -11.0],
        ],
        true,
    );
    let mut drawn = Drawn::default();
    drawn.part(body);
    drawn.line(closed(ellipse(p(22.2, 8.4), 1.0, 0.8)));
    // The mouth, the ear, the shoulder and the leg.
    drawn.line(smooth(&[[29.6, 1.4], [26.0, 0.8], [23.4, 2.0]], false));
    drawn.line(smooth(&[[15.0, 16.0], [16.6, 14.2], [18.0, 14.8]], false));
    drawn.line(smooth(&[[8.6, -11.0], [7.0, -5.0], [9.4, 0.8]], false));
    drawn.line(smooth(&[[-15.0, -12.0], [-10.6, -6.0], [-12.0, 0.6], [-17.4, 3.4]], false));
    for x in [-21.0, -4.0, 21.0] {
        drawn.line(smooth(&[[x, -19.6], [x + 4.0, -19.0], [x + 8.0, -19.6]], false));
    }
    drawn
}

fn mate_cup(_: Point) -> Drawn {
    let cup = smooth(
        &[
            [0.0, -28.0],
            [8.0, -26.4],
            [14.4, -20.0],
            [16.4, -11.0],
            [13.6, -2.0],
            [10.4, 4.4],
            [11.2, 8.4],
            [7.6, 10.6],
            [0.0, 11.4],
            [-7.6, 10.6],
            [-11.2, 8.4],
            [-10.4, 4.4],
            [-13.6, -2.0],
            [-16.4, -11.0],
            [-14.4, -20.0],
            [-8.0, -26.4],
        ],
        true,
    );
    let mut drawn = Drawn::default();
    drawn.part(cup);
    drawn.line(closed(ellipse(p(0.0, 8.6), 8.8, 1.9)));
    // The straw.
    let straw = [[2.2, 12.0], [5.2, 12.0], [10.4, 24.4], [16.0, 26.8], [15.2, 29.6], [8.4, 27.2]];
    drawn.part(straw.map(|[x, y]| p(x, y)).to_vec());
    // A band of small points around the cup.
    let across = |y: f32, half: f32| arc(p(0.0, y), half, 2.6, PI, TAU);
    drawn.line(across(-4.4, 14.0));
    drawn.line(across(-13.0, 15.8));
    let zigzag = (0..=8).map(|i| {
        let x = -13.6 + 3.4 * i as f32;
        let low = 2.4 * (1.0 - (x / 15.0).powi(2)).max(0.0).sqrt();
        p(x, if i % 2 == 0 { -5.6 } else { -11.4 } - low)
    });
    drawn.line(zigzag.collect());
    drawn
}

fn mountains(_: Point) -> Drawn {
    const R: f32 = 29.0;
    let on_frame = |y: f32| (R * R - y * y).sqrt();
    // From right to left, so that the sky goes down.
    let tops = [[18.0, 5.0], [13.0, 0.4], [3.0, 17.0], [-5.4, 4.0], [-11.0, 9.0], [-19.0, -0.6]];
    let mut ridge = vec![p(on_frame(-5.0), -5.0)];
    ridge.extend(tops.map(|[x, y]| p(x, y)));
    ridge.push(p(-on_frame(-7.0), -7.0));
    let hill = smooth(
        &[
            [on_frame(-14.0), -14.0],
            [12.0, -9.6],
            [0.0, -12.0],
            [-13.0, -15.6],
            [-on_frame(-13.0), -13.0],
        ],
        false,
    );
    // All below the ridge belongs to the picture.
    let mut land = ridge.clone();
    let turn = |q: &Point| q.y.atan2(q.x).rem_euclid(TAU);
    let (from, to) = (turn(&ridge[ridge.len() - 1]), turn(&ridge[0]));
    land.extend(arc(p(0.0, 0.0), R, R, from, to));
    let disc = ellipse(p(-12.6, 18.0), 4.6, 4.6);

    let mut drawn = Drawn::default();
    drawn.frame(ellipse(p(0.0, 0.0), R, R), vec![land, disc.clone()]);
    drawn.part(disc);
    drawn.cuts.push(Cut { path: ridge, pressed: true });
    drawn.cuts.push(Cut { path: hill, pressed: true });
    // The snow.
    let snow = [[-1.0, 10.8], [1.0, 8.0], [3.0, 11.2], [5.2, 7.6], [7.2, 10.0]];
    drawn.line(snow.map(|[x, y]| p(x, y)).to_vec());
    drawn.line(smooth(&[[-16.0, -19.6], [-6.0, -18.0], [6.0, -19.4]], false));
    drawn.line(smooth(&[[-3.0, -24.0], [6.0, -22.8], [14.0, -21.0]], false));
    drawn
}

fn sun(_: Point) -> Drawn {
    const RAYS: usize = 16;
    const PARTS: usize = 8;
    let step = TAU / RAYS as f32;
    let mut outline = Vec::new();
    for i in 0..RAYS {
        // Straight rays and rays like a flame, in turn.
        let (tip, wave) = if i.is_multiple_of(2) { (26.0, 0.0) } else { (23.6, 0.085) };
        let middle = PI / 2.0 + i as f32 * step;
        for k in 0..2 * PARTS {
            let along = 1.0 - (k as f32 / PARTS as f32 - 1.0).abs();
            let side = if k < PARTS { -1.0 } else { 1.0 };
            let half = step / 2.0 * (1.0 - along);
            let r = 13.4 + (tip - 13.4) * along;
            outline.push(polar(r, middle + side * half + wave * (along * TAU).sin()));
        }
    }
    let mut drawn = Drawn::default();
    drawn.frame(ellipse(p(0.0, 0.0), 31.0, 31.0), vec![outline.clone()]);
    drawn.part(outline);
    drawn.part(ellipse(p(0.0, 0.0), 11.6, 11.6));
    // The face.
    drawn.line(arc(p(-4.2, 2.6), 2.4, 1.6, PI, 0.0));
    drawn.line(arc(p(4.2, 2.6), 2.4, 1.6, PI, 0.0));
    drawn.line(smooth(&[[0.6, 2.8], [1.2, -1.2], [-0.8, -1.6]], false));
    drawn.line(arc(p(0.0, -3.4), 4.4, 3.0, PI * 1.08, TAU - PI * 0.08));
    drawn
}

fn flower(_: Point) -> Drawn {
    const PETALS: usize = 5;
    let step = TAU / PETALS as f32;
    let mut petals = Vec::new();
    for i in 0..PETALS {
        let middle = PI / 2.0 + i as f32 * step;
        const PARTS: usize = 22;
        for k in 0..PARTS {
            // -1 to 1 across the petal.
            let t = 2.0 * k as f32 / PARTS as f32 - 1.0;
            let notch = 2.4 * (-(t / 0.2) * (t / 0.2)).exp();
            let r = 9.6 + 13.6 * (1.0 - t.powi(4)).max(0.0).sqrt() - notch;
            petals.push(polar(r, middle + t * step / 2.0));
        }
    }
    let leaves: Vec<_> = (0..PETALS)
        .map(|i| {
            let turn = PI / 2.0 + (i as f32 + 0.5) * step;
            (polar(18.6, turn), turn)
        })
        .collect();
    let outlines: Vec<Vec<Point>> =
        leaves.iter().map(|(at, turn)| moved(&leaf(14.6, 9.4), *at, *turn)).collect();
    let mut drawn = Drawn::default();
    let islands = outlines.iter().cloned().chain([petals.clone()]).collect();
    drawn.frame(ellipse(p(0.0, 0.0), 35.0, 35.0), islands);
    drawn.part(petals);
    drawn.part(ellipse(p(0.0, 0.0), 5.2, 5.2));
    for i in 0..PETALS {
        let turn = PI / 2.0 + i as f32 * step;
        drawn.line(vec![polar(7.2, turn), polar(15.4, turn)]);
    }
    for (outline, (at, turn)) in outlines.into_iter().zip(leaves) {
        drawn.part(outline);
        drawn.line(moved(&midrib(14.6), at, turn));
    }
    drawn
}

// ---------------------------------------------------------------- patterns

/// Places for a stamp in rows, from the upper left. Each second row moves by half a stamp.
fn rows_of(space: Point, [wide, high]: [f32; 2]) -> Vec<StampPlace> {
    let count = |mm: f32, one: f32| ((mm + 0.5) / one).floor().max(1.0) as usize;
    let (columns, lines) = (count(space.x, wide), count(space.y, high));
    let mut stamps = Vec::new();
    for line in 0..lines {
        let is_moved = !line.is_multiple_of(2);
        let columns = if is_moved { columns.saturating_sub(1).max(1) } else { columns };
        let y = ((lines - 1) as f32 / 2.0 - line as f32) * high;
        let first = -((columns - 1) as f32) / 2.0 * wide;
        stamps.extend(
            (0..columns).map(|i| StampPlace { at: p(first + i as f32 * wide, y), angle_rad: 0.0 }),
        );
    }
    stamps
}

fn basket(space: Point) -> Drawn {
    let stamps = rows_of(space, WEAVE_MM);
    Drawn { stamp: Some(BASKETWEAVE), stamps, ..Drawn::default() }
}

fn scales(space: Point) -> Drawn {
    let stamps = rows_of(space, SCALE_MM);
    Drawn { stamp: Some(VEINER), stamps, ..Drawn::default() }
}

fn rectangle(x: f32, y: f32) -> Vec<Point> {
    vec![p(-x, -y), p(x, -y), p(x, y), p(-x, y)]
}

fn diamonds(space: Point) -> Drawn {
    const LEAST_MM: f32 = 11.0;
    let lines = (space.y / 18.0).ceil().max(1.0);
    let high = space.y / lines;
    let columns = (space.x / (high * 1.1).max(LEAST_MM)).round().max(1.0);
    let wide = space.x / columns;
    let (x, y) = (space.x / 2.0, space.y / 2.0);
    let mut drawn = Drawn::default();
    drawn.line(closed(rectangle(x, y)));
    // The two directions of the lines. Each line goes from side to side.
    let slope = high / wide;
    let (columns, lines) = (columns as i32, lines as i32);
    for direction in [1.0, -1.0] {
        for i in 0..columns + lines {
            // Where the line meets the lower side, counted in half diamonds from the left.
            let from = -x + (i - lines) as f32 * wide + wide / 2.0;
            let at = |y0: f32| from + (y0 + y) / slope;
            let mut ends = [p(at(-y), -y), p(at(y), y)];
            for end in &mut ends {
                let inside = end.x.clamp(-x, x);
                *end = p(inside, end.y + (inside - end.x) * slope);
            }
            if ends[0].distance(ends[1]) > 2.0 {
                drawn.line(ends.map(|q| p(q.x * direction, q.y)).to_vec());
            }
        }
    }
    // The lines cross between the columns, so the centre of each diamond is on a column.
    for line in 0..lines {
        let y = ((lines - 1) as f32 / 2.0 - line as f32) * high;
        let row = (0..columns).map(|i| (i as f32 + 0.5) * wide - x);
        drawn.stamps.extend(row.map(|x| StampPlace { at: p(x, y), angle_rad: PI / 2.0 }));
    }
    drawn.stamp = Some(BACKGROUND);
    drawn
}

/// Diamonds with stairs, side by side.
fn steps(space: Point) -> Drawn {
    const STAIRS: i32 = 3;
    let (x, y) = (space.x / 2.0, space.y / 2.0);
    let count = (space.x / (space.y * 1.25)).round().max(1.0);
    let wide = space.x / count;
    let (half_x, half_y) = (wide / 2.0 - 1.4, y - 1.6);
    let motif = |size: f32| -> Vec<Point> {
        let (a, b) = (half_x * size / STAIRS as f32, half_y * size / STAIRS as f32);
        let mut quarter = Vec::new();
        for i in 0..STAIRS {
            let (i, all) = (i as f32, STAIRS as f32);
            quarter.push([(all - i) * a, i * b]);
            quarter.push([(all - i) * a, (i + 1.0) * b]);
        }
        // The first point of each quarter is on an axis, so it is not a corner.
        let upper = quarter[1..].iter().map(|[x, y]| p(*x, *y)).collect::<Vec<_>>();
        let mirror = |points: &[Point], sx: f32, sy: f32| -> Vec<Point> {
            points.iter().rev().map(|q| p(q.x * sx, q.y * sy)).collect()
        };
        let left = mirror(&upper, -1.0, 1.0);
        let mut all = upper;
        all.extend(left);
        let lower = mirror(&all, 1.0, -1.0);
        all.extend(lower);
        all
    };
    let mut drawn = Drawn::default();
    let at = |i: usize| p((i as f32 + 0.5) * wide - x, 0.0);
    let islands: Vec<_> = (0..count as usize).map(|i| moved(&motif(1.0), at(i), 0.0)).collect();
    drawn.frame(rectangle(x, y), islands.clone());
    for (i, island) in islands.into_iter().enumerate() {
        drawn.part(island);
        let small = half_x.min(half_y) * 0.34;
        let diamond = [p(small, 0.0), p(0.0, small), p(-small, 0.0), p(0.0, -small)];
        drawn.line(closed(moved(&diamond, at(i), 0.0)));
    }
    drawn
}

/// A design needs this much leather between it and the edge, a seam or a hole.
const FREE_MM: f32 = 3.0;

impl Space {
    /// The work on the grain side that is in this space or too near to it, for `check`.
    pub fn used_near(&self, job: &Job, piece: &Piece) -> Vec<String> {
        let (low, high) = self.corners();
        let near = |q: Point| {
            q.x > low.x - FREE_MM
                && q.x < high.x + FREE_MM
                && q.y > low.y - FREE_MM
                && q.y < high.y + FREE_MM
        };
        let line_near = |line: &[Point]| {
            let length = leather_core::path_length(line);
            (0..=length as usize).any(|mm| near(leather_core::point_along(line, mm as f32)))
        };
        let mut used = Vec::new();
        let mut add = |is_near: bool, what: String| {
            if is_near {
                used.push(what);
            }
        };
        let outline = &piece.outline.0;
        let middle = low.lerp(high, 0.5);
        let is_out = !polygon_contains(outline, middle) || line_near(&closed(outline.clone()));
        add(is_out, "the edge".into());
        for cutout in &piece.cutouts {
            let points = cutout.points();
            let covers = polygon_contains(&points, middle);
            add(covers || line_near(&closed(points)), format!("cutout {}", cutout.id));
        }
        for hole in &piece.holes {
            let (q, r) = (point(hole.at), hole.mm / 2.0);
            let beside = p(q.x.clamp(low.x, high.x), q.y.clamp(low.y, high.y));
            add(q.distance(beside) < r + FREE_MM, format!("hole {}", hole.id));
        }
        for fold in job.folds().filter(|f| f.piece == piece.id && f.radius_mm < 12.0) {
            add(line_near(&fold.line.map(point)), format!("fold {}", fold.id));
        }
        let base = Place { at: [0.0; 2], turn_deg: 0.0, layer: 0, flipped: false };
        let place = |q: &Piece| q.place.or((q.id == job.item.base).then_some(base));
        for seam in job.seams() {
            for (line, points) in seam.lines.iter().filter_map(|l| Some((l, job.line(l)?))) {
                let on = job.piece(line.piece());
                let is_near = if line.piece() == piece.id {
                    line_near(&points)
                } else if let (true, Some(own), Some(there)) =
                    (seam.layers.contains(&piece.id), place(piece), on.and_then(place))
                {
                    let moved: Vec<Point> =
                        points.iter().map(|q| own.from_base(there.to_base(*q))).collect();
                    line_near(&moved)
                } else {
                    false
                };
                add(is_near, format!("seam {}", seam.id));
            }
        }
        // A piece on the grain side hides the design.
        let Some(own) = place(piece) else { return used };
        for other in job.pieces().filter(|q| q.id != piece.id) {
            let Some(there) = place(other) else { continue };
            let is_above =
                if own.flipped { there.layer < own.layer } else { there.layer > own.layer };
            let line: Vec<Point> = closed(other.outline.0.clone())
                .iter()
                .map(|q| own.from_base(there.to_base(*q)))
                .collect();
            let hides = polygon_contains(&line, middle) || line_near(&line);
            add(is_above && hides, format!("piece {}", other.id));
        }
        for step in job.steps() {
            if let Action::Stamp { piece: id, at, area_mm, .. } = &step.action
                && *id == piece.id
            {
                let letters = Space { at: point(*at), size_mm: *area_mm, turn_deg: 0.0 };
                let (from, to) = letters.corners();
                let apart = to.x < low.x || from.x > high.x || to.y < low.y || from.y > high.y;
                add(!apart, "the letters".into());
            }
        }
        used
    }
}

/// The background stamp stays this far from the lines when the player is only a little wrong.
const GUIDE_MM: f32 = 1.4;

impl Ground {
    /// Helps the player to stay beside the picture. A large mistake stays.
    pub fn guide(&self, at: Point) -> Point {
        let near = |line: &Vec<Point>| leather_core::nearest_on_path(at, &closed(line.clone()));
        let lines = self.islands.iter().chain([&self.outline]).filter_map(near);
        let Some(line) = lines.min_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm)) else {
            return at;
        };
        let away = line.distance_mm;
        if away >= GUIDE_MM || away < 1e-3 {
            return at;
        }
        // From the line to the side of the ground.
        let side = if self.contains(at) { GUIDE_MM / away } else { -GUIDE_MM / away };
        let better = line.at.lerp(at, side);
        // In a narrow place, there is a different line on that side.
        if self.contains(better) && self.distance_to_lines(better) > away * 0.9 {
            better
        } else {
            at
        }
    }

    /// The distance to the nearest line of the frame or of a part.
    pub fn distance_to_lines(&self, at: Point) -> f32 {
        let lines = self.islands.iter().chain([&self.outline]);
        let far = |line: &Vec<Point>| leather_core::distance_to_path(at, &closed(line.clone()));
        lines.map(far).fold(f32::INFINITY, f32::min)
    }

    /// True on the area that goes down.
    pub fn contains(&self, at: Point) -> bool {
        polygon_contains(&self.outline, at)
            && !self.islands.iter().any(|island| polygon_contains(island, at))
    }
}

#[cfg(test)]
mod tests {
    use leather_core::{path_length, signed_area};

    use super::*;

    fn spaces() -> Vec<Space> {
        let space = |w, h, turn_deg| Space { at: p(5.0, -3.0), size_mm: [w, h], turn_deg };
        vec![
            space(60.0, 14.0, 0.0),
            space(14.0, 60.0, 90.0),
            space(40.0, 40.0, 0.0),
            space(90.0, 70.0, 180.0),
            space(260.0, 14.0, 0.0),
            space(300.0, 200.0, 0.0),
        ]
    }

    fn points(drawn: &Drawn) -> Vec<Point> {
        let stamps = drawn.stamps.iter().map(|s| s.at);
        drawn.cuts.iter().flat_map(|c| c.path.iter().copied()).chain(stamps).collect()
    }

    #[test]
    fn each_design_stays_in_its_space() {
        for space in spaces() {
            for design in DESIGNS.iter().filter(|d| d.fits(&space)) {
                for (x, turn_deg, scale) in
                    [(0.0, 0.0, 1.0), (400.0, 0.0, 0.6), (-400.0, 37.0, 0.8), (3.0, 200.0, 0.0)]
                {
                    let laid = design.settle(&space, Laid { at: p(x, x), turn_deg, scale });
                    let (low, high) = bounds(&points(&design.lay(&space, &laid)));
                    let (from, to) = space.corners();
                    let inside = low.x > from.x - 0.05
                        && low.y > from.y - 0.05
                        && high.x < to.x + 0.05
                        && high.y < to.y + 0.05;
                    assert!(inside, "{} {space:?} {laid:?}: {low:?} {high:?}", design.id);
                }
            }
        }
    }

    #[test]
    fn a_settled_place_does_not_move_again() {
        for space in spaces() {
            for design in DESIGNS.iter().filter(|d| d.fits(&space)) {
                let first =
                    design.settle(&space, Laid { at: p(90.0, 9.0), turn_deg: 30.0, scale: 0.7 });
                let second = design.settle(&space, first);
                assert!(first.at.distance(second.at) < 0.01, "{}", design.id);
            }
        }
    }

    #[test]
    fn a_picture_has_correct_lines() {
        for design in &DESIGNS {
            let drawn = design.sample();
            for cut in &drawn.cuts {
                assert!(path_length(&cut.path) > 1.5, "{}", design.id);
                assert!(cut.path.windows(2).all(|q| q[0].distance(q[1]) > 1e-3), "{}", design.id);
            }
            if let Some(ground) = &drawn.ground {
                assert!(signed_area(&ground.outline) > 0.0);
                assert!(ground.islands.iter().all(|i| signed_area(i) > 0.0), "{}", design.id);
            }
            assert_eq!(drawn.stamp.is_some(), !drawn.stamps.is_empty());
        }
    }

    #[test]
    fn a_small_space_has_some_designs() {
        let small = Space { at: p(0.0, 0.0), size_mm: [40.0, 15.0], turn_deg: 0.0 };
        assert!(DESIGNS.iter().filter(|d| d.fits(&small)).count() >= 5);
    }

    #[test]
    fn each_tool_is_in_the_data() {
        for design in &DESIGNS {
            assert!(!design.tools().is_empty());
            for tool in design.tools() {
                assert!(crate::catalog().tool(tool).is_some(), "{tool}");
            }
        }
    }
}
