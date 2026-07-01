//! Non-deterministic shadow branch insertion pass.

use utah_ir::{Dialect, Module, OpKind, Operation};

pub struct ShadowBranchPass;

impl ShadowBranchPass {
    pub fn run(module: &mut Module) -> usize {
        let mut count = 0;
        for func in &mut module.functions {
            for block in &mut func.region.blocks {
                let mut new_ops = Vec::new();
                for op in block.ops.drain(..) {
                    if let OpKind::CondBranch {
                        cond,
                        then_target,
                        else_target,
                    } = &op.kind
                    {
                        new_ops.push(Operation::new(
                            Dialect::utah_target(),
                            OpKind::ShadowBranch {
                                paths: vec![
                                    (then_target.clone(), *cond),
                                    (else_target.clone(), *cond),
                                ],
                            },
                        ));
                        count += 1;
                    }
                    new_ops.push(op);
                }
                block.ops = new_ops;
            }
            func.attrs.insert("shadow.branches".into(), "enabled".into());
        }
        count
    }
}
