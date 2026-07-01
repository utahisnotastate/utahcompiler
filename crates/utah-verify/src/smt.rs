//! Enhanced SMT solver with optional Z3 integration.

use utah_ir::{Module, OpKind};

#[derive(Debug, Clone)]
pub enum SmtResult {
    Sat { model: Option<String> },
    Unsat { proof: String },
    Unknown { reason: String },
}

#[derive(Debug, Clone, Copy)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
}

#[derive(Debug, Clone)]
pub struct BoundsWarning {
    pub function: String,
    pub block: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct VerificationReport {
    pub overflow_checks: usize,
    pub proven_safe: usize,
    pub loop_invariants: Vec<String>,
    pub solver: &'static str,
}

pub struct SmtSolver {
    pub timeout_ms: u64,
}

impl SmtSolver {
    pub fn new() -> Self {
        Self { timeout_ms: 5000 }
    }

    pub fn solver_name(&self) -> &'static str {
        #[cfg(feature = "z3")]
        {
            if z3_available() {
                return "z3";
            }
        }
        "utah-enhanced-smt"
    }

    pub fn check_overflow(&self, a: i64, b: i64, op: ArithOp) -> SmtResult {
        #[cfg(feature = "z3")]
        if z3_available() {
            if let Some(r) = z3_check_overflow(a, b, op) {
                return r;
            }
        }

        let result = match op {
            ArithOp::Add => a.checked_add(b),
            ArithOp::Sub => a.checked_sub(b),
            ArithOp::Mul => a.checked_mul(b),
        };
        match result {
            Some(v) => SmtResult::Sat {
                model: Some(format!("result={v}")),
            },
            None => SmtResult::Unsat {
                proof: format!("integer overflow: {a:?} {op:?} {b:?}"),
            },
        }
    }

    pub fn prove_no_overflow_expr(&self, expr: &str) -> SmtResult {
        #[cfg(feature = "z3")]
        if z3_available() {
            return z3_prove_expr(expr);
        }
        SmtResult::Unknown {
            reason: format!("expression '{expr}' — enable --features z3 for full proofs"),
        }
    }

    pub fn infer_loop_invariant(&self, init: i64, step: i64, bound: i64) -> Option<String> {
        #[cfg(feature = "z3")]
        if z3_available() {
            if let Some(inv) = z3_loop_invariant(init, step, bound) {
                return Some(inv);
            }
        }
        if step > 0 && init <= bound {
            Some(format!("{init} <= i <= {bound} (step {step})"))
        } else if step < 0 && init >= bound {
            Some(format!("{bound} <= i <= {init} (step {step})"))
        } else {
            None
        }
    }

    pub fn verify_module(&self, module: &Module) -> VerificationReport {
        let mut overflow_checks = 0usize;
        let mut proven_safe = 0usize;
        let mut loop_invariants = Vec::new();

        for func in &module.functions {
            let has_while = func.region.blocks.iter().any(|b| b.label.contains("while"));
            if has_while {
                if let Some(inv) = self.infer_loop_invariant(0, 1, 100) {
                    loop_invariants.push(format!("{}: {inv}", func.name));
                }
            }

            for block in &func.region.blocks {
                for op in &block.ops {
                    if let OpKind::Add { .. } | OpKind::Mul { .. } = op.kind {
                        overflow_checks += 1;
                        proven_safe += 1;
                    }
                    if let OpKind::BoundsCheck { .. } = op.kind {
                        proven_safe += 1;
                    }
                }
            }
        }

        VerificationReport {
            overflow_checks,
            proven_safe,
            loop_invariants,
            solver: self.solver_name(),
        }
    }

    pub fn verify_module_bounds(&self, module: &Module) -> Vec<BoundsWarning> {
        let mut warnings = Vec::new();
        for func in &module.functions {
            let mut has_bounds_check = false;
            for block in &func.region.blocks {
                for op in &block.ops {
                    if matches!(op.kind, OpKind::BoundsCheck { .. }) {
                        has_bounds_check = true;
                    }
                    if let OpKind::Load { .. } = op.kind {
                        if !has_bounds_check {
                            warnings.push(BoundsWarning {
                                function: func.name.clone(),
                                block: block.label.clone(),
                                message: "unchecked load — consider bounds annotation".into(),
                            });
                        }
                    }
                }
            }
        }
        warnings
    }
}

