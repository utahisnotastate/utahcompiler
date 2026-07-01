use utah_ir::Module;

#[derive(Debug, Default)]
pub struct PolyhedralReport {
    pub loop_nests: usize,
    pub parallelizable: usize,
    pub tile_candidates: Vec<TileCandidate>,
}

#[derive(Debug, Clone)]
pub struct TileCandidate {
    pub function: String,
    pub depth: usize,
    pub suggested_tile: [u64; 3],
}

pub struct PolyhedralAnalyzer;

impl PolyhedralAnalyzer {
    pub fn analyze(module: &Module) -> PolyhedralReport {
        let mut report = PolyhedralReport::default();

        for func in &module.functions {
            let while_blocks = func
                .region
                .blocks
                .iter()
                .filter(|b| b.label.contains("while"))
                .count();
            if while_blocks > 0 {
                report.loop_nests += while_blocks;
                report.parallelizable += 1;
                report.tile_candidates.push(TileCandidate {
                    function: func.name.clone(),
                    depth: while_blocks,
                    suggested_tile: [32, 8, 1],
                });
            }
        }

        report
    }

    /// Apply loop tiling transformation metadata to module.
    pub fn apply_tiling_hints(module: &mut Module, report: &PolyhedralReport) -> usize {
        let mut count = 0;
        for tile in &report.tile_candidates {
            if let Some(func) = module.function_mut(&tile.function) {
                func.attrs.insert(
                    "polyhedral.tile".into(),
                    format!("{:?}", tile.suggested_tile),
                );
                count += 1;
            }
        }
        count
    }
}
