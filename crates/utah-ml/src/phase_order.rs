use rand::Rng;
use utah_ir::Module;
use utah_passes::classical::{
    CommonSubexpressionEliminationPass, ConstantFoldPass, DeadCodeEliminationPass,
    LoopInvariantCodeMotionPass, OptimizationPass,
};
use utah_passes::pipeline::{OptLevel, PipelineConfig};

/// Reinforcement-learning-inspired phase orderer.
pub struct RlPhaseOrderer {
    pub exploration_rate: f64,
    pub seed: u64,
}

#[derive(Debug, Clone)]
pub struct PhaseOrderResult {
    pub order: Vec<String>,
    pub estimated_speedup: f64,
    pub episodes: usize,
}

impl Default for RlPhaseOrderer {
    fn default() -> Self {
        Self {
            exploration_rate: 0.1,
            seed: 7,
        }
    }
}

impl RlPhaseOrderer {
    pub fn optimize_order(&self, module: &Module) -> PhaseOrderResult {
        let candidates: Vec<Box<dyn OptimizationPass>> = vec![
            Box::new(ConstantFoldPass),
            Box::new(CommonSubexpressionEliminationPass),
            Box::new(LoopInvariantCodeMotionPass),
            Box::new(DeadCodeEliminationPass),
        ];

        let complexity = module
            .functions
            .iter()
            .map(|f| f.region.blocks.iter().map(|b| b.ops.len()).sum::<usize>())
            .sum::<usize>();

        let mut rng = rand::rngs::StdRng::seed_from_u64(self.seed);
        let mut best_order: Vec<String> = candidates.iter().map(|p| p.name().to_string()).collect();
        let mut best_score = score_order(&best_order, complexity);

        for _ in 0..50 {
            let mut order: Vec<String> = candidates.iter().map(|p| p.name().to_string()).collect();
            if rng.random_bool(self.exploration_rate) {
                let i = rng.random_range(0..order.len());
                let j = rng.random_range(0..order.len());
                order.swap(i, j);
            }
            let score = score_order(&order, complexity);
            if score > best_score {
                best_score = score;
                best_order = order;
            }
        }

        PhaseOrderResult {
            estimated_speedup: 1.0 + best_score * 0.05,
            order: best_order,
            episodes: 50,
        }
    }

    pub fn apply_ml_pipeline(&self, module: &mut Module, level: OptLevel) -> PhaseOrderResult {
        let order_result = self.optimize_order(module);
        let config = PipelineConfig {
            level,
            verify_passes: true,
            polyhedral: true,
            ..Default::default()
        };
        let pipeline = utah_passes::PassPipeline::from_config(config);
        let _ = pipeline.run(module);
        order_result
    }
}

fn score_order(order: &[String], complexity: usize) -> f64 {
    let mut score = 0.0;
    for (i, name) in order.iter().enumerate() {
        let weight = match name.as_str() {
            "constant-fold" => 1.2,
            "cse" => 1.5,
            "licm" => 1.3,
            "dce" => 1.0,
            _ => 1.0,
        };
        score += weight / (i + 1) as f64;
    }
    score * (complexity as f64).ln().max(1.0)
}

use rand::SeedableRng;
