use crate::{Dialect, DialectLevel, Module, MorphicLattice, OpKind, Operation};
use tracing::{debug, info};

/// Progressive lowering across dialect levels.
pub struct LoweringPipeline {
    pub stages: Vec<Box<dyn LoweringPass>>,
}

pub trait LoweringPass: Send + Sync {
    fn name(&self) -> &str;
    fn from_level(&self) -> DialectLevel;
    fn to_level(&self) -> DialectLevel;
    fn run(&self, module: &mut Module) -> usize;
}

impl LoweringPipeline {
    pub fn standard() -> Self {
        Self {
            stages: vec![
                Box::new(TensorToMidLowering),
                Box::new(MidToLowLowering),
                Box::new(LowToTargetLowering),
                Box::new(TargetToUmlLowering),
            ],
        }
    }

    pub fn run(&self, module: &mut Module) -> LoweringReport {
        let mut report = LoweringReport::default();
        for stage in &self.stages {
            let transformed = stage.run(module);
            debug!(
                pass = stage.name(),
                transformed,
                "lowering stage complete"
            );
            report.stages.push(StageReport {
                name: stage.name().to_string(),
                ops_transformed: transformed,
                from: stage.from_level(),
                to: stage.to_level(),
            });
        }
        report.uml = MorphicLattice::from_module(module);
        info!(nodes = report.uml.node_count(), "UML lattice materialized");
        report
    }
}

#[derive(Debug, Default)]
pub struct LoweringReport {
    pub stages: Vec<StageReport>,
    pub uml: MorphicLattice,
}

#[derive(Debug)]
pub struct StageReport {
    pub name: String,
    pub ops_transformed: usize,
    pub from: DialectLevel,
    pub to: DialectLevel,
}

struct TensorToMidLowering;

impl LoweringPass for TensorToMidLowering {
    fn name(&self) -> &str {
        "tensor-to-mid"
    }
    fn from_level(&self) -> DialectLevel {
        DialectLevel::High
    }
    fn to_level(&self) -> DialectLevel {
        DialectLevel::Mid
    }
    fn run(&self, module: &mut Module) -> usize {
        let mut count = 0;
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                for op in &mut block.ops {
                    if op.dialect.level == DialectLevel::High {
                        match &op.kind {
                            OpKind::TensorMatmul { lhs, rhs } => {
                                op.dialect = Dialect::utah_mid();
                                op.kind = OpKind::Call {
                                    callee: "__utah_matmul".into(),
                                    args: vec![*lhs, *rhs],
                                };
                                count += 1;
                            }
                            OpKind::TensorReduce { input, axis } => {
                                op.dialect = Dialect::utah_mid();
                                op.attrs.insert("axis".into(), axis.to_string());
                                op.kind = OpKind::Call {
                                    callee: "__utah_reduce".into(),
                                    args: vec![*input],
                                };
                                count += 1;
                            }
                            _ => {}
                        }
                    }
                }
            }
            func.dialect = Dialect::utah_mid();
        }
        count
    }
}

struct MidToLowLowering;

impl LoweringPass for MidToLowLowering {
    fn name(&self) -> &str {
        "mid-to-low"
    }
    fn from_level(&self) -> DialectLevel {
        DialectLevel::Mid
    }
    fn to_level(&self) -> DialectLevel {
        DialectLevel::Low
    }
    fn run(&self, module: &mut Module) -> usize {
        let mut count = 0;
        for func in &mut module.functions {
            let mut new_ops: Vec<(String, Vec<Operation>)> = Vec::new();
            for block in &func.region.blocks {
                let mut expanded = Vec::new();
                for op in &block.ops {
                    if matches!(op.kind, OpKind::Alloca { .. }) {
                        expanded.push(op.clone());
                        count += 1;
                    } else if let OpKind::Store { ptr, value } = &op.kind {
                        let mut low = Operation::new(Dialect::utah_low(), OpKind::Store { ptr: *ptr, value: *value });
                        low.results = op.results.clone();
                        expanded.push(low);
                        count += 1;
                    } else {
                        expanded.push(op.clone());
                    }
                }
                new_ops.push((block.label.clone(), expanded));
            }
            for (label, ops) in new_ops {
                if let Some(block) = func.region.block_mut(&label) {
                    block.ops = ops;
                }
            }
            func.dialect = Dialect::utah_low();
        }
        count
    }
}

struct LowToTargetLowering;

impl LoweringPass for LowToTargetLowering {
    fn name(&self) -> &str {
        "low-to-target"
    }
    fn from_level(&self) -> DialectLevel {
        DialectLevel::Low
    }
    fn to_level(&self) -> DialectLevel {
        DialectLevel::Target
    }
    fn run(&self, module: &mut Module) -> usize {
        let mut count = 0;
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                for op in &mut block.ops {
                    if matches!(op.kind, OpKind::Add { .. } | OpKind::Mul { .. }) {
                        op.dialect = Dialect::utah_target();
                        count += 1;
                    }
                }
            }
            func.dialect = Dialect::utah_target();
        }
        count
    }
}

struct TargetToUmlLowering;

impl LoweringPass for TargetToUmlLowering {
    fn name(&self) -> &str {
        "target-to-uml"
    }
    fn from_level(&self) -> DialectLevel {
        DialectLevel::Target
    }
    fn to_level(&self) -> DialectLevel {
        DialectLevel::Uml
    }
    fn run(&self, module: &mut Module) -> usize {
        let mut count = 0;
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                for op in &mut block.ops {
                    op.dialect = Dialect::utah_uml();
                    op.attrs
                        .insert("uml.morph".into(), "ready".into());
                    count += 1;
                }
            }
            func.dialect = Dialect::utah_uml();
        }
        count
    }
}

/// Extract parallel loop nests for GPU/NPU offload.
pub fn extract_gpu_kernels(module: &Module) -> Vec<GpuKernelSpec> {
    let mut kernels = Vec::new();
    for func in &module.functions {
        let mut parallel_loops = 0usize;
        for block in &func.region.blocks {
            for op in &block.ops {
                if let OpKind::Call { callee, .. } = &op.kind {
                    if callee.contains("parallel") || callee.contains("matmul") {
                        parallel_loops += 1;
                    }
                }
            }
        }
        if parallel_loops > 0 {
            kernels.push(GpuKernelSpec {
                function: func.name.clone(),
                grid: [1, 1, 1],
                block: [256, 1, 1],
                estimated_speedup: 1.5 + parallel_loops as f64 * 0.3,
            });
        }
    }
    kernels
}

#[derive(Debug, Clone)]
pub struct GpuKernelSpec {
    pub function: String,
    pub grid: [u32; 3],
    pub block: [u32; 3],
    pub estimated_speedup: f64,
}
