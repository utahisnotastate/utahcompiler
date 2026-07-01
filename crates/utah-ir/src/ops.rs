use crate::{Dialect, Type, Value, ValueId};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OpKind {
    // High-level / tensor dialect
    TensorMatmul { lhs: ValueId, rhs: ValueId },
    TensorReduce { input: ValueId, axis: i32 },
    TensorTile { input: ValueId, factors: Vec<u64> },
    GraphQuery { pattern: String },

    // Mid-level SSA
    ConstI64 { value: i64 },
    ConstF64 { value: f64 },
    Add { lhs: ValueId, rhs: ValueId },
    Sub { lhs: ValueId, rhs: ValueId },
    Mul { lhs: ValueId, rhs: ValueId },
    Div { lhs: ValueId, rhs: ValueId },
    Mod { lhs: ValueId, rhs: ValueId },
    CmpEq { lhs: ValueId, rhs: ValueId },
    CmpNe { lhs: ValueId, rhs: ValueId },
    CmpLt { lhs: ValueId, rhs: ValueId },
    CmpLe { lhs: ValueId, rhs: ValueId },
    CmpGt { lhs: ValueId, rhs: ValueId },
    CmpGe { lhs: ValueId, rhs: ValueId },
    And { lhs: ValueId, rhs: ValueId },
    Or { lhs: ValueId, rhs: ValueId },
    Not { input: ValueId },
    Neg { input: ValueId },
    Phi { incoming: Vec<(String, ValueId)> },
    Alloca { ty: Type, count: Option<ValueId> },
    Load { ptr: ValueId },
    Store { ptr: ValueId, value: ValueId },
    Gep { base: ValueId, indices: Vec<ValueId> },
    Call { callee: String, args: Vec<ValueId> },
    Return { value: Option<ValueId> },
    Branch { target: String },
    CondBranch {
        cond: ValueId,
        then_target: String,
        else_target: String,
    },

    // Low-level
    Memcpy { dst: ValueId, src: ValueId, len: ValueId },
    AtomicAdd { ptr: ValueId, value: ValueId },

    // Target / GPU kernel extraction
    GpuLaunch {
        grid: [u32; 3],
        block: [u32; 3],
        kernel: String,
        args: Vec<ValueId>,
    },
    SimdFma { a: ValueId, b: ValueId, c: ValueId },

    // UML morphic ops
    UmlMorph { lattice_node: u64, target_isa: String },
    UmlBind { coord: [f64; 4], value: ValueId },
    ShadowBranch { paths: Vec<(String, ValueId)> },

    // Safety / verification hooks
    BoundsCheck { ptr: ValueId, len: ValueId, index: ValueId },
    Assume { cond: ValueId },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    pub dialect: Dialect,
    pub kind: OpKind,
    pub results: Vec<Value>,
    pub attrs: IndexMap<String, String>,
    pub loc: Option<String>,
}

impl Operation {
    pub fn new(dialect: Dialect, kind: OpKind) -> Self {
        Self {
            dialect,
            kind,
            results: Vec::new(),
            attrs: IndexMap::new(),
            loc: None,
        }
    }

    pub fn with_result(mut self, ty: Type, name: Option<String>, id: ValueId) -> Self {
        self.results.push(Value { id, ty, name });
        self
    }

    pub fn with_loc(mut self, loc: impl Into<String>) -> Self {
        self.loc = Some(loc.into());
        self
    }
}
