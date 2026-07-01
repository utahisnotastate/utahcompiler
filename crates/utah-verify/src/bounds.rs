use crate::smt::SmtSolver;
use utah_ir::{Module, OpKind, Operation, Dialect};

pub struct BoundsChecker {
    solver: SmtSolver,
    insert_guards: bool,
}

impl BoundsChecker {
    pub fn new(insert_guards: bool) -> Self {
        Self {
            solver: SmtSolver::new(),
            insert_guards,
        }
    }

    pub fn analyze_and_harden(&self, module: &mut Module) -> BoundsReport {
        let warnings = self.solver.verify_module_bounds(module);
        let mut guards_inserted = 0usize;

        if self.insert_guards {
            for func in &mut module.functions {
                for block in &mut func.region.blocks {
                    let mut new_ops = Vec::new();
                    for op in block.ops.drain(..) {
                        if let OpKind::Load { ptr } = op.kind {
                            let len_id = utah_ir::ValueId(0);
                            let idx_id = utah_ir::ValueId(0);
                            new_ops.push(Operation::new(
                                Dialect::utah_mid(),
                                OpKind::BoundsCheck {
                                    ptr,
                                    len: len_id,
                                    index: idx_id,
                                },
                            ));
                            guards_inserted += 1;
                        }
                        new_ops.push(op);
                    }
                    block.ops = new_ops;
                }
            }
        }

        BoundsReport {
            warnings,
            guards_inserted,
        }
    }
}

#[derive(Debug, Default)]
pub struct BoundsReport {
    pub warnings: Vec<crate::smt::BoundsWarning>,
    pub guards_inserted: usize,
}
