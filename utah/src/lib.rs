//! Utah Omni-Compiler — Semantic-to-Hardware Transducer
//!
//! Golden Master production build integrating MLIR-like dialects, ML-driven
//! optimization, formal verification, continuous PGO, and polymorphic ISA synthesis.

pub mod driver;
pub mod report;

pub use driver::{CompileOptions, CompileResult, UtahCompiler};
