//! Utah formal verification — translation validation, SMT hooks, safety proofs.

pub mod bounds;
pub mod smt;
pub mod translation;

pub use bounds::BoundsChecker;
pub use smt::{SmtSolver, VerificationReport};
pub use translation::TranslationValidator;
