//! Utah optimization pass pipeline — classical, polyhedral, and superoptimization.

pub mod classical;
pub mod pipeline;
pub mod polyhedral;
pub mod shadow;
pub mod superopt;

pub use classical::OptimizationPass;
pub use pipeline::{OptLevel, PassPipeline, PassResult, PipelineConfig};
pub use shadow::ShadowBranchPass;
pub use polyhedral::PolyhedralAnalyzer;
pub use superopt::Superoptimizer;
