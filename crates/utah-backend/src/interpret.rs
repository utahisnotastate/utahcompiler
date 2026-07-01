use std::collections::HashMap;
use utah_ir::{Module, OpKind, ValueId};

/// Tree-walking interpreter for Utah IR — enables run/test without native codegen.
pub struct Interpreter;

#[derive(Debug)]
pub struct InterpretResult {
    pub return_value: Option<i64>,
    pub ops_executed: usize,
}

impl Interpreter {
    pub fn run_main(&mut self, module: &Module) -> Result<InterpretResult, String> {
        let main = module
            .function("main")
            .ok_or_else(|| "no main function".to_string())?;
        self.run_function(module, main, &[])
    }

    pub fn run_function(
        &mut self,
        module: &Module,
        func: &utah_ir::Function,
        args: &[i64],
    ) -> Result<InterpretResult, String> {
        let mut values: HashMap<ValueId, i64> = HashMap::new();
        let mut mem: HashMap<ValueId, i64> = HashMap::new();
        let mut ops_executed = 0usize;
        let mut current_block = func.region.entry.clone();
        let mut return_value = None;

        // Parameters receive ValueIds 0..n-1 during lowering.
        for (i, arg) in args.iter().enumerate() {
            values.insert(ValueId(i as u32), *arg);
        }

        loop {
            let block = func
                .region
                .blocks
                .iter()
                .find(|b| b.label == current_block)
                .ok_or_else(|| format!("block not found: {current_block}"))?;

            let mut pc = 0usize;
            let mut jumped = false;
            while pc < block.ops.len() {
                let op = &block.ops[pc];
                ops_executed += 1;

                match &op.kind {
                    OpKind::ConstI64 { value } => {
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, *value);
                        }
                    }
                    OpKind::Add { lhs, rhs } => {
                        let l = val(&values, &mem, *lhs);
                        let r = val(&values, &mem, *rhs);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, l + r);
                        }
                    }
                    OpKind::Sub { lhs, rhs } => {
                        let l = val(&values, &mem, *lhs);
                        let r = val(&values, &mem, *rhs);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, l - r);
                        }
                    }
                    OpKind::Mul { lhs, rhs } => {
                        let l = val(&values, &mem, *lhs);
                        let r = val(&values, &mem, *rhs);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, l * r);
                        }
                    }
                    OpKind::Div { lhs, rhs } => {
                        let l = val(&values, &mem, *lhs);
                        let r = val(&values, &mem, *rhs);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, if r != 0 { l / r } else { 0 });
                        }
                    }
                    OpKind::Mod { lhs, rhs } => {
                        let l = val(&values, &mem, *lhs);
                        let r = val(&values, &mem, *rhs);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, if r != 0 { l % r } else { 0 });
                        }
                    }
                    OpKind::CmpEq { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) == val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::CmpNe { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) != val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::CmpLt { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) < val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::CmpLe { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) <= val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::CmpGt { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) > val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::CmpGe { lhs, rhs } => {
                        let res = (val(&values, &mem, *lhs) >= val(&values, &mem, *rhs)) as i64;
                        if let Some(r) = op.results.first() {
                            values.insert(r.id, res);
                        }
                    }
                    OpKind::Neg { input } => {
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, -val(&values, &mem, *input));
                        }
                    }
                    OpKind::Store { ptr, value } => {
                        mem.insert(*ptr, val(&values, &mem, *value));
                    }
                    OpKind::Load { ptr } => {
                        let v = mem.get(ptr).copied().unwrap_or(0);
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, v);
                        }
                    }
                    OpKind::Call { callee, args: call_args } => {
                        let callee_func = module
                            .function(callee)
                            .ok_or_else(|| format!("undefined function: {callee}"))?;
                        let call_vals: Vec<i64> = call_args
                            .iter()
                            .map(|a| val(&values, &mem, *a))
                            .collect();
                        let result = self.run_function(module, callee_func, &call_vals)?;
                        if let Some(res) = op.results.first() {
                            values.insert(res.id, result.return_value.unwrap_or(0));
                        }
                        ops_executed += result.ops_executed;
                    }
                    OpKind::Return { value } => {
                        return_value = value.map(|v| val(&values, &mem, v));
                        return Ok(InterpretResult {
                            return_value,
                            ops_executed,
                        });
                    }
                    OpKind::Branch { target } => {
                        current_block = target.clone();
                        jumped = true;
                        break;
                    }
                    OpKind::CondBranch {
                        cond,
                        then_target,
                        else_target,
                    } => {
                        let c = val(&values, &mem, *cond);
                        current_block = if c != 0 {
                            then_target.clone()
                        } else {
                            else_target.clone()
                        };
                        jumped = true;
                        break;
                    }
                    OpKind::Alloca { .. } => {
                        if let Some(r) = op.results.first() {
                            mem.entry(r.id).or_insert(0);
                        }
                    }
                    _ => {}
                }
                pc += 1;
            }

            if !jumped {
                break;
            }
        }

        Ok(InterpretResult {
            return_value,
            ops_executed,
        })
    }
}

fn val(values: &HashMap<ValueId, i64>, mem: &HashMap<ValueId, i64>, id: ValueId) -> i64 {
    values.get(&id).copied().unwrap_or_else(|| mem.get(&id).copied().unwrap_or(0))
}

impl Default for Interpreter {
    fn default() -> Self {
        Self
    }
}