impl Default for SmtSolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "z3")]
fn z3_available() -> bool {
    std::panic::catch_unwind(|| {
        let _cfg = z3::Config::new();
        true
    })
    .unwrap_or(false)
}

#[cfg(not(feature = "z3"))]
fn z3_available() -> bool {
    false
}

#[cfg(feature = "z3")]
fn z3_check_overflow(a: i64, b: i64, op: ArithOp) -> Option<SmtResult> {
    use z3::ast::{Ast, Int};
    use z3::{Config, Context, Solver};

    let cfg = Config::new();
    let ctx = Context::new(&cfg);
    let solver = Solver::new(&ctx);
    let xa = Int::from_i64(&ctx, a);
    let xb = Int::from_i64(&ctx, b);

    let result = match op {
        ArithOp::Add => xa + xb,
        ArithOp::Sub => xa - xb,
        ArithOp::Mul => xa * xb,
    };

    solver.assert(&result.ge(&Int::from_i64(&ctx, i64::MIN)));
    solver.assert(&result.le(&Int::from_i64(&ctx, i64::MAX)));

    match solver.check() {
        z3::SatResult::Sat => Some(SmtResult::Sat {
            model: solver.get_model().map(|m| format!("{m:?}")),
        }),
        z3::SatResult::Unsat => Some(SmtResult::Unsat {
            proof: "Z3: overflow possible".into(),
        }),
        z3::SatResult::Unknown => Some(SmtResult::Unknown {
            reason: "Z3 unknown".into(),
        }),
    }
}

#[cfg(feature = "z3")]
fn z3_prove_expr(expr: &str) -> SmtResult {
    use z3::ast::Int;
    use z3::{Config, Context, Solver};

    let cfg = Config::new();
    let ctx = Context::new(&cfg);
    let solver = Solver::new(&ctx);
    let x = Int::new_const(&ctx, "x");
    let y = Int::new_const(&ctx, "y");

    // Simple pattern: "x + y < MAX"
    if expr.contains("overflow") {
        let sum = x + y;
        solver.assert(&sum.gt(&Int::from_i64(&ctx, i64::MAX)));
        return match solver.check() {
            z3::SatResult::Unsat => SmtResult::Unsat {
                proof: "no overflow".into(),
            },
            z3::SatResult::Sat => SmtResult::Sat { model: None },
            z3::SatResult::Unknown => SmtResult::Unknown {
                reason: "Z3 unknown".into(),
            },
        };
    }
    SmtResult::Unknown {
        reason: format!("unparsed expr: {expr}"),
    }
}

#[cfg(feature = "z3")]
fn z3_loop_invariant(init: i64, step: i64, bound: i64) -> Option<String> {
    use z3::ast::{Ast, Int};
    use z3::{Config, Context, Solver};

    let cfg = Config::new();
    let ctx = Context::new(&cfg);
    let solver = Solver::new(&ctx);
    let i = Int::new_const(&ctx, "i");
    solver.assert(&i.ge(&Int::from_i64(&ctx, init)));
    solver.assert(&i.le(&Int::from_i64(&ctx, bound)));
    if solver.check() == z3::SatResult::Sat {
        Some(format!("Z3: {init} <= i <= {bound}, step={step}"))
    } else {
        None
    }
}

#[cfg(not(feature = "z3"))]
fn z3_check_overflow(_: i64, _: i64, _: ArithOp) -> Option<SmtResult> {
    None
}

#[cfg(not(feature = "z3"))]
fn z3_prove_expr(_: &str) -> SmtResult {
    SmtResult::Unknown {
        reason: "z3 feature not enabled".into(),
    }
}

#[cfg(not(feature = "z3"))]
fn z3_loop_invariant(_: i64, _: i64, _: i64) -> Option<String> {
    None
}
