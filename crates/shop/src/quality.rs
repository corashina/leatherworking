use serde::{Deserialize, Serialize};

/// The score of each part, 0..=100. `None` when the item does not use the part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartScores {
    /// Stitches and thread ends.
    pub stitches: Option<u8>,
    /// Marks, cuts and skiving.
    pub cuts: Option<u8>,
    pub edges: Option<u8>,
    pub holes: Option<u8>,
    /// Glue, folds and hardware.
    pub assembly: Option<u8>,
    /// Dye, stamp and flaws.
    pub surface: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartWeights {
    pub stitches: u32,
    pub cuts: u32,
    pub edges: u32,
    pub holes: u32,
    pub assembly: u32,
    pub surface: u32,
}

impl PartWeights {
    pub fn total(&self) -> u32 {
        self.stitches + self.cuts + self.edges + self.holes + self.assembly + self.surface
    }

    /// The weighted average. The weight of a part that is not used goes to the other parts.
    /// No parts give 0.
    pub fn quality(&self, scores: &PartScores) -> u8 {
        let parts = [
            (scores.stitches, self.stitches),
            (scores.cuts, self.cuts),
            (scores.edges, self.edges),
            (scores.holes, self.holes),
            (scores.assembly, self.assembly),
            (scores.surface, self.surface),
        ];
        let (sum, weight) = parts
            .iter()
            .filter_map(|(score, weight)| Some((u32::from((*score)?.min(100)), weight)))
            .fold((0, 0), |(sum, total), (score, weight)| (sum + score * weight, total + weight));
        if weight == 0 { 0 } else { (sum as f32 / weight as f32).round() as u8 }
    }
}

/// The factor on straight lines between the pairs of quality and factor.
pub fn factor_at(curve: &[[f32; 2]], quality: u8) -> f32 {
    let q = f32::from(quality);
    let last = curve.last().map_or(1.0, |p| p[1]);
    if let Some(first) = curve.first().filter(|p| q <= p[0]) {
        return first[1];
    }
    curve.windows(2).find(|w| q <= w[1][0]).map_or(last, |w| {
        let [[q0, f0], [q1, f1]] = [w[0], w[1]];
        f0 + (f1 - f0) * (q - q0) / (q1 - q0)
    })
}
