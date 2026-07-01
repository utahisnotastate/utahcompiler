use crate::{Module, OpKind, ValueId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Universal Morphic Lattice — hardware-agnostic spatial code topology.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatticeCoordinate {
    pub dimensions: [f64; 4],
    pub causality_index: u64,
    pub lifetime_epoch: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UmlNode {
    pub id: u64,
    pub coord: LatticeCoordinate,
    pub op_kind: String,
    pub operands: Vec<u64>,
    pub morph_signature: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MorphicLattice {
    pub nodes: Vec<UmlNode>,
    pub edges: Vec<(u64, u64)>,
    pub hardware_fingerprint: Option<String>,
    pub morph_generation: u64,
}

impl MorphicLattice {
    pub fn from_module(module: &Module) -> Self {
        let mut lattice = Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            hardware_fingerprint: None,
            morph_generation: 0,
        };

        let mut node_map: HashMap<ValueId, u64> = HashMap::new();
        let mut next_id = 0u64;

        for func in &module.functions {
            for block in &func.region.blocks {
                for op in &block.ops {
                    let id = next_id;
                    next_id += 1;

                    let coord = LatticeCoordinate {
                        dimensions: [
                            block.label.len() as f64,
                            op.results.len() as f64,
                            func.params.len() as f64,
                            op.loc.as_ref().map(|l| l.len()).unwrap_or(0) as f64,
                        ],
                        causality_index: id,
                        lifetime_epoch: func.dialect.level as u32,
                    };

                    let operands: Vec<u64> = extract_operand_ids(&op.kind)
                        .into_iter()
                        .filter_map(|vid| node_map.get(&vid).copied())
                        .collect();

                    for result in &op.results {
                        node_map.insert(result.id, id);
                    }

                    lattice.nodes.push(UmlNode {
                        id,
                        coord,
                        op_kind: format!("{:?}", op.kind).split('{').next().unwrap_or("op").to_string(),
                        operands: operands.clone(),
                        morph_signature: blake3::hash(format!("{id:?}").as_bytes()).to_hex().to_string(),
                    });

                    for pred in operands {
                        lattice.edges.push((pred, id));
                    }
                }
            }
        }

        lattice
    }

    /// Re-morph lattice for new hardware without re-parsing source.
    pub fn remorph(&mut self, hardware_fingerprint: &str) -> usize {
        self.hardware_fingerprint = Some(hardware_fingerprint.to_string());
        self.morph_generation += 1;
        for node in &mut self.nodes {
            node.morph_signature = blake3::hash(
                format!("{}:{}:{}", node.id, hardware_fingerprint, self.morph_generation).as_bytes(),
            )
            .to_hex()
            .to_string();
        }
        self.nodes.len()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

fn extract_operand_ids(kind: &OpKind) -> Vec<ValueId> {
    match kind {
        OpKind::ConstI64 { .. } | OpKind::ConstF64 { .. } => vec![],
        OpKind::Add { lhs, rhs }
        | OpKind::Sub { lhs, rhs }
        | OpKind::Mul { lhs, rhs }
        | OpKind::Div { lhs, rhs }
        | OpKind::Mod { lhs, rhs }
        | OpKind::CmpEq { lhs, rhs }
        | OpKind::CmpNe { lhs, rhs }
        | OpKind::CmpLt { lhs, rhs }
        | OpKind::CmpLe { lhs, rhs }
        | OpKind::CmpGt { lhs, rhs }
        | OpKind::CmpGe { lhs, rhs }
        | OpKind::And { lhs, rhs }
        | OpKind::Or { lhs, rhs } => vec![*lhs, *rhs],
        OpKind::Not { input } | OpKind::Neg { input } => vec![*input],
        OpKind::Load { ptr } => vec![*ptr],
        OpKind::TensorReduce { input, .. } => vec![*input],
        OpKind::Store { ptr, value } => vec![*ptr, *value],
        OpKind::Return { value } => value.iter().copied().collect(),
        OpKind::CondBranch { cond, .. } => vec![*cond],
        OpKind::Call { args, .. } => args.clone(),
        OpKind::Phi { incoming } => incoming.iter().map(|(_, v)| *v).collect(),
        _ => vec![],
    }
}
