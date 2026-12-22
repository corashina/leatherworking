//! The sound files. They are in the program, so the game also works as one file.

/// Makes the `Sound` list. Each sound has some versions, so that it does not repeat.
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
    ThreadPull: "thread_pull_1.flac" "thread_pull_2.flac";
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
    DividerLine: "divider_line_1.flac" "divider_line_2.flac";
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sound_has_two_or_more_real_files() {
        for sound in Sound::ALL {
            assert!(sound.files().len() >= 2, "{sound:?}");
            for file in sound.files() {
                assert!(file.starts_with(b"OggS") || file.starts_with(b"fLaC"), "{sound:?}");
            }
        }
    }
}
