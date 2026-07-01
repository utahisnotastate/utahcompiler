//! Utah runtime — cPGO, semantic cache, self-healing, compiler-in-the-loop.

pub mod cache;
pub mod cpgo;
pub mod distributed_cache;
pub mod features;
pub mod telemetry;

pub use cache::SemanticCache;
pub use cpgo::ContinuousPgo;
pub use distributed_cache::{DistributedCache, PeerConfig};
pub use features::RuntimeFeatureSet;
pub use telemetry::TelemetryCollector;
