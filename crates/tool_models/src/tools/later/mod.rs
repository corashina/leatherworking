//! The tools of the later stages. `kit` holds what more than one of them needs.

pub(super) mod assembly;
pub(super) mod chisels;
pub(super) mod cut;
pub(super) mod cut_small;
pub(super) mod decorate;
mod kit;
pub(super) mod measure;
pub(super) mod punch;
pub(super) mod stitch;

#[cfg(test)]
mod tests {
    use crate::model::{Model, ToolKind};
    use crate::tools::build;

    /// The most triangles for one of these tools. Most tools need much less.
    const MAX: usize = 40_000;

    /// The place of the first later tool in `ToolKind::ALL`.
    const FIRST: usize = 24;

    #[test]
    fn each_later_tool_is_small_enough() {
        let faults: Vec<String> = ToolKind::ALL[FIRST..]
            .iter()
            .map(|&k| (k.id(), build(Model::Tool(k)).triangle_count()))
            .filter(|(_, n)| *n > MAX)
            .map(|(id, n)| format!("{id}: {n} triangles"))
            .collect();
        assert!(faults.is_empty(), "{faults:#?}");
    }
}
