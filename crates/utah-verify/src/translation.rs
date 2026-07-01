/// Translation validation — every pass must preserve semantics.
pub struct TranslationValidator {
    pub strict: bool,
}

impl TranslationValidator {
    pub fn new() -> Self {
        Self { strict: true }
    }

    pub fn validate_transformation(&self, before: &[String], after: &[String]) -> bool {
        if before.is_empty() && after.is_empty() {
            return true;
        }
        // Structural equivalence check: same number of side-effecting ops
        let side_before = before.iter().filter(|s| is_side_effecting(s)).count();
        let side_after = after.iter().filter(|s| is_side_effecting(s)).count();
        if side_before != side_after {
            return !self.strict;
        }
        true
    }

    pub fn prove_equivalent(&self, before: &str, after: &str) -> ProofResult {
        if before == after {
            return ProofResult::Proven {
                certificate: "identity".into(),
            };
        }
        ProofResult::Unknown {
            reason: "full SMT equivalence not yet established".into(),
        }
    }
}

impl Default for TranslationValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub enum ProofResult {
    Proven { certificate: String },
    Refuted { counterexample: String },
    Unknown { reason: String },
}

fn is_side_effecting(op: &str) -> bool {
    op.contains("Store")
        || op.contains("Call")
        || op.contains("Return")
        || op.contains("Branch")
        || op.contains("GpuLaunch")
}
