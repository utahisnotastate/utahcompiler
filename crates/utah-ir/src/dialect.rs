use serde::{Deserialize, Serialize};

/// Progressive lowering levels — high-level semantics preserved until the right pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum DialectLevel {
    /// Domain-specific: tensors, graphs, schemas, UI trees
    High,
    /// Imperative SSA: control flow, allocations, data structures
    Mid,
    /// Hardware-near: loads, stores, addressing modes
    Low,
    /// Target-specific: SIMD lanes, GPU grids, accelerator pipelines
    Target,
    /// Universal Morphic Lattice — hardware-agnostic topology
    Uml,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dialect {
    pub name: String,
    pub level: DialectLevel,
    pub version: u32,
}

impl Dialect {
    pub fn utah_high() -> Self {
        Self {
            name: "utah.high".into(),
            level: DialectLevel::High,
            version: 1,
        }
    }

    pub fn utah_mid() -> Self {
        Self {
            name: "utah.mid".into(),
            level: DialectLevel::Mid,
            version: 1,
        }
    }

    pub fn utah_low() -> Self {
        Self {
            name: "utah.low".into(),
            level: DialectLevel::Low,
            version: 1,
        }
    }

    pub fn utah_target() -> Self {
        Self {
            name: "utah.target".into(),
            level: DialectLevel::Target,
            version: 1,
        }
    }

    pub fn utah_uml() -> Self {
        Self {
            name: "utah.uml".into(),
            level: DialectLevel::Uml,
            version: 1,
        }
    }

    pub fn tensor() -> Self {
        Self {
            name: "utah.tensor".into(),
            level: DialectLevel::High,
            version: 1,
        }
    }

    pub fn gpu() -> Self {
        Self {
            name: "utah.gpu".into(),
            level: DialectLevel::Target,
            version: 1,
        }
    }

    pub fn npu() -> Self {
        Self {
            name: "utah.npu".into(),
            level: DialectLevel::Target,
            version: 1,
        }
    }
}
