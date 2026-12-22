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
    "steel_square"
    "thickness_gauge"
    "overstitch_wheel"
    "stitch_groover"
    "pattern_weights"
    "silver_pen"
    "round_knife"
    "rotary_cutter"
    "strap_cutter"
    "leather_shears"
    "french_skiver"
    "splitter"
    "v_gouge"
    "strap_end_punch"
    "oblong_punch"
    "revolving_punch"
    "stitching_chisel_3mm"
    "stitching_chisel_5mm"
    "two_tooth_chisel"
    "pricking_iron"
    "diamond_awl"
    "swivel_knife"
    "bevel_stamp"
    "basketweave_stamp"
    "background_stamp"
    "veiner"
    "modelling_tool"
    "hot_foil_tool"
    "stitching_horse"
    "curved_needle"
    "glovers_needle"
    "lacing_needle"
    "thread_wax"
    "stitch_hammer"
    "edge_creaser"
    "heated_edge_iron"
    "snap_setter"
    "braiding_fid"
    "boot_last"
    "lasting_pliers"
}
