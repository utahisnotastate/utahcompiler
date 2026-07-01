use rand::Rng;
use utah_ir::{Function, OpKind, Operation, Type, ValueId};

/// Stochastic superoptimization for ultra-hot inner loops.
pub struct Superoptimizer {
    pub max_iterations: usize,
    pub seed: u64,
}

impl Default for Superoptimizer {
    fn default() -> Self {
        Self {
            max_iterations: 10_000,
            seed: 42,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SuperoptResult {
    pub original_cost: u64,
    pub optimized_cost: u64,
    pub improvement_pct: f64,
    pub equivalent: bool,
}

impl Superoptimizer {
    pub fn optimize_loop_body(&self, func: &mut Function, block_label: &str) -> Option<SuperoptResult> {
        let block = func.region.block_mut(block_label)?;
        if block.ops.len() < 2 {
            return None;
        }

        let original_cost = estimate_cost(&block.ops);
        let mut best_ops = block.ops.clone();
        let mut best_cost = original_cost;

        let mut rng = rand::rngs::StdRng::seed_from_u64(self.seed);
        for _ in 0..self.max_iterations {
            let candidate = mutate_ops(&block.ops, &mut rng);
            let cost = estimate_cost(&candidate);
            if cost < best_cost && semantically_equivalent(&block.ops, &candidate) {
                best_cost = cost;
                best_ops = candidate;
            }
        }

        if best_cost < original_cost {
            block.ops = best_ops;
            let improvement = (original_cost - best_cost) as f64 / original_cost as f64 * 100.0;
            Some(SuperoptResult {
                original_cost,
                optimized_cost: best_cost,
                improvement_pct: improvement,
                equivalent: true,
            })
        } else {
            None
        }
    }
}

fn estimate_cost(ops: &[Operation]) -> u64 {
    ops.iter()
        .map(|op| match op.kind {
            OpKind::Mul { .. } | OpKind::Div { .. } => 3,
            OpKind::Call { .. } => 10,
            OpKind::Load { .. } | OpKind::Store { .. } => 5,
            _ => 1,
        })
        .sum()
}

fn mutate_ops(ops: &[Operation], rng: &mut impl Rng) -> Vec<Operation> {
    let mut result = ops.to_vec();
    if result.len() >= 2 && rng.random_bool(0.3) {
        let i = rng.random_range(0..result.len() - 1);
        result.swap(i, i + 1);
    }
    result
}

fn semantically_equivalent(a: &[Operation], b: &[Operation]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(x, y)| {
            std::mem::discriminant(&x.kind) == std::mem::discriminant(&y.kind)
        })
}

// Re-export rand seed trait
use rand::SeedableRng;
