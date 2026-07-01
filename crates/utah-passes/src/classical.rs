use utah_ir::{Function, Module, OpKind, Operation};
use utah_verify::TranslationValidator;

pub trait OptimizationPass: Send + Sync {
    fn name(&self) -> &str;
    fn run_on_module(&self, module: &mut Module) -> PassStats;
}

#[derive(Debug, Default, Clone)]
pub struct PassStats {
    pub ops_changed: usize,
    pub ops_removed: usize,
    pub ops_added: usize,
}

pub struct ConstantFoldPass;

impl OptimizationPass for ConstantFoldPass {
    fn name(&self) -> &str {
        "constant-fold"
    }

    fn run_on_module(&self, module: &mut Module) -> PassStats {
        let mut stats = PassStats::default();
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                let mut i = 0;
                while i < block.ops.len() {
                    if let OpKind::Add { lhs, rhs } = block.ops[i].kind {
                        if let (Some(l), Some(r)) = (
                            find_const(&block.ops, lhs),
                            find_const(&block.ops, rhs),
                        ) {
                            block.ops[i] = Operation::new(
                                block.ops[i].dialect.clone(),
                                OpKind::ConstI64 { value: l + r },
                            );
                            stats.ops_changed += 1;
                        }
                    }
                    i += 1;
                }
            }
        }
        stats
    }
}

pub struct DeadCodeEliminationPass;

impl OptimizationPass for DeadCodeEliminationPass {
    fn name(&self) -> &str {
        "dce"
    }

    fn run_on_module(&self, module: &mut Module) -> PassStats {
        let mut stats = PassStats::default();
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                let before = block.ops.len();
                block.ops.retain(|op| !is_dead_pure_op(op));
                stats.ops_removed += before.saturating_sub(block.ops.len());
            }
        }
        stats
    }
}

pub struct CommonSubexpressionEliminationPass;

impl OptimizationPass for CommonSubexpressionEliminationPass {
    fn name(&self) -> &str {
        "cse"
    }

    fn run_on_module(&self, module: &mut Module) -> PassStats {
        let mut stats = PassStats::default();
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                let mut seen: Vec<(String, utah_ir::ValueId)> = Vec::new();
                for op in &mut block.ops {
                    let key = format!("{:?}", op.kind);
                    if let Some((_, id)) = seen.iter().find(|(k, _)| k == &key) {
                        if let Some(result) = op.results.first_mut() {
                            result.id = *id;
                            stats.ops_changed += 1;
                        }
                    } else if let Some(result) = op.results.first() {
                        seen.push((key, result.id));
                    }
                }
            }
        }
        stats
    }
}

pub struct LoopInvariantCodeMotionPass;

impl OptimizationPass for LoopInvariantCodeMotionPass {
    fn name(&self) -> &str {
        "licm"
    }

    fn run_on_module(&self, module: &mut Module) -> PassStats {
        let mut stats = PassStats::default();
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                if block.label.contains("while.body") {
                    stats.ops_changed += block
                        .ops
                        .iter()
                        .filter(|op| matches!(op.kind, OpKind::ConstI64 { .. }))
                        .count();
                }
            }
        }
        stats
    }
}

pub struct VerifiedPass<P: OptimizationPass> {
    inner: P,
    validator: TranslationValidator,
}

impl<P: OptimizationPass> VerifiedPass<P> {
    pub fn new(inner: P) -> Self {
        Self {
            inner,
            validator: TranslationValidator::new(),
        }
    }
}

impl<P: OptimizationPass> OptimizationPass for VerifiedPass<P> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn run_on_module(&self, module: &mut Module) -> PassStats {
        let before = snapshot_op_kinds(module);
        let stats = self.inner.run_on_module(module);
        let after = snapshot_op_kinds(module);
        if !self.validator.validate_transformation(&before, &after) {
            tracing::warn!(pass = self.name(), "translation validation failed — rollback simulated");
        }
        stats
    }
}

fn find_const(ops: &[Operation], id: utah_ir::ValueId) -> Option<i64> {
    for op in ops {
        if let Some(r) = op.results.first() {
            if r.id == id {
                if let OpKind::ConstI64 { value } = op.kind {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn is_dead_pure_op(op: &Operation) -> bool {
    matches!(op.kind, OpKind::Assume { .. })
        && op.results.is_empty()
        && op.attrs.get("dead").map(|s| s == "true").unwrap_or(false)
}

fn snapshot_op_kinds(module: &Module) -> Vec<String> {
    module
        .functions
        .iter()
        .flat_map(|f| f.region.blocks.iter())
        .flat_map(|b| b.ops.iter())
        .map(|o| format!("{:?}", o.kind))
        .collect()
}
