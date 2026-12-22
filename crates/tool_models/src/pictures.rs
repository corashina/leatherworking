//! Small pictures of the tools, for the tool book. `pictures/make.py` makes them.

macro_rules! pictures {
    ($($id:literal)*) => {
        /// A PNG file of the tool with this id. It has 480 x 320 points.
        pub fn picture(id: &str) -> Option<&'static [u8]> {
            match id {
                $($id => Some(include_bytes!(concat!("../pictures/", $id, ".png"))),)*
                _ => None,
            }
        }
    };
}

pictures! {
    "steel_ruler"
    "scratch_awl"
    "wing_divider"
    "craft_knife"
    "cutting_mat"
    "skiving_knife"
    "glue_brush"
    "wool_dauber"
    "letter_stamps"
    "water_sponge"
    "stitching_chisel_4mm"
    "mallet"
    "round_hole_punch"
    "rivet_setter"
    "punching_board"
    "stone_slab"
    "stitching_pony"
    "harness_needles"
    "thread_scissors"
    "sanding_stick"
    "edge_beveler"
    "wood_burnisher"
    "edge_paint_tool"
    "bone_folder"
    "one_tooth_chisel"
}
