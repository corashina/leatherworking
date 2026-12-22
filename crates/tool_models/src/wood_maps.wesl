// Sizes of the wood textures. `bake.rs` has the same sizes.

// The texture of the top of the bench, in cm. It is a little larger than the wood.
const TOP_SIZE: vec2<f32> = vec2(142.0, 68.0);
// The texture with pores and fibres repeats after this distance: along and across the fibres, in cm.
const FINE_SIZE: vec2<f32> = vec2(34.0, 8.5);
// The slope that the largest number in the texture means.
const FINE_STEEP: f32 = 0.5;
