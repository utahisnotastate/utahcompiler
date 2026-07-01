//! Utah ML-driven optimization — RL phase ordering, GNN register allocation.

pub mod gnn;
pub mod phase_order;

pub use gnn::GnnRegisterAllocator;
pub use phase_order::RlPhaseOrderer;
