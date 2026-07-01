//! Utah Multi-Level IR — dialect system and Universal Morphic Lattice (UML).

pub mod dialect;
pub mod lowering;
pub mod module;
pub mod ops;
pub mod semantic_hash;
pub mod types;
pub mod uml;
pub mod value;

pub use dialect::{Dialect, DialectLevel};
pub use lowering::{extract_gpu_kernels, GpuKernelSpec, LoweringPipeline, LoweringReport};
pub use module::{Function, Module, Region, Block};
pub use ops::{Operation, OpKind};
pub use semantic_hash::{SemanticHasher, SemanticHash};
pub use types::{Type, TypeKind};
pub use uml::{LatticeCoordinate, MorphicLattice, UmlNode};
pub use value::{Value, ValueId};
