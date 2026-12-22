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
    /// A loop. The blade moves in the leather.
    KnifeCut: "knife_cut_1.wav" "knife_cut_2.wav";
    KnifeIn: "knife_in_1.ogg" "knife_in_2.ogg" "knife_in_3.ogg" "knife_in_4.ogg";
    KnifeOut: "knife_out_1.ogg" "knife_out_2.ogg" "knife_out_3.ogg" "knife_out_4.ogg";
    ChiselPlace: "chisel_place_1.ogg" "chisel_place_2.ogg" "chisel_place_3.ogg" "chisel_place_4.ogg";
    ChiselHitSoft: "chisel_hit_soft_1.ogg" "chisel_hit_soft_2.ogg" "chisel_hit_soft_3.ogg"
        "chisel_hit_soft_4.ogg" "chisel_hit_soft_5.ogg" "chisel_hit_soft_6.ogg";
    ChiselHitMedium: "chisel_hit_medium_1.ogg" "chisel_hit_medium_2.ogg" "chisel_hit_medium_3.ogg"
        "chisel_hit_medium_4.ogg" "chisel_hit_medium_5.ogg" "chisel_hit_medium_6.ogg";
    ChiselHitHard: "chisel_hit_hard_1.ogg" "chisel_hit_hard_2.ogg" "chisel_hit_hard_3.ogg"
        "chisel_hit_hard_4.ogg" "chisel_hit_hard_5.ogg" "chisel_hit_hard_6.ogg";
    /// Dull and loose. The chisel had a wrong angle.
    ChiselHitTilted: "chisel_hit_tilted_1.ogg" "chisel_hit_tilted_2.ogg" "chisel_hit_tilted_3.ogg"
        "chisel_hit_tilted_4.ogg" "chisel_hit_tilted_5.ogg" "chisel_hit_tilted_6.ogg";
    ChiselPull: "chisel_pull_1.ogg" "chisel_pull_2.ogg" "chisel_pull_3.ogg" "chisel_pull_4.ogg";
    NeedleIn: "needle_in_1.ogg" "needle_in_2.ogg" "needle_in_3.ogg" "needle_in_4.ogg"
        "needle_in_5.ogg" "needle_in_6.ogg";
    /// A loop. The thread runs through the hole.
    ThreadPull: "thread_pull_1.wav" "thread_pull_2.wav";
    ThreadTight: "thread_tight_1.ogg" "thread_tight_2.ogg" "thread_tight_3.ogg" "thread_tight_4.ogg"
        "thread_tight_5.ogg" "thread_tight_6.ogg";
    /// The leather creaks.
    ThreadTooTight: "thread_too_tight_1.ogg" "thread_too_tight_2.ogg" "thread_too_tight_3.ogg"
        "thread_too_tight_4.ogg";
    ThreadSnip: "thread_snip_1.ogg" "thread_snip_2.ogg" "thread_snip_3.ogg" "thread_snip_4.ogg"
        "thread_snip_5.ogg";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sound_has_two_or_more_real_files() {
        for sound in Sound::ALL {
            assert!(sound.files().len() >= 2, "{sound:?}");
            for file in sound.files() {
                assert!(file.starts_with(b"OggS") || file.starts_with(b"RIFF"), "{sound:?}");
            }
        }
    }
}
