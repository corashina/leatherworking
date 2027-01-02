//! The sound files. They are in the program, so the game also works as one file.

/// Makes the `Sound` list. A short sound has some versions, so that it does not repeat.
macro_rules! sounds {
    ($($(#[$doc:meta])* $name:ident: $($file:literal)+;)+) => {
        /// A tool sound. For its sources, see `SOURCES.md`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Sound { $($(#[$doc])* $name,)+ }

        impl Sound {
            pub const ALL: &[Sound] = &[$(Sound::$name,)+];

            pub fn files(self) -> &'static [&'static [u8]] {
                match self {
                    $(Sound::$name => &[$(include_bytes!(concat!("../sfx/", $file)),)+],)+
                }
            }
        }
    };
}

sounds! {
    /// A loop.
    KnifeCut: "knife_cut_1.flac" "knife_cut_2.flac";
    KnifeIn: "knife_in_1.ogg" "knife_in_2.ogg" "knife_in_3.ogg" "knife_in_4.ogg";
    KnifeOut: "knife_out_1.ogg" "knife_out_2.ogg" "knife_out_3.ogg" "knife_out_4.ogg";
    ChiselPlace: "chisel_place_1.ogg" "chisel_place_2.ogg" "chisel_place_3.ogg"
        "chisel_place_4.ogg";
    ChiselHitSoft: "chisel_hit_soft_1.ogg" "chisel_hit_soft_2.ogg" "chisel_hit_soft_3.ogg"
        "chisel_hit_soft_4.ogg" "chisel_hit_soft_5.ogg" "chisel_hit_soft_6.ogg";
    ChiselHitMedium: "chisel_hit_medium_1.ogg" "chisel_hit_medium_2.ogg"
        "chisel_hit_medium_3.ogg" "chisel_hit_medium_4.ogg" "chisel_hit_medium_5.ogg"
        "chisel_hit_medium_6.ogg";
    ChiselHitHard: "chisel_hit_hard_1.ogg" "chisel_hit_hard_2.ogg" "chisel_hit_hard_3.ogg"
        "chisel_hit_hard_4.ogg" "chisel_hit_hard_5.ogg" "chisel_hit_hard_6.ogg";
    /// Dull and loose. The chisel had a wrong angle.
    ChiselHitTilted: "chisel_hit_tilted_1.ogg" "chisel_hit_tilted_2.ogg"
        "chisel_hit_tilted_3.ogg" "chisel_hit_tilted_4.ogg" "chisel_hit_tilted_5.ogg"
        "chisel_hit_tilted_6.ogg";
    ChiselPull: "chisel_pull_1.ogg" "chisel_pull_2.ogg" "chisel_pull_3.ogg" "chisel_pull_4.ogg";
    NeedleIn: "needle_in_1.ogg" "needle_in_2.ogg" "needle_in_3.ogg" "needle_in_4.ogg"
        "needle_in_5.ogg" "needle_in_6.ogg";
    /// A loop.
    ThreadPull: "thread_pull_1.flac";
    ThreadTight: "thread_tight_1.ogg" "thread_tight_2.ogg" "thread_tight_3.ogg"
        "thread_tight_4.ogg" "thread_tight_5.ogg" "thread_tight_6.ogg";
    /// The leather creaks.
    ThreadTooTight: "thread_too_tight_1.ogg" "thread_too_tight_2.ogg" "thread_too_tight_3.ogg"
        "thread_too_tight_4.ogg";
    ThreadSnip: "thread_snip_1.ogg" "thread_snip_2.ogg" "thread_snip_3.ogg" "thread_snip_4.ogg"
        "thread_snip_5.ogg";
    RulerPlace: "ruler_place_1.ogg" "ruler_place_2.ogg" "ruler_place_3.ogg" "ruler_place_4.ogg";
    /// A loop.
    AwlScratch: "awl_scratch_1.flac" "awl_scratch_2.flac";
    /// A loop.
    DividerLine: "divider_line_1.flac";
    /// A loop.
    Skive: "skive_1.flac" "skive_2.flac";
    /// A loop.
    Bevel: "bevel_1.flac" "bevel_2.flac";
    /// A loop.
    Sand: "sand_1.flac" "sand_2.flac";
    /// A loop.
    Burnish: "burnish_1.flac" "burnish_2.flac";
    /// A loop.
    EdgePaint: "edge_paint_1.flac" "edge_paint_2.flac";
    /// A loop.
    BoneRub: "bone_rub_1.flac" "bone_rub_2.flac";
    /// A loop.
    GlueBrush: "glue_brush_1.flac" "glue_brush_2.flac";
    /// A loop.
    Dauber: "dauber_1.flac" "dauber_2.flac";
    SpongeWet: "sponge_wet_1.ogg" "sponge_wet_2.ogg" "sponge_wet_3.ogg" "sponge_wet_4.ogg";
    /// Parts with glue come together.
    LeatherPress: "leather_press_1.ogg" "leather_press_2.ogg" "leather_press_3.ogg"
        "leather_press_4.ogg";
    StampHit: "stamp_hit_1.ogg" "stamp_hit_2.ogg" "stamp_hit_3.ogg" "stamp_hit_4.ogg"
        "stamp_hit_5.ogg" "stamp_hit_6.ogg";
    StampHitTilted: "stamp_hit_tilted_1.ogg" "stamp_hit_tilted_2.ogg" "stamp_hit_tilted_3.ogg"
        "stamp_hit_tilted_4.ogg" "stamp_hit_tilted_5.ogg";
    HolePunchHit: "hole_punch_hit_1.ogg" "hole_punch_hit_2.ogg" "hole_punch_hit_3.ogg"
        "hole_punch_hit_4.ogg" "hole_punch_hit_5.ogg";
    /// The rivet is not closed yet.
    RivetHit: "rivet_hit_1.ogg" "rivet_hit_2.ogg" "rivet_hit_3.ogg" "rivet_hit_4.ogg"
        "rivet_hit_5.ogg";
    /// The rivet is closed.
    RivetSet: "rivet_set_1.ogg" "rivet_set_2.ogg" "rivet_set_3.ogg";
    /// It sounds loose.
    RivetBent: "rivet_bent_1.ogg" "rivet_bent_2.ogg" "rivet_bent_3.ogg" "rivet_bent_4.ogg";
    FoldCreak: "fold_creak_1.ogg" "fold_creak_2.ogg" "fold_creak_3.ogg" "fold_creak_4.ogg"
        "fold_creak_5.ogg";
    LeatherPlace: "leather_place_1.ogg" "leather_place_2.ogg" "leather_place_3.ogg"
        "leather_place_4.ogg" "leather_place_5.ogg";
    LeatherSlide: "leather_slide_1.ogg" "leather_slide_2.ogg" "leather_slide_3.ogg"
        "leather_slide_4.ogg";
    ToolDown: "tool_down_1.ogg" "tool_down_2.ogg" "tool_down_3.ogg" "tool_down_4.ogg"
        "tool_down_5.ogg";
    ToolUp: "tool_up_1.ogg" "tool_up_2.ogg" "tool_up_3.ogg" "tool_up_4.ogg" "tool_up_5.ogg";
    PonyClose: "pony_close_1.ogg" "pony_close_2.ogg" "pony_close_3.ogg";
    /// A loop.
    RoundKnifeCut: "round_knife_cut_1.flac";
    /// A loop.
    RotaryCut: "rotary_cut_1.flac";
    /// A loop.
    StrapCut: "strap_cut_1.flac";
    /// A loop. One cut comes after the other.
    ShearsCut: "shears_cut_1.flac";
    /// A loop.
    Groove: "groove_1.flac";
    /// A loop.
    PenLine: "pen_line_1.flac";
    /// A loop.
    WheelMarks: "wheel_marks_1.flac";
    WeightPlace: "weight_place_1.ogg" "weight_place_2.ogg" "weight_place_3.ogg";
    /// A loop.
    FrenchSkive: "french_skive_1.flac";
    /// A loop.
    SplitPull: "split_pull_1.flac";
    /// The iron only marks the holes.
    PrickingHit: "pricking_hit_1.ogg" "pricking_hit_2.ogg" "pricking_hit_3.ogg"
        "pricking_hit_4.ogg" "pricking_hit_5.ogg";
    AwlPush: "awl_push_1.ogg" "awl_push_2.ogg" "awl_push_3.ogg" "awl_push_4.ogg" "awl_push_5.ogg";
    PunchSqueeze: "punch_squeeze_1.ogg" "punch_squeeze_2.ogg" "punch_squeeze_3.ogg"
        "punch_squeeze_4.ogg" "punch_squeeze_5.ogg";
    /// A strap end or an oblong hole.
    BigPunchHit: "big_punch_hit_1.ogg" "big_punch_hit_2.ogg" "big_punch_hit_3.ogg"
        "big_punch_hit_4.ogg";
    /// A small stamp for a pattern.
    CarveHit: "carve_hit_1.ogg" "carve_hit_2.ogg" "carve_hit_3.ogg" "carve_hit_4.ogg"
        "carve_hit_5.ogg" "carve_hit_6.ogg";
    /// The snap is fixed.
    SnapSet: "snap_set_1.ogg" "snap_set_2.ogg" "snap_set_3.ogg" "snap_set_4.ogg";
    /// A test of the new snap.
    SnapClose: "snap_close_1.ogg" "snap_close_2.ogg" "snap_close_3.ogg" "snap_close_4.ogg";
    HammerTap: "hammer_tap_1.ogg" "hammer_tap_2.ogg" "hammer_tap_3.ogg" "hammer_tap_4.ogg"
        "hammer_tap_5.ogg";
    WaxThread: "wax_thread_1.ogg" "wax_thread_2.ogg";
    /// A loop.
    StrandPull: "strand_pull_1.flac";
    StrandTight: "strand_tight_1.ogg" "strand_tight_2.ogg" "strand_tight_3.ogg"
        "strand_tight_4.ogg";
    /// The fid opens the braid.
    FidIn: "fid_in_1.ogg" "fid_in_2.ogg" "fid_in_3.ogg" "fid_in_4.ogg";
    /// A loop.
    ModelRub: "model_rub_1.flac";
    /// A loop.
    LiningSmooth: "lining_smooth_1.flac";
    WetDip: "wet_dip_1.ogg" "wet_dip_2.ogg" "wet_dip_3.ogg";
    /// A loop.
    WetPress: "wet_press_1.flac";
    ClipOn: "clip_on_1.ogg" "clip_on_2.ogg" "clip_on_3.ogg" "clip_on_4.ogg" "clip_on_5.ogg";
    /// A test of the new zip.
    ZipRun: "zip_run_1.ogg" "zip_run_2.ogg" "zip_run_3.ogg" "zip_run_4.ogg";
    /// The good side of the item comes outside.
    TurnOut: "turn_out_1.ogg" "turn_out_2.ogg" "turn_out_3.ogg";
    PliersGrip: "pliers_grip_1.ogg" "pliers_grip_2.ogg" "pliers_grip_3.ogg" "pliers_grip_4.ogg";
    /// A loop.
    LastStretch: "last_stretch_1.flac";
    /// A sale.
    CoinsIn: "coins_in_1.ogg" "coins_in_2.ogg" "coins_in_3.ogg" "coins_in_4.ogg";
    /// A purchase.
    CoinsOut: "coins_out_1.ogg" "coins_out_2.ogg" "coins_out_3.ogg" "coins_out_4.ogg";
    /// Not enough coins.
    CoinsNone: "coins_none_1.ogg" "coins_none_2.ogg" "coins_none_3.ogg";
    SheetUnroll: "sheet_unroll_1.ogg" "sheet_unroll_2.ogg" "sheet_unroll_3.ogg";
    SheetAway: "sheet_away_1.ogg" "sheet_away_2.ogg" "sheet_away_3.ogg";
    /// The guitar. The item is ready.
    ItemDone: "item_done_1.ogg" "item_done_2.ogg";
    /// The guitar. A new group of items is open.
    TierOpen: "tier_open_1.ogg";
    /// A star lands on the result. Play it faster for each next star.
    StarLand: "star_land_1.ogg" "star_land_2.ogg";
    /// The parcel shakes.
    ParcelShake: "parcel_shake_1.ogg" "parcel_shake_2.ogg";
    /// The parcel opens: paper and high bells.
    ParcelOpen: "parcel_open_1.ogg" "parcel_open_2.ogg";
    /// A small new thing.
    NewThing: "new_thing_1.ogg" "new_thing_2.ogg";
    /// A new customer: the bell above the door.
    DoorBell: "door_bell_1.ogg" "door_bell_2.ogg";
    UiPress: "ui_press_1.ogg" "ui_press_2.ogg" "ui_press_3.ogg" "ui_press_4.ogg" "ui_press_5.ogg";
    /// A different full screen.
    UiPage: "ui_page_1.ogg" "ui_page_2.ogg" "ui_page_3.ogg" "ui_page_4.ogg";
    UiOpen: "ui_open_1.ogg" "ui_open_2.ogg" "ui_open_3.ogg";
    UiClose: "ui_close_1.ogg" "ui_close_2.ogg" "ui_close_3.ogg";
    Photo: "photo_1.ogg" "photo_2.ogg";
    ShelfPlace: "shelf_place_1.ogg" "shelf_place_2.ogg" "shelf_place_3.ogg" "shelf_place_4.ogg";
    /// The bench below a hard hit. It comes with the sound of the tool. See `impacts.rs`.
    Thump: "thump_1.ogg" "thump_2.ogg" "thump_3.ogg";
    /// Brass and high strings: a gold moment.
    Shine: "shine_1.ogg" "shine_2.ogg";
    /// The strings for `Impact::note`. Each file is for three tones.
    Pluck: "pluck_1.ogg" "pluck_2.ogg" "pluck_3.ogg" "pluck_4.ogg" "pluck_5.ogg";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sound_has_real_files() {
        for sound in Sound::ALL {
            let is_loop = sound.files()[0].starts_with(b"fLaC");
            // `TierOpen` comes only a few times in a game.
            let least = if is_loop || *sound == Sound::TierOpen { 1 } else { 2 };
            assert!(sound.files().len() >= least, "{sound:?}");
            for file in sound.files() {
                assert!(file.starts_with(b"OggS") || file.starts_with(b"fLaC"), "{sound:?}");
            }
        }
    }
}
