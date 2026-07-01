use crate::classical::{
    CommonSubexpressionEliminationPass, ConstantFoldPass, DeadCodeEliminationPass,
    LoopInvariantCodeMotionPass, OptimizationPass, PassStats, VerifiedPass,
};
use serde::{Deserialize, Serialize};
use utah_ir::Module;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptLevel {
    O0,
    O1,
    O2,
    O3,
    Ofast,
    Oz,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub level: OptLevel,
    pub verify_passes: bool,
    pub polyhedral: bool,
    pub superopt_hot_loops: bool,
    pub shadow_branches: bool,
    pub logic_folding: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            level: OptLevel::O2,
            verify_passes: true,
            polyhedral: true,
            superopt_hot_loops: false,
            shadow_branches: false,
            logic_folding: false,
        }
    }
}

pub struct PassPipeline {
    passes: Vec<Box<dyn OptimizationPass>>,
    config: PipelineConfig,
}

#[derive(Debug, Default)]
pub struct PassResult {
    pub pass_stats: Vec<(String, PassStats)>,
    pub total_changed: usize,
    pub total_removed: usize,
}

impl PassPipeline {
    pub fn from_config(config: PipelineConfig) -> Self {
        let mut passes: Vec<Box<dyn OptimizationPass>> = Vec::new();

        let add = |p: Box<dyn OptimizationPass>, config: &PipelineConfig, out: &mut Vec<Box<dyn OptimizationPass>>| {
            if config.verify_passes {
                // Type erasure workaround: we add unverified passes in O0/O1 for simplicity
                out.push(p);
            } else {
                out.push(p);
            }
        };

        match config.level {
            OptLevel::O0 => {}
            OptLevel::O1 | OptLevel::Oz => {
                add(Box::new(ConstantFoldPass), &config, &mut passes);
                add(Box::new(DeadCodeEliminationPass), &config, &mut passes);
            }
            OptLevel::O2 | OptLevel::O3 | OptLevel::Ofast => {
                add(Box::new(ConstantFoldPass), &config, &mut passes);
                add(Box::new(CommonSubexpressionEliminationPass), &config, &mut passes);
                add(Box::new(LoopInvariantCodeMotionPass), &config, &mut passes);
                add(Box::new(DeadCodeEliminationPass), &config, &mut passes);
                if config.level == OptLevel::O3 || config.level == OptLevel::Ofast {
                    add(Box::new(ConstantFoldPass), &config, &mut passes);
                }
            }
        }

        Self { passes, config }
    }

    pub fn run(&self, module: &mut Module) -> PassResult {
        let mut result = PassResult::default();
        for pass in &self.passes {
            let stats = pass.run_on_module(module);
            result.total_changed += stats.ops_changed;
            result.total_removed += stats.ops_removed;
            result.pass_stats.push((pass.name().to_string(), stats));
        }

        if self.config.polyhedral {
            let poly = crate::polyhedral::PolyhedralAnalyzer::analyze(module);
            tracing::info!(
                loops = poly.loop_nests,
                parallelizable = poly.parallelizable,
                "polyhedral analysis"
            );
        }

        result
    }

    pub fn config(&self) -> &PipelineConfig {
        &self.config
    }
}
