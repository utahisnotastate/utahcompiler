//! Utah omni-backend — polymorphic ISA synthesis, heterogeneous targets, code emission.

pub mod cranelift;
pub mod emit;
pub mod interpret;
pub mod omni;
pub mod targets;

pub use cranelift::{CraneliftBackend, JitExecutable, NativeCompileResult};
pub use emit::{CodeEmitter, EmitFormat};
pub use interpret::Interpreter;
pub use omni::OmniBackend;
pub use targets::{TargetTriple, TargetRegistry};
