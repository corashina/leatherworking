//! The pictures without a background: the tools in the tool roll and the items on the level path.
//! `crates/tool_models/examples/preview.rs` (`--cutout`) and the view `cutout` of
//! `crates/leather_render/examples/shots.rs` made them.

use bevy::prelude::*;
use game_ui::guide::{Cutout, Cutouts};

use crate::pictures::read_picture;

type Files = &'static [(&'static str, &'static [u8])];

macro_rules! files {
    ($folder:literal, [$($id:literal),* $(,)?]) => {
        &[$(($id, include_bytes!(concat!("../pictures/", $folder, "/", $id, ".webp")))),*]
    };
}

const TOOLS: Files = files!(
    "tools",
    [
        "background_stamp",
        "basketweave_stamp",
        "bevel_stamp",
        "bone_folder",
        "boot_last",
        "braiding_fid",
        "craft_knife",
        "curved_needle",
        "cutting_mat",
        "diamond_awl",
        "edge_beveler",
        "edge_creaser",
        "edge_paint_tool",
        "french_skiver",
        "glovers_needle",
        "glue_brush",
        "harness_needles",
        "heated_edge_iron",
        "hot_foil_tool",
        "lacing_needle",
        "lasting_pliers",
        "leather_shears",
        "letter_stamps",
        "mallet",
        "modelling_tool",
        "oblong_punch",
        "one_tooth_chisel",
        "overstitch_wheel",
        "pattern_weights",
        "pricking_iron",
        "punching_board",
        "revolving_punch",
        "rivet_setter",
        "rotary_cutter",
        "round_hole_punch",
        "round_knife",
        "sanding_stick",
        "scratch_awl",
        "silver_pen",
        "skiving_knife",
        "snap_setter",
        "splitter",
        "steel_ruler",
        "steel_square",
        "stitch_groover",
        "stitch_hammer",
        "stitching_chisel_3mm",
        "stitching_chisel_4mm",
        "stitching_chisel_5mm",
        "stitching_horse",
        "stitching_pony",
        "stone_slab",
        "strap_cutter",
        "strap_end_punch",
        "swivel_knife",
        "thickness_gauge",
        "thread_scissors",
        "thread_wax",
        "two_tooth_chisel",
        "v_gouge",
        "veiner",
        "water_sponge",
        "wing_divider",
        "wood_burnisher",
        "wool_dauber",
    ]
);

const ITEMS: Files = files!(
    "items",
    [
        "ankle_boots",
        "apron",
        "backpack",
        "belt",
        "belt_pouch",
        "bookmark",
        "braided_bracelet",
        "cable_wrap",
        "card_holder",
        "clutch",
        "coaster",
        "coin_pouch",
        "dog_collar",
        "dog_lead",
        "drawstring_pouch",
        "flap_purse",
        "folding_wallet",
        "glasses_case",
        "gloves",
        "hat",
        "jacket",
        "key_fob",
        "knife_sheath",
        "luggage_tag",
        "mate_cup_cover",
        "notebook_cover",
        "passport_cover",
        "phone_sleeve",
        "polishing_mitt",
        "rawhide_key_ring",
        "satchel",
        "shoulder_bag",
        "tassel",
        "tool_roll",
        "tote",
        "travel_bag",
        "valet_tray",
        "vest",
        "watch_strap",
        "zip_wallet",
    ]
);

pub fn add_cutouts(mut images: ResMut<Assets<Image>>, mut cutouts: ResMut<Cutouts>) {
    let mut read = |files: Files| {
        let read = |(id, bytes): &(&str, &[u8])| {
            let image = read_picture(bytes);
            let size = image.size_f32();
            ((*id).to_owned(), Cutout { image: images.add(image), size })
        };
        files.iter().map(read).collect()
    };
    *cutouts = Cutouts { tools: read(TOOLS), items: read(ITEMS) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tool_and_item_has_a_picture() {
        let data = leather_data::catalog();
        for tool in &data.tools {
            assert!(TOOLS.iter().any(|(id, _)| *id == tool.id), "{}", tool.id);
        }
        for item in &data.items {
            assert!(ITEMS.iter().any(|(id, _)| *id == item.id), "{}", item.id);
        }
        for (id, bytes) in TOOLS.iter().chain(ITEMS) {
            assert!(read_picture(bytes).width() > 10, "{id}");
        }
    }
}
