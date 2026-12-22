//! The size of the room and the place of each wall in its picture.
//! `tools/room` uses this file too, so the picture and the room always fit.
//!
//! World space: 1 unit = 1 cm. The top of the bench is at y = 0, the player is at +z.

/// The corners of the room.
pub const LOW: [f32; 3] = [-230.0, -86.0, -210.0];
pub const HIGH: [f32; 3] = [250.0, 190.0, 330.0];

/// The picture shows the room from here. Nearer to a wall, the wall is larger, as in a real room.
#[allow(dead_code, reason = "only tools/room and the tests use it")]
pub const EYE: [f32; 3] = [0.0, 14.0, 8.0];

/// The part of a wall that one pixel of the picture shows, in cm.
pub const PIXEL_CM: f32 = 1.25;
/// Pixels around each wall that continue the picture, so the walls join without a line.
pub const BORDER: usize = 4;

/// The brightest value in the picture. See `to_light`.
pub const BRIGHTEST: f32 = 12.0;
/// The darkest value above zero.
const DARKEST: f32 = 0.002;

/// One side of the room. `axis` is across the wall, `u` is to the right in the picture and `v` is
/// down.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub axis: usize,
    /// The wall is at `HIGH`, not at `LOW`.
    pub high: bool,
    pub u: usize,
    pub v: usize,
    /// The first pixel of the wall in the picture, without the border.
    pub at: [usize; 2],
    pub size: [usize; 2],
}

const fn pixels(axis: usize) -> usize {
    ((HIGH[axis] - LOW[axis]) / PIXEL_CM) as usize
}

pub const WALLS: [Wall; 6] = {
    const fn wall(axis: usize, high: bool, u: usize, v: usize, at: [usize; 2]) -> Wall {
        Wall { axis, high, u, v, at, size: [pixels(u), pixels(v)] }
    }
    const NEXT: usize = 2 * BORDER;
    let (x, y, z) = (pixels(0), pixels(1), pixels(2));
    let second = BORDER + x + NEXT;
    [
        // The floor and the ceiling are beside each other. The four walls are below them.
        wall(1, false, 0, 2, [BORDER, BORDER]),
        wall(1, true, 0, 2, [second, BORDER]),
        wall(2, false, 0, 1, [BORDER, BORDER + z + NEXT]),
        wall(2, true, 0, 1, [second, BORDER + z + NEXT]),
        wall(0, false, 2, 1, [BORDER, BORDER + z + y + 2 * NEXT]),
        wall(0, true, 2, 1, [BORDER + z + NEXT, BORDER + z + y + 2 * NEXT]),
    ]
};

/// Width and height of the picture.
pub const PICTURE: [usize; 2] = {
    let (x, y, z) = (pixels(0), pixels(1), pixels(2));
    let long = if x > z { x } else { z };
    [2 * long + 4 * BORDER, z + 2 * y + 6 * BORDER]
};

impl Wall {
    /// The place in the room for a pixel, counted from the first pixel of the wall.
    #[allow(dead_code, reason = "only tools/room and the tests use it")]
    pub fn place(&self, x: f32, y: f32) -> [f32; 3] {
        let mut p = [0.0; 3];
        p[self.axis] = if self.high { HIGH[self.axis] } else { LOW[self.axis] };
        p[self.u] = LOW[self.u] + x * PIXEL_CM;
        // A picture starts at the top. For the floor and the ceiling, the top is the back wall.
        p[self.v] =
            if self.v == 1 { HIGH[1] - y * PIXEL_CM } else { LOW[self.v] + y * PIXEL_CM };
        p
    }
}

/// A value of the picture, 0 to 1, for an amount of light. Equal steps look equal.
#[allow(dead_code, reason = "only tools/room and the tests use it")]
pub fn to_value(light: f32) -> f32 {
    ((light.max(DARKEST) / DARKEST).ln() / (BRIGHTEST / DARKEST).ln()).min(1.0)
}

/// The amount of light for a value of the picture.
#[allow(dead_code, reason = "only the game uses it")]
pub fn to_light(value: f32) -> f32 {
    DARKEST * (BRIGHTEST / DARKEST).powf(value)
}
